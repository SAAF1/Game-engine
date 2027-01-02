//! Shows simulation [`Frame`]s in Bevy. Reads the simulation, never drives or changes it.
//!
//! | Module | Lane |
//! |---|---|
//! | `scene`, `play`, `changed`, `saving`, `models`, `nets`, `options`, `shapes`, `shifted`, `snapshot`, `bench`, `studio`, `remote`, `look`, `stats`, `capture`, `heard`, `view`, `controls`, `shaders` | Render |
//! | `bench_physics` | Physics |
//! | `water` | Ocean |
//! | `cinema` | Sky and camera |
//! | `character` | Characters |
//! | `surface`, `drops` | Assets |
//! | `smoke` | Sky and camera |

pub mod ahead;
pub mod bench;
pub mod bench_physics;
pub mod capture;
pub mod changed;
pub mod character;
pub mod cinema;
pub mod controls;
pub mod draws;
mod drops;
pub mod eyes;
pub mod gputime;
pub mod heard;
pub mod holes;
pub mod indoors;
mod lamps;
mod let_go;
pub mod look;
mod marks;
pub mod models;
pub mod nets;
pub mod options;
pub mod orbit;
pub mod play;
#[cfg(feature = "dev")]
pub mod remote;
pub mod replayed;
pub mod reuse;
mod ropes;
pub mod saving;
pub mod scene;
pub mod shaders;
pub mod shapes;
pub mod shifted;
pub mod show;
pub mod skins;
pub mod smoke;
#[cfg(feature = "dev")]
pub mod snapshot;
pub mod stats;
#[cfg(feature = "dev")]
pub mod studio;
pub mod surface;
pub mod torn;
pub mod view;
mod walls;
pub mod water;

use bevy::{
    DefaultPlugins,
    app::{App, Plugin, PluginGroup, PluginGroupBuilder},
    asset::{AssetPlugin, UnapprovedPathMode},
    ecs::{schedule::IntoScheduleConfigs, system::ResMut},
    light::cluster::GlobalClusterSettings,
    render::{
        Render, RenderApp, RenderPlugin, RenderSystems,
        settings::{WgpuFeatures, WgpuSettings},
        view::create_surfaces,
    },
};

/// Bevy's `DefaultPlugins`, set up so that models, and the textures beside them, load from any folder.
/// Bevy blocks that by default because of files from strangers. Ours come with the game.
pub fn bevy_plugins() -> PluginGroupBuilder {
    DefaultPlugins.set(AssetPlugin { unapproved_path_mode: UnapprovedPathMode::Allow, ..Default::default() })
}

/// Whether shaders may count on a single sky. Where a graphics chip has arrays of pictures, Bevy otherwise lets every
/// pixel search a list of them for the light around it, to blend several rooms, and we have one sky. In a
/// battle that took 3 ms of each picture on an M1 Pro. Our own materials don't use such arrays for anything else.
pub fn one_sky(only: bool) -> RenderPlugin {
    let disabled_features = only.then_some(WgpuFeatures::TEXTURE_BINDING_ARRAY);
    RenderPlugin {
        render_creation: WgpuSettings { disabled_features, ..Default::default() }.into(),
        ..Default::default()
    }
}

/// Which lamps reach which part of the picture is worked out on the graphics card, unless `on_card` is false. That takes
/// passes of its own in every picture, also in a scene without a single lamp.
pub fn sort_lamps(on_card: bool) -> impl Fn(ResMut<GlobalClusterSettings>) {
    move |mut settings| {
        if !on_card {
            settings.gpu_clustering = None;
        }
    }
}

/// [`EnginePlugins`] for one scene. Without a sea, nothing about water is loaded.
pub fn engine_plugins(data: &scene::SceneData) -> PluginGroupBuilder {
    let all = EnginePlugins.build();
    if data.sea.is_some() { all } else { all.disable::<water::WaterPlugin>() }
}

/// Everything needed to draw a scene. Add it next to [`bevy_plugins`].
pub struct EnginePlugins;

impl PluginGroup for EnginePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(UploadsFirst)
            .add(scene::ScenePlugin)
            .add(look::LookPlugin)
            .add(cinema::CinemaPlugin)
            .add(models::ModelPlugin)
            .add(reuse::ReusePlugin)
            .add(marks::MarkPlugin)
            .add(lamps::LampPlugin)
            .add(surface::SurfacePlugin)
            .add(stats::StatsPlugin)
            .add(water::WaterPlugin)
            .add(nets::NetPlugin)
            .add(smoke::SmokePlugin)
            .add(character::CharacterPlugin)
            .add(indoors::IndoorsPlugin)
    }
}

/// Has pictures, buffers and meshes sent to the graphics card before Bevy sets up a window again, for a new size for example.
/// Bevy lets both happen at once. The window then finds the card busy just after having waited for it, and Bevy quits
/// with "Failed to wait for GPU to come idle before reconfiguring the Surface".
struct UploadsFirst;

impl Plugin for UploadsFirst {
    fn build(&self, app: &mut App) {
        draws::plugin(app);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            // Bevy doesn't let its own systems be ordered from outside, so one that does nothing stands between them.
            render.add_systems(Render, (|| ()).after(RenderSystems::PrepareAssets).before(create_surfaces));
        }
    }
}
