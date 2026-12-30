//! A wind's sea has over a hundred waves, too many to add up again for every pixel. So the GPU adds them up once
//! per picture, on a grid of points that covers only the view, and the pixels read the water between the points.
//!
//! The points lie on spokes around the eye. Every pixel looks along one spoke, so the first water it meets can be
//! looked up: `climbs` in `view_grid.wesl` holds how steeply a line from the eye climbs to the highest water up to
//! each ring, which only ever grows. Between the points the water is a smooth curve through their heights and
//! slopes, which can be ten times coarser than triangles for the same error.

use super::{
    corners::CornerTerms,
    grid::View,
    kept::{self, Kept, KeptTerms, Plan, Reach},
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
            binding_types::{storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderGraph, RenderQueue},
        storage::{GpuShaderBuffer, ShaderBuffer},
    },
};
use eng_core::DVec3;
use std::{
    f32::consts::{PI, TAU},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

/// The same number, divided by 4, is in both shaders.
const MOST_RINGS: usize = 8192;
/// The GPU's buffers have room for this many.
const MOST_POINTS: usize = 1_400_000;
const POINT_BYTES: u64 = 32;
/// Near rings leave out spokes: every other one, or up to 15 of 16.
const HALVINGS: usize = 4;
/// Beyond the horizon for any camera up to 100 m high.
pub const EDGE: f32 = 40_000.0;
/// Close by, the water between the points may be off by this much, in metres. Gate 5 allows 0.05, and the mesh of
/// [`super::corners`] adds some.
const NEAR_ERROR: f32 = 0.027;
/// Far away, by this many pixels. Gate 5 allows 3.
const FAR_ERROR: f32 = 0.65;
/// The same in a wide view, where crests move by less than through a spyglass. Gate 5 asks for 3.
const FAR_ERROR_WIDE: f32 = 0.95;
/// Of the height of the picture, for a lens of 35 degrees.
const WIDE: f32 = 0.63 / 1080.0;
/// From here on, in metres. Gate 5 changes from one to the other at 50 m.
const FAR: f32 = 54.0;
/// And from here on also through a spyglass. Gate 5 counts in pixels beyond 150 m.
const FAR_FOR_ALL: f32 = 130.0;

/// See [`GridTerms::too_rough`].
pub const TOO_ROUGH: f32 = 3.2;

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
    pub rises: super::rise::RiseTerms,
    /// Only the mesh reads these, so `view_grid.wesl` leaves them out. It finds their rings in `climbs`.
    pub corners: CornerTerms,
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
            rings: 0,
            spokes: 0,
            waves: 0,
            sparse: UVec4::ZERO,
            pixel: 0.0,
            side: 1.0,
            chop: 0.0,
            rises: default(),
            corners: default(),
        }
    }
}

/// The share of a wave that points `spacing` apart still draw. The shader has the same.
fn drawn_share(k: f32, spacing: f32) -> f32 {
    let x = (k * spacing - 2.0).clamp(0.0, 1.0);
    1.0 - x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
thread_local! {
    /// How often [`Spacings`] was asked, which is nearly all of the work.
    static LOOKED_UP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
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
        #[cfg(test)]
        LOOKED_UP.set(LOOKED_UP.get() + 1);
        let place = spacing.max(1.0).log(1.1);
        let i = (place as usize).min(self.0.len() - 2);
        let (from, to) = (self.0[i].1, self.0[i + 1].1);
        from + (to - from) * (place - i as f32).min(1.0)
    }

    /// The other way round.
    fn within(&self, error: f32) -> f32 {
        #[cfg(test)]
        LOOKED_UP.set(LOOKED_UP.get() + 1);
        let fits = self.0.partition_point(|(_, e)| *e <= error).max(1);
        let (spacing, e) = self.0[fits - 1];
        match self.0.get(fits) {
            Some((next, more)) if *more > e => spacing + (next - spacing) * ((error - e) / (more - e)).clamp(0.0, 1.0),
            _ => spacing,
        }
    }
}

/// Distances at which [`Layout`] knows how many rings it takes to get there. They grow with the distance.
const SAMPLES: usize = 256;

/// Where rings and spokes go for one lens and one sea, if they may be off by this much more than wanted.
///
/// The rings are laid out from the eye to the horizon, whichever part of that is in view. So they stay where they
/// are while the camera turns.
struct Layout<'a> {
    spacings: &'a Spacings,
    pixel: f32,
    /// How far off points may be beyond [`FAR`], in pixels.
    far: f32,
    coarser: f32,
    step: f32,
    /// How many rings it takes to reach each distance.
    counts: [f32; SAMPLES + 1],
}

impl<'a> Layout<'a> {
    fn distance(sample: usize) -> f32 {
        EDGE * ((sample as f32 / SAMPLES as f32 * 9.0).exp() - 1.0) / (9f32.exp() - 1.0)
    }

    fn new(spacings: &'a Spacings, (pixel, far): (f32, f32), furthest: f32, coarser: f32) -> Self {
        let mut layout = Self { spacings, pixel, far, coarser, step: 0.0, counts: [0.0; SAMPLES + 1] };
        // The furthest rings need the most spokes. There, half of the error is for the gaps between spokes.
        let samples = (1..=SAMPLES).map(Self::distance).filter(|r| *r < furthest);
        let across = samples.map(|r| spacings.within(0.5 * layout.error(r)) / r).fold(0.1, f32::min);
        // A whole number of spokes makes a full turn, and again in steps. So spokes stay where they are too.
        layout.step = TAU / ((1.1f32.powf((TAU / across).log(1.1).ceil()) / WHOLE).ceil() * WHOLE);
        for i in 0..SAMPLES {
            let (from, to) = (Self::distance(i), Self::distance(i + 1));
            layout.counts[i + 1] = layout.counts[i] + (to - from) / layout.gap((from + to) / 2.0);
        }
        layout
    }

    fn error(&self, r: f32) -> f32 {
        let far = self.coarser * self.far * self.pixel * r;
        // Through a spyglass a pixel is still less than that there.
        match r {
            ..FAR => NEAR_ERROR,
            ..FAR_FOR_ALL => far.max(NEAR_ERROR),
            _ => far,
        }
    }

    /// How far apart rings are.
    fn gap(&self, r: f32) -> f32 {
        let left = self.error(r) - self.spacings.error(r * self.step * self.stride(r));
        // The second is for foam and light, which are only mixed evenly between points.
        self.spacings.within(left).min(self.coarser * (2.0 + r / 80.0))
    }

    /// How many spokes further the next one is that a ring at `r` uses.
    fn stride(&self, r: f32) -> f32 {
        // Foam and light are only mixed evenly between points, so not too far apart.
        let fits = |stride: &f32| {
            let across = r * self.step * stride;
            across < 2.0 + r / 80.0 && self.spacings.error(across) <= 0.3 * self.error(r)
        };
        (1..=HALVINGS as i32).rev().map(|i| 2f32.powi(i)).find(fits).unwrap_or(1.0)
    }

    /// How many rings it takes to reach `r`.
    fn count(&self, r: f32) -> f32 {
        let i = (1..SAMPLES).find(|i| Self::distance(*i) >= r).unwrap_or(SAMPLES);
        let (from, to) = (Self::distance(i - 1), Self::distance(i));
        let share = ((r - from) / (to - from)).clamp(0.0, 1.0);
        self.counts[i - 1] + (self.counts[i] - self.counts[i - 1]) * share
    }

    /// The first and the last ring that are needed, counted from the eye.
    fn between(&self, nearest: f32, furthest: f32) -> (usize, usize) {
        ((self.count(nearest) as usize).saturating_sub(1), self.count(furthest).ceil() as usize + 1)
    }

    fn radii(&self, (first, last): (usize, usize)) -> Vec<f32> {
        let mut i = 1;
        let mut radii: Vec<f32> = (first..=last)
            .map(|ring| {
                while i < SAMPLES && self.counts[i] < ring as f32 {
                    i += 1;
                }
                let (from, to) = (self.counts[i - 1], self.counts[i]);
                let share = ((ring as f32 - from) / (to - from)).clamp(0.0, 1.0);
                Self::distance(i - 1) + (Self::distance(i) - Self::distance(i - 1)) * share
            })
            .collect();
        // Beyond the edge they would all lie on it.
        radii.dedup();
        radii
    }
}

/// So that every ring can leave out spokes and still has the first and the last one.
const WHOLE: f32 = (1 << HALVINGS) as f32;

impl GridTerms {
    /// `lines` is the height of the picture in pixels.
    pub fn new(view: &View, swell: &Swell, spacings: &Spacings, lines: f32, fine: bool) -> Self {
        let far = if view.pixel > WIDE && !fine { FAR_ERROR_WIDE } else { FAR_ERROR };
        Self::and_coarser(view, swell, spacings, lines, far).0
    }

    /// How many times coarser than wanted the points are through a strong spyglass, for lack of room. Seas up to
    /// [`TOO_ROUGH`] passed gate 5 there, and of three above it, one did.
    pub fn too_rough(swell: &Swell, spacings: &Spacings) -> f32 {
        let lens = PerspectiveProjection { fov: 2.5f32.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() };
        let view = View::new(&Transform::from_xyz(0.0, 18.0, 0.0), &Projection::Perspective(lens), 0.0);
        Self::and_coarser(&view, swell, spacings, 1080.0, FAR_ERROR).1
    }

    /// Also returns how much coarser it is than wanted, because there is only so much room.
    fn and_coarser(view: &View, swell: &Swell, spacings: &Spacings, lines: f32, far: f32) -> (Self, f32) {
        // What is in view: from the steepest ray to the flattest.
        let up = view.eye.y - view.sea_level;
        let chop = swell.chop.as_ref().map_or(0.0, |chop| 5.0 * chop.variances()[0].sqrt() as f32);
        let reach = (swell.height * 1.3 + chop + 0.1).max(view.shore_waves);
        let (mut nearest, mut furthest) = (0.0, EDGE);
        if up.abs() > reach {
            let [steepest, flattest] = view.falls(-up.signum());
            if steepest > 0.0 {
                nearest = 0.9 * (up.abs() - reach) / steepest;
            }
            if flattest > 0.0 {
                furthest = (1.1 * (up.abs() + reach) / flattest).min(EDGE);
            }
        }
        let angle = |ray: Vec3| ray.z.atan2(ray.x);
        let middle = angle(view.rays[0]);
        let away = |ray: &Vec3| (angle(*ray) - middle + PI).rem_euclid(TAU) - PI;
        let half = view.rays.iter().map(|ray| away(ray).abs()).fold(0.0, f32::max) * 1.02;
        let all_around = view.sees_pole || half > 0.9 * PI;
        let first_and_count = |step: f32| {
            let in_a_turn = (TAU / step).round();
            let half_count = ((half / step + 2.0) / WHOLE).ceil() * WHOLE;
            if all_around || 2.0 * half_count >= in_a_turn {
                (-PI, in_a_turn as usize + 1)
            } else {
                (-half_count * step, 2 * half_count as usize + 1)
            }
        };
        // Coarser until there is room, in steps and not smoothly, so that the points stay where they are while the
        // camera only turns.
        let layout = |i: i32| Layout::new(spacings, (view.pixel, far), furthest, 1.1f32.powi(i));
        let fits = |layout: &Layout| {
            let (first, last) = layout.between(nearest, furthest);
            let rings = last - first + 1;
            rings <= MOST_RINGS && rings * first_and_count(layout.step).1 <= MOST_POINTS
        };
        let mut best = layout(0);
        if !fits(&best) {
            let (mut too_fine, mut enough) = (0, 128);
            best = layout(enough);
            while enough - too_fine > 1 {
                let middle = layout((too_fine + enough) / 2);
                if fits(&middle) {
                    (enough, best) = ((too_fine + enough) / 2, middle);
                } else {
                    too_fine = (too_fine + enough) / 2;
                }
            }
        }
        let mut radii = best.radii(best.between(nearest, furthest));
        let (first_angle, spokes) = first_and_count(best.step);
        // Rings before the first distance at which a stride no longer fits.
        let sparse: [u32; HALVINGS] = std::array::from_fn(|i| {
            let fits = |r: &f32| *r < furthest && best.stride(*r) >= (2 << i) as f32;
            let until = (1..=SAMPLES).map(Layout::distance).take_while(fits).last().unwrap_or(0.0);
            radii.partition_point(|ring| *ring <= until) as u32
        });
        let rings = radii.len();
        radii.resize(MOST_RINGS, radii[rings - 1]);
        let grid = Self {
            radii: std::array::from_fn(|i| Vec4::from_slice(&radii[i * 4..i * 4 + 4])),
            eye: view.eye,
            level: view.sea_level,
            ahead: Vec2::from_angle((middle / best.step).round() * best.step),
            first_angle,
            step: best.step,
            rings: rings as u32,
            spokes: spokes as u32,
            waves: swell.real as u32,
            sparse: UVec4::from_array(sparse),
            pixel: view.pixel * 1080.0 / lines.max(1.0),
            side: 1.0,
            chop: 0.0,
            rises: default(),
            corners: default(),
        };
        (grid, best.coarser)
    }

    pub fn see(&mut self, above_water: bool, chop: f32) {
        (self.side, self.chop) = (if above_water { 1.0 } else { -1.0 }, chop);
    }

    /// Decides what to work out of the waves in this view, see [`kept`]. `origin` is Bevy's (0, 0, 0), and
    /// `lens` the height of the picture in radians.
    pub fn plan(&self, kept: &mut Kept, origin: DVec3, waves: &[WaveTerm], time: f64, lens: f32) -> Option<Plan> {
        let rings: Vec<_> =
            (self.radii().enumerate()).map(|(i, r)| (r, r * self.step * self.stride(i as u32) as f32)).collect();
        let half = (self.spokes - 1) as f32 * self.step / 2.0;
        let reach = Reach { rings: &rings, middle: self.ahead.to_angle() + self.first_angle + half, half, lens };
        kept.plan(&reach, self.eye.as_dvec3() + origin, origin, waves, time)
    }

    /// Distance of each ring from the eye.
    pub fn radii(&self) -> impl Iterator<Item = f32> {
        self.radii.iter().flat_map(|r| r.to_array()).take(self.rings as usize)
    }

    pub fn spokes(&self) -> u32 {
        self.spokes
    }

    pub fn eye(&self) -> Vec3 {
        self.eye
    }

    /// How many spokes after the first one a direction lies, given as an angle from x to z. It counts on from
    /// `near`, so that directions on both sides of it don't end up a full turn apart.
    pub fn turn(&self, near: f32, angle: f32) -> f32 {
        let middle = (near - self.ahead.to_angle() + PI).rem_euclid(TAU) - PI;
        (middle + angle - near - self.first_angle) / self.step
    }

    /// Angle between two spokes.
    pub fn step(&self) -> f32 {
        self.step
    }

    /// The shader has the same.
    fn stride(&self, ring: u32) -> u32 {
        1 << self.sparse.to_array().iter().filter(|before| ring < **before).count()
    }

    /// Whether there is anything to draw it from.
    pub fn exists(&self) -> bool {
        self.rings > 0
    }

    /// Where some of the points are, and how far from the eye.
    #[cfg(test)]
    pub fn places(&self, rings: usize, spokes: usize) -> impl Iterator<Item = (Vec2, f32)> {
        let radii = self.radii.iter().flat_map(|r| r.to_array()).take(self.rings as usize).step_by(rings);
        radii.flat_map(move |r| {
            let angles = (0..self.spokes).step_by(spokes).map(|i| self.first_angle + i as f32 * self.step);
            angles.map(move |angle| (self.eye.xz() + r * self.ahead.rotate(Vec2::from_angle(angle)), r))
        })
    }

    #[cfg(test)]
    pub fn count(&self) -> u32 {
        (0..self.rings).map(|ring| self.spokes.div_ceil(self.stride(ring))).sum()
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
    /// The points are already there, from an earlier picture.
    pub worked_out: bool,
    /// Whether rays are followed to the points. Otherwise nobody asks how steeply a line climbs to them.
    pub traced: bool,
    /// The rings of [`super::corners`]. No picture needs both them and the climbs, so they take the same place.
    pub corners: Arc<Vec<Vec2>>,
    /// What to do for the waves that are kept. Without it, all of them are added up for every point.
    pub plan: Option<Arc<Plan>>,
    nodes: Handle<ShaderBuffer>,
    sums: Handle<ShaderBuffer>,
    /// Set when a picture's plan was not carried out, so that the next has to start afresh.
    missed: Arc<AtomicBool>,
}

impl ViewGrid {
    /// A sea written by hand has so few waves that it doesn't need this, and only gets the smallest buffers.
    pub fn new(needed: bool, buffers: &mut Assets<ShaderBuffer>) -> Self {
        let mut sized = |bytes: u64| {
            let bytes = if needed { bytes } else { POINT_BYTES };
            buffers.add(ShaderBuffer::with_size(bytes, RenderAssetUsages::RENDER_WORLD))
        };
        let [points, climbs, motions, sums] = [POINT_BYTES, 8, 16, 8].map(|bytes| sized(MOST_POINTS as u64 * bytes));
        let nodes = sized(kept::buffer_bytes());
        let (place, waves) = (GridTerms::default(), [WaveTerm::default(); MAX_WAVES]);
        Self {
            place,
            waves,
            points,
            climbs,
            motions,
            worked_out: false,
            traced: true,
            corners: default(),
            plan: None,
            nodes,
            sums,
            missed: default(),
        }
    }

    /// Whether what was last worked out can be drawn this way: by rays or not, and on the mesh of [`super::corners`] or
    /// not.
    pub fn is_for(&self, traced: bool, cornered: bool) -> bool {
        self.place.exists() && self.traced == traced && (self.place.corners.rings > 0) == cornered
    }

    /// Whether the last plan was not carried out. Asks only once.
    pub fn missed(&self) -> bool {
        self.missed.swap(false, Relaxed)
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

/// In the order they run in.
const STEPS: [&str; 7] = [
    "work_out_nodes",
    "work_out_hidden",
    "work_out_spread",
    "work_out_points",
    "add_up_slopes",
    "work_out_slopes",
    "work_out_climbs",
];

#[derive(Resource)]
struct Steps {
    layout: BindGroupLayoutDescriptor,
    pipelines: [CachedComputePipelineId; STEPS.len()],
    /// Of the last plan that was carried out.
    number: u64,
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
                uniform_buffer::<KeptTerms>(false),
                storage_buffer_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let shader = load_embedded_asset!(&*assets, "view_grid.wesl");
    let pipelines = STEPS.map(|name| {
        pipelines.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(name.into()),
            layout: vec![layout.clone()],
            shader: shader.clone(),
            entry_point: Some(name.into()),
            ..default()
        })
    });
    commands.insert_resource(Steps { layout, pipelines, number: 0 });
}

fn work_out(
    mut context: RenderContext,
    grid: Option<Res<ViewGrid>>,
    mut steps: ResMut<Steps>,
    pipelines: Res<PipelineCache>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
    cameras: Query<(), With<ExtractedCamera>>,
) {
    let Some(grid) = grid.filter(|grid| grid.place.exists() && !grid.worked_out) else { return };
    let plan = grid.plan.as_ref().filter(|plan| plan.fresh || plan.number == steps.number + 1);
    // Whatever stops this, the next plan has to know. That one may be in the making right now, so say it only if it's true.
    let miss = || grid.missed.store(grid.plan.is_some(), Relaxed);
    if cameras.is_empty() {
        return miss();
    }
    let [Some(points), Some(climbs), Some(motions), Some(nodes), Some(sums)] =
        [&grid.points, &grid.climbs, &grid.motions, &grid.nodes, &grid.sums].map(|buffer| buffers.get(buffer))
    else {
        return miss();
    };
    let ready = steps.pipelines.map(|id| pipelines.get_compute_pipeline(id));
    let [
        Some(work_nodes),
        Some(hidden),
        Some(spread),
        Some(work_points),
        Some(add_up),
        Some(slopes),
        Some(work_climbs),
    ] = ready
    else {
        return miss();
    };
    if !grid.traced {
        let rings: Vec<u8> = grid.corners.iter().flat_map(|ring| ring.to_array()).flat_map(f32::to_ne_bytes).collect();
        queue.write_buffer(&climbs.buffer, 0, &rings);
    }
    let mut place = UniformBuffer::from(grid.place);
    place.write_buffer(context.render_device(), &queue);
    let mut waves = UniformBuffer::from(grid.waves);
    waves.write_buffer(context.render_device(), &queue);
    let mut kept = UniformBuffer::from(plan.map_or_else(default, |plan| plan.terms));
    kept.write_buffer(context.render_device(), &queue);
    let mut table = StorageBuffer::from(plan.map_or_else(Vec::new, |plan| plan.table.clone()));
    table.write_buffer(context.render_device(), &queue);
    let group = context.render_device().create_bind_group(
        "view_grid",
        &pipelines.get_bind_group_layout(&steps.layout),
        &BindGroupEntries::sequential((
            &place,
            &waves,
            points.buffer.as_entire_buffer_binding(),
            climbs.buffer.as_entire_buffer_binding(),
            motions.buffer.as_entire_buffer_binding(),
            &kept,
            nodes.buffer.as_entire_buffer_binding(),
            &table,
            sums.buffer.as_entire_buffer_binding(),
        )),
    );
    let mut pass =
        context.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("view_grid"), ..default() });
    pass.set_bind_group(0, &group, &[]);
    let GridTerms { rings, spokes, .. } = grid.place;
    let mut run = |pipeline, [x, y]: [u32; 2]| {
        pass.set_pipeline(pipeline);
        pass.dispatch_workgroups(x, y, 1);
    };
    let each_point = [rings.div_ceil(8), spokes.div_ceil(8)];
    if let Some(plan) = plan {
        run(work_nodes, [plan.jobs, 1]);
        run(hidden, [17, 5]);
        run(spread, [rings.div_ceil(64), 1]);
        run(work_points, each_point);
        run(add_up, [spokes.div_ceil(16), 1]);
        run(slopes, each_point);
        steps.number = plan.number;
    } else {
        miss();
        run(work_points, each_point);
    }
    if grid.traced {
        run(work_climbs, [spokes.div_ceil(16), 1]);
    }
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
                LOOKED_UP.set(0);
                let grid = GridTerms::new(&view, &swell, &spacings, 1080.0, false);
                // A search that laid out every ring took hundreds of thousands, and 19 ms for each picture.
                let work = LOOKED_UP.get();
                assert!(work < 20_000, "{work} look-ups for {fov} degrees, {height} m up");
                let radii: Vec<f32> = grid.radii.iter().flat_map(|r| r.to_array()).collect();
                let seen = &radii[..grid.rings as usize];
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

    /// These are the winds measured for `REQ-gate-5-water.md`, those that pass first.
    #[test]
    fn seas_too_rough_for_a_spyglass_are_known() {
        let sea = SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap().wind.unwrap();
        let rough = |(wind_speed_10m, fetch): (f64, f64)| {
            let wind = eng_ocean::WindSea { wind_speed_10m, fetch, ..sea.clone() };
            let swell = Swell::new(&SeaState { wind: Some(wind), ..default() });
            let rough = GridTerms::too_rough(&swell, &Spacings::new(&swell));
            println!("{wind_speed_10m} m/s over {fetch} m: {rough:.2} times too coarse");
            rough
        };
        assert!([(12.0, 150e3), (12.0, 20e3), (15.0, 10e3)].map(rough).iter().all(|rough| *rough < TOO_ROUGH));
        assert!([(20.0, 20e3), (30.0, 1500e3)].map(rough).iter().all(|rough| *rough > TOO_ROUGH));
    }
}
