//! Where one room ends and the next begins.

use crate::{all, bvh::Bvh, lit::Belongs};
use glam::{IVec3, UVec3, Vec3};

/// Two hearts of air stay apart if the neck between them is narrower than this share of the smaller one's width.
const NECK: f32 = 0.7;
/// Smaller rooms than this many boxes belong to whatever they touch: corners behind furniture, gaps in walls.
const TINY: usize = 60;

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
    /// For each box, whether something thin stands between its middle and the next one's along x, y and z.
    shut: Vec<[bool; 3]>,
}

pub(crate) const NONE: u16 = u16::MAX;

impl Rooms {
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
            let shut = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| bvh.blocked(middle, way, boxes.size));
            (solid, shut)
        });
        let (solid, shut): (Vec<bool>, Vec<[bool; 3]>) = known.into_iter().unzip();
        let mut rooms = Self { boxes, room: vec![NONE; boxes.len()], count: 0, shut };
        let width = rooms.widths(&solid);
        rooms.flood(&width);
        rooms.join_outside();
        rooms.join_tiny();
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
            for way in 0..3 {
                if self.shut[i][way] {
                    far[i] = far[i].min(0.5);
                    if let Some(other) = self.boxes.index(self.boxes.place(i) + WAYS[way]) {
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
        for i in 0..owner.len() {
            if owner[i] != u32::MAX {
                let top = top(&mut parent, owner[i]) as usize;
                if number[top] == NONE {
                    number[top] = self.count as u16;
                    self.count += 1;
                }
                self.room[i] = number[top];
            }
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

    fn join_tiny(&mut self) {
        let mut size = vec![0usize; self.count];
        self.room.iter().filter(|room| **room != NONE).for_each(|room| size[*room as usize] += 1);
        let mut into: Vec<u16> = (0..self.count as u16).collect();
        for tiny in (0..self.count).filter(|room| size[*room] < TINY) {
            let mut touched = vec![0usize; self.count];
            for i in (0..self.room.len()).filter(|i| self.room[*i] as usize == tiny) {
                for other in (0..6).filter_map(|way| self.next(i, way)) {
                    let other = self.room[other];
                    if other != NONE && size[other as usize] >= TINY {
                        touched[other as usize] += 1;
                    }
                }
            }
            if let Some((most, _)) = touched.iter().enumerate().filter(|(_, n)| **n > 0).max_by_key(|(_, n)| **n) {
                into[tiny] = most as u16;
            }
        }
        // Without a neighbour it stays, as a cupboard would.
        let mut number = vec![NONE; self.count];
        self.count = 0;
        for room in self.room.iter_mut().filter(|room| **room != NONE) {
            let to = into[*room as usize] as usize;
            if number[to] == NONE {
                number[to] = self.count as u16;
                self.count += 1;
            }
            *room = number[to];
        }
    }

    /// Which rooms each box belongs to. The share goes evenly from one room to the other across an open doorway, over
    /// `reach` boxes on each side. A shut door mixes nothing.
    pub fn mixed(&self, reach: usize) -> Vec<Belongs> {
        let whole = |room: u16| Belongs { a: room, b: room, share: 0.0 };
        let mut mixed: Vec<Belongs> = self.room.iter().map(|room| whole(*room)).collect();
        let mut done = vec![false; self.room.len()];
        let mut edge = Vec::new();
        for i in (0..self.room.len()).filter(|i| self.room[*i] != NONE) {
            let across = (0..6).filter_map(|way| self.next(i, way)).map(|other| self.room[other]);
            if let Some(other) = across.filter(|room| *room != self.room[i] && *room != NONE).min() {
                edge.push((i, other));
            }
        }
        // One box further than it takes, so that a filter between the last two finds the same rooms in both.
        for step in 0..=reach {
            let other_share = (0.5 * (1.0 - (step as f32 + 0.5) / reach as f32)).max(0.0);
            let mut next = Vec::new();
            for (i, other) in edge {
                if std::mem::replace(&mut done[i], true) {
                    continue;
                }
                let own = self.room[i];
                let share = if own < other { other_share } else { 1.0 - other_share };
                mixed[i] = Belongs { a: own.min(other), b: own.max(other), share };
                let near = (0..6).filter_map(|way| self.next(i, way));
                next.extend(near.filter(|j| self.room[*j] == own && !done[*j]).map(|j| (j, other)));
            }
            edge = next;
        }
        mixed
    }
}
