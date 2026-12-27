//! Where waves slap a hull: at her sides and stern as well as her bow.
//!
//! The sea and the recorded trail say how fast water and planks meet at every moment, so nothing is remembered between
//! pictures. A trail point is half a second old at most. What happens until the next one is worked out ahead, as if she
//! kept moving the way she does, so spray leaves the hull when the wave hits it and not when the next point is there.

use super::{
    Prepared,
    aboard::DRY,
    film::{STATIONS, Sides},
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
/// Looks at each place for one trail point: one before it, those up to the next point, and one after that.
const LOOKS: usize = 7;
/// Water that meets a hull more gently than this only laps at it, m/s.
const GENTLE: f64 = 0.6;
/// Seconds that spray stays in the air at most.
pub const FLIGHT: f64 = 3.5;
/// Further away than this nobody can see it.
const REACH: f32 = 400.0;

/// Part of a hull at calm water, in the ship's own space.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    middle: DVec3,
    outward: DVec3,
    /// Half its length.
    half: f64,
    /// Height of the rail above `middle`.
    rail: f64,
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
    /// How far the sea stood over the rail, metres. Nothing is thrown up then.
    pub over: f64,
}

impl Blow {
    /// How fast the first water leaves, m/s. Water caught between wave and hull leaves faster than it came, the more
    /// so the harder it was hit. No two waves are the same shape when they strike.
    pub fn fastest(&self) -> f64 {
        let luck = 0.75 + 0.6 * (self.seed * 0.618_034).fract();
        (5.0 * luck * self.force.powf(1.4)).min(12.0)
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
        Piece { middle, outward, half, rail: top - middle.y }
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

/// The blows between `point` and the next one.
fn blows(ocean: &dyn WaterSurface, pieces: &[Piece], before: &TrailPoint, point: &TrailPoint) -> Vec<Blow> {
    let seconds = point.time - before.time;
    let moves = (point.pose.position - before.pose.position) / seconds;
    if !(0.0..2.0 * TRAIL_STEP).contains(&seconds) || moves.length() > FASTEST {
        return Vec::new();
    }
    let turned = point.pose.rotation * before.pose.rotation.inverse();
    let turns = if turned.w < 0.0 { -turned } else { turned }.to_scaled_axis() / seconds;
    let ahead = (point.pose.rotation * DVec3::NEG_Z).with_y(0.0).normalize_or_zero();
    // Sailing on makes the bow wave, which has its own spray. Here only what waves add counts, and a little of that.
    let sails = ahead * moves.dot(ahead).max(0.0);
    // One moment after the other, because the sea works out a new moment once for all places.
    let looks: [Vec<Blow>; LOOKS] = std::array::from_fn(|n| {
        let ahead_by = (n as f64 - 1.0) * LOOK;
        let time = point.time + ahead_by;
        let rotation = DQuat::from_scaled_axis(turns * ahead_by) * point.pose.rotation;
        let position = point.pose.position + moves * ahead_by;
        let look = |(i, piece): (usize, &Piece)| {
            let arm = rotation * piece.middle;
            let place = position + arm;
            let velocity = moves + turns.cross(arm);
            let outward = (rotation * piece.outward).with_y(0.0).normalize_or_zero();
            let sea = ocean.sample(place.x, place.z, time);
            let meets = (velocity - sails - sea.velocity).dot(outward);
            let rises = (sea.velocity.y - velocity.y).max(0.0);
            let above = sea.height - place.y;
            // Crests strike. In a trough the water flows back toward the other side, but there is nothing behind it.
            // And water over the rail has nothing left to strike: it comes on board.
            let stands = if above < piece.rail { ((above + 0.15) / 0.4).clamp(0.0, 1.0) } else { 0.0 };
            Blow {
                time,
                place: place.with_y(sea.height),
                outward: DVec2::new(outward.x, outward.z),
                half: piece.half,
                force: stands * (meets + 0.35 * rises + 0.12 * sails.dot(outward).max(0.0)),
                velocity,
                rail: piece.rail - above,
                seed: (time * 10.0).round() * 31.0 + i as f64 * 7.0,
                at: DVec2::new(piece.middle.x, piece.middle.z),
                faces: DVec2::new(piece.outward.x, piece.outward.z),
                stood: piece.middle.y + above,
                over: (above - piece.rail).max(0.0),
            }
        };
        pieces.iter().enumerate().map(look).collect()
    });
    let mut found = Vec::new();
    for i in (0..pieces.len()).filter(|i| pieces[*i].half > 0.05) {
        found.extend((1..LOOKS - 1).map(|n| (looks[n - 1][i].force, looks[n][i], looks[n + 1][i].force)).filter_map(
            |(before, blow, after)| {
                (blow.over > 0.0 || blow.force > GENTLE && blow.force > before && blow.force >= after).then_some(blow)
            },
        ));
    }
    found
}

/// The blows of each ship by her name, back to those whose water has just dried.
#[derive(Resource, Clone, Default)]
pub struct Blows(pub Vec<(String, Vec<Blow>)>);

pub type Learnt = Vec<([TrailPoint; 2], Vec<Blow>)>;

/// `known` holds what was worked out for earlier pictures. The outcome is the same without it.
fn learn(
    ocean: &dyn WaterSurface,
    pieces: &[Piece],
    trail: impl Iterator<Item = TrailPoint> + Clone,
    now: f64,
    known: &mut Learnt,
) -> Vec<Blow> {
    let mut old = std::mem::take(known);
    let pairs =
        trail.clone().zip(trail.skip(1)).filter(|(_, point)| (0.0..DRY + TRAIL_STEP).contains(&(now - point.time)));
    for (before, point) in pairs {
        let pair = [before, point];
        let at = old.iter().position(|(known, _)| *known == pair);
        known.push(at.map_or_else(|| (pair, blows(ocean, pieces, &before, &point)), |at| old.swap_remove(at)));
    }
    known.iter().flat_map(|(_, blows)| blows).copied().filter(move |blow| blow.time <= now).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn feel(
    prepared: Res<Prepared>,
    (frame, origin, trails): (Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut hulls: Local<HashMap<String, (Vec<Piece>, Learnt)>>,
    mut found: ResMut<Blows>,
) {
    let Ok(eye) = camera.single() else { return };
    found.0.clear();
    let now = frame.0.time;
    for (name, mask) in &prepared.masks {
        let Some(object) = frame.0.objects.iter().find(|o| o.name == *name) else { continue };
        let (Some(trail), Some(sides)) = (trails.0.get(name), prepared.sides.get(name)) else { continue };
        if to_render(object.value.position, &origin).distance(eye.translation) > REACH {
            continue;
        }
        let (pieces, known) = hulls.entry(name.clone()).or_insert_with(|| (pieces(sides, mask), Learnt::new()));
        found.0.push((name.clone(), learn(&*prepared.ocean, pieces, trail.iter().copied(), now, known)));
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

    /// Of a ship that lies still for `seconds`.
    fn still(ocean: &dyn WaterSurface, seconds: f64) -> Vec<Blow> {
        let point = |i: u32| TrailPoint { time: f64::from(i) * TRAIL_STEP, pose: Pose::IDENTITY, sailed: 0.0 };
        let pieces = hull();
        let steps = (seconds / TRAIL_STEP) as u32;
        (1..steps).flat_map(|i| blows(ocean, &pieces, &point(i - 1), &point(i))).collect()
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
        let found = blows(&FlatWater::default(), &hull(), &tilted(0.0, 0.0), &tilted(0.5, -0.5));
        assert!(found.iter().all(|blow| blow.outward.x > 0.5), "{found:?}");
    }

    #[test]
    fn blows_are_the_same_however_often_one_looks() {
        let (ocean, pieces) = (windy(), hull());
        let trail: Vec<_> =
            (0..40).map(|i| TrailPoint { time: i as f64 / 2.0, pose: Pose::IDENTITY, sailed: 0.0 }).collect();
        let at = |now: f64, known: &mut Learnt| {
            learn(&ocean, &pieces, trail.iter().filter(|p| p.time < now).copied(), now, known)
        };
        let mut known = Learnt::new();
        for i in 0..90 {
            let now = 10.03 + f64::from(i) * 0.1;
            assert_eq!(at(now, &mut known), at(now, &mut Learnt::new()), "at {now}");
        }
    }
}
