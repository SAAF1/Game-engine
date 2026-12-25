//! Commands that make pictures. Owned by the Render lane (tasks R1 and R2).
//! They start `eng-bevy`'s own programs, so xtask itself never depends on Bevy.

mod compare;
mod external;
mod shaders;
mod shot;
mod view;

use crate::Outcome;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Render a scenario's shots to PNG.
    Shot(shot::Args),
    /// Play a scenario in a window, with a free camera.
    View(view::Args),
    /// Before, after and difference pictures against `main`.
    Compare(compare::Args),
    /// Compile the engine's shaders with this system's own compiler.
    Shaders(shaders::Args),
    /// Build and run a small project that uses the last commit through git, as a game would.
    External,
}

pub fn run(task: Task) -> Outcome {
    match task {
        Task::Shot(args) => shot::run(args),
        Task::View(args) => view::run(args),
        Task::Compare(args) => compare::run(args),
        Task::Shaders(args) => shaders::run(args),
        Task::External => external::run(),
    }
}
