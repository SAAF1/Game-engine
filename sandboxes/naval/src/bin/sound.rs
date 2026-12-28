//! Plays the scene in `sound/` and writes what someone on deck hears: `cargo run -p naval --bin sound -- out/sail.wav`

use eng_core::*;
use eng_ocean::GerstnerOcean;
use eng_physics::PhysicsApi;
use eng_sim::SimApi;
use naval::sound::*;
use std::path::PathBuf;

fn main() -> Result<(), Problem> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or("out/sail.wav".into()));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut voyage = Voyage::load(&folder())?;
    let water = GerstnerOcean::new(voyage.sim.sea().ok_or("there is no sea")?.clone())?;
    for _ in 0..voyage.steps() {
        // As the camera of the video looks, so that left and right fit.
        let view = voyage.sim.scenario().cameras[0].view(voyage.sim.frame().time);
        let hull = voyage.sim.physics().body(voyage.sim.bodies()[0])?.pose;
        let ahead = hull.rotation * (view.look_at - view.position) * DVec3::new(1.0, 0.0, 1.0);
        voyage.step(&water, DQuat::from_rotation_arc(DVec3::NEG_Z, ahead.normalize_or(DVec3::NEG_Z)))?;
    }
    eng_audio::write_wav(&out, voyage.player.recording())?;
    println!("wrote {}, {:.0} s", out.display(), voyage.steps() as f64 * DT);
    Ok(())
}
