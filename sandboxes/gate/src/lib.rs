//! A lever that opens a gate: the smallest game on [`eng_rules`]. All names and numbers are in `scene/gate.game.ron`.

use eng_core::{DT, DVec3};
use eng_input::{Action, PlayerId};
use eng_physics::BodyKind;
use eng_rules::{Loaded, Now, Place, Rules, Told};
use eng_sim::{Event, Name, Scenario, SimApi};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `scene/gate.game.ron`, which says what each of these means.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Game {
    scenario: PathBuf,
    players: Vec<String>,
    lever: String,
    reach: f64,
    press: String,
    gate: String,
    hinge: DVec3,
    axis: DVec3,
    opens: f64,
    takes: f64,
    stays: f64,
}

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    /// The step in which it last began to open.
    since: Option<u64>,
    openings: BTreeMap<Name, u32>,
}

/// Whoever stands near the lever and presses opens the gate, and it closes by itself. While it is open or moves, a press
/// does nothing and isn't counted. If both press in the same step, the first player counts.
///
/// The gate begins to open in the step of the press, and to close `takes + stays` seconds later. Once it is shut, `takes`
/// seconds after that, it can be opened again. All three are whole steps, rounded. Only a single press counts
/// ([`eng_input::Action::Pulse`]), not a key that is held.
///
/// It tells everybody `opens` and `closes`, each in the step in which that begins, with the place of the gate.
pub struct Gate {
    game: Game,
    memory: Memory,
}

fn steps(seconds: f64) -> u64 {
    (seconds / DT).round() as u64
}

impl Gate {
    /// How often this person has opened it.
    pub fn openings(&self, who: Name) -> u32 {
        self.memory.openings.get(&who).copied().unwrap_or(0)
    }

    /// The first player who stands near the lever and presses.
    fn opener(&self, now: &Now) -> Option<Name> {
        (0..self.game.players.len() as u32).map(PlayerId).find_map(|player| {
            let pressed = matches!(now.sim.wanted(player)?.action(&self.game.press), Some(Action::Pulse(_)));
            let name = now.sim.moves(player).filter(|_| pressed)?;
            // Only now, for the first search in a step makes a map of all that is there.
            let lever = self.place(now, &self.game.lever)?;
            let Some(Place::Person(who)) = now.named(name) else { return None };
            let way = now.sim.frame().characters[who].value.position - lever;
            (way.x.hypot(way.z) <= self.game.reach).then_some(name)
        })
    }

    fn place(&self, now: &Now, object: &str) -> Option<DVec3> {
        let Some(Place::Object(at)) = now.called(object) else { return None };
        Some(now.sim.frame().objects[at].value.position)
    }

    fn turn(&self, now: &Now, degrees: f64, text: &str, orders: &mut Vec<Event>, told: &mut Vec<Told>) {
        let Game { ref gate, hinge: about, axis, takes, .. } = self.game;
        orders.push(Event::Turn { at: now.time(), objects: vec![gate.clone()], about, axis, degrees, takes });
        told.push(Told { text: text.into(), player: None, place: self.place(now, gate) });
    }
}

impl Rules for Gate {
    const NAME: &'static str = "gate";
    const NUMBER: u32 = 1;

    /// Every name in the file has to be in the scenario, and the gate something that can swing. An error says what is wrong.
    fn load(file: &Path) -> Result<Loaded<Self>, String> {
        let wrong = |error: String| format!("{}: {error}", file.display());
        let text = std::fs::read_to_string(file).map_err(|error| error.to_string());
        let game =
            text.and_then(|text| ron::from_str::<Game>(&text).map_err(|error| error.to_string())).map_err(wrong)?;
        if !(game.takes > 0.0 && game.stays >= 0.0 && (game.takes + game.stays).is_finite() && game.reach >= 0.0) {
            return Err(wrong("`takes` has to be more than 0, and `stays` and `reach` at least 0".into()));
        }
        if !(game.hinge.is_finite() && game.opens.is_finite() && game.axis.try_normalize().is_some()) {
            return Err(wrong("`hinge` and `opens` have to be finite numbers, and `axis` needs a length".into()));
        }
        let scenario = file.with_file_name(&game.scenario);
        let scene = Scenario::load(&scenario).map_err(|error| error.to_string())?;
        let things = [&game.lever, &game.gate].map(|name| (name, scene.objects.iter().any(|o| o.name == *name)));
        let people = game.players.iter().map(|name| (name, scene.characters.iter().any(|who| who.name == *name)));
        if let Some((name, _)) = things.into_iter().chain(people).find(|(_, there)| !there) {
            return Err(wrong(format!("`{name}` isn't in {}", scenario.display())));
        }
        if scene.objects.iter().any(|o| o.name == game.gate && o.body.kind != BodyKind::Kinematic) {
            return Err(wrong(format!("`{}` has to be `Kinematic` in {} to swing", game.gate, scenario.display())));
        }
        let (players, files) = (game.players.clone(), vec![file.to_owned()]);
        Ok(Loaded { rules: Self { game, memory: Memory::default() }, scenario, files, players, models: Vec::new() })
    }

    fn step(&mut self, now: &Now, orders: &mut Vec<Event>, told: &mut Vec<Told>) {
        let closes = steps(self.game.takes + self.game.stays);
        let age = self.memory.since.map(|since| now.sim.tick() - since);
        if age == Some(closes) {
            self.turn(now, -self.game.opens, "closes", orders, told);
        } else if age.is_none_or(|age| age >= closes + steps(self.game.takes))
            && let Some(who) = self.opener(now)
        {
            self.turn(now, self.game.opens, "opens", orders, told);
            self.memory.since = Some(now.sim.tick());
            *self.memory.openings.entry(who).or_default() += 1;
        }
    }

    fn save(&self) -> Result<String, String> {
        ron::to_string(&self.memory).map_err(|error| error.to_string())
    }

    fn resume(&mut self, state: &str) -> Result<(), String> {
        ron::from_str(state).map(|memory| self.memory = memory).map_err(|error| error.to_string())
    }
}
