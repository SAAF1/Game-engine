//! The project's commands. The same ones run locally and in CI.
//! Only the coordinator edits this file; `sim/` belongs to the Sim lane and `visual/` to Render.

mod check;
mod sim;
mod visual;

use clap::{Parser, Subcommand};
use std::process::{Command, ExitCode};

/// What a command returns. An `Err` says what broke and what to do about it.
pub type Outcome = Result<(), String>;

#[derive(Parser)]
#[command(about = "The project's commands", version)]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Format, lint, dependency rules and fast tests. Without Bevy unless you add --all.
    Check(check::Args),
    /// Run a scenario without pictures and print its numbers.
    Sim(sim::Args),
    /// Render a scenario's shots to PNG.
    Shot(visual::shot::Args),
    /// Before, after and difference pictures against `main`.
    Compare(visual::compare::Args),
    /// Compile the engine's shaders with this system's own compiler.
    Shaders(visual::shaders::Args),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Task::Check(args) => check::run(args),
        Task::Sim(args) => sim::run(args),
        Task::Shot(args) => visual::shot::run(args),
        Task::Compare(args) => visual::compare::run(args),
        Task::Shaders(args) => visual::shaders::run(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Starts a Cargo command in the workspace root.
pub fn cargo(args: &[&str]) -> Command {
    let mut command = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    command.current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).args(args);
    command
}

/// Runs a command and shows its output. On failure, says how to run it again.
pub fn run(command: &mut Command) -> Outcome {
    let line = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{status}\n  run it again with: {line}")),
        Err(error) => Err(format!("can't start `{line}`: {error}")),
    }
}
