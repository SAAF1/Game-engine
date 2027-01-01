//! Commands that run the simulation without pictures. Owned by the Sim lane.

mod parts;
mod same;

use crate::Outcome;
use eng_input::Recording;
use eng_sim::{PropReport, Report, Sim, SimApi, SimError, StepTime, play, replay};
use naval::{GATES, Gate};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Simulated seconds in a long run. Gate 8 needs 5 minutes and gate 4 needs 10.
const SOAK_SECONDS: f64 = 600.0;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Run a scenario without pictures and print its numbers as JSON.
    Sim {
        /// Leave it out to run every gate scene and fail if one doesn't pass. Known failures are only printed.
        scenario: Option<PathBuf>,
        /// Run 10 minutes of simulated time, whatever the scenario's `duration` says.
        #[arg(long)]
        soak: bool,
        /// Play this recording of the scenario, and fail if it doesn't end the same.
        #[arg(long, requires = "scenario", conflicts_with = "soak")]
        replay: Option<PathBuf>,
        /// Show where the time of a step goes: of this scenario, or of four fixed scenes. Takes a minute or two, with
        /// nothing else running.
        #[arg(long, conflicts_with_all = ["soak", "replay"])]
        parts: bool,
    },
    /// Play every scenario with this version and with `main`, and fail if one ends differently.
    Same(same::Args),
}

#[derive(Serialize)]
struct Output {
    scenario: PathBuf,
    /// Only for the scenes in `sandboxes/naval/`. Empty means passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    failures: Option<Vec<String>>,
    /// Why these failures don't make the command fail.
    #[serde(skip_serializing_if = "Option::is_none")]
    known_failure: Option<&'static str>,
    #[serde(flatten)]
    report: Report,
    /// Real time per step on this machine, milliseconds. Without optimisation it is several times slower.
    step_ms: StepTime,
}

pub fn run(task: Task) -> Outcome {
    let (scenario, soak, replay) = match task {
        Task::Sim { scenario, parts: true, .. } => return parts::run(scenario),
        Task::Sim { scenario, soak, replay, parts: false } => (scenario, soak, replay),
        Task::Same(args) => return same::run(args),
    };
    let replay = replay.as_deref();
    let scenarios = match scenario {
        Some(path) => vec![path],
        None => GATES.iter().map(|gate| naval::scene(gate.name)).collect(),
    };
    // Scenes don't share anything, so they can run side by side. Reports still come out in order.
    let outputs: Vec<_> = std::thread::scope(|scope| {
        let runs: Vec<_> = scenarios.iter().map(|path| scope.spawn(move || measure(path, soak, replay))).collect();
        runs.into_iter().map(|run| run.join().expect("a simulation thread panicked")).collect()
    });
    let mut problems = Vec::new();
    for (path, output) in scenarios.iter().zip(outputs) {
        match output {
            Ok(output) => {
                println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
                if let Some(gate) = gate(path).filter(|gate| output.report.seconds < gate.needs_s - 0.1) {
                    eprintln!(
                        "{}: SHORT RUN, {:.0} s of the {:.0} s this gate needs. Use --soak",
                        path.display(),
                        output.report.seconds,
                        gate.needs_s
                    );
                }
                if !output.report.props.is_empty() {
                    eprintln!("{}: {}", path.display(), lost(&output.report.props));
                }
                for person in &output.report.characters {
                    eprintln!(
                        "{}: {} walked {:.0} m and stood {} times, {} of them touched by a crate, for {:.0} s in all, at most {:.3} m deep",
                        path.display(),
                        person.name,
                        person.walked_m,
                        person.stands,
                        person.stands_touched,
                        person.touched_s,
                        person.deepest_box_m.unwrap_or(0.0)
                    );
                    if let Some(slide) = person.stopping_slide_m {
                        eprintln!(
                            "{}: {} slid up to {slide:.3} m in the 0.5 s after stopping",
                            path.display(),
                            person.name
                        );
                    }
                }
                let failures = output.failures.unwrap_or_default();
                match output.known_failure {
                    Some(why) if failures.is_empty() => {
                        eprintln!(
                            "PASSES NOW: {}. Remove its `known_failure` ({why}) in sandboxes/naval",
                            path.display()
                        );
                    }
                    Some(why) => {
                        eprintln!("KNOWN FAILURE: {} ({why})\n  {}", path.display(), failures.join("\n  "));
                    }
                    None => problems.extend(failures.iter().map(|f| format!("{}: {f}", path.display()))),
                }
            }
            Err(error) => problems.push(format!("{}: {error}", path.display())),
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n  ")) }
}

/// One line about everything loose that didn't stay aboard.
fn lost(props: &[PropReport]) -> String {
    let gone = props.iter().filter_map(|prop| {
        let gone = prop.fell_off?;
        let way = if gone.through_the_side { "THROUGH the side" } else { "over the side" };
        Some(format!("{} {way} at {:.1} s", prop.name, gone.at_s))
    });
    let sunk = props.iter().filter(|p| p.lowest <= 0.0).map(|p| format!("{} THROUGH the deck", p.name));
    let list: Vec<_> = gone.chain(sunk).collect();
    if list.is_empty() { "none lost".into() } else { format!("lost {}", list.join(", ")) }
}

fn measure(path: &Path, soak: bool, recording: Option<&Path>) -> Result<Output, SimError> {
    let gate = gate(path);
    let mut sim = gate.map_or_else(|| Sim::load(path), Gate::load)?;
    let seconds = if soak { SOAK_SECONDS } else { sim.scenario().duration };
    let (report, step_ms) = match recording {
        Some(file) => {
            let fail = |message: String| SimError::Scenario { path: file.to_owned(), message };
            let text = std::fs::read_to_string(file).map_err(|e| fail(e.to_string()))?;
            let recording = Recording::from_ron(&text).map_err(|e| fail(e.to_string()))?;
            if recording.fingerprint().is_none() {
                return Err(fail("it has no fingerprint, so there is nothing to compare the replay with".into()));
            }
            replay(&mut sim, &recording)?
        }
        None => play(&mut sim, seconds)?,
    };
    Ok(Output {
        scenario: path.to_owned(),
        failures: gate.map(|gate| (gate.check)(&report)),
        known_failure: gate.and_then(|gate| gate.known_failure),
        report,
        step_ms,
    })
}

/// What to say before anything but `cargo xtask sim` plays this scene.
pub(crate) fn other_forces(path: &Path) -> Option<String> {
    gate(path).filter(|gate| gate.only_lifted).map(|gate| {
        format!(
            "warning: `{}` belongs with the forces from before waves pushed ships. Pictures use the new ones, so the \
             ship moves differently here than in `cargo xtask sim`",
            gate.name
        )
    })
}

/// The limits for a scene, if it is one of the gate scenes.
fn gate(path: &Path) -> Option<&'static Gate> {
    let name = path.file_name()?.to_str()?.strip_suffix(".scenario.ron")?;
    (path.canonicalize().ok()? == naval::scene(name).canonicalize().ok()?).then(|| naval::find(name))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_scenes_have_other_forces() {
        for gate in &GATES {
            let warning = other_forces(&naval::scene(gate.name));
            assert_eq!(warning.is_some(), gate.name.starts_with("lifted_"), "{}", gate.name);
        }
        assert!(other_forces(Path::new("lifted_waves_1.scenario.ron")).is_none());
    }
}
