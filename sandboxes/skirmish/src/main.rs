//! Fights a battle and writes it down as a scene: `cargo run --release -p skirmish -- sandboxes/skirmish/battles/two_ships.battle.ron`

use clap::Parser;
use eng_core::*;
use eng_rules::Ruled;
use eng_sim::Sim;
use skirmish::{Battle, film, prepare, rules::Problem, write};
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
    let mut game = Ruled::<Battle>::load(&prepare(&battle, seconds, &out)?)?;
    let (mut moments, mut end) = (Vec::new(), seconds);
    while game.sim().time() + DT < end {
        let (sim, battle): (&Sim, &Battle) = (game.sim(), game.rules());
        let at = sim.time();
        if sim.tick().is_multiple_of(60) {
            moments.push(film::Moment { at, ships: battle.seen(sim) });
        }
        if sim.tick().is_multiple_of(900) {
            let seen = battle.seen(sim);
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
        game.step()?;
        if end == seconds
            && let Some(side) = game.rules().winner()
        {
            println!("{:5.0} s  side {side} has won", game.sim().time());
            end = (game.sim().time() + after).min(seconds);
        }
    }
    let battle = game.rules();
    let mut scene = battle.recording(game.sim());
    scene.duration = end;
    scene.events.retain(|event| event.at() + DT < end);
    scene.cameras.extend(film::cameras(&moments));
    write(&scene, &out)?;
    println!("wrote {}: {} orders", out.display(), battle.orders.len());
    Ok(())
}
