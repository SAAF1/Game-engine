//! How much memory is in use. Too much of it makes a Mac, where the card shares it with everything else, very slow or
//! refuse work.

use bevy::render::renderer::RenderDevice;
use std::{
    fmt::{Display, Formatter, Result, Write},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

const MB: f64 = 1024.0 * 1024.0;

/// No scene needs half as much. A mistake once took 43 GB of someone's Mac before the system stopped it.
const MOST: u64 = 8 << 30;
/// How much more than at the start the whole computer may put away, in case the memory isn't counted as this program's.
const MOST_SWAPPED: u64 = 4 << 30;
/// Seconds that one picture may take, once there was one.
const LONGEST: u64 = 30;

/// Pictures so far, for [`guard`].
static ALIVE: AtomicU64 = AtomicU64::new(0);

/// Tells [`guard`] that the program still gets through its pictures.
pub(super) fn still_alive() {
    ALIVE.fetch_add(1, Ordering::Relaxed);
}

/// Ends the program at once when it takes too much memory or stands still. On a thread of its own, because then the
/// others are busy.
pub(super) fn guard() {
    let mut watch = Watch { swapped: swapped().unwrap_or(0), pictures: 0, since: Instant::now() };
    std::thread::spawn(move || {
        loop {
            let pictures = ALIVE.load(Ordering::Relaxed);
            if let Some(why) = watch.wrong(taken(), swapped(), pictures, Instant::now()) {
                println!("STOPPED: {why}.");
                stop();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

struct Watch {
    /// Bytes at the start.
    swapped: u64,
    pictures: u64,
    /// When the last of them was done.
    since: Instant,
}

impl Watch {
    fn wrong(&mut self, taken: Option<u64>, swapped: Option<u64>, pictures: u64, now: Instant) -> Option<String> {
        if self.pictures != pictures {
            (self.pictures, self.since) = (pictures, now);
        }
        let more = swapped.unwrap_or(0).saturating_sub(self.swapped);
        if let Some(taken) = taken.filter(|taken| *taken > MOST) {
            Some(format!("the program took {:.0} MB of memory, more than any scene needs", taken as f64 / MB))
        } else if more > MOST_SWAPPED {
            Some(format!("the computer had to put {:.0} MB of memory away", more as f64 / MB))
        } else if pictures > 0 && now.duration_since(self.since).as_secs() > LONGEST {
            Some(format!("one picture took more than {LONGEST} seconds"))
        } else {
            None
        }
    }
}

/// Doesn't wait for the other threads, or for the card.
fn stop() {
    #[cfg(unix)]
    // SAFETY: ends the program. Nothing that comes after it can go wrong.
    unsafe {
        libc::_exit(70);
    }
    #[cfg(not(unix))]
    std::process::exit(70);
}

/// Bytes of memory that belong to this program, also those that no longer fit and were put away. `None` where the
/// system can't be asked.
#[cfg(target_os = "macos")]
fn taken() -> Option<u64> {
    // SAFETY: plain numbers, for which zeros are fine. The system fills in the version that is asked for.
    let mut use_of = unsafe { std::mem::zeroed::<libc::rusage_info_v0>() };
    let place = (&raw mut use_of).cast::<libc::rusage_info_t>();
    // SAFETY: `place` has room for that version.
    let answer = unsafe { libc::proc_pid_rusage(std::process::id() as i32, libc::RUSAGE_INFO_V0, place) };
    (answer == 0).then_some(use_of.ri_phys_footprint)
}

#[cfg(not(target_os = "macos"))]
fn taken() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kilobytes = |name: &str| {
        let line = status.lines().find_map(|line| line.strip_prefix(name))?;
        line.trim_end_matches("kB").trim().parse::<u64>().ok()
    };
    Some((kilobytes("VmRSS:")? + kilobytes("VmSwap:")?) * 1024)
}

/// Bytes that the whole computer has put away. Only a Mac is asked: its graphics share this memory.
fn swapped() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: plain numbers, for which zeros are fine.
        let mut use_of = unsafe { std::mem::zeroed::<libc::xsw_usage>() };
        let mut size = size_of_val(&use_of);
        let place = (&raw mut use_of).cast();
        // SAFETY: `place` has room for `size` bytes, and nothing is set.
        let answer =
            unsafe { libc::sysctlbyname(c"vm.swapusage".as_ptr(), place, &raw mut size, std::ptr::null_mut(), 0) };
        (answer == 0).then_some(use_of.xsu_used)
    }
    #[cfg(not(target_os = "macos"))]
    None
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn the_guard_sees_memory_that_was_taken() {
        let before = taken().unwrap();
        let more = std::hint::black_box(vec![1u8; 200 << 20]);
        let after = taken().unwrap();
        assert!(after > before + (150 << 20) && after < MOST, "{before} bytes, then {after}");
        drop(more);
    }

    #[test]
    fn the_guard_stops_what_runs_away_or_stands_still() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut watch = Watch { swapped: 5 << 30, pictures: 0, since: start };
        // It may load for as long as it needs, on a computer that was already short of memory.
        assert_eq!(watch.wrong(Some(1 << 30), Some(6 << 30), 0, after(500)), None);
        assert_eq!(watch.wrong(None, None, 1, after(501)), None);
        assert_eq!(watch.wrong(Some(7 << 30), Some(3 << 30), 1, after(520)), None);
        assert!(watch.wrong(Some(9 << 30), None, 1, after(520)).unwrap().contains("9216 MB"));
        assert!(watch.wrong(None, Some(10 << 30), 1, after(520)).unwrap().contains("5120 MB"));
        assert!(watch.wrong(None, None, 1, after(540)).unwrap().contains("30 seconds"));
        assert_eq!(watch.wrong(None, None, 2, after(540)), None);
    }
}
