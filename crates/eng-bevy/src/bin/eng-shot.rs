//! `cargo xtask shot` runs this. Separate from xtask so that simulation work never builds Bevy.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::{
    capture::{CaptureSettings, capture},
    options::SceneOptions,
    shifted::Shifted,
};
use eng_core::DVec3;
use eng_sim::{Sim, SimApi, fake::FakeSim};
use std::path::PathBuf;

/// Render every shot of a scenario to PNG, without a window.
#[derive(Parser)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
    #[arg(long, default_value = "out/shot")]
    out: PathBuf,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Also write the engine's shaders as plain WGSL into this folder.
    #[arg(long)]
    dump_shaders: Option<PathBuf>,
    /// Only the shots of this camera. If it has none, one at the time of the first shot.
    #[arg(long)]
    camera: Option<String>,
    /// Play everything this many metres further east and south. The pictures shouldn't change.
    #[arg(long, default_value_t = 0.0)]
    shift: f64,
}

fn main() -> AppExit {
    let args = Args::parse();
    if args.scene.fake { run::<FakeSim>(args) } else { run::<Sim>(args) }
}

fn run<S: SimApi + Send + Sync + 'static>(args: Args) -> AppExit {
    let Args { scene, out, width, height, dump_shaders, camera, shift } = args;
    let settings = CaptureSettings {
        out,
        width,
        height,
        quality: scene.quality,
        light: scene.light,
        wetness: scene.wet,
        mirror: scene.mirror,
        camera,
        allow_stand_ins: scene.allow_stand_ins(),
        dump_shaders,
    };
    match S::load(&scene.scenario) {
        Ok(sim) => capture(Shifted::new(sim, DVec3::new(shift, 0.0, shift)), &scene.scenario, settings),
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}
