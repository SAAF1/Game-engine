//! Keeps a wind's sea from one picture to the next, so that its hundred waves aren't added up again for every point
//! of every picture.
//!
//! The waves are smooth: the shortest is 10 m long and needs two seconds to pass. So they are added up only at a few
//! moments a second and only every few metres, and everything between is a curve through those. Unlike the points of
//! [`super::view_grid`], these nodes stay at their place in the world, so nothing changes when the camera moves.
//!
//! Nodes come in tiles, and tiles in levels of growing size for the distance. This file decides on the processor
//! which tiles are in view and which of their moments have to be worked out. `view_grid.wesl` does the rest.

use super::sea::{Swell, WaveTerm};
use bevy::{prelude::*, render::render_resource::ShaderType};
use eng_core::{DVec3, GRAVITY};
use std::{collections::HashMap, f32::consts::PI};

pub const LEVELS: usize = 12;
/// Metres between the nodes of the first level. Each level is half as many again, twice in two.
const FINEST: f32 = 2.0;
/// Along each side of a tile. The nodes on its edges belong to its neighbours too.
const CELLS: i32 = 8;
const NODES: u64 = 81;
/// Two moments of six numbers. The shader has the same.
const NODE_BYTES: u64 = 48;
/// The GPU's buffer has room for this many tiles, 96 MB. The shader has the same. Lenses of 25 to 45 degrees need the most, 18000.
const MOST_TILES: usize = 24576;
/// Nodes this many radians of a wave apart no longer hold it. Three quarters of that is where it starts to blur.
const SHORTEST: f32 = 3.0;
/// The time between two moments, in radians of a level's fastest wave. A straight line between them is off by at
/// most an eighth of its square: 2% of that wave.
const PATIENCE: f32 = 0.4;
/// Nodes are at most 2^(0.5 - this) times as far apart as the points that read them. Close by, where the water has to
/// be right to 5 cm, that is 0.7 times: a curve through them is off by a quarter as much as one through the points.
/// Further out it is 1.2 times, and both together stay below half a pixel.
const FINER: [f32; 2] = [1.0, 0.25];
/// Where that changes, in metres.
const NEAR: f32 = 160.0;
/// Through narrower lenses, in radians, water looks so large that the moments are up to twice as close together.
const NARROW: f32 = 0.15;
/// How many pictures a tile out of view is kept for.
const LINGER: u32 = 20;

/// After the nodes there is room for what `work_out_spread` and `work_out_hidden` find out, 8 bytes each.
pub fn buffer_bytes() -> u64 {
    MOST_TILES as u64 * NODES * NODE_BYTES + (3 * 8192 + 129 * 33) * 8
}

/// One level for the shader.
#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct LevelTerms {
    /// Where the table's first tile starts, along Bevy's x and z.
    corner: Vec2,
    spacing: f32,
    /// Rings from this distance on use the next level.
    until: f32,
    /// Where its part of the table starts, and how many tiles that has along x and z.
    table: UVec3,
    /// Only the longest waves are in this level.
    waves: u32,
    /// Makes up for the missing ones where crests break.
    crests: f32,
}

#[derive(ShaderType, Clone, Copy, Debug)]
pub struct KeptTerms {
    levels: [LevelTerms; LEVELS],
    /// Longest first.
    waves: [WaveTerm; super::sea::MAX_WAVES],
    /// The largest height and the largest way sideways that a node can hold.
    largest: Vec2,
    /// How many levels are in use. Beyond them the sea is flat.
    count: u32,
    /// Where the work starts in the table.
    jobs: u32,
    /// What turns a squeeze into the steepness of crests, or 0 if the waves aren't sharp.
    sharp: f32,
}

impl Default for KeptTerms {
    fn default() -> Self {
        Self {
            levels: [LevelTerms::default(); LEVELS],
            waves: [WaveTerm::default(); super::sea::MAX_WAVES],
            largest: Vec2::ONE,
            count: 0,
            jobs: 0,
            sharp: 0.0,
        }
    }
}

/// What the GPU has to do for one picture.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Whether all of it is new, so that it doesn't matter if the GPU missed the one before.
    pub fresh: bool,
    /// Counts up, so that the render world can tell whether it missed one.
    pub number: u64,
    pub terms: KeptTerms,
    /// For each tile of each level: its slot, how far its second moment counts, and one part of a second over the time
    /// between them. Then the jobs, two entries each: slot and moment, level; the tile's corner, seconds from now.
    pub table: Vec<UVec4>,
    pub jobs: u32,
}

/// What part of the sea a picture needs, seen from the eye.
#[derive(Clone, Copy, Debug)]
pub struct Reach<'a> {
    /// For each ring of points, its distance, and how far apart points are across the spokes.
    pub rings: &'a [(f32, f32)],
    /// The sector's middle and half its width, in radians from +x towards +z.
    pub middle: f32,
    pub half: f32,
    /// The height of the picture, in radians.
    pub lens: f32,
}

#[derive(Clone, Copy, Debug)]
struct Tile {
    slot: u32,
    /// Seconds of the two moments, in no order.
    moments: [f64; 2],
    seen: u32,
}

/// A level's place on the sea, which never changes.
#[derive(Clone, Copy, Debug, Default)]
struct Level {
    spacing: f32,
    waves: u32,
    crests: f32,
    /// Seconds between two moments.
    period: f64,
}

#[derive(Resource, Clone, Debug)]
pub struct Kept {
    levels: Vec<Level>,
    terms: KeptTerms,
    /// Which wave of the sea each of the sorted ones is.
    order: Vec<usize>,
    /// Water is hardly ever carried further than this.
    margin: f32,
    tiles: HashMap<(u8, IVec2), Tile>,
    free: Vec<u32>,
    pictures: u32,
    number: u64,
}

impl Kept {
    pub fn new(swell: &Swell) -> Self {
        let waves = &swell.terms(DVec3::ZERO, 0.0)[..swell.real];
        let mut order: Vec<usize> = (0..waves.len()).collect();
        order.sort_by(|a, b| waves[*a].k.total_cmp(&waves[*b].k));
        let steep =
            |order: &[usize]| order.iter().map(|i| (waves[*i].k * waves[*i].amplitude).powi(2)).sum::<f32>().sqrt();
        let all = steep(&order);
        let levels = (0..LEVELS)
            .map(|i| {
                let spacing = FINEST * 2f32.powf(i as f32 / 2.0);
                let count = order.partition_point(|i| waves[*i].k * spacing < SHORTEST);
                let fastest = count.checked_sub(1).map_or(1.0, |last| waves[order[last]].k);
                Level {
                    spacing,
                    waves: count as u32,
                    crests: all / steep(&order[..count]).max(all / 3.0).max(1e-9),
                    period: f64::from(PATIENCE) / (GRAVITY * f64::from(fastest)).sqrt(),
                }
            })
            .take_while(|level| level.waves > 0)
            .collect();
        // Sums of this many waves hardly ever pass six standard deviations.
        let most = |size: fn(&WaveTerm) -> f32| {
            let (sum, squares) = waves.iter().map(size).fold((0.0, 0.0), |(a, b), s| (a + s, b + s * s / 2.0));
            f32::min(sum, 6.0 * squares.sqrt()).max(1e-3)
        };
        let sideways = most(|w| w.sideways);
        let squeeze: f32 =
            waves.iter().map(|w| w.sideways).sum::<f32>() / waves.iter().map(|w| w.amplitude).sum::<f32>();
        let terms = KeptTerms {
            largest: Vec2::new(most(|w| w.amplitude), sideways),
            sharp: if squeeze > 0.05 { 1.0 / squeeze } else { 0.0 },
            ..default()
        };
        Self {
            levels,
            terms,
            order,
            margin: sideways,
            tiles: HashMap::new(),
            free: (0..MOST_TILES as u32).rev().collect(),
            pictures: 0,
            number: 0,
        }
    }

    /// Everything has to be worked out again.
    pub fn forget(&mut self) {
        self.tiles.clear();
        self.free = (0..MOST_TILES as u32).rev().collect();
    }

    /// `eye` is above this place of the world, and `origin` is Bevy's (0, 0, 0). `waves` belong to the same `time`.
    /// `None` if so much water is in view that there isn't room for it.
    pub fn plan(&mut self, reach: &Reach, eye: DVec3, origin: DVec3, waves: &[WaveTerm], time: f64) -> Option<Plan> {
        if self.terms.sharp == 0.0 {
            return None;
        }
        self.pictures += 1;
        self.number += 1;
        let fresh = self.tiles.is_empty();
        let mut terms = self.terms;
        for (term, i) in terms.waves.iter_mut().zip(&self.order) {
            *term = waves[*i];
        }
        let ends = self.ends(reach);
        let patience = f64::from(reach.lens / NARROW).clamp(0.5, 1.0);
        let mut plan = Plan { number: self.number, fresh, ..default() };
        let mut jobs = Vec::new();
        let mut start = 0.0;
        for (i, (level, until)) in self.levels.clone().into_iter().zip(ends).enumerate() {
            let side = f64::from(level.spacing) * f64::from(CELLS);
            terms.levels[i] =
                LevelTerms { spacing: level.spacing, until, waves: level.waves, crests: level.crests, ..default() };
            terms.count = i as u32 + 1;
            if until <= start {
                continue;
            }
            let wanted = in_view(eye, side, (start, until), self.margin + level.spacing, reach);
            start = until;
            let Some((low, high)) = wanted.iter().copied().fold(None, |ends, tile| {
                let (low, high) = ends.unwrap_or((tile, tile));
                Some((tile.min(low), tile.max(high)))
            }) else {
                continue;
            };
            let size = (high - low + IVec2::ONE).as_uvec2();
            let base = plan.table.len();
            terms.levels[i].corner =
                (DVec3::new(f64::from(low.x) * side, 0.0, f64::from(low.y) * side) - origin).as_vec3().xz();
            terms.levels[i].table = UVec3::new(base as u32, size.x, size.y);
            plan.table.resize(base + (size.x * size.y) as usize, UVec4::MAX);
            for place in wanted {
                let tile = self.keep(i, place, patience * level.period, time, &mut |slot, moment, at: f64| {
                    let corner = DVec3::new(f64::from(place.x) * side, 0.0, f64::from(place.y) * side) - origin;
                    let corner = corner.as_vec3().xz();
                    jobs.push(UVec4::new(slot * 2 + moment, i as u32, 0, 0));
                    jobs.push(UVec4::new(corner.x.to_bits(), corner.y.to_bits(), ((at - time) as f32).to_bits(), 0));
                })?;
                let [first, second] = tile.moments;
                let share = ((time - first) / (second - first)) as f32;
                let rate = (1.0 / (second - first)) as f32;
                let at = (place - low).as_uvec2();
                plan.table[base + (at.y * size.x + at.x) as usize] =
                    UVec4::new(tile.slot, share.to_bits(), rate.to_bits(), 0);
            }
        }
        (terms.jobs, plan.jobs) = (plan.table.len() as u32, jobs.len() as u32 / 2);
        plan.table.extend(jobs);
        plan.terms = terms;
        let (now, free) = (self.pictures, &mut self.free);
        self.tiles.retain(|_, tile| {
            let keep = now - tile.seen < LINGER;
            if !keep {
                free.push(tile.slot);
            }
            keep
        });
        Some(plan)
    }

    /// Up to which distance each level is used, so that its nodes are closer together than the points.
    fn ends(&self, reach: &Reach) -> Vec<f32> {
        let rings = reach.rings;
        let mut ends = vec![f32::MAX; self.levels.len()];
        let mut level = 0;
        for i in 0..rings.len() {
            let [before, here, after] = [i.saturating_sub(1), i, (i + 1).min(rings.len() - 1)].map(|i| rings[i].0);
            let spacing = (here - before).max(after - here).max(rings[i].1);
            while level < ends.len()
                && spacing > FINEST * 2f32.powf(level as f32 / 2.0 + FINER[usize::from(here > NEAR)])
            {
                ends[level] = here;
                level += 1;
            }
        }
        ends
    }

    /// Makes sure that `time` lies between a tile's two moments. `work` gets what has to be worked out.
    fn keep(
        &mut self,
        level: usize,
        place: IVec2,
        period: f64,
        time: f64,
        work: &mut dyn FnMut(u32, u32, f64),
    ) -> Option<Tile> {
        let key = (level as u8, place);
        if let Some(tile) = self.tiles.get_mut(&key) {
            tile.seen = self.pictures;
            let newer = usize::from(tile.moments[1] > tile.moments[0]);
            let (older, last) = (1 - newer, tile.moments[newer]);
            if time > last && time <= last + period {
                tile.moments[older] = last + period;
                work(tile.slot, older as u32, tile.moments[older]);
            }
            if (tile.moments[0].min(tile.moments[1])..=tile.moments[0].max(tile.moments[1])).contains(&time) {
                return Some(*tile);
            }
        }
        // Not all tiles that came into view together should become due together.
        let turn = (place.x.wrapping_mul(73_856_093) ^ place.y.wrapping_mul(19_349_663)).rem_euclid(8);
        let first = time - period * f64::from(turn) / 8.0;
        let moments = [first, first + period];
        let slot = match self.tiles.get(&key) {
            Some(tile) => tile.slot,
            None => self.room()?,
        };
        let tile = Tile { slot, moments, seen: self.pictures };
        self.tiles.insert(key, tile);
        (0..2).for_each(|i| work(slot, i, moments[i as usize]));
        Some(tile)
    }

    fn room(&mut self) -> Option<u32> {
        if self.free.is_empty() {
            let (now, free) = (self.pictures, &mut self.free);
            self.tiles.retain(|_, tile| {
                if tile.seen != now {
                    free.push(tile.slot);
                }
                tile.seen == now
            });
        }
        self.free.pop()
    }
}

/// The tiles between two distances that the picture may show.
fn in_view(eye: DVec3, side: f64, (from, to): (f32, f32), margin: f32, reach: &Reach) -> Vec<IVec2> {
    let side_f = side as f32;
    let last = reach.rings.last().map_or(0.0, |ring| ring.0);
    let first = reach.rings.first().map_or(0.0, |ring| ring.0);
    let (from, to) = (from.max(first), to.min(last));
    if from > to {
        return Vec::new();
    }
    // Half a tile's diagonal around its middle.
    let round = side_f * std::f32::consts::FRAC_1_SQRT_2 + margin;
    let home = (eye.xz() / side).floor();
    let within = (eye.xz() / side - home).as_vec2() * side_f;
    let ahead = Vec2::from_angle(reach.middle);
    let mut tiles = Vec::new();
    let most = ((to + round) / side_f).ceil() as i32;
    for z in -most..=most {
        for x in -most..=most {
            let middle = (Vec2::new(x as f32, z as f32) + 0.5) * side_f - within;
            let away = middle.length();
            if away > to + round || away < from - round {
                continue;
            }
            if away > round && reach.half < PI {
                let off = middle.angle_to(ahead).abs();
                if off > reach.half + (round / away).min(1.0).asin() {
                    continue;
                }
            }
            tiles.push(home.as_ivec2() + IVec2::new(x, z));
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::super::{
        grid::View,
        view_grid::{GridTerms, Spacings},
    };
    use super::*;
    use eng_ocean::SeaState;

    fn grid(swell: &Swell, spacings: &Spacings, fov: f32, height: f32, turn: f32) -> GridTerms {
        let lens = PerspectiveProjection { fov: fov.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() };
        let ahead = Vec3::new(turn.sin(), if fov < 20.0 { -0.01 } else { -0.1 }, -turn.cos());
        let place = Transform::from_xyz(5.0, height, 7.0).looking_to(ahead, Vec3::Y);
        GridTerms::new(&View::new(&place, &Projection::Perspective(lens), 0.0), swell, spacings, 1440.0, false)
    }

    /// Two seconds of a camera that turns and moves. The points of every picture need water that is there, and all
    /// of it together has to be far less work than adding up all waves at each point.
    #[test]
    fn every_point_finds_its_water_for_little_work() {
        for sea in
            [include_str!("../../../../scenarios/storm.sea.ron"), include_str!("../../../../scenarios/m2.sea.ron")]
        {
            let swell = Swell::new(&SeaState::from_ron(sea).unwrap());
            let spacings = Spacings::new(&swell);
            for (fov, height) in [
                (50.0, 6.0),
                (50.0, 40.0),
                (90.0, 3.0),
                (40.0, 6.0),
                (30.0, 18.0),
                (28.0, 11.0),
                (15.0, 11.0),
                (5.0, 11.0),
            ] {
                let mut kept = Kept::new(&swell);
                let (mut work, mut before) = (0, 0);
                for picture in 0..120 {
                    let time = 100.0 + f64::from(picture) / 60.0;
                    let origin = DVec3::new(3000.0, 0.0, -7000.0 + f64::from(picture) * 0.1);
                    // Nobody turns a spyglass as fast as their head.
                    let turn = picture as f32 * 0.005 * f32::min(fov / 30.0, 1.0);
                    let grid = grid(&swell, &spacings, fov, height, turn);
                    let waves = swell.terms(origin, time);
                    let plan = grid.plan(&mut kept, origin, &waves, time, fov.to_radians()).expect("too little room");
                    for (at, r) in grid.places(23, 17) {
                        let level = plan.terms.levels[..plan.terms.count as usize].iter().find(|level| r < level.until);
                        let Some(level) = level else { continue };
                        // Water may come from this far to either side.
                        for side in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                            let place = (at + side * kept.margin - level.corner) / (level.spacing * CELLS as f32);
                            let tile = place.floor().as_ivec2();
                            let UVec3 { x: start, y: across, z: deep } = level.table;
                            let inside = tile.min_element() >= 0 && tile.x < across as i32 && tile.y < deep as i32;
                            assert!(inside, "{fov} degrees, {r} m away: outside of the table");
                            let entry = plan.table[(start + tile.y as u32 * across + tile.x as u32) as usize];
                            assert_ne!(entry.x, u32::MAX, "{fov} degrees, {r} m away: no water");
                            let share = f32::from_bits(entry.y);
                            assert!((-1e-3..=1.001).contains(&share), "{share} of the way between two moments");
                        }
                    }
                    let sums = |jobs: &[UVec4]| {
                        let waves = jobs.chunks(2).map(|job| u64::from(plan.terms.levels[job[0].y as usize].waves));
                        NODES * waves.sum::<u64>()
                    };
                    if picture > 0 {
                        work += sums(&plan.table[plan.terms.jobs as usize..]);
                        before += 2 * u64::from(grid.count()) * swell.real as u64;
                    }
                }
                let less = before as f32 / work as f32;
                println!("{fov} degrees, {height} m up: {} tiles, {less:.0} times less work", kept.tiles.len());
                // The narrowest lenses need every moment twice as often.
                let enough = if fov < 10.0 { 10.0 } else { 15.0 };
                assert!(
                    less > enough || grid(&swell, &spacings, fov, height, 0.0).count() < 10_000,
                    "only {less:.1} times less work"
                );
            }
        }
    }

    #[test]
    fn time_can_stand_still_and_jump() {
        let swell = Swell::new(&SeaState::from_ron(include_str!("../../../../scenarios/m2.sea.ron")).unwrap());
        let spacings = Spacings::new(&swell);
        let grid = grid(&swell, &spacings, 50.0, 10.0, 0.0);
        let mut kept = Kept::new(&swell);
        let mut jobs = |time: f64| {
            grid.plan(&mut kept, DVec3::ZERO, &swell.terms(DVec3::ZERO, time), time, 0.9).expect("too little room").jobs
        };
        let all = jobs(5.0);
        assert_eq!(jobs(5.0), 0, "work although time stands still");
        assert!(jobs(5.01) < all / 4);
        assert_eq!(jobs(50.0), all, "after a jump everything is new");
        assert_eq!(jobs(5.0), all, "and after one back too");
    }
}
