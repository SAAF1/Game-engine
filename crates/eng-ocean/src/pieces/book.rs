use serde::{Deserialize, Serialize};

/// Where a millilitre can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Form {
    /// Open water, or anything else beyond the box. It never runs dry.
    Sea,
    Pieces,
    /// What sticks to walls.
    Wet,
    /// Dried up.
    Gone,
}

/// Where all the water is, millilitres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    has: [i64; 4],
}

impl Book {
    /// The only way in which water changes its form.
    pub(super) fn shift(&mut self, millilitres: u64, from: Form, to: Form) {
        self.has[from as usize] -= millilitres as i64;
        self.has[to as usize] += millilitres as i64;
    }

    /// Less than 0 for the sea if it gave more than it got.
    pub fn has(&self, form: Form) -> i64 {
        self.has[form as usize]
    }
}
