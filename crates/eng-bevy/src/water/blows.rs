//! Where waves slap a hull: at her sides and stern as well as her bow.
//!
//! The sea and the recorded trail say how fast water and planks meet at every moment, so nothing is remembered between
//! pictures. A trail point is half a second old at most. What happens until the next one is worked out ahead, as if she
//! kept moving the way she does, so spray leaves the hull when the wave hits it and not when the next point is there.

use super::{
    LooseWater, Prepared,
    aboard::DRY,
    film::{STATIONS, Sides},
    hulls::MAX_HULLS,
    splash::NoSplashes,
};
use crate::{
    play::{FASTEST, TRAIL_STEP, TrailPoint, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, to_render},
};
use bevy::math::DVec2;
use bevy::{platform::collections::HashMap, prelude::*};
use eng_assets::MaskMesh;
use eng_core::{DQuat, DVec3, GRAVITY};
use eng_ocean::WaterSurface;

/// Pieces of each side that are struck as one.
const PIECES: usize = 10;
/// Both sides and the stern.
const PLACES: usize = 2 * PIECES + 1;
/// Seconds between two looks at the water.
const LOOK: f64 = 0.1;
/// Looks at each place for one trail point, the first at its own time. Blows are found at those between the first and
/// the last, which is where the next point takes over.
const LOOKS: usize = 7;
/// How much higher a crest gets where a hull stops it: this part of its height above calm water. A long smooth wall that
/// no water gets round would double it. Where a hull only dips into the sea, none is stopped.
const PILES: f64 = 0.8;
/// How much of the speed at which water rises along a hull is square to her planks: the sine of how far they lean out near
/// the water. 20 degrees, measured on a brig, at her bow no more than elsewhere. Upright planks slide past it.
const LEANS: f64 = 0.35;
/// Water that meets a hull more gently than this only laps at it, m/s.
const GENTLE: f64 = 0.6;
/// Seconds that spray stays in the air at most.
pub const FLIGHT: f64 = 3.5;
/// Further away than this nobody can see it.
const REACH: f32 = 400.0;
/// A place this far under water is no longer a rail that the sea comes over, metres.
const SWAMPED: f64 = 2.0;

/// How many moments of the sea one picture may work out, the newest first. After a jump to another ship a window fills in
/// the last half minute over a few pictures rather than stop for it. Stills need all of it at once.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moments(pub usize);

impl Default for Moments {
    fn default() -> Self {
        Self(usize::MAX)
    }
}

/// Part of a hull at calm water, in the ship's own space.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub middle: DVec3,
    pub outward: DVec3,
    /// Half its length.
    half: f64,
    /// Height of the rail above `middle`, and how much further out it is.
    rail: f64,
    flares: f64,
}

#[cfg(test)]
impl Piece {
    pub fn at(middle: DVec3, outward: DVec3) -> Self {
        Self { middle, outward, half: 1.0, rail: 1.0, flares: 0.0 }
    }

    pub fn of(self, half: f64, rail: f64) -> Self {
        Self { half, rail, ..self }
    }
}

/// A wave hit a hull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub time: f64,
    /// On the hull, at the water.
    pub place: DVec3,
    /// Away from the hull, level.
    pub outward: DVec2,
    pub half: f64,
    /// How fast water and hull met, m/s.
    pub force: f64,
    /// From 0 for a wave that ran into her side to 1 for her bow that came down on one, which throws it out.
    pub slams: f64,
    /// Of the hull there.
    pub velocity: DVec3,
    /// Height of the rail above `place`.
    pub rail: f64,
    pub seed: f64,
    /// `place` from above, and `outward`, both in the ship's own space.
    pub at: DVec2,
    pub faces: DVec2,
    /// Height of the water there, in the ship's own space too.
    pub stood: f64,
    /// How much further out than `place` the rail is, metres.
    pub flares: f64,
    /// How far the sea stood over the rail, metres. Nothing is thrown up then.
    pub over: f64,
    /// How far it stood above where calm water does, metres.
    pub high: f64,
    pub brings: Brings,
}

/// How much of a wave comes over the rail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Brings {
    /// As much as waves like it do.
    #[default]
    Likely,
    /// None: the simulation says what comes over, and that is a [`Blow`] of its own.
    Nothing,
    /// What the simulation let in.
    Known(Comes),
}

/// The sea beside one piece of a hull at one moment: its height with what piles up against the hull, and how fast its
/// water moves, in the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beside {
    pub height: f64,
    /// How hard it presses on a hole in the hull besides, as metres of water. It doesn't stand that high: what a blow
    /// sends up the side is a [`Blow`]'s own.
    pub presses: f64,
    pub speed: Vec3,
}

impl Blow {
    /// How fast the first water leaves, m/s. Water caught between wave and hull leaves faster than it came, the more
    /// so the harder it was hit. No two waves are the same shape when they strike.
    pub fn fastest(&self) -> f64 {
        let luck = 0.75 + 0.6 * (self.seed * 0.618_034).fract();
        // A bow that falls onto a wave shuts it in on both sides, and it bursts out.
        (4.2 * luck * self.force.powf(1.3) * (1.0 + 0.3 * self.slams)).min(13.0 + 2.5 * self.slams)
    }

    /// How fast the body of it goes up the side, m/s. Only the drops get to be faster: a wave that a wall stops turns
    /// upward with about twice the speed at which they met.
    pub fn climbs(&self) -> f64 {
        2.0 * self.force * (1.0 + 0.3 * self.slams)
    }

    /// How much higher the sea gets at the side because the hull stops it, metres. What a
    /// blow throws up starts from there.
    pub fn heaps(&self) -> f64 {
        heaps(self.high, self.place.y)
    }

    /// How far up the planks it has been `ago` seconds later, from the water.
    pub fn climbed(&self, ago: f64) -> f64 {
        let ago = ago.clamp(0.0, self.fastest() / GRAVITY);
        (self.fastest() * ago - GRAVITY * ago * ago / 2.0).min(self.rail)
    }

    /// How high that gets above the water, metres.
    pub fn height(&self) -> f64 {
        self.fastest().powi(2) / (2.0 * GRAVITY)
    }
}

/// How high a rail stands above the floor behind it, metres.
pub const BULWARK: f64 = 1.1;

/// How much of the wind's speed thrown water takes on while it flies.
pub const CARRIED: f64 = 0.5;

/// The same for the body of a wave, which is far too heavy to be blown away like drops.
const PUSHED: f64 = 0.15;
/// What part of the speed at which wave and hull met the water keeps when it has been thrown up along the side.
const RUNS_ON: f64 = 0.3;

/// How the body of a wave comes over an edge: the top of one that stands higher, or what runs up the side of one that hit
/// hard. The drops in the air, the sheet they tear from and the water on deck all follow this one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comes {
    /// Seconds after the wave struck until the first of it is over the edge.
    pub after: f64,
    /// How far below the edge the sea stands, metres. 0 if it stands above.
    pub climbs: f64,
    /// How fast it passes the edge, upward and inward, m/s.
    pub upward: f64,
    pub inward: f64,
    /// How deep it falls from there to the floor, metres, and for how many seconds.
    pub falls: f64,
    pub flight: f64,
    /// Seconds for which more comes.
    pub lasts: f64,
    /// Half as wide as it is along the edge, metres.
    pub half: f64,
    /// How much comes over each metre of the edge, m².
    pub much: f64,
}

impl Comes {
    /// How far inside the edge it comes down, metres.
    pub fn lands(&self) -> f64 {
        self.inward * self.flight
    }
}

impl Blow {
    /// Nothing if the sea stayed below the rail and too little was thrown over it, or the hull moved away from under it.
    pub fn comes(&self, wind: DVec2) -> Option<Comes> {
        match self.brings {
            Brings::Likely => {}
            Brings::Nothing => return None,
            Brings::Known(comes) => return Some(comes),
        }
        let meets = (DVec2::new(self.velocity.x, self.velocity.z) - wind * PUSHED).dot(self.outward);
        let inward = meets + RUNS_ON * self.force;
        let over = self.over.min(1.5);
        let above = self.climbs().powi(2) / (2.0 * GRAVITY) + self.heaps() - self.rail;
        let hard = (above / 3.0).clamp(0.0, 1.0) * ((inward - 0.5) / 2.5).clamp(0.0, 1.0);
        // What a bow that comes down on the sea presses aside goes away from her.
        let stays = 1.0 - 0.6 * self.slams;
        let (climbs, falls, upward, inward, lasts, much) = if over > 0.0 {
            (0.0, self.over + BULWARK, 1.4 + over, 2.4 + 0.9 * over, 0.8 + 0.6 * over, 0.25 + 0.6 * over)
        } else if hard > 0.05 {
            (
                self.rail.max(0.0),
                BULWARK,
                2.8 + 2.2 * hard,
                2.1 + 1.3 * hard,
                0.6 + 0.6 * hard,
                (0.1 + 0.7 * hard) * stays,
            )
        } else {
            return None;
        };
        let after = ((upward * upward + 2.0 * GRAVITY * climbs).sqrt() - upward) / GRAVITY;
        let flight = (upward + (upward * upward + 2.0 * GRAVITY * falls).sqrt()) / GRAVITY;
        let half = self.half * (1.2 + 0.4 * hard);
        Some(Comes { after, climbs, upward, inward, falls, flight, lasts, half, much })
    }

    /// Where the edge is above `at`, from above, in the ship's own space.
    pub fn edge(&self) -> DVec2 {
        self.at + self.faces * self.flares
    }
}

/// How high the hull reaches near `z`, at `side` of its middle (1 for starboard).
fn rail(mask: &MaskMesh, z: f64, side: f64, reach: f64) -> Option<f64> {
    let corners = mask.vertices.iter().map(|v| v.as_dvec3());
    corners.filter(|v| (v.z - z).abs() < reach && v.x * side >= 0.0).map(|v| v.y).reduce(f64::max)
}

fn pieces(sides: &Sides, mask: &MaskMesh) -> Vec<Piece> {
    let length = sides[STATIONS - 1].z - sides[0].z;
    let at = |side: usize, part: f64| {
        let place = part * (STATIONS - 1) as f64;
        let first = (place as usize).min(STATIONS - 2);
        sides[side * STATIONS + first].lerp(sides[side * STATIONS + first + 1], place - first as f64)
    };
    let piece = |from: DVec3, to: DVec3, outward: DVec3, side: f64| {
        let middle = (from + to) / 2.0;
        let half = from.distance(to) / 2.0;
        let top = rail(mask, middle.z, side, half.max(0.1 * length)).unwrap_or(middle.y + 1.0);
        // How far out the highest part of the side beside this piece is.
        let near = |v: &DVec3| (v.z - middle.z).abs() < half.max(0.05 * length) && v.x * side >= 0.0 && v.y > top - 0.8;
        let mut out: Vec<f64> =
            mask.vertices.iter().map(|v| v.as_dvec3()).filter(near).map(|v| (v - middle).dot(outward)).collect();
        out.sort_by(f64::total_cmp);
        let flares = out.get(out.len() / 2).map_or(0.0, |out| out.clamp(-1.0, 2.5));
        Piece { middle, outward, half, rail: top - middle.y, flares }
    };
    let mut all = Vec::with_capacity(PLACES);
    for (side, sign) in [(0, 1.0), (1, -1.0)] {
        for i in 0..PIECES {
            // The outline ends in a point or a flat stern, whose sides aren't there.
            let part = |i: usize| 0.02 + 0.95 * i as f64 / PIECES as f64;
            let (from, to) = (at(side, part(i)), at(side, part(i + 1)));
            let along = to - from;
            let outward = DVec3::new(sign * along.z, 0.0, -sign * along.x).normalize_or(DVec3::X * sign);
            all.push(piece(from, to, outward, sign));
        }
    }
    let (from, to) = (at(1, 0.97), at(0, 0.97));
    all.push(piece(from.with_z(sides[STATIONS - 1].z), to.with_z(sides[STATIONS - 1].z), DVec3::Z, 0.0));
    all
}

/// How much higher a crest gets where a hull stops it, from how far it stands above the hull's line and above calm water,
/// metres. It can't go on, so it is thrown back.
fn heaps(above: f64, crest: f64) -> f64 {
    PILES * above.min(crest).max(0.0)
}

/// How long after its trail point a look is worked out, seconds. A blow can only be told by the look after it, so that
/// must be there before the blow begins. No two are due at once, because each moment of a windy sea takes a while.
fn due(look: usize) -> f64 {
    match look {
        0 => 0.0,
        1 => 0.033,
        _ => (look as f64 - 1.0) * LOOK - 0.034,
    }
}

/// How a ship moves at a trail point. `None` if she jumped there.
#[derive(Clone, Copy)]
struct Course {
    from: TrailPoint,
    moves: DVec3,
    turns: DVec3,
    /// Sailing on makes the bow wave, which has its own spray. Here only what waves add counts, and a little of that.
    sails: DVec3,
}

impl Course {
    fn of([before, point]: &[TrailPoint; 2]) -> Option<Self> {
        let seconds = point.time - before.time;
        let moves = (point.pose.position - before.pose.position) / seconds;
        if !(0.0..2.0 * TRAIL_STEP).contains(&seconds) || moves.length() > FASTEST {
            return None;
        }
        let turned = point.pose.rotation * before.pose.rotation.inverse();
        let turns = if turned.w < 0.0 { -turned } else { turned }.to_scaled_axis() / seconds;
        let ahead = (point.pose.rotation * DVec3::NEG_Z).with_y(0.0).normalize_or_zero();
        Some(Self { from: *point, moves, turns, sails: ahead * moves.dot(ahead).max(0.0) })
    }

    /// How each piece meets the water at look `n`, if she goes on as she did.
    fn look(&self, ocean: &dyn WaterSurface, pieces: &[Piece], n: usize) -> (Vec<Blow>, Vec<Beside>) {
        let Self { from, moves, turns, sails } = *self;
        let ahead_by = n as f64 * LOOK;
        let time = from.time + ahead_by;
        let rotation = DQuat::from_scaled_axis(turns * ahead_by) * from.pose.rotation;
        let position = from.pose.position + moves * ahead_by;
        let look = |(i, piece): (usize, &Piece)| {
            let arm = rotation * piece.middle;
            let place = position + arm;
            let velocity = moves + turns.cross(arm);
            let outward = outward(rotation, piece);
            let sea = ocean.sample(place.x, place.z, time);
            let meets = (velocity - sails - sea.velocity).dot(outward);
            let rises = (sea.velocity.y - velocity.y).max(0.0);
            let above = sea.height - place.y;
            // Crests strike. In a trough the water flows back toward the other side, but there is nothing behind it.
            // And water over the rail has nothing left to strike: it comes on board.
            // A bow is wider above, so when she falls into a wave she presses it aside before it is up to her line.
            let bow = (-2.0 * piece.outward.z).clamp(0.0, 1.0);
            let from = 0.15 + 0.45 * bow;
            let stands = if above < piece.rail { ((above + from) / 0.4).clamp(0.0, 1.0) } else { 0.0 };
            let slams = LEANS * rises;
            let blow = Blow {
                time,
                place: place.with_y(sea.height),
                outward: DVec2::new(outward.x, outward.z),
                half: piece.half,
                force: stands * (meets.max(-0.5 * slams) + slams + 0.12 * sails.dot(outward).max(0.0)),
                slams: bow * (rises / (rises + meets.max(0.0) + 0.5)),
                velocity,
                rail: piece.rail - above,
                seed: (time * 10.0).round() * 31.0 + i as f64 * 7.0,
                at: DVec2::new(piece.middle.x, piece.middle.z),
                faces: DVec2::new(piece.outward.x, piece.outward.z),
                stood: piece.middle.y + above,
                flares: piece.flares,
                over: Some(above - piece.rail).filter(|over| (0.0..SWAMPED).contains(over)).unwrap_or(0.0),
                high: above.max(0.0),
                brings: Brings::Likely,
            };
            let height = sea.height + heaps(above, sea.height);
            let presses = blow.force * blow.force / (2.0 * GRAVITY);
            (blow, Beside { height, presses, speed: sea.velocity.as_vec3() })
        };
        pieces.iter().enumerate().map(look).unzip()
    }
}

/// Which way a piece throws water, level.
fn outward(rotation: DQuat, piece: &Piece) -> DVec3 {
    let level = |way: DVec3| (rotation * way).with_y(0.0).try_normalize();
    // On a ship that lies flat on the water, one side looks straight down and the other up. Water goes out from under
    // her on the side that her masts are on.
    level(piece.outward).or_else(|| level(DVec3::Y)).unwrap_or(DVec3::X)
}

/// What is known of the time between a trail point and the next one.
struct Stretch {
    pair: [TrailPoint; 2],
    course: Option<Course>,
    looks: Vec<Vec<Blow>>,
    /// The sea at each of those, for longer.
    seas: Vec<Vec<Beside>>,
    found: Vec<Blow>,
}

impl Stretch {
    fn new(pair: [TrailPoint; 2]) -> Self {
        Self { pair, course: Course::of(&pair), looks: Vec::new(), seas: Vec::new(), found: Vec::new() }
    }

    /// The time of its next look, if that is due.
    fn next(&self, now: f64) -> Option<f64> {
        let n = self.looks.len();
        (self.course.is_some() && n < LOOKS && self.pair[1].time + due(n) <= now)
            .then(|| self.pair[1].time + n as f64 * LOOK)
    }

    fn look(&mut self, ocean: &dyn WaterSurface, pieces: &[Piece]) {
        let Some(course) = &self.course else { return };
        let (blows, sea) = course.look(ocean, pieces, self.looks.len());
        self.looks.push(blows);
        self.seas.push(sea);
        // The look between `before` and `after`.
        let middle = self.looks.len() - 1 == LOOKS / 2 + 1;
        let [.., before, blows, after] = &self.looks[..] else { return };
        for ((blow, before), after) in blows.iter().zip(before).zip(after).filter(|((blow, _), _)| blow.half > 0.05) {
            let peak = blow.force > GENTLE && blow.force > before.force && blow.force >= after.force;
            // A rail can stay under for minutes. Water comes aboard while the sea rises over it, most when it stands
            // highest, and what is there when it goes down again stays.
            let over = [before.over, blow.over, after.over];
            let highest = over[1] > over[0] && over[1] >= over[2];
            let comes = blow.over > 0.0 && (highest || over[2] == 0.0 || middle && over[2] > over[0] + 0.06);
            if comes || peak {
                self.found.push(*blow);
            }
        }
        if self.looks.len() == LOOKS {
            self.looks.iter_mut().for_each(|look| *look = Vec::new());
        }
    }
}

/// What is known of one ship.
#[derive(Default)]
pub struct Known {
    pub pieces: Vec<Piece>,
    stretches: Vec<Stretch>,
}

impl Known {
    /// Keeps the stretches of `trail` whose water isn't dry yet. The outcome is the same if none was known.
    fn follow(&mut self, trail: impl Iterator<Item = TrailPoint> + Clone, now: f64) {
        let mut old = std::mem::take(&mut self.stretches);
        let recent = |point: &TrailPoint| (0.0..DRY + TRAIL_STEP).contains(&(now - point.time));
        for (before, point) in trail.clone().zip(trail.skip(1)).filter(|(_, point)| recent(point)) {
            let pair = [before, point];
            let at = old.iter().position(|stretch| stretch.pair == pair);
            self.stretches.push(at.map_or_else(|| Stretch::new(pair), |at| old.swap_remove(at)));
        }
    }

    /// The sea beside each piece at `time`. Empty where it isn't known what she did then, `None` if it has not been looked
    /// at yet.
    pub fn sea(&self, time: f64) -> Option<Vec<Beside>> {
        // One that begins at this very moment may not be there yet.
        let Some(stretch) = self.stretches.iter().rev().find(|stretch| stretch.pair[1].time < time - 1e-6) else {
            return Some(Vec::new());
        };
        let looks = (time - stretch.pair[1].time) / LOOK;
        if stretch.course.is_none() || looks > (LOOKS - 1) as f64 + 1e-6 {
            return Some(Vec::new());
        }
        let first = (looks as usize).min(LOOKS - 2);
        let part = looks - first as f64;
        let (a, b) = (stretch.seas.get(first)?, stretch.seas.get(first + 1)?);
        let mix = |(a, b): (&Beside, &Beside)| Beside {
            height: a.height + (b.height - a.height) * part,
            presses: a.presses + (b.presses - a.presses) * part,
            speed: a.speed.lerp(b.speed, part as f32),
        };
        Some(a.iter().zip(b).map(mix).collect())
    }

    pub fn blows(&self, now: f64) -> Vec<Blow> {
        self.stretches.iter().flat_map(|stretch| &stretch.found).copied().filter(|blow| blow.time <= now).collect()
    }

    /// All there is to know until `now` of one that went along `trail`.
    #[cfg(test)]
    pub fn watch(&mut self, ocean: &dyn WaterSurface, trail: &[TrailPoint], now: f64) {
        self.follow(trail.iter().copied(), now);
        look_out(ocean, std::iter::once(self), now, usize::MAX);
    }
}

/// Takes every look that is due. The sea works out a moment once for all places, so all ships look at one moment before
/// any looks at the next. The newest come first, and `most` moments at a time.
fn look_out<'a>(ocean: &dyn WaterSurface, ships: impl Iterator<Item = &'a mut Known>, now: f64, most: usize) {
    let mut all: Vec<(&[Piece], &mut Stretch)> = ships
        .flat_map(|ship| {
            let pieces = &ship.pieces[..];
            ship.stretches.iter_mut().map(move |stretch| (pieces, stretch))
        })
        .collect();
    for _ in 0..most {
        let due = all.iter().filter_map(|(_, stretch)| Some((stretch.pair[1].time, stretch.next(now)?)));
        let Some((_, first)) = due.max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1))) else { return };
        for (pieces, stretch) in &mut all {
            if stretch.next(now) == Some(first) {
                stretch.look(ocean, pieces);
            }
        }
    }
}

/// What is known of each ship near enough, by her name.
#[derive(Resource, Default)]
pub struct Struck(pub HashMap<String, Known>);

/// The blows of each ship by her name, back to those whose water has just dried.
#[derive(Resource, Clone, Default)]
pub struct Blows(pub Vec<(String, Vec<Blow>)>);

pub fn feel(
    prepared: Res<Prepared>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut hulls: ResMut<Struck>,
    (mut found, off, most, loose): (ResMut<Blows>, Res<NoSplashes>, Res<Moments>, Res<LooseWater>),
) {
    let _time = crate::stats::time(5);
    if off.0 {
        if !found.0.is_empty() {
            *found = Blows::default();
        }
        return;
    }
    let hulls = &mut hulls.0;
    let Ok(eye) = camera.single() else { return };
    let now = frame.0.time;
    let far = |name: &String| {
        let object = frame.0.objects.iter().find(|o| o.name == *name)?;
        Some(to_render(object.value.position, &origin).distance(eye.translation)).filter(|far| *far < REACH)
    };
    let mut nearest: Vec<_> = prepared.masks.iter().filter_map(|(name, mask)| Some((far(name)?, name, mask))).collect();
    nearest.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut near = Vec::new();
    for (_, name, mask) in nearest.into_iter().take(MAX_HULLS) {
        let (Some(trail), Some(sides)) = (trails.0.get(name), prepared.sides.get(name)) else { continue };
        let new = || Known { pieces: pieces(sides, mask), stretches: Vec::new() };
        hulls.entry(name.clone()).or_insert_with(new).follow(trail.iter().copied(), now);
        near.push(name);
    }
    let near_ones = hulls.iter_mut().filter(|(name, _)| near.contains(name)).map(|(_, known)| known);
    look_out(&*prepared.past, near_ones, now, most.0);
    found.0 = near.iter().map(|name| (name.to_string(), hulls[*name].blows(now))).collect();
    let held = trails.3.0.back().filter(|_| loose.on);
    for (name, blows) in &mut found.0 {
        if held.is_some_and(|step| step.each.iter().any(|wave| wave.held.name == *name)) {
            // One truth: what comes over is in the water that lies there.
            blows.retain(|blow| blow.over == 0.0);
            blows.iter_mut().for_each(|blow| blow.brings = Brings::Nothing);
            blows.extend(trails.3.1.blows(name, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::film, *};
    use eng_core::Pose;
    use eng_ocean::{FlatWater, GerstnerOcean, SeaState};

    fn hull() -> Vec<Piece> {
        let sides = film::sides(&[], 0.0, [Vec3::new(-3.0, -2.0, -12.0), Vec3::new(3.0, 2.0, 12.0)]);
        let vertices = [-3.0, 3.0].iter().flat_map(|x| [-12.0, 0.0, 12.0].map(|z| Vec3::new(*x, 2.0, z))).collect();
        pieces(&sides, &MaskMesh { vertices, triangles: Vec::new() })
    }

    fn all(ocean: &dyn WaterSurface, pieces: &[Piece], pair: [TrailPoint; 2]) -> Vec<Blow> {
        let mut known = Known { pieces: pieces.to_vec(), stretches: vec![Stretch::new(pair)] };
        look_out(ocean, std::iter::once(&mut known), f64::MAX, usize::MAX);
        known.stretches.remove(0).found
    }

    /// Of a ship that lies still for `seconds`.
    fn still(ocean: &dyn WaterSurface, seconds: f64) -> Vec<Blow> {
        let point = |i: u32| TrailPoint { time: f64::from(i) * TRAIL_STEP, pose: Pose::IDENTITY, sailed: 0.0 };
        let pieces = hull();
        let steps = (seconds / TRAIL_STEP) as u32;
        (1..steps).flat_map(|i| all(ocean, &pieces, [point(i - 1), point(i)])).collect()
    }

    fn windy() -> GerstnerOcean {
        GerstnerOcean::new(SeaState::from_ron(include_str!("../../../../scenarios/m2_fresh_wind.sea.ron")).unwrap())
            .unwrap()
    }

    #[test]
    fn waves_slap_the_side_they_come_from_and_a_calm_sea_none() {
        assert!(still(&FlatWater::default(), 60.0).is_empty());
        let all = still(&windy(), 120.0);
        // Forces of the blows, for tuning: run with --nocapture.
        let mut forces: Vec<f64> = all.iter().map(|blow| blow.force).collect();
        forces.sort_by(f64::total_cmp);
        println!("{} blows in two minutes", forces.len());
        println!("{:.2?}", [0.1, 0.5, 0.9, 0.99].map(|part| forces[(part * (forces.len() - 1) as f64) as usize]));
        // The wind blows towards 210°, so its waves meet starboard and the bow.
        let at = |outward: DVec2| all.iter().filter(|b| b.outward.dot(outward) > 0.9).map(|b| b.force).sum::<f64>();
        assert!(at(DVec2::X) > 1.3 * at(DVec2::NEG_X), "{} {}", at(DVec2::X), at(DVec2::NEG_X));
    }

    #[test]
    fn a_ship_that_rolls_into_flat_water_throws_it_up_at_that_side() {
        let tilted = |time: f64, angle: f64| TrailPoint {
            time,
            pose: Pose { rotation: DQuat::from_rotation_z(angle), ..Pose::IDENTITY },
            sailed: 0.0,
        };
        // Water rises along the side that goes down.
        let found = all(&FlatWater::default(), &hull(), [tilted(0.0, 0.0), tilted(0.5, -0.5)]);
        assert!(found.iter().all(|blow| blow.outward.x > 0.5), "{found:?}");
    }

    /// A bow that dips into flat water at 2 m/s has no wave against her planks, only what they press aside.
    #[test]
    fn a_dipping_bow_throws_no_more_than_her_planks_press_aside() {
        let sinks = |time: f64| TrailPoint {
            time,
            pose: Pose { position: DVec3::NEG_Y * 2.0 * time, ..Pose::IDENTITY },
            sailed: 0.0,
        };
        let course = Course::of(&[sinks(0.0), sinks(0.3)]).unwrap();
        let bow = Piece::at(DVec3::NEG_Z * 12.0, DVec3::new(0.8, 0.0, -0.6));
        let (blows, _) = course.look(&FlatWater::default(), &[bow], 0);
        assert!((blows[0].force - 2.0 * LEANS).abs() < 1e-9 && blows[0].slams > 0.5, "{blows:?}");
    }

    #[test]
    fn only_a_high_sea_or_a_hard_hit_comes_over_the_rail() {
        let hit = |over: f64, force: f64| Blow {
            time: 0.0,
            place: DVec3::ZERO,
            outward: DVec2::X,
            half: 1.0,
            force,
            slams: 0.0,
            velocity: DVec3::X * 3.0,
            rail: if over > 0.0 { 0.0 } else { 1.5 },
            flares: 0.2,
            seed: 1.0,
            at: DVec2::new(3.0, 0.0),
            faces: DVec2::X,
            stood: 0.0,
            over,
            high: 1.0,
            brings: Brings::Likely,
        };
        let calm = DVec2::ZERO;
        assert_eq!(hit(0.0, 0.5).comes(calm), None);
        let (hard, high) = (hit(0.0, 3.5).comes(calm).unwrap(), hit(0.8, 1.0).comes(calm).unwrap());
        assert!(hard.after > 0.0 && high.after == 0.0, "only what starts below the rail has to climb");
        for comes in [hard, high] {
            // It is down on the planks when its flight ends.
            let fell = comes.upward * comes.flight - GRAVITY * comes.flight.powi(2) / 2.0;
            assert!((fell + comes.falls).abs() < 1e-9 && comes.lands() > 0.5, "{comes:?}");
        }
        let leaves = Blow { velocity: DVec3::NEG_X * 2.0, ..hit(0.0, 3.5) };
        assert!(leaves.comes(calm).is_none(), "she has moved away from under it");
    }

    /// Drops without a way to go would have no place in the picture either.
    #[test]
    fn a_ship_on_her_side_still_throws_water_somewhere() {
        use std::f64::consts::FRAC_PI_2;
        for piece in hull() {
            for angle in [-FRAC_PI_2, FRAC_PI_2] {
                for turned in [DQuat::from_rotation_z(angle), DQuat::from_rotation_x(angle)] {
                    let way = outward(turned, &piece);
                    assert!((way.length() - 1.0).abs() < 1e-9 && way.y == 0.0, "{way} for {piece:?} at {turned}");
                }
            }
        }
    }

    #[test]
    fn blows_are_the_same_however_often_one_looks() {
        let (ocean, pieces) = (windy(), hull());
        let trail: Vec<_> =
            (0..40).map(|i| TrailPoint { time: i as f64 / 2.0, pose: Pose::IDENTITY, sailed: 0.0 }).collect();
        let at = |now: f64, known: &mut Known| {
            known.follow(trail.iter().filter(|p| p.time < now).copied(), now);
            look_out(&ocean, std::iter::once(&mut *known), now, usize::MAX);
            known.blows(now)
        };
        let new = || Known { pieces: pieces.clone(), stretches: Vec::new() };
        let mut known = new();
        for i in 0..90 {
            let now = 10.03 + f64::from(i) * 0.1;
            assert_eq!(at(now, &mut known), at(now, &mut new()), "at {now}");
        }
    }

    /// Of a ship that is held for 40 s so deep that calm water stands `over` her rail.
    fn held_under(over: f64) -> Vec<Blow> {
        let pose = Pose { position: DVec3::NEG_Y * (2.0 + over), ..Pose::IDENTITY };
        let point = |i: u32| TrailPoint { time: f64::from(i) * TRAIL_STEP, pose, sailed: 0.0 };
        let (ocean, pieces) = (windy(), hull());
        (1..80).flat_map(|i| all(&ocean, &pieces, [point(i - 1), point(i)])).collect()
    }

    #[test]
    fn a_ship_held_under_water_collects_few_blows() {
        let counts = [0.3, 1.0, 3.0].map(|over| held_under(over).len());
        println!("{counts:?} blows in 40 s at {PLACES} places");
        assert!(counts[0] > 0, "the sea comes over a low rail");
        // One a second at each place is as much as waves can bring.
        assert!(counts.iter().all(|count| *count < 40 * PLACES), "{counts:?}");
        assert_eq!(counts[2], 0);
    }

    #[test]
    fn a_picture_works_out_only_so_many_moments_and_the_newest_first() {
        let (ocean, pieces) = (windy(), hull());
        let trail: Vec<_> =
            (0..40).map(|i| TrailPoint { time: i as f64 / 2.0, pose: Pose::IDENTITY, sailed: 0.0 }).collect();
        let mut known = [(); 2].map(|()| Known { pieces: pieces.clone(), stretches: Vec::new() });
        let now = 19.5;
        known.iter_mut().for_each(|known| known.follow(trail.iter().copied(), now));
        let looks = |known: &Known| known.stretches.iter().map(|s| s.looks.len()).collect::<Vec<_>>();
        look_out(&ocean, std::iter::once(&mut known[0]), now, 4);
        let first = looks(&known[0]);
        assert_eq!((first.iter().sum::<usize>(), first[0], first.last()), (4, 0, Some(&1)), "{first:?}");
        (0..200).for_each(|_| look_out(&ocean, std::iter::once(&mut known[0]), now, 4));
        look_out(&ocean, std::iter::once(&mut known[1]), now, usize::MAX);
        assert_eq!(known[0].blows(now), known[1].blows(now));
    }

    /// Each moment of a windy sea costs the same however many ships look at it.
    #[test]
    fn many_ships_ask_for_at_most_one_moment_in_a_picture() {
        #[derive(Default)]
        struct Counts(std::sync::Mutex<Vec<f64>>);
        impl WaterSurface for Counts {
            fn sample(&self, x: f64, z: f64, t: f64) -> eng_ocean::WaterSample {
                let mut asked = self.0.lock().unwrap();
                if asked.last() != Some(&t) {
                    asked.push(t);
                }
                FlatWater::default().sample(x, z, t)
            }
        }
        let point = |i: u32, ship: usize| TrailPoint {
            time: f64::from(i) * TRAIL_STEP,
            pose: Pose { position: DVec3::X * 100.0 * ship as f64, ..Pose::IDENTITY },
            sailed: 0.0,
        };
        let mut ships: Vec<_> = (0..8).map(|_| Known { pieces: hull(), stretches: Vec::new() }).collect();
        let sea = Counts::default();
        for picture in 0..240 {
            let now = f64::from(picture) / 60.0;
            for (i, ship) in ships.iter_mut().enumerate() {
                let trail: Vec<_> = (0..=(now / TRAIL_STEP) as u32).map(|n| point(n, i)).collect();
                ship.follow(trail.into_iter(), now);
            }
            look_out(&sea, ships.iter_mut(), now, usize::MAX);
            let asked = std::mem::take(&mut *sea.0.lock().unwrap());
            assert!(asked.len() <= 1, "{asked:?} at {now}");
        }
    }
}
