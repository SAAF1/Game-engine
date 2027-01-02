//! What it costs to break one more piece of a thing in which thousands have broken already, `docs/specs/BREAKING.md`, part
//! d. In a file of its own, so that no other test of this crate runs beside it.

mod common;

use common::*;
use eng_core::*;
use eng_physics::*;
use eng_sim::blows::Blow;
use eng_sim::*;
use std::fmt::Write;
use std::path::Path;
use std::time::Instant;

/// Posts of oak in the ground, half a metre from each to the next.
const ACROSS: usize = 50;
const POSTS: usize = 2000;
const BROAD: f64 = 0.06;
/// So many blows are measured together, one in a step.
const SOME: usize = 100;
/// The most that the last ones may take longer than the first ones, ms. Whoever draws it gets a list of all that broke, and
/// that list grows.
const MORE: f64 = 1.5;

fn foot(post: usize) -> DVec3 {
    DVec3::new((post % ACROSS) as f64, 0.0, (post / ACROSS) as f64) * 0.5
}

fn write_list(list: &str) {
    let mut text = String::from("(pieces: [\n");
    for post in 0..POSTS {
        let (DVec3 { x, z, .. }, half) = (foot(post), BROAD / 2.0);
        let solid = format!("((position: ({x}, 0.5, {z}), rotation: (0, 0, 0, 1)), Box(half: ({half}, 0.5, {half})))");
        writeln!(text, "(name: \"{post}\", of: \"oak\", solid: [{solid}], grain: Some((0, 1, 0))),").unwrap();
    }
    text += "], fastenings: [\n";
    for post in 0..POSTS {
        let DVec3 { x, z, .. } = foot(post);
        let held = "by: \"earth\", toward: (0, -1, 0), area: 0.003, pull: 1e6, slide: 1e6";
        writeln!(text, "(a: \"{post}\", b: \"ground\", at: ({x}, 0, {z}), {held}),").unwrap();
    }
    std::fs::write(Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{list}.pieces.ron")), text + "])").unwrap();
}

#[test]
fn the_last_of_many_breaks_costs_little_more_than_the_first() {
    let list = "cost-breaks";
    write_list(list);
    let mut sim = sim(list, |scene| {
        scene.characters.clear();
        scene.duration = 1e4;
        scene.materials = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/materials").into());
        let mut wood = Object { name: "wood".into(), pieces: Some(list.into()), ..scene.objects[1].clone() };
        (wood.body.kind, wood.body.shape, wood.body.mass) = (BodyKind::Static, Shape::FromModel, 0.0);
        wood.body.pose.position = DVec3::new(0.0, 50.0, 100.0);
        scene.objects.push(wood);
    });
    steps(&mut sim, 5);
    let blow = Blow { velocity: DVec3::X * 12.0, mass: 20.0, wide: 0.1, blunt: 0.05, edge: DVec3::Z, high: 0.0 };
    let mut took = Vec::new();
    for post in 0..POSTS {
        let place = foot(post) + DVec3::new(-BROAD / 2.0, 0.8, 0.0);
        let strike = Event::Strike { at: sim.time(), object: "wood".into(), place, blow, by: None };
        let start = Instant::now();
        order(&mut sim, vec![strike]);
        took.push(start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(sim.frame().snapped.len(), 1, "post {post}");
        // What flies about costs physics something, and that isn't measured here.
        let Since::Changes(changes) = sim.frame().since(Some(sim.frame().step - 1)) else { panic!("no news") };
        let came = changes.into_iter().filter_map(|change| match change {
            Change::Came(born) => Some(born.text().to_owned()),
            _ => None,
        });
        let gone: Vec<_> = came.map(|name| vanish(&sim, &name)).collect();
        assert_eq!(gone.len(), 1, "post {post}");
        order(&mut sim, gone);
    }
    // The middle one of some: others also need the computer now and then.
    let middle = |some: &[f64]| {
        let mut some = some.to_vec();
        some.sort_by(f64::total_cmp);
        some[some.len() / 2]
    };
    let (first, last) = (middle(&took[..SOME]), middle(&took[POSTS - SOME..]));
    println!("a step with a break: {first:.3} ms for the first {SOME}, {last:.3} ms after {}", POSTS - SOME);
    assert!(last < first + MORE, "{last:.3} ms instead of {first:.3}");
}
