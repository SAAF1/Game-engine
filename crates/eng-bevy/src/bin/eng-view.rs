//! `cargo xtask view` runs this.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::{
    options::SceneOptions,
    view::{CONTROLS, view},
};
use eng_sim::{Sim, SimApi, fake::FakeSim};

/// Play a scenario in a window.
#[derive(Parser)]
#[command(after_help = CONTROLS)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
}

fn main() -> AppExit {
    let Args { scene } = Args::parse();
    if scene.fake { run::<FakeSim>(scene) } else { run::<Sim>(scene) }
}

fn run<S: SimApi + Send + 'static>(scene: SceneOptions) -> AppExit {
    match S::load(&scene.scenario) {
        Ok(sim) => {
            view(sim, &scene.scenario, scene.quality, scene.light, scene.wet, scene.mirror, scene.allow_stand_ins())
        }
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}
