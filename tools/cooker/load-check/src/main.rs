//! Checks and draws cooked models with the real Bevy. See the cooker's README.

mod draw;
mod poses;

use bevy::app::AppExit;
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
enum Command {
    /// Compare a cooked model in Bevy with the poses the cooker worked out from the source.
    Poses {
        manifest: PathBuf,
        /// Written by `cook.mjs --poses`.
        expected: PathBuf,
    },
    /// Draw one detail level to a PNG, without a window.
    Draw(draw::Args),
}

fn main() -> AppExit {
    match Command::parse() {
        Command::Poses { manifest, expected } => match poses::check(&manifest, &expected) {
            Ok(summary) => {
                println!("{summary}");
                AppExit::Success
            }
            Err(problem) => {
                eprintln!("{problem}");
                AppExit::error()
            }
        },
        Command::Draw(args) => draw::run(args),
    }
}
