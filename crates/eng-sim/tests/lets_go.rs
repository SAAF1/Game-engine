//! What a running scene shows when something lets go: the ten sentences of `letting_go/README.md`, which somebody else wrote
//! before the code.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::Blow;
use eng_sim::letting_go::{Section, Stored, Way};
use eng_sim::*;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};

const MATERIALS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials");
/// Of the rope in these scenes: how thick and how long, m, and how stiff hemp is, Pa.
const THICK: f64 = 0.02;
const LONG: f64 = 3.0;
const HEMP: f64 = 1.5e9;
const OAK: (f64, f64) = (11.3e9, 720.0);
/// Where the rope is fastened.
const TOP: DVec3 = DVec3::new(0.0, 6.0, 10.0);

fn rope(strength: Option<f64>) -> Joint {
    let strength = strength.map(|pull| Strength { pull, bend: None });
    Joint {
        name: "rope".into(),
        a: "hook".into(),
        b: "load".into(),
        at: DVec3::ZERO,
        kind: Tie::Rope { to: DVec3::ZERO, longest: LONG, gives: 0.03 },
        grip: 0.0,
        drive: Turns::Off,
        effort: 0.0,
        strength,
        touch: None,
        made: Some(Made { of: "hemp".into(), section: Section::Round(THICK), long: None, way: Way::Pulled }),
    }
}

/// `load` weighs so much and is so far below `hook`, which never moves.
fn hung(test: &str, mass: f64, below: f64, joint: Joint) -> (Sim, PathBuf) {
    let (mut sim, path) = sim_at(&format!("go-{test}"), |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let block = |name: &str, place: DVec3| {
            let mut block = Object { name: name.into(), ..scene.objects[1].clone() };
            block.body.shape = Shape::Box { half: Vec3::splat(0.1) };
            block.body.pose.position = place;
            block.body.mass = mass;
            block
        };
        let (mut hook, load) = (block("hook", TOP), block("load", TOP - DVec3::Y * below));
        hook.body.kind = BodyKind::Static;
        scene.objects.extend([hook, load]);
    });
    let at = sim.time();
    assert!(matches!(order(&mut sim, vec![Event::Join { at, joint }])[..], [Answer::Added(_)]));
    (sim, path)
}

fn cut(sim: &mut Sim, along: f64) -> Break {
    let (at, by) = (sim.time(), Some(Name::made("ann")));
    let answers = order(sim, vec![Event::Cut { at, joint: "rope".into(), along, by }]);
    assert_eq!(sim.frame().broken.len(), 1, "{answers:?}");
    sim.frame().broken[0].clone()
}

/// Steps until the rope breaks by itself.
fn parts(sim: &mut Sim) -> Break {
    for _ in 0..600 {
        sim.step().unwrap();
        if let [one] = &sim.frame().broken[..] {
            return one.clone();
        }
    }
    panic!("it holds {:?}", sim.frame().strained)
}

/// What the rope stores under so many N.
fn stores(load: f64) -> f64 {
    load * load * LONG / (2.0 * HEMP * PI * THICK * THICK / 4.0)
}

fn near(what: &str, is: f64, should: f64, share: f64) {
    assert!((is / should - 1.0).abs() <= share, "{what}: {is}, not {should}");
}

#[test]
fn a_slack_rope_that_is_cut_stores_nothing() {
    let (mut sim, _) = hung("slack", 50.0, 2.5, rope(Some(1e4)));
    let one = cut(&mut sim, 1.0);
    assert_eq!((one.stored, one.held.pull, &one.why), (Stored::default(), 0.0, &Why::Cut), "{one:?}");
    assert!(sim.frame().remains.iter().all(|remain| remain.speed == 0.0));
}

#[test]
fn a_taut_rope_that_is_cut_says_all_about_it() {
    let (mut sim, _) = hung("taut", 50.0, LONG, rope(Some(1e4)));
    steps(&mut sim, 600);
    let one = cut(&mut sim, 1.2);
    let weight = 50.0 * GRAVITY;
    println!("{one:?}");
    near("load", one.held.pull, weight, 0.05);
    near("stored", one.stored.energy, stores(weight), 0.1);
    near("gave", one.stored.gave, 2.0 * stores(weight) / weight, 0.05);
    let speed = weight / (PI * THICK * THICK / 4.0) / (HEMP * 1000.0_f64).sqrt();
    near("end", one.stored.speed, speed, 0.05);
    assert!(one.place.distance(TOP - DVec3::Y * 1.2) < 0.03, "{}", one.place);
    assert!(one.direction.distance(DVec3::NEG_Y) < 0.01, "{}", one.direction);
    assert_eq!((one.of.as_deref(), one.by, &*one.text), (Some("hemp"), Some(Name::made("ann")), "rope"));

    let all: Vec<_> = sim.frame().let_go().collect();
    let [same] = &all[..] else { panic!("{all:?}") };
    assert_eq!((same.place, same.load, same.stored, same.of), (one.place, one.held.pull, one.stored, Some("hemp")));
    let [a, b] = &sim.frame().remains[..] else { panic!("{:?}", sim.frame().remains) };
    assert_eq!((a.thing, b.thing), (Name::made("hook"), Name::made("load")));
    assert!((a.long - 1.2).abs() < 1e-9 && (a.long + b.long - LONG).abs() < 1e-9, "{a:?} {b:?}");
    assert!(a.hangs && b.hangs && a.speed == one.stored.speed);
    sim.step().unwrap();
    assert!(sim.frame().broken.is_empty(), "only once");
}

/// One load is just too much when it hangs there. The other falls into the rope and pulls four times as hard.
#[test]
fn a_jerk_stores_no_more_than_the_strength() {
    let strength = 4000.0;
    let slowly = {
        let (mut sim, _) = hung("slowly", strength * 1.05 / GRAVITY, LONG, rope(Some(strength)));
        parts(&mut sim)
    };
    let jerked = {
        let (mut sim, _) = hung("jerked", 6.0 * strength / GRAVITY, 0.3, rope(Some(strength)));
        parts(&mut sim)
    };
    println!("broke at {} and {} N", slowly.held.pull, jerked.held.pull);
    assert!(jerked.held.pull > 4.0 * strength);
    assert_eq!((slowly.stored, &slowly.why), (jerked.stored, &Why::TooHard));
    let tears = 50000.0 * PI * THICK * THICK / 4.0;
    near("stored", jerked.stored.energy, stores(strength) - tears, 1e-6);
}

#[test]
fn a_rope_is_never_stronger_than_its_hemp() {
    let (mut sim, _) = hung("thread", 10.0, LONG, rope(None));
    let mut made = |name: &str, thick: f64, pull: f64| {
        let mut joint = Joint { name: name.into(), ..rope(Some(pull)) };
        joint.made.as_mut().unwrap().section = Section::Round(thick);
        let at = sim.time();
        order(&mut sim, vec![Event::Join { at, joint }]).remove(0)
    };
    // 80 MPa: 25.2 mm part at 40 kN.
    assert!(matches!(made("real", 0.0254, 40e3), Answer::Added(_)));
    for (name, thick, pull) in [("thread", 1e-5, 1e4), ("a little too thin", 0.025, 40e3)] {
        let Answer::Refused(why) = made(name, thick, pull) else { panic!("{name} holds {pull} N") };
        assert!(why.contains(name) && why.contains("hemp"), "{why}");
    }
}

#[test]
fn only_what_has_a_strength_is_measured() {
    let (mut sim, _) = hung("unmeasured", 50.0, LONG, rope(None));
    steps(&mut sim, 300);
    let one = cut(&mut sim, 1.0);
    assert_eq!(one.stored, Stored::default());
}

#[test]
fn what_only_vanishes_is_no_break() {
    for name in ["rope", "load"] {
        let (mut sim, _) = hung(&format!("vanishes-{name}"), 50.0, LONG, rope(Some(1e4)));
        steps(&mut sim, 60);
        let order_ = vanish(&sim, name);
        order(&mut sim, vec![order_]);
        assert!(sim.frame().joints.is_empty());
        assert_eq!((sim.frame().broken.len(), sim.frame().remains.len(), sim.frame().let_go().count()), (0, 0, 0));
    }
}

#[test]
fn the_oldest_end_makes_room() {
    let (mut sim, path) = hung("many", 50.0, 2.5, rope(Some(1e4)));
    let mut before = Vec::new();
    for n in 1..=101 {
        cut(&mut sim, 1.0);
        let now = sim.frame().remains.to_vec();
        assert_eq!(now.len(), (2 * n).min(REMAINS), "after {n}");
        if n == 101 {
            // Two came and two went: those at the front.
            assert_eq!(now[..198], before[2..]);
        }
        before = now;
        let at = sim.time();
        order(&mut sim, vec![Event::Join { at, joint: rope(Some(1e4)) }]);
    }
    let Resumed { sim: mut copy, .. } = Sim::resume(&path, &sim.save().unwrap()).unwrap();
    copy.step().unwrap();
    assert_eq!(copy.frame().remains.to_vec(), before);
    // What they were on takes them along.
    let order_ = vanish(&copy, "load");
    order(&mut copy, vec![order_]);
    assert_eq!(copy.frame().remains.len(), 100);
}

/// A stick of oak is held at one end, `reach` m before its other end, where a rope pulls it down.
fn held(test: &str, reach: f64, [wide, thick]: [f64; 2], mass: f64) -> (Sim, PathBuf) {
    let list = format!("go-{test}");
    let half = reach / 2.0 + 0.2;
    let bolt = |x: f64| {
        format!(
            "(a: \"stick\", b: \"ground\", by: \"bolt\", at: ({x}, {}, 0), toward: (0, -1, 0), area: 0.002, pull: 1e6, \
             slide: 1e6),",
            -thick / 2.0
        )
    };
    let solid = format!(
        "((position: (0, 0, 0), rotation: (0, 0, 0, 1)), Box(half: ({half}, {}, {})))",
        thick / 2.0,
        wide / 2.0
    );
    let piece = format!("(name: \"stick\", of: \"oak\", solid: [{solid}], grain: Some((1, 0, 0)))");
    let bolts = bolt(-half + 0.05) + &bolt(-half + 0.4);
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron"));
    std::fs::write(path, format!("(pieces: [{piece}], fastenings: [{bolts}])")).unwrap();
    let tip = DVec3::X * half;
    let (mut sim, path) = sim_at(&list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(MATERIALS.into());
        let mut stick = Object { name: "hook".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (stick.body.kind, stick.body.shape, stick.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        stick.body.pose.position = TOP;
        let mut load = Object { name: "load".into(), ..scene.objects[1].clone() };
        load.body.shape = Shape::Box { half: Vec3::splat(0.1) };
        load.body.pose.position = TOP + tip - DVec3::Y * LONG;
        load.body.mass = mass;
        scene.objects.extend([stick, load]);
    });
    let joint = Joint { at: tip, ..rope(Some(2.5e4)) };
    let at = sim.time();
    assert!(matches!(order(&mut sim, vec![Event::Join { at, joint }])[..], [Answer::Added(_)]));
    (sim, path)
}

/// How far down the end of the stick is drawn, m.
fn down(sim: &Sim) -> f64 {
    sim.frame().bent().iter().map(|bent| -bent.most().y).sum()
}

#[test]
fn a_stick_springs_back_when_its_rope_is_cut() {
    let (reach, [wide, thick], mass) = (2.0, [0.05, 0.05], 20.0);
    let (mut sim, path) = held("swings", reach, [wide, thick], mass);
    let places = |sim: &Sim| sim.frame().objects.iter().find(|one| one.name == "hook").unwrap().value;
    let before = places(&sim);
    steps(&mut sim, 900);
    let bent = down(&sim);
    let gives = mass * GRAVITY * f64::powi(reach, 3) / (3.0 * OAK.0 * wide * f64::powi(thick, 3) / 12.0);
    near("bent", bent, gives, 0.25);
    cut(&mut sim, 1.0);
    assert_eq!((sim.frame().swinging.len(), sim.frame().snapped.len()), (1, 0));
    let mut copy = Sim::resume(&path, &sim.save().unwrap()).unwrap().sim;
    let worn = |sim: &Sim| sim.frame().worn.values().map(|worn| worn.to_vec()).collect::<Vec<_>>();
    assert!(worn(&sim).iter().flatten().any(|worn| worn.bends), "nothing would draw it bent");
    let mut way = vec![down(&sim)];
    near("where it began", way[0], bent, 0.05);
    while sim.frame().swinging.len() == 1 {
        sim.step().unwrap();
        copy.step().unwrap();
        assert_eq!(sim.save().unwrap(), copy.save().unwrap());
        assert_eq!(sim.frame().remains, copy.frame().remains);
        assert_eq!(sim.frame().worn, copy.frame().worn);
        assert_eq!(down(&sim), down(&copy));
        assert_eq!(places(&sim), before, "only the picture bends");
        way.push(down(&sim));
        assert!(way.len() < 6000, "it never rests");
    }
    assert_eq!(worn(&sim), Vec::<Vec<std::sync::Arc<Worn>>>::new(), "at rest it is drawn as before");
    assert!(way.iter().copied().fold(0.0, f64::min) < -0.7 * bent, "it swings past");
    assert!(way[way.len() - 2].abs() < 1e-3 && way[way.len() - 1] == 0.0, "{:?}", &way[way.len() - 3..]);
    // From one pass through its middle to the next is half a swing.
    let passes: Vec<_> = (1..way.len()).filter(|i| way[i - 1] * way[*i] < 0.0).take(5).collect();
    let swings = 2.0 / ((passes[4] - passes[0]) as f64 * DT);
    let alone = 3.516 / (2.0 * PI * reach * reach) * (OAK.0 * thick * thick / 12.0 / OAK.1).sqrt();
    println!("gave {bent:.3} m, swings {swings:.2} times a second, {alone:.2} by the book");
    near("swings", swings, alone, 0.25);
}

#[test]
fn a_stiff_stick_goes_back_without_swinging() {
    let (mut sim, _) = held("stiff", 0.6, [0.1, 0.1], 100.0);
    steps(&mut sim, 900);
    let bent = down(&sim);
    assert!(bent > 0.0);
    cut(&mut sim, 1.0);
    let mut last = down(&sim);
    for _ in 0..120 {
        sim.step().unwrap();
        let now = down(&sim);
        assert!((0.0..=last.max(1e-12)).contains(&now), "{now} after {last}");
        last = now;
    }
    assert_eq!((last, sim.frame().swinging.len()), (0.0, 0));
}

/// Kinetic energy, J, and mass, kg, of what a break made in the step before this one. Without turning.
fn flies(sim: &mut Sim) -> Vec<(f64, f64)> {
    let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
    let born = changes.into_iter().filter_map(|change| if let Change::Came(born) = change { Some(born) } else { None });
    let new = born.filter(|born| born.text() != "hook").filter_map(|born| {
        let Thing::Object(object) = &born.what else { return None };
        Some((born.text().to_owned(), object.body.mass))
    });
    let new: Vec<_> = new.collect();
    let places = |sim: &Sim| -> Vec<DVec3> {
        let place = |(name, _): &(String, f64)| sim.frame().objects.iter().find(|one| one.name == *name).unwrap().value;
        new.iter().map(place).map(|pose| pose.position).collect()
    };
    let before = places(sim);
    sim.step().unwrap();
    let all = places(sim).into_iter().zip(before).zip(&new);
    all.map(|((now, before), (_, mass))| (mass * ((now - before) / DT).length_squared() / 2.0, *mass)).collect()
}

/// However much a rope bent it when a blow broke it, no more flies than went in.
#[test]
fn nothing_flies_out_of_nowhere() {
    for (test, mass) in [("light", 1.0), ("heavy", 60.0)] {
        let (mut sim, _) = held(&format!("flies-{test}"), 2.0, [0.06, 0.06], mass);
        steps(&mut sim, 600);
        let velocity = DVec3::NEG_Y * 9.0;
        let blow = Blow { velocity, mass: 12.0, wide: 0.1, blunt: 0.05, edge: DVec3::Z, high: 0.0 };
        let (at, place) = (sim.time(), DVec3::new(0.3, 0.03, 0.0));
        let answer = order(&mut sim, vec![Event::Strike { at, object: "hook".into(), place, blow, by: None }]);
        let frame = sim.frame().clone();
        assert!(!frame.snapped.is_empty(), "{answer:?}");
        for one in &frame.snapped {
            println!("{test}: {one:?}");
            assert_eq!(one.of, "oak");
            assert!(one.load > 0.0 && one.stored.energy >= 0.0 && one.stored.speed >= 0.0);
        }
        let stored: f64 = frame.snapped.iter().map(|one| one.stored.energy).sum();
        let struck = blow.mass * velocity.length_squared() / 2.0;
        let all: Vec<_> = flies(&mut sim);
        assert!(!all.is_empty());
        for (energy, mass) in &all {
            let speed = (2.0 * energy / mass).sqrt();
            // A push can't give it more than the whole blow.
            assert!(speed <= blow.mass * velocity.length() / mass + 1.0, "{speed} m/s");
        }
        let energy: f64 = all.iter().map(|(energy, _)| energy).sum();
        println!("{test}: {all:?} {energy:.1} J fly, {stored:.1} J were stored, the blow had {struck:.1} J");
        assert!((0.0..=stored + struck).contains(&energy));
    }
}

/// The end of a rope stays on its stretch of the stick, which flies off when a blow breaks the stick.
#[test]
fn what_is_left_of_a_rope_flies_off_with_its_piece() {
    let (mut sim, _) = held("remain", 2.0, [0.06, 0.06], 20.0);
    steps(&mut sim, 300);
    cut(&mut sim, 1.0);
    let stays = |sim: &Sim| {
        let frame = sim.frame();
        let on = |remain: &Remain| frame.text(remain.thing).unwrap().to_owned();
        frame.remains.iter().map(|remain| (on(remain), remain.place)).collect::<Vec<_>>()
    };
    let before = stays(&sim);
    assert!(before.iter().any(|(on, _)| on == "hook") && before.len() == 2, "{before:?}");
    let blow = Blow { velocity: DVec3::NEG_Y * 9.0, mass: 12.0, wide: 0.1, blunt: 0.05, edge: DVec3::Z, high: 0.0 };
    let (at, place) = (sim.time(), DVec3::new(0.6, 0.03, 0.0));
    order(&mut sim, vec![Event::Strike { at, object: "hook".into(), place, blow, by: None }]);
    assert!(!sim.frame().snapped.is_empty());
    let after = stays(&sim);
    for ((was, before), (on, after)) in before.iter().zip(&after) {
        assert_eq!(before, after);
        assert_eq!(was == "load", on == "load");
        assert_ne!(on, "hook", "it hangs in the air where the stick was");
    }
    let (on, place) = after.iter().find(|(on, _)| on != "load").unwrap();
    steps(&mut sim, 20);
    let pose = sim.frame().objects.iter().find(|one| one.name == *on).unwrap().value;
    assert!(pose.point_to_world(*place).y < TOP.y - 0.1, "{on} should fall");
}
