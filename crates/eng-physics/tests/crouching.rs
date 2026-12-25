//! Crouching, and standing up only where there is room.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

const RADIUS: f64 = 0.3;

/// A deck that rolls, with things on it, and one person.
struct Deck {
    world: World,
    deck: BodyId,
    who: CharacterId,
    solid: Vec<(DVec3, DVec3)>,
    roll: f64,
    time: f64,
}

impl Deck {
    fn new(things: &[(DVec3, DVec3)], roll: f64, time: f64, feet: DVec3) -> Self {
        let mut solid = vec![(DVec3::new(-8.0, -0.2, -8.0), DVec3::new(8.0, 0.0, 8.0))];
        solid.extend(things);
        let mut world = World::new();
        let mut deck = boxes(BodyKind::Kinematic, Layer::Hull, &solid);
        deck.pose = rocking(time, roll);
        let position = deck.pose.point_to_world(feet);
        let deck = world.add_body(&deck).unwrap();
        let who = CharacterDesc { height: 1.8, radius: RADIUS, mass: 80.0, position };
        let who = world.add_character(&who).unwrap();
        Self { world, deck, who, solid, roll, time }
    }

    fn input(&mut self, walk: DVec3, height: Option<f64>, jump: bool) {
        let input = CharacterInput { walk, height, jump, ..Default::default() };
        self.world.set_character_input(self.who, input).unwrap();
    }

    fn state(&self) -> CharacterState {
        self.world.character(self.who).unwrap()
    }

    fn feet(&self) -> DVec3 {
        self.world.body(self.deck).unwrap().pose.point_to_local(self.state().position)
    }

    fn step(&mut self) -> DVec3 {
        self.time += DT;
        self.world.move_kinematic(self.deck, rocking(self.time, self.roll)).unwrap();
        self.world.step().unwrap();
        self.feet()
    }

    /// How far the head is in something.
    fn head(&self, height: f64) -> f64 {
        depth(&self.solid[1..], self.feet(), height, RADIUS)
    }
}

/// Gate 5 of the plan for any game: a 1.8 m man and an opening of 1.5 m, 2 m long.
#[test]
fn a_low_opening_on_a_rolling_deck() {
    let v = DVec3::new;
    let low = [
        (v(-3.0, 1.5, -3.0), v(3.0, 3.0, -1.0)),
        (v(-3.0, 0.0, -3.0), v(-0.6, 1.5, -1.0)),
        (v(0.6, 0.0, -3.0), v(3.0, 1.5, -1.0)),
    ];
    let deepest = many(24, |case| {
        let mut scene = Deck::new(&low, if case % 2 == 0 { 0.0 } else { 15.0 }, case as f64 * 1.7, DVec3::ZERO);
        let ahead = -DVec3::Z * 1.2;
        scene.input(ahead, None, false);
        (0..ticks(3.0)).for_each(|_| assert!(scene.step().z > -1.0, "walked in upright"));
        // Low enough: in to the middle, where they want to stand up all the time.
        scene.input(ahead, Some(1.45), false);
        let mut deepest = f64::MIN;
        while scene.step().z > -2.0 {
            assert_eq!(scene.state().height, 1.45);
            assert!(scene.time < 60.0 + case as f64 * 1.7, "stuck at {}", scene.feet());
        }
        scene.input(DVec3::ZERO, None, false);
        let start = scene.step();
        for _ in 0..ticks(5.0) {
            assert!(scene.step().distance(start) < 0.001 && scene.state().height == 1.45);
            deepest = deepest.max(scene.head(1.45));
        }
        // Out at the far end they get up by themselves, as soon as there is room.
        scene.input(ahead, None, false);
        while scene.state().height < 1.8 {
            let feet = scene.step();
            assert!(feet.z > -3.4, "still low at {feet}");
            deepest = deepest.max(scene.head(scene.state().height));
        }
        assert!(scene.feet().z < -3.0);
        deepest
    });
    let deepest = deepest.into_iter().fold(f64::MIN, f64::max);
    println!("through a 1.5 m opening 24 times: head at most {:.1} mm into something", deepest * 1e3);
    assert!(deepest < 0.005);
}

#[test]
fn heights_that_make_no_sense() {
    let mut scene = Deck::new(&[], 0.0, 0.0, DVec3::ZERO);
    for (wanted, height) in [(-1.0, 0.62), (0.0, 0.62), (9.0, 1.8), (1.2, 1.2), (f64::NAN, 1.8), (f64::INFINITY, 1.8)] {
        scene.input(DVec3::ZERO, Some(wanted), false);
        let feet = scene.step();
        assert!((scene.state().height - height).abs() < 1e-9 && feet.length() < 0.001, "{wanted}: {:?}", scene.state());
    }
}

/// They can't stand up under a crate that lies on them, and can once it is gone.
#[test]
fn nobody_stands_up_into_a_crate() {
    let v = DVec3::new;
    let blocks = [(v(-1.5, 0.0, -0.5), v(-0.5, 1.3, 0.5)), (v(0.5, 0.0, -0.5), v(1.5, 1.3, 0.5))];
    let mut scene = Deck::new(&blocks, 0.0, 0.0, DVec3::Z * 2.0);
    let lid = body(BodyKind::Dynamic, Layer::Prop, cuboid(1.4, 0.1, 0.4), at(0.0, 1.41, 0.0), 50.0);
    let lid = scene.world.add_body(&lid).unwrap();
    scene.input(-DVec3::Z, Some(1.1), false);
    while scene.step().z > 0.0 {}
    scene.input(DVec3::ZERO, None, false);
    for _ in 0..ticks(3.0) {
        scene.step();
        assert_eq!(scene.state().height, 1.1);
    }
    let lid_at =
        scene.world.body(scene.deck).unwrap().pose.point_to_local(scene.world.body(lid).unwrap().pose.position);
    assert!((lid_at.y - 1.4).abs() < 0.01, "the lid went to {lid_at}");
    scene.world.remove_body(lid).unwrap();
    scene.step();
    assert_eq!(scene.state().height, 1.8);
}

/// Ceilings of any height over a rolling deck, and someone who walks, jumps, ducks and gets up.
fn anywhere(case: u64) -> u32 {
    let mut dice = Dice::new(case);
    let mut things = Vec::new();
    for _ in 0..12 {
        let middle = DVec3::new(dice.between(-4.0, 4.0), 0.0, dice.between(-4.0, 4.0));
        let half = DVec3::new(dice.between(0.3, 2.0), 0.0, dice.between(0.3, 2.0));
        let low = dice.between(0.7, 2.3);
        things.push((middle - half + DVec3::Y * low, middle + half + DVec3::Y * 2.6));
    }
    for (x, z) in [(1.0, 0.0), (0.0, 1.0)] {
        for side in [-5.2, 5.2] {
            let (middle, half) = (DVec3::new(x, 0.0, z) * side, DVec3::new(0.2 + 5.0 * z, 0.0, 0.2 + 5.0 * x));
            things.push((middle - half, middle + half + DVec3::Y * 3.0));
        }
    }
    let feet = loop {
        let feet = DVec3::new(dice.between(-4.5, 4.5), 0.0, dice.between(-4.5, 4.5));
        if depth(&things, feet, 1.8, RADIUS) < -0.05 {
            break feet;
        }
        if dice.chance(0.02) {
            return 0;
        }
    };
    let roll = if dice.chance(0.3) { 0.0 } else { dice.between(5.0, 22.0) };
    let mut scene = Deck::new(&things, roll, dice.between(0.0, 70.0), feet);
    let (mut walk, mut height, mut got_up) = (DVec3::ZERO, None, 0);
    for tick in 0..ticks(15.0) {
        if dice.chance(0.04) {
            let heading = dice.between(0.0, std::f64::consts::TAU);
            walk = DVec3::new(heading.cos(), 0.0, heading.sin()) * dice.between(-0.5, 2.0).max(0.0);
            height = dice.chance(0.5).then(|| dice.between(0.5, 1.9));
        }
        scene.input(walk, height, dice.chance(0.02));
        let (before, was) = (scene.feet(), scene.state().height);
        let feet = scene.step();
        let state = scene.state();
        assert!(feet.distance(before) < 0.2, "case {case}, step {tick}: from {before} to {feet}");
        assert!(feet.y > -0.02 && feet.y < 1.0, "case {case}, step {tick}: at {feet}");
        let deep = scene.head(state.height);
        if std::env::var("CASE").is_ok() {
            println!(
                "{tick} {feet:.3} h {:.2} g {} v {:.2} walk {walk:.2} want {height:.2?} deep {deep:.3} floor {:.3}",
                state.height,
                state.grounded,
                state.velocity,
                depth(&scene.solid[..1], feet, state.height, RADIUS)
            );
        }
        if state.height > was {
            got_up += 1;
            let short = scene.head(was);
            let into = into_ceiling(&scene.solid, feet, state.height);
            assert!(into < 0.0, "case {case}, step {tick}: {into} m into the ceiling at {feet}");
            assert!(
                deep < short.max(0.0) + 0.015,
                "case {case}, step {tick}: got up {deep} m into something at {feet}"
            );
        }
        assert!(deep < 0.05, "case {case}, step {tick}: {deep} m into something at {feet}, {state:?}");
    }
    got_up
}

#[test]
fn random_ceilings() {
    println!("300 random rooms: got up {} times", many(300, anywhere).into_iter().sum::<u32>());
}

#[test]
#[ignore = "takes a minute"]
fn many_random_ceilings() {
    println!("10000 random rooms: got up {} times", many(10_000, anywhere).into_iter().sum::<u32>());
}

#[test]
#[ignore]
fn dbg() {
    anywhere(std::env::var("CASE").unwrap().parse().unwrap());
}
