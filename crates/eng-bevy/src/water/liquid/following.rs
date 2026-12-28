//! Lets pieces come and leave, and keeps them near what a flat map says of the water. See `following.wgsl`.

use super::{Liquid, buffer, bytes};
use bevy::math::{Vec2, Vec3, Vec4};
use wgpu::*;

/// A square whose floor is this high has none that the map's water stands on.
pub const NO_FLOOR: f32 = 100.0;
/// Squares along a block's side.
const WIDE: u32 = 5;
/// So many pieces can be born at once, and so many can be put where some are missing.
const MOST_BORN: usize = 16_384;
const MOST_ASKED: u64 = 16_384;

/// In the order they run in.
const PARTS: [&str; 4] = ["clear_blocks", "count_pieces", "weigh_blocks", "renew"];

/// A new piece, in the box's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Born {
    pub place: Vec3,
    pub speed: Vec3,
    /// How much of what it is made of is air, 0 to 1.
    pub air: f32,
}

/// Where the map lies in the box, seen from above.
#[derive(Clone, Copy, Debug)]
pub struct Map {
    pub count: [u32; 2],
    pub side: f32,
    pub corner: Vec2,
}

/// Seconds in which most of a difference between pieces and map goes. Negative ones and 0 mean at once.
#[derive(Clone, Copy, Debug)]
pub struct Softly {
    pub comes: f32,
    pub leaves: f32,
    pub speed: f32,
    /// How long air stays in the water.
    pub air: f32,
}

pub struct Following {
    map: Map,
    /// Pieces outside of these are gone.
    inside: [Vec3; 2],
    news: Buffer,
    told: Buffer,
    born: Buffer,
    pipelines: [ComputePipeline; PARTS.len()],
    group: BindGroup,
    seed: u32,
}

impl Following {
    /// `inside` has to end at least three cells before the box does, or pieces are stopped by its sides.
    pub fn new(device: &Device, liquid: &Liquid, map: Map, inside: [Vec3; 2]) -> Self {
        let make = |label, size: u64, usage| {
            device.create_buffer(&BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let storage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        let [across, along] = map.count.map(|count| u64::from(count.div_ceil(WIDE)));
        let news = make("news", 80, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
        let nothing = [0.0, 0.0, 0.0, 0.0].repeat((map.count[0] * map.count[1]) as usize);
        let told = buffer(device, "told", storage, &bytes(nothing));
        let born = make("born", MOST_BORN as u64 * 32, storage);
        let blocks = make("blocks", across * along * 16, storage);
        let asks = make("asks", (MOST_ASKED + 2) * 4, storage);
        let kinds = [
            BufferBindingType::Uniform,
            BufferBindingType::Storage { read_only: true },
            BufferBindingType::Storage { read_only: true },
            BufferBindingType::Storage { read_only: false },
            BufferBindingType::Storage { read_only: false },
        ];
        let (layout, group) = super::bindings(device, &kinds, &[&news, &told, &born, &blocks, &asks]);
        let code = concat!(include_str!("moves.wgsl"), include_str!("following.wgsl"));
        let pipelines = super::pipelines(device, code, &[&liquid.layout, &layout], PARTS);
        Self { map, inside, news, told, born, pipelines, group, seed: 0 }
    }

    /// `told` has for each square of the map the height of its floor in the box, how deep the water is and its speed
    /// along x and z. `seconds` have passed since the last time. At most so many can be born, the rest is left out.
    pub fn tell(&mut self, queue: &Queue, told: &[Vec4], born: &[Born], seconds: f32, softly: Softly) {
        assert_eq!(told.len(), (self.map.count[0] * self.map.count[1]) as usize);
        let born = &born[..born.len().min(MOST_BORN)];
        self.seed = self.seed.wrapping_add(7919);
        queue.write_buffer(&self.told, 0, &bytes(told.iter().flat_map(|square| square.to_array())));
        let numbers = born.iter().flat_map(|b| [b.place.extend(0.0), b.speed.extend(b.air.max(0.0))]);
        queue.write_buffer(&self.born, 0, &bytes(numbers.flat_map(|v| v.to_array())));
        let part = |time: f32| if time > 0.0 { 1.0 - (-seconds / time).exp() } else { 1.0 };
        let whole = |numbers: &[u32]| numbers.iter().flat_map(|n| n.to_ne_bytes()).collect::<Vec<_>>();
        let Map { count, side, corner } = self.map;
        let [low, high] = self.inside;
        let mut data = whole(&[count[0], count[1], count[0].div_ceil(WIDE), count[1].div_ceil(WIDE)]);
        data.extend(bytes([corner.x, corner.y, side]));
        data.extend(whole(&[born.len() as u32]));
        data.extend(bytes(low.to_array()));
        data.extend(whole(&[self.seed]));
        data.extend(bytes(high.extend(part(softly.comes)).to_array()));
        data.extend(bytes([part(softly.leaves), part(softly.speed), 1.0 - part(softly.air), 0.0]));
        queue.write_buffer(&self.news, 0, &data);
    }

    /// Once after each [`tell`](Self::tell), before the pieces move on.
    pub fn renew(&self, encoder: &mut CommandEncoder, liquid: &Liquid) {
        let mut pass =
            encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("renew"), ..Default::default() });
        pass.set_bind_group(0, &liquid.group, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        let blocks = self.map.count.map(|count| count.div_ceil(WIDE)).iter().product::<u32>();
        let pieces = liquid.room().div_ceil(64);
        for (pipeline, groups) in self.pipelines.iter().zip([blocks.div_ceil(64), pieces, blocks.div_ceil(16), pieces])
        {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(groups, 1, 1);
        }
    }
}
