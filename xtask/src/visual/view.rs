use super::shot::Scene;
use crate::{Outcome, cargo};
use std::path::absolute;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
}

pub fn run(args: Args) -> Outcome {
    let scenario = absolute(&args.scene.scenario).map_err(|e| e.to_string())?;
    if let Some(warning) = crate::sim::other_forces(&scenario) {
        eprintln!("{warning}");
    }
    let mut command =
        cargo(&["run", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev", "--bin", "eng-view", "--"]);
    crate::run(command.arg(scenario).args(args.scene.options()))
}
