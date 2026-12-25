//! Commands that run the simulation without pictures. Owned by the Sim lane (task S1).

use crate::Outcome;
use std::path::PathBuf;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Run a scenario without pictures and print its numbers.
    Sim {
        /// Leave it out to run every gate scenario.
        scenario: Option<PathBuf>,
        /// The long runs: 5 and 10 minutes of simulated time.
        #[arg(long)]
        soak: bool,
    },
}

pub fn run(task: Task) -> Outcome {
    let Task::Sim { .. } = task;
    Err("`sim` is not built yet (task S1)".into())
}
