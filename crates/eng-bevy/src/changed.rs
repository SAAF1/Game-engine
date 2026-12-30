//! The one way to say that something is no longer as it was. Light in rooms and the shadows of lamps are remembered from
//! picture to picture, and whatever breaks a wall, adds a thing or takes one away calls [`area_changed`]. What only moves
//! is noticed without it.

use bevy::prelude::*;
use eng_core::DVec3;

/// A box in the world, in metres, around all that is other than before: where it was and where it is.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct AreaChanged {
    pub low: DVec3,
    pub high: DVec3,
}

/// Whatever is remembered of the light in this box is worked out again. Any two opposite corners will do.
pub fn area_changed(commands: &mut Commands, corner: DVec3, opposite: DVec3) {
    commands.write_message(AreaChanged { low: corner.min(opposite), high: corner.max(opposite) });
}
