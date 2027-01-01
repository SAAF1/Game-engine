//! The builder's own tests, beside the expected answers: what goes wrong when things are fast, close or odd.

use eng_cloth::{Around, Net, Pole, Sheet};
use eng_core::{DT, DVec3};

fn inside(pole: &Pole, place: DVec3) -> bool {
    let along = pole.to - pole.from;
    let share = ((place - pole.from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    place.distance(pole.from + along * share) < pole.radius
}

/// Wind towards +z on a cloth that hangs in front of poles.
fn blown(size: [f64; 2], speed: f64, poles: &[Pole], seconds: f64, mut look: impl FnMut(&Net)) {
    let sheet = Sheet::canvas([19, 15], size);
    let place = |a: usize, d: usize| DVec3::new(a as f64 / 18.0 - 0.5, -(d as f64) / 14.0, 0.0);
    let mut net = Net::new(&sheet, |a, d| place(a, d) * DVec3::new(size[0], size[1], 0.0)).unwrap();
    let wind = |_| DVec3::Z * speed;
    for _ in 0..(seconds / DT) as usize {
        net.step(&Around { air: Some(&wind), poles, ..Default::default() });
        look(&net);
    }
}

#[test]
fn where_poles_cross_no_point_is_inside_either() {
    let mast = Pole { from: DVec3::new(0.0, -4.0, 0.5), to: DVec3::new(0.0, 2.0, 0.5), radius: 0.2 };
    let yard = Pole { from: DVec3::new(-3.0, -1.0, 0.4), to: DVec3::new(3.0, -1.0, 0.4), radius: 0.15 };
    let mut touched = [false; 2];
    blown([3.0, 2.0], 12.0, &[mast, yard], 2.0, |net| {
        for (pole, touched) in [mast, yard].iter().zip(&mut touched) {
            assert!(net.places().iter().all(|p| !inside(pole, *p)));
            *touched |= net.places().iter().any(|p| inside(&Pole { radius: pole.radius + 0.02, ..*pole }, *p));
        }
    });
    assert_eq!(touched, [true; 2]);
}

#[test]
fn in_a_storm_that_turns_and_tears_it_loose_nothing_explodes() {
    for weight in [0.05, 0.5] {
        let sheet = Sheet { weight, ..Sheet::canvas([19, 15], [3.0, 2.0]) };
        let mut net = Net::new(&sheet, |a, d| DVec3::new(a as f64 / 6.0, -(d as f64) / 7.0, 0.0)).unwrap();
        (0..15).for_each(|d| net.hold(d * 19, net.places()[d * 19]));
        for step in 0..1200 {
            // A tie lets go every second, and the wind jumps to another side every half second.
            if step % 60 == 59 {
                net.let_go(step / 60 * 19 % (15 * 19));
            }
            let (sin, cos) = ((step / 30) as f64 * 2.1).sin_cos();
            let wind = |_| DVec3::new(cos, 0.2 * sin, sin) * 40.0;
            let before = net.places().to_vec();
            net.step(&Around { air: Some(&wind), ..Default::default() });
            for (now, before) in net.places().iter().zip(before) {
                let speed = now.distance(before) / DT;
                assert!(speed < 120.0, "{weight} kg/m2, step {step}: {speed} m/s in a wind of 40");
            }
        }
    }
}

#[test]
fn a_cloth_crumpled_into_one_spot_comes_apart_again() {
    let sheet = Sheet::canvas([5, 5], [1.0, 1.0]);
    let mut net = Net::new(&sheet, |_, _| DVec3::ZERO).unwrap();
    net.hold(0, DVec3::ZERO);
    net.hold(4, DVec3::X);
    for _ in 0..600 {
        net.step(&Around::default());
    }
    let places = net.places();
    assert!(places.iter().all(|p| p.is_finite()));
    assert!(places[20].y < -0.9 && places[24].y < -0.9, "it hangs down: {} {}", places[20], places[24]);
}
