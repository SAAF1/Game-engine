//! `cargo xtask shot` runs this. Separate from xtask so that simulation work never builds Bevy.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::capture::{CaptureSettings, capture};
use eng_sim::{Sim, SimApi, SimError, fake::FakeSim};
use std::path::{Path, PathBuf};

/// Render every shot of a scenario to PNG, without a window.
#[derive(Parser)]
struct Args {
    scenario: PathBuf,
    /// Use made-up motion instead of the real simulation.
    #[arg(long)]
    fake: bool,
    #[arg(long, default_value = "out/shot")]
    out: PathBuf,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Also write the engine's shaders as plain WGSL into this folder.
    #[arg(long)]
    dump_shaders: Option<PathBuf>,
}

fn main() -> AppExit {
    let Args { scenario, fake, out, width, height, dump_shaders } = Args::parse();
    let settings = CaptureSettings { out, width, height, dump_shaders };
    if fake { run::<FakeSim>(&scenario, settings) } else { run::<Sim>(&scenario, settings) }
}

fn run<S: SimApi + Send + Sync + 'static>(scenario: &Path, settings: CaptureSettings) -> AppExit {
    match load::<S>(scenario) {
        Ok(sim) => capture(sim, settings),
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}

fn load<S: SimApi>(scenario: &Path) -> Result<S, SimError> {
    S::load(scenario)
}
