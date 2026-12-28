//! What a picture costs: triangles, draws and texture memory, for the quality budgets.

use crate::{look::Quality, scene::SceneCamera};
use bevy::{
    app::{AnimationSystems, MainScheduleOrder},
    camera::visibility::VisibilitySystems,
    ecs::schedule::ScheduleLabel,
    pbr::RenderMeshInstances,
    platform::collections::HashSet,
    prelude::*,
    render::{
        Extract, Render, RenderApp, RenderSystems,
        mesh::{RenderMesh, RenderMeshBufferInfo},
        render_asset::RenderAssets,
        render_resource::{Extent3d, TextureUsages},
        sync_world::{MainEntity, RenderEntity},
        texture::GpuImage,
        view::{RenderShadowMapVisibleEntities, RenderVisibleEntities, prepare_windows},
    },
    transform::TransformSystems,
};
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Cost {
    pub triangles: u64,
    /// Different mesh and material pairs. Copies of the same pair are drawn together.
    pub draws: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    /// What the camera sees, before anything hidden behind something else is skipped. Opaque things are
    /// drawn once more, depth only, for ambient occlusion. That isn't counted.
    pub view: Cost,
    /// All shadow maps together.
    pub shadows: Cost,
    /// Textures from files and code, with mipmaps. Screen-sized buffers aren't included.
    pub texture_bytes: u64,
}

impl Stats {
    /// Each budget of `quality` that is exceeded, in words.
    pub fn over_budget(&self, quality: Quality) -> Vec<String> {
        let (triangles, draws, textures) = quality.budget();
        [
            ("triangles", self.view.triangles + self.shadows.triangles, triangles),
            ("draws", self.view.draws + self.shadows.draws, draws),
            ("texture bytes", self.texture_bytes, textures),
        ]
        .into_iter()
        .filter(|(_, used, limit)| used > limit)
        .map(|(what, used, limit)| format!("{used} {what}, budget {limit}"))
        .collect()
    }
}

/// Costs of the last picture drawn by the [`SceneCamera`].
#[derive(Resource, Clone, Default)]
pub struct LastStats(Arc<Mutex<Stats>>);

impl LastStats {
    pub fn get(&self) -> Stats {
        *self.0.lock().unwrap()
    }
}

/// Milliseconds that the main thread worked on the last picture, without waiting for the one before to be handed on.
#[derive(Resource, Default)]
pub struct MainThread {
    pub whole: f32,
    /// For each of [`STAGES`], which come one after another, and for each of [`JOBS`], some of them side by side.
    pub parts: [f32; STAGES.len() + JOBS.len()],
    start: Option<Instant>,
    /// The end of the last stage.
    mark: Option<Instant>,
}

/// What makes up the main thread's time. It ends each of these with a mark of [`reached`].
pub const STAGES: [&str; 6] = [
    "before the simulation",
    "handing over the simulation's steps, and what runs once a step",
    "scene, people and water",
    "joints of people",
    "where everything is",
    "what is seen, and the rest",
];

/// Work inside the stages that [`time`] measures, in any thread.
pub const JOBS: [&str; 12] = [
    "placing things",
    "people's levels of detail",
    "wakes and the sea's numbers",
    "waiting for the smallest waves",
    "throwing drops",
    "blows of the sea on hulls",
    "how wet hulls are",
    "loose water aboard, moving",
    "loose water aboard, its surface",
    "what is wet aboard",
    "waiting for the simulation's thread",
    "steps in the simulation's thread",
];

static SPENT: [AtomicU64; JOBS.len()] = [const { AtomicU64::new(0) }; JOBS.len()];

/// Adds the time until it is dropped to one of [`JOBS`].
pub(crate) struct Timed(usize, Instant);

pub(crate) fn time(job: usize) -> Timed {
    Timed(job, Instant::now())
}

impl Drop for Timed {
    fn drop(&mut self) {
        SPENT[self.0].fetch_add(self.1.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

/// A moment between two of Bevy's own schedules, after the stage of this number.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct After(usize);

fn reached<const STAGE: usize>(mut main: ResMut<MainThread>) {
    let before = main.mark.replace(Instant::now());
    main.parts[STAGE] = before.map_or(0.0, |before| before.elapsed().as_secs_f32() * 1e3);
}

fn begin(mut main: ResMut<MainThread>) {
    (main.start, main.mark) = (Some(Instant::now()), Some(Instant::now()));
}

fn sum_up(mut main: ResMut<MainThread>) {
    main.whole = main.start.map_or(0.0, |start| start.elapsed().as_secs_f32() * 1e3);
    for (job, spent) in SPENT.iter().enumerate() {
        main.parts[STAGES.len() + job] = spent.swap(0, Ordering::Relaxed) as f32 / 1e6;
    }
}

/// What the render thread does for a picture, one after another. The main thread waits during the first.
pub const RENDER_STAGES: [&str; 6] = [
    "taking over from the main thread, which waits",
    "before asking for the window's next picture",
    "waiting for the window's next picture",
    "preparing",
    "writing down the card's work and handing it over",
    "cleaning up",
];

/// Milliseconds that the render thread took for the last picture, with waiting for the card and the screen.
#[derive(Resource, Clone, Default)]
pub struct RenderThread(Arc<Mutex<Rendered>>);

#[derive(Default)]
struct Rendered {
    /// For each of [`RENDER_STAGES`].
    parts: [f32; RENDER_STAGES.len()],
    /// The end of the last stage.
    mark: Option<Instant>,
}

impl RenderThread {
    /// Without what the main thread waits for.
    pub fn milliseconds(&self) -> f32 {
        self.parts()[1..].iter().sum()
    }

    pub fn parts(&self) -> [f32; RENDER_STAGES.len()] {
        self.0.lock().unwrap().parts
    }

    fn begin(&self) {
        self.0.lock().unwrap().mark = Some(Instant::now());
    }

    fn end(&self, stage: usize) {
        let mut own = self.0.lock().unwrap();
        let before = own.mark.replace(Instant::now());
        own.parts[stage] = before.map_or(0.0, |before| before.elapsed().as_secs_f32() * 1e3);
    }

    fn start(own: Res<Self>) {
        own.begin();
    }

    fn reached<const STAGE: usize>(own: Res<Self>) {
        own.end(STAGE);
    }
}

pub struct StatsPlugin;

impl Plugin for StatsPlugin {
    fn build(&self, app: &mut App) {
        let stats = LastStats::default();
        let thread = RenderThread::default();
        app.insert_resource(stats.clone())
            .insert_resource(thread.clone())
            .init_resource::<MainThread>()
            .add_systems(First, begin)
            .add_systems(After(0), reached::<0>)
            .add_systems(After(1), reached::<1>)
            .add_systems(After(2), reached::<2>)
            .add_systems(
                PostUpdate,
                (
                    reached::<3>.after(AnimationSystems).before(TransformSystems::Propagate),
                    reached::<4>.after(TransformSystems::Propagate).before(VisibilitySystems::CheckVisibility),
                ),
            )
            .add_systems(After(5), reached::<5>)
            .add_systems(Last, sum_up);
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.insert_after(PreUpdate, After(0));
        order.insert_after(RunFixedMainLoop, After(1));
        order.insert_after(Update, After(2));
        order.insert_after(PostUpdate, After(5));
        // There is none without graphics, as in tests.
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if let Some(mut extract) = render.take_extract() {
            let thread = thread.clone();
            render.set_extract(move |main, render| {
                thread.begin();
                extract(main, render);
                thread.end(0);
            });
        }
        render
            .insert_resource(stats)
            .insert_resource(thread)
            .init_resource::<Watched>()
            .add_systems(ExtractSchedule, find_camera)
            .add_systems(Render, count.after(RenderSystems::Render))
            .add_systems(
                Render,
                (
                    RenderThread::start.before(RenderSystems::ExtractCommands),
                    RenderThread::reached::<1>.in_set(RenderSystems::PrepareViews).before(prepare_windows),
                    RenderThread::reached::<2>.in_set(RenderSystems::PrepareViews).after(prepare_windows),
                    RenderThread::reached::<3>.after(RenderSystems::Prepare).before(RenderSystems::Render),
                    RenderThread::reached::<4>.after(RenderSystems::Render).before(RenderSystems::Cleanup),
                    RenderThread::reached::<5>.after(RenderSystems::PostCleanup),
                ),
            );
    }
}

#[derive(Resource, Default)]
struct Watched(Option<Entity>);

fn find_camera(mut watched: ResMut<Watched>, camera: Extract<Query<RenderEntity, With<SceneCamera>>>) {
    watched.0 = camera.iter().next();
}

fn count(
    watched: Res<Watched>,
    views: Query<&RenderVisibleEntities>,
    lights: Query<&RenderShadowMapVisibleEntities>,
    instances: Res<RenderMeshInstances>,
    meshes: Res<RenderAssets<RenderMesh>>,
    images: Res<RenderAssets<GpuImage>>,
    last: Res<LastStats>,
) {
    let cost = |visible: &RenderVisibleEntities| {
        let mut pairs = HashSet::new();
        let mut triangles = 0;
        let Some(class) = visible.get::<Mesh3d>() else { return Cost::default() };
        let seen = class.entities_cpu_culling.iter().map(|(_, e)| *e).chain(class.entities_gpu_culling.keys().copied());
        for entity in seen {
            let entity: MainEntity = entity;
            let Some(instance) = instances.render_mesh_queue_data(entity) else { continue };
            let id = instance.mesh_asset_id();
            let Some(mesh) = meshes.get(id) else { continue };
            let corners = match mesh.buffer_info {
                RenderMeshBufferInfo::Indexed { count, .. } => count,
                RenderMeshBufferInfo::NonIndexed => mesh.vertex_count,
            };
            triangles += corners as u64 / 3;
            let material = instance.material_bindings_index();
            pairs.insert((id, *material.group, *material.slot));
        }
        Cost { triangles, draws: pairs.len() as u64 }
    };
    let view = watched.0.and_then(|camera| views.get(camera).ok()).map(cost).unwrap_or_default();
    let shadows = lights.iter().flat_map(|l| l.subviews.values()).map(|(_, visible)| cost(visible)).fold(
        Cost::default(),
        |sum, one| Cost { triangles: sum.triangles + one.triangles, draws: sum.draws + one.draws },
    );
    let texture_bytes = images
        .iter()
        .map(|(_, image)| &image.texture_descriptor)
        .filter(|texture| !texture.usage.contains(TextureUsages::RENDER_ATTACHMENT))
        .map(|texture| {
            let mips = 0..texture.mip_level_count;
            let layers = texture.array_layer_count() as u64;
            // Block sizes matter for compressed textures, where 4 x 4 pixels share one block.
            let block = texture.format.block_copy_size(None).unwrap_or(4) as u64;
            let (wide, high) = texture.format.block_dimensions();
            let mip = |level| texture.mip_level_size(level).unwrap_or_default();
            // Only a 3D texture's mips have a depth of their own.
            let blocks = |size: Extent3d| {
                let depth = if layers == 1 { size.depth_or_array_layers as u64 } else { 1 };
                size.width.div_ceil(wide) as u64 * size.height.div_ceil(high) as u64 * depth
            };
            mips.map(|level| blocks(mip(level))).sum::<u64>() * layers * block
        })
        .sum();
    *last.0.lock().unwrap() = Stats { view, shadows, texture_bytes };
}
