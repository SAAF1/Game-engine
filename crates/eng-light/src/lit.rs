//! How much light each room gets.

use crate::{
    all, anywhere,
    bvh::{Bvh, Triangle},
    cracks::{Crack, cracks},
    matte,
    patches::{Patches, Share, direct, gather},
    point,
    rooms::{Boxes, NONE, Rooms},
};
use glam::{IVec3, UVec3, Vec3, Vec4};
use std::{collections::HashMap, sync::Arc};

/// Which way each of a point's six numbers looks.
pub const FACES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

/// Metres off a surface at which its room is looked up, so that it is always on the right side of it. More than half a fine
/// box and the few centimetres that a thing may be drawn thinner than it is.
pub const OFF: f32 = 0.12;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// Metres between points.
    pub spacing: f32,
    /// Metres. Boxes that rooms are found with, and the finer ones that say which room a spot is in.
    pub coarse: f32,
    pub fine: f32,
    /// From each point.
    pub rays: usize,
    pub bounces: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self { spacing: 0.7, coarse: 0.2, fine: 0.1, rays: 1024, bounces: 6 }
    }
}

#[derive(Clone, Copy)]
pub struct Asked<'a> {
    /// Closed solids, or thin sheets, all in the space that the rooms move with.
    pub triangles: &'a [Triangle],
    /// The space to light. What is outside of it only throws shadows and light.
    pub low: Vec3,
    pub high: Vec3,
    /// What is seen in a direction where nothing stands, without the sun itself.
    pub sky: &'a (dyn Fn(Vec3) -> Vec3 + Sync),
    /// The way to it, and its light on what faces it, in lux divided by pi.
    pub sun: Option<(Vec3, Vec3)>,
    pub lamps: &'a [Lamp],
    pub settings: Settings,
}

/// What shines from one place to all sides: a lantern, a fire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    /// Its light on what faces it from a metre away, in lux divided by pi.
    pub light: Vec3,
    /// Metres at which it has faded away.
    pub reach: f32,
}

impl Lamp {
    /// On something at the end of `apart`, square metres away, that faces it.
    pub(crate) fn left(&self, apart: f32) -> Vec3 {
        let fades = (1.0 - (apart / (self.reach * self.reach)).powi(2)).max(0.0);
        // Closer than this it would be inside of the lamp.
        self.light * (fades * fades / apart.max(0.01))
    }
}

/// Which rooms a spot belongs to: `a <= b`, and the share of `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belongs {
    pub a: u16,
    pub b: u16,
    pub share: f32,
    /// How much the share changes from one side of the box to the other, along x, y and z.
    pub slope: Vec3,
    /// Inside something solid. Whoever is told that asks again further from the surface.
    pub wall: bool,
}

impl Belongs {
    pub fn to(room: u16) -> Self {
        Self { a: room, b: room, share: 0.0, slope: Vec3::ZERO, wall: false }
    }
}

/// Fine boxes further each time, and how often. A thing may be drawn deeper than the shape that stands for it.
const AGAIN: f32 = 1.5;
const TIMES: usize = 3;

/// The steepest [`Belongs::slope`] that is kept, and how many steps up to it.
const STEEPEST: f32 = 0.25;
const STEPS: f32 = 7.0;

#[derive(Clone, Debug)]
pub struct Lit {
    pub low: Vec3,
    /// Of the points, which start at `low`.
    pub spacing: Vec3,
    pub points: UVec3,
    pub rooms: usize,
    /// Size of the fine boxes, which start at `low` too.
    pub fine: Vec3,
    pub labels: UVec3,
    pub belongs: Arc<[Belongs]>,
    /// For each room, each point: what a white matte surface facing each of [`FACES`] glows with.
    pub faces: Vec<[Vec3; 6]>,
    /// For the same: the share of what comes from there that would come from outdoors, 0 behind walls and 1 in the open.
    /// Light that is over in a moment, as from a cannon, is weighed with it instead of being worked out.
    pub out: Vec<[f32; 6]>,
}

impl Lit {
    /// The edge of the space is always outdoors.
    pub(crate) fn outdoors(&self) -> u16 {
        self.belongs[0].a
    }

    /// The room that a place in the air is in, if any.
    pub fn room_of(&self, at: Vec3) -> Option<u16> {
        let Belongs { a, b, share, .. } = self.belongs(at);
        Some(if share > 0.5 { b } else { a }).filter(|room| *room != self.outdoors())
    }

    fn index(&self, room: usize, at: UVec3) -> usize {
        let of = |axis: usize| at[axis].min(self.points[axis] - 1) as usize;
        let size = self.points.as_usizevec3();
        ((room * size.z + of(2)) * size.y + of(1)) * size.x + of(0)
    }

    /// Reads as the shader does. `at` is on the surface.
    pub fn at(&self, at: Vec3, normal: Vec3) -> Vec3 {
        let Belongs { a, b, share, .. } = self.before(at, normal);
        let first = self.room(a as usize, at, normal);
        if a == b { first } else { first.lerp(self.room(b as usize, at, normal), share) }
    }

    /// The air before a surface.
    fn before(&self, at: Vec3, normal: Vec3) -> Belongs {
        let from = |times: usize| self.belongs(at + normal * (OFF + self.fine.x * AGAIN * times as f32));
        let near = from(0);
        if near.wall { (1..=TIMES).map(from).find(|found| !found.wall).unwrap_or(near) } else { near }
    }

    /// The room that most of the light on a surface comes from.
    pub(crate) fn room_at(&self, at: Vec3, normal: Vec3) -> u16 {
        let Belongs { a, b, share, .. } = self.before(at, normal);
        if share > 0.5 { b } else { a }
    }

    pub fn belongs(&self, at: Vec3) -> Belongs {
        let place = ((at - self.low) / self.fine).clamp(Vec3::ZERO, self.labels.as_vec3() - 1e-3);
        let cell = place.as_uvec3();
        let found = self.belongs[((cell.z * self.labels.y + cell.y) * self.labels.x + cell.x) as usize];
        let share = found.share + found.slope.dot(place.fract() - 0.5);
        Belongs { share: share.clamp(0.0, 1.0), ..found }
    }

    /// 1 in a room, 0 in the open and in between in a doorway.
    pub fn indoors(&self, at: Vec3) -> f32 {
        let outdoors = self.outdoors();
        let Belongs { a, b, share, .. } = self.belongs(at);
        let under = |room: u16| f32::from(room != outdoors);
        under(a) * (1.0 - share) + under(b) * share
    }

    fn room(&self, room: usize, at: Vec3, normal: Vec3) -> Vec3 {
        let place = ((at - self.low) / self.spacing).clamp(Vec3::ZERO, (self.points - 1).as_vec3());
        let (from, part) = (place.floor().as_uvec3(), place.fract());
        let squares = normal * normal;
        let looks = [0, 1, 2].map(|axis| axis * 2 + usize::from(normal[axis] < 0.0));
        let mut sum = Vec3::ZERO;
        for corner in 0..8 {
            let step = UVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
            let weight = Vec3::select(step.cmpeq(UVec3::ONE), part, 1.0 - part).element_product();
            if weight > 0.0 {
                let faces = &self.faces[self.index(room, from + step)];
                sum +=
                    weight * (faces[looks[0]] * squares.x + faces[looks[1]] * squares.y + faces[looks[2]] * squares.z);
            }
        }
        sum
    }
}

/// What a ray found, as small as can be: there are millions.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    /// `SKY` for none.
    triangle: u32,
    distance: f32,
}

const SKY: u32 = u32::MAX;

impl Seen {
    /// The triangle, and how far away. `None` for the sky.
    pub fn end(&self) -> Option<(u32, f32)> {
        (self.triangle != SKY).then_some((self.triangle, self.distance))
    }
}

/// Works the light out again and again as things move, and only does again what a change can reach.
pub struct Solver {
    low: Vec3,
    high: Vec3,
    settings: Settings,
    known: Option<Known>,
}

struct Known {
    bvh: Bvh,
    patches: Patches,
    rooms: Rooms,
    /// For each fine box.
    says: Vec<Says>,
    /// Where each point really looks from.
    places: Vec<Option<Vec3>>,
    points: Vec<Option<Point>>,
    lit: Lit,
}

struct Point {
    seen: Vec<Seen>,
    /// The same, put together.
    shares: Vec<Share>,
}

/// All at once.
pub fn light(asked: &Asked) -> Lit {
    Solver::new(asked.low, asked.high, asked.settings).solve(asked, None, false)
}

impl Solver {
    pub fn new(low: Vec3, high: Vec3, settings: Settings) -> Self {
        Self { low, high, settings, known: None }
    }

    /// `changed` are boxes around everything that has moved, come or gone since the last time, where it was and where it
    /// is. The triangles have to be the same ones in the same order then, those that are gone with all corners in one
    /// place. Without `changed` everything is done again. `other_sky` says that the sky, the sun or lamps are others, or
    /// turned: a ship that rolls. Then every ray still ends where it did, and only what shines there is asked again.
    ///
    /// After a change light goes one bounce further with each call, so a few more calls with nothing changed get closer.
    pub fn solve(&mut self, asked: &Asked, changed: Option<&[(Vec3, Vec3)]>, other_sky: bool) -> Lit {
        let Settings { rays, bounces, .. } = self.settings;
        // A little wider, or rays that end right on a side would be missed.
        let wider = |(low, high): &(Vec3, Vec3)| (*low - 0.01, *high + 0.01);
        let before = self.known.take().filter(|_| changed.is_some());
        let changed: Vec<_> = changed.unwrap_or_default().iter().map(wider).collect();
        let again = before.is_some();
        let mut known = match before {
            Some(before) if changed.is_empty() => before,
            before => self.look(asked, before, &changed),
        };
        if !again || !changed.is_empty() || other_sky {
            known.patches.shine(asked, &known.bvh);
        }
        let open = around(&|along| (asked.sky)(along), rays);
        for _ in 0..if again { 1 } else { bounces } {
            let glows = known.patches.glow(&known.lit, self.high, &open);
            known.lit.faces = all(known.points.len(), |i| {
                let faces = known.points[i].as_ref().map(|point| gather(&point.shares, &glows)).unwrap_or_default();
                faces.map(|face| face * 4.0 / rays as f32)
            });
        }
        let lit = known.lit.clone();
        self.known = Some(known);
        lit
    }

    /// Where rooms aren't tight, once their light is known. `rays` for each of their points: 4096 find a crack of a
    /// centimetre along a wall.
    pub fn cracks(&self, rays: usize) -> Vec<Crack> {
        let Some(Known { bvh, places, lit, .. }) = &self.known else { return Vec::new() };
        let indoors: Vec<Vec3> = places.iter().flatten().copied().filter(|at| lit.room_of(*at).is_some()).collect();
        cracks(bvh, lit, &indoors, rays)
    }

    /// Sends the rays that a change can reach, and puts all of them together.
    fn look(&self, asked: &Asked, before: Option<Known>, changed: &[(Vec3, Vec3)]) -> Known {
        let bvh = Bvh::new(asked.triangles);
        let mut known = self.build(asked, bvh, before, changed);
        let lattice = known.lit.points.element_product() as usize;
        // The same way round every time, so that nothing flickers when walls move.
        let along = |i: usize, ray: usize| anywhere(point(ray, i % lattice));
        let (old, bvh) = (&known.points, &known.bvh);
        let seen: Vec<Option<Vec<Seen>>> = all(known.places.len(), |i| {
            let from = known.places[i]?;
            let touched = |ray: &Seen, along: Vec3| {
                let reach = ray.end().map_or(FAR, |(_, distance)| distance);
                changed.iter().any(|(low, high)| crosses(from, along, reach, *low, *high))
            };
            let look = |ray: usize| {
                let along = along(i, ray);
                let known = old[i].as_ref().map(|point| point.seen[ray]).filter(|known| !touched(known, along));
                known.unwrap_or_else(|| look(bvh, from, along))
            };
            Some((0..self.settings.rays).map(look).collect())
        });
        let rays = |i: usize| {
            let rays = seen[i].as_ref()?.iter().enumerate();
            Some((known.places[i]?, rays.map(move |(ray, seen)| (along(i, ray), *seen))))
        };
        let (patches, shares) = Patches::find(asked.triangles, bvh, &known.lit, seen.len(), rays);
        let lattice = known.lit.points.element_product() as usize;
        let outdoors = usize::from(known.lit.outdoors());
        known.lit.out = (shares.iter().enumerate())
            .map(|(i, shares)| if i / lattice == outdoors { [1.0; 6] } else { patches.out(shares) })
            .collect();
        known.patches = patches;
        known.points = seen.into_iter().zip(shares).map(|(seen, shares)| Some(Point { seen: seen?, shares })).collect();
        known
    }

    /// Rooms, and points in them that know what they knew, if they still are where they were.
    fn build(&self, asked: &Asked, bvh: Bvh, before: Option<Known>, changed: &[(Vec3, Vec3)]) -> Known {
        let Settings { spacing, coarse, fine, .. } = self.settings;
        let (low, high) = (self.low, self.high);
        let solid: Vec<Triangle> = asked.triangles.iter().filter(|t| t.through == Vec3::ZERO).copied().collect();
        let walls = if solid.len() < asked.triangles.len() { &Bvh::new(&solid) } else { &bvh };
        let (rooms, says, old) = match before {
            Some(Known { rooms, says, places, points, lit, .. }) => {
                (Some((rooms, changed)), Some((says, changed)), Some((places, points, lit)))
            }
            None => (None, None, None),
        };
        let rooms = Rooms::find(walls, Boxes::new(low, high, coarse), rooms);
        let size = high - low;
        let points = (size / spacing).ceil().as_uvec3() + 1;
        let labels = Boxes::new(low, high, fine);
        let says = who_says(walls, &rooms, labels, says);
        let mixed = rooms.mixed(2);
        let near_mixed = rooms.near_mixed(&mixed);
        let belongs = all(labels.len(), |i| {
            let from = beside_dark(walls, &rooms, labels, &says, i);
            let found = match from.map(|from| from as usize) {
                Some(own) if near_mixed[own] => rooms.finer(&mixed, own, labels.middle(i), fine),
                Some(own) => mixed[own],
                None => Belongs::to(0),
            };
            // One with air of both sides in it says neither: which side counts depends on where one looks from.
            Belongs { wall: says[i].wall || from != says[i].from, ..found }
        });
        let mut lit = Lit {
            low,
            spacing: size / (points - 1).as_vec3(),
            points,
            rooms: rooms.count.max(1),
            fine: Vec3::splat(fine),
            labels: labels.count,
            belongs: belongs.into(),
            faces: Vec::new(),
            out: Vec::new(),
        };
        let places = place_points(walls, &rooms, &lit);
        let lattice = points.element_product() as usize;
        let key = |i: usize, at: Vec3| (i % lattice, at.to_array().map(f32::to_bits));
        let mut old: HashMap<_, _> = (old.into_iter())
            .flat_map(|(places, points, lit)| places.into_iter().zip(points).zip(lit.faces).enumerate())
            .filter_map(|(i, ((at, point), faces))| Some((key(i, at?), (point?, faces))))
            .collect();
        let (points, faces) = (places.iter().enumerate())
            .map(|(i, at)| match at.and_then(|at| old.remove(&key(i, at))) {
                Some((point, faces)) => (Some(point), faces),
                None => (None, [Vec3::ZERO; 6]),
            })
            .unzip();
        lit.faces = faces;
        Known { bvh, patches: Patches::default(), rooms, says, places, points, lit }
    }
}

pub(crate) const FAR: f32 = 1e4;

/// Whether a ray goes through a box.
fn crosses(from: Vec3, along: Vec3, reach: f32, low: Vec3, high: Vec3) -> bool {
    let inverse = along.recip();
    let (a, b) = ((low - from) * inverse, (high - from) * inverse);
    a.min(b).max_element().max(0.0) <= a.max(b).min_element().min(reach)
}

fn add(faces: &mut [Vec3; 6], along: Vec3, light: Vec3) {
    for axis in 0..3 {
        faces[axis * 2 + usize::from(along[axis] < 0.0)] += light * along[axis].abs();
    }
}

pub(crate) fn cube(faces: &[Vec3; 6], normal: Vec3) -> Vec3 {
    (0..3).map(|axis| faces[axis * 2 + usize::from(normal[axis] < 0.0)] * normal[axis] * normal[axis]).sum()
}

/// The six numbers in the open.
fn around(sky: &(dyn Fn(Vec3) -> Vec3 + Sync), rays: usize) -> [Vec3; 6] {
    let mut faces = [Vec3::ZERO; 6];
    for ray in 0..rays {
        let along = anywhere(point(ray, 0));
        add(&mut faces, along, sky(along));
    }
    faces.map(|face| face * 4.0 / rays as f32)
}

fn look(bvh: &Bvh, from: Vec3, along: Vec3) -> Seen {
    bvh.hit(from, along, FAR)
        .map_or(Seen { triangle: SKY, distance: 0.0 }, |hit| Seen { triangle: hit.triangle, distance: hit.distance })
}

/// What the sky, the sun and lamps make of the end of a ray.
fn glow(asked: &Asked, bvh: &Bvh, from: Vec3, along: Vec3, seen: &Seen) -> Vec3 {
    if seen.triangle == SKY {
        return (asked.sky)(along);
    }
    let (at, normal) = (from + along * seen.distance, bvh.toward(seen.triangle, along));
    let Triangle { color, through, .. } = asked.triangles[seen.triangle as usize];
    direct(asked, bvh, (at, normal), color, through)
}

type Before<'a, T> = Option<(T, &'a [(Vec3, Vec3)])>;

/// Which room a fine box is in.
#[derive(Clone, Copy)]
struct Says {
    /// A coarse box in the same air.
    from: Option<u32>,
    wall: bool,
    /// Not seen from here, but heard from the next one.
    told: bool,
}

/// For each fine box, the coarse one that it is in the same air with.
fn who_says(bvh: &Bvh, rooms: &Rooms, labels: Boxes, before: Before<Vec<Says>>) -> Vec<Says> {
    let near_change = |middle: Vec3, changed: &[(Vec3, Vec3)]| {
        // Spots ask up to one and a half coarse boxes away, and a change can fill coarse boxes one further from it.
        let far = Vec3::splat(rooms.boxes.size * 3.0);
        changed.iter().any(|(low, high)| middle.cmpge(*low - far).all() && middle.cmple(*high + far).all())
    };
    let says =
        |from: Option<u32>| Says { from, wall: from.is_none_or(|from| rooms.gap[from as usize]), told: from.is_none() };
    let mut found: Vec<Says> = all(labels.len(), |i| {
        let middle = labels.middle(i);
        if let Some((before, changed)) = &before
            && !near_change(middle, changed)
        {
            // What a wall was told is asked again, or it would keep the word of air that is gone.
            return says(before[i].from.filter(|_| !before[i].told));
        }
        let own = rooms.boxes.around(middle);
        // From the box to the spot, because inside of a solid nothing can be said.
        let clear = |i: usize| {
            let from = rooms.boxes.middle(i);
            rooms.room[i] != NONE && !bvh.blocked(from, middle - from, 1.0)
        };
        if let Some(own) = rooms.boxes.index(own).filter(|own| clear(*own)) {
            return says(Some(own as u32));
        }
        let mut near: Vec<(f32, usize)> = (0..27)
            .map(|n| own + IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1))
            .filter_map(|place| rooms.boxes.index(place))
            .map(|i| (rooms.boxes.middle(i).distance_squared(middle), i))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        says(near.into_iter().map(|(_, i)| i).find(|i| clear(*i)).map(|i| i as u32))
    });
    // Inside walls, what is next to them.
    let mut empty: Vec<usize> = (0..found.len()).filter(|i| found[*i].from.is_none()).collect();
    for _ in 0..4 {
        let next = |i: usize| {
            let place = labels.place(i);
            let known = |way: Vec3| found[labels.index(place + way.as_ivec3())?].from;
            FACES.into_iter().filter_map(known).min_by_key(|from| rooms.open(*from))
        };
        let filled: Vec<(usize, Option<u32>)> = empty.iter().map(|i| (*i, next(*i))).collect();
        filled.iter().for_each(|(i, from)| found[*i].from = *from);
        empty = filled.into_iter().filter(|(_, from)| from.is_none()).map(|(i, _)| i).collect();
    }
    found
}

/// A floor may be thinner than a fine box. Then the top of the wall below it reads the same box as what stands on it. Such a
/// box counts as a wall, so that whoever asks looks further out to its own side. If there is nothing either, a dark line is
/// less wrong than daylight along a ceiling, so it is taken to be indoors. The same goes for a room
/// against the hollow of its wall, and for the narrow end of a room, where slanted walls cut boxes at their corners.
fn beside_dark(bvh: &Bvh, rooms: &Rooms, labels: Boxes, says: &[Says], i: usize) -> Option<u32> {
    let own = says[i].from?;
    // The lower the better: a room, the hollow of a wall, the open.
    let rank = |from: u32| if rooms.open(from) { 2 } else { u8::from(rooms.gap[from as usize]) };
    if rank(own) == 0 {
        return Some(own);
    }
    let (place, middle) = (labels.place(i), labels.middle(i));
    let behind = |way: &IVec3| {
        let other = says[labels.index(place + way)?].from?;
        (rank(other) < rank(own) && bvh.blocked(middle, way.as_vec3() * 0.5 * labels.size, 1.0)).then_some(other)
    };
    let all_around = (0..27).map(|n| IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1)).filter(|way| *way != IVec3::ZERO);
    // What is next to its sides counts before what is next to its corners.
    all_around
        .filter_map(|way| Some((way.length_squared(), behind(&way)?)))
        .min_by_key(|(far, from)| (rank(*from), *far))
        .map(|(_, from)| from)
        .or(Some(own))
}

/// Where each room's points look from: their own place on the lattice, or the nearest one that is in the room. Points
/// that no spot of the room reads have none.
fn place_points(bvh: &Bvh, rooms: &Rooms, lit: &Lit) -> Vec<Option<Vec3>> {
    let lattice = lit.points.element_product() as usize;
    // From any spot, all eight points around it are at most this far.
    let reach = lit.spacing.length() + rooms.boxes.size;
    let steps = (reach / rooms.boxes.size).ceil() as i32;
    let found = all(lattice, |i| {
        let size = lit.points.as_usizevec3();
        let place = UVec3::new((i % size.x) as u32, (i / size.x % size.y) as u32, (i / size.x / size.y) as u32);
        let at = lit.low + place.as_vec3() * lit.spacing;
        let own = rooms.boxes.around(at);
        let mut nearest = vec![(reach * reach, None); lit.rooms];
        for z in -steps..=steps {
            for y in -steps..=steps {
                for x in -steps..=steps {
                    let Some(i) = rooms.boxes.index(own + IVec3::new(x, y, z)) else { continue };
                    let far = rooms.boxes.middle(i).distance_squared(at);
                    if rooms.room[i] != NONE && far < nearest[rooms.room[i] as usize].0 {
                        nearest[rooms.room[i] as usize] = (far, Some(i));
                    }
                }
            }
        }
        let place = |(_, i): (f32, Option<usize>)| {
            let middle = rooms.boxes.middle(i?);
            let near = middle.distance(at) < rooms.boxes.size;
            // Not right on a surface.
            let clear = near && !bvh.blocked(middle, (at - middle) * 1.2, 1.0) && !bvh.inside(at);
            Some(if clear { at } else { middle })
        };
        nearest.into_iter().map(place).collect::<Vec<_>>()
    });
    (0..lit.rooms).flat_map(|room| found.iter().map(move |places| places[room])).collect()
}

/// The slow way: what a white matte surface at `at` glows with, from many whole paths. To compare with.
pub fn exact(asked: &Asked, at: Vec3, normal: Vec3, paths: usize) -> Vec3 {
    let bvh = Bvh::new(asked.triangles);
    let sum: Vec3 = all(paths, |path| {
        let (mut at, mut normal, mut through, mut sum) = (at, normal, Vec3::ONE, Vec3::ZERO);
        for bounce in 0..24 {
            // Only the first is evenly spread. The same spread for all would tie each bounce to the one before.
            let toss = if bounce == 0 { point(path, 1) } else { point(0, path * 64 + bounce) };
            let along = matte(normal, toss);
            let from = at + normal * 1e-3;
            let seen = look(&bvh, from, along);
            sum += through * glow(asked, &bvh, from, along, &seen);
            if seen.triangle == SKY {
                break;
            }
            let (end, side) = (from + along * seen.distance, bvh.toward(seen.triangle, along));
            let Triangle { color, through: sheet, .. } = asked.triangles[seen.triangle as usize];
            // By chance back, or on through a sheet, each as often as it shines that way.
            let (back, on) = (color.element_sum(), sheet.element_sum());
            let passes = on > 0.0 && point(1, path * 64 + bounce).x * (back + on) < on;
            (at, normal) = (end, if passes { -side } else { side });
            through *= if passes {
                sheet * ((back + on) / on)
            } else if on > 0.0 {
                color * ((back + on) / back)
            } else {
                color
            };
            if through.max_element() < 1e-3 {
                break;
            }
        }
        sum
    })
    .into_iter()
    .sum();
    sum / paths as f32
}

impl Lit {
    /// What a white matte ball at `at` glows with on average, anywhere in the air.
    pub fn around(&self, at: Vec3) -> Vec3 {
        let Belongs { a, b, share, .. } = self.belongs(at);
        let mean = |room: u16| FACES.iter().map(|way| self.room(room as usize, at, *way)).sum::<Vec3>() / 6.0;
        mean(a).lerp(mean(b), share)
    }

    /// For a graphics card: a picture in depth of four numbers a dot. The shader in `eng-bevy` reads it.
    ///
    /// The first dots of layer 0 hold `(points, rooms)`, `(fine boxes, size of one)` and `(size of the space, OFF)`. Then come
    /// the fine boxes `(a, b, share, slope)`, the share less two inside of something solid, the slope as one number with three digits of 15, and then the points, room after room, with the six faces
    /// side by side: the light, and [`Self::out`].
    pub fn packed(&self) -> Packed {
        let (points, labels) = (self.points, self.labels);
        let light = self.packed_light();
        let size = UVec3::new(light.size.x.max(labels.x).max(3), points.y.max(labels.y), light.from.z + light.size.z);
        let mut dots = vec![Vec4::ZERO; size.element_product() as usize];
        let at = |x: u32, y: u32, z: u32| ((z * size.y + y) * size.x + x) as usize;
        dots[at(0, 0, 0)] = points.as_vec3().extend(self.rooms as f32);
        dots[at(1, 0, 0)] = labels.as_vec3().extend(self.fine.x);
        dots[at(2, 0, 0)] = (self.spacing * (points - 1).as_vec3()).extend(OFF);
        for (i, Belongs { a, b, share, slope, wall }) in self.belongs.iter().enumerate() {
            let i = i as u32;
            let (x, y, z) = (i % labels.x, i / labels.x % labels.y, i / labels.x / labels.y);
            // Small enough for a number of 16 bits to hold exactly, from -1687 to 1687.
            let slope = (*slope * (STEPS / STEEPEST)).round().clamp(Vec3::splat(-STEPS), Vec3::splat(STEPS));
            let slope = slope.dot(Vec3::new(1.0, 15.0, 225.0));
            dots[at(x, y, 1 + z)] = Vec4::new(*a as f32, *b as f32, if *wall { *share - 2.0 } else { *share }, slope);
        }
        for (i, row) in (0..).zip(light.dots.chunks(light.size.x as usize)) {
            let first = at(0, i % light.size.y, light.from.z + i / light.size.y);
            dots[first..first + row.len()].copy_from_slice(row);
        }
        Packed { from: UVec3::ZERO, size, dots }
    }

    /// The part of [`Self::packed`] with the light itself. Nothing else changes while all walls stay where they are.
    pub fn packed_light(&self) -> Packed {
        let points = self.points;
        let size = UVec3::new(points.x * 6, points.y, points.z * self.rooms as u32);
        let mut dots = vec![Vec4::ZERO; size.element_product() as usize];
        for (i, (faces, out)) in self.faces.iter().zip(&self.out).enumerate() {
            let (x, row) = (i % points.x as usize, i / points.x as usize);
            for (face, (light, out)) in faces.iter().zip(out).enumerate() {
                dots[row * size.x as usize + face * points.x as usize + x] = light.extend(*out);
            }
        }
        Packed { from: UVec3::new(0, 0, 1 + self.labels.z), size, dots }
    }
}

/// A box of dots from `from` on, x fastest and z slowest.
pub struct Packed {
    pub from: UVec3,
    pub size: UVec3,
    pub dots: Vec<Vec4>,
}
