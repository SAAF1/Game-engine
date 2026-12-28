//! Loads models the way the programs do, but without graphics, so it runs on any machine.

use bevy::{
    asset::{AssetEventSystems, UntypedAssetId},
    ecs::system::RunSystemOnce,
    prelude::*,
    render::{RenderPlugin, settings::WgpuSettings},
    window::ExitCondition,
    winit::WinitPlugin,
};
use eng_assets::Lod;
use eng_bevy::{
    EnginePlugins, bevy_plugins,
    character::AtRest,
    engine_plugins,
    models::{Model, SceneStatus},
    scene::{Eye, SceneCamera, SceneData},
    water::WaterPlugin,
};
use eng_core::DVec3;
use eng_sim::{SimApi, fake::FakeSim};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Two triangles, one per detail level, with a texture in a file of its own.
fn write_model_in(folder: &Path, with_texture: bool) -> PathBuf {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).unwrap();
    let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    std::fs::write(folder.join("corners.bin"), corners.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>())
        .unwrap();
    if with_texture {
        // A white pixel.
        Image::default().try_into_dynamic().unwrap().save(folder.join("paint.png")).unwrap();
    }
    let file = folder.join("model.gltf");
    std::fs::write(
        &file,
        r#"{"asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0, 1]}],
        "nodes": [{"name": "fine", "mesh": 0}, {"name": "coarse", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
        "textures": [{"source": 0}], "images": [{"uri": "paint.png"}],
        "buffers": [{"uri": "corners.bin", "byteLength": 36}], "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0, 0, 0], "max": [1, 1, 0]}]}"#,
    )
    .unwrap();
    file
}

fn write_model(name: &str, with_texture: bool) -> PathBuf {
    write_model_in(&Path::new(env!("CARGO_TARGET_TMPDIR")).join(name), with_texture)
}

/// Every mesh and image that arrived, and again for each time it was replaced.
#[derive(Resource, Default, Debug, PartialEq)]
struct Arrived {
    meshes: usize,
    images: usize,
    replaced: usize,
}

fn count_arrivals(
    mut meshes: MessageReader<AssetEvent<Mesh>>,
    mut images: MessageReader<AssetEvent<Image>>,
    server: Res<AssetServer>,
    mut arrived: ResMut<Arrived>,
) {
    // Bevy makes some meshes and images of its own. Those have no path.
    let ours = |id: UntypedAssetId| {
        server.get_path(id).is_some_and(|p| p.path().parent().is_some_and(|f| f.ends_with("once")))
    };
    for event in meshes.read() {
        match event {
            AssetEvent::Added { id } if ours(id.untyped()) => arrived.meshes += 1,
            AssetEvent::Modified { id } if ours(id.untyped()) => arrived.replaced += 1,
            _ => {}
        }
    }
    for event in images.read() {
        match event {
            AssetEvent::Added { id } if ours(id.untyped()) => arrived.images += 1,
            AssetEvent::Modified { id } if ours(id.untyped()) => arrived.replaced += 1,
            _ => {}
        }
    }
}

/// An app with this model 3 m in front of the camera, run until it is ready or has failed.
fn load(file: PathBuf) -> (App, SceneStatus) {
    load_with(file, ())
}

fn load_with(file: PathBuf, beside: impl Bundle + Clone) -> (App, SceneStatus) {
    let no_graphics = WgpuSettings { backends: None, ..default() };
    let mut app = App::new();
    app.add_plugins((
        bevy_plugins()
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
            .set(RenderPlugin { render_creation: no_graphics.into(), ..default() })
            .disable::<WinitPlugin>()
            .disable::<bevy::log::LogPlugin>(),
        EnginePlugins,
    ));
    app.init_resource::<Arrived>().add_systems(PostUpdate, count_arrivals.after(AssetEventSystems));
    app.insert_resource(Eye { position: DVec3::Z * 3.0, ..default() });
    app.finish();
    app.cleanup();
    let lod = |node: &str, min_screen_height| Lod { nodes: vec![node.into()], min_screen_height };
    app.world_mut()
        .run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
            commands.spawn((SceneCamera, Camera3d::default()));
            let model = Model::load(&assets, &file, vec![lod("fine", 0.1), lod("coarse", 0.0)]);
            commands.spawn((model, beside.clone()));
        })
        .unwrap();
    let started = Instant::now();
    loop {
        app.update();
        let status = app.world().resource::<SceneStatus>().clone();
        if status != SceneStatus::Loading {
            app.update();
            return (app, status);
        }
        assert!(started.elapsed() < Duration::from_secs(60), "never finished loading");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_model_outside_the_assets_folder_loads_with_its_texture_and_shows_one_level() {
    let (mut app, status) = load(write_model("good", true));
    assert_eq!(status, SceneStatus::Ready);
    let world = app.world_mut();
    let model = world.query::<(&Model, &Visibility)>().single(world).unwrap();
    assert_eq!((model.0.level(), *model.1), (Some(0), Visibility::Inherited));
    let mut shown = world.query_filtered::<&Visibility, With<Mesh3d>>();
    let hidden = shown.iter(world).filter(|v| **v == Visibility::Hidden).count();
    assert_eq!((shown.iter(world).count(), hidden), (2, 1));
}

#[test]
fn a_model_is_only_loaded_once() {
    let file = write_model("once", true);
    let (mut app, status) = load(file.clone());
    assert_eq!(status, SceneStatus::Ready);
    // Another ship of the same kind shares everything.
    app.world_mut()
        .run_system_once(move |mut commands: Commands, assets: Res<AssetServer>| {
            commands.spawn(Model::load(&assets, &file, Vec::new()));
        })
        .unwrap();
    // A second copy of the file could still be on its way.
    for _ in 0..50 {
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    let arrived = app.world().resource::<Arrived>();
    assert_eq!(*arrived, Arrived { meshes: 1, images: 1, replaced: 0 });
    assert_eq!(*app.world().resource::<SceneStatus>(), SceneStatus::Ready);
    let world = app.world_mut();
    assert_eq!(world.query_filtered::<(), With<Mesh3d>>().iter(world).count(), 4, "two nodes in each of two models");
}

#[test]
fn a_missing_texture_is_a_failure() {
    let SceneStatus::Failed(problem) = load(write_model("no-texture", false)).1 else { panic!("it didn't fail") };
    assert!(problem.contains("paint.png"), "{problem}");
}

#[test]
fn a_clip_the_model_does_not_have_is_a_failure() {
    let (_, status) = load_with(write_model("no-clip", true), AtRest("sleep".into()));
    let SceneStatus::Failed(problem) = status else { panic!("it didn't fail") };
    assert!(problem.contains("no clip called `sleep`"), "{problem}");
}

#[test]
fn a_relative_path_starts_at_the_current_folder() {
    /// Removes the folder even if the test fails.
    struct Temporary(&'static str);
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0);
        }
    }
    let folder = Temporary("temporary-relative-model");
    let relative = write_model_in(Path::new(folder.0), true);
    assert!(relative.is_relative());
    assert_eq!(load(relative).1, SceneStatus::Ready);
}

#[test]
fn a_missing_model_is_an_error_unless_stand_ins_are_allowed() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake.scenario.ron");
    let sim = FakeSim::load(&path).unwrap();
    assert!(SceneData::new(&sim, &path, false).err().unwrap().contains("fake-hull.glb"));
    assert_eq!(SceneData::new(&sim, &path, true).ok().unwrap().stand_ins, ["hull"]);
}

#[test]
fn a_scene_on_land_loads_nothing_about_water() {
    let water = |name: &str| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios").join(name);
        let data = SceneData::new(&FakeSim::load(&path).unwrap(), &path, true).ok().unwrap();
        engine_plugins(&data).enabled::<WaterPlugin>()
    };
    assert!(water("fake.scenario.ron") && !water("land.scenario.ron"));
}
