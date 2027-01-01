//! A lever that opens a gate: the smallest game on [`eng_rules`]. All names and numbers are in `scene/gate.game.ron`.

use eng_rules::{Loaded, Now, Rules, Told};
use eng_sim::{Event, Name};
use std::path::Path;

/// Whoever stands near the lever and presses opens the gate, and it closes by itself. While it is open or moves, a press
/// does nothing and isn't counted. If both press in the same step, the first player counts.
///
/// The gate begins to open in the step of the press, and to close `takes + stays` seconds later. Once it is shut, `takes`
/// seconds after that, it can be opened again. All three are whole steps, rounded. Only a single press counts
/// ([`eng_input::Action::Pulse`]), not a key that is held.
///
/// It tells everybody `opens` and `closes`, each in the step in which that begins, with the place of the gate.
pub struct Gate {}

impl Gate {
    /// How often this person has opened it.
    pub fn openings(&self, who: Name) -> u32 {
        todo!("{who}")
    }
}

impl Rules for Gate {
    const NAME: &'static str = "gate";
    const NUMBER: u32 = 1;

    /// Every name in the file has to be in the scenario. An error says which one isn't.
    fn load(file: &Path) -> Result<Loaded<Self>, String> {
        todo!("{}", file.display())
    }

    fn step(&mut self, _: &Now, _: &mut Vec<Event>, _: &mut Vec<Told>) {
        todo!()
    }

    fn save(&self) -> Result<String, String> {
        todo!()
    }

    fn resume(&mut self, state: &str) -> Result<(), String> {
        todo!("{state}")
    }
}
