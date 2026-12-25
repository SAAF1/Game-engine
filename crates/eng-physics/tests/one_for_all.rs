//! Nothing that happens to one body or person may stop the world for everybody else.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

fn person(world: &mut World, position: DVec3) -> CharacterId {
    world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position }).unwrap()
}

fn walk(world: &mut World, id: CharacterId, walk: DVec3) {
    world.set_character_input(id, CharacterInput { walk, ..Default::default() }).unwrap();
}

/// Someone who walks to and fro on the floor while something else goes wrong.
struct Bystander {
    id: CharacterId,
    start: DVec3,
}

impl Bystander {
    fn new(world: &mut World) -> Self {
        world.add_body(&floor()).unwrap();
        let id = person(world, DVec3::new(20.0, 0.0, 20.0));
        world.step().unwrap();
        Self { id, start: world.character(id).unwrap().position }
    }

    /// Steps the world and checks that this person still gets where they want.
    fn walk_on(&self, world: &mut World, seconds: u32) {
        for second in 0..seconds {
            let way = if second % 2 == 0 { DVec3::X } else { DVec3::NEG_X };
            walk(world, self.id, way * 1.5);
            for _ in 0..60 {
                world.step().unwrap_or_else(|error| panic!("the world stopped after {second} s: {error}"));
            }
            let at = world.character(self.id).unwrap();
            let gone = (at.position - self.start).x;
            let wanted = if second % 2 == 0 { 1.5 } else { 0.0 };
            assert!(at.grounded && (gone - wanted).abs() < 0.1, "after {second} s: {gone} m instead of {wanted}");
        }
    }
}

#[test]
fn someone_falls_for_10_minutes() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let falling = person(&mut world, DVec3::new(200.0, 0.0, 0.0));
    bystander.walk_on(&mut world, 600);
    let state = world.character(falling).unwrap();
    println!("falls at {:.1} m/s, {:.0} m down", -state.velocity.y, -state.position.y);
    assert!((state.velocity.y + 55.0).abs() < 0.5 && !state.grounded);
}

#[test]
fn a_fall_is_free_at_first() {
    let mut world = World::new();
    let id = person(&mut world, DVec3::ZERO);
    let mut speeds = Vec::new();
    for _ in 0..20 * 60 {
        world.step().unwrap();
        speeds.push(-world.character(id).unwrap().velocity.y);
    }
    // v = 55 tanh(g t / 55)
    for (i, speed) in speeds.iter().enumerate().skip(1) {
        let real = 55.0 * (GRAVITY * (i + 1) as f64 * DT / 55.0).tanh();
        assert!((speed - real).abs() < 0.3, "{speed} instead of {real} m/s after {i} steps");
    }
}

#[test]
fn loose_things_fall_for_10_minutes() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let shape = cuboid(0.4, 0.4, 0.4);
    let spinning = |x: f64| {
        let mut desc = body(BodyKind::Dynamic, Layer::Prop, shape.clone(), at(x, 0.0, 0.0), 20.0);
        desc.motion.angular = DVec3::new(30.0, 20.0, -25.0);
        desc
    };
    world.add_body(&spinning(100.0)).unwrap();
    world.add_body(&ball(DVec3::new(120.0, 0.0, 0.0), DVec3::new(300.0, -390.0, 0.0))).unwrap();
    let mut hull = test_hull(BodyKind::Dynamic);
    hull.pose = at(300.0, 0.0, 0.0);
    world.add_body(&hull).unwrap();
    // Two people ride down: one on the falling hull, one on a crate.
    person(&mut world, DVec3::new(300.0, 0.0, 0.0));
    world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(1.0, 0.2, 1.0), at(400.0, 0.0, 0.0), 500.0)).unwrap();
    person(&mut world, DVec3::new(400.0, 0.25, 0.0));
    bystander.walk_on(&mut world, 600);
}

#[test]
fn people_on_things_at_the_speed_limit() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let mut sled = body(BodyKind::Kinematic, Layer::Hull, cuboid(5.0, 0.5, 5.0), at(0.0, 50.0, 0.0), 1000.0);
    sled.motion.linear = DVec3::Z * 499.0;
    let sled = world.add_body(&sled).unwrap();
    let rider = person(&mut world, DVec3::new(0.0, 50.5, 0.0));
    walk(&mut world, rider, DVec3::Z * 5.0);
    for i in 0..120 {
        world.set_motion(sled, Motion { linear: DVec3::Z * 499.0, angular: DVec3::Y * f64::from(i % 40) }).unwrap();
        world
            .set_character_input(
                rider,
                CharacterInput { walk: DVec3::Z * 5.0, jump: i % 30 == 29, ..Default::default() },
            )
            .unwrap();
        world.step().unwrap();
    }
    bystander.walk_on(&mut world, 2);
}

/// A ladder and the one who climbs it may go anywhere at any speed.
#[test]
fn climbers_on_things_at_the_speed_limit() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let mast = body(BodyKind::Kinematic, Layer::Hull, cuboid(0.1, 5.0, 0.1), at(0.0, 60.0, 0.0), 1000.0);
    let mast = world.add_body(&mast).unwrap();
    let ladder = |y: f64| DVec3::new(0.0, y, 0.1);
    let desc = LadderDesc { bottom: ladder(-5.0), top: ladder(5.0), facing: DVec3::Z, width: 0.4 };
    world.add_ladder(mast, &desc).unwrap();
    let climber = person(&mut world, DVec3::new(0.0, 58.0, 0.4));
    let climb = |world: &mut World, speed| {
        let input = CharacterInput { climb: Some(speed), height: Some(speed), ..Default::default() };
        world.set_character_input(climber, input).unwrap();
        world.step().unwrap();
    };
    climb(&mut world, 0.0);
    assert!(world.character(climber).unwrap().ladder.is_some());
    for speed in [1e300, -1e300, f64::INFINITY, f64::NAN, 1.0] {
        (0..10).for_each(|_| climb(&mut world, speed));
    }
    for i in 0..120 {
        let motion = Motion { linear: DVec3::Z * f64::from(i) * 4.0, angular: DVec3::X * f64::from(i % 40) };
        world.set_motion(mast, motion).unwrap();
        climb(&mut world, 1.0);
    }
    world.remove_body(mast).unwrap();
    bystander.walk_on(&mut world, 60);
}

#[test]
fn impossible_wishes_are_refused_or_harmless() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let eager = person(&mut world, DVec3::new(-20.0, 0.0, 0.0));
    for speed in [1e6, 1e7, 1e9, 1e300] {
        walk(&mut world, eager, DVec3::X * speed);
        bystander.walk_on(&mut world, 10);
    }
    for bad in [DVec3::NAN, DVec3::INFINITY] {
        assert!(world.set_character_input(eager, CharacterInput { walk: bad, ..Default::default() }).is_err());
    }
    bystander.walk_on(&mut world, 2);
}

#[test]
fn walking_into_tiny_and_featherlight_things() {
    let mut world = World::new();
    let bystander = Bystander::new(&mut world);
    let id = person(&mut world, DVec3::new(-10.0, 0.0, 0.0));
    walk(&mut world, id, DVec3::X * 5.0);
    for i in 0..60 {
        let size = [0.4, 0.1, 0.03][i % 3];
        let mass = [0.01, 0.5, 20.0][i / 3 % 3];
        let place = at(-9.0 + 0.25 * i as f64, 0.45, 0.21 * (i % 5) as f64 - 0.4);
        world.add_body(&body(BodyKind::Dynamic, Layer::Prop, cuboid(size, size, size), place, mass)).unwrap();
    }
    bystander.walk_on(&mut world, 8);
}
