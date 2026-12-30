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
    if cfg!(windows) {
        command.envs(FAST_JOLT.into_iter().filter(|(name, _)| std::env::var_os(name).is_none()));
    }
    command
}

/// The ready-made Jolt for Windows was built without its speed flags, which makes some of our steps ten times slower.
/// So we build it here. Naming the build program keeps the `cmake` crate from dropping the same flags. See
/// `vendor/README.md`.
const FAST_JOLT: [(&str, &str); 2] = [("JOLTC_PREBUILT", "off"), ("CMAKE_GENERATOR", "Ninja")];

/// Mesa keeps the shaders that it compiled for this processor. A cloud machine can wake up on a host with another one,
/// where they crash with an illegal instruction. So each kind of processor gets its own folder.
fn driver_cache() -> Option<(&'static str, std::path::PathBuf)> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    const NAME: &str = "MESA_SHADER_CACHE_DIR";
    if std::env::var_os(NAME).is_some() {
        return None;
    }
    let about = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut hasher = DefaultHasher::new();
    for part in ["model name", "flags"] {
        about.lines().find(|line| line.starts_with(part)).hash(&mut hasher);
    }
    let home = std::env::var_os("HOME")?;
    Some((NAME, std::path::Path::new(&home).join(format!(".cache/mesa-by-processor/{:016x}", hasher.finish()))))
}

/// Runs a command and shows its output. On failure, says how to run it again.
pub fn run(command: &mut Command) -> Outcome {
    let line = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|part| part.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ");
    if let Some((name, folder)) = driver_cache() {
        command.env(name, folder);
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{status}\n  run it again with: {line}")),
        Err(error) => Err(format!("can't start `{line}`: {error}")),
    }
}
