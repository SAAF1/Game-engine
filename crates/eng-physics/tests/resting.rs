//! People who stand still for a while rest: they cost next to nothing, and nobody can tell.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

/// Long enough for anyone to settle.
const SETTLED: f64 = 2.0;

struct Scene {
    world: World,
    deck: BodyId,
    people: Vec<CharacterId>,
    tick: u32,
    /// Where the deck is, `t` seconds after the start.
    moves: fn(f64) -> Pose,
}

impl Scene {
    fn new(places: &[(f64, f64)], moves: fn(f64) -> Pose) -> Self {
        let mut world = World::new();
        let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
        let person = |(x, z): &(f64, f64)| {
            let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(*x, 0.0, *z) };
            world.add_character(&desc).unwrap()
        };
        let people = places.iter().map(person).collect();
        Self { world, deck, people, tick: 0, moves }
    }

    /// One person in a rolling sea who has come to rest.
    fn resting() -> Self {
        let mut scene = Self::new(&[(3.0, -10.0)], rolling);
        scene.run(SETTLED);
        assert!(scene.person(0).resting);
        scene
    }

    fn person(&self, i: usize) -> CharacterState {
        self.world.character(self.people[i]).unwrap()
    }

    /// Where someone's feet are, in the space of the deck.
    fn feet(&self, i: usize) -> DVec3 {
        self.world.body(self.deck).unwrap().pose.point_to_local(self.person(i).position)
    }

    fn step(&mut self) {
        self.tick += 1;
        if self.world.body(self.deck).is_ok() {
            self.world.move_kinematic(self.deck, (self.moves)(f64::from(self.tick) * DT)).unwrap();
        }
        self.world.step().unwrap();
    }

    fn run(&mut self, seconds: f64) {
        (0..ticks(seconds)).for_each(|_| self.step());
    }

    /// Steps until the person wakes, which must not make them jump. Returns the seconds it took.
    fn until_awake(&mut self, within: f64) -> f64 {
        let start = self.tick;
        for _ in 0..ticks(within) {
            let before = self.person(0);
            self.step();
            let after = self.person(0);
            if !after.resting {
                let jump = (after.position - before.position - before.velocity * DT).length();
                assert!(jump < 0.02, "jumped {:.1} mm on waking", jump * 1e3);
                return f64::from(self.tick - start) * DT;
            }
        }
        panic!("still rests after {within} s");
    }

    /// Something at a place on the deck, moving over it.
    fn add(&mut self, kind: BodyKind, layer: Layer, shape: Shape, mass: f64, place: DVec3, speed: DVec3) -> BodyId {
        let now = self.world.body(self.deck).unwrap();
        let pose = Pose { position: now.pose.point_to_world(place), rotation: now.pose.rotation };
        let mut desc = body(kind, layer, shape, pose, mass);
        desc.motion.linear = now.motion.at(pose.position, now.center_of_mass) + now.pose.rotation * speed;
        self.world.add_body(&desc).unwrap()
    }
}

const CORNERS: [(f64, f64); 5] = [(5.0, -20.0), (-6.0, 25.0), (0.0, 0.0), (6.45, 3.0), (-2.0, -27.4)];

#[test]
fn a_minute_of_rolling_ends_in_the_same_places() {
    let run = |rests: bool| {
        let mut scene = Scene::new(&CORNERS, rolling);
        let mut apart = Vec::new();
        for _ in 0..ticks(60.0) {
            if !rests {
                scene.people.iter().for_each(|id| scene.world.wake_character(*id).unwrap());
            }
            scene.step();
            apart.push((0..CORNERS.len()).map(|i| (scene.person(i), scene.feet(i))).collect::<Vec<_>>());
        }
        assert!((0..CORNERS.len()).all(|i| scene.person(i).resting == rests));
        apart
    };
    let (rested, awake) = std::thread::scope(|scope| {
        let rested = scope.spawn(|| run(true));
        (rested.join().unwrap(), run(false))
    });
    let (mut place, mut speed) = (0.0f64, 0.0f64);
    for ((a, a_feet), (b, b_feet)) in rested.iter().flatten().zip(awake.iter().flatten()) {
        assert!(a.grounded && b.grounded && a.ground == b.ground);
        place = place.max(a_feet.distance(*b_feet));
        speed = speed.max(a.velocity.distance(b.velocity));
    }
    println!("rested or not: {:.2} mm and {:.2} mm/s apart at most", place * 1e3, speed * 1e3);
    assert!(place < 0.01 && speed < 0.05);
}

#[test]
fn input_wakes_at_once() {
    let inputs = [
        CharacterInput { walk: DVec3::X, ..Default::default() },
        CharacterInput { jump: true, ..Default::default() },
        CharacterInput { height: Some(1.2), ..Default::default() },
    ];
    for input in inputs {
        let (mut scene, mut other) = (Scene::resting(), Scene::new(&[(3.0, -10.0)], rolling));
        for _ in 0..scene.tick {
            other.world.wake_character(other.people[0]).unwrap();
            other.step();
        }
        for scene in [&mut scene, &mut other] {
            scene.world.set_character_input(scene.people[0], input).unwrap();
            scene.step();
            assert!(!scene.person(0).resting);
            scene.run(0.4);
        }
        let apart = scene.feet(0).distance(other.feet(0));
        assert!(apart < 0.01, "{input:?} took them {:.1} mm somewhere else", apart * 1e3);
    }
}

#[test]
fn being_told_to_wake_or_losing_the_ground_wakes() {
    let mut scene = Scene::resting();
    let before = scene.feet(0);
    scene.world.wake_character(scene.people[0]).unwrap();
    assert!(!scene.person(0).resting);
    scene.step();
    assert!(!scene.person(0).resting && scene.feet(0).distance(before) < 1e-3);
    scene.run(SETTLED);
    assert!(scene.person(0).resting, "and they rest again");

    let from = scene.person(0).position.y;
    scene.world.remove_body(scene.deck).unwrap();
    scene.run(0.5);
    let person = scene.person(0);
    assert!(!person.resting && !person.grounded && person.position.y < from - 0.5, "{person:?}");
}

#[test]
fn a_heel_or_a_jerk_that_nobody_can_stand_wakes() {
    let still = |_: f64| Pose::IDENTITY;
    let heels = |t: f64| Pose {
        position: DVec3::ZERO,
        rotation: DQuat::from_rotation_z(((t - 3.0) * 10.0).clamp(0.0, 60.0).to_radians()),
    };
    let jerks = |t: f64| at(if t < 3.0 { 0.0 } else { 4.0 * (t - 3.0) }, 0.0, 0.0);
    for (name, moves, wakes) in
        [("still", still as fn(f64) -> Pose, false), ("heels", heels, true), ("jerks", jerks, true)]
    {
        let run = |rests: bool| {
            let mut scene = Scene::new(&[(0.0, 0.0)], moves);
            for i in 0..ticks(9.0) {
                if !rests {
                    scene.world.wake_character(scene.people[0]).unwrap();
                }
                scene.step();
                assert!(!rests || i != ticks(2.9) || scene.person(0).resting, "{name}");
            }
            scene.feet(0)
        };
        let (rested, awake) = (run(true), run(false));
        assert_eq!(rested.length() > 0.1, wakes, "{name}: feet at {rested}");
        assert!(rested.distance(awake) < 0.05, "{name}: {rested} rested, {awake} awake");
    }
}

#[test]
fn a_loose_thing_that_hits_them_wakes_and_stops() {
    let mut scene = Scene::resting();
    let place = scene.feet(0) + DVec3::new(-1.5, 0.42, 0.0);
    let cargo = scene.add(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), 60.0, place, DVec3::X * 4.0);
    let took = scene.until_awake(1.0);
    assert!((0.1..0.5).contains(&took), "it hit after {took} s");
    scene.run(0.5);
    let up = scene.world.body(scene.deck).unwrap().pose.rotation * DVec3::Y;
    assert!(overlap(&scene.world, scene.people[0], up, cargo) < 0.02);
}

#[test]
fn what_lies_near_them_does_not_keep_them_awake() {
    let mut scene = Scene::new(&[(3.0, -10.0)], |t| rocking(t, 4.0));
    scene.add(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), 60.0, DVec3::new(3.75, 0.41, -10.0), DVec3::ZERO);
    scene.run(5.0);
    assert!(scene.person(0).resting);
}

#[test]
fn a_wall_that_comes_wakes_before_it_touches_and_pushes_them_along() {
    let mut scene = Scene::new(&[(0.0, 0.0)], |_| Pose::IDENTITY);
    let door = scene.add(
        BodyKind::Kinematic,
        Layer::Hull,
        cuboid(0.1, 1.0, 1.0),
        1000.0,
        DVec3::Y - DVec3::X * 3.0,
        DVec3::ZERO,
    );
    scene.run(SETTLED);
    assert!(scene.person(0).resting);
    for i in 1..=ticks(4.0) {
        let x = -3.0 + f64::from(i) * DT;
        scene.world.move_kinematic(door, at(x, 1.0, 0.0)).unwrap();
        scene.step();
        let gap = scene.feet(0).x - 0.3 - (x + 0.1);
        assert!(gap > -0.03, "the door is {:.0} mm in them", gap * -1e3);
        assert!(gap > 0.05 || !scene.person(0).resting, "rests {:.0} mm from it", gap * 1e3);
    }
    assert!(scene.feet(0).x > 1.3);
}

#[test]
fn something_put_into_them_wakes() {
    let mut scene = Scene::new(&[(0.0, 0.0)], |_| Pose::IDENTITY);
    scene.run(SETTLED);
    let far =
        scene.add(BodyKind::Static, Layer::World, cuboid(0.4, 0.4, 0.4), 0.0, DVec3::new(2.0, 0.5, 0.0), DVec3::ZERO);
    scene.step();
    assert!(scene.person(0).resting, "it is far off");
    scene.world.set_pose(far, at(0.6, 0.5, 0.0)).unwrap();
    scene.step();
    assert!(!scene.person(0).resting);
    scene.run(3.0);
    assert!(scene.feet(0).x < -0.05, "they are out of it: {}", scene.feet(0));
}

#[test]
fn two_runs_and_a_save_give_the_same_numbers() {
    let start = || {
        let mut scene = Scene::new(&CORNERS, rolling);
        for x in [-1.0, 4.0] {
            let speed = DVec3::X * 2.0;
            scene.add(BodyKind::Dynamic, Layer::Prop, cuboid(0.4, 0.4, 0.4), 40.0, DVec3::new(x, 0.41, 0.2), speed);
        }
        scene
    };
    let go_on = |scene: &mut Scene| {
        let mut all = Vec::new();
        for i in 0..ticks(8.0) {
            let walk = if i > 200 && i < 260 { DVec3::Z } else { DVec3::ZERO };
            scene.world.set_character_input(scene.people[1], CharacterInput { walk, ..Default::default() }).unwrap();
            scene.step();
            all.push(format!("{:?}", scene.people.iter().map(|id| scene.world.character(*id)).collect::<Vec<_>>()));
        }
        all
    };
    let (mut a, mut b) = (start(), start());
    a.run(4.0);
    b.run(4.0);
    assert!((0..CORNERS.len()).filter(|i| a.person(*i).resting).count() >= 3);
    let text = a.world.save().unwrap();
    let mut c = Scene { world: World::load(&text, &|_| None).unwrap().world, people: a.people.clone(), ..a };
    assert_eq!(c.world.save().unwrap(), text);
    let after = go_on(&mut b);
    assert!(after == go_on(&mut c), "it goes on differently after loading");
    let mut d = start();
    d.run(4.0);
    assert!(after == go_on(&mut d), "two runs differ");
}

#[test]
fn someone_without_room_stops_shaking() {
    let mut scene = Scene::new(&[(0.0, 0.0)], |_| Pose::IDENTITY);
    for x in [-0.34, 0.34] {
        let wall = cuboid(0.1, 1.0, 1.0);
        scene.add(BodyKind::Static, Layer::World, wall, 0.0, DVec3::new(x, 1.0, 0.0), DVec3::ZERO);
    }
    scene.run(5.0);
    assert!(scene.person(0).resting);
    let start = scene.feet(0);
    scene.run(1.0);
    assert!(scene.person(0).resting && scene.feet(0) == start && start.length() < 0.5, "{start}");
}

#[test]
fn they_weigh_down_what_floats_as_much_as_before() {
    let run = |rests: bool| {
        let mut world = World::new();
        let raft = body(BodyKind::Dynamic, Layer::Hull, cuboid(4.0, 0.5, 6.0), at(0.0, -0.5, 0.0), 5000.0);
        let raft = world.add_body(&raft).unwrap();
        let person = |(x, z): (f64, f64)| {
            let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(x, 0.0, z) };
            world.add_character(&desc).unwrap()
        };
        let people = [(3.5, 5.0), (3.5, 3.0), (3.0, -1.0)].map(person);
        for _ in 0..ticks(30.0) {
            let state = world.body(raft).unwrap();
            for (x, z) in [(-4.0, -6.0), (4.0, -6.0), (-4.0, 6.0), (4.0, 6.0)] {
                let point = state.pose.point_to_world(DVec3::new(x, 0.0, z));
                let speed = state.motion.at(point, state.center_of_mass).y;
                let force = DVec3::Y * (5000.0 * GRAVITY / 4.0 - 20_000.0 * point.y - 2_000.0 * speed);
                world.add_force(raft, ForceAt { force, point }).unwrap();
            }
            if !rests {
                people.iter().for_each(|id| world.wake_character(*id).unwrap());
            }
            world.step().unwrap();
        }
        assert!(people.iter().all(|id| world.character(*id).unwrap().resting == rests));
        world.body(raft).unwrap().pose
    };
    let (rested, awake) = (run(true), run(false));
    let corner = DVec3::new(4.0, 0.0, 6.0);
    assert!(rested.point_to_world(corner).y < -0.03, "{rested:?}");
    let apart = rested.point_to_world(corner).distance(awake.point_to_world(corner));
    assert!(apart < 1e-3, "a corner of the raft is {:.2} mm apart", apart * 1e3);
}
