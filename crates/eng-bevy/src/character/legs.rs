//! From footprints to legs: where the hips, knees, ankles and soles of someone are. A formula, with no memory: the same
//! moment gives the same picture, whatever was drawn before it. Metres, in the world, +Y up.
//!
//! Draft, not used yet: 7 of the 11 tests in `expected.rs` pass. Hips still rise and sink faster than 1.5 m/s on stairs
//! (up to 7) and in turns (up to 6), and knees jump at a few moments there. A cause: the place of someone hops by 11 cm in
//! one step on a stair, and a formula without memory passes that on. Next try: the simulation also gives a smooth place.

use bevy::math::{DQuat, DVec3};

/// Lengths of someone's legs. They stand up straight on level ground with their knees all but stretched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// How high the joints of the hips are, and how far each is beside the middle.
    pub hip: f64,
    pub aside: f64,
    /// From hip to knee, and from knee to ankle.
    pub thigh: f64,
    pub shin: f64,
    /// How high the ankle is above the sole, and how far behind the sole's middle.
    pub ankle: f64,
    pub behind: f64,
    /// From the middle of the sole back to the heel, and ahead to where the toes bend and to their tips.
    pub heel: f64,
    pub ball: f64,
    pub tip: f64,
}

/// A place for a sole. -Z is where the toes point, +Y up out of the ground there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole {
    pub place: DVec3,
    pub turn: DQuat,
}

/// What one foot does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Where it stands, or stood last.
    pub from: Sole,
    /// While it is in the air: where it will come down, and how far it is on its way, 0 to 1.
    pub to: Option<(Sole, f64)>,
}

/// One leg. The sole is flat from heel to ball, and bends there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub hip: DVec3,
    pub knee: DVec3,
    pub ankle: DVec3,
    /// Points on the underside of the foot.
    pub heel: DVec3,
    pub ball: DVec3,
    pub tip: DVec3,
}

/// How much of a leg's length it uses at most. Close to all of it a knee would snap.
const REACH: f64 = 0.997;
/// How far a foot that stands rolls, by how far it is from under its hip, as part of a leg's length: nothing up to the
/// first, and after the second more the third, in radians. Behind, the heel goes up, and ahead the toes. Chosen so that hips
/// stay about level: a heel is at 40 to 50 degrees when a foot leaves, and toes at 20 when it comes down.
const HEEL_UP: [f64; 3] = [0.07, 0.5, 1.05];
const TOES_UP: [f64; 3] = [0.08, 0.45, 0.42];
/// A heel goes up by this much at most, in radians.
const MOST_UP: f64 = 1.2;
/// This many angles are tried to find the one that lets hips be highest.
const TRIES: i32 = 12;
/// A foot in the air holds the hips down as if it were no further away than this, as part of a leg's length.
const FARTHEST: f64 = 0.55;
const GONE: f64 = 0.5;
/// How high a foot is carried over the ground, as part of a leg's length. Chosen.
const CARRIED: f64 = 0.04;
/// The part of its way on which a foot goes up a step, at the beginning, or down one, at the end.
const CLIMBS: f64 = 0.85;

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How far away a foot may be, as part of a leg's length, when it is this much of its way from where it stood: soon it is
/// where no leg could reach.
fn near(gone: f64) -> f64 {
    FARTHEST / (gone / GONE).min(1.0).max(1e-9).sqrt()
}

/// How a foot is held: turned as it would lie flat, then how far the heel is up, or the toes if it is negative, and how far
/// the toes are bent.
#[derive(Clone, Copy)]
struct Held {
    turn: DQuat,
    pitch: f64,
    bend: f64,
}

impl Held {
    /// From the ankle to heel, ball and tip.
    fn points(&self, build: &Build) -> [DVec3; 3] {
        let foot = self.turn * DQuat::from_rotation_x(-self.pitch);
        let toes = foot * DQuat::from_rotation_x(self.bend);
        let under = DVec3::new(0.0, -build.ankle, -build.behind);
        let ball = foot * (under - DVec3::Z * build.ball);
        [foot * (under + DVec3::Z * build.heel), ball, ball - toes * DVec3::Z * (build.tip - build.ball)]
    }
}

/// Everything that both legs have to know.
struct Body<'a> {
    build: &'a Build,
    place: DVec3,
    faces: DQuat,
}

impl Body<'_> {
    fn length(&self) -> f64 {
        self.build.thigh + self.build.shin
    }

    fn hip(&self, side: f64, height: f64) -> DVec3 {
        (self.place + self.faces * DVec3::X * (self.build.aside * side)).with_y(height)
    }

    /// How a foot on the ground is held, and where its ankle is, if its heel is up by `pitch`.
    fn rolled(&self, sole: &Sole, pitch: f64) -> (Held, DVec3) {
        let build = self.build;
        let held = Held { turn: sole.turn, pitch, bend: pitch.max(0.0) };
        // It stands on its ball, or on its heel. Whichever of the two stays where it is.
        let (stays, which) = if pitch > 0.0 { (-build.ball, 1) } else { (build.heel, 0) };
        (held, sole.place + sole.turn * DVec3::Z * stays - held.points(build)[which])
    }

    /// The same for a foot that is `way` from under its hip, as it would like to be.
    fn natural(&self, sole: &Sole, way: DVec3) -> f64 {
        let way = way.with_y(0.0) / self.length();
        // Ahead of the hips it stands on its heel, below and behind them on its ball.
        let ahead = smooth(way.dot(sole.turn * DVec3::NEG_Z) / TOES_UP[0]);
        let up = |[from, over, most]: [f64; 3]| most * smooth((way.length() - from) / over);
        up(HEEL_UP) * (1.0 - ahead) - up(TOES_UP) * ahead
    }

    /// How far its heel is up when a foot that stands lets the hips be highest, and how high that is. It counts as no
    /// further away than `farthest`, as part of a leg's length.
    fn highest(&self, sole: &Sole, side: f64, farthest: f64) -> (f64, f64) {
        let way = (sole.place - self.hip(side, 0.0)).with_y(0.0);
        let back = way - way.clamp_length_max(farthest * self.length());
        let likes = self.natural(sole, way - back);
        let reach = self.length() * REACH;
        let allows = |pitch: f64| {
            let (_, ankle) = self.rolled(sole, pitch);
            let far = (ankle - back - self.hip(side, ankle.y)).length();
            (pitch, ankle.y + (reach * reach - far * far).max(0.0).sqrt() - (far - reach).max(0.0))
        };
        // Only up to where more stops helping: a foot ahead of them doesn't get on its toes.
        let mut best = allows(likes);
        for i in 1..=TRIES {
            let next = allows(likes + (MOST_UP - likes) * f64::from(i) / f64::from(TRIES));
            if next.1 <= best.1 {
                break;
            }
            best = next;
        }
        best
    }

    /// A foot that stands. Its heel goes up as far as it must for the leg to reach.
    fn stands(&self, sole: &Sole, side: f64, height: f64, farthest: f64) -> (Held, DVec3) {
        let way = (sole.place - self.hip(side, 0.0)).with_y(0.0);
        let hip = self.hip(side, height) + way - way.clamp_length_max(farthest * self.length());
        let far = |pitch: f64| self.rolled(sole, pitch).1.distance(hip) - self.length() * REACH;
        let mut low = self.natural(sole, sole.place - hip);
        if far(low) > 0.0 {
            let (mut high, _) = self.highest(sole, side, farthest);
            for _ in 0..30 {
                let middle = (low + high) / 2.0;
                if far(middle) > 0.0 { low = middle } else { high = middle }
            }
            low = high;
        }
        self.rolled(sole, low)
    }

    /// How a foot is held, and where its ankle is.
    fn foot(&self, step: &Step, side: f64, height: f64) -> (Held, DVec3) {
        let done = step.to.map_or(0.0, |(_, done)| done.clamp(0.0, 1.0));
        let (from, ankle) = self.stands(&step.from, side, height, near(done));
        let Some((to, _)) = &step.to else { return (from, ankle) };
        let (next, lands) = self.stands(to, side, height, near(1.0 - done));
        let part = smooth(done);
        let held = Held {
            turn: from.turn.slerp(next.turn, part),
            pitch: from.pitch + (next.pitch - from.pitch) * part,
            bend: from.bend + (next.bend - from.bend) * smooth(done * 2.0),
        };
        // Up a step first, and down one last.
        let rise = to.place.y - step.from.place.y;
        let climbed = smooth(if rise > 0.0 { done / CLIMBS } else { (done - 1.0) / CLIMBS + 1.0 });
        let lowest = |held: &Held| held.points(self.build).into_iter().fold(0.0, |low, p| p.y.min(low));
        // Over the line between both places. On a slope the lowest point of a foot isn't over its middle.
        let a = ankle.y + lowest(&from) - step.from.place.y;
        let b = lands.y + lowest(&next) - to.place.y;
        let carried = CARRIED * self.length() * 16.0 * (done * (1.0 - done)).powi(2);
        let height = step.from.place.y + rise * climbed + a + (b - a) * part + carried - lowest(&held);
        (held, ankle.lerp(lands, part).with_y(height))
    }

    /// How high the hips are. Only the prints say so, because the person's own place goes up a stair at once.
    fn hips(&self, feet: &[Step; 2]) -> f64 {
        // Halfway between two feet on the ground, the highest that both allow.
        let between = |a: &Sole, b: &Sole| {
            let aside = self.faces * DVec3::X * (2.0 * self.build.aside);
            let way = ((b.place - a.place).with_y(0.0) - aside) / 2.0;
            let allows = |sole: &Sole, way: DVec3| {
                let way = way.clamp_length_max(FARTHEST * self.length());
                let (_, ankle) = self.rolled(sole, self.natural(sole, way));
                let far = (ankle - sole.place + way).with_y(0.0).length();
                let reach = self.length() * REACH;
                ankle.y + (reach * reach - far * far).max(0.0).sqrt()
            };
            allows(a, -way).min(allows(b, way))
        };
        let most = |i: usize, sole: &Sole, farthest: f64| self.highest(sole, [-1.0, 1.0][i], farthest).1;
        let before = between(&feet[0].from, &feet[1].from);
        let Some((i, (to, done))) = feet.iter().enumerate().find_map(|(i, step)| Some((i, step.to?))) else {
            return before.min(most(0, &feet[0].from, f64::INFINITY)).min(most(1, &feet[1].from, f64::INFINITY));
        };
        let after = if i == 0 { between(&to, &feet[1].from) } else { between(&feet[0].from, &to) };
        let done = done.clamp(0.0, 1.0);
        let before = before.min(most(i, &feet[i].from, near(done)));
        let after = after.min(most(i, &to, near(1.0 - done)));
        let height = before + (after - before) * done;
        height.min(most(1 - i, &feet[1 - i].from, f64::INFINITY))
    }
}

/// Left, then right. `place` is the point on the ground below them and `faces` where they look: -Z, and +Y up.
pub fn legs(build: &Build, place: DVec3, faces: DQuat, feet: &[Step; 2]) -> [Leg; 2] {
    let body = Body { build, place, faces };
    let height = body.hips(feet);
    [(0, -1.0), (1, 1.0)].map(|(i, side)| {
        let (held, ankle) = body.foot(&feet[i], side, height);
        let hip = body.hip(side, height);
        let (knee, ankle) = bend(build, hip, ankle, faces * DVec3::NEG_Z);
        let [heel, ball, tip] = held.points(build).map(|point| ankle + point);
        Leg { hip, knee, ankle, heel, ball, tip }
    })
}

/// Where the knee is, and the ankle, which comes along when it is too far away.
fn bend(build: &Build, hip: DVec3, ankle: DVec3, ahead: DVec3) -> (DVec3, DVec3) {
    let (thigh, shin) = (build.thigh, build.shin);
    let way = ankle - hip;
    let along = way.try_normalize().unwrap_or(DVec3::NEG_Y);
    let most = thigh + shin;
    let far = way.length().clamp((thigh - shin).abs() + 0.01 * most, most * (1.0 - 1e-9));
    // How far down the line from hip to ankle the knee is, and how far ahead of it.
    let down = (far * far + thigh * thigh - shin * shin) / (2.0 * far);
    let out = (thigh * thigh - down * down).max(0.0).sqrt();
    let ahead = (ahead - along * ahead.dot(along)).try_normalize().unwrap_or(DVec3::Y);
    (hip + along * down + ahead * out, hip + along * far)
}

#[cfg(test)]
mod expected;
