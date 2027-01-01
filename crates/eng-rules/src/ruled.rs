use crate::*;
use eng_input::{Command, Recording};
use eng_sim::SimError;

/// As many entries [`Ruled::missed`] keeps, the first ones. [`Ruled::misses`] counts on.
pub const MISSED: usize = 1000;

/// A simulation and a game's rules. It alone takes commands and orders, records and saves.
///
/// An error from [`Self::step`] ends the run: every later step gives the same one, and it can't be saved.
pub struct Ruled<R> {
    rules: R,
}

impl<R: Rules> Ruled<R> {
    /// A new start from a game's file. A scenario under one hour is refused unless the rules allow it, see [`Rules::SHORT`].
    pub fn load(file: &Path) -> Result<Self, SimError> {
        todo!("{}", file.display())
    }

    /// The same for a test: the scenario may be short.
    pub fn load_short(file: &Path) -> Result<Self, SimError> {
        todo!("{}", file.display())
    }

    /// What players want in the coming step, see [`eng_sim::Runner::command`]. The rules see it before that step.
    pub fn command(&mut self, commands: &[Command]) -> Result<(), SimError> {
        todo!("{commands:?}")
    }

    /// An order for the coming step from somebody else than the rules. It comes after all of theirs. One for another step is
    /// refused here and nothing else happens. Any other fault in it is an error of [`Self::step`].
    pub fn order(&mut self, order: Event) -> Result<(), SimError> {
        todo!("{order:?}")
    }

    /// A recording that fits this run from here on, for [`Self::record_to`].
    pub fn new_recording(&self, scene: &str) -> Result<Recording, SimError> {
        todo!("{scene}")
    }

    /// Records every step from now on. The recording has to end where this run is now: a new one, or that of the run which
    /// was saved. One that doesn't fit is refused. It takes the place of any other.
    pub fn record_to(&mut self, recording: Recording) -> Result<(), SimError> {
        todo!("{recording:?}")
    }

    pub fn recording(&self) -> Option<&Recording> {
        todo!()
    }

    pub fn sim(&self) -> &Sim {
        todo!()
    }

    pub fn rules(&self) -> &R {
        &self.rules
    }

    /// Asks the rules, gives their orders and then the others, records, steps and reads the answers.
    ///
    /// An order that makes no sense, or is [`Answer::Refused`], is an error that names the rules and the order.
    pub fn step(&mut self) -> Result<(), SimError> {
        todo!()
    }

    /// What the rules said before the last step. Empty after a load.
    pub fn told(&self) -> &[Told] {
        todo!()
    }

    /// Orders that couldn't be carried out, in their sequence, also those from before a load.
    pub fn missed(&self) -> &[Missed] {
        todo!()
    }

    /// How many there were, also if more than [`MISSED`].
    pub fn misses(&self) -> u64 {
        todo!()
    }

    /// The world and what the rules remember, as text. Commands and orders for the coming step are in it, a recording isn't.
    pub fn save(&self) -> Result<String, SimError> {
        todo!()
    }

    /// Goes on with a run from [`Self::save`]. `file` is the game's, as in [`Self::load`]. The flag is
    /// [`eng_sim::Resumed::exact`].
    ///
    /// Each of these has an error of its own: a text that isn't a save, another version, a damaged one, other rules, another
    /// number of the same rules, and a game file that has changed.
    pub fn resume(file: &Path, save: &str) -> Result<(Self, bool), SimError> {
        todo!("{} {save}", file.display())
    }
}

impl Ruled<NoRules> {
    /// A plain scenario, long or short, with these people for players.
    pub fn plain(scenario: &Path, players: &[String]) -> Result<Self, SimError> {
        todo!("{} {players:?}", scenario.display())
    }
}
