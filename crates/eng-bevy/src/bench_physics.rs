//! What the simulation costs the processor, without a window. Part of the benchmark's report.

use bevy::math::{DQuat, DVec3, Quat, Vec3};
use eng_assets::AssetManifest;
use eng_core::{DT, Motion, Pose};
use eng_ocean::{GerstnerOcean, SeaState, buoyancy};
use eng_physics::{BodyDesc, BodyId, BodyKind, Layer, PhysicsApi, Shape, World};
use eng_sim::{Object, Scenario};
use oxijolt::{
    Activation, BodySettings, BroadPhaseLayer, CollisionLayers, EventSettings, HingeConstraintSettings, JointTransform,
    MotorSettings, PhysicsWorld, RVec3, RagdollId, RagdollJoint, RagdollPart, RagdollSettings, Skeleton, SkeletonJoint,
    SkeletonPose, SpringSettings, SwingTwistConstraintSettings, WorldSettings,
};
use std::{
    error::Error,
    path::Path,
    time::{Duration, Instant},
};

/// Anything that goes wrong becomes a line in the report.
type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Steps before anything is timed, so that everything has landed.
const SETTLE: u32 = 120;
/// Even the slowest machine takes this many.
const FEWEST_STEPS: usize = 60;

/// Times the simulation for `each` in each of seven cases, one after the other. Nothing else should be running.
/// The ship and the sea are those of `scenario`. `tell` gets every line as soon as it is known.
pub fn measure(scenario: &Path, each: Duration, mut tell: impl FnMut(String)) {
    let cores = std::thread::available_parallelism().map_or("unknown".into(), |cores| cores.to_string());
    let budget = DT * 1000.0;
    tell(format!("physics, on 1 of {cores} processor cores. A step has {budget:.1} ms at 60 steps per second"));
    tell("  each step right after the last. In a game the processor rests in between, and may be slower".into());
    let mut crates = |crates, merged, again| {
        // Unmerged is how the game does it. Merged would save time and let some of them rock for ever, see ADR-012.
        let how = if merged { "merged" } else { "unmerged" };
        let name = format!("ship at sea, {crates} crates, contacts {how}{again}");
        tell(line(&name, ship(scenario, crates, merged, each)));
    };
    for count in [10, 100] {
        crates(count, false, "");
        crates(count, true, "");
    }
    // If this differs from the first, the machine got slower or faster meanwhile.
    crates(10, false, ", like the first");
    for people in [20, 50] {
        let name = format!("{people} driven bodies of {} parts, walking on the spot, held at the hips", PARTS.len());
        tell(line(&name, driven(people, each)));
    }
}

fn line(name: &str, result: Result<(Vec<f64>, String)>) -> String {
    match result {
        Ok((mut steps, note)) => {
            steps.sort_by(f64::total_cmp);
            let share = |share: f64| steps[((steps.len() - 1) as f64 * share).round() as usize];
            let (half, most, worst) = (share(0.5), share(0.95), share(1.0));
            let count = steps.len();
            format!("  {name}: median {half:.2} ms, 95% {most:.2}, worst {worst:.2}, {count} steps, {note}")
        }
        Err(error) => format!("  {name}: NOT MEASURED, {error}"),
    }
}

/// Milliseconds of each step after the first [`SETTLE`]. `step` gets the number of the step.
fn time(each: Duration, mut step: impl FnMut(u32) -> Result<()>) -> Result<Vec<f64>> {
    for tick in 0..SETTLE {
        step(tick)?;
    }
    let (began, mut steps) = (Instant::now(), Vec::new());
    while steps.len() < FEWEST_STEPS || began.elapsed() < each {
        let started = Instant::now();
        step(SETTLE + steps.len() as u32)?;
        steps.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    Ok(steps)
}

/// Half the side of a crate, metres.
const CRATE: f64 = 0.4;

/// The first floating ship of a scenario in its sea, with crates in stacks of two all over the deck.
fn ship(scenario: &Path, crates: usize, merged: bool, each: Duration) -> Result<(Vec<f64>, String)> {
    let scene = Scenario::load(scenario)?;
    let sea = Scenario::beside(scenario, scene.sea.as_ref().ok_or("the scene has no sea")?);
    let sea: SeaState = ron::from_str(&std::fs::read_to_string(sea)?)?;
    let ocean = GerstnerOcean::new(sea)?;
    let is_ship = |object: &&Object| object.body.layer == Layer::Hull && object.model.is_some();
    let ship = scene.objects.iter().find(is_ship).ok_or("the scene has no ship")?;
    let file = format!("{}.model.ron", ship.model.as_deref().unwrap_or_default());
    let model = AssetManifest::load(&Scenario::beside(scenario, file))?;
    let hull = BodyDesc {
        shape: model.colliders.ok_or("the ship has no collision shape")?,
        center_of_mass: ship.body.center_of_mass.or(model.center_of_mass),
        ..ship.body.clone()
    };
    let float = ship.float.clone().or(model.float).ok_or("the ship can't float")?;

    let mut world = if merged { World::with_merged_contacts() } else { World::new() };
    let ship = world.add_body(&hull)?;
    let places = places(&world, hull.pose);
    let stacks = crates.div_ceil(2);
    if places.len() < stacks {
        return Err(format!("the deck has room for only {} stacks", places.len()).into());
    }
    let mut boxes = Vec::new();
    for i in 0..crates {
        let up = DVec3::Y * (CRATE + 0.02 + (i % 2) as f64 * (2.0 * CRATE + 0.02));
        boxes.push(world.add_body(&BodyDesc {
            kind: BodyKind::Dynamic,
            layer: Layer::Prop,
            shape: Shape::Box { half: Vec3::splat(CRATE as f32) },
            pose: Pose { position: places[i / 2 * places.len() / stacks] + up, rotation: DQuat::IDENTITY },
            motion: Motion::default(),
            mass: 20.0,
            center_of_mass: None,
            friction: 0.8,
            restitution: 0.0,
            continuous: false,
        })?);
    }
    let mut forces = Vec::new();
    let steps = time(each, |tick| {
        let state = world.body(ship)?;
        let t = f64::from(tick) * DT;
        buoyancy(&ocean, &float, hull.mass, &state.pose, state.center_of_mass, &state.motion, t, &mut forces);
        for force in &forces {
            world.add_force(ship, *force)?;
        }
        Ok(world.step()?)
    })?;
    let aboard = aboard(&world, ship, &boxes)?;
    Ok((steps, format!("{aboard} crates still aboard")))
}

/// Crates on the ship or in her: some fall through a hatch.
fn aboard(world: &World, ship: BodyId, boxes: &[BodyId]) -> Result<usize> {
    let ship = world.body(ship)?.pose;
    let mut aboard = 0;
    for id in boxes {
        let at = ship.point_to_local(world.body(*id)?.pose.position);
        aboard += usize::from(at.x.abs() < 4.5 && at.z.abs() < 16.0 && (-3.5..6.0).contains(&at.y));
    }
    Ok(aboard)
}

/// Points on the upper deck with level room for a crate, a little apart, from bow to stern. None beside the rail.
fn places(world: &World, ship: Pose) -> Vec<DVec3> {
    let deck = |x: f64, z: f64| {
        let (from, to) = (DVec3::new(x, 30.0, z), DVec3::new(x, 0.5, z));
        let hit = world.cast_ray(ship.point_to_world(from), ship.point_to_world(to), &[])?;
        Some(hit.point)
    };
    let mut places = Vec::new();
    for z in -12..=12 {
        for x in -2..=2 {
            let (x, z) = (f64::from(x) * 0.9, f64::from(z) * 0.9);
            let Some(middle) = deck(x, z) else { continue };
            // Low enough to be the deck, not a yard or a rail.
            let level = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0), (0.0, 1.0), (0.0, -1.0)]
                .iter()
                .all(|(i, j)| deck(x + i * CRATE, z + j * CRATE).is_some_and(|p| (p.y - middle.y).abs() < 0.08));
            if level && middle.y - ship.position.y < 2.5 {
                places.push(middle);
            }
        }
    }
    places
}

struct Part {
    name: &'static str,
    parent: Option<u32>,
    /// Middle of the capsule and the joint to its parent, metres, standing with the feet at 0.
    middle: Vec3,
    joint: Vec3,
    /// Half the straight part of the capsule, and its radius.
    half: f32,
    radius: f32,
    mass: f32,
    hinge: bool,
}

#[rustfmt::skip]
const PARTS: [Part; 12] = [
    part("hips", None, [0.0, 1.0, 0.0], 1.0, 0.03, 0.11, 11.0, false),
    part("belly", Some(0), [0.0, 1.18, 0.0], 1.09, 0.03, 0.11, 10.0, false),
    part("chest", Some(1), [0.0, 1.4, 0.0], 1.27, 0.06, 0.12, 18.0, false),
    part("head", Some(2), [0.0, 1.7, 0.0], 1.56, 0.02, 0.1, 5.0, false),
    part("left upper arm", Some(2), [0.22, 1.35, 0.0], 1.5, 0.1, 0.045, 2.5, false),
    part("left lower arm", Some(4), [0.22, 1.06, 0.0], 1.2, 0.1, 0.04, 2.0, true),
    part("right upper arm", Some(2), [-0.22, 1.35, 0.0], 1.5, 0.1, 0.045, 2.5, false),
    part("right lower arm", Some(6), [-0.22, 1.06, 0.0], 1.2, 0.1, 0.04, 2.0, true),
    part("left thigh", Some(0), [0.1, 0.72, 0.0], 0.93, 0.14, 0.07, 9.0, false),
    part("left shin", Some(8), [0.1, 0.25, 0.0], 0.5, 0.19, 0.06, 4.5, true),
    part("right thigh", Some(0), [-0.1, 0.72, 0.0], 0.93, 0.14, 0.07, 9.0, false),
    part("right shin", Some(10), [-0.1, 0.25, 0.0], 0.5, 0.19, 0.06, 4.5, true),
];

#[allow(clippy::too_many_arguments)]
const fn part(
    name: &'static str,
    parent: Option<u32>,
    [x, y, z]: [f32; 3],
    joint: f32,
    half: f32,
    radius: f32,
    mass: f32,
    hinge: bool,
) -> Part {
    Part { name, parent, middle: Vec3::new(x, y, z), joint: Vec3::new(x, joint, z), half, radius, mass, hinge }
}

const HEAD: usize = 3;

/// People whose joints are driven by motors, on a flat floor. The hips are led, as an animation would.
fn driven(people: usize, each: Duration) -> Result<(Vec<f64>, String)> {
    let mut layers = CollisionLayers::new(2);
    let still = layers.add_object_layer(BroadPhaseLayer::NON_MOVING);
    let moving = layers.add_object_layer(BroadPhaseLayer::MOVING);
    layers.enable_collision(still, moving).enable_collision(moving, moving);
    // As `eng_physics::World` sets Jolt up.
    let settings = WorldSettings::default()
        .gravity(oxijolt::Vec3::new(0.0, -9.81, 0.0))
        .penetration_slop(0.001)
        .velocity_steps(20)
        .single_threaded()
        .layers(layers);
    let mut world = PhysicsWorld::new(settings)?;
    world.set_event_settings(EventSettings::default().persisted_contacts(true));
    let floor = oxijolt::Shape::new_box(oxijolt::Vec3::new(50.0, 0.5, 50.0))?;
    let below = BodySettings::new_static().position(RVec3::new(0.0, -0.5, 0.0)).object_layer(still);
    world.create_body(&floor, &below)?;

    let joints: Vec<_> = PARTS.iter().map(|part| SkeletonJoint { name: part.name, parent: part.parent }).collect();
    let shapes = PARTS.iter().map(|part| oxijolt::Shape::new_capsule(part.half, part.radius));
    let shapes = shapes.collect::<std::result::Result<Vec<_>, _>>()?;
    let motor = MotorSettings::default()
        .spring(SpringSettings::FrequencyAndDamping { frequency: 15.0, damping: 1.0 })
        .torque_limits(-200.0, 200.0);
    let (across, down) = (oxijolt::Vec3::new(1.0, 0.0, 0.0), oxijolt::Vec3::new(0.0, -1.0, 0.0));
    let parts: Vec<_> = PARTS
        .iter()
        .zip(&shapes)
        .map(|(part, shape)| {
            let at = part.joint.as_dvec3().into();
            let joint = if part.hinge {
                RagdollJoint::Hinge(HingeConstraintSettings::new(at, across, down).limits(-2.4, 2.4).motor(motor))
            } else {
                RagdollJoint::SwingTwist(
                    SwingTwistConstraintSettings::new(at, down, across)
                        .half_cone_angles(1.2, 1.2)
                        .twist_limits(-0.5, 0.5)
                        .swing_motor(motor)
                        .twist_motor(motor),
                )
            };
            let body = if part.parent.is_none() { BodySettings::new_kinematic() } else { BodySettings::new_dynamic() };
            let body = body.mass(part.mass).friction(0.8).position(part.middle.as_dvec3().into()).object_layer(moving);
            RagdollPart { shape, body, joint: part.parent.map(|_| joint) }
        })
        .collect();
    let settings = RagdollSettings::new(&Skeleton::new(&joints)?, &parts)?;
    let mut ids: Vec<RagdollId> = Vec::new();
    for i in 0..people {
        let at = DVec3::new((i % 8) as f64 * 1.5, 0.0, (i / 8) as f64 * 1.5);
        ids.push(world.create_ragdoll(&settings, Some(&walking(at, 0.0)), Activation::Activate)?);
    }
    let steps = time(each, |tick| {
        // One pace left and one right every second.
        let pose = walking(DVec3::ZERO, (f64::from(tick) * DT * std::f64::consts::TAU).sin() as f32);
        for id in &ids {
            world.ragdoll_mut(*id)?.drive_to_pose_using_motors(&pose)?;
        }
        // As many collision steps as `eng_physics::World` takes.
        let report = world.step_with_collision_steps(DT as f32, 4)?;
        world.take_events();
        if report.is_complete() { Ok(()) } else { Err("too many contacts".into()) }
    })?;
    let mut upright = 0;
    for id in &ids {
        let pose = world.ragdoll(*id)?.pose();
        let head = pose.root_offset.y + f64::from(pose.joints[HEAD].translation.y);
        upright += usize::from(head > 1.6);
    }
    Ok((steps, format!("{upright} still upright")))
}

/// `pace` from -1 to 1: which leg is lifted, and how far.
fn walking(at: DVec3, pace: f32) -> SkeletonPose {
    let mut joints: Vec<(Vec3, Quat)> = Vec::new();
    for (i, part) in PARTS.iter().enumerate() {
        let left = part.middle.x > 0.0;
        let lift = if left { pace.max(0.0) } else { (-pace).max(0.0) };
        // Forwards is -z.
        let angle = match i {
            4 | 6 => 0.4 * if left { -pace } else { pace },
            5 | 7 => 0.4 * if left { -pace } else { pace } + 0.3,
            8 | 10 => 0.6 * lift,
            9 | 11 => -0.6 * lift,
            _ => 0.0,
        };
        let turn = Quat::from_rotation_x(angle);
        let middle = part.parent.map_or(part.middle, |parent| {
            let above = &PARTS[parent as usize];
            let (from, turned) = joints[parent as usize];
            from + turned * (part.joint - above.middle) + turn * (part.middle - part.joint)
        });
        joints.push((middle, turn));
    }
    let joints = joints.into_iter().map(|(at, turn)| JointTransform { translation: at.into(), rotation: turn.into() });
    SkeletonPose { root_offset: at.into(), joints: joints.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_seven_are_measured_and_nothing_falls() {
        let scenario = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenarios/benchmark.scenario.ron"));
        let all_lines = |scenario, each| {
            let mut lines = Vec::new();
            measure(scenario, each, |line| lines.push(line));
            lines
        };
        let lines = all_lines(scenario, Duration::from_millis(100));
        println!("{}", lines.join("\n"));
        assert!(!lines.iter().any(|line| line.contains("NOT MEASURED")));
        // Crates twice, because of their contacts, and the first case once more.
        for (all, times) in
            [(" 10 crates still", 3), (" 100 crates still", 2), (" 20 still upright", 1), (" 50 still upright", 1)]
        {
            assert_eq!(lines.iter().filter(|line| line.contains(all)).count(), times, "{all}");
        }
        assert!(all_lines(Path::new("no/such.ron"), Duration::ZERO)[2].contains("NOT MEASURED"));
    }
}
