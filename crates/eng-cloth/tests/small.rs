//! The smaller the flag, the lighter its points, and the harder it is to keep the threads at their length. The
//! expected answers only have flags of 2 and 3 m.

use eng_cloth::{Around, Net, Sheet};
use eng_core::DVec3;

/// A flag of 1 m for 45 s, starting 15 degrees out of the wind.
fn flies(speed: f64, rounds: usize) {
    let (across, down) = (1.0 / 18.0, 0.6 / 14.0);
    let (sin, cos) = 15f64.to_radians().sin_cos();
    let place = |a: usize, d: usize| {
        let x = a as f64 * across;
        DVec3::new(x * cos, -(d as f64) * down, x * sin)
    };
    let mut net = Net::new(&Sheet::canvas([19, 15], [1.0, 0.6]), place).unwrap();
    (0..15).for_each(|d| net.hold(d * 19, net.places()[d * 19]));
    let wind = |_| DVec3::X * speed;
    let (mut worst, mut ends) = (0.0f64, Vec::new());
    for step in 0..2700 {
        net.step(&Around { air: Some(&wind), rounds, ..Default::default() });
        let places = net.places();
        for i in 0..places.len() {
            if i % 19 < 18 {
                worst = worst.max(places[i].distance(places[i + 1]) / across - 1.0);
            }
            if i < 14 * 19 {
                worst = worst.max(places[i].distance(places[i + 19]) / down - 1.0);
            }
        }
        if step >= 300 {
            ends.push(places[7 * 19 + 18].z);
        }
    }
    assert!(worst < 0.06, "{speed} m/s, {rounds} rounds: a thread is stretched by {:.1} %", 100.0 * worst);

    let count = ends.len() as f64;
    let mean = ends.iter().sum::<f64>() / count;
    let wide = (ends.iter().map(|z| (z - mean) * (z - mean)).sum::<f64>() / count).sqrt();
    assert!(wide > 0.015, "{speed} m/s: it comes to rest, {wide} m wide");
    // Near the middle it counts for neither side.
    let sides: Vec<bool> = ends.iter().map(|z| z - mean).filter(|z| z.abs() > 0.3 * wide).map(|z| z > 0.0).collect();
    let turns = sides.windows(2).filter(|two| two[0] != two[1]).count();
    let beat = turns as f64 / 2.0 / 40.0 / speed;
    assert!((0.1..=1.0).contains(&beat), "{speed} m/s: beat x length / speed is {beat:.2}");
}

#[test]
fn a_small_flag_in_ordinary_wind_keeps_its_length_and_beats() {
    [3.0, 6.0, 10.0].into_iter().for_each(|speed| flies(speed, 8));
}

#[test]
fn a_small_flag_in_hardly_any_wind_and_in_a_storm_needs_16_rounds() {
    [1.0, 15.0, 25.0].into_iter().for_each(|speed| flies(speed, 16));
}
