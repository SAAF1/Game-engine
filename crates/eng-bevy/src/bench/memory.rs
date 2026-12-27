//! How much memory is in use. Too much of it makes a Mac, where the card shares it with everything else, very slow or
//! refuse work.

use bevy::render::renderer::RenderDevice;
use std::fmt::{Display, Formatter, Result, Write};

const MB: f64 = 1024.0 * 1024.0;

#[derive(Clone, Debug, Default)]
pub(super) struct Memory {
    /// Bytes that the program has from the card, and how many the card recommends at most, if it says so.
    card: Option<u64>,
    most: Option<u64>,
    /// What the system says about memory that no longer fits, in its own words.
    swap: String,
    /// The largest things in the card's memory, one per line, if the driver lists them.
    pub largest: String,
}

pub(super) fn memory(device: &RenderDevice) -> Memory {
    let device = device.wgpu_device();
    let mut memory = Memory { swap: swap(), ..Memory::default() };
    if let Some(report) = device.generate_allocator_report() {
        memory.card = Some(report.total_reserved_bytes);
        let mut named = std::collections::BTreeMap::<&str, (u64, usize)>::new();
        for one in &report.allocations {
            let all = named.entry(&one.name).or_default();
            *all = (all.0 + one.size, all.1 + 1);
        }
        let mut named: Vec<_> = named.into_iter().collect();
        named.sort_by_key(|(_, (size, _))| std::cmp::Reverse(*size));
        memory.largest = "\nThe largest things in the card's memory:\n".into();
        for (name, (size, count)) in named.iter().take(25) {
            writeln!(memory.largest, "  {:.0} MB, {count} x {name}", *size as f64 / MB).unwrap();
        }
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_metal::MTLDevice;
        // SAFETY: only asks two numbers.
        if let Some(metal) = unsafe { device.as_hal::<wgpu::hal::api::Metal>() } {
            let metal = metal.raw_device();
            memory.card = Some(metal.currentAllocatedSize() as u64);
            memory.most = Some(metal.recommendedMaxWorkingSetSize());
        }
    }
    memory
}

fn swap() -> String {
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    let ask = |program: &str, options: &[&str]| {
        let answer = std::process::Command::new(program).args(options).output();
        answer.map_or(String::new(), |answer| String::from_utf8_lossy(&answer.stdout).trim().to_owned())
    };
    let free = ask("/usr/bin/memory_pressure", &["-Q"]);
    let free = free.lines().last().unwrap_or_default().to_lowercase();
    format!("swap {}, {free}", ask("/usr/sbin/sysctl", &["-n", "vm.swapusage"]))
}

impl Display for Memory {
    fn fmt(&self, f: &mut Formatter) -> Result {
        match self.card {
            Some(card) => write!(f, "card memory {:.0} MB", card as f64 / MB)?,
            None => f.write_str("card memory unknown")?,
        }
        if let Some(most) = self.most {
            write!(f, " of {:.0} recommended", most as f64 / MB)?;
        }
        if !self.swap.is_empty() {
            write!(f, ", {}", self.swap)?;
        }
        Ok(())
    }
}
