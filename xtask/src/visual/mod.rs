//! Commands that make pictures. Owned by the Render lane (tasks R1 and R2).
//! They start `eng-bevy`'s own programs, so xtask itself never depends on Bevy.

mod compare;
mod external;
mod licenses;
mod package;
mod picture;
mod reopen;
mod shaders;
mod sheet;
mod shot;
mod source;
mod studio;
mod video;
mod view;

pub(crate) use compare::check_out;

use crate::Outcome;

#[derive(clap::Subcommand)]
pub enum Task {
    /// Render a scenario's shots to PNG.
    Shot(shot::Args),
    /// Play a scenario in a window, with a free camera.
    View(view::Args),
    /// Before, after and difference pictures against `main`. Fails if something changed.
    Compare(compare::Args),
    /// One labelled picture of many.
    Sheet(sheet::Args),
    /// A short MP4 of a scenario.
    Video(video::Args),
    /// Keep a scene loaded and take pictures of it whenever `snap` asks. Fast for trying things out.
    Studio(studio::Args),
    /// Take a picture in the open studio.
    Snap(Box<studio::SnapArgs>),
    /// Draw a view that F9 saved again, and check that it matches.
    Reopen(reopen::Args),
    /// A folder and zip for people to run, without the tools for agents.
    Package(package::Args),
    /// Compile the engine's shaders with this system's own compiler.
    Shaders(shaders::Args),
    /// Build and run a small project that uses the last commit through git, as a game would.
    External,
}

pub fn run(task: Task) -> Outcome {
    // Two checkouts that share a build folder get each other's `xtask`, which would work on the wrong files.
    // Without Cargo there is no such variable, and no such mix-up.
    let (built, asked) = (env!("CARGO_MANIFEST_DIR"), std::env::var("CARGO_MANIFEST_DIR"));
    if let Ok(asked) = asked
        && asked != built
    {
        return Err(format!(
            "this `xtask` was built from {built}, not from {asked}. Save xtask/src/main.rs again, so that it gets a new date, and repeat the command"
        ));
    }
    match task {
        Task::Shot(args) => shot::run(args),
        Task::View(args) => view::run(args),
        Task::Compare(args) => compare::run(args),
        Task::Sheet(args) => sheet::run(args),
        Task::Video(args) => video::run(args),
        Task::Studio(args) => studio::run(args),
        Task::Snap(args) => studio::snap(*args),
        Task::Reopen(args) => reopen::run(args),
        Task::Package(args) => package::run(args),
        Task::Shaders(args) => shaders::run(args),
        Task::External => external::run(),
    }
}
