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
/// Our own ids begin here, far above what `Foley` uses in a step.
const OURS: u64 = 40_000;
/// A creak is as loud as its sound says when she leans over this fast, degrees per second.
const LEANS: f64 = 2.0;

/// `*.around.ron`: where a hull meets the water and the wind, in her own space.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Around {
    /// The object in the scenario.
    pub object: String,
    pub flows: Vec<Spot>,
    pub slaps: Slaps,
    #[serde(default)]
    pub creaks: Vec<Creaks>,
    #[serde(default)]
    pub flaps: Vec<Flaps>,
}

/// Joints that stick, and slip once she has leaned over enough since the last time. So they fall silent when she lies
/// still, and all complain when she rolls.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Creaks {
    pub sound: String,
    pub places: Vec<DVec3>,
    /// Degrees from one slip of a joint to its next, on average.
    pub every_deg: f64,
}

/// Loose cloth in the wind.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flaps {
    pub sound: String,
    pub places: Vec<DVec3>,
    /// How far the loose part reaches with the wind. It swings `swings` times while the wind passes this length, so
    /// more often in a stronger wind.
    pub length_m: f64,
    pub swings: f64,
    /// In less wind it hangs still, m/s. The blow of the cloth grows with the square of the wind.
    pub from_mps: f64,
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
    /// Water that rushes past the hull there. The sound stays at the surface.
    Water,
    /// Air that rushes past.
    Wind,
    /// The mean wind over the sea, for the sea itself. The sound stays at the surface.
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
    /// Which way was up in her own space in the last step.
    up: DVec3,
    /// For each joint and each piece of cloth, in the order of the file: the share of the way to its next sound, and
    /// how many it has made.
    joints: Vec<(f64, u64)>,
    cloths: Vec<(f64, u64)>,
}

/// From 0 to 1, always the same for the same two numbers.
fn chance(a: u64, b: u64) -> f64 {
    let mut h = (a << 32 | b).wrapping_add(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Moves on by `share` of the way to the next sound, and says whether it is there. The ways differ by up to a third.
fn due(state: &mut (f64, u64), number: u64, share: f64) -> bool {
    state.0 += share / (2.0 / 3.0 + 2.0 / 3.0 * chance(number, state.1));
    if state.0 < 1.0 {
        return false;
    }
    *state = (state.0.fract(), state.1 + 1);
    true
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
        let creaks = around.creaks.iter().map(|c| &c.sound);
        let named = creaks.chain(around.flaps.iter().map(|f| &f.sound)).chain([&around.slaps.sound]);
        if let Some(name) = named.into_iter().find(|name| !bank.sounds.contains_key(*name)) {
            return Err(format!("ship.around.ron: there is no sound called `{name}`").into());
        }
        let positive = |values: &[f64]| values.iter().all(|v| v.is_finite() && *v > 0.0);
        if !around.creaks.iter().all(|c| positive(&[c.every_deg]))
            || !around.flaps.iter().all(|f| positive(&[f.length_m, f.swings, f.from_mps]))
        {
            return Err("ship.around.ron: every_deg, length_m, swings and from_mps must be above 0".into());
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
        // Not all at once at the start.
        let begin = |count: usize, first: u64| (0..count as u64).map(|i| (chance(first + i, 0), 1)).collect();
        let joints = begin(around.creaks.iter().map(|c| c.places.len()).sum(), 0);
        let cloths = begin(around.flaps.iter().map(|f| f.places.len()).sum(), 1000);
        let up = sim.physics().body(sim.bodies()[ship])?.pose.rotation.inverse() * DVec3::Y;
        let player = Player::record(bank)?;
        Ok(Self { player, sim, foley, environment, wind_10m, around, ship, came, up, joints, cloths })
    }

    pub fn steps(&self) -> u64 {
        (self.sim.scenario().duration / DT).round() as u64
    }

    /// One step of the simulation and its sound. `rotation` is where the listener looks.
    pub fn step(&mut self, water: &dyn WaterSurface, rotation: DQuat) -> Result<(), Problem> {
        self.sim.step()?;
        let (world, time) = (self.sim.physics(), self.sim.frame().time);
        let mut events = self.foley.listen(world, self.sim.characters(), self.sim.tick());
        let moment = self.environment.at(time);
        let id = self.sim.bodies()[self.ship];
        let hull = world.body(id)?;
        let moves = |at: DVec3| hull.motion.at(at, hull.center_of_mass);

        let mut flows = Vec::new();
        for (i, spot) in self.around.flows.iter().enumerate() {
            let at = hull.pose.point_to_world(spot.at);
            let surface = water.sample(at.x, at.z, time);
            let (position, speed) = match spot.by {
                By::Water => (at.with_y(surface.height + spot.up), (surface.velocity - moves(at)).length()),
                By::Wind => (at, (moment.wind(at, surface.height, 0.05) - moves(at)).length()),
                By::Sea => (at.with_y(surface.height + spot.up), self.wind_10m),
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
                let id = Event::id(self.sim.tick(), OURS + i as u64);
                events.push(Event { id, position, kind, bodies: vec![] });
            }
            *came = now;
        }

        let up = hull.pose.rotation.inverse() * DVec3::Y;
        let leaned = up.angle_between(std::mem::replace(&mut self.up, up)).to_degrees();
        let mut say = |n: usize, sound: &str, position: DVec3, strength: f64| {
            let kind = Kind::Named { sound: sound.into(), strength };
            events.push(Event { id: Event::id(self.sim.tick(), OURS + n as u64), position, kind, bodies: vec![] });
        };
        let joints = self.around.creaks.iter().flat_map(|c| c.places.iter().map(move |place| (c, place)));
        for (i, ((creaks, place), state)) in joints.zip(&mut self.joints).enumerate() {
            if due(state, i as u64, leaned / creaks.every_deg) {
                let strength = (leaned / DT / LEANS).clamp(0.2, 3.0);
                say(1000 + i, &creaks.sound, hull.pose.point_to_world(*place), strength);
            }
        }
        let cloths = self.around.flaps.iter().flat_map(|f| f.places.iter().map(move |place| (f, place)));
        for (i, ((flaps, place), state)) in cloths.zip(&mut self.cloths).enumerate() {
            let at = hull.pose.point_to_world(*place);
            let wind = (moment.wind(at, water.sample(at.x, at.z, time).height, flaps.length_m) - moves(at)).length();
            if wind >= flaps.from_mps && due(state, 1000 + i as u64, wind * flaps.swings / flaps.length_m * DT) {
                say(2000 + i, &flaps.sound, at, (wind / 10.0).powi(2));
            }
        }

        let me = world.character(self.sim.characters()[0])?;
        let position = me.position + DVec3::Y * EARS * me.height;
        let surface = water.sample(position.x, position.z, time).height;
        let weather = Weather { wind: (moment.wind(position, surface, 0.2) - me.velocity).length(), rain_mm_h: 0.0 };
        self.player.step(&Listener { position, rotation }, &events, &weather, &Physical { world, ignore: &[] })?;
        Ok(())
    }
}
