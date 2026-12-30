//! `joints_at_sea.scenario.ron`: a cannon that a rope stops, one whose rope breaks, gun ports and a rudder.

mod common;

use common::*;
use eng_core::*;
use eng_sim::*;

fn place(sim: &Sim, name: &str) -> Pose {
    sim.frame().objects.iter().find(|object| object.name == name).unwrap_or_else(|| panic!("no {name}")).value
}

fn at_sea() -> Sim {
    Sim::load(&scenario("joints_at_sea.scenario.ron")).unwrap()
}

fn until(sim: &mut Sim, time: f64) {
    while sim.time() < time - 1e-6 {
        sim.step().unwrap();
    }
}

/// Where it is as the hull sees it.
fn aboard(sim: &Sim, name: &str) -> DVec3 {
    place(sim, "hull").point_to_local(place(sim, name).position)
}

fn open(sim: &Sim, name: &str) -> f64 {
    let frame = sim.frame();
    let index = frame.joints.iter().position(|joint| joint.text == name).unwrap_or_else(|| panic!("no {name}"));
    frame.strained[index].open.to_degrees()
}

/// Which way the bow points, degrees to the left of where it started.
fn heading(sim: &Sim) -> f64 {
    let ahead = place(sim, "hull").rotation * DVec3::NEG_Z;
    (-ahead.x).atan2(-ahead.z).to_degrees()
}

/// How far this cannon rolled back at most until `time`, metres.
fn rolls(sim: &mut Sim, cannon: &str, time: f64) -> f64 {
    let start = aboard(sim, cannon).x;
    let mut least = start;
    while sim.time() < time - 1e-6 {
        sim.step().unwrap();
        least = least.min(aboard(sim, cannon).x);
    }
    start - least
}

#[test]
fn a_rope_stops_a_cannon_after_three_metres() {
    let mut sim = at_sea();
    until(&mut sim, 3.9);
    assert!((aboard(&sim, "cannon").x - 3.4).abs() < 0.05, "it stood still before");
    let rolled = rolls(&mut sim, "cannon", 6.0);
    println!("rolled back {rolled:.2} m");
    assert!((2.9..3.3).contains(&rolled), "{rolled}");
    until(&mut sim, 32.0);
    assert!(sim.frame().joints.iter().any(|joint| joint.text == "rope"));
    // Never beyond its rope.
    assert!(aboard(&sim, "cannon").x > 0.2, "{}", aboard(&sim, "cannon"));
}

#[test]
fn a_rope_half_as_strong_breaks_and_says_where() {
    let mut sim = at_sea();
    until(&mut sim, 6.0);
    let mut broken = Vec::new();
    while sim.time() < 32.0 {
        sim.step().unwrap();
        let hull = place(&sim, "hull");
        broken.extend(sim.frame().broken.iter().map(|one| {
            let between = one.between.map(|thing| sim.register().entry(thing).unwrap().text.clone());
            (one.text.clone(), between, one.why.clone(), hull.point_to_local(one.place), aboard(&sim, "old cannon").x)
        }));
    }
    println!("{broken:?}");
    let [(name, between, why, ring, cannon)] = &broken[..] else { panic!("{broken:?}") };
    assert_eq!(
        (&**name, &between[..], why),
        ("old rope", &["hull".into(), "old cannon".to_string()][..], &Why::TooHard)
    );
    assert!(ring.distance(DVec3::new(4.7, 0.8, 3.0)) < 0.1, "{ring}");
    assert!((3.4 - cannon - 3.0).abs() < 0.2, "{cannon}");
    // Nothing holds it now, so it rolls on, farther than a whole rope lets one: that is to 0.28.
    assert!(aboard(&sim, "old cannon").x < -0.5, "{}", aboard(&sim, "old cannon"));
}

#[test]
fn gun_ports_open_and_the_shot_goes_through() {
    let mut sim = at_sea();
    until(&mut sim, 1.0);
    assert!(open(&sim, "lid hinge").abs() < 1.0);
    until(&mut sim, 3.0);
    assert!(["lid hinge", "old lid hinge"].iter().all(|lid| (open(&sim, lid) - 95.0).abs() < 2.0));
    until(&mut sim, 4.1);
    // 400 m/s for a tenth of a second.
    let ball = &sim.frame().projectiles[0];
    let gone = place(&sim, "hull").point_to_local(ball.position);
    assert!(gone.x > 40.0 && gone.y > 0.5 && (gone.z + 3.0).abs() < 0.5, "{gone}");
}

#[test]
fn a_rudder_turns_with_the_course() {
    let mut sim = at_sea();
    until(&mut sim, 7.9);
    let straight = (open(&sim, "rudder hinge"), heading(&sim));
    until(&mut sim, 15.9);
    let left = (open(&sim, "rudder hinge"), heading(&sim));
    until(&mut sim, 27.9);
    let back = (open(&sim, "rudder hinge"), heading(&sim));
    println!("straight {straight:.1?}, to the left {left:.1?}, back {back:.1?}");
    assert!(straight.0.abs() < 1.0 && straight.1.abs() < 2.0);
    // Seen from above the stern of the rudder goes to the side to which the bow turns.
    assert!((left.0 + 25.0).abs() < 2.0 && left.1 > 20.0);
    assert!((back.0 - 25.0).abs() < 2.0 && back.1 < left.1);
}
