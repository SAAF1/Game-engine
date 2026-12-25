//! Commands that make pictures. Owned by the Render lane (tasks R1 and R2).
//! They start `eng-bevy`'s own programs, so xtask itself never depends on Bevy.

pub mod compare;
pub mod shaders;
pub mod shot;
