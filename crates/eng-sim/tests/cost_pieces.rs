//! What a thing of 20,000 pieces costs, whole and when it is cut: part b of `docs/specs/BREAKING.md`. Written before
//! the code. In a file of its own and in one test, so that nothing else of this crate runs beside it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

/// A block of 100 by 20 by 10 pieces, half a metre from each to the next. The last of them are its top.
const ACROSS: usize = 100;
const DEEP: usize = 10;
const LAYER: usize = ACROSS * DEEP;
const PIECES: usize = LAYER * 20;
const TOP: usize = PIECES - LAYER;

/// Milliseconds.
const CUT: f64 = 4.0;
const NOISE: f64 = 0.05;
const TRIES: usize = 40;
const KINDS: [BodyKind; 2] = [BodyKind::Static, BodyKind::Dynamic];
/// High enough that what is loose meets nothing while it is measured.
const HIGH: DVec3 = DVec3::new(0.0, 500.0, 0.0);

/// No two are alike: boxes, and every third is a hull that gets narrower upwards.
fn pieces() -> Vec<(Pose, Shape)> {
    let piece = |i: usize| {
        let place = DVec3::new((i % ACROSS) as f64, (i / LAYER) as f64, (i % LAYER / ACROSS) as f64) * 0.5;
        let half = Vec3::new(0.2 + i as f32 * 2e-6, 0.24 - i as f32 * 1e-6, 0.2 + (i % 97) as f32 * 4e-4);
        let corner = |n: usize| {
            let side = |bit: usize| if n & bit == 0 { -1.0 } else { 1.0 };
            let narrow = if n & 2 == 0 { 1.0 } else { 0.8 };
            half * Vec3::new(side(1) * narrow, side(2), side(4) * narrow)
        };
        let hull = || Shape::Hull { points: (0..8).map(corner).collect() };
        (Pose { position: place, ..Pose::IDENTITY }, if i.is_multiple_of(3) { hull() } else { Shape::Box { half } })
    };
    (0..PIECES).map(piece).collect()
}

/// Writes them as a list in which each is held by its neighbours, and the lowest by the ground.
fn write_list(list: &str) {
    let vec = |v: Vec3| format!("({}, {}, {})", v.x, v.y, v.z);
    let mut text = String::from("(pieces: [\n");
    let all = pieces();
    for (i, (pose, shape)) in all.iter().enumerate() {
        let shape = match shape {
            Shape::Box { half } => format!("Box(half: {})", vec(*half)),
            Shape::Hull { points } => {
                let points: Vec<_> = points.iter().map(|point| vec(*point)).collect();
                format!("Hull(points: [{}])", points.join(", "))
            }
            other => unreachable!("{other:?}"),
        };
        let place = vec(pose.position.as_vec3());
        let solid = format!("((position: {place}, rotation: (0, 0, 0, 1)), {shape})");
        writeln!(text, "(name: \"p/{i}\", of: \"oak\", solid: [{solid}]),").unwrap();
    }
    text += "], fastenings: [\n";
    for (i, (pose, _)) in all.iter().enumerate() {
        let to = [
            (Vec3::NEG_X, (i % ACROSS > 0).then(|| i - 1)),
            (Vec3::NEG_Z, (i % LAYER >= ACROSS).then(|| i - ACROSS)),
            (Vec3::NEG_Y, i.checked_sub(LAYER)),
        ];
        for (way, other) in to {
            let b = match other {
                Some(other) => format!("p/{other}"),
                None if way == Vec3::NEG_Y => "ground".into(),
                None => continue,
            };
            let (at, way) = (vec(pose.position.as_vec3() + way * 0.25), vec(way));
            let bears = "area: 0.16, pull: 2000, slide: 3000";
            writeln!(text, "(a: \"p/{i}\", b: {b:?}, by: \"nail\", at: {at}, toward: {way}, {bears}),").unwrap();
        }
    }
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, text + "])").unwrap();
}

fn millis(job: impl FnOnce()) -> f64 {
    let start = Instant::now();
    job();
    start.elapsed().as_secs_f64() * 1000.0
}

fn body(kind: BodyKind, layer: Layer, shape: Shape, position: DVec3, mass: f64) -> BodyDesc {
    let pose = Pose { position, ..Pose::IDENTITY };
    let (motion, center_of_mass, continuous) = (Motion::default(), None, false);
    let (friction, restitution) = (0.8, 0.0);
    BodyDesc { kind, layer, shape, pose, motion, mass, center_of_mass, friction, restitution, continuous }
}

/// The big thing with 20 crates on it, which never fall asleep. One that is loose hangs on a force.
struct Loaded {
    world: World,
    big: BodyId,
    crates: Vec<BodyId>,
    lift: f64,
}

impl Loaded {
    fn new(kind: BodyKind, shape: Shape) -> Self {
        let mut world = World::new();
        let mass = PIECES as f64 * 50.0;
        let big = world.add_body(&body(kind, Layer::Hull, shape, HIGH, mass)).unwrap();
        let top = HIGH + DVec3::Y * (19.0 * 0.5 + 0.24 + 0.41);
        let crates = (0..20).map(|i| {
            let place = top + DVec3::new(f64::from(i) * 2.4 + 1.0, 0.0, 2.25);
            world.add_body(&body(BodyKind::Dynamic, Layer::Prop, Shape::Box { half: Vec3::splat(0.4) }, place, 20.0))
        });
        let crates = crates.collect::<Result<_, _>>().unwrap();
        let lift = if kind == BodyKind::Dynamic { (mass + 20.0 * 20.0) * GRAVITY } else { 0.0 };
        let mut loaded = Self { world, big, crates, lift };
        for _ in 0..60 {
            loaded.step();
        }
        loaded
    }

    fn step(&mut self) -> f64 {
        for id in &self.crates {
            let mut motion = self.world.body(*id).unwrap().motion;
            motion.linear.x = if motion.linear.x > 0.0 { -0.02 } else { 0.02 };
            self.world.set_motion(*id, motion).unwrap();
        }
        if self.lift > 0.0 {
            let point = self.world.body(self.big).unwrap().center_of_mass;
            self.world.add_force(self.big, ForceAt { force: DVec3::Y * self.lift, point }).unwrap();
        }
        millis(|| self.world.step().unwrap())
    }
}

/// A step with it untouched, in numbered parts and as the flat list of before.
fn untouched(kind: BodyKind, parts: &Parts) -> (f64, f64) {
    let mut numbered = Loaded::new(kind, Shape::Parts(parts.clone()));
    let mut flat = Loaded::new(kind, Shape::Compound { parts: parts.all().to_vec() });
    let (mut with, mut before) = (f64::MAX, f64::MAX);
    for _ in 0..TRIES * 5 {
        with = with.min(numbered.step());
        before = before.min(flat.step());
    }
    for loaded in [&numbered, &flat] {
        let touching = loaded.world.contacts().iter().filter(|c| [c.a, c.b].contains(&loaded.big)).count();
        assert!(touching >= 10, "only {touching} of 20 crates lie on the {kind:?} body");
    }
    (with, before)
}

/// `change_body` alone, each time with one more piece gone, from all over the body.
fn cut_in_physics(kind: BodyKind, parts: &Parts) -> f64 {
    let mut world = World::new();
    let desc = body(kind, Layer::Hull, Shape::Parts(parts.clone()), HIGH, PIECES as f64 * 50.0);
    let id = world.add_body(&desc).unwrap();
    world.step().unwrap();
    let (mut left, mut best) = (parts.clone(), f64::MAX);
    for i in 0..TRIES {
        left = left.without(&[(i * 487 + 11) as u32]);
        assert_eq!(left.len(), PIECES - i - 1);
        let new = NewShape { shape: Shape::Parts(left.clone()), mass: left.len() as f64 * 50.0, center_of_mass: None };
        best = best.min(millis(|| drop(world.change_body(id, &new, &[]).unwrap())));
        world.step().unwrap();
    }
    best
}

/// How much longer a step takes in which one piece of the top is knocked out than the one before it.
fn cut_in_sim(kind: BodyKind, list: &str) -> f64 {
    let mut sim = sim(&format!("{list}-{kind:?}"), |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials").into());
        let mut object = Object { name: "it".into(), pieces: Some(list.into()), ..scene.objects[1].clone() };
        (object.body.kind, object.body.shape, object.body.mass) = (kind, Shape::FromModel, 0.0);
        object.body.pose.position = HIGH;
        scene.objects.push(object);
    });
    steps(&mut sim, 10);
    let mut best = f64::MAX;
    for i in 0..TRIES {
        let plain = (0..3).map(|_| millis(|| sim.step().unwrap())).fold(f64::MAX, f64::min);
        let (at, pieces) = (sim.time(), vec![format!("p/{}", TOP + i * 23 + 5)]);
        sim.order(Event::LetGo { at, object: "it".into(), pieces, between: vec![] }).unwrap();
        let cut = millis(|| sim.step().unwrap());
        assert_eq!(sim.answers(), [Answer::Done]);
        assert_eq!(names(&sim).len(), 4 + i + 1, "one came loose, in the same step");
        best = best.min(cut - plain);
    }
    best
}

#[test]
fn twenty_thousand_pieces_stay_cheap() {
    let parts = Parts::new(pieces()).unwrap();
    let list = "cost-pieces";
    write_list(list);
    let mut costs = Vec::new();
    for kind in KINDS {
        let (with, before) = untouched(kind, &parts);
        costs.push((
            format!("a step on an untouched {kind:?} body, {before:.3} ms as a flat list"),
            with,
            before * 1.15 + NOISE,
        ));
        costs.push((format!("one piece out of a {kind:?} body, in physics"), cut_in_physics(kind, &parts), CUT));
        costs.push((format!("one piece out of a {kind:?} body, added to the step"), cut_in_sim(kind, list), CUT));
    }
    costs.iter().for_each(|(what, took, most)| println!("{what}: {took:.3} ms of {most:.3}"));
    for (what, took, most) in costs {
        assert!(took < most, "{what}: {took:.3} ms, {most:.3} allowed");
    }
}
