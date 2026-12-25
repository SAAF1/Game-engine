//! Ladders and steep stairs: where someone's feet go while they climb.
//!
//! A ladder is a line on a body. The capsule follows it upright at a fixed distance, so it never
//! touches the rungs. Heights are measured along the way the climber's head points.

use crate::units::invalid;
use crate::*;

/// Air between the capsule and the ladder, metres. A little more than Jolt keeps around the capsule.
const GAP: f64 = 0.03;
/// Lines flatter than this can't be climbed: the sine of 30 degrees. Only a loose ladder gets there.
const FLATTEST: f64 = 0.5;
/// Ladders that lean over the climber further than this can't be climbed: the sine of 20 degrees.
const OVERHANG: f64 = 0.342;

pub fn check(desc: &LadderDesc) -> Result<(), PhysicsError> {
    let line = desc.top - desc.bottom;
    let sideways = line.try_normalize().map_or(0.0, |along| desc.facing.reject_from_normalized(along).length());
    if !(line.length() > 0.1 && desc.width > 0.0 && sideways > 0.1 && sideways.is_finite() && desc.width.is_finite()) {
        return Err(invalid(format!("not a ladder anyone can climb: {desc:?}")));
    }
    Ok(())
}

/// A ladder as it is now, for a climber of this size whose head points `up`.
pub struct Rail {
    bottom: DVec3,
    /// How far one climbs along the line for each metre of height.
    slant: DVec3,
    /// Level, from the ladder to the climber.
    pub out: DVec3,
    side: DVec3,
    up: DVec3,
    /// The feet are this far from the line at the same height, metres.
    offset: f64,
    /// Height of the top above the bottom.
    pub top: f64,
    /// How far from the middle the climber may stay.
    margin: f64,
}

/// Where someone is, as seen from a ladder. All zero means at the bottom, ready to climb.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub height: f64,
    /// Too far from the ladder, or beyond it if negative.
    pub out: f64,
    /// Off to the side of where they can climb.
    pub side: f64,
    /// Off to the side of the middle.
    pub across: f64,
}

impl Rail {
    /// `None` if the ladder lies too flat to climb, or leans over the climber too far.
    pub fn new(desc: &LadderDesc, pose: &Pose, up: DVec3, radius: f64, height: f64) -> Option<Self> {
        let bottom = pose.point_to_world(desc.bottom);
        let line = pose.point_to_world(desc.top) - bottom;
        let along = line.normalize_or_zero();
        let rise = along.dot(up);
        let out = (pose.rotation * desc.facing).reject_from_normalized(up).try_normalize()?;
        if rise < FLATTEST {
            return None;
        }
        let side = up.cross(out);
        let face = side.cross(along).try_normalize()?;
        let face = face * face.dot(out).signum();
        let slant = along / rise;
        // Where the plane that the middle of a round end moves in is as high as the feet. It is the lower end, or the
        // upper one if the ladder leans over them.
        let end = if face.dot(up) < 0.0 { height - radius } else { radius };
        let offset = ((radius + GAP) - end * face.dot(up)) / face.dot(out);
        let margin = (desc.width / 2.0 - radius).max(0.0);
        let climbable = face.dot(out) > FLATTEST && face.dot(up) > -OVERHANG;
        climbable.then_some(Self { bottom, slant, out, side, up, offset, top: line.dot(up), margin })
    }

    /// Where the feet belong at this height.
    pub fn at(&self, height: f64) -> DVec3 {
        self.bottom + self.slant * height + self.out * self.offset
    }

    pub fn spot(&self, feet: DVec3) -> Spot {
        let height = (feet - self.bottom).dot(self.up);
        let off = feet - self.at(height);
        let across = off.dot(self.side);
        Spot { height, out: off.dot(self.out), side: across - across.clamp(-self.margin, self.margin), across }
    }

    /// `far` onto the floor at the top, for someone this much off to the side of the middle.
    pub fn onto_floor(&self, far: f64, across: f64) -> DVec3 {
        self.at(self.top) - self.out * (self.offset + far) + self.side * across
    }

    /// The level way back to where the feet belong.
    pub fn back(&self, spot: Spot) -> DVec3 {
        -self.out * spot.out - self.side * spot.side
    }

    /// The way along the ladder that brings someone this much higher.
    pub fn climb(&self, height: f64) -> DVec3 {
        self.slant * height
    }

    /// How far someone at the top has to go to have their middle over the edge of the floor.
    pub fn to_edge(&self) -> f64 {
        self.offset
    }
}
