//! Deterministic adversarial scene generator and shrinkable scene intermediate representation.
//!
//! Every generated scene is pure data (`SceneSpec`) built strictly from a `(SceneKind, seed)` pair
//! so that:
//! 1. Any failing seed can be replayed identically on any machine.
//! 2. The delta-minimizer (`shrink.rs`) can mutate/prune any `SceneSpec` cleanly and verify the
//!    exact same fault still triggers.

use crate::rng::Rng;
use eng_core::{DQuat, DVec3, Motion, Pose, Vec3};
use eng_ocean::{GerstnerOcean, HullFloat, SeaState, WaterSurface, Wave};
use eng_physics::{BodyDesc, BodyKind, CharacterDesc, CharacterInput, HeightGround, LadderDesc, Layer, Shape};
use serde::{Deserialize, Serialize};

/// All 10 adversarial scene families tested by `breaker`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SceneKind {
    CalmHull,
    RoughHull,
    CratesAndDecks,
    GroundTerrain,
    Characters,
    Projectiles,
    RonSea,
    RonWeather,
    RonScenario,
    PhysicsApiEdge,
}

impl SceneKind {
    pub const ALL: [Self; 10] = [
        Self::CalmHull,
        Self::RoughHull,
        Self::CratesAndDecks,
        Self::GroundTerrain,
        Self::Characters,
        Self::Projectiles,
        Self::RonSea,
        Self::RonWeather,
        Self::RonScenario,
        Self::PhysicsApiEdge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::CalmHull => "calm_hull",
            Self::RoughHull => "rough_hull",
            Self::CratesAndDecks => "crates_and_decks",
            Self::GroundTerrain => "ground_terrain",
            Self::Characters => "characters",
            Self::Projectiles => "projectiles",
            Self::RonSea => "ron_sea",
            Self::RonWeather => "ron_weather",
            Self::RonScenario => "ron_scenario",
            Self::PhysicsApiEdge => "physics_api_edge",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// A body with optional buoyancy and kinematic drive for physics worlds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimBody {
    pub label: String,
    pub desc: BodyDesc,
    pub float: Option<HullFloat>,
    pub kinematic: Option<KinematicDrive>,
    /// Optional tick at which this body is removed mid-run.
    pub remove_at_step: Option<usize>,
    /// Floor/deck surface y-level (world or deck-local) for tunneling checks, if applicable.
    pub expected_above_y: Option<f64>,
    /// Index of supporting body (if crate is spawned on top of a hull/deck).
    pub supported_by: Option<usize>,
    /// Supporting deck's local top Y (for tunneling checks in deck frame).
    pub deck_top_local_y: Option<f64>,
    /// Supporting deck's half-extents (x, z) so off-edge falls aren't flagged as tunneling.
    pub deck_half_xz: Option<(f64, f64)>,
}

/// Kinematic motion pattern for a moving deck or obstacle.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum KinematicDrive {
    Oscillate { origin: Pose, amp_y: f64, amp_roll: f64, amp_pitch: f64, freq_rad_s: f64 },
    Translate { origin: Pose, velocity: DVec3 },
    TeleportAt { step: usize, target: Pose },
}

/// A character and scripted inputs over time.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimCharacter {
    pub label: String,
    pub desc: CharacterDesc,
    /// `(step, input)` schedule sorted by step.
    pub inputs: Vec<(usize, CharacterInput)>,
    /// Whether this character starts on unobstructed flat ground/deck (for stuck/launch checks).
    pub expect_free_walk: bool,
    /// Minimum valid world Y below which the character tunneled through ground/deck.
    pub floor_y: Option<f64>,
    /// Maximum valid world Y above which the character tunneled through a static ceiling.
    #[serde(default)]
    pub ceiling_y: Option<f64>,
    /// Footprint half-extents (x, z) of the floor/ground centered at origin.
    pub floor_half_xz: Option<(f64, f64)>,
}

/// A ladder attached to one body in a physics scene.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimLadder {
    pub body_idx: usize,
    pub desc: LadderDesc,
    /// Optional tick at which this ladder is removed mid-run.
    #[serde(default)]
    pub remove_at_step: Option<usize>,
}

/// A physics scene run directly on `eng-physics::World` (+ optional `eng-ocean` water).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhysicsScene {
    pub steps: usize,
    pub water: WaterSpec,
    pub bodies: Vec<SimBody>,
    pub characters: Vec<SimCharacter>,
    #[serde(default)]
    pub ladders: Vec<SimLadder>,
    /// Whether this is a calm, zero-external-energy scene where energy must not grow after settling.
    pub check_calm_energy: bool,
    /// Whether to run a double-execution determinism bit-check (can be enabled on all or sampled).
    pub check_determinism: bool,
    /// Optional raycasts `(step, from, to)` to exercise `cast_ray` during the run.
    pub rays: Vec<(usize, DVec3, DVec3)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum WaterSpec {
    None,
    Flat { height: f64 },
    Gerstner(SeaState),
}

/// A RON fuzzing test case.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RonCase {
    pub target: RonTarget,
    pub text: String,
    /// If `true`, the input is deliberately invalid and MUST be rejected with a clear error.
    pub expect_reject: bool,
    /// Description of what makes this RON hostile.
    pub mutation_desc: String,
    /// Sample queries to execute if accepted (time, x, y, z, size).
    pub queries: Vec<(f64, f64, f64, f64, f64)>,
    /// Optional companion sea RON for `RonTarget::Scenario`.
    pub sea_text: Option<String>,
    /// Steps to run if `Scenario` loads cleanly.
    pub sim_steps: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RonTarget {
    Sea,
    Weather,
    Scenario,
}

/// A direct `eng-physics` API edge-case probe (malformed inputs, extreme transforms, etc.).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiEdgeCase {
    pub description: String,
    pub ops: Vec<ApiOp>,
    /// If `true`, the first invalid op is expected to return `Err(...)` rather than `Ok` or panic.
    pub expect_err_on_bad_input: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ApiOp {
    AddBody(BodyDesc),
    AddCharacter(CharacterDesc),
    AddLadder { body_idx: usize, desc: LadderDesc },
    RemoveLadder { ladder_idx: usize },
    SetPose { body_idx: usize, pose: Pose },
    SetMotion { body_idx: usize, motion: Motion },
    MoveKinematic { body_idx: usize, target: Pose },
    AddForce { body_idx: usize, force: DVec3, point: DVec3 },
    AddImpulse { body_idx: usize, impulse: DVec3, point: DVec3 },
    CastRay { from: DVec3, to: DVec3 },
    RemoveBody { body_idx: usize },
    SetCharInput { char_idx: usize, input: CharacterInput },
    Step(usize),
}

/// Top-level shrinkable scene specification.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum SceneSpec {
    Physics(PhysicsScene),
    Ron(RonCase),
    ApiEdge(ApiEdgeCase),
}

/// Generates a deterministic adversarial scene for `(kind, seed)`.
pub fn generate(kind: SceneKind, seed: u64) -> SceneSpec {
    // Mix kind discriminant into seed so different kinds with the same numeric seed are uncorrelated.
    let mixed = seed ^ ((kind as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut rng = Rng::from_seed(mixed);
    // Run determinism bit-checks on every 5th physics scene during campaigns (always on during replay/shrink).
    let det = seed.is_multiple_of(5);

    match kind {
        SceneKind::CalmHull => SceneSpec::Physics(gen_calm_hull(&mut rng, det)),
        SceneKind::RoughHull => SceneSpec::Physics(gen_rough_hull(&mut rng, det)),
        SceneKind::CratesAndDecks => SceneSpec::Physics(gen_crates_and_decks(&mut rng, det)),
        SceneKind::GroundTerrain => SceneSpec::Physics(gen_ground_terrain(&mut rng, det)),
        SceneKind::Characters => SceneSpec::Physics(gen_characters(&mut rng, det)),
        SceneKind::Projectiles => SceneSpec::Physics(gen_projectiles(&mut rng, det)),
        SceneKind::RonSea => SceneSpec::Ron(gen_ron_sea(&mut rng)),
        SceneKind::RonWeather => SceneSpec::Ron(gen_ron_weather(&mut rng)),
        SceneKind::RonScenario => SceneSpec::Ron(gen_ron_scenario(&mut rng)),
        SceneKind::PhysicsApiEdge => SceneSpec::ApiEdge(gen_api_edge(&mut rng)),
    }
}

fn cuboid(hx: f32, hy: f32, hz: f32) -> Shape {
    Shape::Box { half: Vec3::new(hx, hy, hz) }
}

fn make_hull_float(hx: f64, hy: f64, hz: f64, rng: &mut Rng) -> HullFloat {
    let across = rng.range_usize(2, 6);
    let along = rng.range_usize(2, 8);
    let drag_v = if rng.bool(0.10) { rng.range_f64(25.0, 200.0) } else { rng.range_f64(0.3, 3.0) };
    let drag_h = if rng.bool(0.10) { rng.range_f64(25.0, 200.0) } else { rng.range_f64(0.1, 1.5) };
    HullFloat {
        columns: HullFloat::box_columns(DVec3::new(-hx, -hy, -hz), DVec3::new(hx, hy, hz), across, along),
        drag_vertical: drag_v,
        drag_horizontal: drag_h,
    }
}

fn gen_calm_hull(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    let hx = rng.range_f64(2.0, 8.0);
    let hy = rng.range_f64(1.0, 3.5);
    let hz = rng.range_f64(4.0, 18.0);
    let vol = (2.0 * hx) * (2.0 * hy) * (2.0 * hz);
    // Pick a buoyant mass between 25% and 70% of max displacement (or 5% ultra-light wide raft 8% of the time).
    let fill = if rng.bool(0.08) { rng.range_f64(0.01, 0.06) } else { rng.range_f64(0.25, 0.70) };
    let mass = (vol * eng_core::WATER_DENSITY * fill).clamp(20.0, 5_000_000.0);
    let float = make_hull_float(hx, hy, hz, rng);
    let wl = float.waterline(mass).unwrap_or(0.0);

    // Optionally place far from world origin (up to 100 km out) to test double-precision coordinates.
    let world_offset = if rng.bool(0.2) {
        DVec3::new(rng.range_f64(-100_000.0, 100_000.0), 0.0, rng.range_f64(-100_000.0, 100_000.0))
    } else {
        DVec3::ZERO
    };
    let tilt = if rng.bool(0.1) {
        // Capsized / steeply rolled hull
        DQuat::from_rotation_z(rng.range_f64(1.2, std::f64::consts::PI))
    } else if rng.bool(0.5) {
        DQuat::IDENTITY
    } else {
        rng.small_tilt(0.15)
    };
    let hull_pose = Pose { position: world_offset + DVec3::new(0.0, -wl, 0.0), rotation: tilt };
    let com_y = -hy * rng.range_f64(0.2, 0.7);

    let hull_shape = if rng.bool(0.5) {
        cuboid(hx as f32, hy as f32, hz as f32)
    } else {
        // Multi-part compound hull (flat deck + bulwarks)
        Shape::Compound {
            parts: vec![
                (Pose::IDENTITY, cuboid(hx as f32, hy as f32, hz as f32)),
                (
                    Pose { position: DVec3::new(hx - 0.15, hy + 0.5, 0.0), rotation: DQuat::IDENTITY },
                    cuboid(0.15, 0.5, hz as f32),
                ),
                (
                    Pose { position: DVec3::new(-(hx - 0.15), hy + 0.5, 0.0), rotation: DQuat::IDENTITY },
                    cuboid(0.15, 0.5, hz as f32),
                ),
            ],
        }
    };

    let mut bodies = vec![SimBody {
        label: "hull".into(),
        desc: BodyDesc {
            kind: BodyKind::Dynamic,
            layer: Layer::Hull,
            shape: hull_shape,
            pose: hull_pose,
            motion: Motion::default(),
            mass,
            center_of_mass: Some(DVec3::new(0.0, com_y, 0.0)),
            friction: rng.range_f32(0.4, 0.9),
            restitution: 0.0,
            continuous: false,
        },
        float: Some(float),
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }];

    let hull_upright = (tilt * DVec3::Y).y > 0.7;
    // Add 0..5 crates on deck.
    let n_crates = rng.range_usize(0, 6);
    for i in 0..n_crates {
        let ch = rng.range_f32(0.2, 0.6);
        let cx = rng.range_f64(-(hx - 1.0).max(0.2), (hx - 1.0).max(0.2));
        let cz = rng.range_f64(-(hz - 1.0).max(0.2), (hz - 1.0).max(0.2));
        let local = DVec3::new(cx, hy + f64::from(ch) + 0.03 + 0.02 * i as f64, cz);
        let crate_mass = rng.log_range_f64(5.0, (mass * 0.02).max(10.0));
        bodies.push(SimBody {
            label: format!("crate_{i}"),
            desc: BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Prop,
                shape: cuboid(ch, ch, ch),
                pose: Pose { position: hull_pose.point_to_world(local), rotation: hull_pose.rotation },
                motion: Motion::default(),
                mass: crate_mass,
                center_of_mass: None,
                friction: rng.range_f32(0.4, 0.9),
                restitution: rng.range_f32(0.0, 0.3),
                continuous: false,
            },
            float: None,
            kinematic: None,
            remove_at_step: None,
            expected_above_y: None,
            supported_by: hull_upright.then_some(0),
            deck_top_local_y: hull_upright.then_some(hy),
            deck_half_xz: hull_upright.then_some((hx - 0.5, hz - 0.5)),
        });
    }

    let steps = rng.range_usize(90, 240);
    PhysicsScene {
        steps,
        water: WaterSpec::Flat { height: 0.0 },
        bodies,
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false, // Buoyancy drag dissipates energy; hull stability checked by hull oracle
        check_determinism,
        rays: Vec::new(),
    }
}

fn gen_rough_sea(rng: &mut Rng) -> SeaState {
    let n = rng.range_usize(1, 7);
    let mut waves = Vec::with_capacity(n);
    // Target total fold in [0.1, 0.98] so the sea is valid yet potentially very steep.
    let target_fold = if rng.bool(0.3) { rng.range_f64(0.80, 0.98) } else { rng.range_f64(0.15, 0.75) };
    let each_fold = target_fold / n as f64;
    for _ in 0..n {
        let wavelength = rng.log_range_f64(6.0, 180.0);
        let k = std::f64::consts::TAU / wavelength;
        let steepness = rng.range_f64(0.1, 1.0);
        let amplitude = (each_fold / (k * steepness)).min(wavelength * 0.07);
        waves.push(Wave {
            amplitude,
            wavelength,
            heading_deg: rng.range_f64(0.0, 360.0),
            steepness,
            phase: rng.range_f64(0.0, std::f64::consts::TAU),
        });
    }
    SeaState { waves }
}

fn gen_rough_hull(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    let mut scene = gen_calm_hull(rng, check_determinism);
    let sea = gen_rough_sea(rng);
    // Shift the hull and deck crates to the actual wave height at t=0 so light hulls are not
    // artificially spawned metres underwater inside a wave crest.
    if let Ok(ocean) = GerstnerOcean::new(sea.clone()) {
        let pos0 = scene.bodies[0].desc.pose.position;
        let h0 = ocean.sample(pos0.x, pos0.z, 0.0).height;
        for body in &mut scene.bodies {
            body.desc.pose.position.y += h0;
        }
    }
    scene.water = WaterSpec::Gerstner(sea);
    // Optionally add a character standing on deck in rough waves.
    if rng.bool(0.45) {
        let hull = &scene.bodies[0];
        let hy = match hull.desc.shape {
            Shape::Box { half } => f64::from(half.y),
            Shape::Compound { ref parts } => match parts[0].1 {
                Shape::Box { half } => f64::from(half.y),
                _ => 1.5,
            },
            _ => 1.5,
        };
        let feet = hull.desc.pose.point_to_world(DVec3::new(0.0, hy + 0.05, 0.0));
        let walk = if rng.bool(0.5) {
            DVec3::new(rng.range_f64(-1.5, 1.5), 0.0, rng.range_f64(-1.5, 1.5))
        } else {
            DVec3::ZERO
        };
        scene.characters.push(SimCharacter {
            label: "sailor".into(),
            desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: feet },
            inputs: vec![
                (0, CharacterInput { walk, jump: false, ..Default::default() }),
                (scene.steps / 2, CharacterInput { walk: -walk, jump: rng.bool(0.3), ..Default::default() }),
            ],
            expect_free_walk: false,
            floor_y: None,
            ceiling_y: None,
            floor_half_xz: None,
        });
    }
    scene
}

fn gen_crates_and_decks(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    let floor_hx = 25.0_f64;
    let floor_hz = 25.0_f64;
    let floor_hy = 1.0_f64;
    let is_kinematic = rng.bool(0.35);
    let is_calm = !is_kinematic && rng.bool(0.5);

    let floor_shape = if rng.bool(0.35) {
        // Multi-slab compound deck (flat, no rough angles so we don't duplicate REQ-crates-on-rough-joints)
        Shape::Compound {
            parts: vec![
                (Pose { position: DVec3::new(-12.5, 0.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(12.5, 1.0, 25.0)),
                (Pose { position: DVec3::new(12.5, 0.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(12.5, 1.0, 25.0)),
            ],
        }
    } else {
        cuboid(floor_hx as f32, floor_hy as f32, floor_hz as f32)
    };
    let floor_pose = Pose { position: DVec3::new(0.0, -floor_hy, 0.0), rotation: DQuat::IDENTITY };
    let kinematic = if is_kinematic {
        Some(if rng.bool(0.7) {
            KinematicDrive::Oscillate {
                origin: floor_pose,
                amp_y: rng.range_f64(0.05, 1.5),
                amp_roll: rng.range_f64(0.0, 0.25),
                amp_pitch: rng.range_f64(0.0, 0.15),
                freq_rad_s: rng.range_f64(0.5, 4.0),
            }
        } else {
            KinematicDrive::Translate {
                origin: floor_pose,
                velocity: DVec3::new(rng.range_f64(-6.0, 6.0), 0.0, rng.range_f64(-6.0, 6.0)),
            }
        })
    } else {
        None
    };

    let mut bodies = vec![SimBody {
        label: "deck".into(),
        desc: BodyDesc {
            kind: if is_kinematic { BodyKind::Kinematic } else { BodyKind::Static },
            layer: Layer::World,
            shape: floor_shape,
            pose: floor_pose,
            motion: Motion::default(),
            mass: if is_kinematic { 100_000.0 } else { 0.0 },
            center_of_mass: None,
            friction: rng.range_f32(0.0, 1.0),
            restitution: if is_calm { rng.range_f32(0.0, 0.5) } else { rng.range_f32(0.0, 0.95) },
            continuous: false,
        },
        float: None,
        kinematic,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }];

    // Generate either a stack or scattered shapes with extreme mass ratios / varied primitives.
    let stack_mode = rng.bool(0.45);
    let count = if stack_mode { rng.range_usize(2, 7) } else { rng.range_usize(2, 10) };
    let mut stack_y = 0.02_f64;

    for i in 0..count {
        let shape_pick = rng.range_usize(0, 4);
        let (shape, hy) = match shape_pick {
            0 => {
                let hx = rng.range_f32(0.15, 1.2);
                let hy = rng.range_f32(0.15, 0.9);
                let hz = rng.range_f32(0.15, 1.2);
                (cuboid(hx, hy, hz), f64::from(hy))
            }
            1 => {
                let r = rng.range_f32(0.15, 0.8);
                (Shape::Sphere { radius: r }, f64::from(r))
            }
            2 => {
                let hh = rng.range_f32(0.15, 0.6);
                let r = rng.range_f32(0.15, 0.4);
                (Shape::Capsule { half_height: hh, radius: r }, f64::from(hh + r))
            }
            _ => {
                // Convex hull wedge
                let s = rng.range_f32(0.25, 0.8);
                let pts = vec![
                    Vec3::new(-s, -s, -s),
                    Vec3::new(s, -s, -s),
                    Vec3::new(s, -s, s),
                    Vec3::new(-s, -s, s),
                    Vec3::new(0.0, s, 0.0),
                ];
                (Shape::Hull { points: pts }, f64::from(s))
            }
        };

        let mass = if rng.bool(0.25) {
            // Hostile mass ratio: light next to very heavy
            if i % 2 == 0 { rng.log_range_f64(0.5, 5.0) } else { rng.log_range_f64(5_000.0, 200_000.0) }
        } else {
            rng.log_range_f64(2.0, 2_000.0)
        };

        let (pos, rot) = if stack_mode {
            let p = DVec3::new(rng.range_f64(-0.05, 0.05), stack_y + hy, rng.range_f64(-0.05, 0.05));
            stack_y += 2.0 * hy + 0.02;
            (p, DQuat::IDENTITY)
        } else {
            let p = DVec3::new(rng.range_f64(-8.0, 8.0), hy + rng.range_f64(0.02, 4.0), rng.range_f64(-8.0, 8.0));
            let r = if is_calm { DQuat::IDENTITY } else { rng.unit_quat() };
            (p, r)
        };

        let lin = if is_calm {
            DVec3::ZERO
        } else {
            DVec3::new(rng.range_f64(-4.0, 4.0), rng.range_f64(-3.0, 1.0), rng.range_f64(-4.0, 4.0))
        };

        bodies.push(SimBody {
            label: format!("prop_{i}"),
            desc: BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Prop,
                shape,
                pose: Pose { position: pos, rotation: rot },
                motion: Motion { linear: lin, angular: DVec3::ZERO },
                mass,
                center_of_mass: None,
                friction: rng.range_f32(0.0, 1.0),
                restitution: if is_calm { rng.range_f32(0.0, 0.5) } else { rng.range_f32(0.0, 0.95) },
                continuous: false,
            },
            float: None,
            kinematic: None,
            remove_at_step: if !is_calm && i == count - 1 && rng.bool(0.15) {
                Some(rng.range_usize(10, 60))
            } else {
                None
            },
            expected_above_y: if !is_kinematic { Some(-0.5) } else { None },
            supported_by: if is_kinematic { Some(0) } else { None },
            deck_top_local_y: if is_kinematic { Some(floor_hy) } else { None },
            deck_half_xz: Some((floor_hx - 2.0, floor_hz - 2.0)),
        });
    }

    PhysicsScene {
        steps: rng.range_usize(90, 210),
        water: WaterSpec::None,
        bodies,
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: is_calm,
        check_determinism,
        rays: Vec::new(),
    }
}

fn gen_ground_terrain(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    let extreme_cliff = rng.bool(0.12);
    let cols = *rng.choose(&[4u32, 8, 16, 32]);
    let rows = if rng.bool(0.5) { cols } else { *rng.choose(&[4u32, 8, 16, 32]) };
    let spacing = if extreme_cliff { 0.05 } else { rng.log_range_f64(0.5, 8.0) as f32 };
    let amp = if extreme_cliff { 500.0 } else { rng.range_f64(0.2, 12.0) };
    let freq = rng.range_f64(0.05, 0.4);
    let sharp = rng.bool(0.3);
    let phase = rng.range_f64(0.0, std::f64::consts::TAU);

    let ground = HeightGround::rectangle(cols, rows, spacing, |x, z| {
        if sharp {
            // Sharp ridges and valleys
            amp * libm::fabs(libm::sin(x * freq + phase)) - 0.5 * amp * libm::cos(z * freq)
        } else {
            amp * libm::sin(x * freq + phase) * libm::cos(z * freq - phase)
        }
    });
    let [half_x, half_z] = ground.half();
    let sample_h = |x: f64, z: f64| ground.height(x, z).unwrap_or(0.0);

    let terrain_shape = if rng.bool(0.25) {
        // Test PR #76: HeightGround inside a Compound alongside static rock boxes.
        let rh = sample_h(0.0, 0.0);
        Shape::Compound {
            parts: vec![
                (Pose::IDENTITY, Shape::Ground(ground.clone())),
                (Pose { position: DVec3::new(0.0, rh + 0.4, 0.0), rotation: DQuat::IDENTITY }, cuboid(0.8, 0.5, 0.8)),
            ],
        }
    } else {
        Shape::Ground(ground.clone())
    };

    let mut bodies = vec![SimBody {
        label: "terrain".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: terrain_shape,
            pose: Pose::IDENTITY,
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: rng.range_f32(0.3, 0.9),
            restitution: rng.range_f32(0.0, 0.4),
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }];

    // Drop crates/spheres on the terrain well inside its border.
    let inner_x = (half_x - 1.5).max(0.2);
    let inner_z = (half_z - 1.5).max(0.2);
    let n_props = rng.range_usize(1, 5);
    for i in 0..n_props {
        let x = rng.range_f64(-inner_x, inner_x);
        let z = rng.range_f64(-inner_z, inner_z);
        let h = sample_h(x, z);
        let r = rng.range_f32(0.25, 0.6);
        let shape = if rng.bool(0.5) { cuboid(r, r, r) } else { Shape::Sphere { radius: r } };
        bodies.push(SimBody {
            label: format!("rock_{i}"),
            desc: BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Prop,
                shape,
                pose: Pose { position: DVec3::new(x, h + f64::from(r) + 1.0, z), rotation: rng.unit_quat() },
                motion: Motion::default(),
                mass: rng.log_range_f64(5.0, 500.0),
                center_of_mass: None,
                friction: 0.6,
                restitution: 0.2,
                continuous: false,
            },
            float: None,
            kinematic: None,
            remove_at_step: None,
            expected_above_y: None,
            supported_by: None,
            deck_top_local_y: None,
            deck_half_xz: None,
        });
    }

    // Spawn a character on gentle/moderate terrain and walk around.
    let cx = rng.range_f64(-inner_x * 0.5, inner_x * 0.5);
    let cz = rng.range_f64(-inner_z * 0.5, inner_z * 0.5);
    let ch = sample_h(cx, cz);
    let walk = DVec3::new(rng.range_f64(-3.0, 3.0), 0.0, rng.range_f64(-3.0, 3.0));
    let characters = vec![SimCharacter {
        label: "hiker".into(),
        desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(cx, ch + 0.05, cz) },
        inputs: vec![
            (0, CharacterInput { walk, jump: false, ..Default::default() }),
            (30, CharacterInput { walk, jump: rng.bool(0.5), ..Default::default() }),
            (60, CharacterInput { walk: -walk, jump: false, ..Default::default() }),
        ],
        expect_free_walk: false,
        floor_y: None,
        ceiling_y: None,
        floor_half_xz: None,
    }];

    // Also cast rays onto the heightfield.
    let rx = rng.range_f64(-inner_x, inner_x);
    let rz = rng.range_f64(-inner_z, inner_z);
    let rays = vec![(10, DVec3::new(rx, 50.0, rz), DVec3::new(rx, -50.0, rz))];

    PhysicsScene {
        steps: rng.range_usize(90, 180),
        water: WaterSpec::None,
        bodies,
        characters,
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism,
        rays,
    }
}

fn gen_characters(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    let variant = rng.range_usize(0, 10);
    let floor_hx = 20.0_f64;
    let floor_hz = 20.0_f64;
    let mut bodies = vec![SimBody {
        label: "floor".into(),
        desc: BodyDesc {
            kind: BodyKind::Static,
            layer: Layer::World,
            shape: cuboid(floor_hx as f32, 1.0, floor_hz as f32),
            pose: Pose { position: DVec3::new(0.0, -1.0, 0.0), rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass: 0.0,
            center_of_mass: None,
            friction: 0.8,
            restitution: 0.0,
            continuous: false,
        },
        float: None,
        kinematic: None,
        remove_at_step: None,
        expected_above_y: None,
        supported_by: None,
        deck_top_local_y: None,
        deck_half_xz: None,
    }];

    let mut characters = Vec::new();
    match variant {
        0 => {
            // Flat open floor walk & jump — must never get stuck, launched, or fall through.
            let speed = rng.range_f64(0.5, 6.0);
            let angle = rng.range_f64(0.0, std::f64::consts::TAU);
            let walk = DVec3::new(speed * libm::cos(angle), 0.0, speed * libm::sin(angle));
            characters.push(SimCharacter {
                label: "walker".into(),
                desc: CharacterDesc {
                    height: rng.range_f64(1.2, 2.2),
                    radius: rng.range_f64(0.2, 0.45),
                    mass: rng.range_f64(40.0, 120.0),
                    position: DVec3::new(0.0, 0.05, 0.0),
                },
                inputs: vec![
                    (0, CharacterInput { walk, jump: false, ..Default::default() }),
                    (30, CharacterInput { walk, jump: rng.bool(0.5), ..Default::default() }),
                ],
                expect_free_walk: true,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        1 => {
            // Stairs / steps climbing + descending
            let step_h = rng.range_f32(0.08, 0.28);
            let step_d = rng.range_f32(0.3, 0.8);
            for i in 0..6 {
                let h = step_h * (i as f32 + 1.0);
                bodies.push(SimBody {
                    label: format!("step_{i}"),
                    desc: BodyDesc {
                        kind: BodyKind::Static,
                        layer: Layer::World,
                        shape: cuboid(2.0, h * 0.5, step_d * 0.5),
                        pose: Pose {
                            position: DVec3::new(
                                0.0,
                                f64::from(h * 0.5),
                                -(1.5 + f64::from(step_d) * (i as f64 + 0.5)),
                            ),
                            rotation: DQuat::IDENTITY,
                        },
                        motion: Motion::default(),
                        mass: 0.0,
                        center_of_mass: None,
                        friction: 0.8,
                        restitution: 0.0,
                        continuous: false,
                    },
                    float: None,
                    kinematic: None,
                    remove_at_step: None,
                    expected_above_y: None,
                    supported_by: None,
                    deck_top_local_y: None,
                    deck_half_xz: None,
                });
            }
            characters.push(SimCharacter {
                label: "climber".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.02, 0.0) },
                inputs: vec![
                    (0, CharacterInput { walk: DVec3::new(0.0, 0.0, -2.0), jump: false, ..Default::default() }),
                    (60, CharacterInput { walk: DVec3::new(0.0, 0.0, 2.0), jump: false, ..Default::default() }),
                ],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        2 => {
            // Character standing on a removable platform (tests dangling footing BodyId handling).
            bodies.push(SimBody {
                label: "trapdoor".into(),
                desc: BodyDesc {
                    kind: BodyKind::Static,
                    layer: Layer::World,
                    shape: cuboid(3.0, 0.2, 3.0),
                    pose: Pose { position: DVec3::new(0.0, 3.0, 0.0), rotation: DQuat::IDENTITY },
                    motion: Motion::default(),
                    mass: 0.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: None,
                remove_at_step: Some(rng.range_usize(15, 45)),
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            characters.push(SimCharacter {
                label: "victim".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 3.25, 0.0) },
                inputs: vec![(
                    0,
                    CharacterInput {
                        walk: DVec3::new(rng.range_f64(-1.0, 1.0), 0.0, 0.0),
                        jump: false,
                        ..Default::default()
                    },
                )],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        3 => {
            // Multiple characters walking into each other and into moderate crates (<= 200 kg so we don't duplicate
            // the known >1t cargo issue in REQ-people-and-loose-things).
            let n_crates = rng.range_usize(1, 4);
            for i in 0..n_crates {
                bodies.push(SimBody {
                    label: format!("crate_{i}"),
                    desc: BodyDesc {
                        kind: BodyKind::Dynamic,
                        layer: Layer::Prop,
                        shape: cuboid(0.4, 0.4, 0.4),
                        pose: Pose {
                            position: DVec3::new(rng.range_f64(-2.0, 2.0), 0.42, rng.range_f64(-2.0, 2.0)),
                            rotation: DQuat::IDENTITY,
                        },
                        motion: Motion::default(),
                        mass: rng.range_f64(15.0, 180.0),
                        center_of_mass: None,
                        friction: 0.8,
                        restitution: 0.0,
                        continuous: false,
                    },
                    float: None,
                    kinematic: None,
                    remove_at_step: None,
                    expected_above_y: Some(-0.3),
                    supported_by: None,
                    deck_top_local_y: None,
                    deck_half_xz: Some((floor_hx - 2.0, floor_hz - 2.0)),
                });
            }
            for i in 0..2 {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                characters.push(SimCharacter {
                    label: format!("person_{i}"),
                    desc: CharacterDesc {
                        height: 1.8,
                        radius: 0.3,
                        mass: 80.0,
                        position: DVec3::new(sign * 3.0, 0.05, 0.0),
                    },
                    inputs: vec![(
                        0,
                        CharacterInput { walk: DVec3::new(-sign * 2.0, 0.0, 0.0), jump: false, ..Default::default() },
                    )],
                    expect_free_walk: false,
                    floor_y: Some(-0.2),
                    ceiling_y: None,
                    floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
                });
            }
        }
        4 => {
            // Character on a moving kinematic elevator / tilting platform.
            let origin = Pose { position: DVec3::new(0.0, 2.0, 0.0), rotation: DQuat::IDENTITY };
            bodies.push(SimBody {
                label: "platform".into(),
                desc: BodyDesc {
                    kind: BodyKind::Kinematic,
                    layer: Layer::Hull,
                    shape: cuboid(4.0, 0.25, 4.0),
                    pose: origin,
                    motion: Motion::default(),
                    mass: 50_000.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: Some(KinematicDrive::Oscillate {
                    origin,
                    amp_y: rng.range_f64(0.3, 1.5),
                    amp_roll: rng.range_f64(0.0, 0.35),
                    amp_pitch: rng.range_f64(0.0, 0.25),
                    freq_rad_s: rng.range_f64(0.8, 3.0),
                }),
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            characters.push(SimCharacter {
                label: "rider".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 2.3, 0.0) },
                inputs: vec![
                    (
                        0,
                        CharacterInput {
                            walk: DVec3::new(rng.range_f64(-1.0, 1.0), 0.0, 0.0),
                            jump: false,
                            ..Default::default()
                        },
                    ),
                    (40, CharacterInput { walk: DVec3::ZERO, jump: rng.bool(0.4), ..Default::default() }),
                ],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        5 => {
            // Character squeezed between rising kinematic elevator and static low ceiling!
            bodies.push(SimBody {
                label: "ceiling".into(),
                desc: BodyDesc {
                    kind: BodyKind::Static,
                    layer: Layer::World,
                    shape: cuboid(4.0, 0.25, 4.0),
                    pose: Pose { position: DVec3::new(0.0, 3.0, 0.0), rotation: DQuat::IDENTITY },
                    motion: Motion::default(),
                    mass: 0.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: None,
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            let origin = Pose { position: DVec3::new(0.0, 0.2, 0.0), rotation: DQuat::IDENTITY };
            bodies.push(SimBody {
                label: "elevator".into(),
                desc: BodyDesc {
                    kind: BodyKind::Kinematic,
                    layer: Layer::Hull,
                    shape: cuboid(3.0, 0.2, 3.0),
                    pose: origin,
                    motion: Motion::default(),
                    mass: 50_000.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: Some(KinematicDrive::Translate { origin, velocity: DVec3::new(0.0, 1.5, 0.0) }),
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            characters.push(SimCharacter {
                label: "squeezed".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.45, 0.0) },
                inputs: vec![(0, CharacterInput { walk: DVec3::ZERO, jump: false, ..Default::default() })],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: Some(3.25),
                floor_half_xz: Some((3.0, 3.0)),
            });
        }
        6 => {
            // Huge finite walk velocity (1e200) testing clamp_length_max f64 overflow in set_character_input!
            let huge = *rng.choose(&[1e160_f64, 1e200, 1e300, f64::MAX]);
            characters.push(SimCharacter {
                label: "hyperwalker".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.05, 0.0) },
                inputs: vec![(
                    0,
                    CharacterInput { walk: DVec3::new(huge, 0.0, huge * 0.5), jump: false, ..Default::default() },
                )],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        7 => {
            // Character on a steeply rolling hull (> MAX_LEAN = 0.6 rad) with sloped deck!
            let origin = Pose { position: DVec3::new(0.0, 3.0, 0.0), rotation: DQuat::IDENTITY };
            bodies.push(SimBody {
                label: "capsizer".into(),
                desc: BodyDesc {
                    kind: BodyKind::Kinematic,
                    layer: Layer::Hull,
                    shape: cuboid(5.0, 0.25, 5.0),
                    pose: origin,
                    motion: Motion::default(),
                    mass: 50_000.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: Some(KinematicDrive::Oscillate {
                    origin,
                    amp_y: 0.5,
                    amp_roll: rng.range_f64(0.65, 1.3),
                    amp_pitch: rng.range_f64(0.2, 0.6),
                    freq_rad_s: rng.range_f64(1.0, 2.5),
                }),
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            characters.push(SimCharacter {
                label: "deckhand".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 3.3, 0.0) },
                inputs: vec![(
                    0,
                    CharacterInput { walk: DVec3::new(1.0, 0.0, 0.0), jump: false, ..Default::default() },
                )],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
        }
        8 => {
            // Crouching under a low beam/ceiling and attempting to stand up mid-tunnel.
            let clearance = rng.range_f64(1.15, 1.55);
            bodies.push(SimBody {
                label: "low_beam".into(),
                desc: BodyDesc {
                    kind: BodyKind::Static,
                    layer: Layer::World,
                    shape: cuboid(2.5, 0.25, 2.5),
                    pose: Pose { position: DVec3::new(0.0, clearance + 0.25, -2.5), rotation: DQuat::IDENTITY },
                    motion: Motion::default(),
                    mass: 0.0,
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: None,
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            characters.push(SimCharacter {
                label: "croucher".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.05, 0.0) },
                inputs: vec![
                    (0, CharacterInput { walk: DVec3::new(0.0, 0.0, -2.0), height: Some(1.0), ..Default::default() }),
                    (40, CharacterInput { walk: DVec3::new(0.0, 0.0, -2.0), height: None, ..Default::default() }),
                    (90, CharacterInput { walk: DVec3::new(0.0, 0.0, 2.0), height: Some(0.9), ..Default::default() }),
                ],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: Some(clearance + 0.6),
                floor_half_xz: Some((2.2, 2.2)),
            });
        }
        _ => {
            // Climbing a vertical or overhanging ladder on a static or rolling kinematic platform,
            // including standing up from a crouch on the ladder (PR #90) and mid-climb ladder removal.
            let rolling = rng.bool(0.5);
            let lean_x = rng.range_f64(-0.5, 0.5);
            let origin = Pose { position: DVec3::new(0.0, 2.0, 0.0), rotation: DQuat::IDENTITY };
            let deck_shape = Shape::Compound {
                parts: vec![
                    (Pose { position: DVec3::new(0.0, 0.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(4.0, 0.2, 4.0)),
                    (Pose { position: DVec3::new(-1.2, 3.0, 0.0), rotation: DQuat::IDENTITY }, cuboid(1.2, 0.2, 4.0)),
                ],
            };
            bodies.push(SimBody {
                label: "ladder_deck".into(),
                desc: BodyDesc {
                    kind: if rolling { BodyKind::Kinematic } else { BodyKind::Static },
                    layer: Layer::Hull,
                    shape: deck_shape,
                    pose: origin,
                    motion: Motion::default(),
                    mass: if rolling { 50_000.0 } else { 0.0 },
                    center_of_mass: None,
                    friction: 0.8,
                    restitution: 0.0,
                    continuous: false,
                },
                float: None,
                kinematic: rolling.then(|| KinematicDrive::Oscillate {
                    origin,
                    amp_y: rng.range_f64(0.0, 0.6),
                    amp_roll: rng.range_f64(0.05, 0.35),
                    amp_pitch: rng.range_f64(0.0, 0.2),
                    freq_rad_s: rng.range_f64(0.8, 2.2),
                }),
                remove_at_step: None,
                expected_above_y: None,
                supported_by: None,
                deck_top_local_y: None,
                deck_half_xz: None,
            });
            let ladder_desc = LadderDesc {
                bottom: DVec3::new(0.0, 0.2, 0.0),
                top: DVec3::new(lean_x, 3.2, 0.0),
                facing: DVec3::X,
                width: rng.range_f64(0.4, 1.0),
            };
            let remove_ladder = rng.bool(0.25).then(|| rng.range_usize(25, 70));
            let crouch_on_ladder = rng.bool(0.5);
            characters.push(SimCharacter {
                label: "climber".into(),
                desc: CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.45, 2.25, 0.0) },
                inputs: vec![
                    (
                        0,
                        CharacterInput {
                            walk: DVec3::ZERO,
                            jump: false,
                            height: crouch_on_ladder.then_some(1.1),
                            climb: Some(rng.range_f64(1.0, 2.5)),
                        },
                    ),
                    (
                        35,
                        CharacterInput {
                            walk: DVec3::ZERO,
                            jump: false,
                            height: None,
                            climb: Some(rng.range_f64(-1.5, 2.0)),
                        },
                    ),
                ],
                expect_free_walk: false,
                floor_y: Some(-0.2),
                ceiling_y: None,
                floor_half_xz: Some((floor_hx - 1.0, floor_hz - 1.0)),
            });
            return PhysicsScene {
                steps: rng.range_usize(90, 180),
                water: WaterSpec::None,
                bodies,
                characters,
                ladders: vec![SimLadder { body_idx: 1, desc: ladder_desc, remove_at_step: remove_ladder }],
                check_calm_energy: false,
                check_determinism,
                rays: Vec::new(),
            };
        }
    }

    PhysicsScene {
        steps: rng.range_usize(90, 180),
        water: WaterSpec::None,
        bodies,
        characters,
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism,
        rays: Vec::new(),
    }
}

fn gen_projectiles(rng: &mut Rng, check_determinism: bool) -> PhysicsScene {
    // High-speed swept sphere fired at a thin wall (box, mesh, or compound).
    let wall_thickness = rng.log_range_f64(0.04, 0.5) as f32;
    let wall_x = rng.range_f64(8.0, 25.0);
    let wall_shape = match rng.range_usize(0, 3) {
        0 => cuboid(wall_thickness * 0.5, 5.0, 5.0),
        1 => {
            // Double-sided static triangle mesh wall at x = 0 in local space.
            Shape::Mesh {
                vertices: vec![
                    Vec3::new(0.0, -5.0, -5.0),
                    Vec3::new(0.0, 5.0, -5.0),
                    Vec3::new(0.0, 5.0, 5.0),
                    Vec3::new(0.0, -5.0, 5.0),
                ],
                triangles: vec![[0, 1, 2], [0, 2, 3], [0, 2, 1], [0, 3, 2]],
            }
        }
        _ => Shape::Compound {
            parts: vec![
                (
                    Pose { position: DVec3::new(0.0, -2.5, 0.0), rotation: DQuat::IDENTITY },
                    cuboid(wall_thickness * 0.5, 2.5, 5.0),
                ),
                (
                    Pose { position: DVec3::new(0.0, 2.5, 0.0), rotation: DQuat::IDENTITY },
                    cuboid(wall_thickness * 0.5, 2.5, 5.0),
                ),
            ],
        },
    };

    let speed = rng.log_range_f64(40.0, 450.0);
    let radius = rng.range_f32(0.05, 0.25);
    let y_target = rng.range_f64(-2.0, 2.0);
    let z_target = rng.range_f64(-2.0, 2.0);
    // Aim straight at wall with slight vertical compensation for gravity.
    let t_flight = wall_x / speed;
    let vy = (y_target + 0.5 * eng_core::GRAVITY * t_flight * t_flight) / t_flight;
    let vz = z_target / t_flight;

    let bodies = vec![
        SimBody {
            label: "wall".into(),
            desc: BodyDesc {
                kind: BodyKind::Static,
                layer: Layer::World,
                shape: wall_shape,
                pose: Pose { position: DVec3::new(wall_x, 0.0, 0.0), rotation: DQuat::IDENTITY },
                motion: Motion::default(),
                mass: 0.0,
                center_of_mass: None,
                friction: 0.5,
                restitution: rng.range_f32(0.0, 0.6),
                continuous: false,
            },
            float: None,
            kinematic: None,
            remove_at_step: None,
            expected_above_y: None,
            supported_by: None,
            deck_top_local_y: None,
            deck_half_xz: None,
        },
        SimBody {
            label: "shot".into(),
            desc: BodyDesc {
                kind: BodyKind::Dynamic,
                layer: Layer::Projectile,
                shape: Shape::Sphere { radius },
                pose: Pose { position: DVec3::new(0.0, 0.0, 0.0), rotation: DQuat::IDENTITY },
                motion: Motion { linear: DVec3::new(speed, vy, vz), angular: DVec3::ZERO },
                mass: rng.log_range_f64(0.5, 30.0),
                center_of_mass: None,
                friction: 0.5,
                restitution: rng.range_f32(0.0, 0.6),
                continuous: true,
            },
            float: None,
            kinematic: None,
            remove_at_step: None,
            expected_above_y: None,
            supported_by: None,
            deck_top_local_y: None,
            deck_half_xz: None,
        },
    ];

    let steps = ((t_flight / eng_core::DT).ceil() as usize + 15).clamp(20, 120);
    PhysicsScene {
        steps,
        water: WaterSpec::None,
        bodies,
        characters: Vec::new(),
        ladders: Vec::new(),
        check_calm_energy: false,
        check_determinism,
        rays: Vec::new(),
    }
}

fn gen_ron_sea(rng: &mut Rng) -> RonCase {
    let mode = rng.range_usize(0, 12);
    let queries = vec![
        (rng.range_f64(0.0, 1000.0), rng.range_f64(-1000.0, 1000.0), 0.0, rng.range_f64(-1000.0, 1000.0), 0.0),
        (rng.range_f64(0.0, 1e6), rng.range_f64(-1e5, 1e5), 0.0, rng.range_f64(-1e5, 1e5), 0.0),
    ];
    match mode {
        0 => RonCase {
            target: RonTarget::Sea,
            text: format!("(waves: [(amplitude: {}, wavelength: 20.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0)])", rng.hostile_ron_float()),
            expect_reject: false, // checked dynamically: if accepted, sampling must stay finite!
            mutation_desc: "hostile amplitude in sea.ron".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        1 => RonCase {
            target: RonTarget::Sea,
            text: format!("(waves: [(amplitude: 1.0, wavelength: {}, heading_deg: 0.0, steepness: 0.5, phase: 0.0)])", rng.hostile_ron_float()),
            expect_reject: false,
            mutation_desc: "hostile wavelength in sea.ron".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        2 => RonCase {
            target: RonTarget::Sea,
            text: format!("(waves: [(amplitude: 1.0, wavelength: 20.0, heading_deg: {}, steepness: 0.5, phase: 0.0)])", rng.hostile_ron_float()),
            expect_reject: false,
            mutation_desc: "hostile heading_deg in sea.ron".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        3 => RonCase {
            target: RonTarget::Sea,
            text: format!("(waves: [(amplitude: 1.0, wavelength: 20.0, heading_deg: 0.0, steepness: {}, phase: 0.0)])", rng.hostile_ron_float()),
            expect_reject: false,
            mutation_desc: "hostile steepness in sea.ron".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        4 => {
            // Huge amplitude with steepness = 0.0 (bypasses fold check k * A * S < 1!)
            let exp = rng.range_usize(155, 290);
            RonCase {
                target: RonTarget::Sea,
                text: format!("(waves: [(amplitude: 1.0e{exp}, wavelength: 10.0, heading_deg: 30.0, steepness: 0.0, phase: 0.5)])"),
                expect_reject: false,
                mutation_desc: format!("zero-steepness wave with amplitude 1.0e{exp}"),
                queries,
                sea_text: None,
                sim_steps: 0,
            }
        }
        5 => {
            // Fold just below or above 1.0
            let fold = *rng.choose(&[0.999999, 0.99999999, 1.0, 1.000001]);
            let wavelength = 20.0;
            let amp = fold * wavelength / std::f64::consts::TAU;
            RonCase {
                target: RonTarget::Sea,
                text: format!("(waves: [(amplitude: {amp:.15}, wavelength: {wavelength}, heading_deg: 45.0, steepness: 1.0, phase: 0.0)])"),
                expect_reject: fold >= 1.0,
                mutation_desc: format!("fold boundary = {fold}"),
                queries,
                sea_text: None,
                sim_steps: 0,
            }
        }
        6 => RonCase {
            target: RonTarget::Sea,
            text: "(waves: [(amplitude: 1.0, wavelength: 20.0, heading_deg: 0.0, steepness: 0.5, phase: 0.0, bogus_field: 42)])".into(),
            expect_reject: true,
            mutation_desc: "unknown field in Wave".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        7 => RonCase {
            target: RonTarget::Sea,
            text: "(waves: [(amplitude: 1.0, wavelength: 20.0)])".into(),
            expect_reject: true,
            mutation_desc: "missing fields in Wave".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        8 => RonCase {
            target: RonTarget::Sea,
            text: "(waves: \"not_a_list\")".into(),
            expect_reject: true,
            mutation_desc: "wrong type for waves".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        9 => {
            // Tiny wavelength with zero steepness so fold == 0 < 1, but huge wavenumber & slope!
            let wl_exp = rng.range_usize(160, 250);
            RonCase {
                target: RonTarget::Sea,
                text: format!("(waves: [(amplitude: 1.0, wavelength: 1.0e-{wl_exp}, heading_deg: 0.0, steepness: 0.0, phase: 0.0)])"),
                expect_reject: false,
                mutation_desc: format!("microscopic wavelength 1.0e-{wl_exp}"),
                queries,
                sea_text: None,
                sim_steps: 0,
            }
        }
        10 => {
            // Huge wavelength with huge amplitude & steepness > 0 so reach is huge!
            let wl_exp = rng.range_usize(160, 260);
            RonCase {
                target: RonTarget::Sea,
                text: format!("(waves: [(amplitude: 1.0e{}, wavelength: 1.0e{wl_exp}, heading_deg: 15.0, steepness: 0.5, phase: 0.0)])", wl_exp - 2),
                expect_reject: false,
                mutation_desc: format!("astronomical wavelength 1.0e{wl_exp}"),
                queries,
                sea_text: None,
                sim_steps: 0,
            }
        }
        _ => {
            // Realistic large finite coordinates & long simulation times (up to 1e9 m / 1e9 s).
            let extreme_q = vec![
                (rng.range_f64(0.0, 1e9), rng.range_f64(-1e9, 1e9), 0.0, rng.range_f64(-1e9, 1e9), 0.0),
                (1e9, -1e9, 0.0, 1e9, 0.0),
            ];
            RonCase {
                target: RonTarget::Sea,
                text: "(waves: [(amplitude: 1.2, wavelength: 35.0, heading_deg: 30.0, steepness: 0.6, phase: 0.2)])".into(),
                expect_reject: false,
                mutation_desc: "valid sea with large finite coords".into(),
                queries: extreme_q,
                sea_text: None,
                sim_steps: 0,
            }
        }
    }
}

fn gen_ron_weather(rng: &mut Rng) -> RonCase {
    let mode = rng.range_usize(0, 10);
    let base_entry = |hour: &str,
                      ws: &str,
                      hd: &str,
                      gust: &str,
                      cc: &str,
                      rain: &str,
                      vis: &str,
                      temp: &str,
                      hum: &str| {
        format!(
            "(hour: {hour}, wind_speed_10m: {ws}, wind_heading_deg: {hd}, gustiness: {gust}, cloud_cover: {cc}, rain_mm_h: {rain}, clear_visibility_m: {vis}, temperature_c: {temp}, humidity: {hum})"
        )
    };
    let queries = vec![(
        rng.range_f64(-1000.0, 10000.0),
        rng.range_f64(-5000.0, 5000.0),
        rng.range_f64(0.0, 100.0),
        rng.range_f64(-5000.0, 5000.0),
        rng.range_f64(0.0, 50.0),
    )];

    match mode {
        0 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, timeline: [{}])",
                base_entry(rng.hostile_ron_float(), "10.0", "0.0", "1.0", "0.5", "0.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: false,
            mutation_desc: "hostile hour in weather.ron".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        1 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, timeline: [{}])",
                base_entry("0.0", rng.hostile_ron_float(), "0.0", "1.0", "0.5", "0.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: false,
            mutation_desc: "hostile wind_speed_10m".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        2 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Land(roughness_m: {}), timeline: [{}])",
                rng.hostile_ron_float(),
                base_entry("0.0", "10.0", "0.0", "1.0", "0.5", "0.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: false,
            mutation_desc: "hostile roughness_m".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        3 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, changes: (amount: {}, hours: {}, patch_km: {}), timeline: [{}])",
                rng.hostile_ron_float(),
                rng.hostile_ron_float(),
                rng.hostile_ron_float(),
                base_entry("0.0", "10.0", "0.0", "1.0", "0.5", "0.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: false,
            mutation_desc: "hostile changes block".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        4 => RonCase {
            target: RonTarget::Weather,
            text: "(surface: Sea, timeline: [])".into(),
            expect_reject: true,
            mutation_desc: "empty timeline".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        5 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, timeline: [{}])",
                base_entry("0.0", "10.0", "0.0", "1.0", "0.2", "5.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: true,
            mutation_desc: "rain with low cloud_cover".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        6 => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, unknown_extra: 1, timeline: [{}])",
                base_entry("0.0", "10.0", "0.0", "1.0", "0.5", "0.0", "20000.0", "15.0", "0.6")
            ),
            expect_reject: true,
            mutation_desc: "unknown field in Climate".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
        7 => {
            // Valid climate, extreme finite queries (very high altitude, huge time, negative size, huge coords)
            let extreme_q = vec![
                (
                    rng.range_f64(-1e12, 1e12),
                    rng.range_f64(-1e12, 1e12),
                    rng.log_range_f64(1.0, 1e12),
                    rng.range_f64(-1e12, 1e12),
                    rng.range_f64(-10.0, 1e6),
                ),
                (1e20, 1e10, 1e308, -1e10, 1.0),
            ];
            RonCase {
                target: RonTarget::Weather,
                text: format!(
                    "(surface: Sea, changes: (amount: 0.5, hours: 2.0, patch_km: 10.0), timeline: [{}, {}])",
                    base_entry("0.0", "15.0", "90.0", "1.2", "0.8", "10.0", "5000.0", "12.0", "0.85"),
                    base_entry("1.0", "25.0", "270.0", "1.5", "1.0", "30.0", "1000.0", "8.0", "0.95")
                ),
                expect_reject: false,
                mutation_desc: "valid climate with extreme query coordinates/heights".into(),
                queries: extreme_q,
                sea_text: None,
                sim_steps: 0,
            }
        }
        8 => {
            // Interpolated timeline crossing strongest gust limit between two individually valid entries!
            RonCase {
                target: RonTarget::Weather,
                text: format!(
                    "(surface: Land(roughness_m: 3.0), changes: (amount: 1.0, hours: 2.0, patch_km: 10.0), timeline: [{}, {}])",
                    base_entry("0.0", "55.0", "0.0", "0.0", "0.5", "0.0", "20000.0", "15.0", "0.5"),
                    base_entry("1.0", "10.0", "0.0", "3.0", "0.5", "0.0", "20000.0", "15.0", "0.5")
                ),
                expect_reject: false,
                mutation_desc: "interpolated wind*gustiness peak".into(),
                queries: vec![(1800.0, 0.0, 100.0, 0.0, 0.0)],
                sea_text: None,
                sim_steps: 0,
            }
        }
        _ => RonCase {
            target: RonTarget::Weather,
            text: format!(
                "(surface: Sea, timeline: [{}])",
                base_entry(
                    "0.0",
                    "10.0",
                    "0.0",
                    "1.0",
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float()
                )
            ),
            expect_reject: false,
            mutation_desc: "hostile weather fields".into(),
            queries,
            sea_text: None,
            sim_steps: 0,
        },
    }
}

fn gen_ron_scenario(rng: &mut Rng) -> RonCase {
    let mode = rng.range_usize(0, 26);
    let sea_text = Some("(waves: [])\n".to_string());
    let wrap = |duration: &str, objects: &str, chars: &str, events: &str, cameras: &str| {
        format!(
            "(seed: 1, duration: {duration}, sea: \"sea.ron\", objects: [{objects}], characters: [{chars}], events: [{events}], cameras: [{cameras}], shots: [])"
        )
    };
    let box_obj = |name: &str, kind: &str, mass: &str, fric: &str, rest: &str, float: &str| {
        format!(
            "(name: \"{name}\", body: (kind: {kind}, layer: Prop, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: {mass}, center_of_mass: None, friction: {fric}, restitution: {rest}, continuous: false), float: {float}, model: None)"
        )
    };

    match mode {
        0 => RonCase {
            target: RonTarget::Scenario,
            text: wrap(rng.hostile_ron_float(), "", "", "", ""),
            expect_reject: false,
            mutation_desc: "hostile duration in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        1 => RonCase {
            target: RonTarget::Scenario,
            // Inf friction or restitution!
            text: wrap("2.0", &box_obj("b", "Dynamic", "10.0", "inf", "0.0", "None"), "", "", ""),
            expect_reject: true,
            mutation_desc: "infinite friction in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        2 => RonCase {
            target: RonTarget::Scenario,
            // Inf restitution!
            text: wrap("2.0", &box_obj("b", "Dynamic", "10.0", "0.5", "inf", "None"), "", "", ""),
            expect_reject: true,
            mutation_desc: "infinite restitution in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        3 => RonCase {
            target: RonTarget::Scenario,
            // Inf drag in HullFloat!
            text: wrap(
                "2.0",
                &box_obj(
                    "b",
                    "Dynamic",
                    "100.0",
                    "0.5",
                    "0.0",
                    "Some((columns: [(bottom: (0.0, -0.5, 0.0), height: 1.0, area: 1.0)], drag_vertical: inf, drag_horizontal: 0.5))",
                ),
                "",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "infinite float drag_vertical in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        4 => RonCase {
            target: RonTarget::Scenario,
            // Kinematic body with NaN / negative / zero mass!
            text: wrap("2.0", &box_obj("k", "Kinematic", rng.hostile_ron_float(), "0.5", "0.0", "None"), "", "", ""),
            expect_reject: false,
            mutation_desc: "hostile mass on Kinematic body in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        5 => RonCase {
            target: RonTarget::Scenario,
            // Dynamic body with HeightGround shape
            text: wrap(
                "2.0",
                "(name: \"g\", body: (kind: Dynamic, layer: Prop, shape: Ground((columns: 4, rows: 4, spacing: 1.0, heights: [0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0])), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 10.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                "",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "HeightGround shape on Dynamic body".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        6 => RonCase {
            target: RonTarget::Scenario,
            // Degenerate box half-extents (0, negative, NaN, inf)
            text: wrap(
                "2.0",
                &format!(
                    "(name: \"b\", body: (kind: Dynamic, layer: Prop, shape: Box(half: ({}, 0.5, 0.5)), pose: (position: (0.0, 1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 10.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                    rng.hostile_ron_float()
                ),
                "",
                "",
                "",
            ),
            expect_reject: false,
            mutation_desc: "hostile Box half-extent in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        7 => RonCase {
            target: RonTarget::Scenario,
            // FireAt targeting the exact same world point as the muzzle!
            text: wrap(
                "2.0",
                &format!("{}, {}", box_obj("a", "Static", "0.0", "0.5", "0.0", "None"), box_obj("b", "Static", "0.0", "0.5", "0.0", "None")),
                "",
                "FireAt(at: 0.1, from: \"a\", offset: (0.0, 5.0, 0.0), target: \"b\", point: (0.0, 5.0, 0.0), speed: 100.0, radius: 0.1, mass: 1.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "FireAt with zero distance between muzzle and target point".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 20,
        },
        8 => RonCase {
            target: RonTarget::Scenario,
            // Character with height == 2*radius (Scenario::load allows `>= 2*r`, physics requires `> 2*r` and `r > 0.02`!)
            text: wrap(
                "2.0",
                "",
                "(name: \"tiny\", value: (height: 0.02, radius: 0.01, mass: 50.0, position: (0.0, 1.0, 0.0)))",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "character radius <= PADDING (0.02) and height == 2*radius".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        9 => RonCase {
            target: RonTarget::Scenario,
            // Super-elastic restitution (> 1.0)
            text: wrap("2.0", &box_obj("b", "Dynamic", "10.0", "0.5", "5.0", "None"), "", "", ""),
            expect_reject: false,
            mutation_desc: "restitution = 5.0 in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        10 => RonCase {
            target: RonTarget::Scenario,
            // Mesh with out-of-bounds triangle indices
            text: wrap(
                "2.0",
                "(name: \"m\", body: (kind: Static, layer: World, shape: Mesh(vertices: [(0.0,0.0,0.0),(1.0,0.0,0.0),(0.0,0.0,1.0)], triangles: [[0,1,99]]), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                "",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "Mesh with out-of-bounds triangle index".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        11 => RonCase {
            target: RonTarget::Scenario,
            // Empty Compound shape
            text: wrap(
                "2.0",
                "(name: \"c\", body: (kind: Dynamic, layer: Prop, shape: Compound(parts: []), pose: (position: (0.0, 1.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 10.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                "",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "Empty Compound shape".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        12 => RonCase {
            target: RonTarget::Scenario,
            // Duplicate object names
            text: wrap(
                "2.0",
                &format!("{}, {}", box_obj("dup", "Dynamic", "10.0", "0.5", "0.0", "None"), box_obj("dup", "Dynamic", "10.0", "0.5", "0.0", "None")),
                "",
                "",
                "",
            ),
            expect_reject: true,
            mutation_desc: "duplicate object names".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        13 => RonCase {
            target: RonTarget::Scenario,
            // Unknown field in scenario
            text: "(seed: 1, duration: 2.0, sea: \"sea.ron\", bogus: 123, objects: [], characters: [], events: [], cameras: [], shots: [])".into(),
            expect_reject: true,
            mutation_desc: "unknown top-level field".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        14 => RonCase {
            target: RonTarget::Scenario,
            // Fire event with speed > 500 m/s (Jolt MAX_LINEAR_VELOCITY) -> accepted by load, crashes Sim::step!
            text: wrap(
                "2.0",
                &box_obj("a", "Static", "0.0", "0.5", "0.0", "None"),
                "",
                "Fire(at: 0.1, from: \"a\", offset: (0.0, 2.0, 0.0), direction: (0.0, 0.0, -1.0), speed: 600.0, radius: 0.1, mass: 5.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "Fire event speed 600 m/s exceeds Jolt 500 m/s cap".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 15,
        },
        15 => RonCase {
            target: RonTarget::Scenario,
            // Fire event with mass > 1e7 kg -> accepted by load, crashes Sim::step!
            text: wrap(
                "2.0",
                &box_obj("a", "Static", "0.0", "0.5", "0.0", "None"),
                "",
                "Fire(at: 0.1, from: \"a\", offset: (0.0, 2.0, 0.0), direction: (0.0, 0.0, -1.0), speed: 50.0, radius: 0.1, mass: 20000000.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "Fire event mass 20M kg exceeds 10M kg cap".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 15,
        },
        16 => RonCase {
            target: RonTarget::Scenario,
            // High finite drag_vertical (200.0) -> explicit Euler buoyancy drag instability!
            text: wrap(
                "2.0",
                &box_obj(
                    "b",
                    "Dynamic",
                    "100.0",
                    "0.5",
                    "0.0",
                    "Some((columns: [(bottom: (0.0, -0.5, 0.0), height: 1.0, area: 1.0)], drag_vertical: 200.0, drag_horizontal: 0.5))",
                ),
                "",
                "",
                "",
            ),
            expect_reject: false,
            mutation_desc: "finite float drag_vertical=200.0 explicit Euler blowup".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 45,
        },
        17 => RonCase {
            target: RonTarget::Scenario,
            // Positive finite mass 1e-40 that underflows f32 to 0.0!
            text: wrap("2.0", &box_obj("b", "Dynamic", "1.0e-40", "0.5", "0.0", "None"), "", "", ""),
            expect_reject: true,
            mutation_desc: "subnormal mass 1e-40 underflows f32".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 10,
        },
        18 => RonCase {
            target: RonTarget::Scenario,
            // FireAt targeting an unreachable target (500 m away at 0.5 m/s) -> aim() fixed-point loop diverges to inf/NaN!
            text: wrap(
                "2.0",
                &format!(
                    "{}, (name: \"b\", body: (kind: Static, layer: World, shape: Box(half: (0.5, 0.5, 0.5)), pose: (position: (500.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                    box_obj("a", "Static", "0.0", "0.5", "0.0", "None")
                ),
                "",
                "FireAt(at: 0.1, from: \"a\", offset: (0.0, 2.0, 0.0), target: \"b\", point: (0.0, 0.0, 0.0), speed: 0.1, radius: 0.1, mass: 1.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "FireAt out-of-range target overflows aim() to NaN".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 15,
        },
        19 => RonCase {
            target: RonTarget::Scenario,
            // Huge finite float column dimensions -> passes Scenario::load & Sim::load, overflows lift to inf on step 0!
            text: wrap(
                "2.0",
                &box_obj(
                    "b",
                    "Dynamic",
                    "100.0",
                    "0.5",
                    "0.0",
                    "Some((columns: [(bottom: (0.0, -0.5, 0.0), height: 1.0e200, area: 1.0e200)], drag_vertical: 1.0, drag_horizontal: 0.5))",
                ),
                "",
                "",
                "",
            ),
            expect_reject: false,
            mutation_desc: "huge finite float column overflows buoyancy lift to inf".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        20 => RonCase {
            target: RonTarget::Scenario,
            // Moving ship (vx = 10 m/s) firing at 495 m/s forward -> shot + carried > 500 m/s crashes Sim::step!
            text: wrap(
                "2.0",
                "(name: \"a\", body: (kind: Dynamic, layer: Hull, shape: Box(half: (1.0, 1.0, 1.0)), pose: (position: (0.0, 5.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (10.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 10000.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                "",
                "Fire(at: 0.1, from: \"a\", offset: (2.0, 0.0, 0.0), direction: (1.0, 0.0, 0.0), speed: 495.0, radius: 0.1, mass: 1.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "Fire from moving ship exceeds 500 m/s total speed".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 15,
        },
        21 => RonCase {
            target: RonTarget::Scenario,
            // Tiny duration (< DT / 2) with event at 0.0
            text: wrap(
                "0.001",
                &box_obj("a", "Static", "0.0", "0.5", "0.0", "None"),
                "",
                "Fire(at: 0.0, from: \"a\", offset: (0.0, 2.0, 0.0), direction: (0.0, 0.0, -1.0), speed: 100.0, radius: 0.1, mass: 1.0)",
                "",
            ),
            expect_reject: false,
            mutation_desc: "sub-DT duration with event at 0.0".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        22 => RonCase {
            target: RonTarget::Scenario,
            // Land scenario (sea: None) with a floating object -> should be rejected cleanly!
            text: format!(
                "(seed: 1, duration: 2.0, sea: None, objects: [{}], characters: [], events: [], cameras: [], shots: [])",
                box_obj(
                    "boat",
                    "Dynamic",
                    "100.0",
                    "0.5",
                    "0.0",
                    "Some((columns: [(bottom: (0.0, -0.5, 0.0), height: 1.0, area: 1.0)], drag_vertical: 1.0, drag_horizontal: 0.5))",
                )
            ),
            expect_reject: false, // Sim::load rejects float without sea; verify no panic/crash
            mutation_desc: "land scenario (sea: None) with floating body".into(),
            queries: Vec::new(),
            sea_text: None,
            sim_steps: 5,
        },
        23 => RonCase {
            target: RonTarget::Scenario,
            // Event::Walk with hostile height/climb values (NaN / inf / negative)
            text: wrap(
                "2.0",
                "",
                "(name: \"p\", value: (height: 1.8, radius: 0.3, mass: 80.0, position: (0.0, 1.0, 0.0)))",
                &format!(
                    "Walk(at: 0.1, character: \"p\", input: (walk: (0.0, 0.0, 0.0), jump: false, height: Some({}), climb: Some({})))",
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float()
                ),
                "",
            ),
            expect_reject: false,
            mutation_desc: "Walk event with hostile height/climb".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 15,
        },
        24 => RonCase {
            target: RonTarget::Scenario,
            // Static HeightGround with hostile heights/spacing in scenario RON
            text: wrap(
                "2.0",
                &format!(
                    "(name: \"g\", body: (kind: Static, layer: World, shape: Ground((columns: 4, rows: 4, spacing: {}, heights: [{},0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0,0.0])), pose: (position: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 0.0, center_of_mass: None, friction: 0.5, restitution: 0.0, continuous: false), float: None, model: None)",
                    rng.hostile_ron_float(),
                    rng.hostile_ron_float()
                ),
                "",
                "",
                "",
            ),
            expect_reject: false,
            mutation_desc: "HeightGround with hostile spacing/height in scenario".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
        _ => RonCase {
            target: RonTarget::Scenario,
            // Camera path with non-monotonic timestamps or hostile FOV
            text: wrap(
                "2.0",
                "",
                "",
                "",
                &format!(
                    "(name: \"cam\", follow: World, position: (0.0, 2.0, 5.0), look_at: (0.0, 0.0, 0.0), fov_deg: 60.0, path: [(at: 1.0, position: (0.0, 2.0, 5.0), look_at: (0.0, 0.0, 0.0), fov_deg: {}), (at: 0.5, position: (1.0, 2.0, 5.0), look_at: (0.0, 0.0, 0.0), fov_deg: 60.0)])",
                    rng.hostile_ron_float()
                ),
            ),
            expect_reject: true,
            mutation_desc: "Camera path non-monotonic or hostile fov".into(),
            queries: Vec::new(),
            sea_text,
            sim_steps: 5,
        },
    }
}

fn gen_api_edge(rng: &mut Rng) -> ApiEdgeCase {
    let mode = rng.range_usize(0, 17);
    let default_box = BodyDesc {
        kind: BodyKind::Dynamic,
        layer: Layer::Prop,
        shape: cuboid(0.5, 0.5, 0.5),
        pose: Pose { position: DVec3::new(0.0, 2.0, 0.0), rotation: DQuat::IDENTITY },
        motion: Motion::default(),
        mass: 20.0,
        center_of_mass: None,
        friction: 0.5,
        restitution: 0.0,
        continuous: false,
    };

    match mode {
        0 => {
            let mut d = default_box;
            d.pose.position = DVec3::new(rng.hostile_f64(), 1.0, 0.0);
            ApiEdgeCase {
                description: format!("add_body with hostile position {:?}", d.pose.position),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        1 => {
            let mut d = default_box;
            d.motion.linear = DVec3::new(rng.hostile_f64(), 0.0, 0.0);
            ApiEdgeCase {
                description: format!("add_body with hostile linear velocity {:?}", d.motion.linear),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        2 => {
            let mut d = default_box;
            d.mass = rng.hostile_f64();
            ApiEdgeCase {
                description: format!("add_body with hostile mass {}", d.mass),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        3 => {
            let mut d = default_box;
            d.center_of_mass = Some(DVec3::new(rng.hostile_f64(), 0.0, 0.0));
            ApiEdgeCase {
                description: format!("add_body with hostile center_of_mass {:?}", d.center_of_mass),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        4 => {
            let mut d = default_box;
            d.friction = rng.hostile_f64() as f32;
            d.restitution = rng.hostile_f64() as f32;
            ApiEdgeCase {
                description: format!("add_body with friction={} restitution={}", d.friction, d.restitution),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        5 => {
            let v = rng.hostile_f64() as f32;
            let shape = match rng.range_usize(0, 4) {
                0 => Shape::Box { half: Vec3::new(v, 0.5, 0.5) },
                1 => Shape::Sphere { radius: v },
                2 => Shape::Capsule { half_height: v, radius: 0.3 },
                _ => Shape::Hull { points: vec![Vec3::new(v, 0.0, 0.0), Vec3::X, Vec3::Y, Vec3::Z] },
            };
            let mut d = default_box;
            d.shape = shape;
            ApiEdgeCase {
                description: format!("add_body with degenerate shape {:?}", d.shape),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        6 => {
            // Invalid mesh (out of bounds / empty / degenerate)
            let mut d = default_box;
            d.kind = BodyKind::Static;
            d.layer = Layer::World;
            d.mass = 0.0;
            d.shape = match rng.range_usize(0, 3) {
                0 => Shape::Mesh { vertices: vec![], triangles: vec![] },
                1 => Shape::Mesh { vertices: vec![Vec3::ZERO, Vec3::X, Vec3::Z], triangles: vec![[0, 1, 999]] },
                _ => Shape::Mesh { vertices: vec![Vec3::ZERO, Vec3::ZERO, Vec3::ZERO], triangles: vec![[0, 1, 2]] },
            };
            ApiEdgeCase {
                description: "add_body with degenerate Mesh".into(),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        7 => {
            // Hostile CharacterDesc
            let c = CharacterDesc {
                height: rng.hostile_f64(),
                radius: rng.hostile_f64(),
                mass: rng.hostile_f64(),
                position: DVec3::new(rng.hostile_f64(), 0.0, 0.0),
            };
            ApiEdgeCase {
                description: format!("add_character with hostile desc {c:?}"),
                ops: vec![ApiOp::AddCharacter(c), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        8 => {
            // Hostile add_force / add_impulse on valid dynamic body
            let f = DVec3::new(rng.hostile_f64(), 0.0, 0.0);
            let p = DVec3::new(0.0, rng.hostile_f64(), 0.0);
            ApiEdgeCase {
                description: format!("add_force({f:?}, {p:?})"),
                ops: vec![
                    ApiOp::AddBody(default_box),
                    ApiOp::AddForce { body_idx: 0, force: f, point: p },
                    ApiOp::Step(3),
                ],
                expect_err_on_bad_input: false,
            }
        }
        9 => {
            let imp = DVec3::new(rng.hostile_f64(), 0.0, 0.0);
            let p = DVec3::new(0.0, rng.hostile_f64(), 0.0);
            ApiEdgeCase {
                description: format!("add_impulse({imp:?}, {p:?})"),
                ops: vec![
                    ApiOp::AddBody(default_box),
                    ApiOp::AddImpulse { body_idx: 0, impulse: imp, point: p },
                    ApiOp::Step(3),
                ],
                expect_err_on_bad_input: false,
            }
        }
        10 => {
            // Hostile cast_ray (zero-length, NaN, Inf)
            let from = DVec3::new(rng.hostile_f64(), 0.0, 0.0);
            let to = DVec3::new(rng.hostile_f64(), 0.0, 0.0);
            ApiEdgeCase {
                description: format!("cast_ray({from:?}, {to:?})"),
                ops: vec![ApiOp::AddBody(default_box), ApiOp::CastRay { from, to }],
                expect_err_on_bad_input: false,
            }
        }
        11 => {
            // Hostile set_pose / set_motion
            let p = DVec3::new(rng.hostile_f64(), 1.0, 0.0);
            ApiEdgeCase {
                description: format!("set_pose hostile position {p:?}"),
                ops: vec![
                    ApiOp::AddBody(default_box),
                    ApiOp::SetPose { body_idx: 0, pose: Pose { position: p, rotation: DQuat::IDENTITY } },
                    ApiOp::Step(3),
                ],
                expect_err_on_bad_input: false,
            }
        }
        12 => {
            // move_kinematic on Dynamic or Static body
            let mut d = default_box;
            if rng.bool(0.5) {
                d.kind = BodyKind::Static;
                d.mass = 0.0;
            }
            ApiEdgeCase {
                description: format!("move_kinematic on {:?} body", d.kind),
                ops: vec![
                    ApiOp::AddBody(d),
                    ApiOp::MoveKinematic {
                        body_idx: 0,
                        target: Pose { position: DVec3::new(1.0, 2.0, 0.0), rotation: DQuat::IDENTITY },
                    },
                    ApiOp::Step(3),
                ],
                expect_err_on_bad_input: false,
            }
        }
        13 => {
            // Tiny subnormal positive mass that rounds to 0.0 in f32 after KG_PER_UNIT scaling!
            let mut d = default_box;
            d.mass = 1e-40;
            ApiEdgeCase {
                description: "add_body with tiny positive mass 1e-40 kg (underflows f32)".into(),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        14 => {
            // Hostile LadderDesc on a valid body
            let ladder = LadderDesc {
                bottom: DVec3::new(rng.hostile_f64(), 0.0, 0.0),
                top: DVec3::new(0.0, rng.hostile_f64(), 0.0),
                facing: DVec3::new(rng.hostile_f64(), 0.0, 1.0),
                width: rng.hostile_f64(),
            };
            ApiEdgeCase {
                description: "add_ladder with hostile LadderDesc".into(),
                ops: vec![ApiOp::AddBody(default_box), ApiOp::AddLadder { body_idx: 0, desc: ladder }, ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
        15 => {
            // Hostile CharacterInput (height, climb, walk) on a valid character
            let input = CharacterInput {
                walk: DVec3::new(rng.hostile_f64(), 0.0, 0.0),
                jump: rng.bool(0.5),
                height: Some(rng.hostile_f64()),
                climb: Some(rng.hostile_f64()),
            };
            ApiEdgeCase {
                description: "set_character_input with hostile CharacterInput".into(),
                ops: vec![
                    ApiOp::AddCharacter(CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::Y }),
                    ApiOp::SetCharInput { char_idx: 0, input },
                    ApiOp::Step(3),
                ],
                expect_err_on_bad_input: false,
            }
        }
        _ => {
            // Hostile HeightGround (bad dimensions, spacing, or heights)
            let mut d = default_box;
            d.kind = BodyKind::Static;
            d.layer = Layer::World;
            d.mass = 0.0;
            d.shape = Shape::Ground(HeightGround {
                columns: *rng.choose(&[0, 2, 4, 8]),
                rows: *rng.choose(&[0, 2, 4, 8]),
                spacing: rng.hostile_f64() as f32,
                heights: vec![rng.hostile_f64() as f32; 16],
            });
            ApiEdgeCase {
                description: "add_body with hostile HeightGround".into(),
                ops: vec![ApiOp::AddBody(d), ApiOp::Step(3)],
                expect_err_on_bad_input: false,
            }
        }
    }
}
