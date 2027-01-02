//! Runs a text scenario: ocean, physics and events. No renderer.

pub mod bigger;
pub mod blows;
mod camera;
mod facing;
pub mod fake;
mod flying;
mod hanging;
mod joints;
pub mod letting_go;
mod load;
mod loose;
mod metrics;
mod news;
mod parts;
mod pieces;
mod players;
mod register;
mod remains;
mod sim;
mod snapping;
mod solid;
mod splash;

pub use metrics::{
    CharacterReport, ContactReport, Depths, FellOff, FloatReport, PropReport, Recorder, Report, ShotReport,
    ShotsReport, StepTime, play,
};
pub use news::{Born, Change, KEPT, News, Since, Thing};
pub use parts::{Part, PartTimes};
pub use pieces::{PieceName, Stretches};
pub use players::{Replay, replay};
pub use register::{Entry, Name, Register, State};
pub use sim::{Answer, Buoyancy, Flight, Resumed, Runner, Sim, Target};

pub use snapping::{BreakKind, Opening, Scar, SnapReport, Snapped, Worn};

pub use eng_assets::Hole;
pub use flying::Flying;
pub use hanging::curve;
pub use joints::{Break, Joint, Made, Strained, Stuff, Tie, Tied, Turns, Why};
pub use loose::{Came, Loose, Rise};
pub use remains::{Bend, Bent, LetsGo, REMAINS, Remain, Swinging};

pub(crate) use load::{Models, read_ron};
pub(crate) use register::{Listed, Sequence};

use eng_assets::*;
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `*.scenario.ron`. Paths are relative to the scenario file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    pub seed: u64,
    pub duration: f64,
    /// A `*.sea.ron`. A scene on land leaves it out, and then nothing can float.
    ///
    /// **Weak spot:** sea, light and lamps are read once, at the start, and no order changes them. They will change while
    /// one plays. So don't keep a copy and count on it. See "Known weak spots" in `docs/LATER.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sea: Option<PathBuf>,
    /// The folder with the `*.material.ron` files. Only what is made of pieces needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub materials: Option<PathBuf>,
    pub objects: Vec<Object>,
    pub characters: Vec<Person>,
    /// What holds two of the objects together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<Joint>,
    pub events: Vec<Event>,
    pub cameras: Vec<Camera>,
    pub shots: Vec<Shot>,
    /// Only changes the pictures, never the simulation.
    #[serde(default)]
    pub light: Light,
    /// What time it is, for a look with a sky for every hour. Without it that of the light. Only changes the pictures, never
    /// the simulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<Day>,
    /// What shines besides the sky. Only changes the pictures, never the simulation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lamps: Vec<Lamp>,
    /// A `*.look.ron`: how it is filmed. None keeps the plain look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<PathBuf>,
    /// Where it can be dark by day. Only changes the pictures, never the simulation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enclosures: Vec<Enclosure>,
}

/// A time and a place on a planet like ours. -Z is north.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    /// When the run starts, by the sun: it stands highest at 12.
    pub hour: f64,
    /// Degrees north of the equator.
    #[serde(default = "temperate")]
    pub latitude: f64,
    /// Of the year, from 1. Midsummer in the north is day 172.
    #[serde(default = "midsummer")]
    pub day_of_year: f64,
    /// How fast the day goes by. A real one takes 1/60, and 0 stops it.
    #[serde(default)]
    pub hours_per_minute: f64,
}

fn temperate() -> f64 {
    43.0
}

fn midsummer() -> f64 {
    172.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light {
    #[default]
    Noon,
    Morning,
    Sunset,
    Overcast,
    /// Under the moon.
    Night,
}

/// A flame or another small thing that shines all around.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub name: String,
    #[serde(default)]
    pub follow: Follow,
    /// The middle of the glass. For one that hangs: where that is while what carries it stands upright.
    pub position: DVec3,
    /// Without this it is fixed to what carries it, and leans with it.
    #[serde(default)]
    pub hangs: Option<Hanging>,
    /// An oil lantern gives about 100. A lens needs more of it than an eye that got used to the dark, as of the moon.
    pub lumens: f32,
    /// Red, green and blue parts of the light itself, not of paint. Oil burns orange.
    #[serde(default = "flame")]
    pub color: [f32; 3],
    /// Metres across of what glows.
    #[serde(default = "lamp_glass")]
    pub size: f32,
    /// Metres after which it is taken to light nothing. Everything nearer pays for it.
    #[serde(default = "lamp_reach")]
    pub reach: f32,
    /// Whether things stop its light. The coarsest detail of all that is near is then drawn up to six more times, so this is
    /// for one or two.
    /// The lowest quality leaves it out.
    #[serde(default)]
    pub shadows: bool,
    /// In which lights it burns. In the others it isn't there at all.
    #[serde(default = "at_night")]
    pub burns: Vec<Light>,
}

/// A lamp on a short rope or ring. It stays upright while what carries it rolls.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hanging {
    /// Metres from the middle of the glass up to what it hangs on.
    pub rope: f32,
    /// The other end of the arm it hangs on, on the mast or wall that holds it, in the same space as the lamp's `position`.
    pub arm: DVec3,
}

fn flame() -> [f32; 3] {
    [1.0, 0.4, 0.07]
}

fn lamp_glass() -> f32 {
    0.16
}

fn lamp_reach() -> f32 {
    40.0
}

fn at_night() -> Vec<Light> {
    vec![Light::Night]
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
    /// The model's clip for standing still, such as leaning on a rail. `None` is `stand`. Only for pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<String>,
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
    /// What keeps it moving, such as sails, an engine or a tow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub push: Option<Push>,
    /// Water that runs about in it and weighs on it. `None`, as usual, leaves it dry; `()` takes the usual settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose: Option<Loose>,
    /// What its collision shape is painted with when that is drawn. A model brings its own materials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paint: Option<Paint>,
    /// It is made of pieces that can let go: `<name>.pieces.ron` beside the scenario. They are its shape and say what it
    /// weighs, so the file has `shape: FromModel` and `mass: 0`. Once loaded, both are filled in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pieces: Option<String>,
}

/// One plain material. Only changes the pictures, never the simulation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    /// sRGB, 0 to 1, as in a painting program.
    pub color: [f32; 3],
    #[serde(default = "matt")]
    pub roughness: f32,
    /// 1 for bare metal.
    #[serde(default)]
    pub metallic: f32,
}

fn matt() -> f32 {
    0.85
}

/// Things that shut light out together, such as the walls and doors of a house. The picture finds the rooms between
/// them by itself, and each room then has its own light.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Enclosure {
    /// The object that the rooms move with.
    pub of: String,
    /// What else shuts light out: doors, shutters, pieces that can go.
    #[serde(default)]
    pub with: Vec<String>,
}

/// Air that resists turning. A sail that moves with speed `v` across a wind of speed `wind` meets a wind that is `v`
/// stronger or weaker, so by the usual `air density / 2 * coefficient * area * speed squared` its force changes by
/// `air density * coefficient * area * wind * v`, against the movement. Only movement from turning counts, because
/// [`Push::force`] already holds the steady part.
///
/// **Weak spot:** a stand-in for the real wind, for scenes that have it already. New ones ask the weather, see
/// `docs/specs/WIND-AND-CLOTH.md`, A1 and A2.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sails {
    /// Speed of the air past the moving object, m/s.
    pub wind: f64,
    /// 1.17 for a flat plate square to the wind (Hoerner, Fluid-Dynamic Drag).
    pub coefficient: f64,
    pub each: Vec<Sail>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sail {
    pub at: DVec3,
    /// Square metres of it that face along each of the object's own axes.
    pub area: DVec3,
}

/// A force that never changes, in the object's own space, so it turns with the object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Push {
    /// Newtons.
    pub force: DVec3,
    /// Where it acts. At the centre of mass it doesn't tilt or turn the object.
    pub at: DVec3,
    /// Sails, wings or walls that the air holds back when the object rolls, pitches or turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sails: Option<Sails>,
    /// Without one, waves soon turn a ship off her course.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helm: Option<Helm>,
}

/// Steers towards the points of a course, again and again. Its force stands in for a rudder and for trimming the sails.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Helm {
    /// Where the force acts, in the object's own space. Behind the centre of mass.
    pub at: DVec3,
    /// Newtons to the side for each radian off the course.
    pub force: f64,
    /// Seconds that it looks ahead, which keeps it from swinging about.
    pub foresight: f64,
    /// The largest force, newtons.
    pub most: f64,
    /// It steers for the next point this many metres before it reaches one.
    pub reach: f64,
    /// World x and z of each point.
    pub course: Vec<(f64, f64)>,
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
    /// Blows smoke out of object `from`, and fire with it if it is hot. `offset` and `direction` are in the space of
    /// `from`, whose motion the smoke has at first. It pushes nothing.
    Smoke {
        at: f64,
        from: String,
        offset: DVec3,
        direction: DVec3,
        smoke: Smoke,
    },
    /// Gives an object with a [`Helm`] a new course, world x and z of each point.
    Steer {
        at: f64,
        object: String,
        course: Vec<(f64, f64)>,
    },
    /// From now on [`Push::force`] is this many times what the scenario says: 0 lets it drift, 1 is as before. The helm
    /// keeps its strength.
    Drive {
        at: f64,
        object: String,
        share: f64,
    },
    /// Swings kinematic objects together round a line through `about` along `axis`, in world space: a door, a lid, a
    /// bridge, a whole house. It starts and ends gently, and takes the place of a swing they are still in.
    Turn {
        at: f64,
        objects: Vec<String>,
        about: DVec3,
        axis: DVec3,
        degrees: f64,
        /// Seconds.
        takes: f64,
    },
    /// From now on there is this object too, if there is room for it. Whatever it is called must be free: something that was added can be followed by
    /// another of the same name, but what the scenario starts with keeps its name for good. Its model has to be ready, see
    /// [`Runner::announce`].
    Add {
        at: f64,
        object: Box<Object>,
        /// What holds it from the start, each to something that is there. If one of them can't be, it doesn't come.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        joints: Vec<Joint>,
    },
    /// The same for a person.
    AddPerson {
        at: f64,
        person: Box<Person>,
    },
    /// From now on the object, person or ball isn't there, nor are its ladders and joints. Or takes a joint off. Nothing brings it back, and nothing it was
    /// to launch or be aimed at with happens. What it holds goes with it.
    Vanish {
        at: f64,
        object: Whom,
        /// What it holds comes back instead, where it is. What finds no room there stays away, at that place.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        drop: bool,
    },
    /// Puts an object or a person away: into a hand, a chest, below deck, or only out of the way. It has no body then and
    /// can't do anything, but keeps its name and all that is known about it. Its joints wait for it. Something that is away already goes
    /// from there to its new place. A swing that it is in ends.
    Away {
        at: f64,
        object: Whom,
        /// What holds it from now on, which may be away itself. Never something that it holds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<Whom>,
        /// As seen from the holder, or in the world without one. `None` is where it is now.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<Pose>,
    },
    /// Brings it back, if there is room. Nothing holds it then. Until the order it is carried along by its holder, and it
    /// starts with the holder's motion. A joint that waited holds again if both its things are there and it still fits, or else
    /// it is in [`Frame::broken`].
    Back {
        at: f64,
        object: Whom,
        /// As seen from the holder, or in the world without one. `None` is where it was put.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<Pose>,
        /// On top of the holder's motion and as seen from there: a throw. `None` is at rest there, or without a holder as
        /// it moved when it was put away.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        motion: Option<Motion>,
    },
    /// Gives an object another body in place: a mast is cut, a wall gets a hole. It keeps its name and moves on, and
    /// whatever lies on it, stands on it or climbs it stays there.
    Change {
        at: f64,
        object: Whom,
        to: Box<NewBody>,
    },
    /// All that holds some pieces of a thing lets go, see [`Object::pieces`]. Whatever doesn't hang on to the rest any more
    /// is a thing of its own from now on, or later if much falls apart at once or physics has no room for more bodies. Until
    /// then [`Runner::waiting`] names what it is still part of.
    LetGo {
        at: f64,
        object: Whom,
        /// What they are called in the list, such as `seat/0`. Those that have gone by then don't matter.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pieces: Vec<String>,
        /// Only what holds the two together, for each pair. The second may be `ground`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        between: Vec<(String, String)>,
    },
    /// A blow to a thing made of pieces, whatever it comes from: see [`Object::pieces`]. It strikes the piece
    /// nearest to `place`, and all others that a wide striker meets there at once, each with its share. Each gets a mark,
    /// breaks or is knocked out. [`Answer::Struck`] says how the striker goes on.
    Strike {
        at: f64,
        object: Whom,
        /// In the object's own space, like the directions of the blow.
        place: DVec3,
        /// As seen from the object: its speed is the one between the two.
        blow: blows::Blow,
        /// Who or what did it, if anybody knows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Name>,
    },
    /// Holds two objects together from now on.
    Join {
        at: f64,
        joint: Joint,
    },
    /// Parts a joint for good, such as an axe a rope. What it held springs back: see [`Frame::broken`].
    Cut {
        at: f64,
        joint: Whom,
        /// Where on a rope, in m from its first end. What is beyond the other end is that end. No other joint asks.
        #[serde(default, skip_serializing_if = "joints::is_none")]
        along: f64,
        /// Who or what did it, if anybody knows.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<Name>,
    },
    /// Changes what a hinge does, and only what this names. Both its things wake up.
    Work {
        at: f64,
        joint: Whom,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drive: Option<Turns>,
        /// N m.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<f64>,
        /// N m.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grip: Option<f64>,
    },
    /// From now on this player moves this person, who stops following the scenario's events. Whoever they moved before
    /// stops where they are and follows the events from then on. What the player holds down goes on. The next number
    /// after the last player's is a new player, whose first command can come in the step after.
    Play {
        at: f64,
        player: u32,
        /// `None` leaves the player without anybody.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<Whom>,
    },
}

/// What an object is made of from now on, and what came off it. All in its own space. What this doesn't say stays as it
/// is: how it is pushed, its loose water, and where a ship is dry inside.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NewBody {
    pub shape: Shape,
    /// Without what came off.
    pub mass: f64,
    /// `None` is the middle of the shape, also for something with a model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center_of_mass: Option<DVec3>,
    /// How it floats now. `None` is as before, only with its new mass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub float: Option<HullFloat>,
    /// Which of its ladders are gone, by their place in [`Object::ladders`] as it is now. Whoever is on them falls.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost_ladders: Vec<usize>,
    /// Which of its joints are gone. All others stay where they are, even if nothing is left there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost_joints: Vec<Whom>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
}

/// Something that came off: a thing of its own from now on, see [`Born::source`]. It starts with the motion that this
/// place had, and nothing asks whether there is room.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Piece {
    /// Its place is as seen from what it came off. Its motion is on top of what it had there.
    pub object: Object,
    /// Which ladders of what it came off go along with it, and whoever is on them. By number, like
    /// [`NewBody::lost_ladders`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ladders: Vec<usize>,
    /// Which of its joints go along. They stay where they are in the world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<Whom>,
}

/// Whom an order is about: `"crate"`, or the number of a [`Name`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, expecting = "expected what it is called, such as \"crate\", or the number of its name")]
pub enum Whom {
    /// Whatever is called that by then. For something born, that may be another than the one that was meant.
    Called(String),
    /// This one and no other. It is the only way to say which ball.
    Named(Name),
}

impl std::fmt::Display for Whom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Called(text) => write!(f, "`{text}`"),
            Self::Named(name) => write!(f, "number {name}"),
        }
    }
}

impl From<&str> for Whom {
    fn from(text: &str) -> Self {
        Self::Called(text.into())
    }
}

impl From<String> for Whom {
    fn from(text: String) -> Self {
        Self::Called(text)
    }
}

impl From<Name> for Whom {
    fn from(name: Name) -> Self {
        Self::Named(name)
    }
}

impl Event {
    /// Seconds from the start.
    pub fn at(&self) -> f64 {
        match self {
            Event::Walk { at, .. }
            | Event::Launch { at, .. }
            | Event::LaunchAt { at, .. }
            | Event::Smoke { at, .. }
            | Event::Steer { at, .. }
            | Event::Drive { at, .. }
            | Event::Turn { at, .. }
            | Event::Add { at, .. }
            | Event::AddPerson { at, .. }
            | Event::Vanish { at, .. }
            | Event::Away { at, .. }
            | Event::Back { at, .. }
            | Event::Change { at, .. }
            | Event::LetGo { at, .. }
            | Event::Strike { at, .. }
            | Event::Join { at, .. }
            | Event::Work { at, .. }
            | Event::Cut { at, .. }
            | Event::Play { at, .. } => *at,
        }
    }

    /// The step in which it happens.
    pub fn step(&self) -> u64 {
        (self.at() / DT).round() as u64
    }
}

/// How smoke comes out of something, whatever that is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Smoke {
    /// Cubic metres that it fills thickly once it has slowed down. It goes on growing and gets thinner.
    pub amount: f64,
    /// Metres per second at which it comes out.
    pub speed: f64,
    /// Metres across of what it comes out of.
    pub width: f64,
    /// 0 is as cool as the air. Hotter smoke rises faster, and from about 0.3 it glows. 1 is burning powder.
    #[serde(default)]
    pub heat: f64,
    /// Seconds for which it comes out.
    #[serde(default = "a_moment")]
    pub lasts: f64,
    /// The share of red, green and blue light that it sends on.
    #[serde(default = "white_smoke")]
    pub color: [f32; 3],
}

fn a_moment() -> f64 {
    0.05
}

fn white_smoke() -> [f32; 3] {
    [0.93, 0.92, 0.9]
}

/// Smoke that something blew out, in the world. All that becomes of it follows from this, the wind and the time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blown {
    pub time: f64,
    pub place: DVec3,
    /// With length 1.
    pub direction: DVec3,
    /// Of what it came out of, m/s.
    pub velocity: DVec3,
    /// What it came out of, and where on it. Smoke outlasts its source, so ask [`Frame::object`].
    pub from: (Name, DVec3),
    pub smoke: Smoke,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Follow {
    /// `position` and `look_at` are world coordinates.
    #[default]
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
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u64,
    pub position: DVec3,
    pub radius: f64,
}

/// Which of the things that move. See [`Frame::lost`] and [`Splash::what`].
///
/// **Weak spot:** a text can go to another thing once its own is gone. To remember a thing, keep its [`Name`]. New reports
/// carry a `Name` from the start. See "Known weak spots" in `docs/LATER.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lost {
    Object(String),
    Character(String),
    /// By [`Projectile::id`].
    Projectile(u64),
}

/// A projectile hit during this step. `object` is the everyday name of what it hit, which later another thing can have.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    pub projectile: u64,
    pub object: String,
    pub point: DVec3,
    pub normal: DVec3,
    pub impulse: f64,
    /// Which piece it struck first, if that object is made of any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<PieceName>,
    /// What the projectile and the object are called for good. Only an impact from an older save has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<[Name; 2]>,
}

/// As derived, but without a piece it reads as it did before there were any, and the lasting names never show:
/// `cargo xtask same` compares this text.
impl std::fmt::Debug for Impact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { projectile, object, point, normal, impulse, piece, names: _ } = self;
        let mut text = f.debug_struct("Impact");
        text.field("projectile", projectile).field("object", object);
        text.field("point", point).field("normal", normal).field("impulse", impulse);
        if let Some(piece) = piece {
            text.field("piece", piece);
        }
        text.finish()
    }
}

/// Something met the water during this step: it fell in, was fired in or was dropped. Things that float in it or bob about
/// make none, nor do things that come up through it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Splash {
    pub what: Lost,
    /// On the water's surface.
    pub point: DVec3,
    /// Relative to the water, just before.
    pub velocity: DVec3,
    /// Of the water there.
    pub water: DVec3,
    /// Of a disc as large as what it looks like from ahead, metres.
    pub radius: f64,
    /// Joules that the water takes from it near the surface. A ball from a cannon keeps most of its own.
    pub energy: f64,
}

/// Everything the renderer needs. It never touches physics directly.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Frame {
    pub time: f64,
    /// Steps taken.
    pub step: u64,
    /// See [`Self::since`].
    pub news: Arc<News>,
    pub objects: Vec<Named<Pose>>,
    /// What they are called for good, in the same order. A text can go to another thing once its own is gone.
    pub names: Vec<Name>,
    /// Each position is at the feet, and -Z is where they look. People stay upright.
    pub characters: Vec<Named<Pose>>,
    /// What they are called for good, in the same order.
    #[serde(default)]
    pub people: Vec<Name>,
    /// How they walk, in the same order.
    pub strides: Vec<Stride>,
    pub projectiles: Vec<Projectile>,
    pub impacts: Vec<Impact>,
    pub splashes: Vec<Splash>,
    /// What was blown out in this step.
    pub blown: Vec<Blown>,
    /// What fell out of the world in this step, once each: 50 m below the lowest thing that can't move and, at sea,
    /// below calm water. Balls are gone then. Objects and people go on falling, and a game decides what to do.
    pub lost: Vec<Lost>,
    /// Of the scenario's objects, those that have gone or are away. They keep their place in `objects`, and stand still
    /// there. Whatever was added, and every person, leaves its list instead.
    pub gone: Vec<String>,
    /// All joints that hold now, in the order of their names. It is another `Arc` only if one came, went or was worked.
    #[serde(default)]
    pub joints: Arc<Vec<Tied>>,
    /// How they are doing, in the same order.
    #[serde(default)]
    pub strained: Vec<Strained>,
    /// Joints that went in this step without anybody asking for it, and those that were cut, once each.
    #[serde(default)]
    pub broken: Vec<Break>,
    /// Pieces that broke in this step. All there ever were: [`Runner::breaks`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub snapped: Vec<SnapReport>,
    /// What is left of ropes and other joints that broke or were cut: both ends of each, the oldest first. At most
    /// [`REMAINS`], and then the oldest goes. It is another `Arc` only if one came or went.
    #[serde(default, skip_serializing_if = "none")]
    pub remains: Arc<Vec<Remain>>,
    /// Sticks that lost a load and swing now. Drawn only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swinging: Vec<Swinging>,
    /// Sticks that a joint can bend. No save keeps it, as it follows from the joints. See [`Self::bent`].
    #[serde(skip)]
    pub bends: Arc<Vec<Bend>>,
    /// Of each thing, its pieces that have marks or broke, and how to draw them. It is another `Arc` only if one changed, and
    /// so is each list in it. No save keeps it: it follows from the breaks and the scars.
    #[serde(skip)]
    pub worn: Arc<std::collections::BTreeMap<Name, Arc<Vec<Arc<Worn>>>>>,
    /// Which pieces a thing holds: of each that no longer holds all it was made of, and of each that came off one. Whole
    /// things aren't in it. Of a piece that broke, its stretches are. It is another `Arc` only if one changed, and so is
    /// each list in it. No save keeps it: it follows from the shapes, so it is right after loading too.
    #[serde(skip)]
    pub pieces: Arc<std::collections::BTreeMap<Name, Arc<Vec<PieceName>>>>,
}

fn none(remains: &Arc<Vec<Remain>>) -> bool {
    remains.is_empty()
}

impl Frame {
    /// What came and went after the step `read`, for a reader that remembers which frame it saw last, by [`Self::step`].
    pub fn since(&self, read: Option<u64>) -> Since<'_> {
        self.news.since(self.step, read)
    }

    /// Everything that came while the scene ran and hasn't gone, in that order. Before them, those of the scenario's things
    /// that got another body.
    pub fn there(&self) -> &[std::sync::Arc<Born>] {
        self.news.there()
    }

    /// What the thing with this name is called in the lists above. `None` if it has no row there. The scenario's own
    /// objects keep theirs for good, also when they are away or gone: [`Self::gone`] lists those.
    pub fn text(&self, name: Name) -> Option<&str> {
        if let Some(object) = self.object(name) {
            return Some(&object.name);
        }
        let there = self.there();
        match there.binary_search_by_key(&name, |born| born.name) {
            Ok(place) => Some(there[place].text()),
            Err(_) => self.characters.iter().map(|who| &*who.name).find(|text| Name::made(text) == name),
        }
    }

    /// `None` if it has no row. While one of the scenario's own objects is away, and once it is gone, its row says where
    /// it was last: [`Self::gone`] lists those.
    pub fn object(&self, name: Name) -> Option<&Named<Pose>> {
        self.objects.get(self.names.iter().position(|other| *other == name)?)
    }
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
    /// The loose water in an object that has [`Object::loose`]. The box's space is the object's own.
    ///
    /// None of these four has an answer of its own, so that nothing that wraps a simulation can forget to pass them on.
    fn loose(&self, object: &str) -> Option<&eng_ocean::pieces::Tank>;
    /// The sea that came into such an object in the last step.
    fn came(&self, object: &str) -> &[Came];
    /// How far the sea has climbed up the sides of such an object.
    fn rises(&self, object: &str) -> &[Rise];
    /// The water that left such an object and hasn't met the sea yet, in the world.
    fn flying(&self) -> &[Flying];
}
