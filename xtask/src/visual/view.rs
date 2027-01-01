use super::shot::Scene;
use crate::{Outcome, cargo};
use std::path::absolute;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
    /// Play this person of the scenario, seen through their eyes, with keys and mouse.
    #[arg(long, conflicts_with = "fake")]
    play: Option<String>,
    /// Record that into this file.
    // The program starts in another folder.
    #[arg(long, requires = "play", value_parser = |file: &str| absolute(file).map(|full| full.display().to_string()))]
    record: Option<String>,
    /// See such a recording again, through the same eyes.
    #[arg(long, conflicts_with_all = ["play", "fake"], value_parser = |file: &str| absolute(file).map(|full| full.display().to_string()))]
    replay: Option<String>,
}

pub fn run(args: Args) -> Outcome {
    let scenario = absolute(&args.scene.scenario).map_err(|e| e.to_string())?;
    if let Some(warning) = crate::sim::other_forces(&scenario) {
        eprintln!("{warning}");
    }
    let mut command =
        cargo(&["run", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev", "--bin", "eng-view", "--"]);
    command.arg(scenario).args(args.scene.options());
    for (option, value) in [("--play", &args.play), ("--record", &args.record), ("--replay", &args.replay)] {
        if let Some(value) = value {
            command.args([option, value]);
        }
    }
    crate::run(&mut command)
}
