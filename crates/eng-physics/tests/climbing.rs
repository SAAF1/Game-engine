//! Ladders and steep stairs, still and on a rolling deck.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

const HEIGHT: f64 = 1.8;
const RADIUS: f64 = 0.3;

/// Two floors with a ladder between them, through a hatch just long enough. The ladder's foot is the
/// origin, and people climb it on the +z side.
struct Scene {
    world: World,
    deck: BodyId,
    who: CharacterId,
    ladder: LadderId,
    solid: Vec<(DVec3, DVec3)>,
    top: DVec3,
    roll: f64,
    time: f64,
    /// For how many steps they have been over 3 cm deep in something.
    deep: u32,
}

struct Plan {
    degrees: f64,
    rise: f64,
    width: f64,
    roll: f64,
    /// When the deck starts to roll, seconds.
    time: f64,
    /// How tall a person fits through the hatch.
    room: f64,
}

impl Default for Plan {
    fn default() -> Self {
        Self { degrees: 70.0, rise: 2.5, width: 0.7, roll: 15.0, time: 0.0, room: HEIGHT }
    }
}

impl Scene {
    fn new(plan: &Plan, feet: DVec3) -> Self {
        let Plan { degrees, rise, width, roll, time, room } = *plan;
        let slant = degrees.to_radians();
        let lean = if degrees == 90.0 { 0.0 } else { 1.0 / slant.tan() };
        let top = DVec3::new(0.0, rise, -rise * lean);
        let (thick, side) = (0.15, width / 2.0);
        let v = DVec3::new;
        // The far edge of the hatch: 5 cm from the head of someone who comes up through it.
        let offset = (RADIUS + 0.03 - RADIUS * slant.cos()) / slant.sin();
        let hatch = -(rise - thick - room).max(0.0) * lean + offset + RADIUS + 0.05;
        let mut solid = vec![
            (v(-4.0, -0.2, -6.0), v(4.0, 0.0, 6.0)),
            (v(-4.0, rise - thick, top.z - 4.0), v(4.0, rise, top.z)),
            (v(-4.0, rise - thick, hatch), v(4.0, rise, 6.0)),
            (v(-4.0, rise - thick, top.z), v(-side - 0.1, rise, hatch)),
            (v(side + 0.1, rise - thick, top.z), v(4.0, rise, hatch)),
        ];
        let steps = (rise / 0.25).ceil();
        for i in 1..steps as u32 {
            let y = rise * f64::from(i) / steps;
            solid.push((v(-side, y - 0.03, -y * lean - 0.12), v(side, y, -y * lean)));
        }
        let mut world = World::new();
        let mut deck = boxes(BodyKind::Kinematic, Layer::Hull, &solid);
        deck.pose = rocking(time, roll);
        let start = deck.pose.point_to_world(feet);
        let deck = world.add_body(&deck).unwrap();
        let ladder = LadderDesc { bottom: DVec3::ZERO, top, facing: DVec3::Z, width };
        let ladder = world.add_ladder(deck, &ladder).unwrap();
        let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: start };
        let who = world.add_character(&who).unwrap();
        Self { world, deck, who, ladder, solid, top, roll, time, deep: 0 }
    }

    fn input(&mut self, input: CharacterInput) {
        self.world.set_character_input(self.who, input).unwrap();
    }

    fn climb(&mut self, speed: f64) {
        self.input(CharacterInput { climb: Some(speed), ..Default::default() });
    }

    fn state(&self) -> CharacterState {
        self.world.character(self.who).unwrap()
    }

    /// In the space of the deck.
    fn feet(&self) -> DVec3 {
        self.world.body(self.deck).unwrap().pose.point_to_local(self.state().position)
    }

    /// The feet after a step, which must not go through anything or jump.
    fn step(&mut self) -> DVec3 {
        let before = self.feet();
        self.time += DT;
        self.world.move_kinematic(self.deck, rocking(self.time, self.roll)).unwrap();
        self.world.step().unwrap();
        let (feet, state) = (self.feet(), self.state());
        let deep = depth(&self.solid, feet, state.height, RADIUS);
        // Someone who falls past the edge of a step is let out of it by 2 cm in each step.
        self.deep = if deep > 0.03 { self.deep + 1 } else { 0 };
        assert!(deep < 0.1 && self.deep < 8, "{deep} m into something at {feet} for {} steps", self.deep);
        assert!(feet.distance(before) < 0.34, "from {before} to {feet} in one step");
        feet
    }

    fn until(&mut self, seconds: f64, done: impl Fn(&CharacterState) -> bool) -> f64 {
        for tick in 0..ticks(seconds) {
            self.step();
            if done(&self.state()) {
                return f64::from(tick) * DT;
            }
        }
        panic!("{:.3?}: still at {} after {seconds} s: {:?}", self.top, self.feet(), self.state());
    }
}

/// Gate 5 of the plan for any game.
#[test]
fn ladders_from_50_to_90_degrees_on_a_rolling_deck() {
    let angles = [50.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0];
    let cases = (angles.len() * 2 * 10) as u64;
    let times = many(cases, |case| {
        let degrees = angles[case as usize % angles.len()];
        let roll = if case / 9 % 2 == 0 { 0.0 } else { 15.0 };
        let plan = Plan { degrees, roll, time: (case / 18) as f64, ..Default::default() };
        let mut scene = Scene::new(&plan, DVec3::new(0.0, 0.0, 0.7));
        scene.climb(0.8);
        let time = scene.until(8.0, |s| s.grounded && s.ladder.is_none() && s.position.y > 1.0);
        let feet = scene.step();
        assert!((feet.y - 2.5).abs() < 0.01 && feet.z < scene.top.z, "{degrees} degrees: got off at {feet}");
        // They stay off, although they still want to go up.
        (0..60).for_each(|i| {
            assert!(
                scene.step().distance(feet) < 0.001,
                "case {case}: {degrees} degrees: from {feet} to {} in {i}",
                scene.feet()
            )
        });
        assert!(scene.state().ladder.is_none());
        scene.climb(-0.8);
        scene.until(1.0, |s| s.ladder.is_some());
        scene.until(8.0, |s| s.grounded);
        let feet = scene.step();
        assert!(feet.y.abs() < 0.01, "{degrees} degrees: got off at {feet}");
        (0..60).for_each(|i| {
            assert!(
                scene.step().distance(feet) < 0.001,
                "case {case}: {degrees} degrees: from {feet} to {} in {i}",
                scene.feet()
            )
        });
        time
    });
    println!("up 2.5 m at 0.8 m/s in {cases} cases: at most {:.1} s", times.into_iter().fold(0.0, f64::max));
}

#[test]
fn holding_still_on_a_ladder() {
    for degrees in [50.0, 70.0, 90.0] {
        let mut scene = Scene::new(&Plan { degrees, ..Default::default() }, DVec3::new(0.0, 0.0, 0.6));
        scene.climb(0.8);
        (0..100).for_each(|_| {
            scene.step();
        });
        scene.climb(0.0);
        let start = scene.step();
        let state = scene.state();
        assert!(state.ladder == Some(scene.ladder) && !state.grounded && state.ground == Some(scene.deck), "{state:?}");
        let drift = (0..ticks(30.0)).map(|_| scene.step().distance(start)).fold(0.0, f64::max);
        println!("30 s on a ladder of {degrees} degrees: drift {:.2} mm", drift * 1e3);
        assert!(drift < 0.001);
    }
}

#[test]
fn letting_go_and_catching_the_ladder_again() {
    let mut scene = Scene::new(&Plan { degrees: 90.0, rise: 4.0, roll: 0.0, ..Default::default() }, DVec3::Z * 0.4);
    scene.climb(1.0);
    scene.until(5.0, |s| s.position.y > 2.0);
    scene.input(CharacterInput::default());
    let from = scene.step().y;
    assert!(scene.state().ladder.is_none());
    (0..15).for_each(|_| {
        scene.step();
    });
    let fell = from - scene.feet().y;
    assert!((0.25..0.45).contains(&fell), "fell {fell} m in a quarter of a second");
    scene.climb(0.0);
    let caught = scene.step();
    assert!(scene.state().ladder.is_some());
    (0..60).for_each(|_| assert!(scene.step().distance(caught) < 0.05));
    // Too fast to catch near the end of a long fall.
    scene.climb(1.0);
    scene.until(5.0, |s| s.position.y > 2.3);
    scene.input(CharacterInput::default());
    (0..32).for_each(|_| {
        scene.step();
    });
    scene.climb(0.0);
    scene.step();
    assert!(scene.state().ladder.is_none(), "caught it at {:?}", scene.state().velocity);
    scene.until(1.0, |s| s.grounded);
}

/// Nobody who stands on the ground is taken along by a ladder that rushes past.
#[test]
fn a_ladder_that_goes_by_fast_is_let_go() {
    for (speed, takes) in [(1.0, true), (3.0, true), (5.0, false), (20.0, false)] {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: DVec3::ZERO };
        let who = world.add_character(&who).unwrap();
        world.step().unwrap();
        let mut cart =
            body(BodyKind::Kinematic, Layer::Hull, cuboid(0.3, 2.0, 0.05), at(-speed * DT, 2.0, -0.45), 100.0);
        cart.motion.linear.x = speed;
        let cart = world.add_body(&cart).unwrap();
        let desc = LadderDesc { bottom: -DVec3::Y * 2.0, top: DVec3::Y * 2.0, facing: DVec3::Z, width: 0.6 };
        world.add_ladder(cart, &desc).unwrap();
        world.set_character_input(who, CharacterInput { climb: Some(0.5), ..Default::default() }).unwrap();
        for _ in 0..10 {
            world.step().unwrap();
            let state = world.character(who).unwrap();
            assert!(state.ladder.is_none() || takes, "took hold at {speed} m/s");
        }
        assert_eq!(world.character(who).unwrap().ladder.is_some(), takes, "{speed} m/s");
    }
}

/// Letting go and jumping in the same step leaps off, as high as any jump.
#[test]
fn leaping_off_a_ladder() {
    let plan = Plan { degrees: 90.0, rise: 4.0, roll: 0.0, ..Default::default() };
    let mut scene = Scene::new(&plan, DVec3::Z * 0.4);
    scene.climb(1.0);
    scene.until(5.0, |s| s.position.y > 1.0);
    let from = scene.feet();
    scene.input(CharacterInput { walk: DVec3::Z * 1.4, jump: true, ..Default::default() });
    let mut top = scene.step().y;
    scene.input(CharacterInput { walk: DVec3::Z * 1.4, ..Default::default() });
    while !scene.state().grounded {
        top = top.max(scene.step().y);
    }
    let landed = scene.feet();
    assert!((0.40..0.50).contains(&(top - from.y)), "leapt {} m up", top - from.y);
    assert!(landed.y.abs() < 0.01 && landed.z > from.z + 0.8, "landed at {landed}");
}

/// The hatch only has room for 1.5 m.
#[test]
fn stooping_through_a_tight_hatch() {
    let plan = || Plan { degrees: 55.0, room: 1.45, ..Default::default() };
    let mut scene = Scene::new(&plan(), DVec3::Z * 0.6);
    scene.climb(0.8);
    (0..ticks(5.0)).for_each(|_| {
        scene.step();
    });
    let state = scene.state();
    assert!(state.ladder.is_some() && scene.feet().y < 1.0, "fits without stooping: {}", scene.feet());
    scene.input(CharacterInput { climb: Some(0.8), height: Some(1.4), ..Default::default() });
    scene.until(8.0, |s| s.grounded);
    assert!((scene.feet().y - 2.5).abs() < 0.01);
    scene.input(CharacterInput::default());
    scene.step();
    assert_eq!(scene.state().height, HEIGHT);
}

#[test]
fn a_ladder_to_nowhere_keeps_people_below_its_top() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let pole = body(BodyKind::Static, Layer::World, cuboid(0.05, 2.0, 0.05), at(0.0, 2.0, -0.05), 0.0);
    let pole = world.add_body(&pole).unwrap();
    let desc = LadderDesc {
        bottom: -DVec3::new(0.0, 2.0, -0.1),
        top: DVec3::new(0.0, 2.0, 0.1),
        facing: DVec3::Z,
        width: 0.3,
    };
    let ladder = world.add_ladder(pole, &desc).unwrap();
    let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: DVec3::Z * 0.5 };
    let who = world.add_character(&who).unwrap();
    world.set_character_input(who, CharacterInput { climb: Some(1.0), ..Default::default() }).unwrap();
    (0..ticks(6.0)).for_each(|_| world.step().unwrap());
    let state = world.character(who).unwrap();
    assert!(state.ladder == Some(ladder) && (state.position.y - 3.0).abs() < 0.01, "{state:?}");
    // It goes away under their hands, with the body it is on.
    world.remove_body(pole).unwrap();
    assert!(matches!(world.remove_ladder(ladder), Err(PhysicsError::NotFound)));
    (0..ticks(2.0)).for_each(|_| world.step().unwrap());
    let state = world.character(who).unwrap();
    assert!(state.ladder.is_none() && state.grounded && state.position.y.abs() < 0.01, "{state:?}");
}

#[test]
fn nobody_reaches_a_ladder_through_a_wall() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let wall = body(BodyKind::Static, Layer::World, cuboid(2.0, 2.0, 0.05), at(0.0, 2.0, 0.0), 0.0);
    let wall = world.add_body(&wall).unwrap();
    // On the far side of the wall, but facing them.
    let desc = LadderDesc {
        bottom: DVec3::new(0.0, -2.0, -0.4),
        top: DVec3::new(0.0, 2.0, -0.4),
        facing: DVec3::Z,
        width: 0.5,
    };
    world.add_ladder(wall, &desc).unwrap();
    let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: DVec3::Z * 0.4 };
    let who = world.add_character(&who).unwrap();
    world.set_character_input(who, CharacterInput { climb: Some(1.0), ..Default::default() }).unwrap();
    for _ in 0..ticks(2.0) {
        world.step().unwrap();
        let state = world.character(who).unwrap();
        assert!(state.grounded && state.ladder.is_none(), "{state:?}");
    }
}

#[test]
fn ladders_that_make_no_sense_are_refused() {
    let mut world = World::new();
    let floor = world.add_body(&floor()).unwrap();
    let good = LadderDesc { bottom: DVec3::ZERO, top: DVec3::Y * 2.0, facing: DVec3::Z, width: 0.5 };
    world.add_ladder(floor, &good).unwrap();
    for bad in [
        LadderDesc { top: DVec3::ZERO, ..good },
        LadderDesc { facing: DVec3::Y, ..good },
        LadderDesc { facing: DVec3::ZERO, ..good },
        LadderDesc { top: DVec3::Y * 0.05, ..good },
        LadderDesc { width: 0.0, ..good },
        LadderDesc { width: f64::NAN, ..good },
        LadderDesc { top: DVec3::splat(f64::NAN), ..good },
    ] {
        assert!(matches!(world.add_ladder(floor, &bad), Err(PhysicsError::Invalid(_))), "{bad:?}");
    }
    assert!(matches!(world.add_ladder(BodyId(99), &good), Err(PhysicsError::NotFound)));
}

/// Someone climbs up a ladder on a static body made of boxes, from its foot, and `aside` from its middle. Its line goes up
/// from the origin on the +z side. Returns how it ends after `seconds`.
fn climb_up(
    solid: &[(DVec3, DVec3)],
    tilt: f64,
    top: f64,
    width: f64,
    aside: f64,
    extra: Option<BodyDesc>,
) -> CharacterState {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let mut wall = boxes(BodyKind::Static, Layer::World, solid);
    wall.pose.rotation = DQuat::from_rotation_x(tilt.to_radians());
    let wall = world.add_body(&wall).unwrap();
    let desc = LadderDesc { bottom: DVec3::ZERO, top: DVec3::Y * top, facing: DVec3::Z, width };
    world.add_ladder(wall, &desc).unwrap();
    if let Some(extra) = extra {
        world.add_body(&extra).unwrap();
    }
    let position = DVec3::new(aside, 0.0, 0.45);
    let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position };
    let who = world.add_character(&who).unwrap();
    world.set_character_input(who, CharacterInput { climb: Some(1.0), ..Default::default() }).unwrap();
    (0..ticks(8.0)).for_each(|_| world.step().unwrap());
    world.character(who).unwrap()
}

/// What counts is the floor in front of the climber, not in front of the middle of the ladder.
#[test]
fn getting_off_a_wide_ladder_at_its_side() {
    let v = DVec3::new;
    // A floor at the top on the right, and nothing on the left.
    let solid = [(v(-1.5, 0.0, -0.1), v(1.5, 3.9, 0.0)), (v(0.4, 3.9, -2.0), v(1.5, 4.0, 0.0))];
    let right = climb_up(&solid, 0.0, 4.0, 3.0, 1.0, None);
    assert!(right.grounded && (right.position.y - 4.0).abs() < 0.01, "{right:?}");
    let left = climb_up(&solid, 0.0, 4.0, 3.0, -1.0, None);
    assert!(left.ladder.is_some() && (left.position.y - 3.0).abs() < 0.01, "{left:?}");
}

/// Neither a steep spar nor a loose crate is a floor to get off on.
#[test]
fn a_ladder_past_things_that_are_no_floor() {
    let v = DVec3::new;
    let mast = [(v(-0.05, 0.0, -0.1), v(0.05, 3.9, 0.0))];
    let turned = DQuat::from_rotation_x(75f64.to_radians());
    let spar = Pose { position: v(0.0, 4.0, -0.25), rotation: turned };
    let spar = body(BodyKind::Static, Layer::World, cuboid(0.5, 0.05, 0.5), spar, 0.0);
    let hung = body(BodyKind::Kinematic, Layer::Prop, cuboid(0.4, 0.1, 0.2), at(0.0, 3.9, -0.35), 20.0);
    for extra in [spar, hung] {
        let end = climb_up(&mast, 0.0, 4.0, 0.4, 0.0, Some(extra));
        assert!(end.ladder.is_some() && end.position.y < 3.1, "{end:?}");
    }
}

/// Where the wall leans over the climber, their head needs the room and not their feet.
#[test]
fn a_ladder_that_leans_over_the_climber() {
    let v = DVec3::new;
    let solid = [(v(-1.0, 0.0, -0.3), v(1.0, 9.0, 0.0))];
    for tilt in [5.0, 10.0, 15.0] {
        let end = climb_up(&solid, tilt, 6.0, 0.6, 0.0, None);
        let highest = (6.0 * f64::to_radians(tilt).cos()) - 1.0;
        assert!(end.ladder.is_some() && (end.position.y - highest).abs() < 0.05, "{tilt} degrees: {end:?}");
    }
    // Nobody climbs what hangs over them this far.
    let end = climb_up(&solid, 25.0, 6.0, 0.6, 0.0, None);
    assert!(end.ladder.is_none() && end.grounded, "{end:?}");
}

/// The taller people are, the further out they hold on where a ladder leans over them.
#[test]
fn getting_up_on_a_ladder_that_leans_over_the_climber() {
    // Which way the climb goes on, and whether there is a wall behind them that leaves no room to stand.
    for (tilt, speed, wall) in [(0.0, 0.0, false), (5.0, 0.0, false), (10.0, 0.5, false), (18.0, 0.0, false)]
        .into_iter()
        .chain([(18.0, 0.5, false), (18.0, -0.3, false), (18.0, 0.5, true)])
    {
        let mut world = World::new();
        world.add_body(&floor()).unwrap();
        let v = DVec3::new;
        let mut solid = vec![(v(-1.0, 0.0, -0.3), v(1.0, 9.0, 0.0))];
        if wall {
            solid.push((v(-1.0, 1.0, 0.75), v(1.0, 9.0, 1.0)));
        }
        let mut leaning = boxes(BodyKind::Static, Layer::World, &solid);
        leaning.pose.rotation = DQuat::from_rotation_x(f64::to_radians(tilt));
        let leaning = world.add_body(&leaning).unwrap();
        let ladder = LadderDesc { bottom: DVec3::ZERO, top: DVec3::Y * 9.0, facing: DVec3::Z, width: 0.6 };
        world.add_ladder(leaning, &ladder).unwrap();
        let who = CharacterDesc { height: HEIGHT, radius: RADIUS, mass: 80.0, position: v(0.0, 0.0, 0.9) };
        let who = world.add_character(&who).unwrap();
        let mut go = |height, climb, seconds| {
            let input = CharacterInput { height, climb: Some(climb), ..Default::default() };
            world.set_character_input(who, input).unwrap();
            (0..ticks(seconds)).for_each(|_| world.step().unwrap());
            world.character(who).unwrap()
        };
        go(Some(0.8), 0.0, 0.5);
        let low = go(Some(0.8), 1.0, 4.0);
        assert!(low.ladder.is_some() && low.height < 0.9 && low.position.y > 2.0, "{tilt} degrees: {low:?}");
        let up = go(None, speed, 1.5);
        println!(
            "{tilt} degrees, {speed} m/s, wall {wall}: {:.2} m tall, {:.2} m higher",
            up.height,
            up.position.y - low.position.y
        );
        assert!(up.ladder.is_some(), "{tilt} degrees: {up:?}");
        assert!(if wall { up.height < 0.9 } else { up.height == HEIGHT }, "{tilt} degrees: {up:?}");
        assert!((up.position.y - low.position.y - 1.5 * speed).abs() < 0.4, "{tilt} degrees: {low:?}, then {up:?}");
    }
}

/// Anything goes: any ladder, any sea, a person who changes their mind all the time, and in every
/// third case loose crates that fall down the hatch or slide into them.
fn anything(case: u64) -> (bool, bool) {
    let mut dice = Dice::new(case);
    let plan = Plan {
        degrees: if dice.chance(0.2) { 90.0 } else { dice.between(50.0, 90.0) },
        rise: dice.between(2.0, 4.5),
        width: dice.between(0.3, 1.2),
        roll: dice.between(0.0, 22.0),
        time: dice.between(0.0, 70.0),
        room: dice.between(1.2, 2.0),
    };
    let feet = DVec3::new(dice.between(-0.8, 0.8), 0.0, dice.between(0.35, 1.5));
    let mut scene = Scene::new(&plan, feet);
    for _ in 0..if case.is_multiple_of(3) { 4 } else { 0 } {
        let place = DVec3::new(dice.between(-1.0, 1.0), plan.rise + dice.between(0.5, 6.0), dice.between(-2.5, 2.0));
        let half = dice.between(0.15, 0.4) as f32;
        let place = Pose { position: place, rotation: DQuat::from_rotation_y(dice.between(0.0, 3.0)) };
        let mut crate_ =
            body(BodyKind::Dynamic, Layer::Prop, cuboid(half, half, half), place, dice.between(10.0, 200.0));
        crate_.motion.linear = DVec3::new(dice.between(-3.0, 3.0), 0.0, dice.between(-3.0, 3.0));
        scene.world.add_body(&crate_).unwrap();
    }
    let (mut up, mut down) = (false, false);
    let mut input = CharacterInput::default();
    for tick in 0..ticks(20.0) {
        if dice.chance(0.01) {
            let speed = if up { dice.between(-2.0, 1.0) } else { dice.between(-0.5, 2.0) };
            input.climb = if dice.chance(0.8) { Some(if dice.chance(0.2) { 0.0 } else { speed }) } else { None };
            input.walk =
                DVec3::new(dice.between(-2.0, 2.0), 0.0, dice.between(-2.0, 2.0)) * f64::from(dice.chance(0.2));
            input.height = dice.chance(0.4).then(|| dice.between(0.5, 1.9));
        }
        input.jump = dice.chance(0.02);
        scene.input(input);
        let before = scene.state().height;
        let feet = scene.step();
        let state = scene.state();
        assert!(
            feet.y > -0.02 && feet.y < plan.rise + 1.2 + if case.is_multiple_of(3) { 1.6 } else { 0.0 },
            "case {case}, step {tick}: at {feet}"
        );
        // Stepping down is no speed to be thrown with.
        let least = if state.grounded { 0.0 } else { state.velocity.y };
        let speed = DVec3 { y: state.velocity.y.max(least), ..state.velocity }.length();
        assert!(speed < 13.0, "case {case}, step {tick}: {speed} m/s");
        if state.height > before {
            // More room than before for their feet, and none for the head.
            let short = depth(&scene.solid, feet, before, RADIUS);
            let deep = depth(&scene.solid, feet, state.height, RADIUS);
            let into = into_ceiling(&scene.solid, feet, state.height);
            // Someone in the air may bump their head in the same step. Jolt lets that in by a few mm.
            let bump = if state.grounded { 0.0 } else { 0.01 };
            assert!(into < bump, "case {case}, step {tick}: {into} m into the ceiling at {feet}");
            assert!(
                deep < short.max(0.0) + 0.015,
                "case {case}, step {tick}: stood up {deep} m into something at {feet}"
            );
        }
        up |= state.grounded && feet.y > plan.rise - 0.01;
        down |= up && state.grounded && feet.y < 0.01;
        // Nobody walks off the floors in this test.
        if feet.x.abs() > 3.5 || feet.z > 5.5 || feet.z < scene.top.z - 3.5 || feet.z < -5.5 {
            break;
        }
    }
    (up, down)
}

#[test]
fn random_climbs() {
    let done = many(150, anything);
    println!("150 random climbs: {} got to the top", done.iter().filter(|d| d.0).count());
}

#[test]
#[ignore = "takes a minute"]
fn many_random_climbs() {
    let done = many(4000, anything);
    let (up, down) = (done.iter().filter(|d| d.0).count(), done.iter().filter(|d| d.1).count());
    println!("4000 random climbs: {up} got to the top, {down} of them down again");
    assert!(up > 1000 && down > 200);
}

/// Whoever walks onto a ladder climbs it, and no longer walks.
#[test]
fn climbing_is_no_walk() {
    let mut scene = Scene::new(&Plan::default(), DVec3::new(0.0, 0.0, 1.6));
    scene.input(CharacterInput { walk: DVec3::NEG_Z * 1.4, ..Default::default() });
    (0..30).for_each(|_| {
        scene.step();
    });
    assert!(scene.state().stride.walking);
    scene.input(CharacterInput { walk: DVec3::NEG_Z * 1.4, climb: Some(0.8), ..Default::default() });
    scene.until(2.0, |s| s.ladder.is_some());
    let walked = scene.state().stride.distance;
    (0..60).for_each(|_| {
        scene.step();
    });
    let state = scene.state();
    assert!(state.ladder.is_some() && !state.stride.walking && state.stride.distance == walked, "{state:?}");
}
