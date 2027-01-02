//! A rowing boat made of planks, ribs and a keel, afloat in calm salt water: how deep she lies, whether a crate lies still
//! in her, and someone who walks through her. She weighs what her pieces weigh and floats on her cooked model's columns.
//! `boat.pieces.ron` and `boat.model.ron` in `tests/boat` are what `cook.mjs` writes from `tools/cooker/boat.build.json`,
//! without the picture, which nothing here reads. The scenarios there are written by hand.
//!
//! Her bow is at -Z. Calm water is at a height of 0, and so is the boat's own [0, 0, 0] when she is let go at 0.

use eng_core::*;
use eng_physics::*;
use eng_sim::*;
use std::path::Path;

const SECOND: usize = (1.0 / DT) as usize;

// How deep she must lie, worked out by hand from the numbers in `boat.build.json` and not by the cooker or the engine.
//
// Weight: every piece's own volume times oak (720 kg/m3) or pine (510), from `assets/materials`.
//   oak:  keel 0.02306 m3 = 16.60 kg, stem 2.30, transom 0.01575 m3 = 11.34, ribs 0.02466 m3 = 17.76
//   pine: planks 0.14577 m3 = 74.34 kg, wales 6.27, risers 4.14, seats 3.07 + 3.58 + 3.01
//   together 142.4 kg, which salt water of 1025 kg/m3 carries with 142.4 / 1025 = 0.1389 m3.
//
// Outside shape: a smooth curve through the six sections, moved 18 mm outwards for the planks, and below it the keel, 6 cm
// wide and 5 cm deep. With the water at y = 0.0633, these are the areas of the sections under water, both sides, without
// the 6 cm in the middle:
//   z      -1.60  -1.25   -0.90   -0.45   0.00    0.50    1.00    1.45    1.90
//   m2     0      0.0046  0.0208  0.0485  0.0659  0.0606  0.0375  0.0145  0
// Along her length that is 0.1186 m3 (0.1177 with straight lines between these numbers), and the middle 6 cm (keel, foot
// of the stem, and the planks above the keel) make 0.0203: together 0.1389. So the water stands 0.063 above her [0, 0, 0].
// A centimetre deeper carries 0.0279 m3 more, or 28.6 kg. So 2 cm is 57 kg: two fifths of her weight.
const WEIGHT: f64 = 142.4;
const WATERLINE: f64 = 0.063;
/// The middle of her waterline's area, along her length. She tips about it, so the water stands equally high there however
/// she lies.
const MIDDLE: f64 = 0.18;

/// Points along the inner top edge of her sides, to starboard: the sections' last points, and the curve between them.
const RAIL: [DVec3; 7] = [
    DVec3::new(0.06, 0.735, -2.2),
    DVec3::new(0.40, 0.671, -1.6),
    DVec3::new(0.68, 0.590, -0.9),
    DVec3::new(0.80, 0.540, 0.0),
    DVec3::new(0.794, 0.537, 0.4),
    DVec3::new(0.75, 0.550, 1.0),
    DVec3::new(0.61, 0.590, 1.9),
];

/// The ends of her floor that someone 60 cm wide can reach, in her own space. Aft the seat begins at z = 1.2. At the bow they
/// touch z = -1.6, where she is 66 cm wide at 40 cm height.
const AFT: f64 = 0.85;
const FORE: f64 = -1.3;

fn load(name: &str) -> Sim {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/boat");
    let sim = Sim::load(&folder.join(format!("{name}.scenario.ron"))).unwrap();
    assert!(sim.sea().is_some());
    sim
}

/// The boat is the first object in each scene, and the crate the second.
fn body(sim: &Sim, index: usize) -> BodyState {
    sim.physics().body(sim.bodies()[index]).unwrap()
}

/// How high the calm water stands in the boat's own space, where she doesn't change it by tipping.
fn waterline(boat: &Pose) -> f64 {
    let up = boat.rotation * DVec3::Y;
    -boat.point_to_world(DVec3::new(0.0, 0.0, MIDDLE)).y / up.y
}

/// How far her own up is from straight up, in degrees.
fn tilt(boat: &Pose) -> f64 {
    (boat.rotation * DVec3::Y).angle_between(DVec3::Y).to_degrees()
}

/// The lowest point of her rail over calm water.
fn rail(boat: &Pose) -> f64 {
    let both = RAIL.iter().flat_map(|&point| [point, point * DVec3::new(-1.0, 1.0, 1.0)]);
    both.map(|point| boat.point_to_world(point).y).fold(f64::MAX, f64::min)
}

fn nothing_broke(sim: &Sim) {
    assert!(sim.frame().broken.is_empty(), "{:?}", sim.frame().broken);
    assert!(sim.frame().lost.is_empty(), "{:?}", sim.frame().lost);
}

#[test]
fn she_floats_as_deep_as_her_weight_says() {
    let mut sim = load("boat");
    for _ in 0..30 * SECOND {
        sim.step().unwrap();
        nothing_broke(&sim);
    }
    let boat = body(&sim, 0);
    let (mass, level, tilt) = (boat.mass.unwrap(), waterline(&boat.pose), tilt(&boat.pose));
    println!("{mass:.2} kg, the water stands at {level:.4}, she tips by {tilt:.2} degrees");
    assert!((mass / WEIGHT - 1.0).abs() < 0.005, "{mass} kg, not {WEIGHT}");
    assert!((level - WATERLINE).abs() < 0.02, "the water stands at {level}, not at {WATERLINE}");
    // Both sides are alike, so she mustn't list. If she lay level, the water she pushes aside would have its middle 11 cm
    // behind the middle of her weight, so by the same sum her bow goes down by 0.5 degrees. The degree more that is
    // allowed is the 2 cm above, if all of it were at one end of her floor (1.1 m from the middle).
    let list = (boat.pose.rotation * DVec3::X).y.asin().to_degrees();
    assert!(list.abs() < 0.5, "she lists by {list} degrees");
    assert!(tilt < 1.5, "she tips by {tilt} degrees");
    // At rest, and not on her way through that level.
    for _ in 0..5 * SECOND {
        sim.step().unwrap();
        let now = waterline(&body(&sim, 0).pose);
        assert!((now - level).abs() < 0.002, "still rises or sinks: {level}, then {now}");
    }
}

#[test]
fn a_crate_on_her_floor_lies_still() {
    let mut sim = load("crate");
    // Its corners as the boat sees them. So it may neither slide, turn nor rock.
    let corners = |sim: &Sim| -> Vec<DVec3> {
        let (boat, crate_) = (body(sim, 0).pose, body(sim, 1).pose);
        let signs = [-0.175, 0.175];
        let all = signs.iter().flat_map(|&x| signs.iter().flat_map(move |&y| signs.map(|z| DVec3::new(x, y, z))));
        all.map(|corner| boat.point_to_local(crate_.point_to_world(corner))).collect()
    };
    (0..5 * SECOND).for_each(|_| sim.step().unwrap());
    let start = corners(&sim);
    // On the keel's top, 4 cm up, and not through it or on a seat. It may lean over onto a rib, by 2 degrees or so.
    let low = start.iter().map(|corner| corner.y).fold(f64::MAX, f64::min);
    assert!((-0.01..0.06).contains(&low), "the crate's lowest corner is at {low}");
    let mut most = 0.0_f64;
    for step in 0..600 * SECOND {
        sim.step().unwrap();
        nothing_broke(&sim);
        let moved = corners(&sim).iter().zip(&start).map(|(now, then)| now.distance(*then)).fold(0.0, f64::max);
        most = most.max(moved);
        assert!(moved < 0.02, "moved by {moved} m after {:.1} s", step as f64 * DT);
    }
    // 30 kg more is 1 cm deeper, by the sum at the top.
    let level = waterline(&body(&sim, 0).pose);
    println!("the crate moved by {:.2} mm at most in ten minutes, the water stands at {level:.4}", most * 1e3);
    assert!((level - WATERLINE - 0.0105).abs() < 0.02, "the water stands at {level}");
}

#[test]
fn someone_walks_from_end_to_end_and_she_stays_dry() {
    let mut sim = load("person");
    let (boat, walker) = (sim.bodies()[0], sim.characters()[0]);
    let (mut lowest, mut way) = (f64::MAX, Vec::new());
    for step in 0..30 * SECOND {
        let pose = body(&sim, 0).pose;
        let feet = pose.point_to_local(sim.physics().character(walker).unwrap().position);
        // They stand for 3 seconds. Then they go for the far end wherever the boat has drifted, over both seats (25 and
        // 33 cm high), at a slow walk and slower close to it.
        if step == 3 * SECOND {
            assert!((feet.z - AFT).abs() < 0.3, "they don't stand where they were put: {feet}");
        }
        if step >= 3 * SECOND {
            let to = pose.point_to_world(DVec3::new(0.0, feet.y, FORE)) - pose.point_to_world(feet);
            let walk = DVec3::new(to.x, 0.0, to.z).clamp_length_max(0.8);
            let input = CharacterInput { walk, ..Default::default() };
            sim.order(Event::Walk { at: sim.time(), character: "walker".into(), input }).unwrap();
        }
        sim.step().unwrap();
        nothing_broke(&sim);
        let pose = body(&sim, 0).pose;
        lowest = lowest.min(rail(&pose));
        // By the sum at the top, 80 kg at the fore end leave 44 cm of her side above the water where it is lowest. The
        // rest is for how she rocks under their steps.
        assert!(lowest > 0.2, "her rail is {lowest} m over the water after {:.1} s", step as f64 * DT);
        if step % SECOND == 0 {
            way.push(format!("{feet:.2}"));
        }
    }
    let (pose, person) = (body(&sim, 0).pose, sim.physics().character(walker).unwrap());
    let feet = pose.point_to_local(person.position);
    println!("at {feet:.3}, her rail was never less than {lowest:.3} m over the water. Each second: {way:?}");
    let away = DVec2::new(feet.x, feet.z - FORE).length();
    assert!(away < 0.3, "{away} m from the end of the floor, at {feet}: {way:?}");
    // Still in her: on the boat, not under the floor and not on the rail.
    assert_eq!(person.ground, Some(boat));
    assert!((-0.05..0.35).contains(&feet.y), "their feet are at {feet}");
}
