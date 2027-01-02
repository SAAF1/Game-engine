//! Where a game's own rules plug in. [`Rules`] are asked once before each step. They read the simulation and what players
//! want, and answer with orders. [`Ruled`] asks them, records, steps, and saves what they remember along with the world. A
//! replay plays the recorded orders and never asks them.

#![forbid(unsafe_code)]

mod ruled;

pub use ruled::{MISSED, Ruled};

use eng_core::DVec3;
use eng_input::PlayerId;
use eng_sim::{Answer, Event, Frame, Name, Sim, SimApi};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};

/// What a game decides. The same game file, the same commands and the same answers have to give the same orders, bit for
/// bit: no clock, no files after [`Rules::load`], and chance only from a seed that is part of [`Rules::save`].
pub trait Rules: Sized {
    /// A save of other rules is refused.
    const NAME: &'static str;
    /// Raise it when older saves don't fit any more. They are refused then.
    const NUMBER: u32;
    /// Whether a scenario may be shorter than an hour. After a scenario's `duration` no order is taken, so a game would stop
    /// at its first one.
    const SHORT: bool = false;

    /// Reads the game's own file and whatever that names. It changes nothing, for it is also called when a save is loaded.
    /// An error says what is wrong. Every name in these files should be looked up here: later a misspelt one is only
    /// [`Missed`].
    fn load(file: &Path) -> Result<Loaded<Self>, String>;

    /// Before each step. What is put into `orders` happens in that step, in this sequence, and each has [`Now::time`] as its
    /// `at`. Both lists are empty at first.
    fn step(&mut self, now: &Now, orders: &mut Vec<Event>, told: &mut Vec<Told>);

    /// Everything that they remember, as text.
    fn save(&self) -> Result<String, String>;

    /// After [`Self::load`], with the text from [`Self::save`].
    fn resume(&mut self, state: &str) -> Result<(), String>;
}

/// What [`Rules::load`] has read.
pub struct Loaded<R> {
    pub rules: R,
    pub scenario: PathBuf,
    /// Every file that was read, except for the scenario and its models. A save is refused once one of them has changed.
    pub files: Vec<PathBuf>,
    /// Whom players move, as the scenario calls them: player 0 the first. Only for a new start.
    pub players: Vec<String>,
    /// Models that are to come later, see [`eng_sim::Runner::announce`]. Only for a new start.
    pub models: Vec<String>,
}

/// What rules may read before a step. It can grow.
#[non_exhaustive]
pub struct Now<'a> {
    /// What players want in this step is in here too: [`eng_sim::Runner::wanted`] and [`eng_sim::Runner::moves`].
    pub sim: &'a Sim,
    /// What became of these rules' own orders for the last step, in their sequence.
    pub answers: &'a [Answer],
    called: OnceCell<HashMap<&'a str, Place>>,
    named: OnceCell<HashMap<Name, Place>>,
}

/// Where something stands in the lists of [`eng_sim::Frame`]. Only in this step: it may be another in the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// In `objects` and `names`.
    Object(usize),
    /// In `characters`, `people` and `strides`.
    Person(usize),
}

impl<'a> Now<'a> {
    pub(crate) fn new(sim: &'a Sim, answers: &'a [Answer]) -> Self {
        Self { sim, answers, called: OnceCell::new(), named: OnceCell::new() }
    }

    /// Everything that is there, by a word for it from each of the two lists. Made once in a step, and only if it is asked.
    fn places<K: Eq + Hash>(
        &self,
        objects: impl Iterator<Item = K>,
        people: impl Iterator<Item = K>,
    ) -> HashMap<K, Place> {
        let objects = objects.enumerate().filter(|(place, _)| self.sim.is_there(*place));
        let objects = objects.map(|(place, word)| (word, Place::Object(place)));
        objects.chain(people.enumerate().map(|(place, word)| (word, Place::Person(place)))).collect()
    }

    /// Seconds since the start, for [`Event`]'s `at`.
    pub fn time(&self) -> f64 {
        self.sim.time()
    }

    /// Where the object or person with this everyday name is. `None` if there is none, or they have gone or are away.
    pub fn called(&self, text: &str) -> Option<Place> {
        let Frame { objects, characters, .. } = self.sim.frame();
        let texts = || {
            let objects = objects.iter().map(|object| &*object.name);
            self.places(objects, characters.iter().map(|person| &*person.name))
        };
        self.called.get_or_init(texts).get(text).copied()
    }

    /// The same by the lasting name.
    pub fn named(&self, name: Name) -> Option<Place> {
        let Frame { names, people, .. } = self.sim.frame();
        self.named.get_or_init(|| self.places(names.iter().copied(), people.iter().copied())).get(&name).copied()
    }
}

/// What a game says in one step: a score, a message, a sound, "game over", "start again". It changes nothing in the world
/// and isn't saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub text: String,
    /// `None` is for everybody.
    pub player: Option<PlayerId>,
    /// Where in the world, if it belongs to a place.
    pub place: Option<DVec3>,
}

/// An order that couldn't be carried out as things were. A misspelt name ends up here too, so a game's tests say what may
/// be in the list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Missed {
    pub step: u64,
    /// Whether it came from the rules, or from [`Ruled::order`].
    pub by_rules: bool,
    pub order: Event,
    /// [`Answer::Gone`], [`Answer::NotNow`], [`Answer::NotReady`] or [`Answer::Full`], and [`Answer::Refused`] if it came from
    /// outside.
    pub answer: Answer,
}

/// For a scenario without a game: they order nothing. Their file is the scenario.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoRules;

impl Rules for NoRules {
    const NAME: &'static str = "none";
    const NUMBER: u32 = 1;
    const SHORT: bool = true;

    fn load(scenario: &Path) -> Result<Loaded<Self>, String> {
        let scenario = scenario.to_owned();
        Ok(Loaded { rules: Self, scenario, files: Vec::new(), players: Vec::new(), models: Vec::new() })
    }

    fn step(&mut self, _: &Now, _: &mut Vec<Event>, _: &mut Vec<Told>) {}

    fn save(&self) -> Result<String, String> {
        Ok(String::new())
    }

    fn resume(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
