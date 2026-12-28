//! Loose water in an object: the sea comes in where it stands higher than an edge or a hole, the object's movement throws
//! it about, and it weighs on the object.

use crate::metrics::outline;
use crate::solid::walls;
use eng_assets::MaskMesh;
use eng_core::*;
use eng_ocean::WaterSurface;
use eng_ocean::pieces::{Cells, Felt, Kind, Outside, Put, Settings, Tank};
use eng_physics::{BodyState, Shape};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a jolt adds at most, m/s² and rad/s². A real one is over before any water has moved.
const JOLT: f64 = 40.0;
const TWIST: f64 = 4.0;
/// How white water is that breaks over an edge.
const BREAKS: f32 = 0.55;
/// Seconds over which the object's steady way through the sea is told from how the waves move it. Water finds its way
/// round something that moves steadily, all but this part.
const STEADY: f64 = 4.0;
const PARTS: f64 = 0.12;
/// A side stops the sea at most this far down, metres.
const STOPS: f64 = 2.5;
/// What comes down on the sea presses it aside this many times as fast.
const PRESSES: f64 = 0.6;
/// Water that is stopped leaps up a side this many times as fast as it came.
const LEAPS: f64 = 2.0;
/// What part of the water that is stopped leaps, and what part of its speed it keeps when it falls inward.
const SHEET: f64 = 0.25;
const RUNS_ON: f64 = 0.5;
/// How fast it still climbs past the edge, m/s.
const CLIMBS: f32 = 2.0;
/// The sea is looked at once for openings this many cells apart.
const PATCH: usize = 5;
/// The tops of the sides next to each other differ by less than this many cells, or the lower one is a ledge.
const LEDGE: usize = 2;
/// More cells than this take more memory and time than any object is worth.
const MOST_CELLS: usize = 4_000_000;

/// Loose water in an [`crate::Object`]. Its collision shape holds the water, to half a cell. With an interior mask in its
/// model the water has the room in the mask and above it. Without one it has all the room above the shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loose {
    pub settings: Settings,
    /// Metres that water can leap above the highest edge before it is lost.
    pub above: f32,
    /// Holes that the collision shape doesn't have. Each has to reach from the inside to the outside.
    pub holes: Vec<Hole>,
}

/// A box without walls, in the object's own space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub middle: Vec3,
    pub half: Vec3,
}

impl Default for Loose {
    fn default() -> Self {
        Self { settings: Settings::default(), above: 1.6, holes: Vec::new() }
    }
}

impl Loose {
    pub(crate) fn check(&self) -> Result<(), String> {
        let Settings { cell, piece, most, rounds, room_rounds, lively } = self.settings;
        let within = |name: &str, number: f64, low: f64, high: f64| {
            let fine = (low..=high).contains(&number);
            if fine { Ok(()) } else { Err(format!("`{name}` must be from {low} to {high}, not {number}")) }
        };
        within("cell", cell.into(), 0.05, 2.0)?;
        // Fewer than one or more than thirty pieces in a full cell are not water.
        let full = (f64::from(cell).powi(3) * 1e6).round();
        within("piece", piece.into(), (full / 30.0).ceil(), full)?;
        within("most", most as f64, 1.0, 1e6)?;
        within("rounds", rounds.into(), 1.0, 1000.0)?;
        within("room_rounds", room_rounds.into(), 0.0, 1000.0)?;
        within("lively", lively.into(), 0.0, 1.0)?;
        within("above", self.above.into(), 0.0, 20.0)?;
        let good = |hole: &Hole| hole.middle.is_finite() && hole.half.is_finite() && hole.half.cmpgt(Vec3::ZERO).all();
        if self.holes.iter().all(good) { Ok(()) } else { Err("a hole needs finite numbers and a size above 0".into()) }
    }
}

/// Openings close together, which have the same sea outside.
#[derive(Clone, Debug)]
struct Patch {
    /// The numbers of [`Tank::doors`].
    doors: Vec<usize>,
    middle: DVec3,
    /// To the furthest of them.
    radius: f64,
    /// The way out, or zero if that isn't sideways.
    out: DVec3,
    /// Those with a wall right under them, which water has to leap over.
    edges: Vec<usize>,
}

/// An object's loose water.
pub(crate) struct Holder {
    pub tank: Tank,
    patches: Vec<Patch>,
    /// How its origin moved in the step before.
    before: Option<Motion>,
    /// Its steady speed, in the world.
    way: Option<DVec3>,
    /// The water that leapt over each door and is still less than a piece, millilitres.
    leapt: BTreeMap<usize, f64>,
    /// Its lowest place, in its own space.
    bottom: f64,
}

impl Holder {
    pub fn new(loose: &Loose, shape: &Shape, mask: Option<&MaskMesh>) -> Result<Self, String> {
        let size = loose.settings.cell;
        let (low, high) = outline(shape).ok_or("its shape has no size")?;
        let bottom = low.y;
        let (mut low, mut high) = (low.as_vec3(), high.as_vec3());
        if let Some(mask) = mask {
            let corner = |pick: fn(Vec3, Vec3) -> Vec3| mask.vertices.iter().copied().reduce(pick);
            let (first, last) = corner(Vec3::min).zip(corner(Vec3::max)).ok_or("its interior mask is empty")?;
            // Water also stands below the room, where the shape is hollow. Masts don't count.
            (low, high) = (first.with_y(first.y.min(low.y)), last);
        }
        high.y += loose.above;
        let corner = low - 2.0 * size;
        let count = ((high + 2.0 * size - corner) / size).ceil();
        if count.element_product() > MOST_CELLS as f32 {
            return Err(format!("{count} cells are too many; take larger ones"));
        }
        let cells = Cells { count: count.to_array().map(|count| count as usize), corner };
        let kinds = kinds(loose, shape, mask, &cells);
        let [across, up, _] = cells.count;
        let tank = Tank::new(loose.settings, cells, |[x, y, z]| kinds[x + across * (y + up * z)]);

        let mut lowest = BTreeMap::<_, (usize, usize)>::new();
        for (n, door) in tank.doors().iter().enumerate().filter(|(_, door)| door.axis != 1) {
            let up = across;
            let (level, column) =
                (door.outside / up % cells.count[1], door.outside - door.outside / up % cells.count[1] * up);
            let first = lowest.entry((door.axis, door.high, column)).or_insert((level, n));
            *first = (*first).min((level, n));
        }
        let lowest: Vec<_> = lowest.into_values().map(|(_, door)| door).collect();

        let mut near = BTreeMap::<_, Vec<usize>>::new();
        for (n, door) in tank.doors().iter().enumerate() {
            let at = |cell: usize| [cell % across, cell / (across * up)].map(|at| at / PATCH);
            near.entry((door.axis, door.high, at(door.outside))).or_default().push(n);
        }
        let patches = near.into_values().map(|doors| {
            let place = |door: &usize| tank.middle(tank.doors()[*door].outside).as_dvec3();
            let middle = doors.iter().map(place).sum::<DVec3>() / doors.len() as f64;
            let radius = doors.iter().map(|door| place(door).distance(middle)).fold(0.0, f64::max);
            let door = tank.doors()[doors[0]];
            let out = if door.axis == 1 { DVec3::ZERO } else { DVec3::AXES[door.axis] };
            let edges: Vec<_> = doors.iter().copied().filter(|door| lowest.contains(door)).collect();
            Patch { doors, middle, radius, out: if door.high { out } else { -out }, edges }
        });
        let patches = patches.collect();
        Ok(Self { patches, tank, before: None, way: None, leapt: BTreeMap::new(), bottom })
    }

    /// Moves the water on by a step in which the object came to where it is now. No wave reaches above `highest`.
    pub fn step(&mut self, body: &BodyState, sea: Option<&dyn WaterSurface>, highest: f64, time: f64) {
        let BodyState { pose, motion, center_of_mass, .. } = body;
        let now = Motion { linear: motion.at(pose.position, *center_of_mass), angular: motion.angular };
        let mut felt = Felt::between(pose.rotation, &self.before.unwrap_or(now), &now, DT);
        self.before = Some(now);
        let still = Felt::still(pose.rotation).pull;
        felt.pull = still + (felt.pull - still).clamp_length_max(JOLT);
        felt.turns_faster = felt.turns_faster.clamp_length_max(TWIST);

        let way = self.way.get_or_insert(now.linear);
        *way += (now.linear - *way) * (DT / STEADY);
        let steady = *way * (1.0 - PARTS);

        for patch in sea.map_or(&[][..], |_| &self.patches) {
            let middle = pose.point_to_world(patch.middle);
            // What leaps gets higher than the wave that it came from.
            let reach = if patch.edges.is_empty() { highest + 1.0 } else { 2.0 * highest };
            let Some(sea) = sea.filter(|_| middle.y - patch.radius < reach) else { continue };
            let here = sea.sample(middle.x, middle.z, time);
            let passes = here.velocity - motion.at(middle, *center_of_mass);
            let speed = pose.rotation.inverse() * passes;
            // A side that stops moving water piles it up, by as much as a wall does that is pushed into still water.
            let out = pose.rotation * patch.out;
            let stopped = -(passes + steady).dot(out).min(0.0) + PRESSES * passes.y.max(0.0);
            let deep = (here.height - pose.point_to_world(patch.middle.with_y(self.bottom)).y).clamp(0.0, STOPS);
            let level = here.height + stopped * (deep / GRAVITY).sqrt();
            for door in &patch.doors {
                let place = pose.point_to_world(self.tank.middle(self.tank.doors()[*door].outside).as_dvec3());
                let away = place - middle;
                let height = level - (away.x * here.normal.x + away.z * here.normal.z) / here.normal.y;
                let above = height - place.y;
                let outside = Outside { above: above as f32, speed: speed.as_vec3(), air: BREAKS };
                self.tank.stand(*door, &outside, DT as f32);
                let size = f64::from(self.tank.settings().cell);
                let climbs = -above - 0.5 * size;
                if climbs <= 0.0 || !patch.edges.contains(door) {
                    continue;
                }
                // It goes up more and more slowly. What isn't fast enough for the edge falls back outside.
                let clears = 1.0 - (2.0 * GRAVITY * climbs).sqrt() / (LEAPS * stopped).max(1e-3);
                if clears <= 0.0 {
                    continue;
                }
                let owed = self.leapt.entry(*door).or_default();
                *owed += SHEET * stopped * deep * clears * size * DT * 1e6;
                let piece = self.tank.settings().piece;
                let amount = (*owed / f64::from(piece)) as u32 * piece;
                if amount > 0 {
                    *owed -= f64::from(amount);
                    let place = self.tank.middle(self.tank.doors()[*door].inside);
                    let inward = -(RUNS_ON * stopped) * patch.out;
                    let speed = inward.as_vec3().with_y(CLIMBS);
                    let half = Vec3::splat(0.45 * size as f32);
                    self.tank.put(&Put { place, half, speed, amount, air: BREAKS, over: 0.0 });
                }
            }
        }
        self.tank.step(&felt, DT as f32);
    }

    /// What the water did to the object in the last step.
    ///
    /// Where the sea stands in an opening it leans on the water inside and not on a wall. The buoyancy takes the hull for
    /// shut and has counted it, and [`Tank::push`] has too, so together they are right.
    pub fn forces(&self, pose: &Pose) -> Option<[ForceAt; 2]> {
        let push = self.tank.push();
        if push.force == DVec3::ZERO && push.turn == DVec3::ZERO {
            return None;
        }
        // A turn is two opposite forces a metre apart.
        let lever = push.turn.normalize_or(DVec3::Y).any_orthonormal_vector();
        let pair = push.turn.cross(lever);
        let at =
            |force: DVec3, place: DVec3| ForceAt { force: pose.rotation * force, point: pose.point_to_world(place) };
        Some([at(push.force - pair, DVec3::ZERO), at(pair, lever)])
    }

    /// See [`Tank::put`].
    pub fn put(&mut self, put: &Put) -> u32 {
        self.tank.put(put)
    }
}

/// What each cell is.
fn kinds(loose: &Loose, shape: &Shape, mask: Option<&MaskMesh>, cells: &Cells) -> Vec<Kind> {
    let size = loose.settings.cell;
    let [across, up, long] = cells.count;
    let index = |x: usize, y: usize, z: usize| x + across * (y + up * z);
    let middle = |x: usize, y: usize, z: usize| cells.corner + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * size;
    let mut walls = walls(shape, cells, size);
    let columns = || (0..long).flat_map(|z| (0..across).map(move |x| (x, z)));
    if !loose.holes.is_empty() {
        for (x, z) in columns() {
            for y in 0..up {
                let at = middle(x, y, z);
                let open = |hole: &Hole| (at - hole.middle).abs().cmplt(hole.half).all();
                walls[index(x, y, z)] &= !loose.holes.iter().any(open);
            }
        }
    }

    let mut free = vec![false; cells.len()];
    if let Some(mask) = mask {
        // How high the room is over each place, in cells, and 0 beside it.
        let mut tops = vec![0; across * long];
        for (x, z) in columns() {
            let at = middle(x, 0, z);
            let crossed: Vec<_> = mask.crossed(at.x, at.z).collect();
            for y in 0..up {
                let high = middle(x, y, z).y;
                let inside = crossed.iter().filter(|(at, _)| *at > high).map(|(_, out)| out).sum::<f32>() != 0.0;
                if inside {
                    free[index(x, y, z)] = true;
                    tops[x + across * z] = y + 1;
                }
            }
        }
        for (x, z) in columns().filter(|(x, z)| tops[x + across * z] > 0) {
            // Over a ledge on the outside, lower than the edge next to it, is the sea.
            let near = |at: usize, count: usize| at.saturating_sub(LEDGE)..(at + LEDGE + 1).min(count);
            let edge = near(z, long).flat_map(|z| near(x, across).map(move |x| x + across * z));
            let top = edge.map(|at| tops[at]).max().unwrap_or(0);
            (top..up).for_each(|y| free[index(x, y, z)] = true);
        }
    } else {
        for (x, z) in columns() {
            let floor = (0..up).find(|y| walls[index(x, *y, z)]).unwrap_or(up);
            (floor..up).for_each(|y| free[index(x, y, z)] = true);
        }
    }

    // The sea is what can be reached from the edge of the box. Anything else that isn't solid is a hollow, such as the
    // space under a floor.
    let mut sea = vec![false; cells.len()];
    let mut next = Vec::new();
    for (x, z) in columns() {
        for y in 0..up {
            let edge = x == 0 || y == 0 || z == 0 || x + 1 == across || y + 1 == up || z + 1 == long;
            if edge && !walls[index(x, y, z)] && !free[index(x, y, z)] {
                sea[index(x, y, z)] = true;
                next.push([x, y, z]);
            }
        }
    }
    while let Some(from) = next.pop() {
        for axis in 0..3 {
            for up in [false, true] {
                let mut to = from;
                to[axis] = if up { from[axis] + 1 } else { from[axis].wrapping_sub(1) };
                if to[axis] >= cells.count[axis] {
                    continue;
                }
                let at = index(to[0], to[1], to[2]);
                if !walls[at] && !free[at] && !sea[at] {
                    sea[at] = true;
                    next.push(to);
                }
            }
        }
    }
    let kind = |(wall, sea)| match (wall, sea) {
        (true, _) => Kind::Wall,
        (false, true) => Kind::Out,
        (false, false) => Kind::Free,
    };
    walls.into_iter().zip(sea).map(kind).collect()
}
