//! Things made of pieces, and what comes loose when something lets go: part b of `docs/specs/BREAKING.md`. Written
//! before the code.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
/// Of a stone of a wall, which is a cube, metres.
const HALF: f64 = 0.25;
/// Where most things here stand, away from the crates of the field.
const PLACE: DVec3 = DVec3::new(0.0, 0.0, 10.0);
/// Which of the scenario's objects `it` is.
const IT: usize = 3;

struct Wall {
    /// What it is called, what it is made of, and its middle.
    stones: Vec<(String, &'static str, DVec3)>,
    /// `None` is the ground.
    holds: Vec<(usize, Option<usize>)>,
}

/// Each stone, such as `s/3/0` for the fourth of the lowest row, is held by those beside, above and below it.
fn wall(columns: usize, rows: usize) -> Wall {
    let (mut stones, mut holds) = (vec![], vec![]);
    for i in 0..columns * rows {
        let (row, column) = (i / columns, i % columns);
        let middle = DVec3::new(column as f64 * 0.5, row as f64 * 0.5 + HALF, 0.0);
        stones.push((format!("s/{column}/{row}"), "stone", middle));
        holds.push((i, i.checked_sub(columns)));
        holds.extend((column > 0).then(|| (i, Some(i - 1))));
    }
    Wall { stones, holds }
}

fn list_path(list: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"))
}

fn write_list(list: &str, Wall { stones, holds }: &Wall) {
    let mut text = String::from("(pieces: [\n");
    for (name, of, DVec3 { x, y, z }) in stones {
        let pose = format!("(position: ({x}, {y}, {z}), rotation: (0, 0, 0, 1))");
        let solid = format!("({pose}, Box(half: ({HALF}, {HALF}, {HALF})))");
        writeln!(text, "(name: {name:?}, of: {of:?}, solid: [{solid}]),").unwrap();
    }
    text += "], fastenings: [\n";
    for (i, (a, b)) in holds.iter().enumerate() {
        let (name, _, from) = &stones[*a];
        let below = *from - DVec3::Y * 2.0 * HALF;
        let (other, to) = b.map_or(("ground", below), |b| (stones[b].0.as_str(), stones[b].2));
        let (at, toward) = ((*from + to) / 2.0, (to - *from).normalize());
        // Each a hair aside, so that two stones can be held twice.
        let at = format!("({}, {}, {})", at.x + i as f64 * 1e-7, at.y, at.z);
        let toward = format!("({}, {}, {})", toward.x, toward.y, toward.z);
        let bears = "area: 0.25, pull: 25000, slide: 50000";
        writeln!(text, "(a: {name:?}, b: {other:?}, by: \"lime\", at: {at}, toward: {toward}, {bears}),").unwrap();
    }
    std::fs::write(list_path(list), text + "])").unwrap();
}

/// Adds something made of the pieces of this list.
fn put(scene: &mut Scenario, name: &str, kind: BodyKind, position: DVec3, list: &str) {
    scene.characters.clear();
    scene.duration = 1e4;
    scene.materials = Some(MATERIALS.into());
    let mut object = Object { name: name.into(), pieces: Some(list.into()), ..scene.objects[1].clone() };
    (object.body.kind, object.body.shape, object.body.mass) = (kind, Shape::FromModel, 0.0);
    object.body.pose.position = position;
    scene.objects.push(object);
}

/// A field with `it`, made of these stones. Each test has a name of its own.
fn built(test: &str, kind: BodyKind, position: DVec3, wall: &Wall) -> (Sim, PathBuf) {
    let list = format!("pieces-{test}");
    write_list(&list, wall);
    sim_at(&list, |scene| put(scene, "it", kind, position, &list))
}

fn bench(test: &str, kind: BodyKind) -> Sim {
    let list = format!("pieces-{test}");
    std::fs::copy(scenario("bench.pieces.ron"), list_path(&list)).unwrap();
    sim(&list, |scene| put(scene, "it", kind, PLACE, &list))
}

fn let_go(sim: &Sim, whom: impl Into<Whom>, pieces: &[&str], between: &[(&str, &str)]) -> Event {
    let pieces = pieces.iter().map(|piece| piece.to_string()).collect();
    let between = between.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    Event::LetGo { at: sim.time(), object: whom.into(), pieces, between }
}

fn ask(sim: &mut Sim, event: impl Fn(&Sim) -> Event) -> Answer {
    let event = event(sim);
    order(sim, vec![event]).remove(0)
}

/// What came in the last step.
fn came(sim: &Sim) -> Vec<Arc<Born>> {
    let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
    let born = changes.into_iter().filter_map(|change| if let Change::Came(born) = change { Some(born) } else { None });
    born.cloned().collect()
}

/// Lets go of `it`, and gives what came loose.
fn cut(sim: &mut Sim, pieces: &[&str], between: &[(&str, &str)]) -> Vec<Arc<Born>> {
    assert_eq!(ask(sim, |sim| let_go(sim, "it", pieces, between)), Answer::Done, "{pieces:?} {between:?}");
    came(sim)
}

fn object(born: &Born) -> &Object {
    if let Thing::Object(object) = &born.what { object } else { panic!("{born:?}") }
}

/// How a thing is made now.
fn now(sim: &Sim, name: &str) -> Object {
    let born = sim.frame().there().iter().find(|born| born.text() == name);
    let made = || sim.scenario().objects.iter().find(|object| object.name == name).unwrap().clone();
    born.map_or_else(made, |born| object(born).clone())
}

fn parts(object: &Object) -> &Parts {
    if let Shape::Parts(parts) = &object.body.shape { parts } else { panic!("`{}` has no parts", object.name) }
}

/// The names of the pieces in something, found by where its parts are. All solids of a piece have to be in it.
fn inside(object: &Object) -> Vec<String> {
    let list = eng_assets::PieceList::load(&list_path(object.pieces.as_ref().unwrap())).unwrap();
    let parts = parts(object);
    let places: Vec<_> = parts.numbers().map(|n| parts.all()[n as usize].0.position).collect();
    let there = |at: DVec3| places.iter().any(|place| place.distance(at) < 1e-6);
    let pieces = list.pieces.iter().filter(|piece| piece.solid.iter().any(|(pose, _)| there(pose.position)));
    let (names, solids): (Vec<_>, Vec<_>) = pieces.map(|piece| (piece.name.clone(), piece.solid.len())).unzip();
    assert_eq!(solids.iter().sum::<usize>(), parts.len(), "a part of a piece is missing in `{}`", object.name);
    names
}

fn state(sim: &Sim, name: &str) -> BodyState {
    let place = sim.frame().objects.iter().position(|object| object.name == name).unwrap();
    sim.physics().body(sim.bodies()[place]).unwrap()
}

/// kg/m3, from the file of the material.
fn density(of: &str) -> f64 {
    let text = std::fs::read_to_string(format!("{MATERIALS}/{of}.material.ron")).unwrap();
    text.split("density:").nth(1).unwrap().split(',').next().unwrap().trim().parse().unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a / b - 1.0).abs() < 1e-4
}

fn named(piece: u32, stretch: u32) -> PieceName {
    PieceName { made_in: Name::made("it"), piece, stretch }
}

#[test]
fn it_weighs_what_its_pieces_do() {
    let mass = 4.0 * 0.048 * density("stone") + 2.0 * 0.016 * density("pine") + 0.002 * density("oak");
    for (test, kind) in [("bench-still", BodyKind::Static), ("bench-loose", BodyKind::Dynamic)] {
        let mut sim = bench(test, kind);
        let it = &sim.scenario().objects[IT];
        assert!(near(it.body.mass, mass) && parts(it).len() == 7, "{} kg instead of {mass}", it.body.mass);
        // Nothing comes loose unasked.
        steps(&mut sim, 60);
        assert!(names(&sim) == ["field", "crate", "dropped", "it"] && sim.waiting().is_empty());
        let is = state(&sim, "it");
        assert!(is.pose.position.distance(PLACE) < 0.03 && is.mass.is_none_or(|is| near(is, mass)), "{is:?}");
    }
}

/// Rule 5.1 on a thing that stands on the ground.
#[test]
fn what_hangs_on_nothing_comes_loose() {
    let mut sim = bench("bench-falls", BodyKind::Static);
    let loose = cut(&mut sim, &["foot/0"], &[]);
    assert_eq!(loose.iter().map(|born| inside(object(born))).collect::<Vec<_>>(), [["foot/0"]]);
    assert_eq!(inside(&now(&sim, "it")), ["foot/1", "foot/2", "foot/3", "seat/0", "seat/1", "batten"]);
    // Everything else hung on the other foot.
    let loose = cut(&mut sim, &["foot/1"], &[]);
    assert_eq!(loose.len(), 2);
    assert_eq!(inside(object(&loose[0])), ["foot/1"]);
    assert_eq!(inside(object(&loose[1])), ["foot/2", "foot/3", "seat/0", "seat/1", "batten"]);
    assert!(loose.iter().all(|born| born.source == Some(Name::made("it"))));
    assert!(!sim.is_there(IT) && sim.frame().gone == ["it"]);
    assert_eq!(ask(&mut sim, |sim| let_go(sim, "it", &["foot/3"], &[])), Answer::Gone);
}

#[test]
fn only_what_is_named_lets_go() {
    let mut sim = bench("bench-pairs", BodyKind::Static);
    // Each still hangs on something else. The order of the two doesn't matter.
    assert!(cut(&mut sim, &[], &[("foot/0", "ground"), ("seat/0", "seat/1")]).is_empty());
    assert!(cut(&mut sim, &[], &[("foot/3", "seat/0")]).is_empty());
    assert_eq!(inside(&now(&sim, "it")).len(), 7);
    let loose = cut(&mut sim, &[], &[("foot/1", "ground")]);
    assert_eq!(loose.iter().map(|born| inside(object(born)).len()).collect::<Vec<_>>(), [7]);
    assert!(!sim.is_there(IT));

    // Two stones that hold each other at two places let go at both.
    let twice = Wall { holds: vec![(0, None), (1, Some(0)), (1, Some(0))], ..wall(2, 1) };
    let (mut sim, _) = built("twice", BodyKind::Static, PLACE, &twice);
    let loose = cut(&mut sim, &[], &[("s/0/0", "s/1/0")]);
    assert_eq!(inside(object(&loose[0])), ["s/1/0"]);
}

#[test]
fn a_stone_from_the_middle_leaves_the_rest() {
    let (mut sim, _) = built("middle", BodyKind::Static, PLACE, &wall(5, 5));
    let loose = cut(&mut sim, &["s/2/2"], &[]);
    let Since::Changes(news) = sim.frame().since(Some(0)) else { panic!("no news") };
    assert!(matches!(news[..], [Change::Changed(_), Change::Came(_)]), "{news:?}");
    let there: Vec<_> = sim.frame().there().iter().map(|born| born.name).collect();
    assert_eq!(there, [Name::made("it"), loose[0].name]);
    let (stone, rest) = (object(&loose[0]).clone(), now(&sim, "it"));
    assert_eq!(inside(&stone), ["s/2/2"]);
    assert_eq!((inside(&rest).len(), &rest.pieces), (24, &stone.pieces));
    // Both count their parts as before.
    assert_eq!(parts(&stone).all(), parts(&sim.scenario().objects[IT]).all());
    assert!(parts(&stone).numbers().all(|n| !parts(&rest).has(n)));
    assert_eq!((stone.body.kind, stone.body.layer), (BodyKind::Dynamic, Layer::Prop));
    assert!(stone.body.pose.position.distance(PLACE) < 0.01, "{:?}", stone.body.pose);
    for mass in [stone.body.mass, state(&sim, &stone.name).mass.unwrap()] {
        assert!(near(mass, 0.125 * density("stone")), "{mass}");
    }
    // It fits its hole, so there it stays.
    steps(&mut sim, 120);
    assert!(state(&sim, &stone.name).center_of_mass.distance(PLACE + DVec3::new(1.0, 1.25, 0.0)) < 0.1);
    assert_eq!(names(&sim).len(), 5);
}

/// A bent plank has several solids. They stay together, and the numbers of the parts aren't those of the pieces.
#[test]
fn a_piece_of_several_solids_stays_whole() {
    let piece = |name: &str, all: &[f64]| {
        let half = "Box(half: (0.5, 0.5, 0.5))";
        let solid = |x: &f64| format!("((position: ({x}, 0.5, 0), rotation: (0, 0, 0, 1)), {half}),");
        format!("(name: {name:?}, of: \"oak\", solid: [{}]),", all.iter().map(solid).collect::<String>())
    };
    let hold = |a: &str, x: f64, way: f64| {
        let face = format!("at: ({x}, 0.5, 0), toward: ({way}, 0, 0), area: 1, pull: 1, slide: 1");
        format!("(a: {a:?}, b: \"a\", by: \"nail\", {face}),")
    };
    let pieces = piece("a", &[0.0, 1.0, 2.0]) + &piece("b", &[3.0]) + &piece("c", &[-1.0, -2.0]);
    let holds = hold("b", 2.5, -1.0) + &hold("c", -0.5, 1.0);
    let text = format!("(pieces: [{pieces}], fastenings: [{holds}])");
    std::fs::write(list_path("pieces-bent"), text).unwrap();
    let mut sim = sim("pieces-bent", |scene| put(scene, "it", BodyKind::Dynamic, PLACE, "pieces-bent"));
    let loose = cut(&mut sim, &["c"], &[]);
    assert_eq!(inside(object(&loose[0])), ["c"]);
    assert_eq!(inside(&now(&sim, "it")), ["a", "b"]);
    assert!(near(object(&loose[0]).body.mass, 2.0 * density("oak")));
    let it = Name::made("it");
    assert_eq!([0, 1, 2].map(|piece| sim.holder_of(named(piece, 0))), [Some(it), Some(it), Some(loose[0].name)]);
}

/// On what isn't fixed the heaviest part stays the thing, whatever held it to the ground.
#[test]
fn the_heaviest_part_stays() {
    // By weight, not by number.
    let mut iron = wall(5, 1);
    iron.stones.iter_mut().for_each(|stone| stone.1 = "pine");
    iron.stones[4].1 = "mild-steel";
    for (test, mut wall, pair, stays) in [
        ("heaviest", wall(5, 1), ("s/1/0", "s/2/0"), vec!["s/2/0", "s/3/0", "s/4/0"]),
        ("iron", iron, ("s/3/0", "s/4/0"), vec!["s/4/0"]),
        ("tie", wall(4, 1), ("s/1/0", "s/2/0"), vec!["s/0/0", "s/1/0"]),
    ] {
        wall.holds.retain(|(stone, on)| on.is_some() || *stone == 0);
        let (mut sim, _) = built(test, BodyKind::Dynamic, PLACE, &wall);
        assert_eq!(cut(&mut sim, &[], &[pair]).len(), 1, "{test}");
        assert_eq!(inside(&now(&sim, "it")), stays, "{test}");
        assert!(near(state(&sim, "it").mass.unwrap(), now(&sim, "it").body.mass), "{test}");
    }
    // Every stone by itself, in the order of the list.
    for (test, kind, stay) in [("dust", BodyKind::Static, 0), ("dust-loose", BodyKind::Dynamic, 1)] {
        let (mut sim, _) = built(test, kind, PLACE, &wall(2, 2));
        let loose = cut(&mut sim, &["s/1/1", "s/0/0", "s/1/0", "s/0/1"], &[]);
        let loose: Vec<_> = loose.iter().flat_map(|born| inside(object(born))).collect();
        assert_eq!(loose, ["s/0/0", "s/1/0", "s/0/1", "s/1/1"][stay..]);
        assert_eq!(sim.is_there(IT), stay == 1);
    }
}

/// Something like a ship that moves and turns: every place moves on as it did.
#[test]
fn a_cut_keeps_the_motion() {
    let list = "pieces-moving";
    write_list(list, &wall(8, 1));
    let moving = |scene: &mut Scenario| {
        put(scene, "it", BodyKind::Dynamic, DVec3::new(0.0, 30.0, 10.0), list);
        let motion = Motion { linear: DVec3::new(3.0, 1.0, -2.0), angular: DVec3::new(0.3, 1.0, 0.5) };
        scene.objects[IT].body.motion = motion;
    };
    let (mut whole, mut sim) = (sim(list, moving), sim(list, moving));
    steps(&mut whole, 21);
    steps(&mut sim, 20);
    let loose = cut(&mut sim, &[], &[("s/2/0", "s/3/0")]);
    let was = state(&whole, "it");
    let (mut push, mut mass) = (DVec3::ZERO, 0.0);
    for name in ["it", loose[0].text()] {
        let is = state(&sim, name);
        let right = was.motion.at(is.center_of_mass, was.center_of_mass);
        assert!((is.motion.linear - right).length() < 0.1, "{name}: {:?} instead of {right}", is.motion);
        assert!((is.motion.angular - was.motion.angular).length() < 0.05, "{name}: {:?}", is.motion);
        assert!(is.pose.position.distance(was.pose.position) < 0.02, "{name}: {:?}", is.pose);
        push += is.motion.linear * is.mass.unwrap();
        mass += is.mass.unwrap();
    }
    let right = was.motion.linear * was.mass.unwrap();
    assert!(near(mass, was.mass.unwrap()) && (push - right).length() < right.length() * 1e-3, "{push}, not {right}");
}

#[test]
fn all_of_one_step_is_one_cut() {
    let ends = [("apart", vec![vec!["s/3/1"], vec!["s/1/1"]]), ("at-once", vec![vec!["s/1/1", "s/3/1"]])];
    let ends = ends.map(|(test, orders)| {
        let (mut sim, _) = built(test, BodyKind::Static, PLACE, &wall(5, 3));
        let events = orders.iter().map(|pieces| let_go(&sim, "it", pieces, &[])).collect();
        assert!(order(&mut sim, events).iter().all(|answer| *answer == Answer::Done));
        let Since::Changes(news) = sim.frame().since(Some(0)) else { panic!("no news") };
        assert!(matches!(news[..], [Change::Changed(_), Change::Came(_), Change::Came(_)]), "{news:?}");
        assert_eq!(came(&sim).iter().flat_map(|born| inside(object(born))).collect::<Vec<_>>(), ["s/1/1", "s/3/1"]);
        steps(&mut sim, 60);
        sim.physics().save().unwrap()
    });
    assert!(ends[0] == ends[1]);
}

/// A piece keeps its name, whatever it is in by then.
#[test]
fn what_is_loose_breaks_again() {
    let (mut sim, _) = built("again", BodyKind::Static, PLACE, &wall(3, 3));
    let it = Name::made("it");
    // There is no piece 9, and nobody has broken 8 in two.
    assert_eq!([(8, 0), (9, 0), (8, 1)].map(|(n, part)| sim.holder_of(named(n, part))), [Some(it), None, None]);
    // The upper two rows come off in one.
    let pairs = [("s/0/1", "s/0/0"), ("s/1/1", "s/1/0"), ("s/2/1", "s/2/0")];
    let upper = cut(&mut sim, &[], &pairs).remove(0);
    assert_eq!((inside(object(&upper)).len(), sim.holder_of(named(8, 0))), (6, Some(upper.name)));
    assert_eq!(ask(&mut sim, |sim| let_go(sim, upper.name, &["s/2/2"], &[])), Answer::Done);
    let corner = came(&sim).remove(0);
    assert_eq!(inside(object(&corner)), ["s/2/2"]);
    assert_eq!(corner.source, Some(upper.name));
    let holders = [0, 3, 8].map(|piece| sim.holder_of(named(piece, 0)));
    assert_eq!(holders, [Some(it), Some(upper.name), Some(corner.name)]);
    // What has left it is no longer its business. What is still in it is, also if both are named.
    assert_eq!(ask(&mut sim, |sim| let_go(sim, "it", &["s/2/2"], &[])), Answer::Gone);
    assert_eq!(cut(&mut sim, &["s/2/2", "s/0/0"], &[]).len(), 1);
    assert_eq!(ask(&mut sim, |sim| vanish(sim, corner.text())), Answer::Done);
    assert_eq!(sim.holder_of(named(8, 0)), None);
}

#[test]
fn answers_say_why_not() {
    let (mut sim, _) = built("answers", BodyKind::Dynamic, PLACE, &wall(2, 2));
    assert!(matches!(ask(&mut sim, |sim| let_go(sim, "crate", &["s/0/0"], &[])), Answer::Refused(_)));
    for (pieces, between) in [(vec!["s/0/0", "nose"], vec![]), (vec![], vec![("s/0/0", "nose")])] {
        let refused = ask(&mut sim, |sim| let_go(sim, "it", &pieces, &between));
        assert!(matches!(&refused, Answer::Refused(why) if why.contains("nose")), "{refused:?}");
    }
    assert_eq!(ask(&mut sim, |sim| let_go(sim, "nobody", &["s/0/0"], &[])), Answer::Gone);
    assert_eq!(inside(&now(&sim, "it")).len(), 4, "what is refused changes nothing");

    let away = |sim: &Sim| Event::Away { at: sim.time(), object: "it".into(), holder: None, place: None };
    let back = |sim: &Sim| {
        let place = Some(Pose { position: PLACE + DVec3::Y * 9.0, ..Pose::IDENTITY });
        Event::Back { at: sim.time(), object: "it".into(), place, motion: None }
    };
    assert_eq!(ask(&mut sim, away), Answer::Done);
    assert!(matches!(ask(&mut sim, |sim| let_go(sim, "it", &["s/1/1"], &[])), Answer::NotNow(_)));
    assert_eq!(ask(&mut sim, back), Answer::Done);
    let stone = cut(&mut sim, &["s/1/1"], &[]).remove(0);
    // Put away and brought back it is as broken as before.
    assert_eq!(ask(&mut sim, |sim| vanish(sim, stone.text())), Answer::Done);
    assert_eq!([ask(&mut sim, away), ask(&mut sim, back)], [Answer::Done, Answer::Done]);
    assert!(near(state(&sim, "it").mass.unwrap(), 0.375 * density("stone")));
    assert_eq!(ask(&mut sim, |sim| vanish(sim, "it")), Answer::Done);
    assert_eq!(ask(&mut sim, |sim| let_go(sim, "it", &["s/0/0"], &[])), Answer::Gone);
}

/// Shoots from 4 m in front of a place, too lightly to knock a stone out, and gives what it hit first, and which piece.
fn shoot(sim: &mut Sim, at: DVec3, direction: DVec3) -> (String, Option<PieceName>) {
    // The field's own origin is 1 m down.
    let (from, offset) = ("field".into(), at - direction * 4.0 + DVec3::Y);
    let shot = Event::Launch { at: sim.time(), from, offset, direction, speed: 100.0, radius: 0.1, mass: 0.5 };
    order(sim, vec![shot]);
    let ball = sim.frame().projectiles.last().unwrap().id;
    for _ in 0..30 {
        if let Some(hit) = sim.frame().impacts.iter().find(|hit| hit.projectile == ball) {
            return (hit.object.clone(), hit.piece);
        }
        sim.step().unwrap();
    }
    panic!("it hit nothing");
}

#[test]
fn a_ball_tells_which_piece_it_struck() {
    let (mut sim, _) = built("struck", BodyKind::Static, PLACE, &wall(5, 5));
    let middle = PLACE + DVec3::new(1.0, 1.25, 0.0);
    assert_eq!(shoot(&mut sim, middle, DVec3::NEG_Z), ("it".into(), Some(named(12, 0))));
    let beside = middle + DVec3::new(-0.5, 0.5, 0.0);
    assert_eq!(shoot(&mut sim, beside, DVec3::NEG_Z), ("it".into(), Some(named(16, 0))));
    let loose = cut(&mut sim, &["s/2/2"], &[]);
    assert_eq!(shoot(&mut sim, middle, DVec3::NEG_Z), (loose[0].text().into(), Some(named(12, 0))));
    assert_eq!(shoot(&mut sim, DVec3::X * -20.0, DVec3::NEG_Y), ("field".into(), None));
}

#[test]
fn ladders_and_joints_go_with_the_nearest_piece() {
    let list = "pieces-hung";
    write_list(list, &wall(4, 3));
    let mut sim = sim(list, |scene| {
        put(scene, "it", BodyKind::Static, PLACE, list);
        let [bottom, top] = [1.05, 1.45].map(|y| DVec3::new(0.0, y, 0.3));
        let ladder = LadderDesc { bottom, top, facing: DVec3::Z, width: 0.5 };
        let other = LadderDesc { bottom: bottom + DVec3::X * 1.5, top: top + DVec3::X * 1.5, ..ladder };
        scene.objects[IT].ladders = vec![ladder, other];
        // A crate on each side of the top row.
        for (name, x, at) in [("left", -0.7, -0.25), ("right", 2.2, 1.75)] {
            let mut load = Object { name: name.into(), ..scene.objects[1].clone() };
            load.body.pose.position = PLACE + DVec3::new(x, 1.25, 0.0);
            scene.objects.push(load);
            let (a, b, at) = ("it".into(), name.into(), DVec3::new(at, 1.25, 0.0));
            let (name, drive) = (format!("{name} tie"), Turns::Off);
            let (grip, effort, strength, touch) = (0.0, 0.0, None, None);
            scene.joints.push(Joint {
                name,
                a,
                b,
                at,
                kind: Tie::Ball,
                grip,
                drive,
                effort,
                strength,
                touch,
                made: None,
            });
        }
    });
    sim.step().unwrap();
    let corner = cut(&mut sim, &["s/3/2"], &[]).remove(0);
    let ladders = |object: &Object| object.ladders.iter().map(|ladder| ladder.bottom.x).collect::<Vec<_>>();
    assert_eq!((ladders(&now(&sim, "it")), ladders(object(&corner))), (vec![0.0], vec![1.5]));
    let frame = sim.frame();
    let held = |text: &str| frame.joints.iter().find(|tie| tie.text == text).unwrap().ends[0].0;
    assert_eq!((held("left tie"), held("right tie")), (Name::made("it"), corner.name));
    assert!(frame.broken.is_empty());
}

#[test]
fn stretches_get_numbers_that_were_never_used() {
    let mut stretches = Stretches::default();
    let plank = |stretch| named(812, stretch);
    assert_eq!(stretches.split(plank(0)), [plank(1), plank(2)]);
    // Others count for themselves, also the same number in another thing.
    assert_eq!(stretches.split(named(5, 0)), [named(5, 1), named(5, 2)]);
    let other = |stretch| PieceName { made_in: Name::made("other"), ..plank(stretch) };
    assert_eq!(stretches.split(other(0)), [other(1), other(2)]);
    assert_eq!(stretches.split(plank(1)), [plank(3), plank(4)]);
    let mut read: Stretches = ron::from_str(&ron::to_string(&stretches).unwrap()).unwrap();
    assert!(read == stretches);
    assert_eq!(read.split(plank(2)), [plank(5), plank(6)]);
    assert!(read != stretches);
    assert_eq!(read.split(plank(4)), [plank(7), plank(8)]);
}

/// In a scenario, as orders, and with a save on the way: the same to the last bit.
#[test]
fn the_same_cuts_end_the_same() {
    let list = "pieces-told";
    write_list(list, &wall(4, 4));
    let events = || {
        let cut = |at, pieces: &[&str]| {
            let pieces = pieces.iter().map(|piece| piece.to_string()).collect();
            Event::LetGo { at, object: "it".into(), pieces, between: vec![("s/0/1".into(), "s/0/0".into())] }
        };
        vec![cut(0.5, &["s/2/1"]), cut(0.6, &["s/1/0", "s/3/0"]), cut(1.5, &["s/0/2"])]
    };
    let drop_it = |scene: &mut Scenario| put(scene, "it", BodyKind::Dynamic, PLACE + DVec3::Y * 0.5, list);
    let mut live = sim("pieces-live", drop_it);
    let (mut told, path) = sim_at(list, |scene| {
        drop_it(scene);
        scene.events = events();
    });
    let mut saves = vec![];
    for step in 0..150 {
        if [29, 31, 36, 37, 90].contains(&step) {
            saves.push((step, told.save().unwrap()));
        }
        let now = events().into_iter().filter(|event| event.step() == live.tick()).collect();
        order(&mut live, now);
        told.step().unwrap();
    }
    // Loose are `s/2/1`, all four of the lowest row, as two of them then hung on nothing, and `s/0/2`.
    assert_eq!(names(&told).len(), 4 + 6, "{:?}", names(&told));
    assert!(told.physics().save().unwrap() == live.physics().save().unwrap());
    for (step, text) in saves {
        let mut resumed = Sim::resume(&path, &text).unwrap();
        assert!(resumed.exact, "saved at step {step}");
        steps(&mut resumed.sim, 150 - step);
        assert!(resumed.sim.save().unwrap() == told.save().unwrap(), "saved at step {step}");
    }
}

/// Rule 7: one big thing a step. The others wait, in the order in which they were hit, also in a save.
#[test]
fn big_things_wait_their_turn() {
    write_list("pieces-big", &wall(200, 100));
    let (mut sim, path) = sim_at("pieces-big", |scene| {
        for (z, name) in [(0.0, "one"), (4.0, "two"), (8.0, "three")] {
            put(scene, name, BodyKind::Static, PLACE + DVec3::Z * z, "pieces-big");
        }
    });
    let events = ["three", "one", "two"].map(|name| let_go(&sim, name, &["s/50/99"], &[])).to_vec();
    assert_eq!(order(&mut sim, events), [Answer::Done, Answer::Done, Answer::Done]);
    let [one, two, three] = ["one", "two", "three"].map(Name::made);
    let sources = |sim: &Sim| came(sim).iter().map(|born| born.source.unwrap()).collect::<Vec<_>>();
    assert_eq!((sim.waiting(), sources(&sim)), (vec![one, two], vec![three]));
    let top = PieceName { made_in: two, piece: 99 * 200 + 50, stretch: 0 };
    assert_eq!(sim.holder_of(top), Some(two), "it is in there until its turn comes");

    let mut resumed = Sim::resume(&path, &sim.save().unwrap()).unwrap();
    assert!(resumed.exact);
    let ends = [&mut sim, &mut resumed.sim].map(|sim| {
        assert_eq!(sim.waiting(), [one, two]);
        // What strikes it while it waits is done along with the rest.
        ask(sim, |sim| let_go(sim, "two", &["s/60/99"], &[]));
        assert_eq!((sim.waiting(), sources(sim)), (vec![two], vec![one]));
        sim.step().unwrap();
        assert_eq!((sim.waiting(), sources(sim)), (vec![], vec![two, two]));
        assert_eq!(parts(&now(sim, "two")).len(), 19_998);
        steps(sim, 30);
        sim.save().unwrap()
    });
    assert!(ends[0] == ends[1]);
}

#[test]
fn small_things_share_a_step() {
    write_list("pieces-small", &wall(3, 3));
    let all = [0, 1, 2, 3, 4, 5].map(|i| (format!("wall {i}"), PLACE + DVec3::Z * 2.0 * f64::from(i)));
    let mut sim = sim("pieces-small", |scene| {
        all.iter().for_each(|(name, place)| put(scene, name, BodyKind::Static, *place, "pieces-small"));
    });
    let events = all.iter().map(|(name, _)| let_go(&sim, name.as_str(), &["s/1/1"], &[])).collect();
    order(&mut sim, events);
    assert_eq!((sim.waiting().len(), came(&sim).len()), (0, 6));
}

/// Rule 9.
#[test]
fn a_save_grows_with_what_broke() {
    let size = |sim: &mut Sim| {
        steps(sim, 5);
        sim.save().unwrap().len()
    };
    let small = size(&mut built("few", BodyKind::Static, PLACE, &wall(3, 3)).0);
    let (mut sim, _) = built("many", BodyKind::Static, PLACE, &wall(100, 60));
    let big = size(&mut sim);
    assert!(big < small + 600, "{small} bytes with 9 pieces, {big} with 6,000");
    let pairs: Vec<_> = (0..20).map(|i| (format!("s/{}/30", i * 4), format!("s/{}/31", i * 4))).collect();
    assert!(cut(&mut sim, &[], &pairs.iter().map(|(a, b)| (&**a, &**b)).collect::<Vec<_>>()).is_empty());
    let cracked = size(&mut sim);
    assert!(cracked < big + 1000 + 20 * 64, "{big} bytes whole, {cracked} when 20 joints let go");
    let stones: Vec<_> = (0..20).map(|i| format!("s/{}/59", i * 4)).collect();
    assert_eq!(cut(&mut sim, &stones.iter().map(|stone| &**stone).collect::<Vec<_>>(), &[]).len(), 20);
    let broken = size(&mut sim);
    assert!(broken < cracked + 20 * 6000, "{cracked} bytes, {broken} with 20 loose stones");
}

/// `it 1` may have gone and `it 2` be away, yet nothing else gets their names.
#[test]
fn what_comes_loose_gets_a_name_that_nothing_had() {
    write_list("pieces-clash", &wall(3, 3));
    let mut sim = sim("pieces-clash", |scene| {
        for (name, z) in [("it", 0.0), ("it 1", 4.0)] {
            put(scene, name, BodyKind::Static, PLACE + DVec3::Z * z, "pieces-clash");
        }
        let mut away = Object { name: "it 2".into(), ..scene.objects[1].clone() };
        away.body.pose.position = PLACE + DVec3::Z * 8.0;
        scene.objects.push(away);
    });
    let away = |sim: &Sim| Event::Away { at: sim.time(), object: "it 2".into(), holder: None, place: None };
    assert_eq!(ask(&mut sim, away), Answer::Done);
    let ground = ["s/0/0", "s/1/0", "s/2/0"].map(|stone| (stone, "ground"));
    assert_eq!(ask(&mut sim, |sim| let_go(sim, "it 1", &[], &ground)), Answer::Done);
    assert_eq!(came(&sim).iter().map(|born| born.text()).collect::<Vec<_>>(), ["it 1 0"]);
    assert_eq!(cut(&mut sim, &["s/0/2"], &[]).iter().map(|born| born.text()).collect::<Vec<_>>(), ["it 3"]);
}

/// Physics moves nothing that weighs more than 10,000 tonnes or less than 10 grams. Whoever makes such a thing is told so. What
/// comes off something fixed moves as if it weighed just that, and breaks like anything else.
#[test]
fn what_weighs_too_much_is_refused_by_name_or_breaks() {
    let list = "pieces-heavy";
    let make = |half: f64| {
        let middle = |i: usize| DVec3::new(i as f64 * 2.2 * half, half, 0.0);
        let stones = (0..3).map(|i| (format!("s{i}"), "stone", middle(i))).collect();
        write_list(list, &Wall { stones, holds: vec![(0, None), (1, Some(0)), (2, Some(1))] });
        let text = std::fs::read_to_string(list_path(list)).unwrap();
        let text = text.replace("half: (0.25, 0.25, 0.25)", &format!("half: ({half}, {half}, {half})"));
        std::fs::write(list_path(list), text).unwrap();
        sim_at(list, |scene| put(scene, "it", BodyKind::Static, DVec3::new(0.0, 20.0, 60.0), list))
    };
    // Stones of half a gram, and then of 4,320 tonnes.
    let mut path = PathBuf::new();
    for (half, mass) in [(0.003, 0.01), (6.0, 1e7)] {
        let (mut sim, file) = make(half);
        path = file;
        assert_eq!(cut(&mut sim, &[], &[("s0", "ground")]).len(), 1);
        assert!(near(state(&sim, "it 0").mass.unwrap(), mass), "{half} m");
        assert_eq!(ask(&mut sim, |sim| let_go(sim, "it 0", &["s2"], &[])), Answer::Done);
        assert_eq!((came(&sim).len(), inside(&now(&sim, "it 0")).len()), (1, 2));
        assert!(Sim::resume(&path, &sim.save().unwrap()).unwrap().exact);
    }

    let scene = Scenario::load(&path).unwrap();
    for comes_later in [false, true] {
        let mut scene = scene.clone();
        scene.objects[IT].body.kind = BodyKind::Dynamic;
        if comes_later {
            let object = Box::new(scene.objects.remove(IT));
            scene.events.push(Event::Add { at: 0.5, object, joints: vec![] });
        }
        std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
        let text = Sim::load(&path).err().expect("it is too heavy").to_string();
        assert!(text.contains("`it`") && text.contains("10,000,000"), "{text}");
    }
}

/// Also for what only comes later, whose weight isn't in the scenario.
#[test]
fn another_density_is_another_scenario() {
    let (list, folder) = ("pieces-density", Path::new(env!("CARGO_TARGET_TMPDIR")).join("pieces-density"));
    write_list(list, &wall(2, 2));
    std::fs::create_dir_all(&folder).unwrap();
    let stone = std::fs::read_to_string(Path::new(MATERIALS).join("stone.material.ron")).unwrap();
    let weighs = |density: &str| {
        let text = stone.replace("density: 2500", &format!("density: {density}"));
        std::fs::write(folder.join("stone.material.ron"), text).unwrap();
    };
    weighs("2500");
    let (mut sim, path) = sim_at(list, |scene| {
        put(scene, "it", BodyKind::Dynamic, PLACE, list);
        scene.materials = Some(folder.to_str().unwrap().into());
        let object = Box::new(scene.objects.remove(IT));
        scene.events.push(Event::Add { at: 0.1, object, joints: vec![] });
    });
    steps(&mut sim, 30);
    let save = sim.save().unwrap();
    assert!(Sim::resume(&path, &save).unwrap().exact);
    weighs("2400");
    assert_ne!(Sim::load(&path).unwrap().scenario_hash(), sim.scenario_hash());
    assert!(Sim::resume(&path, &save).is_err(), "it would weigh something else than in physics");
}

/// More than comes off in a step.
#[test]
fn what_falls_into_very_many_takes_some_steps() {
    const ALL: usize = 600;
    let place = |i: usize| DVec3::new((i % 110) as f64 * 1.5, (i / 110) as f64 * 1.5 + HALF, 0.0);
    let stones: Vec<_> = (0..ALL).map(|i| (format!("s{i}"), "stone", place(i))).collect();
    let names: Vec<_> = stones.iter().map(|(name, ..)| name.clone()).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let holds = (0..ALL).map(|i| (i, i.checked_sub(1))).collect();
    let (mut sim, path) = built("many-loose", BodyKind::Static, PLACE, &Wall { stones, holds });
    assert_eq!(cut(&mut sim, &names, &[]).len(), 256);
    assert_eq!((sim.waiting(), inside(&now(&sim, "it")).len()), (vec![Name::made("it")], ALL - 256));

    let mut resumed = Sim::resume(&path, &sim.save().unwrap()).unwrap();
    assert!(resumed.exact);
    let ends = [&mut sim, &mut resumed.sim].map(|sim| {
        let more = [(); 2].map(|()| {
            sim.step().unwrap();
            came(sim).len()
        });
        assert_eq!((more, sim.waiting()), ([256, ALL - 512], vec![]));
        sim.step().unwrap();
        sim.save().unwrap()
    });
    assert!(ends[0] == ends[1]);
    assert_eq!(ask(&mut sim, |sim| vanish(sim, "it")), Answer::Gone, "nothing of it stands");
}

/// What can't be read says where the fault is.
#[test]
fn errors_name_the_piece_or_the_file() {
    let fault = |test: &str, spoil: fn(&mut Wall), change: fn(&mut Scenario)| {
        let mut stones = wall(2, 2);
        let (_, path) = built(test, BodyKind::Static, PLACE, &stones);
        spoil(&mut stones);
        write_list(&format!("pieces-{test}"), &stones);
        let mut scene = Scenario::load(&path).unwrap();
        change(&mut scene);
        std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
        Sim::load(&path).err().unwrap_or_else(|| panic!("{test} was fine")).to_string()
    };
    let text = fault("cheese", |wall| wall.stones[3].1 = "cheese", |_| {});
    assert!(text.contains("s/1/1") && text.contains("cheese"), "{text}");
    let text = fault("twin", |wall| wall.stones[3].0 = "s/0/1".into(), |_| {});
    assert!(text.contains("s/0/1") && text.contains("pieces-twin.pieces.ron"), "{text}");
    let text = fault("file", |_| {}, |scene| scene.objects[IT].pieces = Some("nowhere".into()));
    assert!(text.contains("nowhere.pieces.ron"), "{text}");
    let text = fault("materials", |_| {}, |scene| scene.materials = None);
    assert!(text.contains("materials"), "{text}");
}
