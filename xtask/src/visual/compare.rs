use crate::Outcome;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    scenario: PathBuf,
}

pub fn run(args: Args) -> Outcome {
    let _ = args.scenario;
    Err("`compare` is not built yet (task R2)".into())
}
