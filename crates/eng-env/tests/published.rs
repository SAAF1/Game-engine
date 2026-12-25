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

/// Friction speed over the sea: Garratt (1977), levelling off at 0.0025 as Donelan (2004) measured.
fn sea_friction(speed: f64) -> f64 {
    let (rise, room) = (0.067e-3 * speed, 1.75e-3f64);
    speed * (0.75e-3 + (rise.powi(-8) + room.powi(-8)).powf(-0.125)).sqrt()
}

/// Kaimal spectrum of gusts along the wind (0), across it (1) and up (2), as a share of their variance, per Hz.
/// IEC 61400-1.
fn kaimal_of(part: usize, n: f64, height: f64, speed: f64) -> f64 {
    let per_speed = [8.1, 2.7, 0.66][part] * 0.7 * height.min(60.0) / speed;
    4.0 * per_speed / (1.0 + 6.0 * n * per_speed).powf(5.0 / 3.0)
}

fn kaimal(n: f64, height: f64, speed: f64) -> f64 {
    kaimal_of(0, n, height, speed)
}

/// Strength of the gusts along, across and up: Panofsky and Dutton (1984) at the surface, Hanna (1982) above it.
fn strengths(star: f64, height: f64) -> [f64; 3] {
    let depth = 1e-4 * height / star;
    [2.39 * star * (-3.0 * depth).exp(), 1.92 * star * (-2.0 * depth).exp(), 1.25 * star * (-2.0 * depth).exp()]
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
    // Low over the sea the profile shows the drag: u* / 0.4 * ln(1 + z / z0), with z0 from u*.
    for (wind, drag) in [(6.0, 1.152e-3), (12.0, 1.553e-3), (20.0, 2.071e-3), (45.0, 2.497e-3)] {
        let star = sea_friction(wind);
        close(&format!("drag at {wind} m/s x 1000"), (star / wind).powi(2) * 1e3, drag * 1e3, 0.02);
        let (depth, roughness) = (star / 6e-4, 10.0 / ((0.4 * wind / star).exp() - 1.0));
        let shape = |z: f64| (1.0 + z / roughness).ln() + 5.75 * z / depth - 1.875 * (z / depth).powi(2);
        let expected = wind * shape(1.0) / shape(10.0);
        close(&format!("1 m up at sea in {wind} m/s"), speed(steady(wind, Surface::Sea), 1.0), expected, wind * 1e-3);
    }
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
    for (speed, surface, star) in [(10.0, GRASS, friction(10.0, 0.03)), (20.0, Surface::Sea, sea_friction(20.0))] {
        for height in [3.0, 10.0, 60.0, 600.0] {
            let mut square = [0.0; 3];
            let mut fourth = 0.0;
            const N: usize = 60_000;
            for seed in 0..60 {
                let environment = Environment::new(steady(speed, surface), seed).unwrap();
                for i in 0..N / 60 {
                    let moment = environment.at(i as f64 * 97.0);
                    let gust = moment.wind(above(0.0, height, 0.0), 0.0, 0.0) - moment.mean_wind(height);
                    // Heading +X: x is along the wind, z across it.
                    for (sum, v) in square.iter_mut().zip([gust.x, gust.z, gust.y]) {
                        *sum += v * v / N as f64;
                    }
                    fourth += gust.x.powi(4) / N as f64;
                }
            }
            let expected = strengths(star, height);
            let share = [0, 1, 2].map(|part| square[part].sqrt() / expected[part]);
            let tails = fourth / square[0].powi(2);
            println!("{speed} m/s, {height} m: along, across, up {share:.3?} of published, kurtosis {tails:.2}");
            // A little is lost in eddies too big or small to carry, most for up near the ground.
            let least = if height < 5.0 { [0.94, 0.92, 0.84] } else { [0.93, 0.93, 0.91] };
            for part in 0..3 {
                assert!((least[part]..0.995).contains(&share[part]), "part {part}: {share:?}");
            }
            // 3 for a bell curve, which real gusts are close to.
            assert!((tails - 3.0).abs() < 0.3, "{tails}");
        }
    }
}

/// Power along, across and up around each frequency, as a share of what is published for 10 m/s over grass.
/// Averaged over many records at one place.
fn spectrum(height: f64, frequencies: &[f64]) -> Vec<[f64; 3]> {
    // 16 samples a second: slower sampling would count gusts faster than half that rate as slow ones.
    const N: usize = 8192;
    const STEP: f64 = 0.0625;
    const RECORDS: usize = 150;
    // Two neighbours of each frequency, far enough apart for this length of record to tell them from it.
    let apart = 2.0 / (N as f64 * STEP);
    let near: Vec<f64> = frequencies.iter().flat_map(|n| [n - apart, *n, n + apart]).collect();
    let strengths = strengths(friction(10.0, 0.03), height);
    let expected: Vec<[f64; 3]> = near
        .iter()
        .map(|n| std::array::from_fn(|part| kaimal_of(part, *n, height, 10.0) * strengths[part].powi(2)))
        .collect();
    let window = |i: usize| (8.0f64 / 3.0).sqrt() * (PI * (i as f64 + 0.5) / N as f64).sin().powi(2);
    let wave = |n: &f64| {
        let turn = |i: usize| (TAU * n * STEP * i as f64).sin_cos();
        (0..N).map(|i| [turn(i).1 * window(i), turn(i).0 * window(i)]).collect()
    };
    let waves: Vec<Vec<[f64; 2]>> = near.iter().map(wave).collect();
    let mut power = vec![[0.0; 3]; frequencies.len()];
    for record in 0..RECORDS {
        let environment = Environment::new(steady(10.0, GRASS), record as u64).unwrap();
        let mean = environment.at(0.0).mean_wind(height).x;
        // Starts are spread out so that records cross from one pattern of gusts to the next.
        let start = record as f64 * 37.0;
        let values: Vec<[f64; 3]> = (0..N)
            .map(|i| environment.at(start + i as f64 * STEP).wind(above(0.0, height, 0.0), 0.0, 0.0))
            .map(|v| [v.x - mean, v.z, v.y])
            .collect();
        for (i, wave) in waves.iter().enumerate() {
            let mut sums = [[0.0; 2]; 3];
            for (v, w) in values.iter().zip(wave) {
                for part in 0..3 {
                    sums[part][0] += v[part] * w[0];
                    sums[part][1] += v[part] * w[1];
                }
            }
            for part in 0..3 {
                let square = sums[part][0].powi(2) + sums[part][1].powi(2);
                power[i / 3][part] += 2.0 * STEP * square / (expected[i][part] * (N * RECORDS * 3) as f64);
            }
        }
    }
    power
}

#[test]
fn gusts_follow_the_kaimal_spectrum() {
    let frequencies: Vec<f64> = (0..10).map(|i| 0.008 * 2f64.powf(i as f64 * 0.95)).collect();
    std::thread::scope(|scope| {
        for height in [3.0, 10.0, 60.0] {
            let frequencies = &frequencies;
            scope.spawn(move || {
                for (n, ratio) in frequencies.iter().zip(spectrum(height, frequencies)) {
                    println!("{height} m, {n:.3} Hz: along, across, up {ratio:.2?} times Kaimal");
                    // Gusts shorter than 5 m, above 2 Hz here, come out too strong.
                    let most = if *n < 2.0 { 1.18 } else { 1.3 };
                    assert!(ratio.iter().all(|r| (0.82..most).contains(r)), "{height} m, {n} Hz: {ratio:?}");
                }
            });
        }
    });
}

#[test]
fn small_eddies_lose_power_as_kolmogorov_says() {
    // Kolmogorov (1941): power falls as frequency^(-5/3), far above the frequency of the strongest gusts.
    // 60 m up those are at 0.007 Hz. The noise has a layer for every factor of 2.5 in
    // size, so its ripple averages out over 3 whole layers. Faster gusts, above 2 Hz, are known to be too strong.
    let frequencies: Vec<f64> = (0..10).map(|i| 0.1 * 2.5f64.powf(i as f64 / 3.0)).collect();
    let points: Vec<(f64, f64)> = frequencies
        .iter()
        .zip(spectrum(60.0, &frequencies))
        .map(|(n, p)| (n.ln(), (p[0] * kaimal(*n, 60.0, 10.0)).ln()))
        .collect();
    let middle = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>() / points.len() as f64;
    let (x, y) = (middle(|p| p.0), middle(|p| p.1));
    let slope = points.iter().map(|p| (p.0 - x) * (p.1 - y)).sum::<f64>()
        / points.iter().map(|p| (p.0 - x).powi(2)).sum::<f64>();
    close("slope", slope, -5.0 / 3.0, 0.07);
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
        close(&format!("{distance} m to the side"), beside, expected(distance), 0.04);
    }
    let up = likeness(speed, above(0.0, 25.0, 0.0), above(0.0, 35.0, 0.0), 0.0);
    close("10 m up", up, expected(10.0), 0.04);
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
    for (name, surface, star) in [("sea", Surface::Sea, sea_friction(20.0)), ("grass", GRASS, friction(20.0, 0.03))] {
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
    let coldest = [11_000.0, 50_000.0].map(|y| moment.weather(above(0.0, y, 0.0), 0.0).temperature_c);
    assert_eq!(coldest[0], coldest[1], "it stays as cold as at 11 km");
}
