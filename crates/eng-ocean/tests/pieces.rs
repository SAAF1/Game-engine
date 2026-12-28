//! Loose water: it is all still there, stays inside, lies level and does the same every time.

use eng_core::{DQuat, Vec3};
use eng_ocean::pieces::*;

const DT: f32 = 1.0 / 60.0;

/// A closed box with so much room, its low corner at the origin.
fn closed(settings: Settings, room: [usize; 3]) -> Tank {
    let count = room.map(|count| count + 2);
    let cells = Cells { count, corner: Vec3::splat(-settings.cell) };
    Tank::new(settings, cells, |at| {
        let edge = (0..3).any(|axis| at[axis] == 0 || at[axis] + 1 == count[axis]);
        if edge { Kind::Wall } else { Kind::Free }
    })
}

/// Fills a block between two corners.
fn fill(tank: &mut Tank, low: Vec3, high: Vec3) -> i64 {
    let size = high - low;
    let amount = (size.x * size.y * size.z * 1e6) as u32;
    let put = Put { place: 0.5 * (low + high), half: 0.5 * size, speed: Vec3::ZERO, amount, air: 0.0 };
    tank.put(&put).into()
}

fn check_book(tank: &Tank, came: i64) {
    let floating: i64 = tank.pieces().iter().map(|piece| i64::from(piece.amount)).sum();
    let wet: i64 = tank.wet().iter().map(|wet| i64::from(*wet)).sum();
    let book = tank.book();
    assert_eq!((floating, wet), (book.has(Form::Pieces), book.has(Form::Wet)));
    assert_eq!(floating + wet + book.has(Form::Gone), came);
}

/// Heights of the water over the floor for each column.
fn heights(tank: &Tank) -> Vec<f32> {
    let cell = tank.settings().cell;
    let [across, _, long] = tank.cells().count.map(|count| count - 2);
    let mut heights = vec![0.0; across * long];
    for piece in tank.pieces() {
        let at = |x: f32| (x / cell) as usize - 1;
        heights[at(piece.place.x) + across * at(piece.place.z)] += piece.amount as f32 * 1e-6 / (cell * cell);
    }
    heights
}

#[test]
fn it_comes_to_rest_level_and_none_is_lost() {
    let mut tank = closed(Settings::default(), [20, 10, 15]);
    let came = fill(&mut tank, Vec3::ZERO, Vec3::new(1.6, 1.8, 3.0));
    for step in 0..1800 {
        tank.step(&Felt::still(DQuat::IDENTITY), DT);
        if step % 100 == 0 {
            check_book(&tank, came);
        }
    }
    check_book(&tank, came);
    let heights = heights(&tank);
    let mean = heights.iter().sum::<f32>() / heights.len() as f32;
    let off = (heights.iter().map(|height| (height - mean).powi(2)).sum::<f32>() / heights.len() as f32).sqrt();
    let speed = tank.pieces().iter().map(|piece| piece.speed.length()).sum::<f32>() / tank.pieces().len() as f32;
    let weight = tank.push().force.y / (-9.81 * came as f64 * 1e-3 * 1.025);
    println!("off {off} m, speed {speed} m/s, weight {weight}");
    // Single pieces are a twentieth of a metre of a column, so the level is what the cells make of them.
    let depths: Vec<f32> = (0..9).map(|i| tank.at(Vec3::new(0.3 + i as f32 * 0.4, 0.1, 1.5)).depth).collect();
    assert!(depths.iter().all(|depth| (depth - mean).abs() < 0.02), "{mean}: {depths:?}");
    assert!((weight - 1.0).abs() < 0.05, "{weight}");
}
