//! Ways to draw faster that may be seen, each with its own switch: `--saving rooms,lamps`. The benchmarks measure each
//! against the picture without it.

use crate::{lamps::KeepShadowsLonger, surface::RoomWork};
use bevy::app::App;
use clap::ValueEnum;

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    /// The light of rooms is worked out for one dot of nine instead of one of four
    Rooms,
    /// Shadows of lamps are drawn again only when something near the lamp has moved by a few centimetres
    Lamps,
}

pub(crate) fn save(app: &mut App, savings: &[Saving]) {
    let on = |saving| savings.contains(&saving);
    app.insert_resource(if on(Saving::Rooms) { RoomWork::Ninth } else { RoomWork::All })
        .insert_resource(KeepShadowsLonger(on(Saving::Lamps)));
}
