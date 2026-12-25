//! Turns a step of the simulation into what one person hears.

use crate::scene::{FLOOR, HOUSE};
use eng_audio::{Event, Kind, Listener, Physical, Player, Weather};
use eng_core::*;
use eng_env::{Climate, Environment};
use eng_physics::*;
use eng_sim::*;

/// Metres between two footsteps.
const STRIDE: f64 = 0.75;
/// From the feet to the ears.
const EARS: f64 = 1.7;

/// How often something was heard, by the name of the sound or "impact".
pub type Heard = std::collections::BTreeMap<String, u32>;

/// The walker's ears.
pub struct Ears {
    environment: Environment,
    last: Option<DVec3>,
    walked: f64,
    pub heard: Heard,
}

fn indoors(p: DVec3) -> bool {
    p.x.abs() < HOUSE.x && p.z.abs() < HOUSE.z && p.y > FLOOR - 0.1
}

impl Ears {
    pub fn new(climate: Climate, seed: u64) -> Result<Self, eng_env::EnvError> {
        Ok(Self { environment: Environment::new(climate, seed)?, last: None, walked: 0.0, heard: Heard::new() })
    }

    /// Call after each step of the simulation. `rotation` is where the walker looks.
    pub fn listen(
        &mut self,
        sim: &Sim,
        rotation: DQuat,
        player: &mut Player,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let world = sim.physics();
        let walker = world.character(sim.characters()[0])?;
        let mut events = Vec::new();
        let mut say = |heard: &str, position: DVec3, kind: Kind, bodies: Vec<BodyId>| {
            *self.heard.entry(heard.into()).or_default() += 1;
            events.push(Event { id: sim.tick() * 1000 + events.len() as u64, position, kind, bodies });
        };

        // A footstep every stride.
        let flat = walker.position * DVec3::new(1.0, 0.0, 1.0);
        self.walked += self.last.map_or(0.0, |last| last.distance(flat));
        self.last = Some(flat);
        if walker.grounded && self.walked >= STRIDE {
            self.walked -= STRIDE;
            let sound = if indoors(walker.position) { "step on wood" } else { "step on grass" };
            let kind = Kind::Named { sound: sound.into(), strength: 1.0 };
            say(sound, walker.position, kind, walker.ground.into_iter().collect());
        }

        // Things that hit each other. House and hills are one body, so the place says which it was.
        let land = sim.bodies()[0];
        for hit in world.contacts().iter().filter(|c| c.started) {
            let material = |id: BodyId| if id != land || indoors(hit.point) { "wood" } else { "grass" };
            let kind = Kind::Impact { materials: [hit.a, hit.b].map(|id| material(id).into()), impulse: hit.impulse };
            say("impact", hit.point, kind, vec![hit.a, hit.b]);
        }

        let position = walker.position + DVec3::Y * EARS;
        let moment = self.environment.at(sim.frame().time);
        // The wind past an ear: the air's own, less the walker's way through it.
        let air = moment.wind(position, walker.position.y, 0.2) - walker.velocity;
        let weather = Weather { wind: air.length(), rain_mm_h: moment.weather(position, walker.position.y).rain_mm_h };
        let listener = Listener { position, rotation };
        player.step(&listener, &events, &weather, &Physical { world, ignore: &[] })?;
        Ok(())
    }
}
