//! Small rules for the tests, and what happens to them. A gate swings open when a player presses "use", and shuts when a
//! timer runs out. While a player holds "throw", a ball flies now and then, by chance.

use eng_core::*;
use eng_input::{Action, Command, Look, PlayerId};
use eng_physics::{BodyDesc, BodyKind, CharacterDesc, Shape};
use eng_rules::*;
use eng_sim::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// So long are the runs, in steps.
pub const END: u64 = 400;
/// In which steps player 0 and player 1 press "use". 99 and 139 come just before a save, 180 and 300 wait in one.
pub const USE: [&[u64]; 2] = [&[12, 99, 180, 181, 300], &[12, 139, 310]];
/// From which step until before which one they hold "throw".
pub const THROW: [(u64, u64); 2] = [(60, 140), (200, 260)];
/// The line round which the gate swings.
pub const HINGE: DVec3 = DVec3::new(5.0, 1.0, 1.0);

/// Kinds of [`Gate`]. The first is as it should be, the next three are faults on purpose.
pub const FINE: u8 = 0;
/// The timer isn't in what they save.
pub const NO_TIMER: u8 = 1;
/// A press is carried over, and so counted again in the next step.
pub const TWICE: u8 = 2;
/// Chance also hangs on a number that goes on from run to run, as a clock does.
pub const CLOCK: u8 = 3;
/// Other rules, and a later number of the same.
pub const OTHERS: u8 = 4;
pub const LATER: u8 = 5;

static CLOCK_NOW: AtomicU64 = AtomicU64::new(0);

/// The game's own file.
#[derive(Serialize, Deserialize)]
pub struct Game {
    scenario: PathBuf,
    words: PathBuf,
    pub players: Vec<String>,
    pub models: Vec<String>,
    pub degrees: f64,
    seed: u64,
    /// In this step they also turn what is called this.
    pub also: Vec<(u64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    /// Steps until the gate shuts, 0 while it is shut.
    pub timer: u64,
    chance: u64,
    /// For each player: how often "use" was pressed, and for how many steps "throw" was held.
    pub presses: [u64; 2],
    pub held: [u64; 2],
    /// The answers that came last, and the balls that they named.
    pub seen: Vec<String>,
    balls: Vec<Name>,
}

pub struct Gate<const KIND: u8> {
    game: Game,
    words: String,
    pub memory: Memory,
    pressed: [bool; 2],
    /// All there ever was, by its lasting name: its everyday name, and where [`Now::named`] and [`Now::called`] find it.
    pub looks: BTreeMap<Name, (String, Option<Place>, Option<Place>)>,
}

impl<const KIND: u8> Gate<KIND> {
    fn below(&mut self, limit: u64) -> u64 {
        let now = if KIND == CLOCK { CLOCK_NOW.fetch_add(1, Ordering::Relaxed) } else { 0 };
        let chance = &mut self.memory.chance;
        *chance = chance.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((*chance >> 33) + now) % limit
    }
}

pub fn turn(at: f64, object: &str, degrees: f64) -> Event {
    Event::Turn { at, objects: vec![object.into()], about: HINGE, axis: DVec3::Y, degrees, takes: 0.3 }
}

pub fn throw(at: f64, from: &str, speed: f64) -> Event {
    let (offset, direction) = (DVec3::Y * 0.8, DVec3::new(0.6, 1.0, -0.2));
    Event::Launch { at, from: from.into(), offset, direction, speed, radius: 0.1, mass: 2.0 }
}

impl<const KIND: u8> Rules for Gate<KIND> {
    const NAME: &'static str = if KIND == OTHERS { "others" } else { "swinging gate" };
    const NUMBER: u32 = if KIND == LATER { 8 } else { 7 };

    fn load(file: &Path) -> Result<Loaded<Self>, String> {
        let read = |file: &Path| std::fs::read_to_string(file).map_err(|e| format!("can't read a file: {e}"));
        let game: Game = ron::from_str(&read(file)?).map_err(|e| e.to_string())?;
        let words_file = file.with_file_name(&game.words);
        let words = read(&words_file)?;
        let (players, models) = (game.players.clone(), game.models.clone());
        let (scenario, files) = (file.with_file_name(&game.scenario), vec![file.into(), words_file]);
        let memory = Memory { chance: game.seed, ..Memory::default() };
        let rules = Self { game, words, memory, pressed: [false; 2], looks: BTreeMap::new() };
        Ok(Loaded { rules, scenario, files, players, models })
    }

    fn step(&mut self, now: &Now, orders: &mut Vec<Event>, told: &mut Vec<Told>) {
        assert!(orders.is_empty() && told.is_empty());
        let (at, degrees) = (now.time(), self.game.degrees);
        self.looks.entry(Name::made("nobody")).or_default().0 = "nobody".into();
        for entry in now.sim.register().entries() {
            self.looks.entry(entry.name).or_default().0 = entry.text.clone();
        }
        for (name, (text, named, called)) in &mut self.looks {
            (*named, *called) = (now.named(*name), now.called(text));
        }
        self.memory.seen = now.answers.iter().map(|answer| format!("{answer:?}")).collect();
        self.memory.balls.extend(now.answers.iter().filter_map(|answer| match answer {
            Answer::Added(name) => Some(*name),
            _ => None,
        }));
        let also = self.game.also.iter().filter(|(step, _)| *step == now.sim.tick());
        orders.extend(also.map(|(_, name)| turn(at, name, degrees)));
        for player in 0..2 {
            let Some(wanted) = now.sim.wanted(PlayerId(player as u32)) else { continue };
            let again = std::mem::take(&mut self.pressed[player]) && KIND == TWICE;
            if wanted.action("use").is_some() {
                self.pressed[player] = true;
                let name = now.sim.moves(PlayerId(player as u32));
                let place = name.and_then(|name| now.named(name)).and_then(|who| match who {
                    Place::Person(at) => Some(now.sim.frame().characters[at].value.position),
                    Place::Object(_) => None,
                });
                let text = format!("{} {}", self.words, self.memory.presses[player] + 1);
                told.push(Told { text, player: Some(PlayerId(player as u32)), place });
                if self.memory.timer == 0 {
                    orders.push(turn(at, "gate", degrees));
                    self.memory.timer = 30 + self.below(20);
                }
            }
            self.memory.presses[player] += u64::from(wanted.action("use").is_some()) + u64::from(again);
            if wanted.action_value("throw") > 0.0 {
                self.memory.held[player] += 1;
                if self.below(8) == 0 {
                    orders.push(throw(at, "post", 3.0 + self.below(1000) as f64 / 300.0));
                }
            }
        }
        if self.memory.timer == 1 {
            orders.push(turn(at, "gate", -degrees));
            told.push(Told { text: "shut".into(), player: None, place: None });
        }
        self.memory.timer = self.memory.timer.saturating_sub(1);
    }

    fn save(&self) -> Result<String, String> {
        let mut memory = self.memory.clone();
        if KIND == NO_TIMER {
            memory.timer = 0;
        }
        ron::to_string(&memory).map_err(|e| e.to_string())
    }

    fn resume(&mut self, state: &str) -> Result<(), String> {
        self.memory = ron::from_str(state).map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// A temporary folder with a game in it, for one test.
pub struct Folder {
    place: PathBuf,
    pub game: PathBuf,
    pub scene: PathBuf,
}

impl Drop for Folder {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.place);
    }
}

impl Folder {
    /// `duration` is the scenario's, in seconds.
    pub fn new(test: &str, duration: f64, change: impl Fn(&mut Game)) -> Self {
        let folder = std::env::temp_dir().join(format!("eng-rules-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut scene = Scenario::load(&shared.join("scenarios/land.scenario.ron")).unwrap();
        scene.duration = duration;
        scene.events.clear();
        for (name, kind, half, position) in [
            ("gate", BodyKind::Kinematic, Vec3::new(0.1, 1.0, 1.0), DVec3::new(5.0, 1.0, 0.0)),
            ("post", BodyKind::Static, Vec3::new(0.2, 0.5, 0.2), DVec3::new(-3.0, 0.5, -3.0)),
        ] {
            let pose = Pose { position, rotation: DQuat::IDENTITY };
            let body =
                BodyDesc { kind, shape: Shape::Box { half }, pose, mass: 100.0, ..scene.objects[0].body.clone() };
            scene.objects.push(Object { name: name.into(), body, ..scene.objects[0].clone() });
        }
        for (name, x) in [("ann", 4.0), ("ben", 7.0)] {
            let walker = scene.characters[0].clone();
            let value = CharacterDesc { position: DVec3::new(x, 0.05, 3.0), ..walker.value };
            scene.characters.push(Person { name: name.into(), value, ..walker });
        }
        let model = shared.join("assets/cooked/public_man/public_man.model.ron");
        std::fs::copy(model, folder.join("man.model.ron")).unwrap();
        std::fs::write(folder.join("gate.scenario.ron"), ron::to_string(&scene).unwrap()).unwrap();
        std::fs::write(folder.join("words.txt"), "pressed").unwrap();
        let mut game = Game {
            scenario: "gate.scenario.ron".into(),
            words: "words.txt".into(),
            players: players(),
            models: vec!["man".into()],
            degrees: 90.0,
            seed: 5,
            also: vec![],
        };
        change(&mut game);
        let (place, scene) = (folder.clone(), folder.join("gate.scenario.ron"));
        std::fs::write(folder.join("gate.ron"), ron::to_string(&game).unwrap()).unwrap();
        Self { place, game: folder.join("gate.ron"), scene }
    }
}

pub fn players() -> Vec<String> {
    vec!["ann".into(), "ben".into()]
}

/// What both players want. They say it every fifth step and when they press something, and nothing in between.
pub fn commands(step: u64) -> Vec<Command> {
    let command = |player: usize| {
        let uses = USE[player].contains(&step);
        let (from, until) = THROW[player];
        let mut command = Command::idle(step, PlayerId(player as u32));
        command.walk = [0.1, 0.5];
        command.look = Look { yaw: (step / 50 + player as u64) as f64, pitch: 0.0 };
        if uses {
            command.actions.insert("use".into(), Action::Pulse(1.0));
        }
        if (from..until).contains(&step) {
            command.actions.insert("throw".into(), Action::Hold(1.0));
        }
        (uses || step.is_multiple_of(5)).then_some(command)
    };
    (0..2).filter_map(command).collect()
}

/// What somebody else than the rules orders: a ball in the steps with a save, now and then something that isn't there, and
/// one more person, whose model has to be ready.
pub fn others(sim: &Sim) -> Vec<Event> {
    let (at, step) = (sim.time(), sim.tick());
    let mut orders = Vec::new();
    if step.is_multiple_of(20) {
        orders.push(throw(at, "crate", 2.0));
    }
    if step % 40 == 20 {
        orders.push(Event::Vanish { at, object: "nobody".into(), drop: false });
    }
    if step == 100 {
        let walker = sim.scenario().characters[0].clone();
        let value = CharacterDesc { position: DVec3::new(-6.0, 0.05, 6.0), ..walker.value };
        let person = Person { name: "eve".into(), value, model: Some("man".into()), ..walker };
        orders.push(Event::AddPerson { at, person: person.into() });
    }
    orders
}

/// Commands and orders for the coming step.
pub fn give<R: Rules>(run: &mut Ruled<R>) {
    run.command(&commands(run.sim().tick())).unwrap();
    others(run.sim()).into_iter().for_each(|order| run.order(order).unwrap());
}

pub fn go<R: Rules>(run: &mut Ruled<R>, until: u64) {
    while run.sim().tick() < until {
        give(run);
        run.step().unwrap();
    }
}
