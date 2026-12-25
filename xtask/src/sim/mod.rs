//! `cargo xtask sim`. Owned by the Sim lane (task S1).

use crate::Outcome;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// Leave it out to run every gate scenario.
    scenario: Option<PathBuf>,
    /// The long runs: 5 and 10 minutes of simulated time.
    #[arg(long)]
    soak: bool,
}

pub fn run(args: Args) -> Outcome {
    let _ = (args.scenario, args.soak);
    Err("`sim` is not built yet (task S1)".into())
}
