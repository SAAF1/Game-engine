use super::*;
use bevy::math::{Vec2, Vec3Swizzles};
use std::sync::LazyLock;

/// Small pieces, so that a machine without a graphics card gets through.
const NATURE: Nature = Nature { piece: 0.05, step: 1.0 / 480.0, sound: 16.0, thick: 0.0005 };
const CELL: f32 = 0.09;
const GRAVITY: f32 = 9.81;

static CARD: LazyLock<(Device, Queue)> = LazyLock::new(|| {
    let (device, queue, name) = card().expect("a graphics card, or one in software");
    println!("on {name}");
    (device, queue)
});

struct Trial {
    liquid: Liquid,
    feels: Feels,
}

impl Trial {
    fn new(size: Vec3, walls: impl Fn(Vec3) -> f32, water: impl Fn(Vec3) -> bool) -> Self {
        let space = Space::around(size, CELL);
        let pieces = filled(&space, NATURE.piece, water);
        let liquid = Liquid::new(&CARD.0, space, NATURE, &pieces, &space.walls(walls));
        Self { liquid, feels: Feels { pull: Vec3::NEG_Y * GRAVITY, ..Default::default() } }
    }

    fn after(&self, seconds: f32) -> Vec<Piece> {
        let (device, queue) = &*CARD;
        self.liquid.feel(queue, self.feels);
        let steps = (seconds / NATURE.step).round() as u32;
        for from in (0..steps).step_by(40) {
            let mut encoder = device.create_command_encoder(&Default::default());
            self.liquid.move_on(&mut encoder, (steps - from).min(40));
            queue.submit([encoder.finish()]);
            device.poll(PollType::wait_indefinitely()).unwrap();
        }
        let pieces = self.liquid.read(device, queue);
        assert_eq!(pieces.len(), self.liquid.room() as usize);
        assert!(pieces.iter().all(|p| p.place.is_finite() && p.speed.is_finite()));
        pieces
    }
}

/// Where the box's own walls are.
const EDGE: f32 = 2.0 * CELL;

/// Water dammed up twice as high as it is long, on a dry floor. No front on a dry floor can be faster than
/// 2 × √(g × height). Martin and Moyce (1952) measured how far it gets, but the numbers here are from memory: their
/// paper was out of reach. Whoever has it should check them.
#[test]
fn a_burst_dam_runs_at_the_known_pace() {
    let (long, high) = (0.8, 1.6);
    let water = |at: Vec3| at.x > EDGE && at.x < EDGE + long && at.y > EDGE && at.y < EDGE + high && at.z > EDGE;
    let trial = Trial::new(Vec3::new(4.5, 2.4, 0.9), |_| 9.0, |at| water(at) && at.z < 0.9 - EDGE);
    let pace = (long / (2.0 * GRAVITY)).sqrt();
    let (mut before, mut reached) = ((0.0, 1.0), Vec::new());
    for (time, reach) in [(1.19, 1.44), (1.83, 2.11), (2.51, 3.0), (3.11, 3.89)] {
        let pieces = trial.after((time - before.0) * pace);
        let mut fronts: Vec<f32> = pieces.iter().map(|p| p.place.x).collect();
        fronts.sort_by(f32::total_cmp);
        // A few drops fly ahead.
        let front = (fronts[fronts.len() * 995 / 1000] - EDGE) / long;
        println!("after {time}: {front:.2} lengths, known {reach}");
        let fastest = (front - before.1) * long / ((time - before.0) * pace) / (GRAVITY * high).sqrt();
        assert!(fastest < 2.0, "{fastest} × √(gh)");
        assert!((front / reach - 1.0).abs() < 0.1, "{front} instead of {reach} after {time}");
        before = (time, front);
        reached.push((front, reach));
    }
    // It starts a little late, but then runs as fast.
    let ran = (reached[3].0 - reached[1].0) / (reached[3].1 - reached[1].1);
    assert!((ran - 1.0).abs() < 0.08, "{ran} of the known pace");
}

/// The surface's height above the floor in columns of `wide` metres, from how deep the uppermost pieces lie.
fn heights(pieces: &[Piece], wide: f32) -> Vec<f32> {
    let mut columns = std::collections::BTreeMap::<(i32, i32), f32>::new();
    for piece in pieces {
        let column = (piece.place / wide).floor().as_ivec3();
        let top = columns.entry((column.x, column.z)).or_default();
        *top = top.max(piece.place.y - EDGE + NATURE.piece / 2.0);
    }
    columns.into_values().collect()
}

#[test]
fn water_comes_to_rest_level_and_keeps_its_volume() {
    let size = Vec3::new(1.8, 1.44, 0.9);
    let floor = size - 2.0 * EDGE;
    // All of it on one side, and higher there.
    let water = |at: Vec3| {
        at.cmpgt(Vec3::splat(EDGE)).all() && at.z < size.z - EDGE && at.x < size.x / 2.0 && at.y < EDGE + 0.8
    };
    let trial = Trial::new(size, |_| 9.0, water);
    let pieces = trial.after(12.0);
    let deep = pieces.len() as f32 * NATURE.piece.powi(3) / (floor.x * floor.z);
    let heights = heights(&pieces, 0.18);
    let mean = heights.iter().sum::<f32>() / heights.len() as f32;
    let (low, high) = heights.iter().fold((9f32, 0f32), |(low, high), h| (low.min(*h), high.max(*h)));
    let speed = (pieces.iter().map(|p| p.speed.length_squared()).sum::<f32>() / pieces.len() as f32).sqrt();
    println!("{deep:.3} m deep, surface {mean:.3} from {low:.3} to {high:.3}, moving at {speed:.3} m/s");
    // The uppermost pieces have too few neighbours to be held apart, so they sink in by up to half a cell.
    assert!(mean < deep && mean > deep - 0.5 * CELL, "{mean} instead of {deep}");
    assert!(high - low < 1.5 * NATURE.piece, "from {low} to {high}");
    assert!(speed < 0.06, "{speed} m/s");
}

#[test]
fn no_piece_passes_a_wall_or_is_lost() {
    let size = Vec3::new(2.7, 1.8, 1.44);
    // A round post in the way and a slab across the box with nothing under it.
    let post = |at: Vec3| (at.xz() - Vec2::new(1.7, 0.72)).length() - 0.2;
    let slab = |at: Vec3| (at.y - 0.45).abs() - 0.11;
    let water =
        |at: Vec3| at.cmpgt(Vec3::new(EDGE, 0.56, EDGE)).all() && at.z < size.z - EDGE && at.x < 0.9 && at.y < 1.5;
    let mut trial = Trial::new(size, |at| post(at).min(slab(at)), water);
    let started = trial.liquid.room();
    // Thrown about hard: up, to every side, and turning.
    for (pull, turning) in [
        (Vec3::new(0.0, -9.81, 0.0), Vec3::ZERO),
        (Vec3::new(25.0, -9.81, 8.0), Vec3::new(0.0, 2.0, 0.0)),
        (Vec3::new(-25.0, 20.0, -8.0), Vec3::new(1.0, 0.0, 2.0)),
        (Vec3::new(0.0, -40.0, 0.0), Vec3::ZERO),
    ] {
        trial.feels = Feels { pull, turning, pivot: size / 2.0, ..Default::default() };
        let pieces = trial.after(0.7);
        assert_eq!(pieces.len() as u32, started);
        for Piece { place, .. } in pieces {
            let edge = (place.min(trial.liquid.space.size() - place) - EDGE).min_element();
            assert!(edge > -0.005, "{place} is outside the box");
            assert!(post(place) > -0.02, "{place} is in the post");
            assert!(place.y > 0.55, "{place} is in the slab or below it");
        }
    }
}

/// `LIQUID_FILM=<folder> cargo test -p eng-bevy film_of_the_box -- --ignored` writes pictures to look at. `LIQUID_PIECE`
/// is the pieces' side in metres.
#[test]
#[ignore = "writes a film"]
fn film_of_the_box() {
    let out = std::env::var("LIQUID_FILM").expect("LIQUID_FILM says where to");
    let piece = std::env::var("LIQUID_PIECE").map_or(0.08, |piece| piece.parse().expect("metres"));
    let pieces = trial::film((&CARD.0, &CARD.1), out.as_ref(), (piece, 5.0, 24), (640, 360)).unwrap();
    println!("{} pieces, {} of them under the floor", pieces.len(), pieces.iter().filter(|p| p.place.y < 1.0).count());
}

/// Pieces that are born stay as many as they were, those that go too far are gone, and where a map says that there is
/// water, pieces come until it is as much, run as fast, and leave when it is dry again.
#[test]
fn pieces_follow_a_map_and_come_and_go() {
    use following::{Born, Following, Map, NO_FLOOR, Softly};
    let (device, queue) = &*CARD;
    let space = Space::around(Vec3::new(3.0, 1.8, 2.4), CELL);
    // The floor ends at 2 m.
    let floor = |at: Vec3| if at.x < 2.0 { at.y - 0.8 } else { Vec2::new(at.x - 2.0, (at.y - 0.8).max(0.0)).length() };
    let liquid = Liquid::with_room(device, space, NATURE, &[], 12_000, &space.walls(floor));
    liquid.feel(queue, Feels { pull: Vec3::NEG_Y * GRAVITY, ..Default::default() });
    assert!(liquid.read(device, queue).is_empty());
    let map = Map { count: [10, 10], side: 0.2, corner: Vec2::new(0.2, 0.2) };
    let inside = [Vec3::splat(3.0 * CELL), space.size() - 3.0 * CELL];
    let mut following = Following::new(device, &liquid, map, inside);
    let mut go = |pictures: u32, deep: f32, born: &[Born], softly: Softly| {
        for picture in 0..pictures {
            let told = |i: usize| {
                let (x, z) = (i % 10, i / 10);
                if x >= 9 {
                    Vec4::new(NO_FLOOR, 0.0, 0.0, 0.0)
                } else {
                    Vec4::new(0.8, if z < 5 { deep } else { 0.0 }, 0.0, 0.5)
                }
            };
            let told: Vec<Vec4> = (0..100).map(told).collect();
            following.tell(queue, &told, if picture == 0 { born } else { &[] }, 1.0 / 60.0, softly);
            let mut encoder = device.create_command_encoder(&Default::default());
            following.renew(&mut encoder, &liquid);
            liquid.move_on(&mut encoder, 8);
            queue.submit([encoder.finish()]);
            device.poll(PollType::wait_indefinitely()).unwrap();
        }
        liquid.read(device, queue)
    };
    let never = Softly { comes: 1e9, leaves: 1e9, speed: 1e9, air: 1e9 };
    let born: Vec<Born> = (0..500)
        .map(|i| Born {
            place: Vec3::new(
                1.0 + 0.05 * (i % 10) as f32,
                1.0 + 0.05 * (i / 100) as f32,
                1.0 + 0.05 * (i / 10 % 10) as f32,
            ),
            speed: Vec3::ZERO,
            air: 0.5,
        })
        .collect();
    let here = go(6, 0.0, &born, never);
    assert_eq!(here.len(), 500);
    assert!(here.iter().all(|piece| piece.air > 0.49 && piece.place.is_finite()));
    // Dry again at once.
    assert_eq!(go(2, 0.0, &[], Softly { leaves: 0.0, ..never }).len(), 0);
    // Half of the floor 30 cm deep: 0.54 m³.
    let fast = Softly { comes: 0.05, leaves: 0.1, speed: 0.05, air: 1.0 };
    let here = go(20, 0.3, &[], fast);
    let volume = here.len() as f32 * NATURE.piece.powi(3);
    let along = here.iter().map(|piece| piece.speed.z).sum::<f32>() / here.len() as f32;
    println!("{volume} m³ of 0.54 at {along} m/s");
    assert!((volume - 0.54).abs() < 0.08 && (0.3..0.8).contains(&along), "{volume} m³ at {along} m/s");
    // Off the edge of the floor, down and gone.
    let falls: Vec<Born> = born.iter().map(|b| Born { place: b.place + Vec3::X * 1.4, ..*b }).collect();
    let before = go(1, 0.0, &[], Softly { leaves: 0.0, ..never }).len();
    let over = |here: &[Piece]| here.iter().filter(|piece| piece.place.x > 2.1).count();
    let here = go(1, 0.0, &falls, never);
    assert!(here.len() == before + 500 && over(&here) >= 500);
    assert!(over(&go(45, 0.0, &[], never)) < 5);
}
