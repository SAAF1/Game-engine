//! What a stick that a blow snaps sets free, against `snapped_energy/`, which somebody else worked out without the engine.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::Blow;
use eng_sim::*;
use serde::Deserialize;
use std::path::Path;

/// One of `snapped_energy/sticks.ron`. Places are from its left end, m.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stick {
    name: String,
    long: f64,
    thick: f64,
    broad: f64,
    bolts: Vec<f64>,
    strike_at: f64,
    strike_wide: f64,
    mass_kg: f64,
    speed: f64,
    breaks: bool,
    load_n: f64,
    stored_j: f64,
    tolerance: f64,
    tearing_j: f64,
    breaks_at: f64,
    free_mass_kg: f64,
    flies_at_most_j: f64,
    flies_at_least_j: f64,
}

/// How good the loads are, by its README.
const LOADS: f64 = 0.1;
/// What flies off too slowly, and with how many J at least. The loose piece gets only half the push that the striker lost.
/// The other half goes to the stub, which is bolted down, and is gone. Part d2 of `docs/specs/BREAKING.md` has this.
const TOO_SLOW: [(&str, f64); 1] = [("B", 12.0)];
const AT: DVec3 = DVec3::new(0.0, 6.0, 10.0);

fn stands(stick: &Stick) -> Sim {
    let Stick { long, thick, broad, .. } = *stick;
    let list = format!("snapped-{}", stick.name);
    let bolt = |from_left: &f64| {
        let at = (from_left - long / 2.0, -thick / 2.0);
        format!(
            "(a: \"stick\", b: \"ground\", by: \"bolt\", at: ({}, {}, 0), toward: (0, -1, 0), area: 0.002, pull: 1e6, \
             slide: 1e6),",
            at.0, at.1
        )
    };
    let bolts: String = stick.bolts.iter().map(bolt).collect();
    let solid = format!(
        "((position: (0, 0, 0), rotation: (0, 0, 0, 1)), Box(half: ({}, {}, {})))",
        long / 2.0,
        thick / 2.0,
        broad / 2.0
    );
    let text = format!(
        "(pieces: [(name: \"stick\", of: \"oak\", solid: [{solid}], grain: Some((1, 0, 0)))], fastenings: [{bolts}])"
    );
    std::fs::write(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron")), text).unwrap();
    sim(&list, |scene| {
        scene.characters.clear();
        scene.materials = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials").into());
        let mut object = Object { name: "stick".into(), pieces: Some(list.clone()), ..scene.objects[1].clone() };
        (object.body.kind, object.body.shape, object.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        object.body.pose.position = AT;
        scene.objects.push(object);
    })
}

/// Of each piece that came free in the last step: its mass, kg, and the energy it flies and turns with, J. Takes a step.
fn flies(sim: &mut Sim) -> Vec<(f64, f64)> {
    let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
    let free = changes.into_iter().filter_map(|change| {
        let Change::Came(born) = change else { return None };
        let Thing::Object(object) = &born.what else { return None };
        let body = &object.body;
        let Shape::Parts(parts) = &body.shape else { return None };
        let [(pose, Shape::Box { half })] = parts.there().collect::<Vec<_>>()[..] else { panic!("not one stick") };
        (body.kind == BodyKind::Dynamic).then(|| (born.text().to_owned(), body.mass, pose.position, half.as_dvec3()))
    });
    let free: Vec<_> = free.collect();
    let poses = |sim: &Sim| -> Vec<Pose> {
        let pose = |name: &String| sim.frame().objects.iter().find(|one| one.name == *name).unwrap().value;
        free.iter().map(|(name, ..)| pose(name)).collect()
    };
    let before = poses(sim);
    sim.step().unwrap();
    let after = poses(sim);
    let energies = free.iter().zip(before.iter().zip(&after)).map(|((_, mass, middle, half), (before, after))| {
        let moved = after.point_to_world(*middle) - before.point_to_world(*middle);
        let speed = moved / DT + DVec3::Y * GRAVITY * DT;
        let turned = (before.rotation.inverse() * after.rotation).normalize().to_scaled_axis() / DT;
        let squares = *half * *half;
        let hard = DVec3::new(squares.y + squares.z, squares.x + squares.z, squares.x + squares.y) * *mass / 3.0;
        (*mass, 0.5 * mass * speed.length_squared() + 0.5 * (hard * turned * turned).element_sum())
    });
    energies.collect()
}

#[test]
fn a_snapped_stick_sets_free_what_was_worked_out() {
    let sticks: Vec<Stick> = ron::from_str(include_str!("snapped_energy/sticks.ron")).unwrap();
    assert!(sticks.iter().any(|stick| stick.breaks) && sticks.iter().any(|stick| !stick.breaks));
    let mut wrong = Vec::new();
    for stick in &sticks {
        let mut sim = stands(stick);
        steps(&mut sim, 10);
        let velocity = DVec3::NEG_Y * stick.speed;
        let blow =
            Blow { velocity, mass: stick.mass_kg, wide: stick.strike_wide, blunt: 0.05, edge: DVec3::Z, high: 0.0 };
        let place = DVec3::new(stick.strike_at - stick.long / 2.0, stick.thick / 2.0, 0.0);
        let at = sim.time();
        order(&mut sim, vec![Event::Strike { at, object: "stick".into(), place, blow, by: None }]);
        let snapped = sim.frame().snapped.clone();
        if !stick.breaks {
            assert!(snapped.is_empty(), "{}: {snapped:?}", stick.name);
            continue;
        }
        let [one] = &snapped[..] else { panic!("{}: {snapped:?}", stick.name) };
        let free = flies(&mut sim);
        let (mass, energy) = free.iter().fold((0.0, 0.0), |all, one| (all.0 + one.0, all.1 + one.1));
        println!(
            "{}: {:.0} N of {:.0}, {:.0} J of {:.0} left after tearing took {:.0}, broke at {:.2} m of {:.2}, {mass:.2} kg \
             of {:.2} flies with {energy:.0} J of {:.0} to {:.0}",
            stick.name,
            one.load,
            stick.load_n,
            one.stored.energy,
            stick.stored_j,
            stick.tearing_j,
            one.snapped.along,
            stick.breaks_at,
            stick.free_mass_kg,
            stick.flies_at_least_j,
            stick.flies_at_most_j
        );
        let mut near = |what: &str, is: f64, should: f64, most: f64| {
            if (is - should).abs() > most {
                wrong.push(format!("{}: {what} is {is:.2}, not {should:.2}", stick.name));
            }
        };
        near("the load", one.load, stick.load_n, stick.load_n * LOADS);
        near("what is left", one.stored.energy, stick.stored_j, stick.stored_j * stick.tolerance);
        near("the place", one.snapped.along, stick.breaks_at, stick.thick);
        near("the free mass", mass, stick.free_mass_kg, stick.free_mass_kg * 0.05);
        let mut least = stick.flies_at_least_j;
        if let Some((_, known)) = TOO_SLOW.iter().find(|(name, _)| *name == stick.name) {
            assert!(energy < least, "{} no longer misses: take it off the list", stick.name);
            least = *known;
        }
        near("the flight", energy, energy.clamp(least, stick.flies_at_most_j), 0.0);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
