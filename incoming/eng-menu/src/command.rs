//! Menu input commands decoupled from physical devices and any input crate.

use serde::{Deserialize, Serialize};

/// The eight device-independent navigation commands understood by the menu model.
///
/// Physical keys, mouse buttons, and gamepad controls map into these commands
/// through [`crate::KeyBindings`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MenuCommand {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
    NextPage,
    PrevPage,
}

impl MenuCommand {
    /// All eight menu commands in canonical deterministic order.
    pub const ALL: [MenuCommand; 8] =
        [Self::Up, Self::Down, Self::Left, Self::Right, Self::Accept, Self::Back, Self::NextPage, Self::PrevPage];

    /// The six commands sufficient to reach and leave every control on every page.
    pub const CORE_WALK: [MenuCommand; 6] = [Self::Up, Self::Down, Self::Left, Self::Right, Self::Accept, Self::Back];

    /// Returns `true` if this command is one of the four directional inputs.
    pub const fn is_direction(self) -> bool {
        matches!(self, Self::Up | Self::Down | Self::Left | Self::Right)
    }

    /// Returns `true` if this command is required to navigate out of a page or confirmation dialog.
    pub const fn is_required_to_leave(self) -> bool {
        matches!(self, Self::Accept | Self::Back)
    }
}
