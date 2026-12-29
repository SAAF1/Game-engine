//! How much light each room gets.

use crate::{
    all, anywhere,
    bvh::{Bvh, Triangle},
    matte, point,
    rooms::{Boxes, NONE, Rooms},
};
use glam::{IVec3, UVec3, Vec3, Vec4};
use std::collections::HashMap;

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
    pub settings: Settings,
}

/// Which rooms a spot belongs to: `a <= b`, and the share of `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belongs {
    pub a: u16,
    pub b: u16,
    pub share: f32,
    /// How much the share changes from one side of the box to the other, along x, y and z.
    pub slope: Vec3,
}

impl Belongs {
    pub fn to(room: u16) -> Self {
        Self { a: room, b: room, share: 0.0, slope: Vec3::ZERO }
    }
}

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
    pub belongs: Vec<Belongs>,
    /// For each room, each point: what a white matte surface facing each of [`FACES`] glows with.
    pub faces: Vec<[Vec3; 6]>,
}

impl Lit {
    fn index(&self, room: usize, at: UVec3) -> usize {
        let of = |axis: usize| at[axis].min(self.points[axis] - 1) as usize;
        let size = self.points.as_usizevec3();
        ((room * size.z + of(2)) * size.y + of(1)) * size.x + of(0)
    }

    /// Reads as the shader does. `at` is on the surface.
    pub fn at(&self, at: Vec3, normal: Vec3) -> Vec3 {
        let Belongs { a, b, share, .. } = self.belongs(at + normal * OFF);
        let first = self.room(a as usize, at, normal);
        if a == b { first } else { first.lerp(self.room(b as usize, at, normal), share) }
    }

    pub fn belongs(&self, at: Vec3) -> Belongs {
        let place = ((at - self.low) / self.fine).clamp(Vec3::ZERO, self.labels.as_vec3() - 1e-3);
        let cell = place.as_uvec3();
        let found = self.belongs[((cell.z * self.labels.y + cell.y) * self.labels.x + cell.x) as usize];
        let share = found.share + found.slope.dot(place.fract() - 0.5);
        Belongs { share: share.clamp(0.0, 1.0), ..found }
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

/// What a ray found.
#[derive(Clone, Copy)]
struct Seen {
    along: Vec3,
    /// From the sky, or sunlight on a surface.
    glow: Vec3,
    /// Of a surface, or black for the sky.
    color: Vec3,
    at: Vec3,
    normal: Vec3,
}

/// Works the light out again and again as things move, and only does again what a change can reach.
pub struct Solver {
    low: Vec3,
    high: Vec3,
    settings: Settings,
    rooms: Option<Rooms>,
    /// For each fine box, the coarse one that says which room it is in.
    says: Vec<Option<u32>>,
    /// By the point's place on the lattice and where it really looks from.
    points: HashMap<(usize, [u32; 3]), Point>,
}

struct Point {
    seen: Vec<Seen>,
    faces: [Vec3; 6],
}

/// All at once.
pub fn light(asked: &Asked) -> Lit {
    Solver::new(asked.low, asked.high, asked.settings).solve(asked, None, false)
}

impl Solver {
    pub fn new(low: Vec3, high: Vec3, settings: Settings) -> Self {
        Self { low, high, settings, rooms: None, says: Vec::new(), points: HashMap::new() }
    }

    /// `changed` are boxes around everything that has moved, come or gone since the last time, where it was and where it
    /// is. Without them everything is done again. `other_sky` says that the sky and the sun are others, or turned: a ship
    /// that rolls. Then every ray still ends where it did, and only what shines there is asked again.
    ///
    /// After a change light goes one bounce further with each call, so a few more calls with nothing changed get closer.
    pub fn solve(&mut self, asked: &Asked, changed: Option<&[(Vec3, Vec3)]>, other_sky: bool) -> Lit {
        let Settings { spacing, coarse, fine, rays, bounces } = self.settings;
        let (low, high) = (self.low, self.high);
        let bvh = Bvh::new(asked.triangles);
        let size = high - low;
        // A little wider, or rays that end right on a side would be missed.
        let wider = |(low, high): &(Vec3, Vec3)| (*low - 0.01, *high + 0.01);
        let changed: Option<Vec<_>> =
            changed.filter(|_| self.rooms.is_some()).map(|all| all.iter().map(wider).collect());
        let changed = changed.as_deref();
        let old = changed.and_then(|changed| Some((self.rooms.take()?, changed)));
        let rooms = Rooms::find(&bvh, Boxes::new(low, high, coarse), old);
        let points = (size / spacing).ceil().as_uvec3() + 1;
        let labels = Boxes::new(low, high, fine);
        self.says = who_says(&bvh, &rooms, labels, changed.map(|changed| (std::mem::take(&mut self.says), changed)));
        let mixed = rooms.mixed(2);
        let near_mixed = rooms.near_mixed(&mixed);
        let belongs = all(labels.len(), |i| match self.says[i].map(|says| says as usize) {
            Some(own) if near_mixed[own] => rooms.finer(&mixed, own, labels.middle(i), fine),
            Some(own) => mixed[own],
            None => Belongs::to(0),
        });
        let mut lit = Lit {
            low,
            spacing: size / (points - 1).as_vec3(),
            points,
            rooms: rooms.count.max(1),
            fine: Vec3::splat(fine),
            labels: labels.count,
            belongs,
            faces: Vec::new(),
        };
        let places = place_points(&bvh, &rooms, &lit);
        let lattice = points.element_product() as usize;
        let key = |i: usize, at: Vec3| (i % lattice, at.to_array().map(f32::to_bits));
        let known: Vec<Option<&Point>> = (places.iter().enumerate())
            .map(|(i, at)| self.points.get(&key(i, (*at)?)).filter(|_| changed.is_some()))
            .collect();
        let sun = asked.sun.map_or(Vec3::Y, |(way, _)| way);
        let seen: Vec<Vec<Seen>> = all(places.len(), |i| {
            let Some(from) = places[i] else { return Vec::new() };
            if let (Some(point), Some(changed)) = (known[i], changed) {
                let again = |ray: &Seen| {
                    let sky = ray.color == Vec3::ZERO;
                    let reach = if sky { FAR } else { from.distance(ray.at) };
                    let lit = asked.sun.is_some() && !sky && ray.normal.dot(sun) > 0.0;
                    let touches = |(low, high): &(Vec3, Vec3)| {
                        crosses(from, ray.along, reach, *low, *high) || lit && crosses(ray.at, sun, FAR, *low, *high)
                    };
                    if changed.iter().any(touches) {
                        look(asked, &bvh, from, ray.along)
                    } else if other_sky {
                        Seen { glow: glow(asked, &bvh, ray), ..*ray }
                    } else {
                        *ray
                    }
                };
                return point.seen.iter().map(again).collect();
            }
            // The same way round every time, so that nothing flickers when walls move.
            (0..rays).map(|ray| look(asked, &bvh, from, anywhere(point(ray, i % lattice)))).collect()
        });
        lit.faces = known.iter().map(|known| known.map_or([Vec3::ZERO; 6], |point| point.faces)).collect();
        let open = around(&|along| (asked.sky)(along), rays);
        let (middle, half) = (low + size * 0.5, size * 0.5);
        for _ in 0..if changed.is_some() { 1 } else { bounces } {
            let before = &lit;
            lit.faces = all(places.len(), |i| {
                let mut faces = [Vec3::ZERO; 6];
                for ray in &seen[i] {
                    let mut light = ray.glow;
                    if ray.color != Vec3::ZERO {
                        let inside = (ray.at - middle).abs().cmplt(half).all();
                        let there = if inside { before.at(ray.at, ray.normal) } else { cube(&open, ray.normal) };
                        light += ray.color * there;
                    }
                    add(&mut faces, ray.along, light);
                }
                faces.map(|face| face * 4.0 / rays as f32)
            });
        }
        self.points = (places.iter().zip(seen).zip(&lit.faces).enumerate())
            .filter_map(|(i, ((at, seen), faces))| Some((key(i, (*at)?), Point { seen, faces: *faces })))
            .collect();
        self.rooms = Some(rooms);
        lit
    }
}

const FAR: f32 = 1e4;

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

fn cube(faces: &[Vec3; 6], normal: Vec3) -> Vec3 {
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

fn look(asked: &Asked, bvh: &Bvh, from: Vec3, along: Vec3) -> Seen {
    let Some(hit) = bvh.hit(from, along, FAR) else {
        return Seen { along, glow: (asked.sky)(along), color: Vec3::ZERO, at: from, normal: along };
    };
    let triangle = &asked.triangles[hit.triangle as usize];
    let normal = triangle.cross().normalize_or_zero();
    let normal = if normal.dot(along) > 0.0 { -normal } else { normal };
    let seen = Seen { along, glow: Vec3::ZERO, color: triangle.color, at: from + along * hit.distance, normal };
    Seen { glow: glow(asked, bvh, &seen), ..seen }
}

/// What the sky or the sun makes of the end of a ray.
fn glow(asked: &Asked, bvh: &Bvh, seen: &Seen) -> Vec3 {
    if seen.color == Vec3::ZERO {
        return (asked.sky)(seen.along);
    }
    match asked.sun {
        Some((way, sun)) if seen.normal.dot(way) > 0.0 && !bvh.blocked(seen.at + seen.normal * 1e-3, way, FAR) => {
            seen.color * sun * seen.normal.dot(way)
        }
        _ => Vec3::ZERO,
    }
}

type Before<'a, T> = Option<(T, &'a [(Vec3, Vec3)])>;

/// For each fine box, the coarse one that it is in the same air with.
fn who_says(bvh: &Bvh, rooms: &Rooms, labels: Boxes, before: Before<Vec<Option<u32>>>) -> Vec<Option<u32>> {
    let near_change = |middle: Vec3, changed: &[(Vec3, Vec3)]| {
        // As far as walls look for what is next to them.
        let far = Vec3::splat(rooms.boxes.size * 2.0 + labels.size * 4.0);
        changed.iter().any(|(low, high)| middle.cmpge(*low - far).all() && middle.cmple(*high + far).all())
    };
    let mut found: Vec<Option<u32>> = all(labels.len(), |i| {
        let middle = labels.middle(i);
        if let Some((before, changed)) = &before
            && !near_change(middle, changed)
        {
            return before[i];
        }
        let own = rooms.boxes.around(middle);
        // From the box to the spot, because inside of a solid nothing can be said.
        let clear = |i: usize| {
            let from = rooms.boxes.middle(i);
            rooms.room[i] != NONE && !bvh.blocked(from, middle - from, 1.0)
        };
        if let Some(own) = rooms.boxes.index(own).filter(|own| clear(*own)) {
            return Some(own as u32);
        }
        let mut near: Vec<(f32, usize)> = (0..27)
            .map(|n| own + IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1))
            .filter_map(|place| rooms.boxes.index(place))
            .map(|i| (rooms.boxes.middle(i).distance_squared(middle), i))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, i)| i).find(|i| clear(*i)).map(|i| i as u32)
    });
    // Inside walls, what is next to them.
    let mut empty: Vec<usize> = (0..found.len()).filter(|i| found[*i].is_none()).collect();
    for _ in 0..4 {
        let next = |i: usize| {
            let place = labels.place(i);
            FACES.into_iter().filter_map(|way| labels.index(place + way.as_ivec3())).find_map(|other| found[other])
        };
        let filled: Vec<(usize, Option<u32>)> = empty.iter().map(|i| (*i, next(*i))).collect();
        filled.iter().for_each(|(i, says)| found[*i] = *says);
        empty = filled.into_iter().filter(|(_, says)| says.is_none()).map(|(i, _)| i).collect();
    }
    found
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
            let seen = look(asked, &bvh, at + normal * 1e-3, along);
            sum += through * seen.glow;
            through *= seen.color;
            (at, normal) = (seen.at, seen.normal);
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

    /// For a graphics card: a picture in depth of four numbers a dot, `(size, dots)`. The shader in `eng-bevy` reads it.
    ///
    /// The first dots of layer 0 hold `(points, rooms)`, `(fine boxes, size of one)` and `(size of the space, OFF)`. Then come
    /// the fine boxes `(a, b, share, slope)`, the slope as one number with three digits of 15, and then the points, room after room, with the six faces side by side.
    pub fn packed(&self) -> (UVec3, Vec<Vec4>) {
        let (points, labels) = (self.points, self.labels);
        let size = UVec3::new(
            (points.x * 6).max(labels.x).max(3),
            points.y.max(labels.y),
            1 + labels.z + points.z * self.rooms as u32,
        );
        let mut dots = vec![Vec4::ZERO; size.element_product() as usize];
        let at = |x: u32, y: u32, z: u32| ((z * size.y + y) * size.x + x) as usize;
        dots[at(0, 0, 0)] = points.as_vec3().extend(self.rooms as f32);
        dots[at(1, 0, 0)] = labels.as_vec3().extend(self.fine.x);
        dots[at(2, 0, 0)] = (self.spacing * (points - 1).as_vec3()).extend(OFF);
        for (i, Belongs { a, b, share, slope }) in self.belongs.iter().enumerate() {
            let i = i as u32;
            let (x, y, z) = (i % labels.x, i / labels.x % labels.y, i / labels.x / labels.y);
            // Small enough for a number of 16 bits to hold exactly, from -1687 to 1687.
            let slope = (*slope * (STEPS / STEEPEST)).round().clamp(Vec3::splat(-STEPS), Vec3::splat(STEPS));
            let slope = slope.dot(Vec3::new(1.0, 15.0, 225.0));
            dots[at(x, y, 1 + z)] = Vec4::new(*a as f32, *b as f32, *share, slope);
        }
        for (i, faces) in self.faces.iter().enumerate() {
            let i = i as u32;
            let (x, y, z) = (i % points.x, i / points.x % points.y, i / points.x / points.y);
            for (face, light) in (0..).zip(faces) {
                dots[at(face * points.x + x, y, 1 + labels.z + z)] = light.extend(1.0);
            }
        }
        (size, dots)
    }
}
