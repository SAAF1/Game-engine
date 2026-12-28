//! What the field promises any game: pure, smooth, endless, and safe to ask anywhere.

use eng_core::DVec3;
use eng_env::*;

fn preset(name: &str, seed: u64) -> Environment {
    Environment::new(Climate::preset(name).unwrap(), seed).unwrap()
}

/// Scattered places and times, some of them long ago and far away.
fn questions() -> Vec<(DVec3, f64)> {
    (0..2000)
        .map(|i| {
            let i = f64::from(i);
            let place = DVec3::new((i * 73.13) % 9000.0 - 4500.0, (i * 0.37) % 120.0, (i * 191.7) % 7000.0 - 3500.0);
            (place, (i * 8171.3) % 400_000.0 - 200_000.0)
        })
        .collect()
}

fn answer(environment: &Environment, (place, time): (DVec3, f64)) -> [u64; 9] {
    let moment = environment.at(time);
    let (wind, weather) = (moment.wind(place, 0.0, 0.0), moment.weather(place, 0.0));
    let Weather { cloud_cover, rain_mm_h, drying_mm_h, visibility_m, temperature_c, humidity } = weather;
    [wind.x, wind.y, wind.z, cloud_cover, rain_mm_h, drying_mm_h, visibility_m, temperature_c, humidity]
        .map(f64::to_bits)
}

#[test]
fn answers_do_not_depend_on_order_or_thread() {
    let environment = preset("passing-front", 42);
    let forwards: Vec<_> = questions().into_iter().map(|q| answer(&environment, q)).collect();
    let mut backwards: Vec<_> = questions().into_iter().rev().map(|q| answer(&environment, q)).collect();
    backwards.reverse();
    assert!(forwards == backwards);
    let elsewhere = std::thread::spawn(|| {
        let again = preset("passing-front", 42);
        questions().into_iter().map(|q| answer(&again, q)).collect::<Vec<_>>()
    });
    assert!(forwards == elsewhere.join().unwrap());
    let other = preset("passing-front", 43);
    assert!(questions().into_iter().zip(&forwards).filter(|(q, a)| answer(&other, *q) == **a).count() == 0);
}

/// The same bits on every machine: CI runs this on Linux and macOS.
/// Changes only when a formula does, which also changes every saved game's weather.
#[test]
fn answers_are_the_same_on_every_machine() {
    let mut print = 0xcbf2_9ce4_8422_2325_u64;
    for (name, _) in PRESETS {
        let environment = preset(name, 7);
        for word in questions().into_iter().flat_map(|q| answer(&environment, q)) {
            print = (print ^ word).wrapping_mul(0x100_0000_01b3).rotate_left(23);
        }
    }
    assert_eq!(print, 0xe284_802a_890a_d601, "fingerprint is {print:#x}");
}

#[test]
fn wind_and_weather_never_jump() {
    // Halving the step must halve the largest change. A jump would keep its size however small the step.
    let environment = preset("passing-front", 5);
    let place = DVec3::new(120.0, 8.0, -40.0);
    let largest = |step: DVec3, seconds: f64, runs: &[f64]| {
        let (mut wind, mut weather) = (0.0f64, 0.0f64);
        for start in runs {
            for i in 0..4000 {
                let at = |i: f64| {
                    let moment = environment.at(start + seconds * i);
                    let place = place + step * i;
                    let w = moment.weather(place, 0.0);
                    let parts = [w.cloud_cover, w.rain_mm_h / 15.0, w.visibility_m / 4e4, w.temperature_c / 10.0];
                    (moment.wind(place, 0.0, 0.0), parts)
                };
                let ((v0, w0), (v1, w1)) = (at(f64::from(i)), at(f64::from(i + 1)));
                wind = wind.max((v1 - v0).length());
                weather = w0.iter().zip(w1).fold(weather, |most, (a, b)| most.max((b - a).abs()));
            }
        }
        (wind, weather)
    };
    // The starts cover the handover between gust patterns, the timeline's entries and the change of patches.
    let starts = [475.0, 1075.0, 6.0 * 3600.0 - 20.0, 2395.0, -125.0];
    for (name, step, seconds) in [
        ("time", DVec3::ZERO, 0.01),
        ("height", DVec3::Y * 0.002, 0.0),
        ("across", DVec3::Z * 0.02, 0.0),
        ("along", DVec3::X * 0.02, 0.0),
    ] {
        let (whole, half) = (largest(step, seconds, &starts), largest(step / 2.0, seconds / 2.0, &starts));
        println!("{name}: wind {whole:.6?} halves to {half:.6?}");
        assert!(half.0 < whole.0 * 0.6 && half.1 <= whole.1 * 0.6 + 1e-12, "{name} jumps");
    }
}

#[test]
fn a_step_in_a_storm_is_small_enough_for_physics() {
    let storm = preset("storm", 1);
    let most = |size: f64| {
        let wind = |i: i32| storm.at(f64::from(i) * eng_core::DT).wind(DVec3::Y * 10.0, 0.0, size);
        (0..60_000).map(|i| (wind(i + 1) - wind(i)).length()).fold(0.0, f64::max)
    };
    let (point, person, large) = (most(0.0), most(2.0), most(10.0));
    println!("largest change in a step: point {point:.2} m/s, 2 m {person:.2}, 10 m {large:.2}");
    assert!(person < 4.0 && large < 1.6 && large < person && person < point);
}

/// Fair weather with one steady wind towards `heading`.
fn steady(heading: f64, amount: f64) -> Climate {
    let mut climate = Climate::preset("breeze").unwrap();
    climate.timeline[0].wind_heading_deg = heading;
    climate.timeline[0].cloud_cover = 0.5;
    climate.changes.amount = amount;
    climate
}

#[test]
fn nothing_jumps_or_bends_where_patterns_change() {
    // Values and slopes just before and after each moment at which something starts, ends or hands over.
    let environment = preset("passing-front", 5);
    let place = DVec3::new(120.0, 8.0, -40.0);
    // Gust patterns every 600 s with a handover of 120 s, patches of 8 km every 2400 s, timeline entries by the hour.
    let moments = (1..40).flat_map(|k| [f64::from(k) * 600.0, f64::from(k) * 600.0 - 120.0, f64::from(k) * 2400.0]);
    for change in moments.chain([4.0, 6.0, 8.0, 12.0].map(|hour| hour * 3600.0)) {
        let wind = |t: f64| environment.at(t).wind(place, 0.0, 0.0).to_array();
        let weather = |t: f64| {
            let w = environment.at(t).weather(place, 0.0);
            [w.cloud_cover, w.rain_mm_h / 15.0, w.visibility_m / 4e4, w.temperature_c / 10.0]
        };
        fn compare<const N: usize>(f: impl Fn(f64) -> [f64; N], at: f64, step: f64, jump: f64, bend: f64) {
            const GAP: f64 = 1e-7;
            let [far_before, before, after, far_after] = [-step - GAP, -GAP, GAP, step + GAP].map(|d| f(at + d));
            for i in 0..N {
                let slopes = [(before[i] - far_before[i]) / step, (far_after[i] - after[i]) / step];
                assert!((after[i] - before[i]).abs() < jump, "part {i} jumps at {at} s");
                assert!((slopes[1] - slopes[0]).abs() < bend, "part {i} bends at {at} s: {slopes:?}");
            }
        }
        compare(wind, change, 1e-6, 1e-4, 0.03);
        compare(weather, change, 1e-2, 1e-8, 1e-5);
    }
}

#[test]
fn a_changing_size_never_jumps() {
    let environment = preset("storm", 5);
    let moment = environment.at(530.0);
    let wind = |i: i32| moment.wind(DVec3::new(3.0, 12.0, 4.0), 0.0, f64::from(i) * 0.01);
    let most = (0..100_000).map(|i| (wind(i + 1) - wind(i)).length()).fold(0.0, f64::max);
    println!("one more centimetre changes the wind by at most {most:.4} m/s");
    assert!(most < 0.05);
}

#[test]
fn gusts_and_patches_stay_as_strong_while_they_change_over() {
    let environment = Environment::new(steady(90.0, 1.0), 8).unwrap();
    let spread = |values: Vec<f64>| {
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
    };
    let place = DVec3::Y * 10.0;
    let gust = |into: f64| {
        let gust = |k: i32| {
            let moment = environment.at(f64::from(k) * 600.0 + into);
            (moment.wind(place, 0.0, 0.0) - moment.mean_wind(10.0)).y / moment.wind_speed_10m()
        };
        spread((0..20_000).map(gust).collect())
    };
    let cloud = |into: f64| {
        spread(
            (0..20_000)
                .map(|k| environment.at((f64::from(k) + into) * 2400.0).weather(place, 0.0).cloud_cover)
                .collect(),
        )
    };
    let (gusts, clouds) = (gust(540.0) / gust(200.0), cloud(0.5) / cloud(0.0));
    println!("halfway through a change: gusts {gusts:.3}, patches {clouds:.3} times as strong as before it");
    assert!((gusts - 1.0).abs() < 0.04 && (clouds - 1.0).abs() < 0.04);
}

#[test]
fn headings_point_where_we_say() {
    for (heading, way) in [(0.0, DVec3::NEG_Z), (90.0, DVec3::X), (180.0, DVec3::Z), (270.0, DVec3::NEG_X)] {
        let environment = Environment::new(steady(heading, 0.0), 1).unwrap();
        let moment = environment.at(0.0);
        assert!((moment.wind_direction() - way).length() < 1e-12, "{heading}");
        assert!((moment.mean_wind(10.0) - way * 8.0).length() < 1e-9, "{heading}");
    }
}

/// How alike the cloud cover is at places and times that differ by `offset` and `delay`, from -1 to 1.
fn cloud_likeness(offset: impl Fn(&Moment) -> DVec3, delay: f64) -> f64 {
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for seed in 0..600 {
        let environment = Environment::new(steady(90.0, 1.0), seed).unwrap();
        let offset = offset(&environment.at(0.0));
        let (now, later) = (environment.at(300.0), environment.at(300.0 + delay));
        for i in 0..60 {
            let place = DVec3::new(f64::from(i % 10) * 21_300.0, 2.0, f64::from(i / 10) * 23_700.0);
            let a = now.weather(place, 0.0).cloud_cover - 0.5;
            let b = later.weather(place + offset, 0.0).cloud_cover - 0.5;
            ab += a * b;
            aa += a * a;
            bb += b * b;
        }
    }
    ab / (aa * bb).sqrt()
}

#[test]
fn patches_show_no_grid() {
    for distance in [2000.0, 4000.0, 8000.0, 11_300.0] {
        let along = [DVec3::X, DVec3::Z].map(|way| cloud_likeness(|_| way * distance, 0.0));
        let slanting = [DVec3::new(1.0, 0.0, 1.0), DVec3::new(1.0, 0.0, -1.0)]
            .map(|way| cloud_likeness(|_| way.normalize() * distance, 0.0));
        println!("clouds {distance} m apart: along the axes {along:.3?}, at 45 degrees {slanting:.3?}");
        for a in along {
            assert!(slanting.iter().all(|s| (a - s).abs() < 0.03));
        }
    }
}

#[test]
fn edges_of_patches_run_every_way() {
    // A grid shows in which way the cloud cover changes fastest: along its axes more often than between them.
    // The mean of cos(4 * angle) is 0 when all directions are alike.
    let (mut lined_up, mut all) = (0.0, 0.0);
    for seed in 0..1500 {
        let environment = Environment::new(steady(90.0, 1.0), seed).unwrap();
        let moment = environment.at(0.0);
        for i in 0..60 {
            let place = DVec3::new(f64::from(i % 10) * 21_300.0, 2.0, f64::from(i / 10) * 23_700.0);
            let change = |way: DVec3| {
                moment.weather(place + way, 0.0).cloud_cover - moment.weather(place - way, 0.0).cloud_cover
            };
            let (x, z) = (change(DVec3::X), change(DVec3::Z));
            let steepness = x * x + z * z;
            // cos(4a) = 1 - 8 sin^2(a) cos^2(a)
            lined_up += steepness - 8.0 * x * x * z * z / steepness.max(1e-300);
            all += steepness;
        }
    }
    println!("edges line up with the axes by {:.4}", lined_up / all);
    assert!((lined_up / all).abs() < 0.02);
}

#[test]
fn patches_drift_downwind() {
    // Clouds go 1.5 times as fast as the wind 10 m up when their pattern began, here at 0 s.
    let drift = |m: &Moment| m.wind_direction() * m.wind_speed_10m() * 1.5 * 500.0;
    let downwind = cloud_likeness(drift, 500.0);
    let others = [
        cloud_likeness(|_| DVec3::ZERO, 500.0),
        cloud_likeness(|m| -drift(m), 500.0),
        cloud_likeness(|m| DVec3::Y.cross(drift(m)), 500.0),
    ];
    println!("clouds 500 s later: downwind {downwind:.3}, still, upwind and to the side {others:.3?}");
    assert!(downwind > 0.9 && others.iter().all(|o| *o < 0.6));
}

#[test]
fn nothing_repeats() {
    // One steady wind, so that only the gusts could repeat. A stretch of 60 s is compared with every other
    // moment of the next 6 hours, and a stretch of 400 m with every place within 100 km.
    let mut climate = Climate::preset("breeze").unwrap();
    climate.changes.amount = 0.0;
    let environment = Environment::new(climate, 3).unwrap();
    let in_time: Vec<f64> =
        (0..21_600).map(|i| environment.at(f64::from(i)).wind(DVec3::Y * 10.0, 0.0, 0.0).x - 8.0).collect();
    let moment = environment.at(0.0);
    let in_space: Vec<f64> =
        (0..25_000).map(|i| moment.wind(DVec3::new(3.0, 10.0, f64::from(i) * 4.0), 0.0, 0.0).x - 8.0).collect();
    for (name, values, length) in [("time", in_time, 60), ("space", in_space, 100)] {
        let first = &values[..length];
        let size: f64 = first.iter().map(|v| v * v).sum();
        // 0 would be an exact repeat, 2 is what two unrelated stretches give on average.
        let nearest = (length..values.len() - length)
            .map(|from| first.iter().zip(&values[from..]).map(|(a, b)| (a - b).powi(2)).sum::<f64>() / size)
            .fold(f64::MAX, f64::min);
        println!("{name}: the most similar stretch still differs by {nearest:.2}");
        assert!(nearest > 0.2, "{name} repeats");
    }
}

#[test]
fn every_answer_is_possible() {
    for (name, _) in PRESETS {
        let mut climate = Climate::preset(name).unwrap();
        climate.changes.amount = 1.0;
        climate.timeline[0].gustiness = 3.0;
        let environment = Environment::new(climate, 9).unwrap();
        for (place, time) in questions() {
            for place in [place, place * 1000.0, place * DVec3::new(1.0, 0.0, 1.0), -place] {
                let moment = environment.at(time);
                let (wind, w) = (moment.wind(place, 0.0, 0.0), moment.weather(place, 0.0));
                assert!(wind.is_finite() && wind.length() < 200.0, "{name}: {wind} at {place}, {time}");
                assert!(place.y > 0.0 || wind == DVec3::ZERO);
                assert!((0.0..=1.0).contains(&w.cloud_cover) && w.rain_mm_h >= 0.0 && w.drying_mm_h >= 0.0, "{w:?}");
                assert!(w.visibility_m > 0.0 && w.temperature_c.is_finite(), "{w:?}");
            }
        }
    }
}

#[test]
fn weather_changes_over_hours_and_from_place_to_place() {
    let environment = preset("passing-front", 4);
    let at = |hour: f64, x: f64| {
        let moment = environment.at(hour * 3600.0);
        (moment.wind_speed_10m(), moment.wind_direction(), moment.weather(DVec3::new(x, 2.0, 0.0), 0.0))
    };
    let (fair, front, after) = (at(0.0, 0.0), at(6.0, 0.0), at(12.0, 0.0));
    assert!(front.0 > 2.0 * fair.0 && front.0 > 1.5 * after.0);
    assert!(front.1.dot(after.1) < 0.6, "the wind should swing round");
    assert!(fair.2.rain_mm_h == 0.0 && front.2.rain_mm_h > 8.0 && after.2.rain_mm_h == 0.0);
    assert!(front.2.visibility_m < 5_000.0 && after.2.visibility_m > 30_000.0);
    assert!((at(6.0, 0.0).2.rain_mm_h - at(6.0, 30_000.0).2.rain_mm_h).abs() > 0.1);
}

#[test]
fn higher_ground_moves_the_wind_up_with_it() {
    let environment = preset("breeze", 1);
    let moment = environment.at(100.0);
    let place = DVec3::new(5.0, 6.0, 9.0);
    let difference = moment.wind(place, 0.0, 0.0) - moment.wind(place + DVec3::Y * 250.0, 250.0, 0.0);
    assert!(difference.length() < 1e-9);
}

#[test]
fn headings_turn_the_short_way() {
    let mut climate = Climate::preset("breeze").unwrap();
    let first = climate.timeline[0];
    climate.timeline = vec![
        Conditions { wind_heading_deg: 350.0, ..first },
        Conditions { hour: 1.0, wind_heading_deg: 10.0, ..first },
    ];
    assert_eq!(climate.conditions(0.5).wind_heading_deg, 360.0);
}

#[test]
fn bad_files_are_rejected_with_a_reason() {
    let good = PRESETS[1].1;
    for (from, to, reason) in [
        ("amount: 0.2", "amount: 1.5", "amount"),
        ("wind_speed_10m: 8.0", "wind_speed_10m: -1.0", "wind_speed_10m"),
        ("wind_speed_10m: 8.0", "wind_speed_10m: NaN", "wind_speed_10m"),
        ("wind_speed_10m", "wind_speed", "wind_speed"),
        ("rain_mm_h: 0.0", "rain_mm_h: 2.0", "cloud_cover"),
        ("humidity: 0.7", "humidity: 70", "humidity"),
        ("Sea", "Land(roughness_m: 0)", "roughness_m"),
    ] {
        assert!(good.contains(from), "{from}");
        let error = Climate::from_ron(&good.replace(from, to)).unwrap_err().to_string();
        assert!(error.contains(reason), "{to}: {error}");
    }
    let empty = "(surface: Sea, timeline: [])";
    assert!(Climate::from_ron(empty).unwrap_err().to_string().contains("at least one"));
    let mut backwards = Climate::preset("passing-front").unwrap();
    backwards.timeline.reverse();
    assert!(backwards.validate().unwrap_err().to_string().contains("quarter of an hour"));
    assert!(Climate::preset("hail").is_err());
    // Each value is allowed, but not all at once.
    let mut wild = Climate::preset("storm").unwrap();
    wild.surface = Surface::Land { roughness_m: 3.0 };
    wild.changes.amount = 1.0;
    wild.timeline[0].wind_speed_10m = 60.0;
    wild.timeline[0].gustiness = 3.0;
    assert!(wild.validate().unwrap_err().to_string().contains("gusts could reach"));
    let hurricane = Conditions { wind_speed_10m: 60.0, ..Climate::preset("storm").unwrap().timeline[0] };
    assert!(
        Climate { surface: Surface::Sea, changes: Changes::default(), timeline: vec![hurricane] }.validate().is_ok()
    );
}

#[test]
fn wind_has_an_answer_at_any_height() {
    let storm = preset("storm", 7);
    let moment = storm.at(100.0);
    for size in [0.0, 1.0] {
        let wind = |y: f64| moment.wind(DVec3::new(0.0, y, 0.0), 0.0, size);
        let far = wind(f64::INFINITY);
        assert!(far.is_finite() && far.distance(wind(1e12)) < 1e-3, "{far} {}", wind(1e12));
        assert_eq!(wind(f64::NEG_INFINITY), DVec3::ZERO);
    }
}

#[test]
fn wind_at_no_place_is_no_number() {
    let storm = preset("storm", 7);
    let moment = storm.at(100.0);
    for bad in [DVec3::Y * f64::NAN, DVec3::new(f64::INFINITY, 5.0, 0.0), DVec3::new(0.0, 5.0, f64::NEG_INFINITY)] {
        assert!(moment.wind(bad, 0.0, 1.0).is_nan(), "{bad}");
    }
    assert!(moment.wind(DVec3::new(1e300, 5.0, -1e300), 0.0, 1.0).is_finite());
}
