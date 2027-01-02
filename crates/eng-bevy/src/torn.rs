//! Pieces that blows have marked or broken: notches, and ends that are torn. Rules 2 and 3 of `docs/specs/BREAKING.md`.
//!
//! The simulation cuts a broken stick flat. Here each half gets its flat end replaced by splinters that carry the old outside
//! on to their tips. Both halves read the same heights from the seed of the break, so they fit each other.

use crate::let_go::RINGS;
use crate::scene::{CurrentFrame, Look, Solid, Thing};
use crate::shapes::{convex_hull, corners};
use bevy::{
    asset::RenderAssetUsages, mesh::PrimitiveTopology, platform::collections::HashMap, platform::collections::HashSet,
    prelude::*,
};
use eng_core::DVec3;
use eng_sim::{Name, PieceName, Scar, Snapped, Worn, blows::Face};
use std::sync::Arc;

/// So many splinters lie side by side across the wider side of a piece, and across the other at least so many.
const WIDE: usize = 16;
const THICK: usize = 5;
/// A piece has no more corners than this across it, so that what is round stays cheap.
const MOST: usize = 28;
/// A crumbled face has so many lumps across its thinner side, and a crack through shards so many corners on its way.
const LUMPS: f64 = 2.5;
const CORNERS: f64 = 6.0;
/// What a blow took less of isn't shown as a fresh face, m.
const SHOWS: f64 = 5e-4;

/// The meshes of a worn piece, in the space of the thing it is in: what was outside already, and what is fresh.
pub fn meshes(worn: &Worn) -> [Mesh; 2] {
    let stick = Stick::new(worn);
    let mut out = Triangles { all: [const { Vec::new() }; 2], shades: [const { Vec::new() }; 2] };
    stick.draw(worn, &mut out);
    let Triangles { all: [old, fresh], shades: [old_shades, fresh_shades] } = out;
    [(old, old_shades), (fresh, fresh_shades)].map(|(points, shades)| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shades)
            .with_computed_flat_normals()
    })
}

/// Corners, three for each triangle, and how bright they are. First those of the old outside, then the fresh ones.
struct Triangles {
    all: [Vec<Vec3>; 2],
    shades: [Vec<[f32; 4]>; 2],
}

/// The same number from 0 to 1 for the same break and the same splinter.
pub(crate) fn chance(seed: u64, i: usize, j: usize, what: u64) -> f64 {
    let mut x = seed ^ ((i as u64) << 40 | (j as u64) << 20 | what).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2 {
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
    }
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// From -1 to 1, smooth, with lumps about 1 wide.
fn lumps(seed: u64, [u, v]: [f64; 2], what: u64) -> f64 {
    // Never below 0, as `chance` counts from there.
    let (u, v) = (u.max(0.0), v.max(0.0));
    let (i, j) = (u.floor() as usize, v.floor() as usize);
    let [x, y] = [u.fract(), v.fract()].map(|x| x * x * (3.0 - 2.0 * x));
    let row = |j: usize| chance(seed, i, j, what) * (1.0 - x) + chance(seed, i + 1, j, what) * x;
    (row(j) * (1.0 - y) + row(j + 1) * y) * 2.0 - 1.0
}

/// One solid of the piece. Its corners along the piece and across it, and which of them lie side by side.
struct Solidly {
    corners: Vec<DVec3>,
    edges: Vec<[u32; 2]>,
    ends: (f64, f64),
}

/// A piece as rings of points around it. Its own space is along it, then across its wider side, then across the other.
struct Stick {
    axes: [DVec3; 3],
    /// Where it begins across each side, and how far it goes.
    low: [f64; 2],
    size: [f64; 2],
    solids: Vec<Solidly>,
    /// How far across its wider side each column is, from 0 to 1.
    columns: Vec<f64>,
    rows: usize,
    /// Whether it is turned by a quarter, so that its thinner side goes the other way than in the simulation.
    flipped: bool,
    /// The places of a grid of columns and rows that lie on its outline, all around.
    outline: Vec<(usize, usize)>,
}

/// What the piece looks like from its end at some place: how far it goes across, and from where to where at each column.
struct Section {
    left: f64,
    wide: f64,
    columns: Vec<(f64, f64)>,
}

impl Section {
    /// `i` of the columns, `j` of so many rows. Both may lie between two.
    fn at(&self, share: f64, i: usize, row: f64) -> [f64; 2] {
        let (low, high) = self.columns[i];
        [self.left + self.wide * share, low + (high - low) * row]
    }
}

impl Stick {
    fn new(worn: &Worn) -> Self {
        // Turning it by a quarter keeps left and right as they are.
        let turned = worn.size[2] > worn.size[1];
        let (axes, low, size) = match turned {
            true => (
                [worn.axes[0], worn.axes[2], -worn.axes[1]],
                [worn.low[2], -worn.low[1] - worn.size[1]],
                [worn.size[2], worn.size[1]],
            ),
            false => (worn.axes, [worn.low[1], worn.low[2]], [worn.size[1], worn.size[2]]),
        };
        let solids = worn.made.iter().filter_map(|(pose, shape)| {
            let points = corners(shape);
            let faces = convex_hull(&points)?;
            let mut edges: Vec<_> = faces.iter().flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]]).collect();
            edges.retain(|[a, b]| a < b);
            let corners = points.iter().map(|point| {
                let point = pose.position + pose.rotation * point.as_dvec3();
                DVec3::new(axes[0].dot(point) - worn.low[0], axes[1].dot(point), axes[2].dot(point))
            });
            let corners: Vec<_> = corners.collect();
            let ends = corners
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), c: &DVec3| (low.min(c.x), high.max(c.x)));
            Some(Solidly { corners, edges, ends })
        });
        let mut stick = Self {
            axes,
            low,
            size,
            solids: solids.collect(),
            columns: vec![0.0, 1.0],
            rows: ((size[1] / size[0] * WIDE as f64).ceil() as usize).max(THICK),
            flipped: turned,
            outline: Vec::new(),
        };
        // All stretches of a piece share these, or their ends wouldn't fit each other.
        let middle = stick.across(worn.size[0] / 2.0);
        let (left, right) = ends_of(&middle);
        let mut columns: Vec<f64> = (0..=WIDE).map(|i| i as f64 / WIDE as f64).collect();
        if right > left {
            let own = middle.iter().flatten().map(|(u, _)| (u - left) / (right - left));
            // Corners count first: what is evenly spread gives way to them.
            let mut all: Vec<f64> = [0.0, 1.0].into_iter().chain(own).collect();
            for even in columns {
                if all.len() < MOST && all.iter().all(|other| (other - even).abs() > 0.3 / WIDE as f64) {
                    all.push(even);
                }
            }
            columns = all;
        }
        columns.sort_by(f64::total_cmp);
        columns.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        stick.columns = columns;
        let (last, rows) = (stick.columns.len() - 1, stick.rows);
        let low = (0..last).map(|i| (i, 0)).chain((0..rows).map(|j| (last, j)));
        let high = (1..=last).rev().map(|i| (i, rows)).chain((1..=rows).rev().map(|j| (0, j)));
        stick.outline = low.chain(high).collect();
        stick
    }

    /// The outline of each solid that is there, as its corners from one side to the other.
    fn across(&self, along: f64) -> Vec<Vec<(f64, f64)>> {
        const NEAR: f64 = 1e-6;
        let there = self.solids.iter().filter(|solid| (solid.ends.0 - NEAR..=solid.ends.1 + NEAR).contains(&along));
        let outline = |solid: &Solidly| {
            let along = along.clamp(solid.ends.0, solid.ends.1);
            let mut found = Vec::new();
            for [a, b] in &solid.edges {
                let (a, b) = (solid.corners[*a as usize], solid.corners[*b as usize]);
                found.extend([a, b].iter().filter(|c| (c.x - along).abs() <= NEAR).map(|c| (c.y, c.z)));
                if (a.x - along) * (b.x - along) < 0.0 {
                    let c = a.lerp(b, (along - a.x) / (b.x - a.x));
                    found.push((c.y, c.z));
                }
            }
            found
        };
        there.map(outline).filter(|found| !found.is_empty()).collect()
    }

    fn section(&self, along: f64) -> Section {
        let all = self.across(along);
        let (left, right) = ends_of(&all);
        if left > right {
            return Section {
                left: self.low[0],
                wide: 0.0,
                columns: vec![(self.low[1], self.low[1]); self.columns.len()],
            };
        }
        let lines: Vec<_> = all.iter().map(|points| [false, true].map(|up| border(points, up))).collect();
        let column = |share: &f64| {
            let u = left + (right - left) * share;
            let mut reach = (f64::INFINITY, f64::NEG_INFINITY);
            for [low, high] in &lines {
                if let (Some(low), Some(high)) = (height(low, u), height(high, u)) {
                    reach = (reach.0.min(low), reach.1.max(high));
                }
            }
            if reach.0 > reach.1 { (self.low[1], self.low[1]) } else { reach }
        };
        Section { left, wide: right - left, columns: self.columns.iter().map(column).collect() }
    }

    fn point(&self, worn: &Worn, along: f64, [u, v]: [f64; 2]) -> Vec3 {
        (self.axes[0] * (worn.low[0] + along) + self.axes[1] * u + self.axes[2] * v).as_vec3()
    }

    /// How deep a scar is beside a place, how deep that place lies, and which side of the piece it is in.
    fn notch(&self, scar: &Scar, [u, v]: [f64; 2]) -> (f64, f64, usize, f64) {
        let sides = [scar.face.dot(self.axes[1]), scar.face.dot(self.axes[2])];
        let way = usize::from(sides[1].abs() > sides[0].abs());
        let (here, side) = ([u, v], sides[way].signum());
        let lies = if side > 0.0 { self.low[way] + self.size[way] - here[way] } else { here[way] - self.low[way] };
        // The strips go along the axis that the piece had before it was turned here.
        let mut across = (here[1 - way] - self.low[1 - way]) / self.size[1 - way];
        if self.flipped && way == 0 {
            across = 1.0 - across;
        }
        let strips = scar.deep.len() as f64;
        let place = (across * strips - 0.5).clamp(0.0, strips - 1.0);
        let (one, part) = (place.floor() as usize, place.fract());
        let deep = scar.deep[one] * (1.0 - part) + scar.deep[(one + 1).min(scar.deep.len() - 1)] * part;
        (deep, lies, way, side)
    }

    /// How far the torn face of a break is from its flat cut at every place of the grid, along the piece. `up` is for the
    /// half above it.
    fn torn(&self, snapped: &Snapped, face: Face, up: bool) -> Torn {
        let section = self.section(snapped.along);
        let last = self.columns.len() - 1;
        let pulled = [snapped.pulled.dot(self.axes[1]), snapped.pulled.dot(self.axes[2])];
        let mut torn = Torn { heights: Vec::new(), places: Vec::new() };
        for i in 0..=last {
            for j in 0..=self.rows {
                let (mut share, mut row) = (self.columns[i], j as f64 / self.rows as f64);
                if face != Face::Shards && i > 0 && i < last && j > 0 && j < self.rows {
                    let moved = |what: u64| (chance(snapped.seed, i, j, what) - 0.5) * 0.7;
                    let beside = if moved(1) > 0.0 { self.columns[i + 1] - share } else { share - self.columns[i - 1] };
                    share += moved(1) * beside;
                    row += moved(2) / self.rows as f64;
                }
                let place = section.at(share, i, row);
                // From -1 at the side that was pressed to 1 at the side that was pulled.
                let lean = [0, 1].map(|k| (place[k] - self.low[k]) / self.size[k] * 2.0 - 1.0);
                let side = (lean[0] * pulled[0] + lean[1] * pulled[1]).clamp(-1.0, 1.0);
                let across = [0, 1].map(|k| place[k] - self.low[k]);
                let stands = match face {
                    Face::Splinters => {
                        let r = chance(snapped.seed, i, j, 3) * 2.0 - 1.0;
                        r.signum() * r.abs().powf(0.8) * (0.65 + 0.35 * side)
                    }
                    Face::Crumbs => {
                        let wide = self.size[0].min(self.size[1]) / LUMPS;
                        let low = lumps(snapped.seed, across.map(|x| x / wide), 3);
                        let small = lumps(snapped.seed, across.map(|x| x / wide * 2.7), 8);
                        0.55 * low + 0.25 * small + 0.4 * (chance(snapped.seed, i, j, 9) - 0.5)
                    }
                    Face::Shards => {
                        // Straight from corner to corner, and the same right through it. Every corner is at a column, or
                        // the columns beside it would cut it off.
                        let corner = |k: usize| {
                            let column = (k as f64 / CORNERS * last as f64).round() as usize;
                            (self.columns[column], chance(snapped.seed, k, 0, 3) * 2.0 - 1.0)
                        };
                        let next = (1..CORNERS as usize).find(|k| corner(*k).0 >= share).unwrap_or(CORNERS as usize);
                        let ((a, from), (b, to)) = (corner(next - 1), corner(next));
                        from + (to - from) * ((share - a) / (b - a).max(1e-9)).clamp(0.0, 1.0)
                    }
                };
                let slant = lean[0] * self.size[0] / 2.0 * snapped.slant.tan();
                let slant = slant.clamp(-snapped.splinters, snapped.splinters) * 0.5;
                let mut height = (stands * snapped.splinters + slant).clamp(-snapped.splinters, snapped.splinters);
                for scar in snapped.notches.iter().flatten() {
                    let (deep, lies, ..) = self.notch(scar, place);
                    if lies < deep {
                        // An axe never leaves it quite even.
                        let rough = 0.9 + 0.2 * chance(snapped.seed, i, j, 4);
                        let open = scar.open() * (1.0 - lies / deep) * rough;
                        let from = scar.along - snapped.along;
                        height = if up { height.max(from + open) } else { height.min(from - open) };
                    }
                }
                torn.heights.push(height);
                torn.places.push(place);
            }
        }
        torn
    }

    fn draw(&self, worn: &Worn, out: &mut Triangles) {
        let [from, to] = worn.reach;
        let middle = (from + to) / 2.0;
        let torn =
            [0, 1].map(|end| worn.ends[end].as_ref().map(|snapped| self.torn(snapped, worn.inside.face, end == 0)));
        // Behind every splinter the piece is whole.
        let whole = [0, 1].map(|end| match &torn[end] {
            Some(torn) if end == 0 => (from + torn.heights.iter().copied().fold(0.0, f64::max) + 1e-3).min(middle),
            Some(torn) => (to + torn.heights.iter().copied().fold(0.0, f64::min) - 1e-3).max(middle),
            None => worn.reach[end],
        });
        let mut stations: Vec<f64> = self.solids.iter().flat_map(|solid| solid.corners.iter().map(|c| c.x)).collect();
        for scar in &worn.scars {
            stations.extend([-1.0, -0.5, 0.0, 0.5, 1.0].map(|part| scar.along + part * scar.open()));
        }
        if worn.bends {
            stations.extend((1..RINGS).map(|i| from + (to - from) * i as f64 / RINGS as f64));
        }
        stations.retain(|x| (whole[0] + 1e-4..whole[1] - 1e-4).contains(x));
        stations.extend(whole);
        stations.sort_by(f64::total_cmp);
        stations.dedup_by(|a, b| (*a - *b).abs() < 1e-5);

        let row = |j: usize| j as f64 / self.rows as f64;
        let ring = |along: f64| -> Vec<(Vec3, Option<Vec3>)> {
            let section = self.section(along);
            let one = |&(i, j): &(usize, usize)| {
                let mut place = section.at(self.columns[i], i, row(j));
                let mut pushed = None;
                for scar in &worn.scars {
                    let (deep, lies, way, side) = self.notch(scar, place);
                    let deep = deep * (1.0 - (along - scar.along).abs() / scar.open());
                    if lies < deep {
                        place[way] -= side * (deep - lies);
                        if deep - lies > SHOWS {
                            pushed = Some((self.axes[1 + way] * side).as_vec3());
                        }
                    }
                }
                (self.point(worn, along, place), pushed)
            };
            self.outline.iter().map(one).collect()
        };
        let rings: Vec<_> = stations.iter().map(|along| ring(*along)).collect();
        for pair in rings.windows(2) {
            out.wall(&pair[0], &pair[1]);
        }
        let number = |i: usize, j: usize| i * (self.rows + 1) + j;
        for end in [0, 1] {
            let inner = if end == 0 { &rings[0] } else { &rings[rings.len() - 1] };
            let along = worn.reach[end];
            let (points, fresh): (Vec<Vec3>, _) = match &torn[end] {
                Some(torn) => {
                    let limit = |x: f64| if end == 0 { x.min(whole[0]) } else { x.max(whole[1]) };
                    let all = torn.heights.iter().zip(&torn.places);
                    (all.map(|(height, place)| self.point(worn, limit(along + height), *place)).collect(), true)
                }
                None => {
                    let section = self.section(along);
                    let all = (0..self.columns.len()).flat_map(|i| (0..=self.rows).map(move |j| (i, j)));
                    (all.map(|(i, j)| self.point(worn, along, section.at(self.columns[i], i, row(j)))).collect(), false)
                }
            };
            if fresh {
                let edge: Vec<_> = self.outline.iter().map(|&(i, j)| (points[number(i, j)], None)).collect();
                if end == 0 { out.wall(&edge, inner) } else { out.wall(inner, &edge) }
            }
            let seed = worn.ends[end].map_or(0, |snapped| snapped.seed);
            for i in 0..self.columns.len() - 1 {
                for j in 0..self.rows {
                    let [a, b, c, d] =
                        [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| points[number(i, j)]);
                    // Which way a cell is cut in two makes no gap as long as both halves do the same.
                    let pair =
                        if chance(seed, i, j, 5) < 0.5 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
                    for (k, [a, b, c]) in pair.into_iter().enumerate() {
                        let shade = if fresh { 0.72 + 0.4 * chance(seed, i, j, 6 + k as u64) as f32 } else { 1.0 };
                        out.add(if end == 0 { [a, c, b] } else { [a, b, c] }, fresh, shade);
                    }
                }
            }
        }
    }
}

/// How far a torn face stands out at each place of the grid, and where that is across the piece.
struct Torn {
    heights: Vec<f64>,
    places: Vec<[f64; 2]>,
}

impl Triangles {
    fn add(&mut self, [a, b, c]: [Vec3; 3], fresh: bool, shade: f32) {
        // Where a side has no width.
        if (b - a).cross(c - a).length_squared() < 1e-16 {
            return;
        }
        self.all[usize::from(fresh)].extend([a, b, c]);
        self.shades[usize::from(fresh)].extend([[shade, shade, shade, 1.0]; 3]);
    }

    /// From one ring around the piece to the next. A point that a blow pushed in says where the blow came from.
    fn wall(&mut self, low: &[(Vec3, Option<Vec3>)], high: &[(Vec3, Option<Vec3>)]) {
        for k in 0..low.len() {
            let next = (k + 1) % low.len();
            let [a, b, c, d] = [low[k], high[k], high[next], low[next]];
            for three in [[a, b, c], [a, c, d]] {
                let normal = (three[1].0 - three[0].0).cross(three[2].0 - three[0].0).normalize_or_zero();
                // A side is only cut off. What faces the blow is new.
                let pushed = three.iter().filter_map(|(_, pushed)| *pushed).find(|face| -normal.dot(*face) > 0.2);
                let [a, b, c] = three.map(|(point, _)| point);
                self.add([a, c, b], pushed.is_some(), 1.0);
            }
        }
    }
}

fn ends_of(all: &[Vec<(f64, f64)>]) -> (f64, f64) {
    all.iter().flatten().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), (u, _)| (low.min(*u), high.max(*u)))
}

/// The lower or the upper border of some places, from one side to the other.
fn border(points: &[(f64, f64)], up: bool) -> Vec<(f64, f64)> {
    let sign = if up { -1.0 } else { 1.0 };
    let mut points: Vec<_> = points.iter().map(|(u, v)| (*u, v * sign)).collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut line: Vec<(f64, f64)> = Vec::new();
    for next in points {
        if line.last().is_some_and(|last| next.0 - last.0 < 1e-9) {
            continue;
        }
        while let [.., a, b] = line[..] {
            if (b.0 - a.0) * (next.1 - a.1) - (b.1 - a.1) * (next.0 - a.0) > 0.0 {
                break;
            }
            line.pop();
        }
        line.push(next);
    }
    line.into_iter().map(|(u, v)| (u, v * sign)).collect()
}

/// `None` beside the line.
fn height(line: &[(f64, f64)], u: f64) -> Option<f64> {
    let (first, last) = (line.first()?, line.last()?);
    if u < first.0 - 1e-9 || u > last.0 + 1e-9 {
        return None;
    }
    let pair = line.windows(2).find(|pair| u <= pair[1].0);
    Some(pair.map_or(last.1, |pair| {
        let part = ((u - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
        pair[0].1 + (pair[1].1 - pair[0].1) * part
    }))
}

/// Part of a worn piece that is drawn.
#[derive(Component)]
pub(crate) struct Tear {
    pub thing: Name,
    pub piece: PieceName,
    /// Its corners without any bend. Empty if nothing can bend it.
    pub straight: Vec<[f32; 3]>,
    /// How far each of its bends goes now.
    pub bent: Vec<DVec3>,
}

/// What is drawn of each thing, and what that was made from.
type Drawn = HashMap<Name, (Entity, Arc<Vec<Arc<Worn>>>)>;

/// How a part of a shape is shown, if what is drawn here may take its place.
pub(crate) fn shown(hidden: bool) -> Visibility {
    if hidden { Visibility::Hidden } else { Visibility::Inherited }
}

/// Hides the parts of a thing in whose place something else is drawn, and shows the others.
fn show(children: Option<&Children>, solids: &mut Query<(&Solid, &mut Visibility)>, hidden: impl Fn(u32) -> bool) {
    for child in children.into_iter().flatten() {
        if let Ok((Solid(number), mut now)) = solids.get_mut(*child) {
            now.set_if_neq(shown(hidden(*number)));
        }
    }
}

/// Draws what blows have marked and broken, each thing anew only when something of it changed.
pub(crate) fn tear(
    mut commands: Commands,
    frame: Res<CurrentFrame>,
    things: Query<(Entity, &Thing, &Look, Option<&Children>)>,
    mut solids: Query<(&Solid, &mut Visibility)>,
    tears: Query<(), With<Tear>>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut drawn: Local<Drawn>,
) {
    let now = &frame.0.worn;
    let same =
        |name: &Name, worn: &Arc<Vec<Arc<Worn>>>| drawn.get(name).is_some_and(|(_, before)| Arc::ptr_eq(before, worn));
    if now.len() == drawn.len() && now.iter().all(|(name, worn)| same(name, worn)) {
        return;
    }
    let clear = |commands: &mut Commands, children: Option<&Children>| {
        let all = children.into_iter().flatten().filter(|child| tears.contains(**child));
        all.for_each(|child| commands.entity(*child).despawn());
    };
    let changed: Vec<_> = now.iter().filter(|(name, worn)| !same(name, worn)).map(|(name, _)| *name).collect();
    let gone: Vec<Name> = drawn.keys().filter(|name| !now.contains_key(name)).copied().collect();
    for name in gone {
        let children = drawn.remove(&name).and_then(|(thing, _)| things.get(thing).ok()).and_then(|(.., all)| all);
        clear(&mut commands, children);
        // It was only bent, and now it is as it was.
        show(children, &mut solids, |_| false);
    }
    for name in changed {
        let (Some(worn), Some(text)) = (now.get(&name), frame.0.text(name)) else { continue };
        let one = things.iter().find(|(_, thing, ..)| matches!(thing, Thing::Object(name) if name == text));
        // It comes with a later picture then.
        let Some((thing, _, Look(look), children)) = one else { continue };
        clear(&mut commands, children);
        let hidden: HashSet<u32> = worn.iter().flat_map(|worn| worn.parts.clone()).collect();
        show(children, &mut solids, |number| hidden.contains(&number));
        let mut insides: Vec<([f32; 3], Handle<StandardMaterial>)> = Vec::new();
        for worn in worn.iter() {
            let [red, green, blue] = worn.inside.color;
            let known = insides.iter().find(|(color, _)| *color == worn.inside.color).map(|(_, inside)| inside.clone());
            let inside = known.unwrap_or_else(|| {
                let inside = materials.add(StandardMaterial {
                    base_color: Color::srgb(red, green, blue),
                    perceptual_roughness: worn.inside.roughness,
                    ..default()
                });
                insides.push((worn.inside.color, inside.clone()));
                inside
            });
            for (mesh, look) in self::meshes(worn).into_iter().zip([look.clone(), inside]) {
                if mesh.count_vertices() > 0 {
                    let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|all| all.as_float3());
                    let straight = places.filter(|_| worn.bends).unwrap_or_default().to_vec();
                    let tear = Tear { thing: name, piece: worn.piece, straight, bent: Vec::new() };
                    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(look), tear, ChildOf(thing)));
                }
            }
        }
        drawn.insert(name, (thing, worn.clone()));
    }
}
