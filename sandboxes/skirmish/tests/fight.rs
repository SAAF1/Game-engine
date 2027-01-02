//! Two plain test hulls that fight. The detailed ship is made on request and isn't in the repository.

mod old;

use eng_core::*;
use eng_rules::Ruled;
use eng_sim::*;
use serde::{Deserialize, Serialize};
use skirmish::{Battle, captain::*, prepare, rules::*, write};
use std::path::{Path, PathBuf};

/// The files of a battle of two ships beside each other that give up after `strength` hits.
fn files(name: &str, strength: u32) -> PathBuf {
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
    file
}

fn battle<C>(file: &Path) -> Ruled<Battle<C>>
where
    Battle<C>: eng_rules::Rules,
{
    Ruled::load(&prepare(file, 60.0, &file.with_file_name("fought.scenario.ron")).unwrap()).unwrap()
}

fn poses(sim: &Sim) -> Vec<Pose> {
    sim.frame().objects.iter().map(|object| object.value).collect()
}

#[test]
fn they_fight_until_one_gives_up_and_the_recording_shows_the_same() {
    let mut fought = battle::<Plain>(&files("whole", 6));
    let mut all = Vec::new();
    while fought.rules().winner().is_none() && fought.sim().time() < 55.0 {
        fought.step().unwrap();
        all.push(poses(fought.sim()));
    }
    let fight = fought.rules();
    let winner = fight.winner().expect("nobody gave up in 55 s");
    let loser = &fight.ships[1 - winner];
    assert!(loser.hits >= 6 && loser.fired > 0, "{} hits, {} fired", loser.hits, loser.fired);
    assert!(loser.guns_left() < 8);
    assert!(fought.missed().is_empty());

    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("whole/recording.scenario.ron");
    write(&fight.recording(fought.sim()), &file).unwrap();
    let mut again = Sim::load(&file).unwrap();
    for (step, all) in all.iter().enumerate() {
        again.step().unwrap();
        assert_eq!(&poses(&again), all, "step {step}");
    }
}

/// Saved and loaded again every 500 steps, on top of it.
#[test]
fn it_goes_as_it_did_before_battles_were_rules() {
    let file = files("old", 6);
    let mut before = old::Battle::load(&file, 60.0, &file.with_file_name("before.scenario.ron")).unwrap();
    let mut now = battle::<Plain>(&file);
    for step in 1..=3300 {
        before.step().unwrap();
        now.step().unwrap();
        assert_eq!(format!("{:?}", before.sim.frame()), format!("{:?}", now.sim().frame()), "step {step}");
        if step % 500 == 0 {
            let (resumed, exact) =
                Ruled::resume(&file.with_file_name("fought.game.ron"), &now.save().unwrap()).unwrap();
            assert!(exact);
            now = resumed;
        }
    }
    // What the last step brought, the rules only see before the next.
    now.step().unwrap();
    let (old, new) = (&before.orders, &now.rules().orders);
    assert!(old.len() > 50, "{}", old.len());
    assert_eq!(format!("{old:?}"), format!("{:?}", &new[..old.len()]));
    let (old, new) = (&before.ships, &now.rules().ships);
    for (old, new) in old.iter().zip(new) {
        assert_eq!((old.hits, old.fired, old.beaten_at), (new.hits, new.fired, new.beaten_at));
    }
}

/// A player, for example, commands the first ship and only sails away.
#[derive(Default, Serialize, Deserialize)]
struct FirstLeaves(Plain);

impl Captain for FirstLeaves {
    fn decide(&mut self, view: &View) -> Wish {
        match view.own {
            0 => Wish { way: DVec3::NEG_X, sails: 0.5, target: None },
            _ => self.0.decide(view),
        }
    }
}

#[test]
fn anybody_can_take_command() {
    let mut battle = battle::<FirstLeaves>(&files("command", 1000));
    for _ in 0..40 * 60 {
        battle.step().unwrap();
    }
    let fight = battle.rules();
    assert_eq!(fight.ships[0].fired, 0);
    assert!(fight.ships[1].fired > 0);
    let seen = fight.seen(battle.sim());
    assert!(seen[0].ahead.x < -0.3, "{}", seen[0].ahead);
}
