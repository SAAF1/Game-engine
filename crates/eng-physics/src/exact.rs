//! Jolt's own memory of the last step: what resting contacts and characters remember, sleep timers.
//! Only with that does a loaded world go on bit for bit.
//!
//! `oxijolt` 2.0.1 can't give it out, so [`export`] returns `None` and loaded worlds go on nearly the
//! same. See ADR-012 for the change to `oxijolt` that would fill in the two functions here.

use crate::*;
use oxijolt::PhysicsWorld;

/// Jolt's bytes for the world, and for each character in turn.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JoltState {
    /// Versions and settings that the bytes depend on.
    pub made_by: String,
    pub world: String,
    pub characters: Vec<String>,
}

pub fn export(_: &PhysicsWorld, _: &[oxijolt::CharacterId]) -> Option<JoltState> {
    None
}

/// Whether the world took it. If not, nothing has changed.
pub fn import(_: &mut PhysicsWorld, _: &[oxijolt::CharacterId], _: &JoltState) -> Result<bool, PhysicsError> {
    Ok(false)
}
