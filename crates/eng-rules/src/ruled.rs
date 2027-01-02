use crate::*;
use eng_assets::AssetManifest;
use eng_core::DT;
use eng_input::{Command, Recording};
use eng_ocean::{SeaState, pieces::Tank};
use eng_sim::{Came, Flying, Resumed, Rise, Scenario, SimError};
use std::fmt::Display;
use std::fs;

/// Raise this whenever the meaning of anything in [`Saved`] changes.
const VERSION: u32 = 2;
const HEAD: &str = "eng-rules save";
/// Seconds. No game's scenario is shorter, see [`Rules::SHORT`].
const HOUR: f64 = 3600.0;

/// As many entries [`Ruled::missed`] keeps, the first ones. [`Ruled::misses`] counts on.
pub const MISSED: usize = 1000;

/// A simulation and a game's rules. It alone takes commands and orders, records and saves.
///
/// An error from [`Self::step`] ends the run: every later step gives the same one, and it can't be saved.
pub struct Ruled<R> {
    rules: R,
    sim: Sim,
    /// See [`digest`].
    files: u64,
    recording: Option<Recording>,
    /// From [`Ruled::order`], for the coming step.
    waiting: Vec<Event>,
    /// How many of the last step's orders, the first ones, were the rules' own.
    own: usize,
    told: Vec<Told>,
    missed: Vec<Missed>,
    misses: u64,
    /// The error that ended the run.
    over: Option<String>,
}

/// The first part of a save, on a line of its own. The simulation's own text follows as it is.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    rules: String,
    number: u32,
    files: u64,
    /// The scenario's. Orders under way may reach up to it, and the simulation doesn't mind when it changes.
    duration: f64,
    waiting: Vec<Event>,
    own: usize,
    missed: Vec<Missed>,
    misses: u64,
    /// From [`Rules::save`].
    state: String,
}

fn input(why: impl Display) -> SimError {
    SimError::Input(why.to_string())
}

fn bad(why: impl Display) -> SimError {
    SimError::Input(format!("can't load this save: {why}"))
}

fn by<R: Rules>(why: impl Display) -> SimError {
    SimError::Input(format!("the rules `{}`: {why}", R::NAME))
}

/// What is wrong with a game's file, or with what it names. It's the file that somebody has to mend, so it comes first.
fn in_file<R: Rules>(file: &Path, why: impl Display) -> SimError {
    SimError::Input(format!("{}: the rules `{}`: {why}", file.display(), R::NAME))
}

/// FNV-1a. It finds changes and damage, not tampering.
fn add(sum: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(sum, |sum, byte| (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

const EMPTY: u64 = 0xcbf2_9ce4_8422_2325;

/// A number for what is in all these files, in this sequence. Where they lie doesn't matter.
fn digest(files: &[PathBuf]) -> Result<u64, SimError> {
    files.iter().try_fold(EMPTY, |sum, file| {
        let bytes = fs::read(file).map_err(|error| input(format!("{}: {error}", file.display())))?;
        Ok(add(add(sum, &(bytes.len() as u64).to_le_bytes()), &bytes))
    })
}

impl<R: Rules> Ruled<R> {
    /// `file` is the game's.
    fn begin(file: &Path, loaded: Loaded<R>, short: bool) -> Result<Self, SimError> {
        let Loaded { rules, scenario, files, players, models } = loaded;
        let mut sim = Sim::load(&scenario)?;
        let duration = sim.scenario().duration;
        if !short && duration < HOUR {
            let scenario = scenario.display();
            let why = format!("{scenario} lasts {duration} s, and a game's has to last an hour or more");
            return Err(in_file::<R>(file, why));
        }
        sim.set_players(&players).map_err(|why| in_file::<R>(file, why))?;
        models.iter().try_for_each(|model| sim.announce(model)).map_err(|why| in_file::<R>(file, why))?;
        Ok(Self::with(rules, sim, digest(&files)?))
    }

    fn with(rules: R, sim: Sim, files: u64) -> Self {
        let (waiting, told, missed) = (Vec::new(), Vec::new(), Vec::new());
        Self { rules, sim, files, recording: None, waiting, own: 0, told, missed, misses: 0, over: None }
    }

    fn read(file: &Path) -> Result<Loaded<R>, SimError> {
        R::load(file).map_err(|why| in_file::<R>(file, why))
    }

    /// A new start from a game's file. A scenario under one hour is refused unless the rules allow it, see [`Rules::SHORT`].
    pub fn load(file: &Path) -> Result<Self, SimError> {
        Self::begin(file, Self::read(file)?, R::SHORT)
    }

    /// The same for a test: the scenario may be short.
    pub fn load_short(file: &Path) -> Result<Self, SimError> {
        Self::begin(file, Self::read(file)?, true)
    }

    /// What players want in the coming step, see [`eng_sim::Runner::command`]. The rules see it before that step.
    pub fn command(&mut self, commands: &[Command]) -> Result<(), SimError> {
        self.sim.command(commands)
    }

    /// An order for the coming step from somebody else than the rules. It comes after all of theirs.
    ///
    /// One that makes no sense at any time, or is for another step, is refused here with the reason, and nothing else
    /// happens. Whether it fits the thing it is about only the step can say. If it doesn't, it is in [`Self::missed`] and
    /// the thing is left alone: it turns what is fixed, or swings or drives something harder than physics takes.
    /// Neither ends the run.
    ///
    /// What still can: a thing given by [`Event::Add`] with a [`eng_sim::Push`] that physics doesn't take, and an
    /// [`Event::Change`] that makes a thing far lighter under its push, or moves its middle far out during a fast swing.
    /// And the scenario's own events, if an order has made one of them impossible.
    pub fn order(&mut self, order: Event) -> Result<(), SimError> {
        self.sim.check_order(&order)?;
        self.waiting.push(order);
        Ok(())
    }

    /// A recording that fits this run from here on, for [`Self::record_to`].
    pub fn new_recording(&self, scene: &str) -> Result<Recording, SimError> {
        let (hash, steps) = (self.sim.scenario_hash(), self.sim.tick());
        let seats = (0..).map(PlayerId).take_while(|player| self.sim.wanted(*player).is_some());
        // Only at the start does anybody ask who they are. Later on it is in the save.
        let person = |player| self.sim.moves(player).and_then(|name| self.sim.frame().text(name)).unwrap_or("nobody");
        let mut names: Vec<String> = seats.map(|player| person(player).to_owned()).collect();
        if steps > 0 {
            names.iter_mut().enumerate().for_each(|(player, name)| *name = format!("{name} (player {player})"));
        }
        let new = match names.is_empty() {
            true => Recording::without_players(DT, scene, hash),
            false => Recording::new(DT, scene, hash, names),
        };
        let mut recording = new.map_err(input)?;
        recording.end(steps).map_err(input)?;
        Ok(recording)
    }

    /// Records every step from now on. The recording has to end where this run is now: a new one, or that of the run which
    /// was saved. One that doesn't fit is refused. It takes the place of any other.
    pub fn record_to(&mut self, recording: Recording) -> Result<(), SimError> {
        // Whether it fits is for the simulation to say, and trying changes nothing but the recording.
        self.sim.record(&mut recording.clone())?;
        self.recording = Some(recording);
        Ok(())
    }

    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
    }

    pub fn sim(&self) -> &Sim {
        &self.sim
    }

    pub fn rules(&self) -> &R {
        &self.rules
    }

    /// Asks the rules, gives their orders and then the others, records, steps and reads the answers.
    ///
    /// An order of theirs that makes no sense, or is [`Answer::Refused`], is an error that names the rules and the order.
    pub fn step(&mut self) -> Result<(), SimError> {
        if let Some(why) = &self.over {
            return Err(input(why));
        }
        let done = self.try_step();
        self.over = done.as_ref().err().map(SimError::to_string);
        done
    }

    fn try_step(&mut self) -> Result<(), SimError> {
        self.told.clear();
        let step = self.sim.tick();
        let mut orders = Vec::new();
        let now = Now::new(&self.sim, &self.sim.answers()[..self.own]);
        self.rules.step(&now, &mut orders, &mut self.told);
        self.own = orders.len();
        orders.append(&mut self.waiting);
        let wrong = |order: &Event, why: &dyn Display| {
            let order = ron::to_string(order).unwrap_or_else(|_| format!("{order:?}"));
            by::<R>(format!("an order makes no sense: {why}; it is {order}"))
        };
        for order in &orders {
            self.sim.order(order.clone()).map_err(|why| wrong(order, &why))?;
        }
        if let Some(recording) = &mut self.recording {
            self.sim.record(recording)?;
        }
        self.sim.step()?;
        for (number, (order, answer)) in orders.into_iter().zip(self.sim.answers()).enumerate() {
            match answer {
                Answer::Refused(why) if number < self.own => return Err(wrong(&order, why)),
                Answer::Refused(_) | Answer::Gone | Answer::NotNow(_) | Answer::NotReady(_) | Answer::Full => {
                    self.misses += 1;
                    if self.missed.len() < MISSED {
                        let (by_rules, answer) = (number < self.own, answer.clone());
                        self.missed.push(Missed { step, by_rules, order, answer });
                    }
                }
                Answer::Done | Answer::Added(_) | Answer::Joined(..) | Answer::Changed(_) | Answer::Struck(_) => {}
            }
        }
        Ok(())
    }

    /// What the rules said before the last step. Empty after a load.
    pub fn told(&self) -> &[Told] {
        &self.told
    }

    /// Orders that couldn't be carried out, in their sequence, also those from before a load.
    pub fn missed(&self) -> &[Missed] {
        &self.missed
    }

    /// How many there were, also if more than [`MISSED`].
    pub fn misses(&self) -> u64 {
        self.misses
    }

    /// The world and what the rules remember, as text. Commands and orders for the coming step are in it, a recording isn't.
    pub fn save(&self) -> Result<String, SimError> {
        if let Some(why) = &self.over {
            return Err(input(format!("this run is over and can't be saved: {why}")));
        }
        let saved = Saved {
            rules: R::NAME.into(),
            number: R::NUMBER,
            files: self.files,
            duration: self.sim.scenario().duration,
            waiting: self.waiting.clone(),
            own: self.own,
            missed: self.missed.clone(),
            misses: self.misses,
            state: self.rules.save().map_err(by::<R>)?,
        };
        // Written like this it has no line break: those in texts are written as `\n`.
        let body = format!("{}\n{}", ron::to_string(&saved).map_err(input)?, self.sim.save()?);
        Ok(format!("{HEAD} {VERSION} {:016x}\n{body}", add(EMPTY, body.as_bytes())))
    }

    /// Goes on with a run from [`Self::save`]. `file` is the game's, as in [`Self::load`]. The flag is
    /// [`eng_sim::Resumed::exact`].
    ///
    /// Each of these has an error of its own: a text that isn't a save, another version, a damaged one, other rules, another
    /// number of the same rules, a game file that has changed, and a scenario that has become shorter.
    pub fn resume(file: &Path, save: &str) -> Result<(Self, bool), SimError> {
        let (head, body) = save.split_once('\n').ok_or_else(|| bad("it isn't a game's save"))?;
        let words = head.strip_prefix(HEAD).ok_or_else(|| bad("it isn't a game's save"))?;
        let (version, sum) = words.trim().split_once(' ').ok_or_else(|| bad("its first line is damaged"))?;
        if version != VERSION.to_string() {
            return Err(bad(format!("it has version {version}, and this is version {VERSION}")));
        }
        if sum != format!("{:016x}", add(EMPTY, body.as_bytes())) {
            return Err(bad("it is damaged or cut off"));
        }
        let (own, world) = body.split_once('\n').ok_or_else(|| bad("it has no world"))?;
        let Saved { rules, number, files, duration, waiting, own, missed, misses, state } =
            ron::from_str(own).map_err(bad)?;
        if rules != R::NAME {
            return Err(bad(format!("it belongs to the rules `{rules}`, and these are `{}`", R::NAME)));
        }
        if number != R::NUMBER {
            return Err(bad(format!("it is from number {number} of the rules `{rules}`, and this is {}", R::NUMBER)));
        }
        let mut loaded = Self::read(file)?;
        if files != digest(&loaded.files)? {
            return Err(bad(format!("a file of the rules `{rules}` has changed since")));
        }
        let Resumed { sim, exact } = Sim::resume(&loaded.scenario, world)?;
        let now = sim.scenario().duration;
        if now < duration {
            let scenario = loaded.scenario.display();
            return Err(bad(format!("{scenario} lasts {now} s now, and lasted {duration} s when it was saved")));
        }
        if own > sim.answers().len() {
            return Err(bad("its rules gave more orders than there are answers"));
        }
        loaded.rules.resume(&state).map_err(|why| bad(format!("the rules `{rules}`: {why}")))?;
        Ok((Self { waiting, own, missed, misses, ..Self::with(loaded.rules, sim, files) }, exact))
    }
}

impl Ruled<NoRules> {
    /// A plain scenario, long or short, with these people for players.
    pub fn plain(scenario: &Path, players: &[String]) -> Result<Self, SimError> {
        let loaded = Self::read(scenario)?;
        Self::begin(scenario, Loaded { players: players.to_vec(), ..loaded }, true)
    }
}

/// So that whatever shows or measures a simulation takes this too.
impl<R: Rules> SimApi for Ruled<R> {
    /// The game's file, as in [`Ruled::load`].
    fn load(file: &Path) -> Result<Self, SimError> {
        Self::load(file)
    }

    fn scenario(&self) -> &Scenario {
        self.sim.scenario()
    }

    fn model(&self, name: &str) -> Option<&AssetManifest> {
        self.sim.model(name)
    }

    fn sea(&self) -> Option<&SeaState> {
        self.sim.sea()
    }

    fn step(&mut self) -> Result<(), SimError> {
        self.step()
    }

    fn frame(&self) -> &Frame {
        self.sim.frame()
    }

    fn loose(&self, object: &str) -> Option<&Tank> {
        self.sim.loose(object)
    }

    fn came(&self, object: &str) -> &[Came] {
        self.sim.came(object)
    }

    fn rises(&self, object: &str) -> &[Rise] {
        self.sim.rises(object)
    }

    fn flying(&self) -> &[Flying] {
        self.sim.flying()
    }
}
