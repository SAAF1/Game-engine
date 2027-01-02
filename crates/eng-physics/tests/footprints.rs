//! Where people put their feet, as pictures and the sound of footsteps see it: `docs/specs/PEOPLE.md`, step A1.
//!
//! Written before the code. Every number comes from that plan, from what [`Stride`] promises, or from geometry.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::sync::LazyLock;

/// The plan's five sizes of people, metres.
const SIZES: [f64; 5] = [1.20, 1.50, 1.65, 1.75, 1.95];
/// The size that the plan gives lengths for. Feet and the space between them grow along with people.
const USUAL: f64 = 1.75;
const SOLE: f64 = 0.26;
const APART: f64 = 0.18;
/// The plan: a foot may float or sink this much, metres.
const CLOSE: f64 = 0.01;
/// Ours, as the promise is only "beside him": a quarter of a sole before or behind him.
const BESIDE: f64 = SOLE / 4.0;

/// One person after one step of the world.
struct Moment {
    man: CharacterState,
    /// Where he is, in the space of the ground.
    place: DVec3,
    /// How far a heel, a toe or the middle of a standing foot is from solid ground, metres.
    gap: f64,
    /// How far a standing foot is from under him, level, metres.
    reach: f64,
}

/// Someone on one body, and everything that happened to him.
struct Scene {
    world: World,
    ground: BodyId,
    moves: Option<fn(f64) -> Pose>,
    who: CharacterId,
    height: f64,
    past: Vec<Moment>,
}

impl Scene {
    fn new(mut ground: BodyDesc, moves: Option<fn(f64) -> Pose>, height: f64, place: DVec3) -> Self {
        let mut world = World::new();
        ground.pose = moves.map_or(Pose::IDENTITY, |moves| moves(0.0));
        let position = ground.pose.point_to_world(place);
        let ground = world.add_body(&ground).unwrap();
        let who = world.add_character(&CharacterDesc { height, radius: 0.3, mass: 75.0, position }).unwrap();
        Self { world, ground, moves, who, height, past: Vec::new() }
    }

    fn flat(height: f64) -> Self {
        Self::new(flat(), None, height, DVec3::ZERO)
    }

    /// `walk` is along the ground's own axes.
    fn step(&mut self, walk: DVec3, jump: bool) -> &Moment {
        if let Some(moves) = self.moves {
            self.world.move_kinematic(self.ground, moves((self.past.len() + 1) as f64 * DT)).unwrap();
        }
        let walk = (self.world.body(self.ground).unwrap().pose.rotation * walk).with_y(0.0);
        self.world.set_character_input(self.who, CharacterInput { walk, jump, ..Default::default() }).unwrap();
        self.world.step().unwrap();
        let man = self.world.character(self.who).unwrap();
        let (mut gap, mut reach) = (0.0f64, 0.0f64);
        for foot in man.stride.feet.iter().filter(|foot| foot.next.is_none()) {
            gap = gap.max(self.gap(&foot.print));
            let on = self.world.body(foot.print.on).unwrap().pose;
            reach = reach.max((on.point_to_world(foot.print.place) - man.position).with_y(0.0).length());
        }
        let place = self.world.body(self.ground).unwrap().pose.point_to_local(man.position);
        self.past.push(Moment { man, place, gap, reach });
        self.past.last().unwrap()
    }

    fn walk(mut self, walk: DVec3, seconds: f64) -> Self {
        (0..ticks(seconds)).for_each(|_| _ = self.step(walk, false));
        self
    }

    /// Looks for ground along the print's own "up", from 10 cm above the sole to 10 cm below. In a riser that is 0 cm.
    fn gap(&self, print: &Footprint) -> f64 {
        let pose = self.world.body(print.on).unwrap().pose;
        let up = pose.rotation * (print.turn * DVec3::Y);
        // The last centimetre of heel and toe may hang over an edge: the plan's 1 cm.
        let end = SOLE * self.height / USUAL / 2.0 - CLOSE;
        let each = [0.0, -end, end].map(|z| {
            let point = pose.point_to_world(print.place + print.turn * (DVec3::Z * z));
            match self.world.cast_ray(point + up * 0.1, point - up * 0.1, &[]) {
                // 1 cm over half a sole is 4 degrees. 8 is a print that doesn't lie on this ground.
                Some(hit) if hit.normal.dot(up) > 8f64.to_radians().cos() => (hit.distance - 0.1).abs(),
                _ => f64::INFINITY,
            }
        });
        each.into_iter().fold(0.0, f64::max)
    }
}

fn flat() -> BodyDesc {
    boxes(BodyKind::Static, Layer::World, &[(v(-50.0, -1.0, -50.0), v(50.0, 0.0, 50.0))])
}

/// Twelve steps of 17 x 29 cm, the plan's stairs, towards -z from z = 0. `way` is 1 for up and -1 for down.
fn stairs(way: f64) -> BodyDesc {
    let slab = |from: f64, to: f64, top: f64| (v(-3.0, -4.0, from), v(3.0, top, to));
    let mut solid = vec![slab(0.0, 5.0, 0.0), slab(-15.0, -12.0 * 0.29, way * 12.0 * 0.17)];
    solid.extend((0..12).map(f64::from).map(|i| slab(-(i + 1.0) * 0.29, -i * 0.29, way * (i + 1.0) * 0.17)));
    boxes(BodyKind::Static, Layer::World, &solid)
}

/// Back and forth at up to 1.5 m/s, while it turns.
fn cart(t: f64) -> Pose {
    let position = v(3.0 * (1.0 - (0.5 * t).cos()), 1.0, 0.0);
    Pose { position, rotation: DQuat::from_rotation_y(0.3 * (0.4 * t).sin()) }
}

/// He stands, walks and stands again in every place of the plan. Made once, for all tests that look at it.
static EVERYWHERE: LazyLock<Vec<(String, f64, Vec<Moment>)>> = LazyLock::new(|| {
    let mut all = Vec::new();
    let mut add =
        |name: &str, scene: Scene| all.push((format!("{name}, {} m", scene.height), scene.height, scene.past));
    let there_and_still = |scene: Scene, way: DVec3, seconds: f64| {
        scene.walk(DVec3::ZERO, 1.0).walk(way * 1.2, seconds).walk(DVec3::ZERO, 2.0)
    };
    for height in SIZES {
        add("flat", there_and_still(Scene::flat(height), DVec3::NEG_Z, 5.0));
        for (name, way) in [("stairs up", 1.0), ("stairs down", -1.0)] {
            // All the way, and until he is in the middle of them.
            for seconds in [6.0, 3.0] {
                let scene = Scene::new(stairs(way), None, height, v(0.0, 0.0, 1.5));
                add(name, there_and_still(scene, DVec3::NEG_Z, seconds));
            }
        }
        for (name, way) in [("deck, along", DVec3::NEG_Z), ("deck, across", DVec3::X)] {
            let scene = Scene::new(test_hull(BodyKind::Kinematic), Some(rolling), height, v(-4.0, 0.0, 5.0));
            add(name, there_and_still(scene, way, 6.0));
        }
        let wagon = body(BodyKind::Kinematic, Layer::Hull, cuboid(2.0, 0.2, 5.0), Pose::IDENTITY, 1e4);
        add("cart", there_and_still(Scene::new(wagon, Some(cart), height, v(0.0, 0.2, 4.0)), DVec3::NEG_Z, 6.0));
        add("turning", turning(height));
        add("pushed", pushed(height));
    }
    all
});

/// Another way every half second, then round and round on a spot 30 cm wide: people have no other way to turn.
fn turning(height: f64) -> Scene {
    let mut scene = Scene::flat(height).walk(DVec3::ZERO, 1.0);
    let mut dice = Dice::new(7);
    for _ in 0..12 {
        let way = DQuat::from_rotation_y(dice.between(0.0, std::f64::consts::TAU)) * DVec3::X;
        scene = scene.walk(way * 1.2, 0.5);
    }
    for i in 0..ticks(6.0) {
        // 0.3 m/s at 2 radians a second is a circle of 15 cm radius.
        scene.step(DQuat::from_rotation_y(2.0 * f64::from(i) * DT) * DVec3::X * 0.3, false);
    }
    scene.walk(DVec3::ZERO, 2.0)
}

/// A wall comes from behind and shoves him along at 0.6 m/s. He isn't told to walk.
fn pushed(height: f64) -> Scene {
    let mut scene = Scene::flat(height);
    // It hangs half a metre up, over a foot that stays behind.
    let wall = |t: f64| at(0.0, 1.0, 1.0 - 0.6 * t);
    let desc = body(BodyKind::Kinematic, Layer::World, cuboid(2.0, 0.5, 0.1), wall(0.0), 1e4);
    let id = scene.world.add_body(&desc).unwrap();
    for i in 1..=ticks(5.0) {
        scene.world.move_kinematic(id, wall(f64::from(i) * DT)).unwrap();
        scene.step(DVec3::ZERO, false);
    }
    scene
}

/// A print down to the bit.
fn bits(print: &Footprint) -> (BodyId, [u64; 3], [u64; 4]) {
    (print.on, print.place.to_array().map(f64::to_bits), print.turn.to_array().map(f64::to_bits))
}

/// Each foot (0 is left) in each moment, with how it was one step before.
fn changes(past: &[Moment]) -> impl Iterator<Item = (usize, usize, Foot, Foot)> {
    past.windows(2).enumerate().flat_map(|(i, pair)| {
        let [before, now] = [0, 1].map(|k| pair[k].man.stride.feet.iter().copied());
        before.zip(now).enumerate().map(move |(foot, (a, b))| (i + 1, foot, a, b))
    })
}

/// Which foot came down at which moment.
fn landings(past: &[Moment]) -> Vec<(usize, usize)> {
    changes(past).filter(|(.., a, b)| a.next.is_some() && b.next.is_none()).map(|(i, foot, ..)| (i, foot)).collect()
}

/// Both feet stand beside him, left at his left: each as its own toes see it.
fn stands_beside(moment: &Moment, height: f64) -> bool {
    let feet = &moment.man.stride.feet;
    feet.len() == 2
        && feet.iter().zip([1.0, -1.0]).all(|(foot, side)| {
            // Seen from the left foot he is to the right, which is +x. "About" 0.18 m: a third more or less.
            let him = foot.print.turn.inverse() * (moment.place - foot.print.place);
            let half = APART * height / USUAL / 2.0;
            foot.next.is_none() && him.z.abs() < BESIDE && (him.x * side - half).abs() < half / 3.0
        })
}

#[test]
fn step_length_follows_the_plan() {
    // By hand: 0.68 x root of (speed / 1.2) x (height / 1.75) to the power 0.75, at 0.6, 1.2 and 1.8 m/s.
    let by_hand = [
        [0.3623, 0.5124, 0.6276],
        [0.4283, 0.6058, 0.7419],
        [0.4601, 0.6506, 0.7969],
        [0.4808, 0.68, 0.8328],
        [0.5215, 0.7375, 0.9032],
    ];
    for (height, lengths) in SIZES.into_iter().zip(by_hand) {
        for (speed, length) in [0.6, 1.2, 1.8].into_iter().zip(lengths) {
            let got = step_length(speed, height);
            // The plan allows 5 % for a walk. The formula itself only has the plan's two digits to round.
            assert!((got / length - 1.0).abs() < 0.01, "{height} m at {speed} m/s: {got}, not {length}");
        }
    }
}

#[test]
fn a_steady_walk_has_steady_steps() {
    for height in SIZES {
        for (speed, root) in [(0.6, 0.5f64), (1.2, 1.0), (1.8, 1.5)] {
            let length = 0.68 * root.sqrt() * (height / USUAL).powf(0.75);
            let past = Scene::flat(height).walk(DVec3::NEG_Z * speed, 15.0).past;
            // The first ones are for getting into it.
            let all: Vec<_> = landings(&past).into_iter().skip(4).collect();
            let name = format!("{height} m at {speed} m/s");
            assert!(all.len() > 8, "{name}: only {} steps", all.len());
            let print = |(i, foot): (usize, usize)| past[i].man.stride.feet[foot].print;
            for pair in all.windows(2) {
                let (a, b) = (print(pair[0]), print(pair[1]));
                assert!(pair[0].1 != pair[1].1, "{name}: the same foot twice");
                let long = a.place.z - b.place.z;
                assert!((long / length - 1.0).abs() < 0.05, "{name}: a step of {long:.3} m, not {length:.3}");
                // He walks towards -z, so right is +x. "About" 0.18 m: 10 %.
                let aside = (b.place.x - a.place.x) * if pair[1].1 == 1 { 1.0 } else { -1.0 };
                assert!((aside / (APART * height / USUAL) - 1.0).abs() < 0.1, "{name}: {aside:.3} m apart");
                // Feet point where he walks. People turn their toes out by less than 10 degrees.
                let toes = b.turn * DVec3::NEG_Z;
                assert!(toes.dot(DVec3::NEG_Z) > 10f64.to_radians().cos(), "{name}: toes to {toes}");
            }
            // One footfall is counted for each foot that comes down, in the same moment.
            for i in all[0].0..past.len() {
                let count = |i: usize| past[i].man.stride.footfalls();
                let down = all.iter().filter(|landing| landing.0 == i).count() as u64;
                assert!(i == all[0].0 || count(i) - count(i - 1) == down, "{name}: counted wrong at {i}");
            }
            // How much of the time a foot stands, and how much of that is over when the man is above it.
            let (mut share, mut middle) = (0.0, 0.0);
            for three in all.windows(3) {
                let ((down, foot), (again, _)) = (three[0], three[2]);
                let lift = (down..again).find(|i| past[*i].man.stride.feet[foot].next.is_some()).unwrap();
                let over = (down..again).find(|i| past[*i].place.z <= print(three[0]).place.z).unwrap();
                share += (lift - down) as f64 / (again - down) as f64 / (all.len() - 2) as f64;
                middle += (over - down) as f64 / (lift - down) as f64 / (all.len() - 2) as f64;
            }
            println!("{name}: a foot stands {share:.3} of the time, he is over it at {middle:.3}");
            assert!((share - 0.62).abs() < 0.05 && (middle - 0.5).abs() < 0.05, "{name}: {share} {middle}");
        }
    }
}

#[test]
fn a_standing_foot_never_changes_and_one_always_stands() {
    for (name, _, past) in EVERYWHERE.iter() {
        for (i, _, a, b) in changes(past) {
            // Until it comes down somewhere else, it keeps the print where it stood last.
            let kept = a.next.is_some() && b.next.is_none() || bits(&a.print) == bits(&b.print);
            assert!(kept, "{name}, step {i}: {a:?} became {b:?}");
        }
        // The plan's 62 % is more than half, so a walk has no moment without a foot on the ground.
        let flies = |m: &Moment| !m.man.stride.feet.is_empty() && m.man.stride.feet.iter().all(|f| f.next.is_some());
        assert!(!past.iter().any(flies), "{name}: both feet in the air");
    }
}

#[test]
fn a_foot_comes_down_where_it_said() {
    for (name, _, past) in EVERYWHERE.iter() {
        assert!(landings(past).len() >= 2, "{name}: hardly a step");
        for (i, _, a, b) in changes(past) {
            let Some(coming) = a.next else { continue };
            // It may still change, but not in the last 30 % of the way, and it never goes back.
            let same = bits(&b.next.map_or(b.print, |next| next.print)) == bits(&coming.print);
            let fine =
                b.next.is_some_and(|next| (coming.done..=1.0).contains(&next.done) && (same || coming.done < 0.7));
            assert!(fine || b.next.is_none() && same, "{name}, step {i}: {coming:?} became {b:?}");
        }
    }
}

#[test]
fn heel_and_toe_lie_on_the_ground_and_nobody_stretches_too_far() {
    for (name, height, past) in EVERYWHERE.iter() {
        for (i, moment) in past.iter().enumerate().skip(ticks(0.5) as usize) {
            let Moment { man, gap, reach, .. } = moment;
            assert_eq!(man.stride.feet.len(), 2, "{name}, step {i}: {man:?}");
            assert!(*gap < CLOSE, "{name}, step {i}: {gap} m off, {:?}", man.stride.feet);
            assert!(*reach <= 0.6 * height, "{name}, step {i}: {reach} m from under him");
        }
        // He went or was shoved more than that, or round and round, so feet that never step can't pass.
        let far = past[0].place.distance(past.last().unwrap().place);
        assert!(name.starts_with("turning") || far > 0.6 * height, "{name}: only {far} m");
    }
}

#[test]
fn stopping_puts_both_feet_beside_him_and_then_nothing_changes() {
    for height in SIZES {
        for speed in [0.6, 1.2, 1.8] {
            // Two steps take 1.1 s or so: the order comes at ten different moments of them.
            for late in 0..10 {
                let walked = Scene::flat(height).walk(DVec3::NEG_Z * speed, 3.0 + 0.11 * f64::from(late));
                let past = walked.walk(DVec3::ZERO, 4.0).past;
                let after = &past[past.len() - ticks(2.5) as usize..];
                let feet = &after[0].man.stride.feet;
                let name = format!("{height} m at {speed} m/s, {late}");
                assert!(stands_beside(&after[0], height), "{name}: at {} with {feet:?}", after[0].place);
                let still = |moment: &Moment| moment.man.stride == after[0].man.stride;
                assert!(after.iter().all(still) && after.last().unwrap().man.resting, "{name}: no rest");
            }
        }
    }
}

#[test]
fn starting_and_turning_about_take_ordinary_steps() {
    for height in SIZES {
        let scene = Scene::flat(height).walk(DVec3::ZERO, 2.0);
        assert!(stands_beside(scene.past.last().unwrap(), height), "{:?}", scene.past.last().unwrap().man);
        let start = scene.past.len();
        let past = scene.walk(DVec3::NEG_Z * 1.2, 3.0).walk(DVec3::Z * 1.2, 3.0).past;
        let about = start + ticks(3.0) as usize;
        let all: Vec<_> = landings(&past).into_iter().filter(|(i, _)| *i >= start).collect();
        // The first foot is down before a steady walk would have taken two steps, and the other one is next.
        let two = ticks(2.0 * step_length(1.2, height) / 1.2) as usize;
        assert!(all[0].0 <= start + two && all[0].1 != all[1].1, "{height} m: {all:?} from {start}");
        for pair in all.windows(2).filter(|pair| pair[1].0 < about) {
            let [a, b] = [pair[0], pair[1]].map(|(i, foot)| past[i].man.stride.feet[foot].print.place.z);
            assert!(b < a, "{height} m: a step back from {a} to {b}");
        }
        for foot in &past.last().unwrap().man.stride.feet {
            let toes = foot.print.turn * DVec3::NEG_Z;
            assert!(toes.z > 10f64.to_radians().cos(), "{height} m: turned about, toes to {toes}");
        }
    }
}

#[test]
fn no_feet_in_the_air() {
    // He falls a metre at first, and jumps later on, standing and walking.
    for speed in [0.0, 1.2] {
        let mut scene = Scene::new(flat(), None, USUAL, DVec3::Y);
        let mut air = 0;
        for i in 0..ticks(5.0) {
            let man = &scene.step(DVec3::NEG_Z * speed, i == ticks(3.0)).man;
            air += u32::from(!man.grounded);
            assert_eq!(man.stride.feet.len(), if man.grounded { 2 } else { 0 }, "step {i}: {man:?}");
        }
        // Falling a metre takes 0.45 s, a jump at 3 m/s 0.6 s.
        assert!(air > ticks(0.9), "only {air} steps in the air");
    }
}

#[test]
fn the_same_bits_twice_and_after_loading_in_mid_step() {
    let start = || Scene::new(test_hull(BodyKind::Kinematic), Some(rolling), USUAL, v(-3.0, 0.0, 5.0));
    let way = |i: u32| [DVec3::NEG_Z, DVec3::X, DVec3::ZERO, DVec3::Z][(i / 100 % 4) as usize] * 1.2;
    // `{:?}` writes every bit of a number.
    let go = |scene: &mut Scene, steps: std::ops::Range<u32>| -> Vec<String> {
        steps.map(|i| format!("{:?}", scene.step(way(i), false).man)).collect()
    };
    let (mut first, mut again) = (start(), start());
    let all = go(&mut first, 0..600);
    assert!(all == go(&mut again, 0..600), "two runs differ");
    // Early and late on its way, left and right.
    for foot in [0, 1] {
        for part in [0.0..0.3, 0.3..0.7, 0.7..1.0] {
            let there = |m: &Moment| {
                m.man.stride.feet.get(foot).and_then(|foot| foot.next).is_some_and(|next| part.contains(&next.done))
            };
            let at = 60 + first.past[60..].iter().position(there).expect("no such moment") as u32 + 1;
            let mut scene = start();
            go(&mut scene, 0..at);
            let text = scene.world.save().unwrap();
            scene.world = World::load(&text, &|_| None).unwrap().world;
            assert!(scene.world.save().unwrap() == text, "another file after loading, step {at}");
            assert!(go(&mut scene, at..600) == all[at as usize..], "it goes on differently after step {at}");
        }
    }
}

#[test]
fn a_thousand_people_who_stand_all_rest() {
    let mut world = World::new();
    world.add_body(&floor()).unwrap();
    let place = |i: i32| v(f64::from(i % 40) * 1.5 - 30.0, 0.0, f64::from(i / 40) * 1.5 - 18.0);
    let desc = |i| CharacterDesc { height: SIZES[i as usize % 5], radius: 0.3, mass: 75.0, position: place(i) };
    let people: Vec<_> = (0..1000).map(|i| world.add_character(&desc(i)).unwrap()).collect();
    // `resting` is what makes them cheap. They rest after half a second as before, so a second is plenty.
    run(&mut world, ticks(1.0));
    let look = |world: &World| people.iter().map(|id| world.character(*id).unwrap()).collect::<Vec<_>>();
    let before = look(&world);
    let time = std::time::Instant::now();
    for _ in 0..ticks(1.0) {
        world.step().unwrap();
        assert!(look(&world).iter().all(|man| man.resting), "someone woke up");
    }
    println!("1,000 people who rest: {:.1?} a step, with looking at them", time.elapsed() / ticks(1.0));
    let same = before.iter().zip(look(&world)).all(|(a, b)| a.stride == b.stride && b.stride.feet.len() == 2);
    assert!(same, "feet of people at rest changed");
}

// The rest was written after the code, for faults that none of the tests above noticed.

/// A slab 10 m square whose top is at 0, turned about its own middle.
fn slab(x: f64, z: f64, turned: f64) -> BodyDesc {
    let pose = Pose { position: v(x, -0.5, z), rotation: DQuat::from_rotation_y(turned) };
    body(BodyKind::Kinematic, Layer::World, cuboid(5.0, 0.5, 5.0), pose, 1e4)
}

/// Someone at the origin, on the first of these slabs, and where his soles are in the world.
fn on_slabs(slabs: &[BodyDesc]) -> (World, Vec<BodyId>, CharacterId) {
    let mut world = World::new();
    let ids = slabs.iter().map(|slab| world.add_body(slab).unwrap()).collect();
    let desc = CharacterDesc { height: USUAL, radius: 0.3, mass: 75.0, position: DVec3::ZERO };
    let who = world.add_character(&desc).unwrap();
    (world, ids, who)
}

fn told(world: &mut World, who: CharacterId, walk: DVec3) -> CharacterState {
    world.set_character_input(who, CharacterInput { walk, ..Default::default() }).unwrap();
    world.step().unwrap();
    world.character(who).unwrap()
}

#[test]
fn an_even_footfall_is_the_left_foot() {
    let past = Scene::flat(USUAL).walk(DVec3::NEG_Z * 1.2, 10.0).past;
    let all = landings(&past);
    assert!(all.len() > 10, "{all:?}");
    for (i, foot) in all {
        assert_eq!(past[i].man.stride.footfalls() % 2, foot as u64, "step {i}");
    }
}

#[test]
fn nobody_keeps_a_foot_on_what_is_gone() {
    // The seam is 5 cm beside him, so one foot is on the other slab: the right one, then the left one.
    for (foot, side) in [(1, 1.0), (0, -1.0)] {
        for together in [false, true] {
            let (mut world, slabs, who) = on_slabs(&[slab(-4.95 * side, 0.0, 0.0), slab(5.05 * side, 0.0, 0.0)]);
            run(&mut world, ticks(2.0));
            let before = world.character(who).unwrap();
            assert!(before.resting && before.stride.feet[foot].print.on == slabs[1], "{before:?}");
            if together {
                world.remove_bodies(&slabs[1..]).unwrap();
            } else {
                world.remove_body(slabs[1]).unwrap();
            }
            // At once, as nothing is there to draw the foot on.
            world.step().unwrap();
            let after = world.character(who).unwrap();
            let on = |man: &CharacterState| man.stride.feet.iter().all(|f| f.next.is_none() && f.print.on == slabs[0]);
            assert!(on(&after), "{after:?}");
            run(&mut world, ticks(1.0));
            let end = world.character(who).unwrap();
            assert!(on(&end) && end.resting && end.position == before.position, "{end:?}");
        }
    }
}

#[test]
fn no_foot_goes_off_without_its_owner() {
    for (foot, side) in [(1, 1.0), (0, -1.0)] {
        let (mut world, slabs, who) = on_slabs(&[slab(-4.95 * side, 0.0, 0.0), slab(5.05 * side, 0.0, 0.0)]);
        run(&mut world, ticks(2.0));
        assert_eq!(world.character(who).unwrap().stride.feet[foot].print.on, slabs[1]);
        for i in 1..=ticks(1.0) {
            // The other slab is pulled away at 9 m/s.
            let mut pose = slab(5.05 * side, 0.0, 0.0).pose;
            pose.position.x += side * 9.0 * f64::from(i) * DT;
            world.move_kinematic(slabs[1], pose).unwrap();
            let man = told(&mut world, who, DVec3::ZERO);
            for foot in man.stride.feet.iter().filter(|foot| foot.next.is_none()) {
                let place = world.body(foot.print.on).unwrap().pose.point_to_world(foot.print.place);
                let reach = (place - man.position).with_y(0.0).length();
                assert!(reach <= 0.6 * USUAL, "step {i}: a foot {reach} m away");
            }
        }
    }
}

#[test]
fn ground_that_faces_another_way_changes_no_step() {
    // The second slab is the same to walk on, but its own axes are turned.
    for turned in [90f64, 180.0, -90.0] {
        let slabs = [slab(0.0, 3.0, 0.0), slab(0.0, -7.0, turned.to_radians())];
        // Walking, then shoved from behind, when nothing but his memory says where he faces.
        for shoved in [false, true] {
            let (mut world, slabs, who) = on_slabs(&slabs);
            let wall = |t: f64| at(0.0, 1.0, 1.0 - 0.6 * t);
            let desc = body(BodyKind::Kinematic, Layer::World, cuboid(2.0, 0.5, 0.1), wall(0.0), 1e4);
            let wall_id = shoved.then(|| world.add_body(&desc).unwrap());
            let (mut last, mut crossed) = ([None; 2], false);
            for i in 1..=ticks(6.0) {
                if let Some(id) = wall_id {
                    world.move_kinematic(id, wall(f64::from(i) * DT)).unwrap();
                }
                let walks = !shoved || i < ticks(0.5);
                let man = told(&mut world, who, if walks { DVec3::NEG_Z * 1.2 } else { DVec3::ZERO });
                crossed |= man.ground == Some(slabs[1]);
                for (foot, last) in man.stride.feet.iter().zip(&mut last) {
                    let print = foot.next.map_or(foot.print, |next| next.print);
                    let on = world.body(print.on).unwrap().pose;
                    let toes = on.rotation * print.turn * DVec3::NEG_Z;
                    let name = format!("{turned} degrees, shoved: {shoved}, step {i}");
                    assert!(toes.z < -0.99, "{name}: toes to {toes}");
                    // Once he is under way, an aim doesn't jump while the foot is in the air.
                    let aim = foot.next.map(|_| on.point_to_world(print.place));
                    if let (Some(before), Some(now), true) = (*last, aim, i > ticks(1.5)) {
                        let jump = now.distance(before);
                        assert!(jump < 0.05, "{name}: the aim jumped {jump} m");
                    }
                    *last = aim;
                }
            }
            assert!(crossed, "{turned} degrees, shoved: {shoved}: he never got there");
        }
    }
}
