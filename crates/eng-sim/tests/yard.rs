//! `yard.scenario.ron`: everything that hangs together, from a gate to a cart with a weight on a rope.

mod common;

use common::*;
use eng_core::*;
use eng_physics::JointKind;
use eng_sim::*;

fn yard() -> Sim {
    Sim::load(&scenario("yard.scenario.ron")).unwrap()
}

fn place(sim: &Sim, name: &str) -> Pose {
    sim.frame().objects.iter().find(|object| object.name == name).unwrap_or_else(|| panic!("no {name}")).value
}

#[test]
fn look() {
    let mut sim = yard();
    while sim.time() < 21.95 {
        sim.step().unwrap();
        for b in &sim.frame().broken {
            println!("{:.2} {b:?}", sim.time());
        }
        if sim.tick() % 30 == 0 {
            let p = |n: &str| {
                sim.frame().objects.iter().find(|o| o.name == n).map(|o| o.value.position).unwrap_or_default()
            };
            let open = |n: &str| sim.frame().joints.iter().position(|j| j.text == n).map(|i| sim.frame().strained[i]);
            println!(
                "{:.1} cart {:.2} weight {:.2} w4 {:.2} walker {:.2} gate {:?} shelf {:?} {:?} line {:?} n {}",
                sim.time(),
                p("cart"),
                p("weight"),
                p("wheel 4"),
                sim.frame().characters[0].value.position,
                open("gate hinge").map(|s| s.open.to_degrees()),
                open("shelf left").map(|s| s.held),
                p("shelf"),
                open("line").map(|s| s.held.pull),
                sim.frame().joints.len()
            );
        }
    }
}
