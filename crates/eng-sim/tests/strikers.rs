//! What strikes as a body of its own, through what physics reports. Whatever strikes whatever, one sum holds after every
//! step: what the striker loses is what the struck things get, once, and nothing flies off much faster than it came.

mod common;
#[path = "common/walls.rs"]
mod walls;

use eng_core::{DVec3, Pose};
use eng_physics::{BodyKind, BodyState, Shape};
use eng_sim::{Object, Sim, SimApi};
use std::{fmt::Write, path::PathBuf};
use walls::*;

/// A box that flies along -z.
#[derive(Clone, Copy, Debug)]
struct Striker {
    half: DVec3,
    mass: f64,
    speed: f64,
    /// Its middle, above the ground.
    up: f64,
    /// Between its front and what it strikes, m.
    gap: f64,
}

const CAR: DVec3 = DVec3::new(0.9, 0.25, 2.0);

fn car(speed: f64, up: f64, gap: f64) -> Striker {
    Striker { half: CAR, mass: 1300.0, speed, up, gap }
}

fn slab() -> String {
    let piece = |name: &str, x: f64| {
        let solid = format!("((position: ({x}, 0, -0.1), rotation: (0, 0, 0, 1)), Box(half: (0.5, 0.5, 0.1)))");
        format!("(name: {name:?}, of: \"oak\", solid: [{solid}], grain: Some((1, 0, 0))),")
    };
    let face = "at: (0, 0, -0.1), toward: (1, 0, 0), area: 0.2, pull: 1e7, slide: 1e7";
    let joint = format!("(a: \"a\", b: \"b\", by: \"glue\", {face})");
    format!("(pieces: [{}{}], fastenings: [{joint}])", piece("a", -0.5), piece("b", 0.5))
}

/// Momentum along -z, N s, and energy of motion, J.
fn sums(states: &[BodyState]) -> (f64, f64) {
    states.iter().fold((0.0, 0.0), |(push, energy), state| {
        let (mass, speed) = (state.mass.unwrap_or(0.0), state.motion.linear);
        (push - mass * speed.z, energy + mass * speed.length_squared() / 2.0)
    })
}

struct Ends {
    /// Of the striker once it is through, m/s.
    speed: f64,
    out: usize,
    wrong: String,
}

/// What it strikes, and the striker on its way. With the scenario file.
fn stand_before(test: &str, list: &str, loose: bool, by: Striker) -> (Sim, PathBuf) {
    let Striker { half, mass, speed, up, gap } = by;
    // What is loose is high up, so that no ground takes part.
    let place = Pose { position: PLACE.position + DVec3::Y * if loose { 20.0 } else { 0.0 }, ..PLACE };
    stand_at(test, list, place, |scene| {
        let mut runs = Object { name: "runs".into(), ..scene.objects[1].clone() };
        runs.body.shape = Shape::Box { half: half.as_vec3() };
        runs.body.mass = mass;
        runs.body.motion.linear = DVec3::NEG_Z * speed;
        runs.body.pose = Pose { position: place.position + DVec3::new(0.0, up, half.z + gap), ..place };
        scene.objects.push(runs);
        if loose {
            let it = scene.objects.iter_mut().find(|object| object.name == "it").unwrap();
            it.body.kind = BodyKind::Dynamic;
        }
    })
}

/// Lets it strike, and looks at the whole sum after every step.
fn run(test: &str, list: &str, loose: bool, by: Striker) -> Ends {
    let Striker { mass, speed, .. } = by;
    let (mut sim, _) = stand_before(test, list, loose, by);
    let all = |sim: &Sim| -> Vec<(String, BodyState)> {
        let more = if loose { vec!["it".to_string()] } else { vec![] };
        let names = ["runs".to_string()]
            .into_iter()
            .chain(more)
            .chain(self::loose(sim).into_iter().filter(|name| name != "runs"));
        names.map(|name| (name.clone(), state(sim, &name))).collect()
    };
    let (had, brought) = (mass * speed, mass * speed * speed / 2.0);
    let (mut wrong, mut through) = (String::new(), 0.0);
    for step in 0..40 {
        if let Err(error) = sim.step() {
            writeln!(wrong, "step {step}: {error}").unwrap();
            break;
        }
        let now = all(&sim);
        // Later it drags what it broke over the ground.
        if step == 12 {
            through = -now[0].1.motion.linear.z;
        }
        let states: Vec<_> = now.iter().map(|(_, state)| *state).collect();
        let (push, energy) = sums(&states);
        // Falling gives them some more.
        let falls = 9.81 * f64::from(step + 1) / 60.0;
        let weight = states.iter().map(|state| state.mass.unwrap_or(0.0)).sum::<f64>();
        let fell = weight * (9.81 * 2.0 + falls * falls / 2.0);
        let fastest =
            now.iter().map(|(name, state)| (state.motion.linear.length(), name)).max_by(|a, b| a.0.total_cmp(&b.0));
        let (fastest, who) = fastest.unwrap();
        // Later a splinter can be caught between the car and the ground and jump out, as a pip between two fingers. That is
        // physics alone. From something far heavier nothing can bounce off faster than twice as fast.
        if fastest > if step < 12 { 1.25 * speed + 3.0 } else { 2.0 * speed } {
            writeln!(wrong, "step {step}: {who} flies at {fastest:.1}").unwrap();
        }
        // What was struck gets its push with the next step.
        if push > 1.01 * had || loose && step % 10 == 9 && push < 0.99 * had {
            writeln!(wrong, "step {step}: {push:.0} N s of {had:.0}").unwrap();
        }
        if energy > brought * 1.01 + fell {
            writeln!(wrong, "step {step}: {energy:.0} J of {brought:.0}").unwrap();
        }
    }
    Ends { speed: through, out: out(&sim).len(), wrong }
}

fn check(what: &str, list: &str, loose: bool, all: impl IntoIterator<Item = Striker>) -> Vec<(Striker, Ends)> {
    let mut wrong = String::new();
    let mut ends = Vec::new();
    for (i, by) in all.into_iter().enumerate() {
        let end = run(&format!("strikers-{what}-{i}"), list, loose, by);
        println!("{what}: {} m/s, {} up, {:.2} away: {:.1} left, {} out", by.speed, by.up, by.gap, end.speed, end.out);
        let first: Vec<_> = end.wrong.lines().take(3).collect();
        if !first.is_empty() {
            writeln!(wrong, "{what} {} m/s, {} up, {:.2} away: {first:#?}", by.speed, by.up, by.gap).unwrap();
        }
        ends.push((by, end));
    }
    assert!(wrong.is_empty(), "{wrong}");
    ends
}

fn cars() -> Vec<Striker> {
    let speeds = [10.0, 15.0, 20.0, 25.0, 30.0, 40.0];
    let places = [(0.3, 0.0), (0.3, 0.25), (0.3, 0.5), (0.3, 0.75), (0.9, 0.5)];
    let at = |speed: f64| places.map(|(up, part)| car(speed, up, (part + 0.01) * speed / 60.0));
    speeds.into_iter().flat_map(at).collect()
}

#[test]
fn a_car_goes_through_a_fence() {
    check("fence", &fence(), false, cars());
}

#[test]
fn a_car_goes_through_a_brick_wall() {
    for leaves in [1, 2] {
        let ends = check(&format!("wall{leaves}"), &Wall::brick(leaves).list(1.0), false, cars());
        for (by, end) in ends {
            // As `docs/research/breaking/expected-wall.ron` says for the thick wall.
            if leaves == 2 && by.speed == 20.0 {
                assert!((10.0..=15.8).contains(&end.speed), "{by:?}: {:.1} m/s left", end.speed);
            }
            assert!(end.speed > 0.0 && end.speed < by.speed && end.out > 0, "{by:?}: {:.1} m/s left", end.speed);
        }
    }
}

/// Also if it is saved just before the hit, in it and after it.
#[test]
fn a_car_ends_the_same_twice_and_after_a_save() {
    for (name, list) in [("fence", fence()), ("wall", Wall::brick(2).list(1.0))] {
        let run = || stand_before(&format!("strikers-same-{name}"), &list, false, car(20.0, 0.3, 1.0));
        let ((mut one, path), (mut two, _)) = (run(), run());
        let mut saves = Vec::new();
        for step in 0..80 {
            if [1, 2, 3, 4, 5, 6, 7, 20].contains(&step) {
                saves.push((step, one.save().unwrap()));
            }
            one.step().unwrap();
            two.step().unwrap();
        }
        assert!(!out(&one).is_empty());
        let end = one.save().unwrap();
        assert!(two.save().unwrap() == end, "{name}: twice isn't the same");
        for (step, text) in saves {
            let mut resumed = Sim::resume(&path, &text).unwrap();
            assert!(resumed.exact, "{name}: saved at step {step}");
            (step..80).for_each(|_| resumed.sim.step().unwrap());
            assert!(resumed.sim.save().unwrap() == end, "{name}: saved at step {step}");
        }
    }
}

#[test]
fn a_loose_thing_gets_the_push_once() {
    let crate_of = |mass: f64, speed: f64| Striker { half: DVec3::splat(0.2), mass, speed, up: 0.0, gap: 0.05 };
    let all = [(50.0, 6.0), (50.0, 12.0), (5.0, 6.0), (500.0, 6.0), (500.0, 20.0)];
    check("slab", &slab(), true, all.map(|(mass, speed)| crate_of(mass, speed)));
}
