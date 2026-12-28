//! Water in the air around hulls: what runs off a deck falls as [`Lump`]s, and lumps that come from anywhere else land on
//! it. `held.rs` plays this together with the water that lies there.

use super::blows::{Beside, Piece};
use bevy::{platform::collections::HashMap, prelude::*};
use eng_core::{DT, DVec3};
use eng_ocean::{
    FlatWater,
    basin::{Basin, Holder, Spills},
    lumps::{Form, Lump, Lumps},
};

/// How far it falls through a stairway or a hatch, metres.
const FLOOR: f64 = 2.0;
/// How near to the middle of one a lump is born that falls down there, metres.
const NEAR: f64 = 1.5;
/// Longest that anything flies, seconds.
const LONGEST: f64 = 6.0;

/// What falls off each hull or was on its way to it, by its name. For whoever draws it: all of it has weight that has
/// left the hull or not reached it yet. No entry means nothing does.
#[derive(Resource, Clone, Default)]
pub struct Falling(pub HashMap<String, Lumps>);

/// Water in the air that comes from elsewhere, whatever threw it, by the name of its source, in the world. Each hull that
/// is in its way gets what comes down inside its walls, and nothing is given back: the rest is the source's to deal with.
/// A source replaces its own list. As for [`Poured`](super::Poured), the list has to hold everything born in the last
/// [`Poured::LASTS`](super::Poured::LASTS) seconds.
#[derive(Resource, Clone, Default)]
pub struct Flung(pub HashMap<String, Vec<Lump>>);

impl Flung {
    /// What could reach a hull that has been within `far` metres of `place`, oldest first.
    pub(super) fn near(&self, place: DVec3, far: f64) -> Vec<Lump> {
        let near =
            |lump: &&Lump| lump.place.distance(place) < far + (lump.speed.length() + lump.wind.length()) * LONGEST;
        let mut all: Vec<_> = self.0.values().flatten().filter(near).copied().collect();
        all.sort_by(|a, b| a.born.total_cmp(&b.born).then(a.seed.cmp(&b.seed)));
        all
    }
}

/// The part of a hull's state that flies.
#[derive(Clone)]
pub(super) struct Air {
    pub lumps: Lumps,
    spills: Spills,
}

impl Air {
    pub fn new(basin: &Basin) -> Self {
        Self { lumps: Lumps::default(), spills: Spills::new(basin) }
    }

    /// Cubic metres that have left the basin or not reached it.
    #[cfg(test)]
    pub fn amount(&self) -> f64 {
        self.lumps.amount() + self.spills.amount()
    }

    /// Before the step of the basin that ends at `time`: what is thrown now sets off, and what is down lands.
    pub fn lands(&mut self, basin: &mut Basin, around: &Around, flung: &[Lump], time: f64) {
        let first = flung.partition_point(|lump| lump.born <= time - DT);
        for lump in flung[first..].iter().take_while(|lump| lump.born <= time) {
            self.lumps.tear(Form::Sea, *lump, Some(around.meets_sea(lump)));
        }
        if self.lumps.flying().is_empty() {
            return;
        }
        basin.catch(&mut self.lumps, &around.holder, [time, DT]);
        self.lumps.land_expected(Form::Sea, time);
    }

    /// After it: what ran out falls.
    pub fn falls(&mut self, basin: &Basin, around: &Around, hatches: &[Vec3], time: f64) {
        let lands = |lump: &Lump| {
            let place = around.holder.pose.point_to_local(lump.place);
            let down = hatches.iter().any(|at| {
                let off = place - at.as_dvec3();
                off.x.hypot(off.z) < NEAR && off.y < 1.0
            });
            let floor = FlatWater { height: lump.place.y - FLOOR };
            Some(if down { lump.lands(&floor, LONGEST).unwrap_or(lump.born) } else { around.meets_sea(lump) })
        };
        self.spills.fall(basin, &mut self.lumps, &around.holder, [time, DT], lands);
    }
}

/// A hull and the sea around it at one moment.
pub(super) struct Around<'a> {
    pub holder: Holder,
    pub pieces: &'a [Piece],
    /// Beside each piece. None if nobody looked.
    pub sea: &'a [Beside],
}

impl Around<'_> {
    /// When this comes down to where the sea stands now beside the nearest piece of the hull. A second later it has
    /// moved, but nobody sees where a drop ends.
    fn meets_sea(&self, lump: &Lump) -> f64 {
        let place = self.holder.pose.point_to_local(lump.place);
        let far = |piece: &Piece| (piece.middle - place).length_squared();
        let near = self.pieces.iter().zip(self.sea).min_by(|a, b| far(a.0).total_cmp(&far(b.0)));
        let down = near.and_then(|(_, sea)| lump.lands(&FlatWater { height: sea.height }, LONGEST));
        down.unwrap_or(lump.born + LONGEST)
    }
}
