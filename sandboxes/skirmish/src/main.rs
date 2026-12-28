//! Fights a battle and writes it down as a scene: `cargo run --release -p skirmish -- sandboxes/skirmish/battles/two_ships.battle.ron`

use clap::Parser;
use eng_core::*;
use skirmish::{Battle, film, rules::Problem, write};
use std::path::PathBuf;

#[derive(Parser)]
struct Args {
    battle: PathBuf,
    /// Where the scene goes. It has to lie beside the one that the battle starts from.
    #[arg(long, default_value = "scenarios/fought.scenario.ron")]
    out: PathBuf,
    /// The longest it may last.
    #[arg(long, default_value_t = 300.0)]
    seconds: f64,
    /// How long it goes on when it is over.
    #[arg(long, default_value_t = 30.0)]
    after: f64,
}

fn main() -> Result<(), Problem> {
    let Args { battle, out, seconds, after } = Args::parse();
    let mut battle = Battle::load(&battle, seconds, &out)?;
    let (mut moments, mut end) = (Vec::new(), seconds);
    while battle.sim.time() + DT < end {
        let at = battle.sim.time();
        if battle.sim.tick().is_multiple_of(60) {
            moments.push(film::Moment { at, ships: battle.seen() });
        }
        if battle.sim.tick().is_multiple_of(900) {
            let seen = battle.seen();
            let each = battle.ships.iter().zip(&seen).map(|(ship, seen)| {
                let (p, v) = (seen.place, seen.velocity.length());
                format!(
                    "{} ({:.0}, {:.0}) {v:.1} m/s, {} fired, {} hits, {} guns",
                    ship.name,
                    p.x,
                    p.z,
                    ship.fired,
                    ship.hits,
                    ship.guns_left()
                )
            });
            println!("{at:5.0} s  {}", each.collect::<Vec<_>>().join(" | "));
        }
        battle.step()?;
        if end == seconds
            && let Some(side) = battle.winner()
        {
            println!("{:5.0} s  side {side} has won", battle.sim.time());
            end = (battle.sim.time() + after).min(seconds);
        }
    }
    let mut scene = battle.recording();
    scene.duration = end;
    scene.events.retain(|event| event.at() + DT < end);
    scene.cameras.extend(film::cameras(&moments));
    write(&scene, &out)?;
    println!("wrote {}: {} orders", out.display(), battle.orders.len());
    Ok(())
}
