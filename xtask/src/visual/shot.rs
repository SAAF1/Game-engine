use crate::{Outcome, cargo};
use std::path::{Path, PathBuf, absolute};

#[derive(clap::Args)]
pub struct Args {
    scenario: PathBuf,
    /// Use made-up motion instead of the real simulation.
    #[arg(long)]
    fake: bool,
    /// Where the pictures go.
    #[arg(long, default_value = "out/shot")]
    out: PathBuf,
    /// 1920 x 1080 instead of 1280 x 720, for pictures people will look at.
    #[arg(long)]
    large: bool,
}

pub fn run(args: Args) -> Outcome {
    let mut extra: Vec<&str> = Vec::new();
    if args.fake {
        extra.push("--fake");
    }
    if args.large {
        extra.extend(["--width", "1920", "--height", "1080"]);
    }
    shoot(&args.scenario, &args.out, &extra)
}

/// Runs `eng-shot`. Paths are made absolute because it starts in the workspace root.
pub fn shoot(scenario: &Path, out: &Path, extra: &[&str]) -> Outcome {
    let full = |path: &Path| absolute(path).map_err(|e| format!("{}: {e}", path.display()));
    let mut command =
        cargo(&["run", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev", "--bin", "eng-shot"]);
    command.arg("--").arg(full(scenario)?).arg("--out").arg(full(out)?).args(extra);
    crate::run(&mut command)
}
