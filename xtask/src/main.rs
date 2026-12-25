//! The project's commands. The same ones run locally and in CI.
//! Only the coordinator edits this file. Lanes add commands to the `Task` in their own module:
//! `sim/` belongs to the Sim lane and `visual/` to Render.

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
    #[command(flatten)]
    Sim(sim::Task),
    #[command(flatten)]
    Visual(visual::Task),
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Task::Check(args) => check::run(args),
        Task::Sim(task) => sim::run(task),
        Task::Visual(task) => visual::run(task),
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
