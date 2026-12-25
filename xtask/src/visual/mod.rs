//! Commands that make pictures. Owned by the Render lane (tasks R1 and R2).
//! They start `eng-bevy`'s own programs, so xtask itself never depends on Bevy.

mod compare;
mod shaders;
mod shot;

use crate::Outcome;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Render a scenario's shots to PNG.
    Shot(shot::Args),
    /// Before, after and difference pictures against `main`.
    Compare(compare::Args),
    /// Compile the engine's shaders with this system's own compiler.
    Shaders(shaders::Args),
}

pub fn run(task: Task) -> Outcome {
    match task {
        Task::Shot(args) => shot::run(args),
        Task::Compare(args) => compare::run(args),
        Task::Shaders(args) => shaders::run(args),
    }
}
