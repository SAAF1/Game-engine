//! `cargo xtask view` runs this. Without the feature `dev` it is also what people download.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::{
    bench::Benchmark,
    options::SceneOptions,
    view::{CONTROLS, ViewSettings, view},
};
use eng_sim::{Sim, SimApi, fake::FakeSim};
use std::path::PathBuf;

/// Play a scenario in a window.
#[derive(Parser)]
#[command(after_help = CONTROLS)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
    /// Measure speed at 1920 x 1080, write a report to this file and quit.
    #[arg(long)]
    benchmark: Option<PathBuf>,
    /// How long the benchmark measures each camera.
    #[arg(long, default_value_t = 10.0)]
    seconds: f32,
}

fn main() -> AppExit {
    let Args { scene, benchmark, seconds } = Args::parse();
    let benchmark = benchmark.map(|report| Benchmark { report, seconds, scene: String::new() });
    #[cfg(feature = "dev")]
    if let Some(snapshot) = eng_bevy::snapshot::Snapshot::load(&scene.scenario) {
        return match snapshot {
            Ok(snapshot) => {
                let start = Some((snapshot.time, snapshot.eye));
                open(ViewSettings { scene: snapshot.options(), start, benchmark })
            }
            Err(error) => {
                eprintln!("{error}");
                AppExit::error()
            }
        };
    }
    open(ViewSettings { scene, start: None, benchmark })
}

fn open(settings: ViewSettings) -> AppExit {
    if settings.scene.fake { run::<FakeSim>(settings) } else { run::<Sim>(settings) }
}

fn run<S: SimApi + Send + 'static>(settings: ViewSettings) -> AppExit {
    match S::load(&settings.scene.scenario).map_err(|e| e.to_string()).and_then(|sim| view(sim, settings)) {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}
