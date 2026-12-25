//! The field measured from outside against the published formulas it claims to follow.
//! The formulas are written out again here, on purpose, so that a slip in the crate can't hide.

use eng_core::DVec3;
use eng_env::*;
use std::f64::consts::{PI, TAU};

/// Steady weather without random changes, so that only gusts vary.
fn steady(speed: f64, surface: Surface) -> Climate {
    let mut climate = Climate::preset("breeze").unwrap();
    climate.surface = surface;
    climate.changes.amount = 0.0;
    climate.timeline[0].wind_speed_10m = speed;
    climate.timeline[0].wind_heading_deg = 90.0; // towards +X
    climate
}

const GRASS: Surface = Surface::Land { roughness_m: 0.03 };

fn above(x: f64, height: f64, z: f64) -> DVec3 {
    DVec3::new(x, height, z)
}

/// Friction speed over a surface of known roughness, from the logarithmic law.
fn friction(speed: f64, roughness: f64) -> f64 {
    0.4 * speed / (1.0 + 10.0 / roughness).ln()
}

/// Kaimal spectrum of the gusts along the wind (IEC 61400-1) as a share of their variance, per Hz.
fn kaimal(n: f64, height: f64, speed: f64) -> f64 {
    let per_speed = 8.1 * 0.7 * height.min(60.0) / speed;
    4.0 * per_speed / (1.0 + 6.0 * n * per_speed).powf(5.0 / 3.0)
}

/// Integral of `f` over frequency from 1 per 10 minutes, the limit between gusts and mean wind, to 10 Hz.
fn over_gusts(f: impl Fn(f64) -> f64) -> f64 {
    const STEPS: usize = 4000;
    let (low, high) = ((1.0f64 / 600.0).ln(), 10f64.ln());
    let step = (high - low) / STEPS as f64;
    (0..STEPS).map(|i| (low + (i as f64 + 0.5) * step).exp()).map(|n| f(n) * n * step).sum()
}

fn close(name: &str, value: f64, expected: f64, tolerance: f64) {
    println!("{name}: {value:.4}, published {expected:.4}");
    assert!((value - expected).abs() <= tolerance, "{name}: {value} is not {expected} +- {tolerance}");
}

#[test]
fn mean_wind_grows_with_height_as_measured() {
    let speed =
        |climate: Climate, height: f64| Environment::new(climate, 1).unwrap().at(0.0).mean_wind(height).length();
    // Deaves and Harris (1978) by hand for 20 m/s over grass: u* = 1.3759, layer 2293 m deep.
    let (star, depth) = (friction(20.0, 0.03), friction(20.0, 0.03) / 6e-4);
    let harris = |z: f64| {
        let a: f64 = z / depth;
        star / 0.4 * ((1.0 + z / 0.03).ln() + 5.75 * a - 1.875 * a.powi(2) - 1.333 * a.powi(3) + 0.25 * a.powi(4))
    };
    for height in [1.0, 10.0, 50.0, 200.0, 1000.0] {
        let expected = harris(height) * 20.0 / harris(10.0);
        close(&format!("{height} m over grass"), speed(steady(20.0, GRASS), height), expected, 0.01);
    }
    // IEC 61400-3 gives an exponent of 0.14 at sea, IEC 61400-1 gives 0.2 on land, up to about 100 m.
    let exponent = |climate: Climate| (speed(climate.clone(), 80.0) / speed(climate, 10.0)).ln() / 8f64.ln();
    let (sea, land) = (exponent(steady(20.0, Surface::Sea)), exponent(steady(20.0, GRASS)));
    println!("power law exponents: sea {sea:.3}, grass {land:.3}");
    assert!((0.08..0.16).contains(&sea) && (0.14..0.22).contains(&land) && sea < land);
    // No wind at the surface, none below it, and no jump to get there.
    assert_eq!(speed(steady(20.0, GRASS), 0.0), 0.0);
    assert_eq!(speed(steady(20.0, GRASS), -5.0), 0.0);
    assert!(speed(steady(20.0, GRASS), 1e-4) < 0.05);
}

#[test]
fn quoted_speed_is_the_mean_10_m_up() {
    for (speed, surface) in [(0.0, GRASS), (8.0, GRASS), (8.0, Surface::Sea), (26.0, Surface::Sea)] {
        let mut mean = DVec3::ZERO;
        const N: usize = 60_000;
        for seed in 0..60 {
            let environment = Environment::new(steady(speed, surface), seed).unwrap();
            assert!((environment.at(0.0).mean_wind(10.0).x - speed).abs() < 1e-9);
            for i in 0..N / 60 {
                // Far apart in time, so that each is a new gust.
                mean += environment.at(i as f64 * 97.0).wind(above(0.0, 10.0, 0.0), 0.0, 0.0) / N as f64;
            }
        }
        println!("asked for {speed} m/s, mean {mean}");
        assert!((mean - DVec3::X * speed).length() < 0.02 * speed + 1e-9, "{mean}");
    }
}

#[test]
fn gusts_are_as_strong_as_measured() {
    for (speed, surface, star) in [
        (10.0, GRASS, friction(10.0, 0.03)),
        // Garratt (1977): drag 0.00209 at 20 m/s.
        (20.0, Surface::Sea, 20.0 * 0.00209f64.sqrt()),
    ] {
        for height in [3.0, 10.0, 60.0] {
            let mut square = DVec3::ZERO;
            let mut fourth = 0.0;
            const N: usize = 60_000;
            for seed in 0..60 {
                let environment = Environment::new(steady(speed, surface), seed).unwrap();
                for i in 0..N / 60 {
                    let moment = environment.at(i as f64 * 97.0);
                    let gust = moment.wind(above(0.0, height, 0.0), 0.0, 0.0) - moment.mean_wind(height);
                    square += gust * gust / N as f64;
                    fourth += gust.x.powi(4) / N as f64;
                }
            }
            // Heading +X: x is along the wind, z across it.
            let fade = (-3.0 * 1e-4 * height / star).exp();
            let ratio = DVec3::new(square.x.sqrt(), square.z.sqrt(), square.y.sqrt()) / (star * fade);
            let tails = fourth / square.x.powi(2);
            println!("{speed} m/s, {height} m: along, across, up = {ratio:.2} u*, kurtosis {tails:.2}");
            // Panofsky and Dutton (1984): 2.39, 1.92, 1.25. A little is lost in eddies too big or small to carry.
            let share = ratio / DVec3::new(2.39, 1.92, 1.25);
            assert!(share.x > 0.90 && share.x < 1.02, "along: {share}");
            assert!(share.y > 0.88 && share.y < 1.02, "across: {share}");
            assert!(share.z > 0.75 && share.z < 1.02, "up: {share}");
            // 3 for a bell curve, which real gusts are close to.
            assert!((tails - 3.0).abs() < 0.3, "{tails}");
        }
    }
}

/// Power per Hz at each frequency, as a share of variance, averaged over many records at one place.
fn spectrum(speed: f64, height: f64, frequencies: &[f64]) -> Vec<f64> {
    const N: usize = 4096;
    const STEP: f64 = 0.125;
    const RECORDS: usize = 120;
    let mut power = vec![0.0; frequencies.len()];
    let mut variance = 0.0;
    for record in 0..RECORDS {
        let environment = Environment::new(steady(speed, GRASS), record as u64).unwrap();
        let mean = environment.at(0.0).mean_wind(height).x;
        // Starts are spread out so that records cross from one pattern of gusts to the next.
        let start = record as f64 * 37.0;
        let window = |i: usize| (8.0f64 / 3.0).sqrt() * (PI * (i as f64 + 0.5) / N as f64).sin().powi(2);
        let values: Vec<f64> = (0..N)
            .map(|i| environment.at(start + i as f64 * STEP).wind(above(0.0, height, 0.0), 0.0, 0.0).x - mean)
            .collect();
        variance += values.iter().map(|v| v * v).sum::<f64>() / (N * RECORDS) as f64;
        for (sum, n) in power.iter_mut().zip(frequencies) {
            // Average a few neighbours, which steadies the estimate.
            for shift in [-0.04, -0.02, 0.0, 0.02, 0.04] {
                let turn = TAU * n * (1.0 + shift) * STEP;
                let (mut re, mut im) = (0.0, 0.0);
                for (i, v) in values.iter().enumerate() {
                    let (sin, cos) = (turn * i as f64).sin_cos();
                    re += window(i) * v * cos;
                    im += window(i) * v * sin;
                }
                *sum += 2.0 * STEP * (re * re + im * im) / (N * RECORDS * 5) as f64;
            }
        }
    }
    power.iter().map(|p| p / variance).collect()
}

#[test]
fn gusts_follow_the_kaimal_spectrum() {
    let frequencies: Vec<f64> = (0..10).map(|i| 0.008 * 2f64.powf(i as f64 * 0.85)).collect();
    let measured = spectrum(10.0, 10.0, &frequencies);
    for (n, power) in frequencies.iter().zip(&measured) {
        let expected = kaimal(*n, 10.0, 10.0);
        println!("{n:.3} Hz: {power:.4}, Kaimal {expected:.4}, ratio {:.2}", power / expected);
        assert!((0.7..1.4).contains(&(power / expected)), "{n} Hz: {power} instead of {expected}");
    }
}

#[test]
fn small_eddies_lose_power_as_kolmogorov_says() {
    // Kolmogorov (1941): power falls as frequency^(-5/3), far above the frequency of the strongest gusts.
    // 60 m up those are at 0.007 Hz. From 0.1 to 2.7 Hz is three layers of the noise, so its ripple averages out.
    let frequencies: Vec<f64> = (0..10).map(|i| 0.1 * 27f64.powf(i as f64 / 9.0)).collect();
    let points: Vec<(f64, f64)> =
        frequencies.iter().zip(spectrum(10.0, 60.0, &frequencies)).map(|(n, p)| (n.ln(), p.ln())).collect();
    let middle = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>() / points.len() as f64;
    let (x, y) = (middle(|p| p.0), middle(|p| p.1));
    let slope = points.iter().map(|p| (p.0 - x) * (p.1 - y)).sum::<f64>()
        / points.iter().map(|p| (p.0 - x).powi(2)).sum::<f64>();
    close("slope", slope, -5.0 / 3.0, 0.1);
}

#[test]
fn large_things_feel_less_of_small_gusts() {
    // Vickery (1965): the share felt of a gust of length l is 1 / (1 + (2 size / l)^(4/3)).
    let strength = |size: f64| {
        let mut square = 0.0;
        for seed in 0..60 {
            let environment = Environment::new(steady(20.0, GRASS), seed).unwrap();
            for i in 0..500 {
                let moment = environment.at(i as f64 * 97.0);
                square += (moment.wind(above(0.0, 10.0, 0.0), 0.0, size).x - moment.mean_wind(10.0).x).powi(2);
            }
        }
        square.sqrt()
    };
    let whole = over_gusts(|n| kaimal(n, 10.0, 20.0));
    for size in [2.0, 10.0, 30.0] {
        let felt = |n: f64| (1.0 / (1.0 + (2.0 * n * size / 20.0).powf(4.0 / 3.0))).powi(2);
        let expected = (over_gusts(|n| kaimal(n, 10.0, 20.0) * felt(n)) / whole).sqrt();
        close(&format!("gusts felt by {size} m"), strength(size) / strength(0.0), expected, 0.05);
    }
}

/// How alike the gusts along the wind are at two places, from -1 to 1.
fn likeness(speed: f64, a: DVec3, b: DVec3, delay: f64) -> f64 {
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for seed in 0..100 {
        let environment = Environment::new(steady(speed, GRASS), seed).unwrap();
        for i in 0..300 {
            let time = i as f64 * 97.0;
            let gust = |p: DVec3, t: f64| {
                let moment = environment.at(t);
                moment.wind(p, 0.0, 0.0).x - moment.mean_wind(p.y).x
            };
            let (a, b) = (gust(a, time), gust(b, time + delay));
            ab += a * b;
            aa += a * a;
            bb += b * b;
        }
    }
    ab / (aa * bb).sqrt()
}

#[test]
fn gusts_lose_likeness_with_distance_as_measured() {
    let (height, speed) = (30.0, 10.0);
    // Coherence in IEC 61400-1, summed over the spectrum.
    let length = 8.1 * 0.7 * height;
    let expected = |distance: f64| {
        let alike =
            |n: f64| (-12.0 * ((n * distance / speed).powi(2) + (0.12 * distance / length).powi(2)).sqrt()).exp();
        over_gusts(|n| kaimal(n, height, speed) * alike(n)) / over_gusts(|n| kaimal(n, height, speed))
    };
    let here = above(0.0, height, 0.0);
    for distance in [3.0, 10.0, 30.0, 60.0] {
        let beside = likeness(speed, here, above(0.0, height, distance), 0.0);
        close(&format!("{distance} m to the side"), beside, expected(distance), 0.12);
    }
    let up = likeness(speed, above(0.0, 25.0, 0.0), above(0.0, 35.0, 0.0), 0.0);
    close("10 m up", up, expected(10.0), 0.12);
    assert!(likeness(speed, here, above(0.0, height, 5000.0), 0.0).abs() < 0.05);
}

#[test]
fn gusts_travel_with_the_wind() {
    // Taylor (1938): a gust reaches a place 50 m downwind at 10 m/s 5 s later, hardly changed.
    let (here, downwind) = (above(0.0, 10.0, 0.0), above(50.0, 10.0, 0.0));
    let on_time = likeness(10.0, here, downwind, 5.0);
    let others = [-5.0, 0.0, 2.5, 7.5].map(|delay| likeness(10.0, here, downwind, delay));
    println!("likeness 5 s later {on_time:.3}, at -5, 0, 2.5 and 7.5 s {others:.2?}");
    assert!(on_time > 0.97);
    assert!(others.iter().all(|o| *o < on_time - 0.2));
}

#[test]
fn the_strongest_3_s_gust_in_10_minutes_is_realistic() {
    for (name, surface, star) in
        [("sea", Surface::Sea, 20.0 * 0.00209f64.sqrt()), ("grass", GRASS, friction(20.0, 0.03))]
    {
        const RECORDS: usize = 100;
        const PER_GUST: usize = 12; // samples in 3 s
        let mut factor = 0.0;
        for seed in 0..RECORDS {
            let environment = Environment::new(steady(20.0, surface), seed as u64).unwrap();
            let start = seed as f64 * 71.0;
            let speeds: Vec<f64> = (0..2400)
                .map(|i| environment.at(start + i as f64 * 0.25).wind(above(0.0, 10.0, 0.0), 0.0, 0.0).x)
                .collect();
            let strongest =
                speeds.windows(PER_GUST).map(|w| w.iter().sum::<f64>() / PER_GUST as f64).fold(0.0, f64::max);
            factor += strongest / (speeds.iter().sum::<f64>() / 2400.0) / RECORDS as f64;
        }
        // Davenport (1964): the expected peak of a random signal with this spectrum, seen through a 3 s average.
        let seen = |n: f64| kaimal(n, 10.0, 20.0) * ((PI * n * 3.0).sin() / (PI * n * 3.0)).powi(2);
        let share = over_gusts(seen);
        let crossings = (over_gusts(|n| n * n * seen(n)) / share).sqrt() * 600.0;
        let peak = (2.0 * crossings.ln()).sqrt() + 0.5772 / (2.0 * crossings.ln()).sqrt();
        close(&format!("gust factor, {name}"), factor, 1.0 + peak * 2.39 * star / 20.0 * share.sqrt(), 0.05);
    }
}

#[test]
fn sight_and_drying_match_published_values() {
    let mut climate = steady(10.0, GRASS);
    climate.timeline[0] = Conditions {
        rain_mm_h: 25.0,
        cloud_cover: 1.0,
        clear_visibility_m: 300_000.0,
        temperature_c: 20.0,
        humidity: 0.5,
        ..climate.timeline[0]
    };
    let environment = Environment::new(climate, 1).unwrap();
    let moment = environment.at(0.0);
    let weather = moment.weather(above(0.0, 2.0, 0.0), 0.0);
    // ITU-R P.1814 gives 1.076 * 25^0.67 = 9.30 dB/km. Contrast falls to 2 % after 17.0 dB.
    close("sight in 25 mm/h, m", weather.visibility_m, 1816.0, 15.0);
    // 20 C: 17.54 mm of mercury at saturation (steam tables), so 8.77 at half humidity.
    let wind = moment.mean_wind(2.0).length();
    close("drying, mm/h", weather.drying_mm_h, 0.35 * (1.0 + 0.54 * wind) * 8.77 / 24.0, 0.01);
    let up = moment.weather(above(0.0, 1002.0, 0.0), 0.0);
    close("cooling over 1 km", weather.temperature_c - up.temperature_c, 6.5, 1e-9);
}
