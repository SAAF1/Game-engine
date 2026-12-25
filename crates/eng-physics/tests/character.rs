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
    world.set_character_input(id, CharacterInput { walk: DVec3::new(x, 0.0, z), jump: false }).unwrap();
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
            // The upright capsule's round bottom lifts the feet a little on a slope.
            let slope = (scene.world.body(scene.deck).unwrap().pose.rotation * DVec3::Y).y;
            let lift = 0.3 * (1.0 - slope);
            assert!((feet.y - lift * slope).abs() < 0.003, "feet {} m above the deck", feet.y);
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
            // The inside of the side is at 6.8 m. Measured at the middle of the capsule's round bottom,
            // because the feet swing under it as the ship rolls.
            let middle = scene.world.character(scene.person).unwrap().position + DVec3::Y * 0.3;
            let middle = scene.world.body(scene.deck).unwrap().pose.point_to_local(middle);
            assert!(middle.x.abs() < 6.8 - 0.3 + 0.01, "in the side: {middle}");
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
    world.set_character_input(person, CharacterInput { walk: DVec3::ZERO, jump: true }).unwrap();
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
