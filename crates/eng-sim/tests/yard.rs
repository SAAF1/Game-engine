//! `yard.scenario.ron`: everything that hangs together, from a gate to a cart with a weight on a rope.

mod common;

use common::*;
use eng_core::*;
use eng_input::Recording;
use eng_sim::*;
use std::path::Path;

fn yard() -> Sim {
    Sim::load(&scenario("yard.scenario.ron")).unwrap()
}

fn until(sim: &mut Sim, time: f64) {
    while sim.time() < time - 1e-6 {
        sim.step().unwrap();
    }
}

fn place(sim: &Sim, name: &str) -> Pose {
    sim.frame().objects.iter().find(|object| object.name == name).unwrap_or_else(|| panic!("no {name}")).value
}

fn there(sim: &Sim, name: &str) -> bool {
    let frame = sim.frame();
    frame.objects.iter().any(|object| object.name == name) && !frame.gone.iter().any(|gone| gone == name)
}

/// How this joint does, and where its two ends are.
fn joint(sim: &Sim, name: &str) -> (Strained, [DVec3; 2]) {
    let frame = sim.frame();
    let index = frame.joints.iter().position(|joint| joint.text == name).unwrap_or_else(|| panic!("no {name}"));
    let ends = frame.joints[index].ends.map(|(thing, at)| {
        let text = &sim.register().entry(thing).unwrap().text;
        place(sim, text).point_to_world(at.position)
    });
    (frame.strained[index], ends)
}

fn joints(sim: &Sim) -> Vec<&str> {
    let mut names: Vec<_> = sim.frame().joints.iter().map(|joint| &*joint.text).collect();
    names.sort_unstable();
    names
}

/// How far the two ends are apart.
fn gap(sim: &Sim, name: &str) -> f64 {
    let [a, b] = joint(sim, name).1;
    a.distance(b)
}

/// The names of what joint `name` holds together.
fn between(sim: &Sim, name: &str) -> [String; 2] {
    let joint = sim.frame().joints.iter().find(|joint| joint.text == name).unwrap();
    joint.ends.map(|(thing, _)| sim.register().entry(thing).unwrap().text.clone())
}

const AXLES: [&str; 4] = ["axle 1", "axle 2", "axle 3", "axle 4"];

#[test]
fn a_gate_is_pushed_open_and_stopped_by_a_crate() {
    let mut sim = yard();
    let open = |sim: &Sim| joint(sim, "gate hinge").0.open.to_degrees();
    until(&mut sim, 1.5);
    assert!(open(&sim).abs() < 0.1);
    assert!(sim.frame().characters[0].value.position.z > 0.5);
    until(&mut sim, 5.0);
    let (walker, stopped) = (sim.frame().characters[0].value.position, open(&sim));
    assert!(walker.z < -3.0 && (walker.x + 4.9).abs() < 0.3, "{walker}");
    assert!(place(&sim, "stop").position.distance(DVec3::new(-5.9, 0.3, -1.0)) < 0.01);
    until(&mut sim, 8.0);
    assert!((open(&sim) - stopped).abs() < 0.1, "still turning at {stopped}");

    // Without the crate it goes on.
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("yard-without-stop.scenario.ron");
    let mut scene = Scenario::load(&scenario("yard.scenario.ron")).unwrap();
    scene.objects.retain(|object| object.name != "stop");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    let mut free = Sim::load(&path).unwrap();
    until(&mut free, 5.0);
    println!("stopped at {stopped:.1} degrees, else {:.1}", open(&free));
    assert!(open(&free) > stopped + 10.0);
}

#[test]
fn a_cart_with_a_weight_on_a_rope_rolls_over_a_stone() {
    let mut sim = yard();
    let start = place(&sim, "cart").position;
    let (mut off, mut longest, mut highest) = (0.0_f64, 0.0_f64, 0.0_f64);
    while sim.time() < 13.99 {
        sim.step().unwrap();
        off = AXLES.iter().map(|axle| gap(&sim, axle)).fold(off, f64::max);
        longest = longest.max(gap(&sim, "line"));
        // The slope ends at 6.
        let wheels = ["wheel 1", "wheel 3"].map(|wheel| place(&sim, wheel).position);
        highest = wheels.iter().filter(|wheel| wheel.x > 6.3).fold(highest, |highest, wheel| highest.max(wheel.y));
    }
    let (cart, back) = (place(&sim, "cart").position, place(&sim, "wheel 3").position);
    println!("rolled {:.1} m, wheels {off:.5} m off, rope {longest:.4} m, {highest:.3} m high", cart.x - start.x);
    assert!(off < 0.005);
    // The stone is at 7 and as high as 10 cm. Both wheels on its side have gone over it.
    assert!(highest > 0.38 && back.x > 7.5, "{highest} {back}");
    assert!(longest < 0.8 * 1.02 && (gap(&sim, "line") - 0.8).abs() < 0.8 * 0.02);
    assert!(place(&sim, "weight").position.y > 0.5);
}

#[test]
fn crates_on_a_shelf_tear_its_hinges() {
    let mut sim = yard();
    let mut broken = Vec::new();
    while sim.time() < 13.99 {
        let hung = joints(&sim).contains(&"shelf left") as usize;
        sim.step().unwrap();
        for one in &sim.frame().broken {
            let between = one.between.map(|thing| sim.register().entry(thing).unwrap().text.clone());
            println!("{:.2} s: {one:?}", sim.time());
            assert_eq!((between, &one.why), (["wall".into(), "shelf".into()], &Why::TooHard));
            let side = if one.text == "shelf left" { -4.4 } else { -3.6 };
            assert!(one.place.distance(DVec3::new(-9.89, 1.0, side)) < 0.01);
            assert!((one.direction.length() - 1.0).abs() < 1e-9);
            broken.push(one.text.clone());
        }
        // Two crates it carries.
        assert!(sim.time() > 2.6 + 0.4 || hung == 1);
    }
    broken.sort();
    assert_eq!(broken, ["shelf left", "shelf right"]);
    assert!(joints(&sim).iter().all(|name| !name.starts_with("shelf")));
    assert!(place(&sim, "shelf").position.y < 0.1);
}

#[test]
fn half_a_gate_keeps_its_hinges_and_the_rope_goes_with_the_other() {
    let mut sim = yard();
    until(&mut sim, 3.9);
    let before = joints(&sim).len();
    assert_eq!(between(&sim, "tether"), ["other gate", "bollard"]);
    until(&mut sim, 4.05);
    assert_eq!(joints(&sim).len(), before);
    until(&mut sim, 7.0);
    for hinge in ["upper hinge", "lower hinge"] {
        assert_eq!(between(&sim, hinge), ["other post", "other gate"]);
        assert!(gap(&sim, hinge) < 0.002);
    }
    assert_eq!(between(&sim, "tether"), ["half", "bollard"]);
    let (gate, half) = (place(&sim, "other gate").position, place(&sim, "half").position);
    assert!((gate.y - 0.7).abs() < 0.01 && half.y < 0.55 && gap(&sim, "tether") < 1.4 * 1.02, "{gate} {half}");
}

#[test]
fn what_is_put_away_comes_back_with_its_joints() {
    let mut sim = yard();
    until(&mut sim, 14.0);
    let things = ["cart", "wheel 1", "wheel 2", "wheel 3", "wheel 4", "weight", "gate"];
    let (stood, held) = (things.map(|thing| place(&sim, thing)), joints(&sim).join(", "));
    until(&mut sim, 14.5);
    assert!(things.iter().all(|thing| !there(&sim, thing)));
    assert_eq!(joints(&sim), ["lower hinge", "tether", "upper hinge"]);
    // The step in which they come back.
    while !there(&sim, "cart") {
        sim.step().unwrap();
        assert!(sim.frame().broken.is_empty());
    }
    assert_eq!(joints(&sim).join(", "), held);
    for (thing, stood) in things.iter().zip(stood) {
        let now = place(&sim, thing);
        let (moved, turned) = (now.position.distance(stood.position), now.rotation.angle_between(stood.rotation));
        println!("{thing}: {moved:.6} m, {:.5} degrees", turned.to_degrees());
        // The weight swings and turns, and goes on with that.
        assert!(moved < if *thing == "weight" { 0.02 } else { 0.001 }, "{thing} {moved}");
        assert!(*thing == "weight" || turned.to_degrees() < 0.1, "{thing}");
    }
    until(&mut sim, 16.0);
    assert!(gap(&sim, "line") < 0.8 * 1.02);
    let stood = place(&sim, "cart").position;
    until(&mut sim, 18.0);
    assert!(place(&sim, "cart").position.x > stood.x + 0.5);
    assert!(AXLES.iter().all(|axle| gap(&sim, axle) < 0.005));

    // One wheel comes back a long way off.
    until(&mut sim, 20.4);
    assert!(!joints(&sim).contains(&"axle 4"));
    let mut broken = Vec::new();
    while sim.time() < 21.9 {
        sim.step().unwrap();
        broken.extend(sim.frame().broken.iter().map(|one| (one.text.clone(), one.why.clone())));
    }
    assert_eq!(broken, [("axle 4".to_owned(), Why::Apart)]);
    assert!(there(&sim, "wheel 4") && joints(&sim).len() == 8);
}

/// Saved while it rolls, as hinges tear, while half of it is away, and after.
#[test]
fn the_yard_goes_on_the_same_from_a_save_and_from_a_recording() {
    let path = scenario("yard.scenario.ron");
    let mut live = yard();
    let mut recording = Recording::without_players(DT, "yard", live.scenario_hash()).unwrap();
    let mut recorder = Recorder::new(&live);
    let mut copies: Vec<Sim> = Vec::new();
    let seen = |sim: &Sim| format!("{:?} {:?}", sim.frame(), sim.answers());
    while live.time() < 21.95 {
        if [2.2, 4.0 + 5.0 * DT, 14.5, 17.0].iter().any(|time| (live.time() - time).abs() < DT * 0.5) {
            let Resumed { sim, exact } = Sim::resume(&path, &live.save().unwrap()).unwrap();
            assert!(exact);
            copies.push(sim);
        }
        if live.tick() == 100 {
            let joint = "gate hinge".into();
            live.order(Event::Work { at: live.time(), joint, drive: None, effort: None, grip: Some(2.0) }).unwrap();
        }
        live.record(&mut recording).unwrap();
        live.step().unwrap();
        recorder.observe(&live).unwrap();
        for (copy, nth) in copies.iter_mut().zip(1..) {
            copy.step().unwrap();
            assert!(seen(copy) == seen(&live), "save {nth} differs at {:.2} s", live.time());
        }
    }
    assert_eq!(copies.len(), 4);
    let end = live.save().unwrap();
    assert!(copies.iter().all(|copy| copy.save().unwrap() == end));
    recording.set_fingerprint(Some(recorder.report(&live).unwrap().fingerprint));
    let read = Recording::from_ron(&recording.to_ron().unwrap()).unwrap();
    replay(&mut yard(), &read).unwrap();
}
