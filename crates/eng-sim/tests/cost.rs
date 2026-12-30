//! What the simulation's own lists cost with a crowd in which nobody comes or goes.

use eng_core::*;
use eng_ocean::{FloatColumn, HullFloat};
use eng_physics::fake::FakeWorld;
use eng_physics::*;
use eng_sim::*;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

const PEOPLE: usize = 3200;
const THINGS: usize = 1000;
/// A step on physics that does next to nothing may take this many times as long as one look at everybody and everything,
/// so it holds on a slow computer too. It took 3.9 when this was written, and 11.5 with a plain search in every loop.
const MOST: f64 = 7.0;

/// Every tenth thing floats, and every tenth is pushed.
fn crowd() -> Scenario {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut scene = Scenario::load(&scenarios.join("land.scenario.ron")).unwrap();
    scene.events.clear();
    let (thing, person) = (scene.objects[0].clone(), scene.characters[0].clone());
    let place = |i: usize| DVec3::new((i % 100) as f64, 1000.0, (i / 100) as f64);
    let push = Push { force: DVec3::X, at: DVec3::ZERO, sails: None, helm: None };
    let column = FloatColumn { bottom: DVec3::ZERO, height: 1.0, area: 1.0 };
    let float = HullFloat { columns: vec![column], drag_vertical: 0.5, drag_horizontal: 0.1, slices: None };
    scene.objects = (0..THINGS)
        .map(|i| {
            let mut object = Object { name: format!("thing {i}"), ..thing.clone() };
            object.body.kind = BodyKind::Dynamic;
            object.body.shape = Shape::Box { half: Vec3::splat(0.5) };
            object.body.pose.position = place(i);
            object.body.mass = 100.0;
            object.push = (i % 10 == 0).then_some(push.clone());
            object.float = (i % 10 == 5).then(|| float.clone());
            object
        })
        .collect();
    scene.characters = (0..PEOPLE)
        .map(|i| {
            let value = CharacterDesc { position: place(i), ..person.value };
            Person { name: format!("person {i}"), value, ..person.clone() }
        })
        .collect();
    scene
}

#[test]
fn a_crowd_in_which_nobody_comes_or_goes_costs_next_to_nothing() {
    let mut scene = crowd();
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("crowd");
    std::fs::write(base.with_extension("sea.ron"), "(waves: [])").unwrap();
    scene.sea = Some("crowd.sea.ron".into());
    let path = base.with_extension("scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    let mut sim = Runner::<FakeWorld>::load(&path).unwrap();
    // The quickest of many is the one in which the computer did nothing else.
    let (mut step, mut look) = (f64::INFINITY, f64::INFINITY);
    let time = |least: &mut f64, what: &mut dyn FnMut()| {
        let start = Instant::now();
        what();
        *least = least.min(start.elapsed().as_secs_f64() * 1000.0);
    };
    for _ in 0..600 {
        time(&mut step, &mut || sim.step().unwrap());
        time(&mut look, &mut || {
            sim.bodies().iter().for_each(|id| drop(black_box(sim.physics().body(*id))));
            sim.characters().iter().for_each(|id| drop(black_box(sim.physics().character(*id))));
        });
    }
    println!("{step:.3} ms a step, {:.1} times a look at everything", step / look);
    assert!(step < MOST * look, "{step:.3} ms a step, and {look:.3} for a look at everything");
}
