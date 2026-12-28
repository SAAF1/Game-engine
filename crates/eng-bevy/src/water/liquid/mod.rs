//! One liquid made of pieces that press and push on each other, on the graphics card. See `README.md`.
//!
//! It takes plain inputs: walls, what everything in the box feels, and where water is at first. It needs only
//! `wgpu`, so tests and measurements run it without Bevy.

mod balls;
pub mod columns;
pub mod following;
#[cfg(test)]
mod tests;
pub mod timing;
#[cfg(test)]
mod trial;

use bevy::math::{IVec3, UVec3, Vec3, Vec4};
use bevy::tasks::block_on;
use wgpu::*;

/// Bytes of a piece on the card.
const PIECE: usize = 80;

/// A box of cells with one corner at (0, 0, 0).
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub cells: UVec3,
    /// Side of a cell in metres.
    pub cell: f32,
}

impl Space {
    pub fn around(size: Vec3, cell: f32) -> Self {
        Self { cells: (size / cell).ceil().as_uvec3(), cell }
    }

    pub fn size(&self) -> Vec3 {
        self.cells.as_vec3() * self.cell
    }

    pub fn count(&self) -> u32 {
        self.cells.element_product()
    }

    /// What the card needs to know of walls given as a distance, which is below zero inside them. Walls thinner than two
    /// cells can be missed. The box itself is always closed, two cells from its edge.
    pub fn walls(&self, distance: impl Fn(Vec3) -> f32) -> Vec<Vec4> {
        let (cells, size) = (self.cells, self.size());
        let places =
            || (0..self.count()).map(|i| UVec3::new(i % cells.x, i / cells.x % cells.y, i / cells.x / cells.y));
        let away: Vec<f32> = places()
            .map(|at| {
                let at = (at.as_vec3() + 0.5) * self.cell;
                distance(at).min((at.min(size - at) - 2.0 * self.cell).min_element())
            })
            .collect();
        // How much of a cell is wall. The shader has the same.
        let solid = |at: IVec3| {
            let at = at.clamp(IVec3::ZERO, cells.as_ivec3() - 1).as_uvec3();
            (0.5 - away[(at.x + cells.x * (at.y + cells.y * at.z)) as usize] / self.cell).clamp(0.0, 1.0)
        };
        let around = || (0..27).map(|n| IVec3::new(n % 3, n / 3 % 3, n / 9) - 1);
        let share = |to: IVec3| to.to_array().map(|to| if to == 0 { 0.75 } else { 0.125 }).iter().product::<f32>();
        places()
            .zip(&away)
            .map(|(at, away)| {
                // Only water near a wall has its cell's middle outside it and wall within reach.
                let near = (0.0..1.8 * self.cell).contains(away);
                let push = |to: IVec3| to.as_vec3() * (-4.0 * share(to) * solid(at.as_ivec3() + to) / self.cell);
                let push = if near { around().map(push).sum() } else { Vec3::ZERO };
                push.extend(*away)
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// Metres from the box's corner.
    pub place: Vec3,
    pub speed: Vec3,
    /// How full the water around it is. 1 at rest.
    pub full: f32,
    /// How much of it is air, 0 to 1. It is only carried along.
    pub air: f32,
}

/// What the liquid is like.
#[derive(Clone, Copy, Debug)]
pub struct Nature {
    /// Each piece is the water of a cube with this side, in metres.
    pub piece: f32,
    /// Seconds in a step.
    pub step: f32,
    /// m/s. The slower, the more it can be squeezed: by gravity × depth ÷ this squared.
    pub sound: f32,
    /// m²/s. Real water has 0.000001. A little more keeps pieces from jittering.
    pub thick: f32,
}

/// What everything in the box feels at the moment, in the box's own axes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Feels {
    /// Gravity, less how the box itself speeds up. m/s².
    pub pull: Vec3,
    /// How the box turns, in rad/s, how fast that changes, and round which point.
    pub turning: Vec3,
    pub turning_change: Vec3,
    pub pivot: Vec3,
}

/// How far apart the most shifted places of a piece are, for a piece's side of 1.
const UNEVEN: f32 = 0.35;

/// A number from -0.5 to 0.5 that looks like chance.
fn chance(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32 - 0.5
}

/// Pieces for all places where `inside`. Not in exact rows, which would show as combed strands once the water runs.
pub fn filled(space: &Space, piece: f32, inside: impl Fn(Vec3) -> bool) -> Vec<Piece> {
    let count = (space.size() / piece).as_uvec3();
    let places = (0..count.element_product())
        .map(|i| UVec3::new(i % count.x, i / count.x % count.y, i / count.x / count.y).as_vec3());
    let places = places.map(|at| (at + 0.5) * piece).filter(|at| inside(*at));
    let shift = |i: u32| Vec3::new(chance(3 * i), chance(3 * i + 1), chance(3 * i + 2)) * UNEVEN * piece;
    (0..).zip(places).map(|(i, at)| Piece { place: at + shift(i), speed: Vec3::ZERO, full: 1.0, air: 0.0 }).collect()
}

/// The graphics card without any window, and its name.
pub fn card() -> Result<(Device, Queue, String), String> {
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

/// In the order they run in.
const PARTS: [&str; 4] = ["clear_cells", "give", "push_cells", "take"];

pub struct Liquid {
    pub space: Space,
    pub nature: Nature,
    /// Of pieces, with those that are nowhere now.
    room: u32,
    rules: Buffer,
    pub pieces: Buffer,
    pipelines: [ComputePipeline; PARTS.len()],
    layout: BindGroupLayout,
    group: BindGroup,
}

/// A group of whole buffers for compute shaders, numbered in their order.
fn bindings(device: &Device, kinds: &[BufferBindingType], buffers: &[&Buffer]) -> (BindGroupLayout, BindGroup) {
    let entries: Vec<_> = (0..)
        .zip(kinds)
        .map(|(binding, ty)| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Buffer { ty: *ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        })
        .collect();
    let layout =
        device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("liquid"), entries: &entries });
    let entries: Vec<_> = (0..)
        .zip(buffers)
        .map(|(binding, buffer)| BindGroupEntry { binding, resource: buffer.as_entire_binding() })
        .collect();
    let group =
        device.create_bind_group(&BindGroupDescriptor { label: Some("liquid"), layout: &layout, entries: &entries });
    (layout, group)
}

fn pipelines<const N: usize>(
    device: &Device,
    code: &str,
    layouts: &[&BindGroupLayout],
    names: [&str; N],
) -> [ComputePipeline; N] {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("liquid"),
        source: ShaderSource::Wgsl(code.into()),
    });
    let layouts: Vec<_> = layouts.iter().copied().map(Some).collect();
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("liquid"),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    });
    names.map(|name| {
        device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some(name),
            layout: Some(&layout),
            module: &module,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        })
    })
}

pub(crate) fn bytes(numbers: impl IntoIterator<Item = f32>) -> Vec<u8> {
    numbers.into_iter().flat_map(f32::to_ne_bytes).collect()
}

/// A buffer that starts with `data` in it.
pub(crate) fn buffer(device: &Device, label: &str, usage: BufferUsages, data: &[u8]) -> Buffer {
    let size = (data.len().max(16) as u64).next_multiple_of(16);
    let buffer = device.create_buffer(&BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: true });
    let mut range = buffer.get_mapped_range_mut(..data.len() as u64).expect("just mapped");
    range.copy_from_slice(data);
    drop(range);
    buffer.unmap();
    buffer
}

impl Liquid {
    pub fn new(device: &Device, space: Space, nature: Nature, pieces: &[Piece], walls: &[Vec4]) -> Self {
        Self::with_room(device, space, nature, pieces, pieces.len(), walls)
    }

    /// With room for so many pieces in all. Those that aren't there yet cost little.
    pub fn with_room(
        device: &Device,
        space: Space,
        nature: Nature,
        pieces: &[Piece],
        room: usize,
        walls: &[Vec4],
    ) -> Self {
        assert_eq!(walls.len(), space.count() as usize);
        let nowhere = Piece { place: space.size() / 2.0, speed: Vec3::ZERO, full: 1.0, air: -1.0 };
        let room = room.max(pieces.len());
        let packed = pieces.iter().copied().chain((pieces.len()..room).map(|_| nowhere)).flat_map(|p| {
            let [a, b] = [p.place.extend(p.full), p.speed.extend(p.air)].map(|v| v.to_array());
            a.into_iter().chain(b).chain([0.0; 12])
        });
        let storage = BufferUsages::STORAGE;
        let pieces =
            buffer(device, "pieces", storage | BufferUsages::COPY_SRC | BufferUsages::COPY_DST, &bytes(packed));
        let cells = device.create_buffer(&BufferDescriptor {
            label: Some("cells"),
            size: space.count() as u64 * 16,
            usage: storage,
            mapped_at_creation: false,
        });
        let walls = buffer(device, "walls", storage, &bytes(walls.iter().flat_map(|wall| wall.to_array())));
        let rules = device.create_buffer(&BufferDescriptor {
            label: Some("rules"),
            size: 96,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let kinds = [
            BufferBindingType::Uniform,
            BufferBindingType::Storage { read_only: false },
            BufferBindingType::Storage { read_only: false },
            BufferBindingType::Storage { read_only: true },
        ];
        let (layout, group) = bindings(device, &kinds, &[&rules, &pieces, &cells, &walls]);
        let pipelines = pipelines(device, include_str!("moves.wgsl"), &[&layout], PARTS);
        Self { space, nature, room: room as u32, rules, pieces, pipelines, layout, group }
    }

    pub fn room(&self) -> u32 {
        self.room
    }

    /// From the next submit on.
    pub fn feel(&self, queue: &Queue, feels: Feels) {
        const STIFF: f32 = 7.0;
        let (Space { cells, cell }, Nature { piece, step, sound, thick }) = (self.space, self.nature);
        let with = |v: Vec3, last: f32| v.extend(last).to_array();
        let numbers = [
            with(feels.pull, step),
            with(feels.turning, cell),
            with(feels.turning_change, (cell / piece).powi(3)),
            with(feels.pivot, sound * sound / STIFF),
            [thick, 0.25 * piece, 0.9 * cell / step, 0.0],
        ];
        let mut data: Vec<u8> = cells.extend(self.room).to_array().into_iter().flat_map(u32::to_ne_bytes).collect();
        data.extend(bytes(numbers.into_iter().flatten()));
        queue.write_buffer(&self.rules, 0, &data);
    }

    pub fn move_on(&self, encoder: &mut CommandEncoder, steps: u32) {
        let mut pass =
            encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("liquid"), ..Default::default() });
        pass.set_bind_group(0, &self.group, &[]);
        let [each_cell, each_piece] = [self.space.count(), self.room].map(|count| count.div_ceil(64));
        for _ in 0..steps {
            for (pipeline, groups) in self.pipelines.iter().zip([each_cell, each_piece, each_cell, each_piece]) {
                pass.set_pipeline(pipeline);
                pass.dispatch_workgroups(groups, 1, 1);
            }
        }
    }

    /// All pieces that are somewhere. Waits for the card: for tests and films, not for a game.
    pub fn read(&self, device: &Device, queue: &Queue) -> Vec<Piece> {
        let data = read(device, queue, &self.pieces, self.room as u64 * PIECE as u64);
        let numbers: Vec<f32> = data.chunks_exact(4).map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]])).collect();
        let piece =
            |n: &[f32]| Piece { place: Vec3::from_slice(n), full: n[3], speed: Vec3::from_slice(&n[4..]), air: n[7] };
        numbers.chunks_exact(PIECE / 4).map(piece).filter(|piece| piece.air >= 0.0).collect()
    }
}

pub(crate) fn read(device: &Device, queue: &Queue, from: &Buffer, size: u64) -> Vec<u8> {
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
