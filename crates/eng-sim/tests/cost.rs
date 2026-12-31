//! What the simulation's own lists cost with a crowd, while nobody comes or goes and while many do.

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
/// So many come, and as many go, in one busy step.
const COME: usize = 100;
/// What was approved, in looks at everybody and everything, so it holds on a slow computer too: a look took 0.15 ms when
/// this was measured. A step on physics that does next to nothing took 4.0 looks before anything could come and go, and may
/// take 0.1 ms more. A plain search in every loop took 11.5.
const IDLE: f64 = 4.0 + 0.1 / 0.15;
/// 0.5 ms more for a step in which so many come and go.
const BUSY: f64 = 0.5 / 0.15;

/// Every tenth thing floats, and every tenth is pushed.
fn crowd() -> Scenario {
    let scenarios = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut scene = Scenario::load(&scenarios.join("land.scenario.ron")).unwrap();
    scene.events.clear();
    scene.duration = 60.0;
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

fn time(least: &mut f64, what: &mut dyn FnMut()) {
    let start = Instant::now();
    what();
    // The quickest of many is the one in which the computer did nothing else.
    *least = least.min(start.elapsed().as_secs_f64() * 1000.0);
}

fn look(sim: &Runner<FakeWorld>) {
    sim.bodies().iter().for_each(|id| drop(black_box(sim.physics().body(*id))));
    sim.characters().iter().for_each(|id| drop(black_box(sim.physics().character(*id))));
}

fn load(name: &str) -> Runner<FakeWorld> {
    let mut scene = crowd();
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(base.with_extension("sea.ron"), "(waves: [])").unwrap();
    scene.sea = Some(format!("{name}.sea.ron").into());
    let path = base.with_extension("scenario.ron");
    std::fs::write(&path, ron::to_string(&scene).unwrap()).unwrap();
    Runner::load(&path).unwrap()
}

#[test]
fn a_crowd_costs_next_to_nothing_and_whoever_comes_or_goes_little() {
    // Whatever else the computer does can only make it slower, so once is enough.
    assert!((0..5).any(|_| fits()), "over what it may cost, five times");
}

fn fits() -> bool {
    let mut sim = load("crowd");
    let (mut idle, mut busy, mut least) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    for _ in 0..600 {
        time(&mut idle, &mut || sim.step().unwrap());
        time(&mut least, &mut || look(&sim));
    }
    let crate_ = Object { name: String::new(), push: None, float: None, ..sim.scenario().objects[1].clone() };
    for round in 0..300_i32 {
        let at = sim.time();
        let come = (0..COME).map(|i| Event::Add {
            at,
            object: Object { name: format!("crate {round} {i}"), ..crate_.clone() }.into(),
            joints: vec![],
        });
        let go =
            (0..COME).map(|i| Event::Vanish { at, object: format!("crate {} {i}", round - 1).into(), drop: false });
        let orders: Vec<_> = go.filter(|_| round > 0).chain(come).collect();
        let mut orders = Some(orders);
        let mut both = || {
            orders.take().into_iter().flatten().for_each(|order| sim.order(order).unwrap());
            sim.step().unwrap();
        };
        // In the first round nothing goes yet.
        let mut first = f64::INFINITY;
        time(if round > 0 { &mut busy } else { &mut first }, &mut both);
        assert!(sim.answers().iter().all(|answer| matches!(answer, Answer::Done | Answer::Added(_))));
        assert_eq!(sim.frame().objects.len(), THINGS + COME);
        time(&mut least, &mut || look(&sim));
    }
    let more = busy - idle;
    let looks = |ms: f64| ms / least;
    println!(
        "{idle:.3} ms a step, {:.1} looks. {COME} that come and {COME} that go: {more:.3} ms more, {:.1} looks. A look \
         at everybody takes {least:.3} ms",
        looks(idle),
        looks(more)
    );
    looks(idle) < IDLE && looks(more) < BUSY
}
