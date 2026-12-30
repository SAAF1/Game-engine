//! Loose water in the public test ship, a real hull with rails, a hatch and a hold.

use eng_assets::AssetManifest;
use eng_core::*;
use eng_ocean::pieces::{Form, Put};
use eng_sim::*;
use std::path::{Path, PathBuf};

const MODEL: &str = "assets/cooked/test_ship/test_ship";

/// In calm water, unless `sea` is another file. `loose` is written as in a scenario, or empty. The holes that her model
/// lists are shut.
fn ship(name: &str, sea: &str, height: f64, loose: &str) -> Sim {
    let mut model = AssetManifest::load(&root().join(format!("{MODEL}.model.ron"))).unwrap();
    model.holes.clear();
    let shut = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(shut.with_extension("model.ron"), ron::to_string(&model).unwrap()).unwrap();
    with_model(name, sea, height, loose, &shut)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn with_model(name: &str, sea: &str, height: f64, loose: &str, model: &Path) -> Sim {
    let root = root();
    // Windows' own strokes would start escapes in the text.
    let [root, model] = [&root, model].map(|path| path.to_str().unwrap().replace('\\', "/"));
    let text = format!(
        "#![enable(implicit_some)]
        (seed: 1, duration: 60.0, sea: \"{root}/scenarios/{sea}\", objects: [(name: \"hull\", body: (kind: Dynamic,
        layer: Hull, shape: FromModel, pose: (position: (0.0, {height:?}, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)),
        motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 344723.0, center_of_mass: None, friction: 0.8,
        restitution: 0.0, continuous: false), float: None, model: \"{model}\", {loose})],
        characters: [], events: [], cameras: [], shots: [])"
    );
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.scenario.ron"));
    std::fs::write(&path, text).unwrap();
    Sim::load(&path).unwrap()
}

fn run(sim: &mut Sim, seconds: f64) {
    (0..(seconds / DT).round() as u32).for_each(|_| sim.step().unwrap());
}

fn pose(sim: &Sim) -> Pose {
    sim.frame().objects[0].value
}

/// Litres in it.
fn aboard(sim: &Sim) -> f64 {
    sim.loose("hull").unwrap().book().has(Form::Pieces) as f64 / 1000.0
}

/// A cubic metre at a time, one above the other.
fn pour(sim: &mut Sim, place: Vec3, cubic_metres: u32) {
    let mut came = 0;
    for n in 0..cubic_metres {
        let place = place + Vec3::Y * n as f32 * 0.25;
        let half = Vec3::new(1.0, 0.125, 2.0);
        came += sim.pour("hull", &Put { place, half, speed: Vec3::ZERO, amount: 1_000_000, air: 0.0, over: 0.0 });
    }
    assert_eq!(came, cubic_metres * 1_000_000);
}

#[test]
fn water_stays_in_the_hold_and_weighs_on_the_hull() {
    let mut dry = ship("dry", "calm.sea.ron", 0.0, "");
    assert!(dry.loose("hull").is_none());
    let mut wet = ship("wet", "calm.sea.ron", 0.0, "loose: ()");
    run(&mut dry, 20.0);
    run(&mut wet, 20.0);
    assert_eq!(aboard(&wet), 0.0);
    assert_eq!(pose(&dry), pose(&wet), "without water nothing may change");
    // Into the hold.
    pour(&mut wet, Vec3::new(0.0, -0.1, 7.5), 5);
    run(&mut dry, 25.0);
    run(&mut wet, 25.0);
    let stays = aboard(&wet) + wet.loose("hull").unwrap().book().has(Form::Wet) as f64 / 1000.0;
    assert!(stays > 4995.0, "{stays} l are left of 5000");
    let float = wet.floats()[0].as_ref().unwrap();
    // As deep as the same weight presses it, which is all about the area at the waterline.
    let area: f64 = float.columns.iter().map(|column| column.area).sum();
    let sinks = pose(&dry).position.y - pose(&wet).position.y;
    assert!((0.7..1.4).contains(&(sinks * area / 5.0)), "{sinks} m under 5 m³ on {area} m²");
}

#[test]
fn a_pump_empties_the_hold_and_no_more() {
    let mut sim = ship("pumped", "calm.sea.ron", 0.0, "loose: (pump: 100)");
    // Nothing is there to pump, and it doesn't make up for that.
    run(&mut sim, 10.0);
    // Under the lowest floor.
    pour(&mut sim, Vec3::new(0.0, -1.9, 0.0), 4);
    run(&mut sim, 20.0);
    let left = aboard(&sim);
    assert!((1950.0..2250.0).contains(&left), "{left} l are left of 4000, less 100 a second");
    run(&mut sim, 70.0);
    let left = aboard(&sim);
    assert!(left < 100.0, "{left} l stay in the hold");
}

/// The only ways out are above the rail, 2.4 m over the hull's origin or higher.
#[test]
fn only_what_is_open_lets_water_through() {
    let sim = ship("shut", "calm.sea.ron", 0.0, "loose: ()");
    let tank = sim.loose("hull").unwrap();
    let lowest = tank.doors().iter().map(|door| tank.middle(door.inside).y).fold(f32::MAX, f32::min);
    assert!(lowest > 2.4, "an opening at {lowest}");
    let holes = "loose: (holes: [(middle: (4.1, 1.7, 2.0), half: (0.8, 0.15, 0.3))])";
    let sim = ship("holed", "calm.sea.ron", 0.0, holes);
    let tank = sim.loose("hull").unwrap();
    let low = tank.doors().iter().map(|door| tank.middle(door.inside)).filter(|at| at.y < 2.4);
    let low: Vec<_> = low.collect();
    assert!(!low.is_empty(), "a hole lets water through");
    for at in low {
        assert!((at - Vec3::new(4.1, 1.7, 2.0)).abs().cmplt(Vec3::new(1.0, 0.35, 0.5)).all(), "an opening at {at}");
    }
}

/// Her model lists six ports and nine scuppers in each side, which are where the drawn planks have gaps and the deck ends.
#[test]
fn the_holes_in_the_model_are_open() {
    let sim = with_model("ports", "calm.sea.ron", 0.0, "loose: ()", &root().join(MODEL));
    let model = AssetManifest::load(&root().join(format!("{MODEL}.model.ron"))).unwrap();
    assert_eq!(model.holes.len(), 30);
    let tank = sim.loose("hull").unwrap();
    let low: Vec<_> = tank.doors().iter().map(|door| tank.middle(door.inside)).filter(|at| at.y < 2.35).collect();
    for hole in &model.holes {
        let wide = eng_sim::Hole { half: hole.half + 0.2, ..*hole };
        assert!(low.iter().any(|at| wide.contains(*at)), "{hole:?} is shut");
    }
    for at in low {
        let inside = |hole: &eng_sim::Hole| eng_sim::Hole { half: hole.half + 0.2, ..*hole }.contains(at);
        assert!(model.holes.iter().any(inside), "an opening at {at}");
    }
}

const HOLES: &str = "loose: (holes: [
    (middle: (4.1, 1.7, 2.0), half: (0.8, 0.15, 0.3)), (middle: (-4.1, 1.7, 2.0), half: (0.8, 0.15, 0.3)),
    (middle: (4.1, 1.7, -2.0), half: (0.8, 0.15, 0.3)), (middle: (-4.1, 1.7, -2.0), half: (0.8, 0.15, 0.3)),
])";

/// Let go so deep that the sea stands over the rail, which then rises out of it.
#[test]
fn what_comes_over_the_rail_stays_unless_there_are_holes() {
    let litres = [("deep", "loose: ()"), ("deep_holed", HOLES)].map(|(name, loose)| {
        let mut sim = ship(name, "calm.sea.ron", -3.2, loose);
        run(&mut sim, 5.0);
        let came = aboard(&sim);
        run(&mut sim, 25.0);
        (came, aboard(&sim))
    });
    let [(came, stays), (_, left)] = litres;
    assert!((1000.0..30_000.0).contains(&came), "{came} l came over the rail");
    assert!(stays > 0.9 * came, "{stays} of {came} l stayed without a way out");
    // Half of it lies in the hold, and the rest 3 cm deep, which drives some 20 l/s through four such holes.
    assert!(stays - left > 300.0, "{left} l with holes, {stays} l without");
}

/// The crests stay below the rail, but where they strike they leap over it. Twice the same, to the last bit.
#[test]
fn a_storm_throws_water_over_the_rail() {
    let storm = |name: &str| {
        let mut sim = ship(name, "storm.sea.ron", 0.0, "loose: ()");
        run(&mut sim, 70.0);
        (aboard(&sim), sim.loose("hull").unwrap().check(), pose(&sim))
    };
    let (once, again) = std::thread::scope(|scope| {
        let other = scope.spawn(|| storm("storm_again"));
        (storm("storm"), other.join().unwrap())
    });
    assert!((20.0..10_000.0).contains(&once.0), "{} l", once.0);
    assert_eq!(once, again);
}

/// Every litre that the sea adds is in the list, and what leaps over an edge isn't thrown into the holes below it.
#[test]
fn all_that_came_in_is_told() {
    let mut sim = ship("told", "storm.sea.ron", 0.0, HOLES);
    let (mut told, mut left, mut over) = (0, 0, 0);
    for _ in 0..70 * 60 {
        sim.step().unwrap();
        for came in sim.came("hull") {
            assert!(came.amount > 0 && came.width > 0.0 && (came.time - sim.frame().time).abs() < 0.02, "{came:?}");
            told += u64::from(came.amount);
            over += u64::from(if came.open { came.amount } else { 0 });
        }
        left += sim.loose("hull").unwrap().left().iter().map(|piece| u64::from(piece.amount)).sum::<u64>();
    }
    let there: u64 = sim.loose("hull").unwrap().pieces().iter().map(|piece| u64::from(piece.amount)).sum();
    assert!(over > 20_000, "{over} ml came over the edges");
    // Drops that fell to pieces lie as a film on what they wetted.
    assert!((told as f64 - (there + left) as f64).abs() < 0.02 * told as f64, "{told} ml, {there} there, {left} left");
}

/// Water that runs out through holes falls into the sea, and none of it is lost on the way.
#[test]
fn what_runs_out_flies_until_it_meets_the_sea() {
    let mut sim = with_model("flies", "calm.sea.ron", 0.0, "loose: ()", &root().join(MODEL));
    pour(&mut sim, Vec3::new(0.0, 1.8, 0.0), 4);
    let (mut left, mut landed, mut seen) = (0, 0, 0);
    for _ in 0..300 {
        sim.step().unwrap();
        left += sim.loose("hull").unwrap().left().iter().map(|piece| u64::from(piece.amount)).sum::<u64>();
        for water in sim.flying() {
            // It may see the sea a step late.
            let (low, high) = if water.landed { (-0.5, 0.0) } else { (-0.15, 4.0) };
            assert!((low..=high).contains(&water.place.y), "{water:?}");
            landed += if water.landed { u64::from(water.amount) } else { 0 };
        }
        seen = seen.max(sim.flying().len());
    }
    let flies: u64 = sim.flying().iter().filter(|water| !water.landed).map(|water| u64::from(water.amount)).sum();
    assert_eq!(left, landed + flies);
    assert!(landed > 100_000 && seen > 5, "{landed} ml landed, at most {seen} pieces in the air");
}

/// Water that lies on one side of the hold presses that side down.
#[test]
fn water_on_one_side_makes_it_lean() {
    let mut sim = ship("leans", "calm.sea.ron", 0.0, "loose: ()");
    pour(&mut sim, Vec3::new(1.4, -0.1, 7.5), 3);
    let leans = |sim: &Sim| (pose(sim).rotation * DVec3::X).y;
    run(&mut sim, 0.7);
    assert!(leans(&sim) < -1e-4, "{}", leans(&sim));
}

#[test]
fn settings_that_make_no_sense_are_refused() {
    let refuses = |name: &str, loose: &str, says: &str| {
        let result = std::panic::catch_unwind(|| ship(name, "calm.sea.ron", 0.0, loose));
        let error = result.err().expect("it was taken");
        let error = error.downcast_ref::<String>().unwrap();
        assert!(error.contains(says), "{error}");
    };
    refuses("bad_cell", "loose: (settings: (cell: 0.0))", "`cell` must be from");
    refuses("bad_piece", "loose: (settings: (piece: 9000))", "`piece` must be from");
    refuses("bad_pump", "loose: (pump: -1)", "`pump` must be from");
    refuses("bad_hole", "loose: (holes: [(middle: (0.0, 0.0, 0.0), half: (0.0, 1.0, 1.0))])", "a hole needs");
    refuses("too_much", "loose: (settings: (most: 900000))", "weigh");
}

/// What leaps over the rail climbs the side first: it begins outside and lower, and only then is it aboard.
#[test]
fn what_leaps_over_comes_up_the_side() {
    let mut sim = ship("climbs", "storm.sea.ron", 0.0, "loose: ()");
    let (mut climbed, mut seen, mut lowest) = (0, std::collections::BTreeSet::new(), f32::MAX);
    for _ in 0..70 * 60 {
        sim.step().unwrap();
        let tank = sim.loose("hull").unwrap();
        for piece in tank.climbing() {
            seen.insert(piece.id);
            lowest = lowest.min(piece.place.y + tank.cells().corner.y);
        }
        for piece in tank.climbed() {
            climbed += usize::from(seen.contains(&piece.id));
        }
    }
    println!("{climbed} of {} got in, from {lowest} m up", seen.len());
    assert!(climbed * 10 > seen.len() * 6 && climbed > 5);
}

#[test]
fn waves_climb_the_side_that_stops_them() {
    let highest = |sim: &mut Sim, seconds: f64| {
        let mut highest = 0.0f32;
        for _ in 0..(seconds / DT) as u32 {
            sim.step().unwrap();
            highest = sim.rises("hull").iter().map(|rise| rise.height).fold(highest, f32::max);
        }
        highest
    };
    let mut calm = ship("climbs_in_calm", "calm.sea.ron", 0.0, "loose: ()");
    run(&mut calm, 20.0);
    let ripple = highest(&mut calm, 2.0);
    let mut storm = ship("climbs_in_a_storm", "storm.sea.ron", 0.0, "loose: ()");
    let climbs = highest(&mut storm, 30.0);
    println!("{ripple:.2} m in calm water, {climbs:.2} m in a storm");
    assert!(ripple < 0.05, "{ripple}");
    assert!((0.5..6.0).contains(&climbs), "{climbs}");
    // It is told for all of both sides.
    let rises = storm.rises("hull");
    assert!(rises.len() > 40 && rises.iter().any(|r| r.place.x > 2.0) && rises.iter().any(|r| r.place.x < -2.0));
}
