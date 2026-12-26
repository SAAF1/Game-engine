//! Turns what happens in a simulation into sound, placed around a listener. Knows nothing about rendering or games.

mod bank;
mod flow;
mod foley;
mod limiter;
mod mixer;
mod player;
mod record;
mod space;
#[cfg(feature = "speakers")]
mod speakers;
mod synth;
mod weather;

pub use bank::{Bank, FlowSound, Impact, Mode, Muffling, Noise, Recipe, Samples, Slips, Sound, Steps, WeatherSounds};
pub use foley::Foley;
pub use player::Player;
pub use record::write_wav;
pub use space::{Open, Physical, Space};

use eng_core::*;
use eng_physics::BodyId;

/// Values per second and ear of everything we make or record. 800 in each simulation step.
pub const RATE: u32 = 48_000;

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("{0}")]
    Invalid(String),
    #[error("the sound output failed: {0}")]
    Output(String),
}

/// Something that happened in one simulation step and can be heard.
#[derive(Clone, Debug)]
pub struct Event {
    /// Never used twice, and the same in every run: chooses the variation. [`Event::id`] makes one.
    pub id: u64,
    pub position: DVec3,
    pub kind: Kind,
    /// Things that don't muffle this sound, because they make it.
    pub bodies: Vec<BodyId>,
}

impl Event {
    /// The id of something heard in step `tick`, with room for 65,536 `place`s in each.
    pub fn id(tick: u64, place: u64) -> u64 {
        (tick << 16) | (place & 0xffff)
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// Two materials met. `impulse` is in newton-seconds.
    Impact { materials: [String; 2], impulse: f64 },
    /// A sound by its name in the bank. `strength` 1 is as loud as the bank says, 0.5 is 6 dB less.
    Named { sound: String, strength: f64 },
}

/// Something that goes on sounding, such as water rushing along a wall or wind past a rope. Its sound follows a speed.
#[derive(Clone, Debug)]
pub struct Flow {
    /// The same for as long as it goes on.
    pub id: u64,
    /// Its name under `flows` in the bank.
    pub sound: String,
    pub position: DVec3,
    /// How fast it rushes past, m/s.
    pub speed: f64,
    /// Things that don't muffle it, because it runs along them.
    pub bodies: Vec<BodyId>,
}

/// Who hears it. Several listeners each have their own [`Player`].
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub position: DVec3,
    pub rotation: DQuat,
}

/// The weather at the listener. The numbers come from wherever the game keeps its weather.
#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    /// Speed of the air past the listener, gusts included, m/s.
    pub wind: f64,
    pub rain_mm_h: f64,
}
