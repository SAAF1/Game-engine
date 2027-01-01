//! The cooked test wall, judged by where its stones are and nothing else. Written before the cooker could make it: what
//! has to be true comes from step 1 of `docs/specs/MODELS.md`.

use eng_assets::PieceList;
use eng_core::*;
use eng_physics::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

/// The widest gap at which two stones still touch.
const WIDEST_GAP: f64 = 0.005;
/// How much one gap may differ from another: room for rounding in the file.
const ALIKE: f64 = 0.0003;
/// Stones that face each other this close have a joint between them. Further apart, there is a hole.
const JOINT: f64 = 0.05;
/// A quarter of a stone, less what the lengths may give.
const QUARTER: f64 = 0.23;
/// What one can see through has to be this wide and high at least.
const WINDOW: f64 = 0.3;

const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

/// From `low` to `high`, along the axes.
#[derive(Clone, Copy, Debug)]
struct Block {
    low: DVec3,
    high: DVec3,
}

impl Block {
    /// How far the two overlap along an axis. Below 0 it is how far they are apart.
    fn shared(&self, other: &Self, axis: usize) -> f64 {
        self.high[axis].min(other.high[axis]) - self.low[axis].max(other.low[axis])
    }

    fn overlaps(&self, other: &Self) -> bool {
        [X, Y, Z].iter().all(|&axis| self.shared(other, axis) > 1e-4)
    }

    /// Seen from above.
    fn area(&self) -> f64 {
        (self.high.x - self.low.x) * (self.high.z - self.low.z)
    }

    /// How much of it has one of `others` straight above or below it, from 0 to 1.
    fn covered(&self, others: &[Stone]) -> f64 {
        let shared = |other: &Stone| self.shared(&other.block, X).max(0.0) * self.shared(&other.block, Z).max(0.0);
        others.iter().map(shared).sum::<f64>() / self.area()
    }

    fn long_axis(&self) -> usize {
        if self.high.x - self.low.x > self.high.z - self.low.z { X } else { Z }
    }

    fn length(&self) -> f64 {
        let axis = self.long_axis();
        self.high[axis] - self.low[axis]
    }
}

#[derive(Clone, Debug)]
struct Stone {
    name: String,
    block: Block,
}

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
}

fn list() -> PieceList {
    PieceList::load(&repo("crates/eng-assets/tests/wall.pieces.ron")).unwrap()
}

fn stones() -> Vec<Stone> {
    let stone = |piece: eng_assets::Piece| {
        let name = piece.name;
        let [(pose, Shape::Box { half })] = piece.solid[..] else { panic!("{name} isn't one box") };
        let half = half.as_dvec3();
        let [x, y, z] = [DVec3::X * half.x, DVec3::Y * half.y, DVec3::Z * half.z].map(|v| (pose.rotation * v).abs());
        let reach = x + y + z;
        let turned = reach.element_product() / half.element_product() - 1.0;
        assert!(turned.abs() < 1e-3, "{name} isn't square to the wall");
        Stone { name, block: Block { low: pose.position - reach, high: pose.position + reach } }
    };
    list().pieces.into_iter().map(stone).collect()
}

/// Each two of them once.
fn pairs(stones: &[Stone]) -> impl Iterator<Item = (&Stone, &Stone)> {
    stones.iter().enumerate().flat_map(|(i, a)| stones[i + 1..].iter().map(move |b| (a, b)))
}

/// The space between two stones that face each other.
struct Joint<'a> {
    between: [&'a Stone; 2],
    /// Across the gap.
    axis: usize,
    gap: f64,
    /// The gap itself, as wide and high as both stones have it.
    space: Block,
}

fn joints(stones: &[Stone]) -> Vec<Joint<'_>> {
    let mut joints = Vec::new();
    for (a, b) in pairs(stones) {
        for (axis, others) in [(X, [Y, Z]), (Y, [X, Z]), (Z, [X, Y])] {
            let gap = -a.block.shared(&b.block, axis);
            let facing = others.iter().all(|&other| a.block.shared(&b.block, other) > 0.01);
            if facing && gap < JOINT {
                let (from, to) = (a.block.low.max(b.block.low), a.block.high.min(b.block.high));
                let space = Block { low: from.min(to), high: from.max(to) };
                joints.push(Joint { between: [a, b], axis, gap, space });
            }
        }
    }
    joints
}

/// How long most stones are.
fn usual_length(stones: &[Stone]) -> f64 {
    let mut lengths: Vec<f64> = stones.iter().map(|stone| stone.block.length()).collect();
    lengths.sort_by(f64::total_cmp);
    lengths[lengths.len() / 2]
}

/// The stones right below this one.
fn below(stone: &Stone, stones: &[Stone]) -> Vec<Stone> {
    let right_below = |other: &&Stone| {
        let apart = stone.block.low.y - other.block.high.y;
        (-1e-4..WIDEST_GAP + ALIKE).contains(&apart)
            && [X, Z].iter().all(|&a| stone.block.shared(&other.block, a) > 0.0)
    };
    stones.iter().filter(right_below).cloned().collect()
}

fn on_the_ground(stone: &Stone) -> bool {
    stone.block.low.y.abs() < ALIKE
}

/// The stones with a hole below them: where the hole is, seen from above, with no height yet.
fn lintels(stones: &[Stone]) -> Vec<(&Stone, Block)> {
    let hole = |stone: &Stone| {
        let (axis, held_by) = (stone.block.long_axis(), below(stone, stones));
        let mut held: Vec<_> = held_by.iter().map(|s| (s.block.low[axis], s.block.high[axis])).collect();
        held.sort_by(|a, b| a.0.total_cmp(&b.0));
        let wide = |pair: &&[(f64, f64)]| pair[1].0 - pair[0].1;
        let hole = held.windows(2).max_by(|a, b| wide(a).total_cmp(&wide(b))).filter(|pair| wide(pair) > JOINT)?;
        let mut space = Block { low: stone.block.low, high: stone.block.high.with_y(stone.block.low.y) };
        (space.low[axis], space.high[axis]) = (hole[0].1, hole[1].0);
        Some(space)
    };
    stones.iter().filter(|stone| !on_the_ground(stone)).filter_map(|stone| Some((stone, hole(stone)?))).collect()
}

#[test]
fn about_two_hundred_stones_of_one_material() {
    let list = list();
    assert!((180..=220).contains(&list.pieces.len()), "{} stones", list.pieces.len());
    let of = &list.pieces[0].of;
    for piece in &list.pieces {
        assert_eq!(&piece.of, of, "{}", piece.name);
    }
    let material = repo("assets/materials").join(format!("{of}.material.ron"));
    assert!(material.is_file(), "`{of}` isn't an exact material");
}

#[test]
fn no_stone_is_in_another() {
    for (a, b) in pairs(&stones()) {
        assert!(!a.block.overlaps(&b.block), "{} is in {}", a.name, b.name);
    }
}

#[test]
fn no_stone_hangs_in_the_air() {
    let stones = stones();
    let quarter = QUARTER * usual_length(&stones);
    for stone in &stones {
        let (name, block) = (&stone.name, stone.block);
        assert!(block.low.y > -ALIKE, "{name} is in the ground");
        if on_the_ground(stone) {
            continue;
        }
        let held_by = below(stone, &stones);
        // All four corners are held, so its middle is too. 2 cm are more than any gap between two stones below.
        for (x, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let low = block.low + DVec3::new(x, 0.0, z) * (block.high - block.low - DVec3::splat(0.02));
            let corner = Block { low, high: low + DVec3::splat(0.02) };
            let covered = corner.covered(&held_by);
            assert!(covered > 0.5, "{name}: nothing holds its corner at {low}, only {covered:.2} of it");
        }
    }
    for (stone, hole) in lintels(&stones) {
        let axis = stone.block.long_axis();
        let held = [hole.low[axis] - stone.block.low[axis], stone.block.high[axis] - hole.high[axis]];
        assert!(held.iter().all(|held| *held > quarter), "{} lies on {held:?} m beside the hole", stone.name);
    }
}

#[test]
fn the_same_gap_all_over() {
    let stones = stones();
    let joints = joints(&stones);
    let first = joints[0].gap;
    assert!(first > 0.0005 && first < WIDEST_GAP + ALIKE, "a gap of {first} m");
    for Joint { between: [a, b], gap, .. } in &joints {
        assert!((gap - first).abs() < ALIKE, "{} and {} are {gap} m apart, others {first} m", a.name, b.name);
    }
    // Every stone but those on the ground has one below, and nearly every one has a neighbour.
    let level = joints.iter().filter(|joint| joint.axis == Y).count();
    assert!(level > stones.len() * 3 / 4, "only {level} level joints");
    assert!(joints.len() - level > stones.len() / 2, "only {} upright joints", joints.len() - level);
}

#[test]
fn upright_joints_are_staggered() {
    let stones = stones();
    let quarter = QUARTER * usual_length(&stones);
    let joints = joints(&stones);
    let upright: Vec<_> = joints.iter().filter(|joint| joint.axis != Y).collect();
    let mut compared = 0;
    for upper in &upright {
        for lower in &upright {
            let (axis, across) = (upper.axis, if upper.axis == X { Z } else { X });
            let apart = upper.space.low.y - lower.space.high.y;
            let next_course = (-1e-4..WIDEST_GAP + ALIKE).contains(&apart);
            if lower.axis != axis || !next_course || upper.space.shared(&lower.space, across) < 0.01 {
                continue;
            }
            compared += 1;
            let middle = |joint: &Joint| (joint.space.low[axis] + joint.space.high[axis]) / 2.0;
            let aside = (middle(upper) - middle(lower)).abs();
            let names = [upper, lower].map(|joint| joint.between.map(|stone| stone.name.as_str()));
            assert!(aside > quarter, "the joints of {names:?} are only {aside:.3} m aside");
        }
    }
    assert!(compared > stones.len(), "only {compared} pairs of joints");
}

#[test]
fn it_has_a_corner_and_a_window() {
    let stones = stones();
    for axis in [X, Z] {
        let other = X + Z - axis;
        let long =
            |s: &&Stone| s.block.high[axis] - s.block.low[axis] > 1.3 * (s.block.high[other] - s.block.low[other]);
        let along = stones.iter().filter(long).count();
        assert!(along >= 10, "only {along} stones lie along {}", ["X", "Y", "Z"][axis]);
    }

    let lintels = lintels(&stones);
    assert!(!lintels.is_empty(), "no opening");
    for (stone, hole) in lintels {
        let (axis, through) = (stone.block.long_axis(), X + Z - stone.block.long_axis());
        let wide = hole.high[axis] - hole.low[axis];
        assert!(wide > WINDOW - ALIKE, "a hole of {wide:.3} m below {}", stone.name);
        // From a metre before the wall to a metre behind it.
        let mut view = hole;
        view.low.y -= WINDOW;
        view.low[through] -= 1.0;
        view.high[through] += 1.0;
        let blocks = stones.iter().find(|other| other.block.overlaps(&view));
        assert!(blocks.is_none(), "{} is in the opening below {}", blocks.unwrap().name, stone.name);
    }
}

#[derive(Deserialize)]
struct Material {
    /// kg/m3
    density: f64,
}

/// As one loose thing, as if the mortar never gave. Single stones would sink by the gaps between them.
#[test]
fn it_stands_still_for_a_minute() {
    let PieceList { pieces, .. } = list();
    let text =
        std::fs::read_to_string(repo("assets/materials").join(format!("{}.material.ron", pieces[0].of))).unwrap();
    let Material { density } = ron::from_str(&text).unwrap();
    let blocks: Vec<Block> = stones().into_iter().map(|stone| stone.block).collect();
    let volume: f64 = blocks.iter().map(|block| (block.high - block.low).element_product()).sum();
    let mass = volume * density;
    let low = blocks.iter().fold(DVec3::INFINITY, |low, block| low.min(block.low));
    let high = blocks.iter().fold(DVec3::NEG_INFINITY, |high, block| high.max(block.high));

    let mut world = World::new();
    let body = |kind, layer, shape, pose, mass| BodyDesc {
        kind,
        layer,
        shape,
        pose,
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.6,
        restitution: 0.0,
        continuous: false,
    };
    let ground = Shape::Box { half: Vec3::new(50.0, 0.5, 50.0) };
    let under = Pose { position: DVec3::Y * -0.5, rotation: DQuat::IDENTITY };
    world.add_body(&body(BodyKind::Static, Layer::World, ground, under, 1.0)).unwrap();
    let parts = pieces.into_iter().flat_map(|piece| piece.solid).collect();
    let wall = body(BodyKind::Dynamic, Layer::Prop, Shape::Compound { parts }, Pose::IDENTITY, mass);
    let wall = world.add_body(&wall).unwrap();

    for step in 0..(60.0 / DT) as usize {
        world.step().unwrap();
        let state = world.body(wall).unwrap();
        let time = step as f64 * DT;
        // The engine lets things sink in by a millimetre. Its corners are where turning shows most.
        for (x, y, z) in [(0, 0, 0), (1, 0, 0), (0, 0, 1), (1, 0, 1), (0, 1, 0), (1, 1, 0), (0, 1, 1), (1, 1, 1)] {
            let corner = low + DVec3::new(x as f64, y as f64, z as f64) * (high - low);
            let moved = state.pose.point_to_world(corner).distance(corner);
            assert!(moved < 0.003, "after {time:.2} s its corner at {corner} has moved {moved:.4} m");
        }
        let turned = state.pose.rotation.angle_between(DQuat::IDENTITY);
        assert!(turned < 0.001, "after {time:.2} s it has turned {turned:.5} rad");
    }
    let weighs = world.body(wall).unwrap().mass.unwrap();
    assert!((weighs / mass - 1.0).abs() < 1e-3, "{weighs} kg, not {mass}");
}
