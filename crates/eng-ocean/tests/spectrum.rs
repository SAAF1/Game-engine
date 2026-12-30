//! Checks the sea a wind makes against the published numbers, and that everyone gets the same one.

use eng_core::*;
use eng_ocean::*;
use std::f64::consts::TAU;

fn m2() -> SeaState {
    SeaState::from_ron(include_str!("../../../scenarios/m2.sea.ron")).unwrap()
}

fn wind() -> WindSea {
    WindSea { swell: Vec::new(), ..m2().wind.unwrap() }
}

fn ocean(wind: WindSea) -> GerstnerOcean {
    GerstnerOcean::new(SeaState { wind: Some(wind), ..Default::default() }).unwrap()
}

fn height(waves: &[Wave]) -> f64 {
    4.0 * waves.iter().map(|w| w.amplitude * w.amplitude / 2.0).sum::<f64>().sqrt()
}

/// JONSWAP measured heights separately: `0.0016 * sqrt(X) * U² / g`. Its spectrum, which everyone uses with
/// these constants, adds up to more than that. This pins by how much.
#[test]
fn wind_waves_are_a_little_higher_than_jonswaps_own_height_law() {
    for (speed, fetch) in [(8.0, 60e3), (12.0, 150e3), (15.0, 200e3), (20.0, 300e3)] {
        let wind = WindSea { wind_speed_10m: speed, fetch, sharpness: 0.5, ..wind() };
        let short: f64 = (0..4000).map(|i| wind.energy(2.4825 + (f64::from(i) + 0.5) * 0.01) * 0.01).sum();
        let height = (height(&wind.waves()).powi(2) + 16.0 * short).sqrt();
        let law = 0.0016 * (GRAVITY * fetch / (speed * speed)).sqrt() * speed * speed / GRAVITY;
        let squeeze = |w: &Wave| (w.wavenumber() * w.amplitude).powi(2) / 2.0;
        let sigmas = 1.0 / wind.waves().iter().map(squeeze).sum::<f64>().sqrt();
        println!("{speed} m/s over {fetch} m: {:.2} m, law {law:.2} m, folds at {sigmas:.1} sigma", height);
        assert!((1.15..1.4).contains(&(height / law)));
    }
}

/// The waves must hold the energy of the smooth spectrum, also in each part of it.
#[test]
fn waves_hold_the_energy_of_the_spectrum() {
    let wind = wind();
    let waves = wind.waves();
    let omega = |length: f64| (GRAVITY * TAU / length).sqrt();
    for (long, short) in [(300.0, 60.0), (60.0, 30.0), (30.0, 18.0), (18.0, 10.0)] {
        let (from, to) = (omega(long), omega(short));
        let step = (to - from) / 1e4;
        let expected: f64 = (0..10_000).map(|i| wind.energy(from + (f64::from(i) + 0.5) * step) * step).sum();
        let within = waves.iter().filter(|w| (short..long).contains(&w.wavelength));
        let got: f64 = within.map(|w| w.amplitude * w.amplitude / 2.0).sum();
        println!("{short} to {long} m: {got:.4} m², spectrum {expected:.4} m²");
        assert!((got / expected - 1.0).abs() < 0.12, "{short} to {long} m: {got} and {expected}");
    }
}

#[test]
fn waves_spread_around_the_wind_and_short_ones_more() {
    let wind = wind();
    // Mean direction and spread, weighted by energy.
    let lean = |waves: &mut dyn Iterator<Item = ([f64; 2], f64)>| {
        let heading = wind.heading_deg.to_radians();
        let (wx, wz) = (heading.sin(), -heading.cos());
        let (mut along, mut across, mut all) = (0.0, 0.0, 0.0);
        for ([x, z], energy) in waves {
            (along, across) = (along + energy * (x * wx + z * wz), across + energy * (wx * z - wz * x));
            all += energy;
        }
        (across.atan2(along).to_degrees(), along.hypot(across) / all)
    };
    let long = lean(&mut wind.waves().iter().map(|w| (w.direction(), w.amplitude.powi(2))));
    let k = TAU / 2.0;
    let short = lean(&mut (0..360).map(|i| {
        let (sin, cos) = f64::from(i).to_radians().sin_cos();
        ([cos, sin], wind.density([cos * k, sin * k]))
    }));
    println!("long waves lean {:.1} degrees with {:.2}, short {:.1} with {:.2}", long.0, long.1, short.0, short.1);
    assert!(long.0.abs() < 6.0 && short.0.abs() < 0.1);
    assert!(long.1 > 0.75 && short.1 < long.1);
}

/// Short waves come from the density over wave vectors. It must hold the same energy as the spectrum.
#[test]
fn density_and_spectrum_agree() {
    let wind = wind();
    let (from, to, step) = (1.0f64, 3.0f64, 0.01);
    let cells = (-300..300).flat_map(|i| (-300..300).map(move |j| (f64::from(i) + 0.5, f64::from(j) + 0.5)));
    let area: f64 = cells
        .map(|(i, j)| [i * step, j * step])
        .filter(|[x, z]| (from..to).contains(&x.hypot(*z)))
        .map(|k| wind.density(k) * step * step)
        .sum();
    let (from, to) = ((GRAVITY * from).sqrt(), (GRAVITY * to).sqrt());
    let step = (to - from) / 1e4;
    let line: f64 = (0..10_000).map(|i| wind.energy(from + (f64::from(i) + 0.5) * step) * step).sum();
    assert!((area / line - 1.0).abs() < 0.01, "{area} and {line}");
}

/// `rows` only moves energy between the longest waves and turns them towards the wind.
#[test]
fn rows_are_longer_and_as_high() {
    let measured = WindSea { wind_speed_10m: 20.0, fetch: 330e3, ..wind() };
    let rows = WindSea { rows: 1.0, ..measured.clone() };
    let sum = |sea: &WindSea| (0..20_000).map(|i| sea.energy(0.2 + (f64::from(i) + 0.5) * 5e-4) * 5e-4).sum::<f64>();
    assert!((sum(&rows) / sum(&measured) - 1.0).abs() < 1e-3, "{} and {}", sum(&rows), sum(&measured));
    assert!((height(&rows.waves()) / height(&measured.waves()) - 1.0).abs() < 0.02);
    let peak = measured.peak();
    println!("peak {:.2} times as high", rows.energy(peak) / measured.energy(peak));
    assert!(rows.energy(peak) > 1.3 * measured.energy(peak));
    // The short waves, which only pictures show, are the very same.
    for k in [1.0, 2.0, 5.0, 40.0] {
        assert_eq!(rows.density([k, 0.3 * k]), measured.density([k, 0.3 * k]));
    }
    // Crests are as long as the waves are narrow across the wind.
    let across = |sea: &WindSea| {
        let heading = sea.heading_deg.to_radians();
        let parts = sea.waves().into_iter().filter(|w| w.wavelength > 0.7 * TAU * GRAVITY / (peak * peak));
        let sums = parts.fold((0.0, 0.0), |(turned, all), w| {
            let [x, z] = w.direction();
            let energy = w.amplitude * w.amplitude;
            (turned + energy * (x * heading.cos() + z * heading.sin()).powi(2), all + energy)
        });
        (sums.0 / sums.1).sqrt()
    };
    println!("across the wind: {:.3} as measured, {:.3} in rows", across(&measured), across(&rows));
    assert!(across(&rows) < 0.6 * across(&measured));
}

/// A sea file that says nothing of rows is the same as before there were any, also when written again.
#[test]
fn no_rows_unless_asked_for() {
    assert_eq!(wind().rows, 0.0);
    assert!(!ron::to_string(&m2()).unwrap().contains("rows"));
}

#[test]
fn swell_has_the_height_and_period_asked_for() {
    let train = SwellTrain { height: 1.6, period: 9.5, heading_deg: 185.0 };
    let all = WindSea { swell: vec![train], ..wind() }.waves();
    let swell = &all[wind().waves().len()..];
    assert!((height(swell) - 1.6).abs() < 1e-9);
    let length = GRAVITY * 9.5 * 9.5 / TAU;
    let mean = swell.iter().map(|w| w.amplitude.powi(2) * w.wavelength).sum::<f64>()
        / swell.iter().map(|w| w.amplitude.powi(2)).sum::<f64>();
    assert!((mean / length - 1.0).abs() < 0.1, "{mean} m, not {length} m");
}

/// The quick sum must be the shared formula: written by hand, the same waves give the same water.
#[test]
fn the_wind_and_its_waves_written_by_hand_are_the_same_sea() {
    // Less sharp, because waves written by hand must be unable to fold even if all crests meet.
    let wind = WindSea { sharpness: 0.3, ..m2().wind.unwrap() };
    let by_hand = GerstnerOcean::new(SeaState { waves: wind.waves(), ..Default::default() }).unwrap();
    let made = ocean(wind).without_chop();
    let (mut worst, mut turned) = (0f64, 0f64);
    for i in 0..3000 {
        let (x, z, t) = (f64::from(i) * 37.7 - 5e4, f64::from(i % 83) * 1200.0 - 5e4, f64::from(i) * 3.1);
        let (a, b) = (by_hand.sample(x, z, t), made.sample(x, z, t));
        worst = worst.max((a.height - b.height).abs());
        turned = turned.max((a.normal - b.normal).length()).max((a.velocity - b.velocity).length());
    }
    println!("worst difference {worst:.1e} m, {turned:.1e} in normals and m/s");
    assert!(worst < 1e-8 && turned < 1e-3, "{worst}, {turned}");
}

/// Sampled values are the water particle that really is at (x, z), also between sharp crests.
#[test]
fn samples_lie_on_the_displaced_surface() {
    let sea = m2();
    let waves = sea.felt_waves();
    let ocean = GerstnerOcean::new(sea).unwrap().without_chop();
    let (mut worst, mut turned) = (0f64, 0f64);
    for i in 0..20_000 {
        let (x, z, t) = (f64::from(i % 200) * 3.1, f64::from(i / 200) * 2.7, f64::from(i % 11) * 60.0);
        let (mut p, mut dx, mut dz) = (DVec3::new(x, 0.0, z), DVec3::X, DVec3::Z);
        for w in &waves {
            let ([hx, hz], k) = (w.direction(), w.wavenumber());
            let (sin, cos) = (k * (hx * x + hz * z) - w.angular_frequency() * t + w.phase).sin_cos();
            p += DVec3::new(w.steepness * hx * cos, sin, w.steepness * hz * cos) * w.amplitude;
            let change = DVec3::new(-w.steepness * hx * sin, cos, -w.steepness * hz * sin) * w.amplitude * k;
            (dx, dz) = (dx + change * hx, dz + change * hz);
        }
        let normal = dz.cross(dx);
        assert!(normal.y > 0.0, "the sea folds at ({x}, {z})");
        let got = ocean.sample(p.x, p.z, t);
        worst = worst.max((got.height - p.y).abs());
        turned = turned.max((got.normal - normal.normalize()).length());
    }
    println!("worst error {worst:.1e} m, normals {turned:.1e}");
    assert!(worst < 1e-8 && turned < 1e-3, "{worst}, {turned}");
}

/// The exact bits. If this fails on one system only, ships would float on different waves there.
#[test]
fn every_machine_gets_the_same_sea() {
    let whole = GerstnerOcean::new(m2()).unwrap();
    for (ocean, expected) in [(whole.clone().without_chop(), 0x5632_04c6_46b0_36a2u64), (whole, 0xfb67_2253_a999_c819)]
    {
        let mut fingerprint = 0xcbf2_9ce4_8422_2325u64;
        for i in 0..500 {
            let i = f64::from(i);
            let s = ocean.sample(i * 211.0 - 5e4, i * -97.0, i * 7.7);
            for value in [s.height, s.normal.x, s.normal.y, s.normal.z, s.velocity.x, s.velocity.y, s.velocity.z] {
                fingerprint = (fingerprint ^ value.to_bits()).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        assert_eq!(fingerprint, expected, "{fingerprint:#x}");
    }
}

#[test]
fn any_time_in_any_order() {
    let (one, two) = (GerstnerOcean::new(m2()).unwrap(), GerstnerOcean::new(m2()).unwrap());
    let sample = |ocean: &GerstnerOcean, i: u32| ocean.sample(f64::from(i) * 3.0, 5.0, f64::from(i) * 9.0);
    let forwards: Vec<_> = (0..200).map(|i| sample(&one, i)).collect();
    let mut backwards: Vec<_> = (0..200).rev().map(|i| sample(&two, i)).collect();
    backwards.reverse();
    assert_eq!(forwards, backwards);
}

/// Compares the sea around one place with the sea everywhere else out to the horizon. A repeating sea
/// would match itself exactly somewhere.
#[test]
fn nothing_repeats_before_the_horizon() {
    let waves = m2().felt_waves();
    let whole: f64 = waves.iter().map(|w| w.amplitude * w.amplitude).sum();
    // How alike the sea is to itself after a shift, exactly, for a sum of waves. 1 is the same.
    let alike = |x: f64, z: f64| {
        waves.iter().fold(0.0, |sum, w| {
            let [dx, dz] = w.direction();
            sum + w.amplitude * w.amplitude * (w.wavenumber() * (dx * x + dz * z)).cos()
        }) / whole
    };
    let mut most = (0.0, 0.0, 0.0);
    for i in -500..500 {
        for j in 0..500 {
            let (x, z) = (f64::from(i) * 30.0, f64::from(j) * 30.0);
            if x.hypot(z) > 500.0 {
                let a = alike(x, z);
                if a > most.0 {
                    most = (a, x, z);
                }
            }
        }
    }
    println!("most alike after ({:.0}, {:.0}) m: {:.2}", most.1, most.2, most.0);
    assert!(most.0 < 0.75, "{most:?}");
}

/// A light wind, or one that has just left the coast, raises no wave long enough to move a ship. Only chop.
#[test]
fn a_wind_without_felt_waves_is_flat_water() {
    for (wind_speed_10m, fetch) in [(1.0, 1000.0), (5.0, 4000.0), (3.0, 7000.0)] {
        for sharpness in [0.0, 1.0] {
            let wind = WindSea { wind_speed_10m, fetch, sharpness, ..wind() };
            assert!(wind.waves().is_empty());
            let ocean = ocean(wind);
            assert!(ocean.sample(3.0, -4.0, 5.0).height.abs() < 0.3);
            assert_eq!(ocean.without_chop().sample(3.0, -4.0, 5.0), FlatWater::default().sample(3.0, -4.0, 5.0));
        }
    }
}

/// A misspelled name used to become a flat calm.
#[test]
fn a_sea_file_must_say_which_sea() {
    let wind = "wind_speed_10m: 12.0, heading_deg: 0.0, fetch: 1e5, seed: 1, sharpness: 1.0";
    for bad in [
        "()",
        "(wave: [])",
        "(waves: [], wnd: None)",
        &format!("(wnd: Some(({wind})))"),
        &format!("(wind: Some(({wind}, swel: [])))"),
    ] {
        assert!(SeaState::from_ron(bad).is_err(), "{bad}");
    }
    assert!(SeaState::from_ron("(waves: [])").is_ok());
    assert!(SeaState::from_ron(&format!("(wind: Some(({wind})))")).is_ok());
}

#[test]
fn impossible_winds_are_rejected_with_a_reason() {
    let good = wind();
    let swell = |height, period| vec![SwellTrain { height, period, heading_deg: 0.0 }];
    let cases = [
        (WindSea { wind_speed_10m: 0.0, ..good.clone() }, "speed"),
        (WindSea { wind_speed_10m: f64::NAN, ..good.clone() }, "finite"),
        (WindSea { fetch: 1e6, ..good.clone() }, "fetch"),
        (WindSea { fetch: 0.0, ..good.clone() }, "fetch"),
        (WindSea { sharpness: 1.5, ..good.clone() }, "sharpness"),
        (WindSea { rows: -0.1, ..good.clone() }, "rows"),
        (WindSea { heading_deg: 1e17, ..good.clone() }, "heading"),
        (WindSea { swell: swell(1.0, 0.0), ..good.clone() }, "period"),
        (WindSea { swell: swell(9.0, 8.0), ..good.clone() }, "height"),
        (WindSea { swell: [swell(1.0, 9.0), swell(1.0, 9.0), swell(1.0, 9.0)].concat(), ..good.clone() }, "2 swells"),
        (WindSea { wind_speed_10m: 40.0, fetch: 2.7e6, ..good.clone() }, "fold"),
    ];
    for (wind, reason) in cases {
        let sea = SeaState { wind: Some(wind.clone()), ..Default::default() };
        let error = GerstnerOcean::new(sea).unwrap_err().to_string();
        assert!(error.contains(reason), "{wind:?} gave: {error}");
    }
    let both = SeaState { waves: good.waves(), wind: Some(good) };
    assert!(both.validate().unwrap_err().to_string().contains("not both"));
}
