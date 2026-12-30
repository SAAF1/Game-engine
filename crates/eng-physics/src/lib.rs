//! Rigid bodies, contacts and characters. The only crate that may touch `oxijolt`.
//! Everything in and out is in metres, kilograms, newtons and seconds.

mod character;
mod climbing;
mod contacts;
mod exact;
pub mod fake;
mod ground;
mod ladder;
mod layers;
mod rest;
mod room;
mod save;
mod shape;
mod stride;
mod units;
mod world;

pub use ground::HeightGround;
pub use save::Loaded;
pub use shape::center_of_mass;
pub use stride::{STEP_LENGTH, Stride, StrideCounter};
pub use world::World;

use eng_core::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BodyId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CharacterId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LadderId(pub u64);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Box {
        half: Vec3,
    },
    Sphere {
        radius: f32,
    },
    Capsule {
        half_height: f32,
        radius: f32,
    },
    Hull {
        points: Vec<Vec3>,
    },
    Compound {
        parts: Vec<(Pose, Shape)>,
    },
    /// Static bodies only.
    Mesh {
        vertices: Vec<Vec3>,
        triangles: Vec<[u32; 3]>,
    },
    /// Static bodies only.
    Ground(HeightGround),
    /// Scenario files only: `eng-sim` swaps in the model's colliders. Physics rejects it.
    FromModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyKind {
    Static,
    Kinematic,
    Dynamic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layer {
    World,
    Hull,
    Prop,
    Projectile,
    Debris,
    Sensor,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BodyDesc {
    pub kind: BodyKind,
    pub layer: Layer,
    pub shape: Shape,
    pub pose: Pose,
    pub motion: Motion,
    /// Kilograms, up to 10,000 t. Ignored for static bodies.
    pub mass: f64,
    /// Body-space centre of mass. `None` uses the shape's own.
    pub center_of_mass: Option<DVec3>,
    pub friction: f32,
    pub restitution: f32,
    /// Sweep the body so it can't tunnel. Use for projectiles.
    pub continuous: bool,
}

/// What a body is made of from now on. Like in [`BodyDesc`].
#[derive(Clone, Debug)]
pub struct NewShape {
    pub shape: Shape,
    pub mass: f64,
    pub center_of_mass: Option<DVec3>,
}

#[derive(Clone, Copy, Debug)]
pub struct BodyState {
    pub pose: Pose,
    pub motion: Motion,
    /// World space, unlike [`BodyDesc::center_of_mass`].
    pub center_of_mass: DVec3,
    /// Kilograms. `None` if nothing can push it: static and kinematic bodies.
    pub mass: Option<f64>,
    pub asleep: bool,
}

/// Contacts from the last step, in a deterministic order. A pair of compound bodies can touch in
/// several places, with one contact each. Sleeping bodies report none.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Contact {
    pub a: BodyId,
    pub b: BodyId,
    pub point: DVec3,
    /// Points from `a` to `b`.
    pub normal: DVec3,
    /// How far they overlap, metres. Slightly negative when they are about to touch.
    pub depth: f64,
    /// The blow of a new contact, newton-seconds: an estimate for the two bodies alone.
    /// 0 for contacts that last, because Jolt doesn't report the force of resting weight.
    pub impulse: f64,
    /// A new hit: these two weren't touching here before this step, or came down hard on another corner.
    pub started: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct RayHit {
    pub body: BodyId,
    pub point: DVec3,
    pub normal: DVec3,
    pub distance: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CharacterDesc {
    pub height: f64,
    pub radius: f64,
    pub mass: f64,
    /// World position of the feet: the lowest point of the capsule.
    pub position: DVec3,
}

/// `walk` is the wanted velocity relative to whatever the character stands on.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterInput {
    pub walk: DVec3,
    pub jump: bool,
    /// How tall to be, metres: less than [`CharacterDesc::height`] to stoop or crouch. `None` stands
    /// up. Nobody gets taller until there is room for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Wanted speed along a ladder, m/s, negative for down. Someone with a ladder in reach takes hold
    /// of it, and stops walking until they get off at an end. `None` lets go.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub climb: Option<f64>,
}

/// A line on a body that people can climb: a ladder, or stairs too steep to walk. The body's shape
/// should have its rungs or treads behind the line. Climb from about 50 to 90 degrees.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LadderDesc {
    /// Body space, on the front of the lowest and highest rung, in the middle. The top is level with
    /// the floor it leads to. Without a floor there, people stop a metre below the top.
    pub bottom: DVec3,
    pub top: DVec3,
    /// Body space, from the ladder to the climber.
    pub facing: DVec3,
    /// Clear width, metres. In less than their own, people climb in the middle.
    pub width: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct CharacterState {
    /// World position of the feet.
    pub position: DVec3,
    pub velocity: DVec3,
    /// What they stand on, or climb.
    pub ground: Option<BodyId>,
    /// False on a ladder.
    pub grounded: bool,
    pub ladder: Option<LadderId>,
    /// How tall they are now, metres.
    pub height: f64,
    /// How far what they stand on is through their feet, metres, because something overhead that doesn't give way
    /// keeps them down: a lift under a ceiling. 0 for everyone else. What that does to them is up to the game.
    pub squeezed: f64,
    /// How they walk. Pictures and footsteps both follow it.
    pub stride: Stride,
    /// They have stood still for a while, and are only carried along by what they stand on.
    pub resting: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PhysicsError {
    #[error("no such body or character")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    /// Something is in the way, or physics has as many bodies as it takes. There may be room later.
    #[error("there is no room for it")]
    NoRoom,
    /// A save doesn't hold the mesh or height map of this body, and nobody handed it over.
    #[error("can't load this save: it needs the ground of body {}", .0.0)]
    GroundMissing(BodyId),
    #[error("can't load this save: the ground of body {} has changed since", .0.0)]
    GroundChanged(BodyId),
}

pub trait PhysicsApi {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError>;
    /// Many at once take much less time than one by one. Each gets an answer of its own, in the same order.
    fn add_bodies(&mut self, descs: &[BodyDesc]) -> Vec<Result<BodyId, PhysicsError>> {
        descs.iter().map(|desc| self.add_body(desc)).collect()
    }
    /// Like [`add_bodies`](Self::add_bodies), but whatever would stick in something solid, in a person or in one of those
    /// before it is refused with [`PhysicsError::NoRoom`]. The ground of a map is never refused.
    fn add_where_free(&mut self, descs: &[BodyDesc]) -> Vec<Result<BodyId, PhysicsError>> {
        self.add_bodies(descs)
    }
    /// Gives a body another shape in place, so whatever hangs on it, stands on it or lies on it stays. Only what is
    /// near a part that came or went wakes. `pieces` came off it and are bodies already: what lay on this body doesn't
    /// land on them. Returns its new centre of mass, in its own space. If it is refused, nothing has changed.
    fn change_body(&mut self, id: BodyId, new: &NewShape, pieces: &[BodyId]) -> Result<DVec3, PhysicsError>;
    /// How many more bodies there is room for. A character takes one too.
    fn room(&self) -> usize {
        usize::MAX
    }
    fn remove_body(&mut self, id: BodyId) -> Result<(), PhysicsError>;
    /// Each may be named only once.
    fn remove_bodies(&mut self, ids: &[BodyId]) -> Result<(), PhysicsError> {
        ids.iter().try_for_each(|id| self.remove_body(*id))
    }
    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError>;
    /// How easily it turns about its centre of mass, in world space, per kg m2. Zero for what can't be pushed.
    fn inverse_inertia(&self, id: BodyId) -> Result<DMat3, PhysicsError>;
    fn set_pose(&mut self, id: BodyId, pose: Pose) -> Result<(), PhysicsError>;
    fn set_motion(&mut self, id: BodyId, motion: Motion) -> Result<(), PhysicsError>;
    /// Moves a kinematic body so it arrives at `target` after the next step, then stops there
    /// unless it gets another target.
    fn move_kinematic(&mut self, id: BodyId, target: Pose) -> Result<(), PhysicsError>;
    /// Lasts for the next step only.
    fn add_force(&mut self, id: BodyId, force: ForceAt) -> Result<(), PhysicsError>;
    /// Newton-seconds at a world point.
    fn add_impulse(&mut self, id: BodyId, impulse: ForceAt) -> Result<(), PhysicsError>;
    fn cast_ray(&self, from: DVec3, to: DVec3, ignore: &[BodyId]) -> Option<RayHit>;
    /// Goes away with its body.
    fn add_ladder(&mut self, body: BodyId, desc: &LadderDesc) -> Result<LadderId, PhysicsError>;
    fn remove_ladder(&mut self, id: LadderId) -> Result<(), PhysicsError>;
    /// Makes it part of another body, in the same place in the world. Whoever is on it stays on it.
    fn move_ladder(&mut self, id: LadderId, to: BodyId) -> Result<(), PhysicsError>;
    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError>;
    /// Refuses them with [`PhysicsError::NoRoom`] if they would stick in something solid or in somebody else.
    /// They start with this velocity, m/s.
    fn add_character_where_free(&mut self, desc: &CharacterDesc, velocity: DVec3) -> Result<CharacterId, PhysicsError>;
    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError>;
    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError>;
    /// Someone who rests finds out again what is around them. Call it for causes that physics doesn't know, such as water.
    fn wake_character(&mut self, id: CharacterId) -> Result<(), PhysicsError>;
    fn character(&self, id: CharacterId) -> Result<CharacterState, PhysicsError>;
    /// Advances bodies, then characters, by `DT`.
    fn step(&mut self) -> Result<(), PhysicsError>;
    fn contacts(&self) -> &[Contact];
}
