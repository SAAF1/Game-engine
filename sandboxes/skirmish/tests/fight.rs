//! Two plain test hulls that fight. The detailed ship is made on request and isn't in the repository.

use eng_core::*;
use eng_sim::*;
use skirmish::{Battle, captain::*, rules::*, write};
use std::path::{Path, PathBuf};

/// A battle of two ships beside each other that give up after `strength` hits.
fn battle(name: &str, strength: u32) -> Battle {
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let naval = own.join("../naval/scenarios");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["test-hull.model.ron", "target-hull.model.ron", "m1_rough.sea.ron"] {
        std::fs::copy(naval.join(file), folder.join(file)).unwrap();
    }
    let mut scene: Scenario = read(&naval.join("volley.scenario.ron")).unwrap();
    for object in &mut scene.objects {
        let helm = Helm {
            at: DVec3::Z * 13.0,
            force: 1.6e6,
            foresight: 8.0,
            most: 3e5,
            reach: 35.0,
            course: vec![(0.0, -1000.0)],
        };
        let force = DVec3::NEG_Z * 2e5;
        object.push = Some(Push { force, at: DVec3::ZERO, sails: None, helm: Some(helm) });
        object.body.motion.linear = DVec3::NEG_Z * 3.0;
    }
    write(&scene, &folder.join("start.scenario.ron")).unwrap();
    let mut rules: Rules = read(&own.join("battles/ordinary.rules.ron")).unwrap();
    rules.strength = strength;
    // These hulls are slow and roll in big waves: good gunners that load fast make it a short fight.
    (rules.gun.aim, rules.gun.error_deg, rules.gun.reload) = ((2.5, 8.0), 0.3, 8.0);
    rules.gun_lost = 1.0;
    rules.ports = [-6.0, -2.0, 2.0, 6.0].map(|z| DVec3::new(7.5, 1.0, z)).into();
    std::fs::write(folder.join("test.rules.ron"), ron::to_string(&rules).unwrap()).unwrap();
    let placed = |name: &str, side, x| Placed { name: name.into(), side, place: (x, 0.0), heading_deg: 0.0 };
    let setup = Setup {
        scene: "start.scenario.ron".into(),
        sea: "m1_rough.sea.ron".into(),
        light: None,
        look: None,
        seed: 3,
        ships: vec![placed("hull", 0, 0.0), placed("target", 1, 85.0)],
        rules: PathBuf::from("test.rules.ron"),
    };
    let file = folder.join("test.battle.ron");
    std::fs::write(&file, ron::to_string(&setup).unwrap()).unwrap();
    Battle::load(&file, 60.0, &folder.join("fought.scenario.ron")).unwrap()
}

#[test]
fn they_fight_until_one_gives_up_and_the_recording_shows_the_same() {
    let mut fought = battle("whole", 6);
    let mut poses = Vec::new();
    while fought.winner().is_none() && fought.sim.time() < 55.0 {
        fought.step().unwrap();
        poses.push(fought.sim.frame().objects.iter().map(|o| o.value).collect::<Vec<_>>());
    }
    let winner = fought.winner().expect("nobody gave up in 55 s");
    let loser = &fought.ships[1 - winner];
    assert!(loser.hits >= 6 && loser.fired > 0, "{} hits, {} fired", loser.hits, loser.fired);
    assert!(loser.guns_left() < 8);

    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("whole/recording.scenario.ron");
    write(&fought.recording(), &file).unwrap();
    let mut again = Sim::load(&file).unwrap();
    for (step, poses) in poses.iter().enumerate() {
        again.step().unwrap();
        let now: Vec<_> = again.frame().objects.iter().map(|o| o.value).collect();
        assert_eq!(&now, poses, "step {step}");
    }
}

/// A player, for example, who only sails away.
struct Leaves;

impl Captain for Leaves {
    fn decide(&mut self, _: &View) -> Wish {
        Wish { way: DVec3::NEG_X, sails: 0.5, target: None }
    }
}

#[test]
fn anybody_can_take_command() {
    let mut battle = battle("command", 1000);
    battle.give_command(0, Box::new(Leaves));
    for _ in 0..40 * 60 {
        battle.step().unwrap();
    }
    assert_eq!(battle.ships[0].fired, 0);
    assert!(battle.ships[1].fired > 0);
    let seen = battle.seen();
    assert!(seen[0].ahead.x < -0.3, "{}", seen[0].ahead);
}
