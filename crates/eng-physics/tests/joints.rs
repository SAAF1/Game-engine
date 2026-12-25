//! Crates at rest on a deck made of many slightly tilted parts, as on real ships, that barely moves.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

/// Tilt of each of the twenty slabs, radians. Neighbours differ by 0.002 to 0.004, or not at all.
const PROFILES: [Profile; 5] = [
    ("hollow", |i| 0.003 * (i as f32 - 9.5)),
    ("humped", |i| -0.003 * (i as f32 - 9.5)),
    ("zigzag", |i| [0.0, 0.003][i % 2]),
    ("uneven", |i| [0.0, 0.003, -0.001, 0.002, -0.002][i % 5]),
    ("flat", |_| 0.0),
];

/// Hull slabs of 20 x 1 m side by side along z, that share their top edges.
fn deck_shape(tilt: fn(usize) -> f32) -> Shape {
    let mut heights = vec![0.0f32];
    for i in 0..20 {
        heights.push(heights[i] + tilt(i));
    }
    let parts = (0..20).map(|i| {
        let (z, a, b) = (i as f32 - 10.0, heights[i], heights[i + 1]);
        let edge = |x: f32, down: f32| [Vec3::new(x, a - down, z), Vec3::new(x, b - down, z + 1.0)];
        let points = [edge(-10.0, 0.0), edge(10.0, 0.0), edge(-10.0, 0.12), edge(10.0, 0.12)].concat();
        (Pose::IDENTITY, Shape::Hull { points })
    });
    Shape::Compound { parts: parts.collect() }
}

/// Thirty crates over the joints, each turned and placed differently.
fn scattered(i: u32) -> Pose {
    let (row, n) = (f64::from(i / 10), f64::from(i % 10));
    let z = -9.0 + 1.8 * n + 0.31 * row + 0.037 * f64::from(i);
    Pose { position: DVec3::new(6.0 * row - 6.0, 0.45, z), rotation: DQuat::from_rotation_y(0.21 * f64::from(i)) }
}

/// Six stacks of five, in pairs that touch.
fn stacked(i: u32) -> Pose {
    let (stack, up) = (i / 5, f64::from(i % 5));
    let x = 6.0 * f64::from(stack / 2) - 6.0 + 0.8 * f64::from(stack % 2);
    at(x, 0.45 + 0.802 * up, 0.1 * f64::from(stack))
}

/// How many of 30 crates move faster than 5 mm/s over the deck between 5 and 10 s, and the fastest,
/// mm/s. The deck slopes, and goes up and down by `swell` metres.
fn restless(tilt: fn(usize) -> f32, slope: f64, swell: f64, place: fn(u32) -> Pose) -> (usize, f64) {
    let mut world = World::new();
    let turn = DQuat::from_rotation_x(slope);
    let deck_at = |t: f64| Pose { position: DVec3::Y * swell * t.sin(), rotation: turn };
    let desc = body(BodyKind::Kinematic, Layer::Hull, deck_shape(tilt), deck_at(0.0), 1e6);
    let deck = world.add_body(&desc).unwrap();
    let mut crates = Vec::new();
    for pose in (0..30).map(place) {
        let pose = Pose { position: turn * pose.position, rotation: turn * pose.rotation };
        let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0);
        crates.push((world.add_body(&desc).unwrap(), 0.0f64));
    }
    for tick in 1..=ticks(10.0) {
        world.move_kinematic(deck, deck_at(f64::from(tick) * DT)).unwrap();
        world.step().unwrap();
        let deck = world.body(deck).unwrap();
        for (id, fastest) in crates.iter_mut().filter(|_| tick > ticks(5.0)) {
            let state = world.body(*id).unwrap();
            let over_deck = state.motion.linear - deck.motion.at(state.center_of_mass, deck.center_of_mass);
            *fastest = fastest.max(over_deck.length() * 1e3);
        }
    }
    let restless = crates.iter().filter(|(_, speed)| *speed > 5.0).count();
    (restless, crates.iter().map(|(_, speed)| *speed).fold(0.0, f64::max))
}

type Profile = (&'static str, fn(usize) -> f32);

/// Metres. The smallest only keeps the deck awake. At 1 cm she moves slower than Jolt's limit for
/// falling asleep.
const SWELLS: [f64; 3] = [5e-5, 0.01, 0.3];

fn check<const N: usize>(what: &str, profiles: [Profile; N], slopes: &[f64], swells: &[f64], place: fn(u32) -> Pose) {
    let results: Vec<_> = std::thread::scope(|scope| {
        let decks = profiles.map(|(name, tilt)| {
            scope.spawn(move || {
                let cases = slopes.iter().flat_map(|slope| swells.iter().map(move |swell| (*slope, *swell)));
                cases
                    .map(|(slope, swell)| (name, slope, swell, restless(tilt, slope, swell, place)))
                    .collect::<Vec<_>>()
            })
        });
        decks.into_iter().flat_map(|deck| deck.join().unwrap()).collect()
    });
    let worst = results.iter().map(|r| r.3.1).fold(0.0, f64::max);
    let restless: usize = results.iter().map(|r| r.3.0).sum();
    println!("{what}: {restless} of {} crates never rest, fastest {worst:.1} mm/s", results.len() * 30);
    let failed: Vec<_> = results.iter().filter(|r| r.3.0 > 0).collect();
    assert!(failed.is_empty(), "(deck, slope, swell, (crates over 5 mm/s, fastest)): {failed:.4?}");
}

/// The cases that failed most often before the fixes. The full set is below.
#[test]
fn crates_rest_on_the_joints_of_a_deck() {
    let [hollow, humped, _, uneven, _] = PROFILES;
    check("crates over joints", [hollow, humped, uneven], &[0.1], &[0.01], scattered);
}

#[test]
fn stacks_that_touch_rest_too() {
    let [hollow, humped, _, uneven, _] = PROFILES;
    check("touching stacks", [hollow, humped, uneven], &[0.03], &[0.01], stacked);
}

#[test]
#[ignore = "long: run with --ignored"]
fn crates_and_stacks_rest_on_every_deck() {
    check("crates over joints", PROFILES, &[0.0, 0.1], &SWELLS, scattered);
    check("touching stacks", PROFILES, &[0.0, 0.03], &SWELLS, stacked);
}

/// A deck that is told to stay where it is has stopped, even though rounding leaves it a tiny speed.
#[test]
fn crates_fall_asleep_on_a_deck_that_is_held_still() {
    let poses: Vec<_> = (0..60).map(|i| f64::from(i) * 0.618).collect();
    let awake: Vec<f64> = std::thread::scope(|scope| {
        let parts = poses.chunks(15).map(|part| {
            scope.spawn(move || {
                let still = part.iter().filter(|turn| {
                    // Turned anyhow, and tilted by up to 0.3 degrees.
                    let tilt = DQuat::from_rotation_x(-0.005 * turn.cos()) * DQuat::from_rotation_z(0.005 * turn.sin());
                    !falls_asleep(Pose { position: DVec3::Y * 0.37, rotation: tilt * DQuat::from_rotation_y(**turn) })
                });
                still.copied().collect::<Vec<_>>()
            })
        });
        parts.collect::<Vec<_>>().into_iter().flat_map(|part| part.join().unwrap()).collect()
    });
    assert!(awake.is_empty(), "{} of 60 decks stay awake: {awake:.2?}", awake.len());
}

fn falls_asleep(held: Pose) -> bool {
    let mut world = World::new();
    let mut desc = body(BodyKind::Kinematic, Layer::Hull, cuboid(10.0, 0.1, 10.0), held, 1e6);
    desc.center_of_mass = Some(DVec3::new(0.3, -5.0, 0.7));
    let deck = world.add_body(&desc).unwrap();
    let position = held.point_to_world(DVec3::new(2.0, 0.5, -3.0));
    let pose = Pose { position, rotation: held.rotation };
    let id = world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0)).unwrap();
    for _ in 0..ticks(3.0) {
        world.move_kinematic(deck, held).unwrap();
        world.step().unwrap();
    }
    world.body(id).unwrap().asleep
}

/// Up to 0.01 radians either way, at random but always the same.
fn rough<const DECK: u64>(i: usize) -> f32 {
    let mixed = (DECK * 7919 + i as u64 * 104_729).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
    (mixed as f32 / 16_777_216.0 - 0.5) * 0.02
}

#[test]
#[ignore = "KNOWN FAILURE: Jolt merges the contacts of neighbouring slabs, see REQ-crates-on-rough-joints"]
fn crates_rest_on_the_joints_of_a_rough_deck() {
    let decks: [Profile; 8] = [
        ("0", rough::<0>),
        ("1", rough::<1>),
        ("2", rough::<2>),
        ("3", rough::<3>),
        ("20", rough::<20>),
        ("21", rough::<21>),
        ("22", rough::<22>),
        ("23", rough::<23>),
    ];
    check("crates over rough joints", decks, &[0.0, 0.1], &SWELLS, scattered);
}
