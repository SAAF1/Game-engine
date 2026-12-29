//! Where one room ends and the next begins.

use crate::{all, bvh::Bvh, lit::Belongs};
use glam::{IVec3, UVec3, Vec3};
use std::collections::BTreeMap;

/// Two hearts of air stay apart if the neck between them is narrower than this share of the smaller one's width.
const NECK: f32 = 0.7;
/// Smaller rooms than this many boxes belong to whatever they touch: corners behind furniture, gaps in walls.
const TINY: usize = 60;
/// Each room costs memory on the graphics card for all of the space around them.
pub const MOST: usize = 24;
/// Metres. Nothing narrower than that lets a room run on into the next.
const CRACK: f32 = 0.02;

/// Boxes that fill a space. The first corner is at `low`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Boxes {
    pub low: Vec3,
    pub size: f32,
    pub count: UVec3,
}

impl Boxes {
    pub fn new(low: Vec3, high: Vec3, size: f32) -> Self {
        Self { low, size, count: ((high - low) / size - 1e-3).ceil().max(Vec3::ONE).as_uvec3() }
    }

    pub fn len(&self) -> usize {
        self.count.element_product() as usize
    }

    pub fn place(&self, i: usize) -> IVec3 {
        let (x, y) = (self.count.x as usize, self.count.y as usize);
        IVec3::new((i % x) as i32, (i / x % y) as i32, (i / x / y) as i32)
    }

    pub fn index(&self, at: IVec3) -> Option<usize> {
        let inside = at.cmpge(IVec3::ZERO).all() && at.cmplt(self.count.as_ivec3()).all();
        inside.then(|| ((at.z as u32 * self.count.y + at.y as u32) * self.count.x + at.x as u32) as usize)
    }

    pub fn middle(&self, i: usize) -> Vec3 {
        self.low + (self.place(i).as_vec3() + 0.5) * self.size
    }

    pub fn around(&self, at: Vec3) -> IVec3 {
        ((at - self.low) / self.size).floor().as_ivec3()
    }
}

const WAYS: [IVec3; 6] = [IVec3::X, IVec3::Y, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Y, IVec3::NEG_Z];

pub(crate) struct Rooms {
    pub boxes: Boxes,
    /// The room of each box, or `NONE` inside solid things.
    pub room: Vec<u16>,
    pub count: usize,
    /// For each box, whether it is in a gap of a wall and not in a room worth the name.
    pub gap: Vec<bool>,
    /// For each box, whether something thin stands between its middle and the next one's along x, y and z.
    shut: Vec<[bool; 3]>,
    /// How far each box is from what is solid, in boxes.
    width: Vec<f32>,
}

pub(crate) const NONE: u16 = u16::MAX;

impl Rooms {
    /// Whether a box is outdoors. The first one always is, at the edge of the space.
    pub fn open(&self, i: u32) -> bool {
        self.room[i as usize] == self.room[0]
    }

    /// `before` is what was found last time, and boxes around what has changed since.
    pub fn find(bvh: &Bvh, boxes: Boxes, before: Option<(Self, &[(Vec3, Vec3)])>) -> Self {
        let known = all(boxes.len(), |i| {
            let middle = boxes.middle(i);
            if let Some((before, changed)) = &before {
                let far = Vec3::splat(boxes.size);
                let near =
                    |(low, high): &(Vec3, Vec3)| middle.cmpge(*low - far).all() && middle.cmple(*high + far).all();
                if !changed.iter().any(near) {
                    return (before.room[i] == NONE, before.shut[i]);
                }
            }
            let solid = bvh.inside(middle);
            // Three side by side, or one that goes right through the crack between a door and its frame finds nothing.
            let shut = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| {
                let aside = (Vec3::ONE - way) * CRACK;
                [Vec3::ZERO, aside, -aside].into_iter().any(|aside| bvh.blocked(middle + aside, way, boxes.size))
            });
            (solid, shut)
        });
        let (solid, shut): (Vec<bool>, Vec<[bool; 3]>) = known.into_iter().unzip();
        let mut rooms =
            Self { boxes, room: vec![NONE; boxes.len()], count: 0, gap: Vec::new(), shut, width: Vec::new() };
        let width = rooms.widths(&solid);
        rooms.flood(&width);
        rooms.straighten();
        rooms.width = width;
        rooms.join_outside();
        rooms.gap = rooms.gaps();
        rooms.join_small();
        rooms
    }

    /// The box next to `i`, unless something is between them.
    fn next(&self, i: usize, way: usize) -> Option<usize> {
        let other = self.boxes.index(self.boxes.place(i) + WAYS[way])?;
        let shut = if way < 3 { self.shut[i][way] } else { self.shut[other][way - 3] };
        (!shut).then_some(other)
    }

    /// How far each box is from the nearest solid thing, in boxes, smoothed a little.
    fn widths(&self, solid: &[bool]) -> Vec<f32> {
        // Two sweeps with steps to all neighbours come within a tenth of the true distance.
        let mut far: Vec<f32> = solid.iter().map(|solid| if *solid { 0.0 } else { f32::MAX }).collect();
        for i in 0..far.len() {
            for (way, step) in WAYS.iter().enumerate().take(3) {
                if self.shut[i][way] {
                    far[i] = far[i].min(0.5);
                    if let Some(other) = self.boxes.index(self.boxes.place(i) + step) {
                        far[other] = far[other].min(0.5);
                    }
                }
            }
        }
        let steps: Vec<(IVec3, f32)> = (0..27)
            .map(|n| IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1))
            .filter(|step| step.z < 0 || step.z == 0 && (step.y < 0 || step.y == 0 && step.x < 0))
            .map(|step| (step, step.as_vec3().length()))
            .collect();
        for back in [false, true] {
            for n in 0..far.len() {
                let i = if back { far.len() - 1 - n } else { n };
                let place = self.boxes.place(i);
                for (step, length) in &steps {
                    if let Some(other) = self.boxes.index(place + if back { -*step } else { *step }) {
                        far[i] = far[i].min(far[other] + length);
                    }
                }
            }
        }
        all(far.len(), |i| {
            if solid[i] {
                return 0.0;
            }
            let near = (0..6).filter_map(|way| self.next(i, way)).map(|other| far[other]);
            let (sum, count) = near.fold((far[i], 1.0), |(sum, count), far| (sum + far, count + 1.0));
            (sum / count).min(1e6)
        })
    }

    /// From the widest spots down. Every box joins the room it touches, and two rooms join where the way between them is
    /// about as wide as they are.
    fn flood(&mut self, width: &[f32]) {
        let mut order: Vec<u32> = (0..width.len() as u32).filter(|i| width[*i as usize] > 0.0).collect();
        order.sort_by(|a, b| width[*b as usize].total_cmp(&width[*a as usize]).then(a.cmp(b)));
        let (mut parent, mut widest) = (Vec::<u32>::new(), Vec::<f32>::new());
        fn top(parent: &mut [u32], mut i: u32) -> u32 {
            while parent[i as usize] != i {
                parent[i as usize] = parent[parent[i as usize] as usize];
                i = parent[i as usize];
            }
            i
        }
        let mut owner = vec![u32::MAX; width.len()];
        for i in order {
            let i = i as usize;
            let known: Vec<usize> =
                (0..6).filter_map(|way| self.next(i, way)).filter(|other| owner[*other] != u32::MAX).collect();
            // Towards where it gets wider, or the room behind a doorway would be taken along its walls.
            let Some(up) = known.iter().copied().max_by(|a, b| width[*a].total_cmp(&width[*b]).then(b.cmp(a))) else {
                owner[i] = parent.len() as u32;
                parent.push(owner[i]);
                widest.push(width[i]);
                continue;
            };
            let mut near: Vec<u32> = known.into_iter().map(|other| top(&mut parent, owner[other])).collect();
            near.sort_by(|a, b| widest[*b as usize].total_cmp(&widest[*a as usize]).then(a.cmp(b)));
            near.dedup();
            let first = near[0];
            owner[i] = top(&mut parent, owner[up]);
            for other in &near[1..] {
                if width[i] > NECK * widest[*other as usize] {
                    parent[*other as usize] = first;
                }
            }
        }
        let mut number = vec![NONE; parent.len()];
        for (i, owner) in owner.into_iter().enumerate() {
            if owner != u32::MAX {
                let top = top(&mut parent, owner) as usize;
                if number[top] == NONE {
                    number[top] = self.count as u16;
                    self.count += 1;
                }
                self.room[i] = number[top];
            }
        }
    }

    /// A box that touches more of another room than of its own goes over to it, or it would shine as a square of its own.
    fn straighten(&mut self) {
        for _ in 0..2 {
            let before = &self.room;
            self.room = all(before.len(), |i| {
                let own = before[i];
                if own == NONE {
                    return own;
                }
                let near: Vec<u16> = (0..6).filter_map(|way| self.next(i, way)).map(|next| before[next]).collect();
                let count = |room: u16| near.iter().filter(|near| **near == room).count();
                near.iter()
                    .copied()
                    .filter(|room| *room != NONE)
                    .fold(own, |most, room| if count(room) > count(most) { room } else { most })
            });
        }
    }

    /// What reaches the edge of the space is all outdoors, however the walls divide it.
    fn join_outside(&mut self) {
        let mut outside = vec![false; self.count];
        for i in (0..self.room.len()).filter(|i| self.room[*i] != NONE) {
            let place = self.boxes.place(i);
            if place.min_element() == 0 || (self.boxes.count.as_ivec3() - place).min_element() == 1 {
                outside[self.room[i] as usize] = true;
            }
        }
        let Some(first) = outside.iter().position(|outside| *outside) else { return };
        for room in self.room.iter_mut().filter(|room| **room != NONE && outside[**room as usize]) {
            *room = first as u16;
        }
    }

    /// What is nowhere wide, or tiny. It often opens to the other side of the wall that it is in.
    fn gaps(&self) -> Vec<bool> {
        let (mut size, mut widest) = (vec![0usize; self.count], vec![0f32; self.count]);
        for (room, width) in self.room.iter().zip(&self.width).filter(|(room, _)| **room != NONE) {
            let room = *room as usize;
            (size[room], widest[room]) = (size[room] + 1, widest[room].max(*width));
        }
        self.room
            .iter()
            .map(|room| *room != NONE && (size[*room as usize] < TINY || widest[*room as usize] < 1.0))
            .collect()
    }

    /// Rooms too small to matter become part of what they open into, and more so the more rooms there are.
    fn join_small(&mut self) {
        let mut small = TINY;
        loop {
            while self.join_below(small) {}
            if self.count <= MOST || small > self.room.len() {
                return;
            }
            small *= 2;
        }
    }

    /// Joins each room of fewer boxes than `small` with the bigger one it opens into most. Says whether that left something
    /// to join. Light gets into none of those that open into nothing: gaps inside of walls. They are one dark room.
    fn join_below(&mut self, small: usize) -> bool {
        let mut size = vec![0usize; self.count];
        self.room.iter().filter(|room| **room != NONE).for_each(|room| size[*room as usize] += 1);
        let mut into: Vec<u16> = (0..self.count as u16).collect();
        let bigger = |a: u16, b: u16| (size[a as usize], b) > (size[b as usize], a);
        let (mut open, mut touch) = (vec![false; self.count], BTreeMap::new());
        for i in (0..self.room.len()).filter(|i| self.room[*i] != NONE && size[self.room[*i] as usize] < small) {
            let own = self.room[i];
            for other in (0..6).filter_map(|way| self.next(i, way)).map(|next| self.room[next]) {
                if other != NONE && other != own {
                    open[own as usize] = true;
                    if bigger(other, own) {
                        *touch.entry((own, other)).or_insert(0) += 1;
                    }
                }
            }
        }
        let mut most = vec![0; self.count];
        for ((own, other), count) in touch {
            if count > most[own as usize] {
                (most[own as usize], into[own as usize]) = (count, other);
            }
        }
        let dark = (0..self.count).find(|room| !open[*room] && size[*room] < small);
        for room in (0..self.count).filter(|room| !open[*room] && size[*room] < small) {
            into[room] = dark.unwrap_or(room) as u16;
        }
        // Always into a bigger one, so this comes to an end.
        for room in 0..self.count {
            while into[into[room] as usize] != into[room] {
                into[room] = into[into[room] as usize];
            }
        }
        let (mut number, before) = (vec![NONE; self.count], self.count);
        self.count = 0;
        for room in self.room.iter_mut().filter(|room| **room != NONE) {
            let to = into[*room as usize] as usize;
            if number[to] == NONE {
                number[to] = self.count as u16;
                self.count += 1;
            }
            *room = number[to];
        }
        self.count < before
    }

    /// Which rooms each box belongs to. The share goes evenly from one room to the other straight through an open doorway,
    /// over at most `reach` boxes on each side, and fewer where it is narrow: little light gets far through a gap. The walls beside it stay with their own room. A shut door mixes nothing.
    pub fn mixed(&self, reach: usize) -> Vec<Belongs> {
        let mut mixed: Vec<Belongs> = self.room.iter().map(|room| Belongs::to(*room)).collect();
        // How far each is from the doorway, to keep the nearest.
        let mut far = vec![usize::MAX; self.room.len()];
        for i in (0..self.room.len()).filter(|i| self.room[*i] != NONE) {
            let own = self.room[i];
            for way in 0..6 {
                let Some(next) = self.next(i, way) else { continue };
                let (other, reach) = (self.room[next], reach.min(self.width[i].min(self.width[next]) as usize));
                if other == own || other == NONE {
                    continue;
                }
                let mut at = i;
                for step in 0..reach {
                    if far[at] > step {
                        far[at] = step;
                        let share = 0.5 * (1.0 - (step as f32 + 0.5) / reach as f32);
                        let share = if own < other { share } else { 1.0 - share };
                        mixed[at] =
                            Belongs { a: own.min(other), b: own.max(other), share, slope: Vec3::ZERO, wall: false };
                    }
                    match self.next(at, (way + 3) % 6) {
                        Some(next) if self.room[next] == own => at = next,
                        _ => break,
                    }
                }
            }
        }
        mixed
    }

    /// The same for a finer box, evenly between the boxes of `mixed` that are in the same air as `own`.
    pub fn finer(&self, mixed: &[Belongs], own: usize, middle: Vec3, size: f32) -> Belongs {
        let place = (middle - self.boxes.low) / self.boxes.size - 0.5;
        let corner = place.floor();
        let step = |n: usize| IVec3::new(n as i32 & 1, n as i32 >> 1 & 1, n as i32 >> 2);
        let eight: [Option<usize>; 8] = std::array::from_fn(|n| self.boxes.index(corner.as_ivec3() + step(n)));
        let Some(first) = eight.iter().position(|i| *i == Some(own)) else { return mixed[own] };
        let mut open = [false; 8];
        open[first] = true;
        // No two are more than three steps apart.
        for _ in 0..3 {
            for n in 0..8 {
                for axis in 0..3 {
                    let (Some(i), other) = (eight[n], n ^ 1 << axis) else { continue };
                    let way = if n >> axis & 1 == 0 { axis } else { axis + 3 };
                    open[n] |= open[other] && self.next(i, way).is_some();
                }
            }
        }
        let near = || (0..8).filter(|n| open[*n]).filter_map(|n| Some((n, mixed[eight[n]?])));
        let (low, high) = (mixed[own].a, mixed[own].b);
        let pair = std::iter::once(mixed[own])
            .chain(near().map(|(_, near)| near))
            .find(|near| near.a != near.b && [near.a, near.b].contains(&low) && [near.a, near.b].contains(&high));
        let Some(Belongs { a, b, .. }) = pair else { return mixed[own] };
        let shares: Vec<(Vec3, f32)> = near()
            .filter_map(|(n, near)| {
                let share = match (near.a, near.b) {
                    known if known == (a, b) => near.share,
                    known if known == (a, a) => 0.0,
                    known if known == (b, b) => 1.0,
                    _ => return None,
                };
                Some((step(n).as_vec3(), share))
            })
            .collect();
        let at = |place: Vec3| {
            let part = (place - corner).clamp(Vec3::ZERO, Vec3::ONE);
            let (mut sum, mut all) = (0.0, 0.0);
            for (step, share) in &shares {
                let weight = (1.0 - (step - part).abs()).element_product();
                (sum, all) = (sum + weight * share, all + weight);
            }
            (all > 1e-3).then(|| sum / all)
        };
        let Some(share) = at(place) else { return mixed[own] };
        let half = 0.5 * size / self.boxes.size;
        let slope = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| {
            let (Some(before), Some(after)) = (at(place - way * half), at(place + way * half)) else { return 0.0 };
            after - before
        });
        Belongs { a, b, share, slope: slope.into(), wall: false }
    }

    /// Boxes with a mixed one next to them, or that are mixed. Nothing else needs [`Self::finer`].
    pub fn near_mixed(&self, mixed: &[Belongs]) -> Vec<bool> {
        let mut near = vec![false; mixed.len()];
        for i in (0..mixed.len()).filter(|i| mixed[*i].a != mixed[*i].b) {
            let place = self.boxes.place(i);
            for n in 0..27 {
                let step = IVec3::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1);
                self.boxes.index(place + step).into_iter().for_each(|i| near[i] = true);
            }
        }
        near
    }
}
