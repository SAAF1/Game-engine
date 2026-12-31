//! Loose water in an object: the sea comes in where it stands higher than an edge or a hole, the object's movement throws
//! it about, and it weighs on the object.

use crate::metrics::outline;
use crate::solid::walls;
use eng_assets::{Hole, MaskMesh};
use eng_core::*;
use eng_ocean::pieces::{Cells, Climb, Door, Felt, Kind, Outside, Put, Settings, Tank};
use eng_ocean::{WaterSample, WaterSurface};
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
/// Water that is stopped slowly has time to run off round the object instead of piling up: at this speed half of it does, m/s.
const RUNS_OFF: f64 = 1.0;
/// Water that is stopped leaps up a side this many times as fast as it came.
const LEAPS: f64 = 2.0;
/// The wave climbs the side as one body too, as high as this many times its speed would carry it.
const CLIMBS_WHOLE: f64 = 2.25;
/// How uneven its crest is, and how far along the side it evens out, metres.
const RAGGED: f64 = 0.3;
const EVENS: f64 = 1.6;
/// What part of the water that is stopped leaps ahead of it, and what part of its speed it keeps when it falls inward.
const SHEET: f64 = 0.1;
const RUNS_ON: f64 = 0.5;
/// How fast it still climbs past the edge, m/s.
const CLIMBS: f32 = 1.0;
/// It moves inward at least this fast from there on, m/s, or it falls back into the sea.
const GETS_IN: f64 = 0.6;
/// How much of the difference in speed is between pieces side by side.
const UNEVEN: f32 = 0.25;
/// The sea is looked at once for openings this many cells apart, and again after so many steps. In between it goes on as
/// it did, which is wrong by a centimetre or so.
const PATCH: usize = 5;
const LOOKS: usize = 4;
/// The tops of the sides next to each other differ by less than this many cells, or the lower one is a ledge.
const LEDGE: usize = 2;
/// A pump reaches water at least up to this high above the lowest place inside, metres.
const SUCKS: f32 = 0.5;
/// More cells than this take more memory and time than any object is worth.
const MOST_CELLS: usize = 4_000_000;

/// Loose water in an [`crate::Object`]. Its collision shape holds the water, to half a cell. With an interior mask in its
/// model the water has the room in the mask and above it. Without one it has all the room above the shape.
///
/// **Weak spot:** this water can't be saved, so with any of it the whole save is refused. New state of the water belongs in
/// one place with the rest of it. See "Known weak spots" in `docs/LATER.md`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loose {
    pub settings: Settings,
    /// Metres that water can leap above the highest edge before it is lost.
    pub above: f32,
    /// Holes that neither the collision shape has nor the model lists.
    pub holes: Vec<Hole>,
    /// Litres a second that something takes out, back to the sea: the lowest water first, and none from above the lowest
    /// opening, where it runs out by itself. 0 for nothing.
    pub pump: f32,
}

impl Default for Loose {
    fn default() -> Self {
        Self { settings: Settings::default(), above: 1.6, holes: Vec::new(), pump: 0.0 }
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
        within("pump", self.pump.into(), 0.0, 1000.0)?;
        self.holes.iter().try_for_each(Hole::check)
    }
}

/// Some of the sea that came in during the last step, through one opening. All of it is in the tank now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Came {
    /// When, in seconds of the simulation.
    pub time: f64,
    /// Where and how fast, in the object's own space and as seen from it.
    pub place: Vec3,
    pub speed: Vec3,
    /// How wide the opening is, metres.
    pub width: f32,
    /// Millilitres.
    pub amount: u32,
    /// Whether nothing is above the opening: it came over an edge and not through a hole.
    pub open: bool,
}

/// How far the sea has climbed up the side of an object, at one place along its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rise {
    /// Just outside the edge, and the way out, in the object's own space.
    pub place: Vec3,
    pub out: Vec3,
    /// Metres above where the sea would stand without the object.
    pub height: f32,
}

/// One of [`Tank::doors`], by its number.
#[derive(Clone, Copy, Debug)]
struct Opening {
    door: usize,
    /// The middle of the cell outside.
    place: DVec3,
    /// See [`Came::open`].
    open: bool,
    /// The lowest one over the top of a wall, which water has to leap over. What shoots up a side goes past a hole in it.
    edge: bool,
}

/// Openings close together, which have the same sea outside.
#[derive(Clone, Debug)]
struct Patch {
    doors: Vec<Opening>,
    middle: DVec3,
    /// Which [`Spot`] tells it of the sea.
    spot: usize,
    /// To the furthest of them.
    radius: f64,
    /// The way out, or zero if that isn't sideways.
    out: DVec3,
    edges: bool,
    climb: Climbing,
}

/// The body of water that climbs a side. It goes up as fast as it takes to get there, and falls freely.
#[derive(Clone, Debug, Default)]
struct Climbing {
    /// The patches beside it along the edge, itself too, and how much each counts.
    near: Vec<(usize, f64)>,
    /// How high the waves would carry it now, before it evens out.
    wanted: f64,
    height: f64,
    speed: f64,
}

impl Climbing {
    fn step(&mut self, carried: f64) {
        self.speed -= GRAVITY * DT;
        if carried > self.height {
            self.speed = self.speed.max((2.0 * GRAVITY * (carried - self.height)).sqrt());
        }
        self.height += self.speed * DT;
        if self.height <= 0.0 {
            (self.height, self.speed) = (0.0, 0.0);
        }
    }
}

/// A place where the sea is looked at.
#[derive(Clone, Debug, Default)]
struct Spot {
    /// When and where that was last, in the world, and what was there.
    seen: Option<(f64, DVec3, WaterSample)>,
}

impl Spot {
    /// The sea above or below `place`, not far from where this spot was looked at. `turn` says that it is time again.
    fn at(&mut self, place: DVec3, sea: &dyn WaterSurface, time: f64, turn: bool) -> WaterSample {
        let fresh = |seen: &(f64, DVec3, WaterSample)| {
            let age = time - seen.0;
            age == 0.0 || !turn && age > 0.0 && age < (LOOKS as f64 + 0.5) * DT
        };
        let (then, there, here) = match self.seen.filter(fresh) {
            Some(seen) => seen,
            None => *self.seen.insert((time, place, sea.sample(place.x, place.z, time))),
        };
        // What the surface carries stays on the surface.
        let slope = DVec3::new(-here.normal.x, 0.0, -here.normal.z) / here.normal.y;
        let rises = here.velocity.y - here.velocity.dot(slope);
        WaterSample { height: here.height + rises * (time - then) + slope.dot(place - there), ..here }
    }
}

/// An object's loose water.
pub(crate) struct Holder {
    pub tank: Tank,
    patches: Vec<Patch>,
    spots: Vec<Spot>,
    steps: usize,
    /// How its origin moved in the step before.
    before: Option<Motion>,
    /// Its steady speed, in the world.
    way: Option<DVec3>,
    /// The water that leapt over each door and is still less than a piece, millilitres.
    leapt: BTreeMap<usize, f64>,
    /// Its lowest place, in its own space.
    bottom: f64,
    /// What is pumped out, litres a second, from how high at most, and the millilitres that are still less than a piece.
    pump: f32,
    sucks: f32,
    pumped: f32,
    /// What came in during the last step.
    pub came: Vec<Came>,
    /// One for each patch with an edge.
    pub rises: Vec<Rise>,
}

impl Holder {
    /// `holes` are those that the model lists.
    pub fn new(loose: &Loose, shape: &Shape, mask: Option<&MaskMesh>, holes: &[Hole]) -> Result<Self, String> {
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
        let kinds = kinds(loose, shape, mask, holes, &cells);
        let [across, up, _] = cells.count;
        let tank = Tank::new(loose.settings, cells, |[x, y, z]| kinds[x + across * (y + up * z)]);

        let height = |cell: usize| corner.y + (cell / across % up) as f32 * size;
        let bottom_cell = (0..cells.len()).filter(|cell| tank.kind(*cell) == Kind::Free).map(height).reduce(f32::min);
        let way_out = tank.doors().iter().map(|door| height(door.inside)).reduce(f32::min);
        let sucks = way_out.unwrap_or(high.y).max(bottom_cell.unwrap_or(low.y) + SUCKS);

        let mut lowest = BTreeMap::<_, (usize, usize)>::new();
        let covered = |cell: usize| {
            let level = cell / across % up;
            (1..up - level).any(|higher| tank.kind(cell + higher * across) == Kind::Wall)
        };
        // The top of a wall may be a cell further in. What falls down in front of it isn't in yet.
        let shut = |door: &Door| tank.kind(2 * door.inside - door.outside) == Kind::Wall;
        let open = |door: &Door| !covered(door.inside) && !covered(door.outside);
        let over = |door: &Door| door.axis != 1 && open(door) && !shut(door);
        for (n, door) in tank.doors().iter().enumerate().filter(|(_, door)| over(door)) {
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
        let mut spots = BTreeMap::new();
        let patches = near.into_iter().map(|((_, _, tile), doors)| {
            let count = spots.len();
            let spot = *spots.entry(tile).or_insert(count);
            let place = |door: &usize| tank.middle(tank.doors()[*door].outside).as_dvec3();
            let middle = doors.iter().map(place).sum::<DVec3>() / doors.len() as f64;
            let radius = doors.iter().map(|door| place(door).distance(middle)).fold(0.0, f64::max);
            let first = tank.doors()[doors[0]];
            let out = if first.axis == 1 { DVec3::ZERO } else { DVec3::AXES[first.axis] };
            let opening = |door: &usize| Opening {
                door: *door,
                place: place(door),
                open: open(&tank.doors()[*door]),
                edge: lowest.contains(door),
            };
            let doors: Vec<_> = doors.iter().map(opening).collect();
            let edges = doors.iter().any(|door| door.edge);
            Patch {
                doors,
                middle,
                spot,
                radius,
                out: if first.high { out } else { -out },
                edges,
                climb: Climbing::default(),
            }
        });
        let mut patches: Vec<Patch> = patches.collect();
        let edges: Vec<_> =
            (patches.iter().enumerate()).filter(|(_, p)| p.edges).map(|(n, p)| (n, p.middle.with_y(0.0))).collect();
        for (n, middle) in &edges {
            let counts = |(m, other): &(usize, DVec3)| (*m, 1.0 - middle.distance(*other) / EVENS);
            let near: Vec<_> = edges.iter().map(counts).filter(|(_, counts)| *counts > 0.0).collect();
            let all: f64 = near.iter().map(|(_, counts)| counts).sum();
            patches[*n].climb.near = near.into_iter().map(|(m, counts)| (m, counts / all)).collect();
        }
        let spots = vec![Spot::default(); spots.len()];
        let (before, way, leapt) = (None, None, BTreeMap::new());
        let (pump, pumped) = (loose.pump, 0.0);
        let (came, rises) = (Vec::new(), Vec::new());
        Ok(Self { patches, spots, steps: 0, tank, before, way, leapt, bottom, pump, sucks, pumped, came, rises })
    }

    /// It is somewhere else now, so nothing it knew of its motion or of the sea outside is right any more. Its water stays.
    pub fn restart(&mut self) {
        (self.before, self.way) = (None, None);
        self.spots.fill_with(Spot::default);
        self.patches.iter_mut().for_each(|patch| (patch.climb.height, patch.climb.speed) = (0.0, 0.0));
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

        self.came.clear();
        self.steps = self.steps.wrapping_add(1);
        let size = f64::from(self.tank.settings().cell);
        for patch in &mut self.patches {
            patch.climb.wanted = 0.0;
            let middle = pose.point_to_world(patch.middle);
            // What leaps gets higher than the wave that it came from.
            let reach = if patch.edges { 2.0 * highest } else { highest + 1.0 };
            let Some(sea) = sea.filter(|_| middle.y - patch.radius < reach) else { continue };
            let turn = (self.steps + patch.spot).is_multiple_of(LOOKS);
            let here = self.spots[patch.spot].at(middle, sea, time, turn);
            let passes = here.velocity - motion.at(middle, *center_of_mass);
            let speed = pose.rotation.inverse() * passes;
            // A side that stops moving water piles it up, by as much as a wall does that is pushed into still water.
            let out = pose.rotation * patch.out;
            let stopped = -(passes + steady).dot(out).min(0.0) + PRESSES * passes.y.max(0.0);
            let deep = (here.height - pose.point_to_world(patch.middle.with_y(self.bottom)).y).clamp(0.0, STOPS);
            let piles_up = stopped * stopped / (stopped + RUNS_OFF);
            let level = here.height + piles_up * (deep / GRAVITY).sqrt();
            // The body of the wave climbs the side, higher in one place than in the next, and stands over the edge.
            if patch.edges {
                let along = patch.middle.x + patch.middle.z;
                let uneven = to_and_fro(0.23 * along + 0.4 * time) + to_and_fro(0.11 * along - 0.3 * time);
                let carried = (CLIMBS_WHOLE * stopped).powi(2) / (2.0 * GRAVITY) * (1.0 + RAGGED * (uneven - 1.0));
                patch.climb.wanted = carried.max(level - here.height) * deep.min(1.0);
            }
            let climbed = (patch.climb.height - (level - here.height)).max(0.0);
            let edges = patch.doors.iter().filter(|door| door.edge).map(|door| door.place.y);
            let edge_y = edges.reduce(f64::min).unwrap_or(f64::INFINITY) - 0.5 * size;
            // How high the sea stands over a place is a plane in the object's own space.
            let up = DVec3::new(-here.normal.x / here.normal.y, -1.0, -here.normal.z / here.normal.y);
            let up = pose.rotation.inverse() * up;
            let above = level - middle.y - up.dot(patch.middle);
            for Opening { door, place, open, edge } in &patch.doors {
                let above = above + up.dot(*place);
                let climbs = -above - 0.5 * size;
                if climbs >= 0.0 && !edge && climbs >= climbed {
                    // Most are high above the sea.
                    continue;
                }
                // What climbs past a hole in the side doesn't press into it any harder.
                let whole = if place.y > edge_y { above + climbed } else { above };
                let outside = Outside { above: whole as f32, speed: speed.as_vec3(), air: BREAKS };
                let amount = self.tank.stand(*door, &outside, DT as f32);
                let width = size as f32;
                if amount > 0 {
                    self.came.push(Came {
                        time,
                        place: place.as_vec3(),
                        speed: outside.speed,
                        width,
                        amount,
                        open: *open,
                    });
                }
                if climbs <= 0.0 || !edge {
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
                    let along = place.x + place.z;
                    let gust = (to_and_fro(0.31 * along + 1.3 * time) + to_and_fro(0.13 * along - 0.7 * time)) / 2.0;
                    let inward = -(RUNS_ON * stopped).max(GETS_IN) * patch.out;
                    let fastest = (LEAPS * stopped) as f32;
                    climb(&mut self.tank, *door, climbs as f32, fastest, inward.as_vec3(), gust as f32, amount);
                }
            }
        }
        let carried: Vec<f64> = (self.patches.iter())
            .map(|patch| patch.climb.near.iter().map(|(n, counts)| self.patches[*n].climb.wanted * counts).sum())
            .collect();
        self.rises.clear();
        for (patch, carried) in self.patches.iter_mut().zip(carried).filter(|(patch, _)| patch.edges) {
            patch.climb.step(carried);
            let edge = patch.doors.iter().filter(|door| door.edge).map(|door| door.place);
            let count = edge.clone().count() as f64;
            let place = (edge.sum::<DVec3>() / count).as_vec3();
            self.rises.push(Rise { place, out: patch.out.as_vec3(), height: patch.climb.height as f32 });
        }
        self.pumped += self.pump * 1000.0 * DT as f32;
        let piece = self.tank.settings().piece;
        let amount = (self.pumped / piece as f32) as u32 * piece;
        // Running dry doesn't make it faster later.
        self.pumped -= amount as f32;
        self.tank.draw(amount, self.sucks);
        self.tank.step(&felt, DT as f32);
        let corner = self.tank.cells().corner;
        self.came.extend(self.tank.climbed().iter().map(|piece| {
            let (place, speed, amount) = (piece.place + corner, piece.speed, piece.amount);
            Came { time, place, speed, width: size as f32, amount, open: true }
        }));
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

/// Sends water up the side below a door whose edge is `climbs` metres above the sea. A wave throws up some of its water
/// slowly and some with `fastest`. What gets there at all had any speed between that and just enough, and keeps the rest.
/// It begins at the sea, or where the side bulges out. `gust` from 0 to 1 is how fast this part of the wave is for one that
/// gets over: what goes up side by side goes about as fast.
fn climb(tank: &mut Tank, door: usize, climbs: f32, fastest: f32, inward: Vec3, gust: f32, amount: u32) {
    let (size, door) = (tank.settings().cell, tank.doors()[door]);
    let across = tank.cells().count[0];
    let below = (1..).map(|n| door.outside.checked_sub(n * across).filter(|cell| tank.kind(*cell) == Kind::Out));
    let free = below.take_while(|cell| cell.is_some()).take((climbs / size) as usize + 1).count() as f32 * size;
    let deep = climbs.min(free).max(0.0);
    let beside = tank.middle(door.outside);
    let edge = beside.y - 0.5 * size;
    // It must stay within the box.
    let top = tank.cells().corner.y + (tank.cells().count[1] as f32 - 2.0) * size;
    let double = 2.0 * GRAVITY as f32;
    let up = |over: f32| (over + double * deep).max(0.0).sqrt();
    let most = up((fastest * fastest - double * climbs).clamp(0.0, double * (top - edge).max(0.0)));
    let least = up(CLIMBS * CLIMBS).min(most);
    // Close to the side, but planks can stand out from their cells by half a cell.
    let into = inward.normalize_or_zero();
    let place = (beside - 0.4 * size * into).with_y(edge - deep);
    let half = Vec3::splat(0.45 * size) * (Vec3::ONE - into.abs() * 0.3).with_y(0.0);
    let speed = Vec3::Y * (least + (most - least) * (1.0 - UNEVEN) * gust);
    let faster = Vec3::Y * (most - least) * UNEVEN;
    tank.climb(&Climb { place, half, speed, faster, edge, inward, amount, air: BREAKS }, DT as f32);
}

/// Goes up and down between 0 and 1, evenly.
fn to_and_fro(x: f64) -> f64 {
    (2.0 * (x - x.floor()) - 1.0).abs()
}

/// What each cell is.
fn kinds(loose: &Loose, shape: &Shape, mask: Option<&MaskMesh>, holes: &[Hole], cells: &Cells) -> Vec<Kind> {
    let size = loose.settings.cell;
    let [across, up, long] = cells.count;
    let index = |x: usize, y: usize, z: usize| x + across * (y + up * z);
    let middle = |x: usize, y: usize, z: usize| cells.corner + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * size;
    let mut walls = walls(shape, cells, size);
    let columns = || (0..long).flat_map(|z| (0..across).map(move |x| (x, z)));
    let holes: Vec<_> = holes.iter().chain(&loose.holes).collect();
    if !holes.is_empty() {
        for (x, z) in columns() {
            for y in 0..up {
                let i = index(x, y, z);
                walls[i] = walls[i] && !holes.iter().any(|hole| hole.contains(middle(x, y, z)));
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
