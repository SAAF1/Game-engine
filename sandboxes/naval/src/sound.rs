//! What a ship under way sounds like: foam at the bow, water along her sides, waves that slap them, wind in the
//! rigging, and everything that `eng-audio` hears by itself. Where and how loud is in the files in `sound/`.

use eng_audio::*;
use eng_core::*;
use eng_env::{Climate, Conditions, Environment};
use eng_ocean::{SeaState, WaterSurface};
use eng_physics::PhysicsApi;
use eng_sim::{Sim, SimApi};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub type Problem = Box<dyn std::error::Error>;

/// From the ears down to the feet, as a share of someone's height.
const EARS: f64 = 0.94;
/// Our own ids for slaps begin here, far above what `Foley` uses in a step.
const SLAPS: u64 = 40_000;

/// `*.around.ron`: where a hull meets the water and the wind, in her own space.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Around {
    /// The object in the scenario.
    pub object: String,
    pub flows: Vec<Spot>,
    pub slaps: Slaps,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    /// Its name under `flows` in the sounds.
    pub sound: String,
    pub at: DVec3,
    pub by: By,
    /// Sounds of the water come from this far above it, metres. The way up over the rail isn't blocked by the hull, and
    /// a straight line down to the water is.
    #[serde(default)]
    pub up: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum By {
    /// Water that rushes past the hull there. The sound stays at the surface, and swells as she dips in.
    Water,
    /// Air that rushes past.
    Wind,
    /// The mean wind over the sea, for the sea itself. `at` is then seen from the listener, along the world's axes,
    /// because the sea is around whoever hears it. The sound stays at the surface, and swells with the crests.
    Sea,
}

/// Waves that hit her sides.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slaps {
    pub sound: String,
    /// Where, and which way out of the hull.
    pub places: Vec<(DVec3, DVec3)>,
    /// Water that comes at the side this fast slaps, m/s. At twice the speed it is 6 dB louder.
    pub from_mps: f64,
    /// Like [`Spot::up`].
    #[serde(default)]
    pub up: f64,
}

/// A running scene with one ship, heard by its first person.
pub struct Voyage {
    pub sim: Sim,
    pub player: Player,
    foley: Foley,
    environment: Environment,
    wind_10m: f64,
    around: Around,
    ship: usize,
    /// How fast the water came at each of `slaps.places` in the last step.
    came: Vec<f64>,
}

/// How much more rushes where the water stands this much higher than usual, metres. A share of the speed.
fn swell(higher: f64) -> f64 {
    (1.0 + higher).clamp(0.3, 2.0)
}

/// The files of the scene.
pub fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("sound")
}

/// The wind that raises these waves: speed 10 m up, m/s, and where it blows to, degrees clockwise from north.
/// The pictures reckon it the same way (`Swell::new` in `eng-bevy`), so foam and sound belong together.
pub fn wind_of(sea: &SeaState) -> (f64, f64) {
    let height = 4.0 * sea.waves.iter().map(|w| w.amplitude * w.amplitude / 2.0).sum::<f64>().sqrt();
    let (x, z) = sea.waves.iter().fold((0.0, 0.0), |(x, z), w| {
        let (sin, cos) = w.heading_deg.to_radians().sin_cos();
        (x + sin * w.amplitude, z - cos * w.amplitude)
    });
    // Pierson and Moskowitz 1964.
    ((height * GRAVITY / 0.21).sqrt(), f64::atan2(x, -z).to_degrees())
}

impl Voyage {
    pub fn load(folder: &Path) -> Result<Self, Problem> {
        Self::with(folder, Bank::load(&folder.join("sail.sounds.ron"))?)
    }

    /// The same with other sounds.
    pub fn with(folder: &Path, bank: Bank) -> Result<Self, Problem> {
        let sim = Sim::load(&folder.join("sail.scenario.ron"))?;
        let around: Around = ron::from_str(&std::fs::read_to_string(folder.join("ship.around.ron"))?)?;
        let ship = sim.scenario().objects.iter().position(|o| o.name == around.object);
        let ship = ship.ok_or(format!("ship.around.ron: there is no object called `{}`", around.object))?;
        if let Some(spot) = around.flows.iter().find(|spot| !bank.flows.contains_key(&spot.sound)) {
            return Err(format!("ship.around.ron: there is no flow called `{}`", spot.sound).into());
        }
        if !bank.sounds.contains_key(&around.slaps.sound) {
            return Err(format!("ship.around.ron: there is no sound called `{}`", around.slaps.sound).into());
        }
        let mut foley = Foley::new(&bank);
        for body in sim.bodies() {
            foley.made_of(*body, "wood")?;
        }
        let sea = sim.sea().ok_or("a voyage needs a sea")?;
        let (wind_10m, wind_heading_deg) = wind_of(sea);
        let climate = Climate {
            surface: eng_env::Surface::Sea,
            changes: Default::default(),
            timeline: vec![Conditions {
                hour: 0.0,
                wind_speed_10m: wind_10m,
                wind_heading_deg,
                gustiness: 1.0,
                cloud_cover: 0.3,
                rain_mm_h: 0.0,
                clear_visibility_m: 30_000.0,
                temperature_c: 16.0,
                humidity: 0.75,
            }],
        };
        let environment = Environment::new(climate, sim.scenario().seed)?;
        // Nothing slaps in the very first step.
        let came = vec![f64::INFINITY; around.slaps.places.len()];
        Ok(Self { player: Player::record(bank)?, sim, foley, environment, wind_10m, around, ship, came })
    }

    pub fn steps(&self) -> u64 {
        (self.sim.scenario().duration / DT).round() as u64
    }

    /// One step of the simulation and its sound. `rotation` is where the listener looks. Returns what began to sound.
    pub fn step(&mut self, water: &dyn WaterSurface, rotation: DQuat) -> Result<Vec<Event>, Problem> {
        self.sim.step()?;
        let (world, time) = (self.sim.physics(), self.sim.frame().time);
        let mut events = self.foley.listen(world, self.sim.characters(), self.sim.tick());
        let moment = self.environment.at(time);
        let id = self.sim.bodies()[self.ship];
        let hull = world.body(id)?;
        let moves = |at: DVec3| hull.motion.at(at, hull.center_of_mass);

        let me = world.character(self.sim.characters()[0])?;
        let mut flows = Vec::new();
        for (i, spot) in self.around.flows.iter().enumerate() {
            let at = if spot.by == By::Sea { me.position + spot.at } else { hull.pose.point_to_world(spot.at) };
            let surface = water.sample(at.x, at.z, time);
            let (position, speed) = match spot.by {
                By::Water => {
                    let speed = (surface.velocity - moves(at)).length() * swell(surface.height - at.y);
                    (at.with_y(surface.height + spot.up), speed)
                }
                By::Wind => (at, (moment.wind(at, surface.height, 0.05) - moves(at)).length()),
                By::Sea => (at.with_y(surface.height + spot.up), self.wind_10m * swell(surface.height)),
            };
            flows.push(Flow { id: i as u64, sound: spot.sound.clone(), position, speed, bodies: vec![] });
        }
        self.player.flows(flows)?;

        for (i, ((place, out), came)) in self.around.slaps.places.iter().zip(&mut self.came).enumerate() {
            let at = hull.pose.point_to_world(*place);
            let surface = water.sample(at.x, at.z, time);
            let now = (moves(at) - surface.velocity).dot(hull.pose.rotation * *out);
            let from = self.around.slaps.from_mps;
            if now >= from && *came < from {
                let kind = Kind::Named { sound: self.around.slaps.sound.clone(), strength: now / from };
                let position = at.with_y(surface.height + self.around.slaps.up);
                let id = Event::id(self.sim.tick(), SLAPS + i as u64);
                events.push(Event { id, position, kind, bodies: vec![] });
            }
            *came = now;
        }

        let position = me.position + DVec3::Y * EARS * me.height;
        let surface = water.sample(position.x, position.z, time).height;
        let weather = Weather { wind: (moment.wind(position, surface, 0.2) - me.velocity).length(), rain_mm_h: 0.0 };
        self.player.step(&Listener { position, rotation }, &events, &weather, &Physical { world, ignore: &[] })?;
        Ok(events)
    }
}
