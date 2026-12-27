# Milestone 1: shared interfaces and fixed definitions

- **Status:** Accepted
- The code below was compiled together and the example files were parsed on 2026-12-24 (Rust 1.97.1, glam 0.33). The function bodies don't exist yet.
- Task [FOUNDATION](../../collab/tasks/TASK-0-foundation.md) turns this into real crates. After that **the code is the source of truth** and this file is history.

## Who depends on whom

```text
eng-core  <-  eng-ocean, eng-physics  <-  eng-assets  <-  eng-sim  <-  eng-bevy  <-  xtask, sandboxes
```

- `eng-ocean` and `eng-physics` don't know about each other. `eng-sim` connects them.
- `eng-sim` has no Bevy, so all physics gates run without building Bevy.
- `eng-assets` holds the model manifest that the cooker writes and that simulation, rendering and the water mask all read.
- `eng-bevy` only reads `Frame`, `Scenario`, `SeaState` and `AssetManifest`. It can be built against fake frames before physics exists.

## Changing an interface
- **Adding** something: do it in your own PR and mention it in the description.
- **Changing or removing** something: message the coordinator, who makes the change in its own small PR.

## `eng-core`

```rust
pub use glam::{DQuat, DVec3, Vec3};
use serde::{Deserialize, Serialize};

/// Fixed simulation step, seconds.
pub const DT: f64 = 1.0 / 60.0;
pub const GRAVITY: f64 = 9.81;
pub const WATER_DENSITY: f64 = 1025.0;

/// World-space position and rotation. Metres, +Y up, right-handed, forward is -Z.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose { pub position: DVec3, pub rotation: DQuat }

/// World-space velocities: m/s, rad/s. `linear` is measured at the centre of mass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motion { pub linear: DVec3, pub angular: DVec3 }

/// A force in newtons applied at a world-space point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForceAt { pub force: DVec3, pub point: DVec3 }
```

## `eng-ocean`

```rust
use eng_core::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSample { pub height: f64, pub normal: DVec3, pub velocity: DVec3 }

pub trait WaterSurface: Send + Sync {
    /// The surface directly above or below world (x, z) at time `t`.
    /// Implementations must undo Gerstner's sideways displacement.
    fn sample(&self, x: f64, z: f64, t: f64) -> WaterSample;
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wave {
    pub amplitude: f64,
    pub wavelength: f64,
    /// Direction of travel, degrees clockwise from north (-Z).
    pub heading_deg: f64,
    /// Sideways motion relative to `amplitude`: 0 = plain sine, 1 = full circular motion.
    pub steepness: f64,
    /// Radians.
    pub phase: f64,
}

/// Loaded from `*.sea.ron`. The renderer uses the same values and the same formula.
/// Loading rejects seas that would fold: the sum of k * amplitude * steepness must be below 1.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SeaState { pub waves: Vec<Wave> }

/// A vertical column of hull, in body space.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FloatColumn { pub bottom: DVec3, pub height: f64, pub area: f64 }

/// Drag is per second: each column resists with drag * (hull mass / column count) * relative speed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HullFloat { pub columns: Vec<FloatColumn>, pub drag_vertical: f64, pub drag_horizontal: f64 }

/// Pure function: no physics engine needed, so it can be tested alone.
/// `mass` is the body's mass. Each force acts at the centre of the column's submerged part,
/// not at its bottom. Replaces the contents of `out`.
#[allow(clippy::too_many_arguments)]
pub fn buoyancy(water: &dyn WaterSurface, hull: &HullFloat, mass: f64, pose: &Pose, center_of_mass: DVec3, motion: &Motion, t: f64, out: &mut Vec<ForceAt>) {
    let _ = (water, hull, mass, pose, center_of_mass, motion, t);
    out.clear();
    todo!()
}
```

**Wave formula.** The Rust code and the shader must both use this one. For each wave, `D = (sin heading, -cos heading)` in (x, z), `k = 2π / wavelength`, `ω = sqrt(9.81 k)` and `θ = k (D · p) - ω t + phase`, where `p` is the undisturbed point:

```text
sideways = Σ steepness * amplitude * D * cos θ
height   = Σ amplitude * sin θ
```

## `eng-physics`

```rust
use eng_core::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CharacterId(pub u64);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Shape {
    Box { half: Vec3 },
    Sphere { radius: f32 },
    Capsule { half_height: f32, radius: f32 },
    Hull { points: Vec<Vec3> },
    Compound { parts: Vec<(Pose, Shape)> },
    /// Static bodies only.
    Mesh { vertices: Vec<Vec3>, triangles: Vec<[u32; 3]> },
    /// Scenario files only: `eng-sim` swaps in the model's colliders. Physics rejects it.
    FromModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyKind { Static, Kinematic, Dynamic }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layer { World, Hull, Prop, Projectile, Debris, Sensor }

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
pub struct BodyState { pub pose: Pose, pub motion: Motion, pub center_of_mass: DVec3, pub asleep: bool }

/// Contacts from the last step, in a deterministic order. `impulse` is in real newton-seconds.
#[derive(Clone, Copy, Debug)]
pub struct Contact { pub a: BodyId, pub b: BodyId, pub point: DVec3, pub normal: DVec3, pub depth: f64, pub impulse: f64, pub started: bool }

#[derive(Clone, Copy, Debug)]
pub struct RayHit { pub body: BodyId, pub point: DVec3, pub normal: DVec3, pub distance: f64 }

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CharacterDesc { pub height: f64, pub radius: f64, pub mass: f64, pub position: DVec3 }

/// `walk` is the wanted velocity relative to whatever the character stands on.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct CharacterInput { pub walk: DVec3, pub jump: bool }

#[derive(Clone, Copy, Debug)]
pub struct CharacterState { pub position: DVec3, pub velocity: DVec3, pub ground: Option<BodyId>, pub grounded: bool }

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
    /// Moves a kinematic body so it arrives at `target` after the next step.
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
```

## `eng-assets`

```rust
use eng_core::*;
use eng_ocean::*;
use eng_physics::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// `<name>.model.ron`, written by the cooker. Everything is in the model's own space, metres.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AssetManifest {
    /// Relative to the manifest.
    pub gltf_path: PathBuf,
    /// Most detailed first. Empty means "draw the whole file".
    pub lods: Vec<Lod>,
    /// `None` for models that are only drawn.
    pub colliders: Option<Shape>,
    pub center_of_mass: Option<DVec3>,
    pub float: Option<HullFloat>,
    /// Closed volume that water must not be drawn in.
    pub interior_mask: Option<MaskMesh>,
    /// Named points such as `cannon_port_01` or `helm`. Forward is -Z.
    pub sockets: Vec<Socket>,
}

/// Draw only these glTF nodes while the model is at least `min_screen_height` pictures high. 1 fills the picture, and up
/// to 20 is for a big model seen from close by. From inside the ball around it, it counts as endlessly high.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lod { pub nodes: Vec<String>, pub min_screen_height: f32 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaskMesh { pub vertices: Vec<Vec3>, pub triangles: Vec<[u32; 3]> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Socket { pub name: String, pub pose: Pose }
```

## `eng-sim`

```rust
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
    /// Left out for a scene on land.
    pub sea: Option<PathBuf>,
    pub objects: Vec<Object>,
    pub characters: Vec<Person>,
    pub events: Vec<Event>,
    pub cameras: Vec<Camera>,
    pub shots: Vec<Shot>,
    /// Only changes the pictures, never the simulation.
    #[serde(default)]
    pub light: Light,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light { #[default] Noon, Morning, Sunset, Overcast }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Named<T> { pub name: String, pub value: T }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    pub name: String,
    pub body: BodyDesc,
    /// `None` uses the model's float data, if it has any.
    pub float: Option<HullFloat>,
    /// Name of a cooked model, loaded as `<name>.model.ron`. `None` draws the collision shape.
    pub model: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    Walk { at: f64, character: String, input: CharacterInput },
    /// `offset` and `direction` are in the space of object `from`. `speed` is relative to the
    /// muzzle: the ball also gets the ship's velocity at that point, including rotation.
    /// The ship gets an equal and opposite impulse there.
    Launch { at: f64, from: String, offset: DVec3, direction: DVec3, speed: f64, radius: f64, mass: f64 },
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
pub struct Camera { pub name: String, pub follow: Follow, pub position: DVec3, pub look_at: DVec3, pub fov_deg: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot { pub at: f64, pub camera: String }

/// Something fired during the run. `id` is never reused, so frames can be interpolated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile { pub id: u64, pub position: DVec3, pub radius: f64 }

/// A projectile hit during this step. `object` is the scenario name of what it hit.
#[derive(Clone, Debug, PartialEq)]
pub struct Impact { pub projectile: u64, pub object: String, pub point: DVec3, pub normal: DVec3, pub impulse: f64 }

/// Everything the renderer needs. It never touches physics directly.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub time: f64,
    pub objects: Vec<Named<Pose>>,
    pub characters: Vec<Named<Pose>>,
    pub projectiles: Vec<Projectile>,
    pub impacts: Vec<Impact>,
    /// What met the water in this step. See `Splash` in `eng-sim`.
    pub splashes: Vec<Splash>,
}

#[derive(Debug, thiserror::Error)]
pub enum SimError {
    #[error("{path}: {message}")]
    Scenario { path: PathBuf, message: String },
    #[error(transparent)]
    Physics(#[from] PhysicsError),
}

pub trait SimApi: Sized {
    fn load(scenario: &Path) -> Result<Self, SimError>;
    fn scenario(&self) -> &Scenario;
    /// The manifest of an object's model, if it has one.
    fn model(&self, object: &str) -> Option<&AssetManifest>;
    fn sea(&self) -> Option<&SeaState>;
    fn step(&mut self) -> Result<(), SimError>;
    fn frame(&self) -> &Frame;
}
```

**Model data.** When an object has a `model`, `eng-sim` uses the manifest for anything the scenario leaves out: `shape: FromModel`, `center_of_mass: None` and `float: None`. Mass always comes from the scenario's `BodyDesc`.

The two traits exist so tests can use fakes. The real types are `eng_physics::World` and `eng_sim::Sim`.

## Example files

`m1.sea.ron`, the test sea. Gate 5 uses it as it is, the others also a rougher version:

```ron
(waves: [
    (amplitude: 1.0, wavelength: 90.0, heading_deg: 143.0, steepness: 0.4, phase: 0.0),
    (amplitude: 0.6, wavelength: 55.0, heading_deg: 107.0, steepness: 0.4, phase: 1.3),
    (amplitude: 0.3, wavelength: 31.0, heading_deg: 204.0, steepness: 0.3, phase: 2.1),
])
```

A small scenario:

```ron
#![enable(implicit_some)]
(
    seed: 1,
    duration: 10.0,
    sea: "m1.sea.ron",
    objects: [
        (
            name: "raft",
            body: (
                kind: Dynamic, layer: Hull, shape: Box(half: (4.0, 0.5, 8.0)),
                pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 65600.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: (
                drag_vertical: 0.8, drag_horizontal: 0.15,
                columns: [
                    (bottom: (-2.0, -0.5, -4.0), height: 1.0, area: 32.0),
                    (bottom: ( 2.0, -0.5, -4.0), height: 1.0, area: 32.0),
                    (bottom: (-2.0, -0.5,  4.0), height: 1.0, area: 32.0),
                    (bottom: ( 2.0, -0.5,  4.0), height: 1.0, area: 32.0),
                ],
            ),
            model: None,
        ),
        (
            name: "crate",
            body: (
                kind: Dynamic, layer: Prop, shape: Box(half: (0.4, 0.4, 0.4)),
                pose: (position: (0.0, 0.95, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
                motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)),
                mass: 20.0, center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false,
            ),
            float: None,
            model: None,
        ),
    ],
    characters: [],
    events: [Launch(at: 2.0, from: "raft", offset: (0.0, 1.5, -8.0), direction: (0.0, 0.0, -1.0), speed: 400.0, radius: 0.08, mass: 14.5)],
    cameras: [
        (name: "side", follow: World, position: (30.0, 8.0, 0.0), look_at: (0.0, 0.0, 0.0), fov_deg: 45.0),
        (name: "aboard", follow: FollowPose("raft"), position: (0.0, 2.2, 6.0), look_at: (0.0, 1.0, 0.0), fov_deg: 60.0),
    ],
    shots: [(at: 5.0, camera: "side")],
)
```

A cooked model manifest:

```ron
#![enable(implicit_some)]
(
    gltf_path: "test-raft.glb",
    lods: [(nodes: ["raft_LOD0"], min_screen_height: 0.2), (nodes: ["raft_LOD1"], min_screen_height: 0.0)],
    colliders: Box(half: (4.0, 0.5, 8.0)),
    center_of_mass: None,
    float: None,
    interior_mask: None,
    sockets: [(name: "cannon", pose: (position: (0.0, 1.5, -8.0), rotation: (0.0, 0.0, 0.0, 1.0)))],
)
```

## Fixed definitions

| Thing | Value |
|---|---|
| Calm sea | `SeaState` with no waves |
| Test sea | `m1.sea.ron` above |
| Rolling deck | Kinematic deck, 15° roll and 6° pitch amplitude |
| Test hull | Generated in code: 56 m long, 14 m wide, 9 m deep, 3,500 t, flat deck with 1.2 m sides, hollow below, made of convex parts. Origin at the centre of the deck surface |
| Test hull ballast | `center_of_mass: (0, -5, 0)`: 4 m above the keel and 0.36 m below the waterline. Calculated draft 4.36 m |
| Target hull | Same shape, carrying a 6 × 6 m, 5 cm thick plank wall |
| Crate | 0.8 m cube, 20 kg, stacked in two columns of five |
| Character | 1.8 m tall, 0.3 m radius, 80 kg, walks at 1.4 m/s |
| Cannonball | 0.08 m radius, 14.5 kg, `continuous: true`. 400 m/s relative to the muzzle, plus the ship's velocity at that point |
| Settled | 5 s after the start of a test |
| Moving crate (gate 6) | Faster than 0.1 m/s relative to the deck. "While moving" counts only the contacts of these crates |
| "Expected point" of a hit | Within 10 cm of where the ball's path (muzzle velocity, ship velocity and gravity) meets the moving plank |
| Cooked model tolerance | Vertices within 1 mm of the source, including in animated poses |
| Image size | 1280 × 720 for checks, 1920 × 1080 for pictures sent to `@saaf1` |
