//! Rigid bodies, contacts and characters. The only crate that may touch `oxijolt`.
//! Everything in and out is in metres, kilograms, newtons and seconds.

mod character;
mod contacts;
pub mod fake;
mod ground;
mod layers;
mod shape;
mod units;
mod world;

pub use ground::HeightGround;
pub use world::World;

use eng_core::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CharacterId(pub u64);

#[derive(Clone, Debug, Serialize, Deserialize)]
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

#[derive(Clone, Copy, Debug)]
pub struct BodyState {
    pub pose: Pose,
    pub motion: Motion,
    /// World space, unlike [`BodyDesc::center_of_mass`].
    pub center_of_mass: DVec3,
    pub asleep: bool,
}

/// Contacts from the last step, in a deterministic order. A pair of compound bodies can touch in
/// several places, with one contact each. Sleeping bodies report none.
#[derive(Clone, Copy, Debug)]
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
pub struct CharacterInput {
    pub walk: DVec3,
    pub jump: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CharacterState {
    /// World position of the feet.
    pub position: DVec3,
    pub velocity: DVec3,
    pub ground: Option<BodyId>,
    pub grounded: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PhysicsError {
    #[error("no such body or character")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
}

pub trait PhysicsApi {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError>;
    fn remove_body(&mut self, id: BodyId) -> Result<(), PhysicsError>;
    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError>;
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
    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError>;
    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError>;
    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError>;
    fn character(&self, id: CharacterId) -> Result<CharacterState, PhysicsError>;
    /// Advances bodies, then characters, by `DT`.
    fn step(&mut self) -> Result<(), PhysicsError>;
    fn contacts(&self) -> &[Contact];
}
