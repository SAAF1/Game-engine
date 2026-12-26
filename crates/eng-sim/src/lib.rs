//! Runs a text scenario: ocean, physics and events. No renderer.

mod camera;
mod facing;
pub mod fake;
mod lifts;
mod load;
mod metrics;
mod players;
mod save;
mod sim;

pub use lifts::Lifts;
pub use metrics::{
    CharacterReport, ContactReport, Depths, FellOff, FloatReport, PropReport, Recorder, Report, ShotReport,
    ShotsReport, StepTime, play,
};
pub use players::replay;
pub use save::{Controls, Resumed};
pub use sim::{Buoyancy, Flight, Runner, Sim, Target};

pub(crate) use facing::Facing;
pub(crate) use load::{load_models, read_ron};

use eng_assets::*;
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// `*.scenario.ron`. Paths are relative to the scenario file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    pub seed: u64,
    pub duration: f64,
    /// A `*.sea.ron`. A scene on land leaves it out, and then nothing can float.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sea: Option<PathBuf>,
    pub objects: Vec<Object>,
    pub characters: Vec<Person>,
    pub events: Vec<Event>,
    pub cameras: Vec<Camera>,
    pub shots: Vec<Shot>,
    /// Only changes the pictures, never the simulation.
    #[serde(default)]
    pub light: Light,
    /// A `*.look.ron`: how it is filmed. None keeps the plain look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light {
    #[default]
    Noon,
    Morning,
    Sunset,
    Overcast,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Named<T> {
    pub name: String,
    pub value: T,
}

fn walking() -> f64 {
    1.4
}

fn is_walking(speed: &f64) -> bool {
    *speed == walking()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Person {
    pub name: String,
    pub value: CharacterDesc,
    /// How fast a player makes them walk, m/s. Events say their own speed.
    #[serde(default = "walking", skip_serializing_if = "is_walking")]
    pub speed: f64,
    /// Name of a cooked model, loaded as `<name>.model.ron`, with its origin at the feet and facing -Z. `None` draws
    /// a capsule. Only changes the pictures, never the simulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    pub name: String,
    pub body: BodyDesc,
    /// `None` uses the model's float data, if it has any and the scenario has a sea.
    pub float: Option<HullFloat>,
    /// Name of a cooked model, loaded as `<name>.model.ron`. `None` draws the collision shape.
    pub model: Option<String>,
    /// Where people can climb it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ladders: Vec<LadderDesc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Walk {
        at: f64,
        character: String,
        input: CharacterInput,
    },
    /// Sends a ball off: a shot, a throw, a kick. `offset` and `direction` are in the space of object `from`. `speed` is
    /// relative to it: the ball also gets the velocity of `from` at that point, including rotation, and `from` gets an
    /// equal and opposite impulse there.
    #[serde(alias = "Fire")]
    Launch {
        at: f64,
        from: String,
        offset: DVec3,
        direction: DVec3,
        speed: f64,
        radius: f64,
        mass: f64,
    },
    /// Like `Launch`, but aimed perfectly: allows for gravity and for the motion of both objects, so that the ball meets
    /// `point`, which is in the space of object `target`.
    #[serde(alias = "FireAt")]
    LaunchAt {
        at: f64,
        from: String,
        offset: DVec3,
        target: String,
        point: DVec3,
        speed: f64,
        radius: f64,
        mass: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Follow {
    /// `position` and `look_at` are world coordinates.
    World,
    /// Offsets from the object's position in world axes. The horizon stays level.
    FollowPosition(String),
    /// In the object's own space. The camera pitches and rolls with it.
    FollowPose(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Camera {
    pub name: String,
    pub follow: Follow,
    pub position: DVec3,
    pub look_at: DVec3,
    pub fov_deg: f64,
    /// For a moving camera: where it is at each time, instead of the three fields above. Ask
    /// [`Camera::view`], which also works for cameras that stand still.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub path: Vec<CameraKey>,
}

/// One point of a camera's path. `position` and `look_at` mean the same as in [`Camera`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraKey {
    pub at: f64,
    pub position: DVec3,
    pub look_at: DVec3,
    pub fov_deg: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub at: f64,
    pub camera: String,
}

/// Something launched during the run. `id` is never reused, so frames can be interpolated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile {
    pub id: u64,
    pub position: DVec3,
    pub radius: f64,
}

/// See [`Frame::lost`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lost {
    Object(String),
    Character(String),
    /// By [`Projectile::id`].
    Projectile(u64),
}

/// A projectile hit during this step. `object` is the scenario name of what it hit.
#[derive(Clone, Debug, PartialEq)]
pub struct Impact {
    pub projectile: u64,
    pub object: String,
    pub point: DVec3,
    pub normal: DVec3,
    pub impulse: f64,
}

/// Everything the renderer needs. It never touches physics directly.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub time: f64,
    pub objects: Vec<Named<Pose>>,
    /// Each position is at the feet, and -Z is where they look. People stay upright.
    pub characters: Vec<Named<Pose>>,
    /// How they walk, in the same order.
    pub strides: Vec<Stride>,
    /// How far each went within this one step to get onto another stair, metres: up or down, and forward. Zero on
    /// slopes, on ladders, in the air and on landing.
    pub hops: Vec<DVec3>,
    /// Draw the body, or an eye, this much beside where the simulation has it, metres, so that it glides over stairs.
    /// The simulation leaves it empty; [`Lifts`] fills it in.
    pub lifts: Vec<DVec3>,
    pub projectiles: Vec<Projectile>,
    pub impacts: Vec<Impact>,
    /// What fell out of the world in this step, once each: 50 m below the lowest thing that can't move and, at sea,
    /// below calm water. Balls are gone then. Objects and people go on falling, and a game decides
    /// what to do. Objects start again at the top after 1 km.
    pub lost: Vec<Lost>,
}

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("{path}: {message}")]
    Scenario { path: PathBuf, message: String },
    #[error(transparent)]
    Physics(#[from] PhysicsError),
    /// Something went to NaN or infinity. Stopping here keeps the cause close to the symptom.
    #[error("`{name}` has a position or rotation that isn't a number, {time:.3} s into the run")]
    Broken { name: String, time: f64 },
    /// About players, their commands or a recording.
    #[error("{0}")]
    Input(String),
    /// About a saved game.
    #[error("{0}")]
    Save(String),
}

pub trait SimApi: Sized {
    fn load(scenario: &Path) -> Result<Self, SimError>;
    fn scenario(&self) -> &Scenario;
    /// The manifest of an object's or a person's model, if it has one. All their names differ.
    fn model(&self, name: &str) -> Option<&AssetManifest>;
    /// `None` for a scene on land.
    fn sea(&self) -> Option<&SeaState>;
    fn step(&mut self) -> Result<(), SimError>;
    fn frame(&self) -> &Frame;
}
