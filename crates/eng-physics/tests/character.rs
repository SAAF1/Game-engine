//! Gate 8 on a rocking deck. The floating hull is at the end.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn person(world: &mut World, x: f64, y: f64, z: f64) -> CharacterId {
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, y, z) };
    world.add_character(&desc).unwrap()
}

fn walk(world: &mut World, id: CharacterId, x: f64, z: f64) {
    world.set_character_input(id, CharacterInput { walk: DVec3::new(x, 0.0, z), ..Default::default() }).unwrap();
}

/// Degrees: the rolling deck of the spec, and the most a ship might do in the test sea.
const ROLLS: [f64; 2] = [15.0, 22.0];

/// A hull that rolls and pitches by itself, with one person on it.
struct Rocking {
    world: World,
    deck: BodyId,
    person: CharacterId,
    roll: f64,
    tick: u32,
    airborne: u32,
}

impl Rocking {
    fn new(roll: f64, x: f64, z: f64) -> Self {
        let mut world = World::new();
        let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
        let person = person(&mut world, x, 0.0, z);
        Self { world, deck, person, roll, tick: 0, airborne: 0 }
    }

    /// Where the feet are, in the space of the deck.
    fn feet(&self) -> DVec3 {
        let feet = self.world.character(self.person).unwrap().position;
        self.world.body(self.deck).unwrap().pose.point_to_local(feet)
    }

    fn step(&mut self) -> DVec3 {
        self.tick += 1;
        self.world.move_kinematic(self.deck, rocking(f64::from(self.tick) * DT, self.roll)).unwrap();
        self.world.step().unwrap();
        self.airborne += u32::from(!self.world.character(self.person).unwrap().grounded);
        self.feet()
    }
}

#[test]
fn standing_on_a_rocking_deck() {
    for roll in ROLLS {
        standing_on_a_rocking_deck_at(roll);
    }
}

fn standing_on_a_rocking_deck_at(roll: f64) {
    // Far from the middle, where the deck moves most.
    let mut scene = Rocking::new(roll, 5.0, -20.0);
    let start = scene.feet();
    let worst = (0..ticks(30.0)).map(|_| (scene.step() - start).length()).fold(0.0, f64::max);
    let share = f64::from(scene.airborne) / f64::from(scene.tick) * 100.0;
    println!(
        "standing 30 s on a deck rolling {roll} degrees: drift up to {:.1} mm, not grounded {share:.2}%",
        worst * 1e3
    );
    assert!(worst <= 0.05);
    assert_eq!(scene.airborne, 0);
}

#[test]
fn walking_a_square_on_a_rocking_deck() {
    for roll in ROLLS {
        walking_a_square_on_a_rocking_deck_at(roll);
    }
}

fn walking_a_square_on_a_rocking_deck_at(roll: f64) {
    let mut scene = Rocking::new(roll, -3.0, 3.0);
    let speed = 1.4;
    for (x, z) in [(1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)].repeat(10) {
        walk(&mut scene.world, scene.person, x * speed, z * speed);
        let from = scene.feet();
        for _ in 0..ticks(4.0) {
            let feet = scene.step();
            assert!(feet.y.abs() < 0.003, "feet {} m above the deck", feet.y);
        }
        let went = (scene.feet() - from).length();
        // The speed is over level ground, so the way along a sloping deck is a little longer.
        let longest = speed * 4.0 / (roll + 1.0).to_radians().cos();
        assert!(went > speed * 4.0 - 0.25 && went < longest + 0.05, "walked {went} m in 4 s at {speed} m/s");
    }
    println!("walking 160 s on a deck rolling {roll} degrees: not grounded {} of {} ticks", scene.airborne, scene.tick);
    assert_eq!(scene.airborne, 0);
}

#[test]
fn the_ships_side_stops_people() {
    for roll in ROLLS {
        the_ships_side_stops_people_at(roll);
    }
}

fn the_ships_side_stops_people_at(roll: f64) {
    for (x, z) in [(1.4, 0.0), (-1.4, 0.0), (1.0, 1.0), (5.0, 0.5)] {
        let mut scene = Rocking::new(roll, 0.0, 0.0);
        walk(&mut scene.world, scene.person, x, z);
        for _ in 0..ticks(30.0) {
            let feet = scene.step();
            // The inside of the side is at 6.8 m.
            assert!(feet.x.abs() < 6.8 - 0.3 + 0.01, "in the side: {feet}");
            assert!((-0.01..0.1).contains(&feet.y), "climbing the side: {feet}");
        }
        assert!(scene.feet().x.abs() > 6.3, "never got there: {}", scene.feet());
    }
}

#[test]
fn small_steps_are_climbed_and_crates_are_not() {
    for (height, climbs) in [(0.2, true), (0.3, true), (0.8, false)] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let step = cuboid(1.0, height / 2.0, 1.0);
        let pose = at(0.0, f64::from(height) / 2.0, -2.5);
        world.add_body(&body(BodyKind::Static, Layer::World, step, pose, 0.0)).unwrap();
        let person = person(&mut world, 0.0, 0.0, 0.0);
        walk(&mut world, person, 0.0, -1.4);
        for _ in 0..ticks(1.8) {
            world.step().unwrap();
        }
        let up = world.character(person).unwrap().position.y;
        let expected = if climbs { f64::from(height) } else { 0.0 };
        assert!((up - expected).abs() < 0.02, "{up} m up after a {height} m step");
        // And off the far side, all the way down.
        for _ in 0..ticks(3.0) {
            world.step().unwrap();
        }
        let state = world.character(person).unwrap();
        assert!(state.grounded && state.position.y.abs() < 0.005, "{state:?}");
        assert_eq!(state.position.z < -3.5, climbs);
    }
}

#[test]
fn jumping_lands_on_the_same_spot_of_a_moving_ship() {
    let mut world = World::new();
    let mut hull = test_hull(BodyKind::Kinematic);
    hull.motion.linear = DVec3::new(0.0, 0.0, -6.0);
    let deck = world.add_body(&hull).unwrap();
    let person = person(&mut world, 0.0, 0.0, 0.0);
    world.step().unwrap();
    world.set_character_input(person, CharacterInput { walk: DVec3::ZERO, jump: true, ..Default::default() }).unwrap();
    world.step().unwrap();
    walk(&mut world, person, 0.0, 0.0);
    let feet = |world: &World| {
        let state = world.character(person).unwrap();
        (world.body(deck).unwrap().pose.point_to_local(state.position), state)
    };
    let mut top: f64 = 0.0;
    for _ in 0..60 {
        world.step().unwrap();
        top = top.max(feet(&world).0.y);
    }
    let (at, state) = feet(&world);
    assert!((0.40..0.50).contains(&top), "jumped {top} m");
    assert!(state.grounded && at.length() < 0.03, "{at} {state:?}");
    assert!((state.velocity - DVec3::new(0.0, 0.0, -6.0)).length() < 0.01, "{state:?}");
}

/// Fastest speed and highest point of `id`, while the world runs.
fn watch(world: &mut World, person: CharacterId, id: BodyId, seconds: f64) -> (f64, f64, f64) {
    let (mut fastest, mut highest, mut person_highest) = (0.0f64, 0.0f64, 0.0f64);
    for _ in 0..ticks(seconds) {
        world.step().unwrap();
        let state = world.body(id).unwrap();
        fastest = fastest.max(state.motion.linear.length());
        highest = highest.max(state.pose.position.y);
        person_highest = person_highest.max(world.character(person).unwrap().position.y);
    }
    (fastest, highest, person_highest)
}

#[test]
fn crates_and_people_push_each_other_gently() {
    let crate_at = |z| body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, z), 20.0);

    // Walking into a crate slides it along.
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let pushed = world.add_body(&crate_at(-1.5)).unwrap();
    let who = person(&mut world, 0.0, 0.0, 0.0);
    walk(&mut world, who, 0.0, -1.4);
    let (fastest, highest, person_highest) = watch(&mut world, who, pushed, 4.0);
    assert!(world.body(pushed).unwrap().pose.position.z < -2.5, "the crate didn't move");
    assert!(fastest < 2.5 && highest < 0.6 && person_highest < 0.05, "{fastest} m/s, {highest}, {person_highest}");

    // A crate thrown at someone's legs moves neither far.
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let who = person(&mut world, 0.0, 0.0, 0.0);
    let mut desc = crate_at(-3.0);
    desc.motion.linear.z = 8.0;
    let thrown = world.add_body(&desc).unwrap();
    let (fastest, highest, person_highest) = watch(&mut world, who, thrown, 4.0);
    let state = world.character(who).unwrap();
    assert!(fastest <= 8.01 && highest < 0.8 && person_highest < 0.1, "{fastest} m/s, {highest}, {person_highest}");
    assert!(state.grounded && state.position.length() < 3.0, "{state:?}");
}

#[test]
fn losing_the_ground_makes_people_fall() {
    let mut world = World::new();
    let floor = world.add_body(&floor()).unwrap();
    let who = person(&mut world, 0.0, 0.0, 0.0);
    world.step().unwrap();
    assert_eq!(world.character(who).unwrap().ground, Some(floor));
    world.remove_body(floor).unwrap();
    for _ in 0..60 {
        world.step().unwrap();
    }
    let state = world.character(who).unwrap();
    assert!(!state.grounded && state.ground.is_none());
    assert!((state.velocity.y + GRAVITY).abs() < 0.2 && state.position.y < -4.5, "{state:?}");
    world.remove_character(who).unwrap();
    assert!(matches!(world.character(who), Err(PhysicsError::NotFound)));
}

/// Right beside the ship's side, which leans over them.
#[test]
fn standing_beside_the_side_of_a_rolling_ship() {
    for (roll, x) in ROLLS.into_iter().flat_map(|roll| [6.3, 6.4, 6.48, -6.45].map(|x| (roll, x))) {
        let mut scene = Rocking::new(roll, x, 0.0);
        let start = scene.feet();
        let worst = (0..ticks(30.0)).map(|_| (scene.step() - start).length()).fold(0.0, f64::max);
        println!("standing at x = {x} on a deck rolling {roll} degrees: drift up to {:.1} mm", worst * 1e3);
        assert!(worst <= 0.05);
        assert_eq!(scene.airborne, 0);
    }
}

#[test]
fn a_crate_that_falls_on_someone_does_not_sink_in_or_throw_them() {
    for (x, z, height) in [(0.0, 0.0, 1.0), (0.1, 0.0, 3.0), (0.35, 0.2, 3.0), (0.6, 0.0, 6.0)] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let who = person(&mut world, 0.0, 0.0, 0.0);
        let pose = at(x, 1.8 + 0.4 + height, z);
        let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, 20.0);
        let id = world.add_body(&desc).unwrap();
        let mut last = DVec3::ZERO;
        for _ in 0..ticks(4.0) {
            world.step().unwrap();
            let deep = overlap(&world, who, DVec3::Y, id);
            assert!(deep < 0.03, "{deep} m into the person, dropped from {height} m at {x}, {z}");
            let position = world.character(who).unwrap().position;
            assert!((position - last).length() < 0.021, "thrown {position} from {last}");
            last = position;
        }
        assert!(last.length() < 0.05, "ended up at {last}");
        // One that lands dead centre may well balance there.
        let up = world.body(id).unwrap().pose.position.y;
        assert!(x == 0.0 || up < 1.0, "the crate from {x}, {z} is still {up} m up");
    }
}

#[test]
fn a_ball_that_hits_the_crate_underfoot_does_not_take_the_person_along() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, 0.0), 20.0);
    let id = world.add_body(&desc).unwrap();
    let who = person(&mut world, 0.0, 0.8, 0.0);
    for _ in 0..30 {
        world.step().unwrap();
    }
    assert_eq!(world.character(who).unwrap().ground, Some(id));
    world.add_body(&ball(DVec3::new(-3.0, 0.4, 0.0), DVec3::X * 400.0)).unwrap();
    for _ in 0..ticks(2.0) {
        world.step().unwrap();
    }
    assert!(world.body(id).unwrap().pose.position.x > 5.0, "the crate should be gone");
    let state = world.character(who).unwrap();
    assert!(state.position.length() < 1.0 && state.position.y.abs() < 0.01 && state.grounded, "{state:?}");
}

/// Someone who lands on a deck that moves under them slides until their feet grip.
#[test]
fn landing_on_a_moving_deck_takes_a_moment() {
    let mut world = World::new();
    let mut hull = test_hull(BodyKind::Kinematic);
    hull.motion.linear = DVec3::X * 5.0;
    world.add_body(&hull).unwrap();
    let who = person(&mut world, 0.0, 0.5, 0.0);
    let speed_after = |world: &mut World, seconds| {
        (0..ticks(seconds)).for_each(|_| world.step().unwrap());
        world.character(who).unwrap()
    };
    let landing = speed_after(&mut world, 0.45);
    assert!(!landing.grounded && landing.velocity.x < 3.0, "{landing:?}");
    let standing = speed_after(&mut world, 1.0);
    assert!(standing.grounded && (standing.velocity.x - 5.0).abs() < 0.01, "{standing:?}");
}

/// Nobody can move a raft by pushing a crate about on it, except as far as the crate goes the other way.
#[test]
fn pushing_a_crate_pushes_back_on_the_ground() {
    let mut world = World::new();
    let raft = body(BodyKind::Dynamic, Layer::Hull, cuboid(5.0, 0.5, 5.0), at(0.0, -0.5, 0.0), 1000.0);
    let raft = world.add_body(&raft).unwrap();
    let desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, -1.0), 20.0);
    let id = world.add_body(&desc).unwrap();
    let who = person(&mut world, 0.0, 0.0, 0.0);
    walk(&mut world, who, 0.0, -1.4);
    for _ in 0..ticks(1.5) {
        let point = world.body(raft).unwrap().center_of_mass;
        world.add_force(raft, ForceAt { force: DVec3::Y * 1100.0 * GRAVITY, point }).unwrap();
        world.step().unwrap();
    }
    let (raft, moved) = (world.body(raft).unwrap(), world.body(id).unwrap());
    assert!(moved.motion.linear.z < -1.0, "the crate isn't moving: {moved:?}");
    let momentum = 1000.0 * raft.motion.linear.z + 20.0 * moved.motion.linear.z;
    assert!(momentum.abs() < 3.0, "{momentum} N s from nothing");
}

/// The person's solid body has to travel with the ship, or it stops the cargo behind them.
#[test]
fn a_crate_rests_against_someone_on_a_moving_ship() {
    let mut world = World::new();
    let mut hull = test_hull(BodyKind::Kinematic);
    hull.motion.linear = -DVec3::Z * 6.0;
    let deck = world.add_body(&hull).unwrap();
    let who = person(&mut world, 0.0, 0.0, 0.0);
    let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, 0.701), 20.0);
    desc.motion.linear = hull.motion.linear;
    let id = world.add_body(&desc).unwrap();
    for _ in 0..ticks(3.0) {
        world.step().unwrap();
        let deck = world.body(deck).unwrap().pose;
        let crate_moved = deck.point_to_local(world.body(id).unwrap().pose.position) - desc.pose.position;
        let person_moved = deck.point_to_local(world.character(who).unwrap().position);
        assert!(crate_moved.length() < 0.005 && person_moved.length() < 0.005, "{crate_moved} {person_moved}");
    }
}

/// Jumps, lands and jumps again, on a deck that also goes up and down under the feet.
#[test]
fn every_jump_on_a_rocking_deck_happens_and_lands_nearby() {
    for (roll, x, z) in [(15.0, 5.0, -20.0), (15.0, -6.0, 24.0), (22.0, 5.0, 20.0), (22.0, 0.0, 0.0)] {
        let mut scene = Rocking::new(roll, x, z);
        let mut worst: f64 = 0.0;
        for jump in 0..40 {
            // Another wait each time, so jumps start in every part of the roll.
            for _ in 0..20 + jump % 7 * 5 {
                scene.step();
            }
            let from = scene.feet();
            let input = |jump| CharacterInput { walk: DVec3::ZERO, jump, ..Default::default() };
            scene.world.set_character_input(scene.person, input(true)).unwrap();
            scene.step();
            scene.world.set_character_input(scene.person, input(false)).unwrap();
            let heights: Vec<_> = (0..70).map(|_| scene.step().y).collect();
            let top = heights.iter().copied().fold(0.0, f64::max);
            assert!(top > 0.2, "jump {jump} at {x}, {z} only got {top} m up");
            let state = scene.world.character(scene.person).unwrap();
            assert!(state.grounded, "still in the air after jump {jump}: {state:?}");
            worst = worst.max((scene.feet() - from).length());
        }
        println!("40 jumps at {x}, {z} on a deck rolling {roll} degrees: landed up to {worst:.2} m away");
        assert!(worst < 0.5);
    }
}

/// Light things stop at someone who stands. Heavy ones shove them along, but don't go through them.
#[test]
fn a_heavy_crate_shoves_people_out_of_its_way() {
    for (mass, speed) in [(20.0, 3.0), (20.0, 8.0), (200.0, 4.0), (2000.0, 4.0), (2000.0, 8.0)] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let who = person(&mut world, 0.0, 0.0, 0.0);
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), at(0.0, 0.4, -1.0), mass);
        desc.motion.linear.z = speed;
        let id = world.add_body(&desc).unwrap();
        let mut deepest = f64::MIN;
        for _ in 0..ticks(3.0) {
            world.step().unwrap();
            deepest = deepest.max(overlap(&world, who, DVec3::Y, id));
        }
        let (person, thing) = (world.character(who).unwrap().position, world.body(id).unwrap().pose.position);
        println!(
            "{mass} kg at {speed} m/s: {:.0} mm deep, person moved to {person:.2}, crate to {thing:.2}",
            deepest * 1e3
        );
        assert!(thing.z < person.z, "the crate went through");
        assert!(deepest < 0.15, "{deepest} m deep");
    }
}

/// How high someone's feet get when a heavy crate from `from` slides into them beside the ship's side,
/// metres above the deck. They jump every `jumps` steps, if that isn't 0.
fn pinned(mass: f64, speed: f64, x: f64, from: DVec3, heading: f64, jumps: u32) -> f64 {
    let mut world = World::new();
    world.add_body(&test_hull(BodyKind::Static)).unwrap();
    let who = person(&mut world, x, 0.0, 0.0);
    let pose = Pose { position: from, rotation: DQuat::IDENTITY };
    let mut desc = body(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), pose, mass);
    desc.motion.linear.x = speed;
    world.add_body(&desc).unwrap();
    let mut highest = 0.0f64;
    for tick in 1..=ticks(3.0) {
        let walk = DVec3::new(heading.cos(), 0.0, heading.sin()) * 1.4;
        world
            .set_character_input(
                who,
                CharacterInput { walk, jump: jumps > 0 && tick % jumps == 0, ..Default::default() },
            )
            .unwrap();
        world.step().unwrap();
        highest = highest.max(world.character(who).unwrap().position.y);
    }
    highest
}

#[test]
fn being_pinned_against_the_side_does_not_launch_anyone() {
    use std::f64::consts::PI;
    let mut worst = 0.0f64;
    for (mass, speed) in [(200.0, 8.0), (2000.0, 6.0), (2000.0, 8.0), (2000.0, 10.0), (20_000.0, 8.0), (20_000.0, 10.0)]
    {
        for (x, side) in [6.45, 6.3, 6.0].into_iter().flat_map(|x| [0.0, 0.1, -0.25].map(|side| (x, side))) {
            worst = worst.max(pinned(mass, speed, x, DVec3::new(4.0, 0.41, side), PI, 0));
        }
    }
    // They may end up on top of the crate, but not in the sky.
    println!("pinned against the side: up to {worst:.2} m high");
    assert!(worst < 1.3, "{worst} m up");
    // Someone who jumps right after the squeeze.
    let (mut worst, from) = (0.0f64, DVec3::new(4.355, 1.266, -0.165));
    for i in 0..64 {
        let change = |bit: u32| 0.004 * f64::from(i >> (2 * bit) & 3);
        let from = from + DVec3::new(change(0), change(1), 0.0);
        worst = worst.max(pinned(20_000.0, 10.163, 6.226 + change(2), from, 3.827, 25));
    }
    println!("pinned and jumping: up to {worst:.2} m high");
    assert!(worst < 1.8, "{worst} m up");
}
