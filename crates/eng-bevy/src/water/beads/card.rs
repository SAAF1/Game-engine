//! The graphics card without a window, and buffers on it.

use bevy::tasks::block_on;
use wgpu::*;

/// The graphics card without any window, and its name.
pub(super) fn card() -> Result<(Device, Queue, String), String> {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        ..Default::default()
    }));
    let adapter = adapter.map_err(|error| error.to_string())?;
    let wanted = DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() };
    let (device, queue) = block_on(adapter.request_device(&wanted)).map_err(|error| error.to_string())?;
    Ok((device, queue, adapter.get_info().name))
}

pub(super) fn bytes(numbers: impl IntoIterator<Item = f32>) -> Vec<u8> {
    numbers.into_iter().flat_map(f32::to_ne_bytes).collect()
}

/// A buffer that starts with `data` in it.
pub(super) fn buffer(device: &Device, label: &str, usage: BufferUsages, data: &[u8]) -> Buffer {
    let size = (data.len().max(16) as u64).next_multiple_of(16);
    let buffer = device.create_buffer(&BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: true });
    let mut range = buffer.get_mapped_range_mut(..data.len() as u64).expect("just mapped");
    range.copy_from_slice(data);
    drop(range);
    buffer.unmap();
    buffer
}

/// Waits for the card: for tests, not for a game.
#[cfg(test)]
pub(super) fn read(device: &Device, queue: &Queue, from: &Buffer, size: u64) -> Vec<u8> {
    let to = device.create_buffer(&BufferDescriptor {
        label: Some("read"),
        size,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(from, 0, &to, 0, size);
    queue.submit([encoder.finish()]);
    to.map_async(MapMode::Read, .., |_| ());
    device.poll(PollType::wait_indefinitely()).expect("the card answers");
    let data = to.get_mapped_range(..).expect("waited for it").to_vec();
    to.unmap();
    data
}
