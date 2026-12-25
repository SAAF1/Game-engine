//! Commands that run the simulation without pictures. Owned by the Sim lane.

use crate::Outcome;
use eng_sim::{Report, Scenario, Sim, SimApi, SimError, StepTime, fake, play};
use serde::Serialize;
use std::path::{Path, PathBuf};

const GATES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios/gates");
/// Simulated seconds in a long run. Gate 8 needs 5 minutes and gate 4 needs 10.
const SOAK_SECONDS: f64 = 600.0;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Run a scenario without pictures and print its numbers as JSON.
    Sim {
        /// Leave it out to run every scenario in `scenarios/gates/`.
        scenario: Option<PathBuf>,
        /// Run 10 minutes of simulated time, whatever the scenario's `duration` says.
        #[arg(long)]
        soak: bool,
        /// Use stand-ins for physics and ocean. Nothing collides.
        #[arg(long)]
        fake: bool,
    },
}

#[derive(Serialize)]
struct Output {
    scenario: PathBuf,
    fake: bool,
    #[serde(flatten)]
    report: Report,
    /// Real time per step on this machine, milliseconds.
    step_ms: StepTime,
}

pub fn run(task: Task) -> Outcome {
    let Task::Sim { scenario, soak, fake } = task;
    let scenarios = match scenario {
        Some(path) => vec![path],
        None => gate_scenarios()?,
    };
    for path in scenarios {
        let output = measure(&path, soak, fake).map_err(|e| e.to_string())?;
        println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    }
    Ok(())
}

fn gate_scenarios() -> Result<Vec<PathBuf>, String> {
    let files = std::fs::read_dir(GATES).into_iter().flatten().flatten().map(|file| file.path());
    let mut found: Vec<_> = files.filter(|p| p.to_string_lossy().ends_with(".scenario.ron")).collect();
    found.sort();
    if found.is_empty() {
        return Err("there are no scenarios in `scenarios/gates/` yet (task S2); name a scenario to run".into());
    }
    Ok(found)
}

fn measure(path: &Path, soak: bool, fake: bool) -> Result<Output, SimError> {
    let length = |scenario: &Scenario| if soak { SOAK_SECONDS } else { scenario.duration };
    let (report, step_ms) = if fake {
        let mut sim = fake::stand_in(path)?;
        let seconds = length(sim.scenario());
        play(&mut sim, seconds)?
    } else {
        let mut sim = Sim::load(path)?;
        let seconds = length(sim.scenario());
        play(&mut sim, seconds)?
    };
    Ok(Output { scenario: path.to_owned(), fake, report, step_ms })
}
