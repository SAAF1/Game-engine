//! A wind's sea has over a hundred waves, too many to add up again for every pixel. So the GPU adds them up once
//! per picture, on a grid of points that covers only the view, and the pixels read the water between the points.
//!
//! The points lie on spokes around the eye. Every pixel looks along one spoke, so the first water it meets can be
//! looked up: `climbs` in `view_grid.wesl` holds how steeply a line from the eye climbs to the highest water up to
//! each ring, which only ever grows. Between the points the water is a smooth curve through their heights and
//! slopes, which can be ten times coarser than triangles for the same error.

use super::{
    grid::View,
    sea::{MAX_WAVES, Swell, WaveTerm},
};
use bevy::{
    asset::{RenderAssetUsages, embedded_asset, load_embedded_asset},
    core_pipeline::schedule::camera_driver,
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        camera::ExtractedCamera,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{storage_buffer_sized, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderGraph, RenderQueue},
        storage::{GpuShaderBuffer, ShaderBuffer},
    },
};
use std::f32::consts::{PI, TAU};

/// The same number, divided by 4, is in both shaders.
const MOST_RINGS: usize = 8192;
/// The GPU's buffers have room for this many.
const MOST_POINTS: usize = 1_400_000;
const POINT_BYTES: u64 = 32;
/// Near rings leave out spokes: every other one, or up to 15 of 16.
const HALVINGS: usize = 4;
/// Beyond the horizon for any camera up to 100 m high.
const EDGE: f32 = 40_000.0;
/// Close by, the water between the points may be off by this much, in metres. Gate 5 allows 0.05.
const NEAR_ERROR: f32 = 0.045;
/// Far away, by this many pixels. Gate 5 allows 1.
const FAR_ERROR: f32 = 0.65;
/// From here on, in metres. Gate 5 changes from one to the other at 150 m.
const FAR: f32 = 130.0;

/// Where the points are for one view.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct GridTerms {
    /// Distance of each ring from the eye, four to a vector because uniforms are packed that way.
    radii: [Vec4; MOST_RINGS / 4],
    eye: Vec3,
    level: f32,
    /// A direction near the middle of the view, along x and z.
    ahead: Vec2,
    /// Of the first spoke, counted from `ahead`.
    first_angle: f32,
    /// Between two spokes.
    step: f32,
    /// Rings before this one lie outside the view.
    first_ring: u32,
    rings: u32,
    spokes: u32,
    waves: u32,
    /// Rings before these use every 2nd, 4th, 8th and 16th spoke.
    sparse: UVec4,
    /// Angle covered by one pixel of the picture that is drawn.
    pixel: f32,
    /// 1 if the eye is above water, or else -1.
    side: f32,
    /// Highest the chop can add to the water between the points.
    chop: f32,
}

impl Default for GridTerms {
    fn default() -> Self {
        Self {
            radii: [Vec4::ZERO; MOST_RINGS / 4],
            eye: Vec3::ZERO,
            level: 0.0,
            ahead: Vec2::X,
            first_angle: 0.0,
            step: 1.0,
            first_ring: 0,
            rings: 0,
            spokes: 0,
            waves: 0,
            sparse: UVec4::ZERO,
            pixel: 0.0,
            side: 1.0,
            chop: 0.0,
        }
    }
}

/// The share of a wave that points `spacing` apart still draw. The shader has the same.
fn drawn_share(k: f32, spacing: f32) -> f32 {
    let x = (k * spacing - 2.0).clamp(0.0, 1.0);
    1.0 - x * x * (3.0 - 2.0 * x)
}

/// How far apart points may be for an error, for one sea.
#[derive(Clone, Debug)]
pub struct Spacings(Vec<(f32, f32)>);

impl Spacings {
    pub fn new(swell: &Swell) -> Self {
        let waves = swell.terms(eng_core::DVec3::ZERO, 0.0);
        let waves = &waves[..swell.real];
        // Water bunches up at crests, and squeezes the short waves there.
        let bunched = (waves.iter().map(|w| (w.k * w.sideways).powi(2)).sum::<f32>() / 2.0).sqrt();
        let squeezed = 1.0 / (1.0 - 3.5 * bunched).max(0.4);
        let error = |spacing: f32| {
            let off = |w: &WaveTerm| {
                // What a cubic curve misses of a wave, and all of a wave that isn't drawn.
                let (missed, drawn) = (3.0 * (w.k * squeezed * spacing).powi(4) / 384.0, drawn_share(w.k, spacing));
                w.amplitude * (drawn * missed.min(1.0) + 0.7 * (1.0 - drawn))
            };
            // Hardly any sum of many waves is further off than this many standard deviations.
            4.5 * (waves.iter().map(|w| off(w).powi(2)).sum::<f32>() / 2.0).sqrt()
        };
        let mut worst = 0f32;
        Self(
            (0..90)
                .map(|i| 1.1f32.powi(i))
                .map(|spacing| {
                    worst = worst.max(error(spacing));
                    (spacing, worst)
                })
                .collect(),
        )
    }

    /// The error of points `spacing` apart in one direction.
    fn error(&self, spacing: f32) -> f32 {
        let place = spacing.max(1.0).log(1.1);
        let i = (place as usize).min(self.0.len() - 2);
        let (from, to) = (self.0[i].1, self.0[i + 1].1);
        from + (to - from) * (place - i as f32).min(1.0)
    }

    /// The other way round.
    fn within(&self, error: f32) -> f32 {
        let fits = self.0.partition_point(|(_, e)| *e <= error).max(1);
        let (spacing, e) = self.0[fits - 1];
        match self.0.get(fits) {
            Some((next, more)) if *more > e => spacing + (next - spacing) * ((error - e) / (more - e)).clamp(0.0, 1.0),
            _ => spacing,
        }
    }
}

impl GridTerms {
    /// `lines` is the height of the picture in pixels.
    pub fn new(view: &View, swell: &Swell, spacings: &Spacings, lines: f32) -> Self {
        // Coarser until there is room. Steps and not a smooth change, so that the points stay where they are
        // while the camera only turns.
        (0..100)
            .map(|i| Self::with_error(view, swell, spacings, lines, 1.1f32.powi(i)))
            .find_map(|grid| grid)
            .unwrap_or_default()
    }

    fn with_error(view: &View, swell: &Swell, spacings: &Spacings, lines: f32, coarser: f32) -> Option<Self> {
        // What is in view: from the steepest ray to the flattest.
        let up = view.eye.y - view.sea_level;
        let chop = swell.chop.as_ref().map_or(0.0, |chop| 5.0 * chop.variances()[0].sqrt() as f32);
        let reach = swell.height * 1.3 + chop + 0.1;
        let (mut nearest, mut furthest) = (0.0, EDGE);
        if up.abs() > reach {
            let falls = |ray: &Vec3| -ray.y * up.signum() / ray.xz().length().max(1e-6);
            let steepest = view.rays.iter().map(falls).fold(f32::MIN, f32::max);
            let flattest = view.rays.iter().map(falls).fold(f32::MAX, f32::min);
            if !view.sees_pole && steepest > 0.0 {
                nearest = 0.9 * (up.abs() - reach) / steepest;
            }
            if flattest > 0.0 {
                furthest = (1.1 * (up.abs() + reach) / flattest).min(EDGE);
            }
        }
        let error = |r: f32| coarser * if r < FAR { NEAR_ERROR } else { FAR_ERROR * view.pixel * r };
        // The furthest rings need the most spokes. There, half of the error is for the gaps between spokes.
        let samples = (0..200).map(|i| EDGE.powf(i as f32 / 199.0)).filter(|r| *r < furthest);
        let across = samples.map(|r| spacings.within(0.5 * error(r)) / r).fold(0.1, f32::min);
        // A whole number of spokes makes a full turn, and again in steps. So spokes stay where they are too.
        const WHOLE: f32 = (1 << HALVINGS) as f32;
        let in_a_turn = (1.1f32.powf((TAU / across).log(1.1).ceil()) / WHOLE).ceil() * WHOLE;
        let step = TAU / in_a_turn;
        let mut radii = vec![0f32];
        while *radii.last().unwrap() < EDGE {
            let r = *radii.last().unwrap();
            // The second is for foam and light, which are only mixed evenly between points.
            let left = error(r) - spacings.error(r * step * Self::stride(r, step, spacings, error(r)));
            let gap = spacings.within(left).min(coarser * (2.0 + r / 80.0));
            radii.push((r + gap).min(EDGE));
            if radii.len() > MOST_RINGS {
                return None;
            }
        }
        let first_ring = radii.partition_point(|r| *r <= nearest).saturating_sub(1);
        let rings = (radii.partition_point(|r| *r < furthest) + 1).min(radii.len());

        let angle = |ray: Vec3| ray.z.atan2(ray.x);
        let middle = angle(view.rays[0]);
        let away = |ray: &Vec3| (angle(*ray) - middle + PI).rem_euclid(TAU) - PI;
        let half = view.rays.iter().map(|ray| away(ray).abs()).fold(0.0, f32::max) * 1.02;
        let all_around = view.sees_pole || half > 0.9 * PI;
        let half_count = ((half / step + 2.0) / WHOLE).ceil() * WHOLE;
        let (first_angle, spokes) = if all_around || 2.0 * half_count >= in_a_turn {
            (-PI, in_a_turn as usize + 1)
        } else {
            (-half_count * step, 2 * half_count as usize + 1)
        };
        if spokes * rings > MOST_POINTS {
            return None;
        }
        let ahead = Vec2::from_angle((middle / step).round() * step);
        let sparse = std::array::from_fn(|i| {
            let stride = (2 << i) as f32;
            radii.partition_point(|r| Self::stride(*r, step, spacings, error(*r)) >= stride) as u32
        });
        let sparse = UVec4::from_array(sparse);
        let last = *radii.last().unwrap();
        radii.resize(MOST_RINGS, last);
        Some(Self {
            radii: std::array::from_fn(|i| Vec4::from_slice(&radii[i * 4..i * 4 + 4])),
            eye: view.eye,
            level: view.sea_level,
            ahead,
            first_angle,
            step,
            first_ring: first_ring as u32,
            rings: rings as u32,
            spokes: spokes as u32,
            waves: swell.real as u32,
            sparse,
            pixel: view.pixel * 1080.0 / lines.max(1.0),
            side: 1.0,
            chop: 0.0,
        })
    }

    /// How many spokes further the next one is that a ring at `r` uses.
    fn stride(r: f32, step: f32, spacings: &Spacings, error: f32) -> f32 {
        // Foam and light are only mixed evenly between points, so not too far apart.
        let fits =
            |stride: &f32| r * step * stride < 2.0 + r / 80.0 && spacings.error(r * step * stride) <= 0.3 * error;
        (1..=HALVINGS as i32).rev().map(|i| 2f32.powi(i)).find(fits).unwrap_or(1.0)
    }

    pub fn see(&mut self, above_water: bool, chop: f32) {
        (self.side, self.chop) = (if above_water { 1.0 } else { -1.0 }, chop);
    }

    /// Whether there is anything to draw it from.
    pub fn exists(&self) -> bool {
        self.rings > 0
    }

    #[cfg(test)]
    fn count(&self) -> u32 {
        let stride = |ring: u32| 1 << self.sparse.to_array().iter().filter(|before| ring < **before).count();
        (self.first_ring..self.rings).map(|ring| self.spokes.div_ceil(stride(ring))).sum()
    }
}

/// What the GPU needs to work out the next picture's points.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct ViewGrid {
    pub place: GridTerms,
    pub waves: [WaveTerm; MAX_WAVES],
    pub points: Handle<ShaderBuffer>,
    pub climbs: Handle<ShaderBuffer>,
    pub motions: Handle<ShaderBuffer>,
}

impl ViewGrid {
    /// A sea written by hand has so few waves that it doesn't need this, and only gets the smallest buffers.
    pub fn new(needed: bool, buffers: &mut Assets<ShaderBuffer>) -> Self {
        let mut buffer = |bytes: u64| {
            let count = if needed { MOST_POINTS as u64 } else { 1 };
            buffers.add(ShaderBuffer::with_size(count * bytes, RenderAssetUsages::RENDER_WORLD))
        };
        let (points, climbs, motions) = (buffer(POINT_BYTES), buffer(8), buffer(16));
        Self { place: GridTerms::default(), waves: [WaveTerm::default(); MAX_WAVES], points, climbs, motions }
    }
}

pub struct ViewGridPlugin;

impl Plugin for ViewGridPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "view_grid.wesl");
        app.add_plugins(ExtractResourcePlugin::<ViewGrid>::default());
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(RenderStartup, start).add_systems(RenderGraph, work_out.before(camera_driver));
    }
}

#[derive(Resource)]
struct Steps {
    layout: BindGroupLayoutDescriptor,
    points: CachedComputePipelineId,
    climbs: CachedComputePipelineId,
}

fn start(mut commands: Commands, assets: Res<AssetServer>, pipelines: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "view_grid",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<GridTerms>(false),
                uniform_buffer::<[WaveTerm; MAX_WAVES]>(false),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let shader = load_embedded_asset!(&*assets, "view_grid.wesl");
    let step = |name: &'static str| {
        pipelines.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(name.into()),
            layout: vec![layout.clone()],
            shader: shader.clone(),
            entry_point: Some(name.into()),
            ..default()
        })
    };
    let (points, climbs) = (step("work_out_points"), step("work_out_climbs"));
    commands.insert_resource(Steps { layout, points, climbs });
}

fn work_out(
    mut context: RenderContext,
    grid: Option<Res<ViewGrid>>,
    steps: Res<Steps>,
    pipelines: Res<PipelineCache>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
    cameras: Query<(), With<ExtractedCamera>>,
) {
    let Some(grid) = grid.filter(|grid| grid.place.exists() && !cameras.is_empty()) else { return };
    let [Some(points), Some(climbs), Some(motions)] =
        [&grid.points, &grid.climbs, &grid.motions].map(|buffer| buffers.get(buffer))
    else {
        return;
    };
    let (Some(first), Some(second)) =
        (pipelines.get_compute_pipeline(steps.points), pipelines.get_compute_pipeline(steps.climbs))
    else {
        return;
    };
    let mut place = UniformBuffer::from(grid.place);
    place.write_buffer(context.render_device(), &queue);
    let mut waves = UniformBuffer::from(grid.waves);
    waves.write_buffer(context.render_device(), &queue);
    let group = context.render_device().create_bind_group(
        "view_grid",
        &pipelines.get_bind_group_layout(&steps.layout),
        &BindGroupEntries::sequential((
            &place,
            &waves,
            points.buffer.as_entire_buffer_binding(),
            climbs.buffer.as_entire_buffer_binding(),
            motions.buffer.as_entire_buffer_binding(),
        )),
    );
    let mut pass =
        context.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("view_grid"), ..default() });
    pass.set_bind_group(0, &group, &[]);
    pass.set_pipeline(first);
    let GridTerms { first_ring, rings, spokes, .. } = grid.place;
    pass.dispatch_workgroups((rings - first_ring).div_ceil(8), spokes.div_ceil(8), 1);
    pass.set_pipeline(second);
    pass.dispatch_workgroups(spokes.div_ceil(16), 1, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_ocean::SeaState;

    #[test]
    fn every_view_has_room() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap();
        let swell = Swell::new(&sea);
        let spacings = Spacings::new(&swell);
        for fov in [2.5f32, 5.0, 50.0, 90.0] {
            for (height, tilt) in [(0.0, 0.0), (3.0, 0.0), (18.0, -0.1), (70.0, -0.3), (70.0, -100.0), (1000.0, -1.0)] {
                let lens = PerspectiveProjection { fov: fov.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() };
                let place = Transform::from_xyz(5.0, height, 7.0).looking_to(Vec3::new(0.4, tilt, -1.0), Vec3::Y);
                let view = View::new(&place, &Projection::Perspective(lens), 0.0);
                let grid = GridTerms::new(&view, &swell, &spacings, 1080.0);
                let radii: Vec<f32> = grid.radii.iter().flat_map(|r| r.to_array()).collect();
                let seen = &radii[grid.first_ring as usize..grid.rings as usize];
                println!(
                    "{fov} degrees, {height} m up, tilt {tilt}: {:?} points, {} rings from {:.0} to {:.0} m, {} spokes, {:.1} m apart at the end",
                    grid.count(),
                    seen.len(),
                    seen[0],
                    seen.last().unwrap(),
                    grid.spokes,
                    grid.step * seen.last().unwrap()
                );
                assert!(grid.exists() && grid.rings as usize * grid.spokes as usize <= MOST_POINTS);
                assert!(seen.windows(2).all(|r| r[0] < r[1]), "{seen:?}");
            }
        }
    }
}
