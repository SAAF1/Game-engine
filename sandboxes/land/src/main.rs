//! Plays the scene and writes what the walker hears: `cargo run -p land -- out/land.wav`

use eng_audio::{Bank, Player, write_wav};
use eng_core::*;
use eng_env::Climate;
use eng_sim::*;
use land::*;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or("out/land.wav".into()));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut sim = Sim::load(&folder().join("land.scenario.ron"))?;
    let climate = Climate::from_ron(&std::fs::read_to_string(folder().join("land.weather.ron"))?)?;
    let mut ears = Ears::new(climate, sim.scenario().seed)?;
    let mut player = Player::record(Bank::load(&folder().join("land.sounds.ron"))?)?;
    let steps = (sim.scenario().duration / DT).round() as u64;
    for _ in 0..steps {
        sim.step()?;
        let rotation = looking(&sim);
        ears.listen(&sim, rotation, &mut player)?;
    }
    write_wav(&out, player.recording())?;
    println!("wrote {}, {:.0} s: {:?}", out.display(), steps as f64 * DT, ears.heard);
    Ok(())
}

/// The same way as the camera `eyes`, so that the sound fits the video.
fn looking(sim: &Sim) -> DQuat {
    let eyes = sim.scenario().cameras.iter().find(|c| c.name == "eyes").expect("the scene has it");
    let view = eyes.view(sim.frame().time);
    let ahead = ((view.look_at - view.position) * DVec3::new(1.0, 0.0, 1.0)).normalize_or(DVec3::NEG_Z);
    DQuat::from_rotation_arc(DVec3::NEG_Z, ahead)
}
