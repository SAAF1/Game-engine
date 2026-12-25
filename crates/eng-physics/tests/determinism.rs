mod common;
use common::*;
use eng_core::*;
use eng_physics::*;

/// Every bit of everything that can be read out, over a run that uses most of the crate.
fn run() -> Vec<String> {
    let mut world = World::new();
    let deck = world.add_body(&test_hull(BodyKind::Kinematic)).unwrap();
    let mut crates = add_crates(&mut world);
    let desc = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::new(0.0, 0.0, 3.0) };
    let person = world.add_character(&desc).unwrap();
    world
        .set_character_input(person, CharacterInput { walk: DVec3::new(0.0, 0.0, -1.4), ..Default::default() })
        .unwrap();
    let mut log = Vec::new();
    for tick in 1..=600 {
        world.move_kinematic(deck, rolling(f64::from(tick) * DT)).unwrap();
        if tick == 100 {
            world.remove_body(crates.remove(4)).unwrap();
            crates.push(world.add_body(&ball(DVec3::new(-5.0, 1.0, 0.0), DVec3::X * 100.0)).unwrap());
        }
        world.step().unwrap();
        // `Debug` prints floats exactly.
        let states: Vec<_> = crates.iter().map(|id| world.body(*id).unwrap()).collect();
        log.push(format!("{states:?} {:?} {:?}", world.character(person).unwrap(), world.contacts()));
    }
    log
}

#[test]
fn the_same_inputs_give_the_same_run() {
    let (a, b) = (run(), run());
    let different = a.iter().zip(&b).position(|(a, b)| a != b);
    assert_eq!(different, None, "the runs differ from this step on");
}
