//! What a height ground costs by size: time to build, memory, and a step with 100 crates and 10 people on it.

use eng_core::*;
use eng_physics::*;
use std::time::Instant;

fn main() {
    for (metres, spacing) in [(100.0, 1.0), (1000.0, 1.0), (1000.0, 0.5), (2000.0, 1.0), (3900.0, 1.0), (1000.0, 0.25)]
    {
        let hills = |x: f64, z: f64| 8.0 * (x / 40.0).sin() * (z / 55.0).cos() + 0.3 * (x / 1.7 + z / 2.3).sin();
        let ground = HeightGround::from_fn((metres / spacing) as u32 + 1, spacing as f32, hills);
        let points = ground.heights.len();
        let desc = |kind, layer, shape, position, mass| BodyDesc {
            kind,
            layer,
            shape,
            pose: Pose { position, ..Pose::IDENTITY },
            motion: Motion::default(),
            mass,
            center_of_mass: None,
            friction: 0.8,
            restitution: 0.0,
            continuous: false,
        };
        let height = |x, z| ground.height(x, z).unwrap();
        let place = |i: u32| (f64::from(i % 10) * 4.0 - 20.0, f64::from(i / 10) * 4.0 - 20.0);
        let positions: Vec<DVec3> = (0..110).map(place).map(|(x, z)| DVec3::new(x, height(x, z), z)).collect();
        let mut world = World::new();
        let shape = desc(BodyKind::Static, Layer::World, Shape::Ground(ground), DVec3::ZERO, 0.0);
        let (before, started) = (memory(), Instant::now());
        world.add_body(&shape).unwrap();
        let (build, after) = (started.elapsed().as_secs_f64() * 1e3, memory());
        for (i, p) in positions.iter().enumerate() {
            if i < 100 {
                let cube = Shape::Box { half: Vec3::splat(0.4) };
                world.add_body(&desc(BodyKind::Dynamic, Layer::Prop, cube, *p + DVec3::Y, 20.0)).unwrap();
            } else {
                let person = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: *p + DVec3::Y * 0.1 };
                let id = world.add_character(&person).unwrap();
                let walk = CharacterInput { walk: DVec3::new(0.3, 0.0, 1.0), ..Default::default() };
                world.set_character_input(id, walk).unwrap();
            }
        }
        let mut micros: Vec<f64> = (0..300)
            .map(|_| {
                let started = Instant::now();
                world.step().unwrap();
                started.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        micros.sort_by(f64::total_cmp);
        println!(
            "{metres} m at {spacing} m: {points} points, built in {build:.0} ms, {:.1} MB, step median {:.0} us",
            (after - before) / 1e6,
            micros[150]
        );
    }
}

/// Bytes this program holds. Linux only, 0 elsewhere.
fn memory() -> f64 {
    let pages = std::fs::read_to_string("/proc/self/statm").ok();
    pages.and_then(|s| s.split(' ').nth(1)?.parse::<f64>().ok()).unwrap_or(0.0) * 4096.0
}
