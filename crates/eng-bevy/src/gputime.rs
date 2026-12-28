//! How long the graphics card works on each part of a picture, also on a Mac.
//!
//! Bevy's own timers need timestamps inside a pass, which Apple's chips don't have. They do have them at the
//! edges of a pass. So this adds tiny compute passes between Bevy's, and takes the time when each ends. Each one
//! reads the textures the passes before it wrote, so the card has to finish those first.
//!
//! Whatever a mark doesn't read may still be running when it ends, and its time then lands in the next column. The waves
//! worked out before each picture are left out like that: they count as shadows or as depth.
//!
//! That stops the card from working on two parts at once, which makes pictures slower. So it only runs while
//! [`GpuTimes::measure`] is on, never while whole frames are timed.

use crate::{cinema::Joining, water::MirrorImage};
use bevy::{
    core_pipeline::{
        Core3d, Core3dSystems,
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        prepass::{
            ViewPrepassTextures,
            node::{early_prepass, late_prepass},
        },
    },
    pbr::{ScreenSpaceAmbientOcclusionResources, ViewShadowBindings, per_view_shadow_pass},
    prelude::*,
    render::{
        Extract, RenderApp,
        render_asset::RenderAssets,
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue},
        texture::GpuImage,
        view::ViewTarget,
    },
};
use std::sync::{Arc, Mutex};

/// What is timed, in the order it is drawn.
pub const PARTS: [&str; 5] = [
    "choosing what to draw, shadows",
    "depth and normals",
    "sky light, reflections, corner shading",
    // Bevy keeps the sky's system to itself, so no mark can go before it.
    "ships, things, sea and sky",
    "glow, tones, smooth edges",
];
const MARKS: usize = PARTS.len() + 1;
/// Results of older pictures are still being read while newer ones are drawn.
const RING: usize = 4;

/// Milliseconds for each of [`PARTS`], one entry per picture.
pub type Times = Vec<[f32; PARTS.len()]>;

#[derive(Resource, Clone, Default)]
pub struct GpuTimes(Arc<Mutex<Shared>>);

#[derive(Default)]
struct Shared {
    supported: bool,
    on: bool,
    /// Raised by every start and stop, so that late results aren't counted for the wrong stretch.
    stretch: u32,
    times: Times,
    /// Milliseconds from the end of each picture to the start of the next.
    between: Vec<f32>,
    /// When the newest picture ended, in the card's ticks, and its number.
    ended: Option<(usize, u64)>,
    faults: Faults,
}

/// Pictures without a time. A card that refuses work says so nowhere else: `wgpu` takes failed work on a Mac for
/// finished.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Faults {
    /// Pictures that were to be timed.
    pub asked: usize,
    /// How often each mark had no time at all: the work it was handed over with was never done.
    pub missing: [usize; MARKS],
    /// Pictures whose time ran backwards, stood still or was far too long.
    pub impossible: usize,
    /// Pictures whose times couldn't be read back.
    pub unread: usize,
}

impl std::fmt::Display for Faults {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let marks: Vec<_> = self.missing.iter().map(usize::to_string).collect();
        write!(
            f,
            "{} pictures asked for, marks missing {}, impossible {}, not read back {}",
            self.asked,
            marks.join("/"),
            self.impossible,
            self.unread
        )
    }
}

impl Faults {
    /// Pictures that came back without a usable time.
    pub fn pictures(&self) -> usize {
        self.missing.iter().max().unwrap() + self.impossible + self.unread
    }
}

impl GpuTimes {
    /// False if this graphics card or driver has no timer.
    pub fn supported(&self) -> bool {
        self.0.lock().unwrap().supported
    }

    /// Starts or stops timing, and forgets what was measured.
    pub fn measure(&self, on: bool) {
        let mut shared = self.0.lock().unwrap();
        shared.on = on;
        shared.stretch += 1;
        shared.times.clear();
        shared.between.clear();
        shared.ended = None;
        shared.faults = default();
    }

    /// Pictures measured so far.
    pub fn count(&self) -> usize {
        self.0.lock().unwrap().times.len()
    }

    /// Milliseconds from the end of each picture to the start of the next: the copy to the window, and doing nothing.
    pub fn between(&self) -> Vec<f32> {
        self.0.lock().unwrap().between.clone()
    }

    /// What was measured since [`GpuTimes::measure`], and what went wrong.
    pub fn take(&self) -> (Times, Faults) {
        let mut shared = self.0.lock().unwrap();
        (std::mem::take(&mut shared.times), std::mem::take(&mut shared.faults))
    }
}

pub struct GpuTimePlugin;

impl Plugin for GpuTimePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GpuTimes>();
    }

    fn finish(&self, app: &mut App) {
        let times = app.world().resource::<GpuTimes>().clone();
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        let device = render.world().resource::<RenderDevice>();
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return;
        }
        times.0.lock().unwrap().supported = true;
        let marker = Marker::new(device.wgpu_device());
        render
            .insert_resource(marker)
            .insert_resource(times)
            .init_resource::<Mirror>()
            .add_systems(ExtractSchedule, find_mirror)
            .add_systems(
                RenderGraph,
                (start.in_set(RenderGraphSystems::Begin), finish.after(RenderGraphSystems::Submit)),
            )
            .add_systems(
                Core3d,
                (
                    // Bevy doesn't care whether shadows or depth come first.
                    mark::<1>.after(per_view_shadow_pass::<false>).before(early_prepass),
                    mark::<2>.after(late_prepass).in_set(Core3dSystems::Prepass),
                    mark::<3>.before(main_opaque_pass_3d).in_set(Core3dSystems::MainPass),
                    mark::<4>.after(main_transparent_pass_3d).in_set(Core3dSystems::MainPass),
                ),
            );
    }
}

/// Reads one pixel of everything a picture is made of.
const SHADER: &str = "
@group(0) @binding(0) var color: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var shadows: texture_depth_2d_array;
@group(0) @binding(3) var<storage, read_write> sum: f32;
@group(0) @binding(4) var corners: texture_2d<f32>;
@group(0) @binding(5) var mirror: texture_2d<f32>;
@compute @workgroup_size(1) fn main() {
    let at = vec2(0, 0);
    sum += textureLoad(color, at, 0).x + textureLoad(depth, at, 0) + textureLoad(shadows, at, 0, 0);
    sum += textureLoad(corners, at, 0).x + textureLoad(mirror, at, 0).x;
}";

#[derive(Resource)]
struct Marker {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    sum: wgpu::Buffer,
    /// For pictures without a depth of their own to read, which are those without corner shading.
    no_depth: wgpu::TextureView,
    /// The same for corner shading and what the sea mirrors.
    no_color: wgpu::TextureView,
    queries: Vec<wgpu::QuerySet>,
    frame: usize,
    /// Set at the start of a picture, so that one is always marked completely or not at all.
    active: Option<u32>,
}

type View<'a> = (
    &'a ViewTarget,
    Option<&'a ViewPrepassTextures>,
    &'a ViewShadowBindings,
    Option<&'a ScreenSpaceAmbientOcclusionResources>,
);

/// What the sea mirrors. It is drawn beside the corner shading, and no other texture tells when it is done.
#[derive(Resource, Default)]
struct Mirror(Option<AssetId<Image>>);

fn find_mirror(image: Extract<Option<Res<MirrorImage>>>, mut mirror: ResMut<Mirror>) {
    mirror.0 = image.as_ref().map(|image| image.0.id());
}

/// The mirror's picture, if there is one.
#[derive(bevy::ecs::system::SystemParam)]
struct Mirrored<'w> {
    mirror: Res<'w, Mirror>,
    images: Res<'w, RenderAssets<GpuImage>>,
}

impl Mirrored<'_> {
    fn view(&self) -> Option<&wgpu::TextureView> {
        self.mirror.0.and_then(|image| self.images.get(image)).map(|image| &*image.texture_view)
    }
}

impl Marker {
    fn new(device: &wgpu::Device) -> Self {
        let texture = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false },
            count: None,
        };
        let (flat, array) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gpu time"),
            entries: &[
                texture(0, wgpu::TextureSampleType::Float { filterable: false }, flat),
                texture(1, wgpu::TextureSampleType::Depth, flat),
                texture(2, wgpu::TextureSampleType::Depth, array),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture(4, wgpu::TextureSampleType::Float { filterable: false }, flat),
                texture(5, wgpu::TextureSampleType::Float { filterable: false }, flat),
            ],
        });
        let empty = |format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("gpu time"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&default())
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu time"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("gpu time"),
            bind_group_layouts: &[Some(&layout)],
            ..default()
        });
        Self {
            pipeline: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("gpu time"),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: None,
                compilation_options: default(),
                cache: None,
            }),
            layout,
            sum: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("gpu time"),
                size: 4,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            no_depth: empty(wgpu::TextureFormat::Depth32Float),
            no_color: empty(wgpu::TextureFormat::Rgba8Unorm),
            queries: (0..RING)
                .map(|_| {
                    device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("gpu time"),
                        ty: wgpu::QueryType::Timestamp,
                        count: MARKS as u32 * 2,
                    })
                })
                .collect(),
            frame: 0,
            active: None,
        }
    }

    fn mark(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        index: usize,
        view: View,
        mirror: Option<&wgpu::TextureView>,
    ) {
        let (target, prepass, shadows, corners) = view;
        let corners = corners.map(|made| &*made.screen_space_ambient_occlusion_texture.default_view);
        let depth: &wgpu::TextureView = match prepass.and_then(|prepass| prepass.depth_only_view()) {
            Some(depth) => depth,
            None => &self.no_depth,
        };
        let entry =
            |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gpu time"),
            layout: &self.layout,
            entries: &[
                entry(0, target.main_texture_view()),
                entry(1, depth),
                entry(2, &shadows.directional_light_depth_texture_view),
                wgpu::BindGroupEntry { binding: 3, resource: self.sum.as_entire_binding() },
                entry(4, corners.unwrap_or(&self.no_color)),
                entry(5, mirror.unwrap_or(&self.no_color)),
            ],
        });
        let first = index as u32 * 2;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("gpu time"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.queries[self.frame % RING],
                beginning_of_pass_write_index: Some(first),
                end_of_pass_write_index: Some(first + 1),
            }),
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
}

fn start(
    mut marker: ResMut<Marker>,
    times: Res<GpuTimes>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    views: Query<View>,
    mirrored: Mirrored,
) {
    marker.active = None;
    // Not locked any longer than this: `submit` hands out older results, which takes the lock too.
    let (on, stretch) = {
        let mut shared = times.0.lock().unwrap();
        shared.faults.asked += shared.on as usize;
        (shared.on, shared.stretch)
    };
    // With two cameras it wouldn't be clear whose time is measured.
    let (true, Ok(view)) = (on, views.single()) else { return };
    marker.active = Some(stretch);
    marker.frame += 1;
    let mut encoder = device.wgpu_device().create_command_encoder(&default());
    marker.mark(device.wgpu_device(), &mut encoder, 0, view, mirrored.view());
    queue.submit([encoder.finish()]);
}

fn mark<const INDEX: usize>(marker: Res<Marker>, view: Query<View>, mirrored: Mirrored, mut context: RenderContext) {
    if let (Some(_), Ok(view)) = (marker.active, view.single()) {
        let device = context.render_device().wgpu_device().clone();
        marker.mark(&device, context.command_encoder(), INDEX, view, mirrored.view());
    }
}

/// The last mark, after everything else was handed to the card. Not in it: the copy to the screen, which only
/// reads the finished picture.
fn finish(
    marker: Res<Marker>,
    times: Res<GpuTimes>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    view: Query<View>,
    joined: Query<&ViewTarget, With<Joining>>,
    mirrored: Mirrored,
) {
    let (Some(stretch), Ok(mut view)) = (marker.active, view.single()) else { return };
    // The last picture may be another camera's, built out of what this one drew.
    if let Ok(finished) = joined.single() {
        view.0 = finished;
    }
    let device = device.wgpu_device();
    let size = MARKS as u64 * 2 * 8;
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu time"),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let resolved = buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let mut encoder = device.create_command_encoder(&default());
    marker.mark(device, &mut encoder, MARKS - 1, view, mirrored.view());
    encoder.resolve_query_set(&marker.queries[marker.frame % RING], 0..MARKS as u32 * 2, &resolved, 0);
    encoder.copy_buffer_to_buffer(&resolved, 0, &read, 0, size);
    queue.submit([encoder.finish()]);

    let (times, period, number) = (times.clone(), queue.get_timestamp_period(), marker.frame);
    read.clone().slice(..).map_async(wgpu::MapMode::Read, move |result| {
        let range = result.ok().and_then(|()| read.slice(..).get_mapped_range().ok());
        let ticks: Option<Vec<u64>> =
            range.map(|range| range.chunks_exact(8).map(|t| u64::from_le_bytes(t.try_into().unwrap())).collect());
        let mut shared = times.0.lock().unwrap();
        if shared.stretch != stretch {
            return;
        }
        let Some(ticks) = ticks else {
            shared.faults.unread += 1;
            return;
        };
        let missing = missing(&ticks);
        match split(&ticks, period) {
            Some(parts) => {
                shared.times.push(parts);
                let ended = shared.ended.replace((number, ticks[MARKS * 2 - 1]));
                let gap =
                    ended.filter(|(before, _)| before + 1 == number).and_then(|(_, end)| gap(end, &ticks, period));
                shared.between.extend(gap);
            }
            None if missing.contains(&true) => {
                shared.faults.missing.iter_mut().zip(missing).for_each(|(all, one)| *all += one as usize);
            }
            None => shared.faults.impossible += 1,
        }
    });
}

/// Which marks have no end. A Mac writes the highest number there when it couldn't take the time.
fn missing(ticks: &[u64]) -> [bool; MARKS] {
    std::array::from_fn(|mark| matches!(ticks[mark * 2 + 1], 0 | u64::MAX))
}

/// Milliseconds between the ends of the marks. `ticks` has the start and end of each. `None` if they can't be true:
/// some drivers leave a mark out or let time run backwards.
fn split(ticks: &[u64], period: f32) -> Option<[f32; PARTS.len()]> {
    let ends: Vec<u64> = ticks.chunks_exact(2).map(|mark| mark[1]).collect();
    let mut parts = [0.0; PARTS.len()];
    for (part, pair) in parts.iter_mut().zip(ends.windows(2)) {
        if pair[0] == 0 || pair[1] < pair[0] || pair[1] == u64::MAX {
            return None;
        }
        *part = (pair[1] - pair[0]) as f32 * period / 1e6;
    }
    // A picture that took ten seconds, or no time at all, is a broken timer too.
    let sum = parts.iter().sum::<f32>();
    (sum > 0.0 && sum < 10_000.0).then_some(parts)
}

/// Milliseconds from `end` of the picture before to the first mark of this one, if the card took both times.
fn gap(end: u64, ticks: &[u64], period: f32) -> Option<f32> {
    let start = Some(ticks[0]).filter(|start| !matches!(start, 0 | &u64::MAX))?;
    // Two pictures can overlap a little. That is no time in between.
    Some(start.saturating_sub(end) as f32 * period / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_between_the_ends_of_marks() {
        let ticks: Vec<u64> = (1..=MARKS as u64).flat_map(|i| [i * 1_000_000 - 5, i * 1_000_000]).collect();
        assert_eq!(split(&ticks, 1.0), Some([1.0; PARTS.len()]));
        assert_eq!(split(&ticks, 2.0), Some([2.0; PARTS.len()]));
    }

    #[test]
    fn the_time_between_two_pictures_is_never_below_zero() {
        let next = [5_000_000, 6_000_000];
        assert_eq!(gap(3_000_000, &next, 1.0), Some(2.0));
        assert_eq!(gap(5_500_000, &next, 1.0), Some(0.0));
        assert_eq!(gap(3_000_000, &[0, 6_000_000], 1.0), None);
        assert_eq!(gap(3_000_000, &[u64::MAX, 6_000_000], 1.0), None);
    }

    #[test]
    fn impossible_times_are_refused() {
        let mut ticks: Vec<u64> = (1..=MARKS as u64 * 2).collect();
        ticks[5] = 0;
        assert_eq!(split(&ticks, 1.0), None);
        assert_eq!(missing(&ticks), [false, false, true, false, false, false]);
        ticks[5] = u64::MAX;
        assert_eq!(split(&ticks, 1.0), None);
        assert!(missing(&ticks)[2]);
        assert_eq!(split(&[0; MARKS * 2], 1.0), None);
        assert_eq!(split(&[7; MARKS * 2], 1.0), None, "a clock that stands still");
    }
}
