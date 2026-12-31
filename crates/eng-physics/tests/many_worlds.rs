//! Many worlds alive at once, all stepping at the same moment. See the comment at the top of `vendor/oxijolt/src/world.rs`.

mod common;
use common::*;
use eng_core::*;
use eng_physics::*;
use std::process::{Command, Stdio};
use std::sync::Barrier;
use std::thread;
use std::time::{Duration, Instant};

const INSIDE: &str = "MANY_WORLDS_INSIDE";
const TRIES: usize = 20;

/// A weight on a hook, held by a joint whose load is added up.
fn hanging() -> (World, JointId) {
    let mut world = World::new();
    let hook = body(BodyKind::Static, Layer::World, cuboid(0.5, 0.5, 0.5), at(0.0, 0.0, 0.0), 0.0);
    let hook = world.add_body(&hook).unwrap();
    let weight = world.add_body(&loose(cuboid(0.3, 0.3, 0.3), at(0.0, -2.0, 0.0), 100.0)).unwrap();
    let mut desc = joint_at(&world, [hook, weight], v(0.0, -1.0, 0.0), DVec3::X, JointKind::Ball);
    desc.strength = Some(Strength { pull: 1e9, bend: None });
    let joint = world.add_joint(&desc).unwrap();
    (world, joint)
}

/// Joltc's list of worlds grows when it is looked at while it is full, which it is with 14, 28, 56 and 112 worlds. It only
/// ever grows, so each process has one try at each. Without the lock for that look, every second process died
/// and some hung.
#[test]
fn worlds_step_side_by_side_however_many_there_are() {
    if std::env::var_os(INSIDE).is_some() {
        let mut worlds = Vec::new();
        for count in [14, 28, 56, 112] {
            worlds.resize_with(count, hanging);
            let together = Barrier::new(count);
            thread::scope(|scope| {
                for (world, joint) in &mut worlds {
                    let together = &together;
                    scope.spawn(move || {
                        together.wait();
                        for _ in 0..3 {
                            world.step().unwrap();
                        }
                        assert!(world.joint(*joint).unwrap().held.pull > 0.0);
                    });
                }
            });
        }
        return;
    }
    let mut bad = Vec::new();
    for _ in 0..TRIES {
        let mut again = Command::new(std::env::current_exe().unwrap());
        let mut child = again.env(INSIDE, "1").stdout(Stdio::null()).spawn().unwrap();
        let started = Instant::now();
        // It takes a fifth of a second.
        while child.try_wait().unwrap().is_none() && started.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(5));
        }
        // Does nothing if it is over.
        child.kill().unwrap();
        let end = child.wait().unwrap();
        if !end.success() {
            bad.push(end);
        }
    }
    assert!(bad.is_empty(), "{} of {TRIES} processes died or hung: {bad:?}", bad.len());
}
