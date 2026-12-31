use super::*;
use eng_core::DVec3;
use eng_sim::{Part, Sim, SimApi};

/// `name` keeps tests apart that run side by side.
fn load(scene: Scene, name: &str) -> Sim {
    let folder = std::env::temp_dir().join(format!("parts-{}-{name}", std::process::id()));
    let sim = scene.load(&folder);
    let wrote = std::fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_some());
    let _ = std::fs::remove_dir_all(&folder);
    let sim = sim.unwrap_or_else(|why| panic!("{scene:?}: {why}"));
    assert!(wrote, "{scene:?} wrote nothing into its folder");
    sim
}

/// The objects that hold loose water.
fn tanks(sim: &Sim) -> Vec<String> {
    sim.scenario().objects.iter().filter(|o| o.loose.is_some()).map(|o| o.name.clone()).collect()
}

/// How many people were told to do something. All others rest after half a second.
fn busy(sim: &Sim) -> usize {
    let walks = |walk: DVec3| walk.x != 0.0 || walk.z != 0.0;
    let inputs = sim.inputs().iter();
    inputs.filter(|input| walks(input.walk) || input.climb.is_some() || input.height.is_some()).count()
}

/// Within the 5% of the plan, over all these runs of equal length. Give it several steps, for other programs run too.
fn adds_up(runs: &[Measured]) {
    for run in runs {
        let names: Vec<Part> = run.parts.iter().map(|(part, _)| *part).collect();
        assert_eq!(names, Part::ALL);
    }
    let sum: f64 = runs.iter().flat_map(|run| &run.parts).map(|(_, ms)| ms).sum();
    let whole: f64 = runs.iter().map(|run| run.step_ms).sum();
    assert!((0.95..1.001).contains(&(sum / whole)), "the parts take {sum} ms and the steps {whole} ms");
}

fn ms(run: &Measured, which: Part) -> f64 {
    run.parts.iter().filter(|(part, _)| *part == which).map(|(_, ms)| ms).sum()
}

#[test]
fn the_battle_is_four_ships_in_a_storm_and_nearly_all_have_nothing_to_do() {
    let mut sim = load(Scene::Battle, "battle");
    assert_eq!(tanks(&sim).len(), 4);
    assert!(sim.sea().is_some_and(|sea| sea.wind.is_some() || !sea.waves.is_empty()));
    let run = measure(&mut sim, 4, 0, true).unwrap();
    assert_eq!((run.people, sim.frame().characters.len()), (3200, 3200));
    assert!(busy(&sim) <= 200, "{} were told to do something", busy(&sim));
    // Each of the 544 hull columns asks at least twice. The sum of all steps, or one ship alone, would be far off.
    assert!((900.0..20_000.0).contains(&run.asked), "{} questions a step", run.asked);
    adds_up(&[run]);
}

#[test]
fn everyone_is_awake_and_stays_so() {
    let mut sim = load(Scene::Awake, "awake");
    assert_eq!(tanks(&sim).len(), 4);
    assert!(sim.sea().is_some());
    let run = measure(&mut sim, 20, 15, true).unwrap();
    assert_eq!((run.people, run.awake), (3200, 3200.0));
    // Too few steps to see somebody fall asleep. Only who has something to do never does.
    assert_eq!(busy(&sim), 3200);
    adds_up(&[run]);
}

#[test]
fn four_flooded_ships_play_the_same_with_and_without_the_stopwatch() {
    let mut sim = load(Scene::Flooded, "flooded");
    let ships = tanks(&sim);
    assert_eq!(ships.len(), 4);
    assert!(sim.sea().is_some());
    let full = 16_000..=17_800;
    for ship in &ships {
        let pieces = sim.loose(ship).unwrap().pieces().len();
        assert!(full.contains(&pieces), "{pieces} pieces in {ship}, not about 16,900");
    }
    let run = measure(&mut sim, 5, 1, true).unwrap();
    let loose = ms(&run, Part::Loose);
    assert!(Part::ALL.iter().all(|part| ms(&run, *part) <= loose), "water takes longest here: {:?}", run.parts);
    adds_up(&[run]);

    // The mean of one step is that step.
    let last = measure(&mut sim, 3, 2, true).unwrap();
    assert_eq!(last.asked, sim.parts().unwrap().asked as f64);
    let mut names: Vec<_> = last.pieces.iter().map(|(name, _)| name.clone()).collect();
    names.sort();
    let mut sorted = ships.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    for (ship, pieces) in &last.pieces {
        assert_eq!(*pieces, sim.loose(ship).unwrap().pieces().len() as f64, "{ship}");
        assert!(full.contains(&(*pieces as usize)), "{pieces} pieces are left in {ship}");
    }
    assert_eq!(last.fingerprint, sim.fingerprint().unwrap());

    let mut plain = load(Scene::Flooded, "flooded_plain");
    let plain = measure(&mut plain, 8, 0, false).unwrap();
    assert!(plain.parts.is_empty() && plain.asked == 0.0 && plain.step_ms > 0.0);
    assert_eq!(plain.fingerprint, last.fingerprint);
}

/// All 25 seconds, for the plan doesn't say when the wall falls.
#[test]
fn on_land_a_thousand_walk_beside_a_wall_that_falls() {
    let mut sim = load(Scene::Land, "land");
    assert!(sim.sea().is_none() && tanks(&sim).is_empty());
    let start = sim.frame().clone();
    let mut walked = vec![0.0; start.characters.len()];
    let mut before = start.characters.clone();
    let mut runs = Vec::new();
    // Half a second at a time, so that it counts too if they walk to and fro.
    for part in 0..50 {
        let run = measure(&mut sim, 30, 0, true).unwrap();
        assert_eq!((run.people, run.asked, run.pieces.len()), (1000, 0.0, 0));
        // The first steps are for getting onto their feet.
        assert!(part == 0 || run.awake >= 950.0, "{} are awake after {part} half seconds", run.awake);
        runs.push(run);
        let now = &sim.frame().characters;
        for ((way, old), new) in walked.iter_mut().zip(&before).zip(now) {
            *way += (new.value.position - old.value.position).with_y(0.0).length();
        }
        before.clone_from(now);
    }
    adds_up(&runs);
    let all = |part| runs.iter().map(|run| ms(run, part)).sum::<f64>();
    assert!(all(Part::People) > all(Part::Hulls) + all(Part::Loose), "people take longest here");
    let far = walked.iter().filter(|way| **way > 5.0).count();
    assert!(far >= 950, "only {far} of 1000 walked");

    let fell = start.objects.iter().zip(&sim.frame().objects).filter(|(old, new)| {
        let tipped = old.value.rotation.angle_between(new.value.rotation).to_degrees() > 45.0;
        tipped || new.value.position.y < old.value.position.y - 0.5
    });
    let beside = |at: DVec3| start.characters.iter().any(|person| person.value.position.distance(at) < 10.0);
    let fell: Vec<_> = fell.map(|(old, _)| old.value.position).collect();
    assert!(!fell.is_empty(), "nothing fell");
    assert!(fell.into_iter().any(beside), "it fell where nobody is");
}
