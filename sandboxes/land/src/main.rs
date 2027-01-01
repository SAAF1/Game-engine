//! Plays the scene and writes what the walker hears: `cargo run -p land -- out/land.wav`

use eng_core::*;
use eng_sim::{Sim, SimApi};
use land::*;
use std::path::PathBuf;

fn main() -> Result<(), Problem> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or("out/land.wav".into()));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut play = Play::load(&folder())?;
    for _ in 0..play.steps() {
        play.step(looking(&play.sim)?)?;
    }
    eng_audio::write_wav(&out, play.player().recording())?;
    println!("wrote {}, {:.0} s", out.display(), play.steps() as f64 * DT);
    Ok(())
}

/// The same way as the camera `eyes`, so that the sound fits the video.
fn looking(sim: &Sim) -> Result<DQuat, Problem> {
    let eyes = sim.scenario().cameras.iter().find(|c| c.name == "eyes").ok_or("there is no camera called `eyes`")?;
    let view = eyes.view(sim.frame().time);
    let ahead = ((view.look_at - view.position) * DVec3::new(1.0, 0.0, 1.0)).normalize_or(DVec3::NEG_Z);
    Ok(DQuat::from_rotation_arc(DVec3::NEG_Z, ahead))
}
