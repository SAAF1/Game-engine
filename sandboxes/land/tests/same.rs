//! The scene sounds the same, to the last bit, as before hearing moved into the engine. `Old` is a copy of what
//! `land::Play` was until then, and uses nothing that is newer.

use eng_audio::{Bank, Foley, Listener, Physical, Player, Weather};
use eng_core::*;
use eng_env::{Climate, Environment};
use eng_physics::PhysicsApi;
use eng_sim::{Sim, SimApi};
use std::collections::BTreeMap;
use std::path::Path;

const EARS: f64 = 0.94;
/// Values of both ears in one step.
const STEP: usize = 1600;

struct Old {
    sim: Sim,
    player: Player,
    environment: Environment,
    foley: Foley,
}

impl Old {
    fn load(folder: &Path) -> Self {
        let bank = Bank::load(&folder.join("land.sounds.ron")).unwrap();
        let sim = Sim::load(&folder.join("land.scenario.ron")).unwrap();
        let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap();
        let climate = Climate::from_ron(&read("land.weather.ron")).unwrap();
        let mut surfaces: BTreeMap<String, String> = ron::from_str(&read("land.surfaces.ron")).unwrap();
        let mut foley = Foley::new(&bank);
        for (object, body) in sim.scenario().objects.iter().zip(sim.bodies()) {
            foley.made_of(*body, &surfaces.remove(&object.name).unwrap()).unwrap();
        }
        assert!(surfaces.is_empty());
        let environment = Environment::new(climate, sim.scenario().seed).unwrap();
        Self { player: Player::record(bank).unwrap(), sim, environment, foley }
    }

    fn step(&mut self, rotation: DQuat) {
        self.sim.step().unwrap();
        let world = self.sim.physics();
        let events = self.foley.listen(world, self.sim.characters(), self.sim.tick());
        let me = world.character(self.sim.characters()[0]).unwrap();
        let position = me.position + DVec3::Y * EARS * me.height;
        let moment = self.environment.at(self.sim.frame().time);
        let air = moment.wind(position, me.position.y, 0.2) - me.velocity;
        let weather = Weather { wind: air.length(), rain_mm_h: moment.weather(position, me.position.y).rain_mm_h };
        let space = Physical { world, ignore: &[] };
        self.player.step(&Listener { position, rotation }, &events, &weather, &space).unwrap();
    }
}

#[test]
fn the_whole_scene_sounds_the_same_as_before() {
    let mut old = Old::load(&land::folder());
    let mut new = land::Play::load(&land::folder()).unwrap();
    let steps = new.steps();
    let mut most = 0;
    for step in 0..steps {
        let time = step as f64 * DT;
        // They look all round, and up and down.
        let rotation = DQuat::from_rotation_y(0.7 * time) * DQuat::from_rotation_x(0.4 * (1.3 * time).sin());
        old.step(rotation);
        new.step(rotation).unwrap();
        most = most.max(old.player.playing());
    }
    assert_eq!(old.sim.tick(), new.sim.tick());
    let (before, now) = (old.player.recording(), new.player().recording());
    assert_eq!([before.len(), now.len()], [steps as usize * STEP; 2]);
    let other = before.iter().zip(now).position(|(a, b)| a.to_bits() != b.to_bits());
    let first = other.map(|i| (i / STEP, before[i], now[i]));
    assert!(first.is_none(), "the first other value (step, before, now): {first:?}");
    // Two silent runs would be the same too, and wind alone would hide that steps and hits are missing.
    let loudest = now.iter().fold(0.0f32, |most, v| most.max(v.abs()));
    assert!(most > 0 && loudest > 1e-3, "at most {most} sounds at once, the loudest value is {loudest}");
}
