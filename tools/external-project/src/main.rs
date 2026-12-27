//! Writes its own scene, plays it with the engine and saves a picture of the engine's water and a wooden plank.

use eng_bevy::{
    capture::{CaptureSettings, capture},
    look::Quality,
};
use eng_sim::{SimApi, fake::FakeSim};
use std::{path::PathBuf, process::Termination};

const SCENE: &str = r#"(
    seed: 1, duration: 1.0, sea: "own.sea.ron", characters: [], events: [],
    objects: [(name: "plank", body: (kind: Kinematic, layer: Prop, shape: Box(half: (0.15, 0.03, 0.6)),
        pose: (position: (0.0, 5.0, -4.0), rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
        mass: 1.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None, model: Some("plank")),
        // Afloat, so that the engine also draws the wet film on hulls.
        (name: "raft", body: (kind: Dynamic, layer: Hull, shape: Box(half: (0.15, 0.03, 0.6)),
        pose: (position: (1.0, 0.0, -14.0), rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
        mass: 1.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: Some((
        columns: [(bottom: (-0.1, -0.03, -0.6), height: 0.06, area: 0.18), (bottom: (0.1, -0.03, 0.6), height: 0.06, area: 0.18)],
        drag_vertical: 1.0, drag_horizontal: 0.1)), model: Some("plank"))],
    cameras: [(name: "sea", follow: World, position: (0.0, 6.0, 0.0), look_at: (0.0, 0.0, -40.0), fov_deg: 50.0)],
    shots: [(at: 0.5, camera: "sea")],
)"#;

fn main() -> std::process::ExitCode {
    let out = PathBuf::from(std::env::args_os().nth(1).expect("usage: external-project <folder for pictures>"));
    let scenario = out.join("own.scenario.ron");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("own.sea.ron"), "(waves: [])").unwrap();
    std::fs::write(&scenario, SCENE).unwrap();
    for file in ["plank.glb", "plank.astc.glb", "plank.model.ron"] {
        std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file), out.join(file)).unwrap();
    }
    let sim = FakeSim::load(&scenario).unwrap();
    let settings = CaptureSettings {
        // Fails unless every shader of the engine was found, compiled and used by this picture.
        dump_shaders: Some(out.join("shaders")),
        out,
        width: 640,
        height: 360,
        quality: Quality::Low,
        ..Default::default()
    };
    capture(sim, &scenario, settings).report()
}
