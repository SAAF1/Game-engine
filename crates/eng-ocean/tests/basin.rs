//! What makes loose water believable: none is lost, it keeps time, it stands level, and it goes where it is pushed.

use eng_core::{DQuat, DT, DVec3, GRAVITY, Motion};
use eng_ocean::basin::{Basin, Felt, Held, Opening, Outside, SOLID, Squares};

const SIZE: f32 = 0.2;

fn squares(across: usize, along: usize) -> Squares {
    let corner = [across, along].map(|count| -(count as f32) * SIZE / 2.0);
    Squares { count: [across, along], size: SIZE, corner }
}

fn fill(basin: &mut Basin, depth: impl Fn([f32; 2]) -> f64) {
    let squares = basin.squares();
    for z in 0..squares.count[1] {
        for x in 0..squares.count[0] {
            let volume = depth(squares.middle(x, z)) * f64::from(SIZE * SIZE);
            basin.add(squares.index(x, z), volume, [0.0; 2], 0.0);
        }
    }
}

fn shown(basin: &Basin, floor: &[f32]) -> Held {
    let mut held = Held::dry(basin.squares(), floor.to_vec(), 0.0);
    basin.show(&mut held, 1.0);
    held
}

/// Uneven, with a post, a raised frame and rounded ends.
fn rough(squares: Squares) -> Vec<f32> {
    let half = [0, 1].map(|k| squares.count[k] as f32 * SIZE / 2.0);
    let mut floor = Vec::new();
    for z in 0..squares.count[1] {
        for x in 0..squares.count[0] {
            let [across, along] = squares.middle(x, z);
            let end = along / half[1];
            let outside = across.abs() > half[0] * (1.0 - end.powi(4)).max(0.0);
            let post = across.abs() < 0.3 && (along + 2.0).abs() < 0.3;
            let frame = (across.abs() - 0.9).abs().min((along - 2.0).abs()) < 0.11 && (along - 2.0).abs() < 1.2;
            let bumps = 0.05 * (across * 3.1).sin() * (along * 2.3).cos();
            floor.push(if outside || post { SOLID } else { bumps + 0.4 * end * end + if frame { 0.25 } else { 0.0 } });
        }
    }
    floor
}

/// A holder thrown about as in a storm: how it is turned and how it moves.
fn tossed(t: f64) -> (DQuat, Motion) {
    let angles = |t: f64| (0.35 * (0.9 * t).sin(), 0.14 * (1.1 * t + 0.4).sin(), 0.08 * (0.23 * t).sin());
    let (roll, pitch, yaw) = angles(t);
    let rotation = turned(yaw, pitch, roll);
    let (later, h) = (angles(t + 1e-4), 1e-4);
    let next = turned(later.2, later.1, later.0);
    let angular = (next * rotation.inverse()).to_scaled_axis() / h;
    let linear = DVec3::new(1.3 * (0.9 * t).cos(), 2.2 * (1.1 * t).cos(), -5.0 + 1.5 * (0.7 * t).sin());
    (rotation, Motion { linear, angular })
}

fn turned(yaw: f64, pitch: f64, roll: f64) -> DQuat {
    DQuat::from_rotation_y(yaw) * DQuat::from_rotation_x(pitch) * DQuat::from_rotation_z(roll)
}

fn felt(t: f64) -> Felt {
    let ((_, before), (rotation, after)) = (tossed(t - DT), tossed(t));
    Felt::between(rotation, &before, &after, DT)
}

#[test]
fn what_came_in_less_what_went_out_is_what_is_there() {
    let squares = squares(35, 125);
    let floor = rough(squares);
    let mut basin = Basin::new(squares, &floor, Vec::new());
    basin.soaks = 2e-5;
    let mut fastest = 0.0_f32;
    for step in 0..(300.0 / DT) as usize {
        let t = step as f64 * DT;
        // A few cubic metres every ten seconds, at another place each time.
        if step % 600 < 60 {
            let z = 20 + (step / 600 * 37) % 80;
            for x in 3..9 {
                basin.add(squares.index(x, z + step % 7), 0.02, [3.0, -1.0], 0.8);
            }
        }
        basin.step(&felt(t), &[], DT);
        if step % 300 == 0 {
            let book = basin.book();
            let off = book.came - book.left - basin.volume();
            assert!(off.abs() < 1e-6 * book.came.max(1.0), "{off} m³ of {book:?} at {t} s");
            let held = shown(&basin, &floor);
            for (square, floor) in held.steps[1].iter().zip(&floor) {
                assert!(square.depth >= 0.0 && square.depth.is_finite(), "{square:?}");
                assert!(*floor < SOLID || square.depth == 0.0, "water in a wall");
                assert!((0.0..=1.0).contains(&square.foam), "{square:?}");
                if square.depth > 0.01 {
                    fastest = fastest.max(square.speed[0].hypot(square.speed[1]));
                }
            }
        }
    }
    assert!(basin.volume() > 10.0 && basin.book().soaked > 0.1, "{:?}", basin.book());
    assert!((1.0..12.0).contains(&fastest), "{fastest} m/s");
}

#[test]
fn it_sloshes_at_the_right_pace() {
    for (across, along, depth) in [(35, 4, 0.5), (4, 40, 0.8), (35, 4, 0.2), (4, 125, 0.6)] {
        let squares = squares(across, along);
        let floor = vec![0.0; squares.len()];
        let mut basin = Basin::new(squares, &floor, Vec::new());
        basin.drag = 0.0;
        let (way, count) = if across > along { (0, across) } else { (1, along) };
        let long = count as f64 * f64::from(SIZE);
        fill(&mut basin, |middle| depth * (1.0 + 0.04 * (std::f64::consts::PI * f64::from(middle[way]) / long).sin()));
        // To which end it leans. It changes sides twice in a swing.
        let more = |basin: &Basin| -> f64 {
            let held = shown(basin, &floor);
            let all = (0..squares.len()).map(|i| {
                let middle = squares.middle(i % across, i / across);
                f64::from(held.steps[1][i].depth) * f64::from(middle[way])
            });
            all.sum()
        };
        let (mut last, mut turns, mut t) = (more(&basin), Vec::new(), 0.0);
        while turns.len() < 5 {
            basin.step(&Felt::still(DQuat::IDENTITY), &[], DT);
            t += DT;
            let now = more(&basin);
            if now * last < 0.0 {
                turns.push(t - DT * now / (now - last));
            }
            last = now;
            assert!(t < 200.0, "{long} m, {depth} m deep stopped swinging after {turns:?}, {now}");
        }
        let swing = (turns[4] - turns[0]) / 2.0;
        let right = 2.0 * long / (GRAVITY * depth).sqrt();
        assert!(
            (swing / right - 1.0).abs() < 0.03,
            "{swing:.3} s instead of {right:.3} s over {long} m, {depth} m deep"
        );
    }
}

/// Where water behind a gate runs that opens at once. `ahead` is how deep it stands before the gate.
fn burst(ahead: f64, turned: bool, seconds: f64) -> Vec<(f64, f64)> {
    let count = 300;
    let squares = if turned { squares(3, count) } else { squares(count, 3) };
    let floor = vec![0.0; squares.len()];
    let mut basin = Basin::new(squares, &floor, Vec::new());
    // The known answers are for a smooth floor.
    basin.drag = 0.0;
    let way = usize::from(turned);
    fill(&mut basin, |middle| if middle[way] < 0.0 { 1.0 } else { ahead });
    for _ in 0..(seconds / DT).round() as usize {
        basin.step(&Felt::still(DQuat::IDENTITY), &[], DT);
    }
    let held = shown(&basin, &floor);
    let at = |i: usize| if turned { squares.index(1, i) } else { squares.index(i, 1) };
    let place = |i: usize| f64::from(if turned { squares.middle(1, i) } else { squares.middle(i, 1) }[way]);
    (0..count).map(|i| (place(i), f64::from(held.steps[1][at(i)].depth))).collect()
}

fn reaches(water: &[(f64, f64)], depth: f64) -> f64 {
    water.iter().rfind(|(_, d)| *d >= depth).map_or(f64::MIN, |(x, _)| *x)
}

#[test]
fn a_burst_dam_runs_as_fast_as_the_known_answer() {
    let c = GRAVITY.sqrt();
    for turned in [false, true] {
        // Onto a dry floor: Ritter 1892. Where it is `d` deep, it has come `2 c - 3 sqrt(g d)` in each second.
        let seconds = 3.0;
        let dry = burst(0.0, turned, seconds);
        for deep in [0.3, 0.1, 0.03] {
            let (got, right) = (reaches(&dry, deep) / seconds, 2.0 * c - 3.0 * (GRAVITY * deep).sqrt());
            assert!((got / right - 1.0).abs() < 0.1, "{got:.2} m/s instead of {right:.2} m/s at {deep} m");
        }
        // Onto water a tenth as deep: a front runs over it. Stoker 1957.
        let wet = burst(0.1, turned, seconds);
        let (speed, high) = front(1.0, 0.1);
        let got = reaches(&wet, (high + 0.1) / 2.0) / seconds;
        assert!((got / speed - 1.0).abs() < 0.05, "{got:.2} m/s instead of {speed:.2} m/s");
        let behind = wet.iter().find(|(x, _)| *x > 0.6 * speed * seconds).unwrap().1;
        assert!((behind / high - 1.0).abs() < 0.05, "{behind:.3} m instead of {high:.3} m");
    }
}

/// Speed and height of the front that runs from water `a` deep into water `b` deep.
fn front(a: f64, b: f64) -> (f64, f64) {
    let (mut low, mut high) = (b, a);
    for _ in 0..60 {
        let h = (low + high) / 2.0;
        let runs = (h - b) * (GRAVITY * (h + b) / (2.0 * h * b)).sqrt();
        if 2.0 * ((GRAVITY * a).sqrt() - (GRAVITY * h).sqrt()) > runs { low = h } else { high = h }
    }
    let h = low;
    let runs = 2.0 * ((GRAVITY * a).sqrt() - (GRAVITY * h).sqrt());
    (runs * h / (h - b), h)
}

#[test]
fn level_water_stays_still_at_any_lean() {
    let squares = squares(35, 60);
    let floor = rough(squares);
    for (roll, pitch) in [(0.0, 0.0), (0.3, 0.0), (-0.2, 0.15), (0.6, -0.3)] {
        let felt = Felt::still(turned(0.4, pitch, roll));
        // The surface that is level for whoever stands outside.
        let level = |[x, z]: [f32; 2], height: f64| {
            height + (felt.pull.x * f64::from(x) + felt.pull.z * f64::from(z)) / -felt.pull.y
        };
        let mut basin = Basin::new(squares, &floor, Vec::new());
        fill(&mut basin, |middle| {
            let [x, z] = [0, 1].map(|k| ((middle[k] - squares.corner[k]) / SIZE) as usize);
            (level(middle, 0.35) - f64::from(floor[squares.index(x, z)])).max(0.0)
        });
        let before = shown(&basin, &floor);
        for _ in 0..1200 {
            basin.step(&felt, &[], DT);
        }
        let after = shown(&basin, &floor);
        for (a, b) in before.steps[1].iter().zip(&after.steps[1]) {
            assert!((a.depth - b.depth).abs() < 1e-5, "{a:?} became {b:?}");
            assert!(b.depth < 0.001 || b.speed[0].hypot(b.speed[1]) < 1e-4, "{b:?} runs");
        }
    }
}

#[test]
fn poured_in_anywhere_it_comes_to_rest_level() {
    let squares = squares(35, 60);
    let floor = rough(squares);
    let mut basin = Basin::new(squares, &floor, Vec::new());
    basin.add(squares.index(8, 30), 12.0, [0.0; 2], 1.0);
    let felt = Felt::still(DQuat::from_rotation_z(0.1));
    for _ in 0..(180.0 / DT) as usize {
        basin.step(&felt, &[], DT);
    }
    let held = shown(&basin, &floor);
    let mut tops: Vec<f64> = Vec::new();
    for (i, square) in held.steps[1].iter().enumerate() {
        let [x, z] = squares.middle(i % 35, i / 35);
        // Not what a raised frame holds back.
        if square.depth > 0.03 && ((z - 2.0).abs() > 1.4 || x.abs() > 1.2) {
            tops.push(f64::from(floor[i] + square.depth) - f64::from(x) * felt.pull.x / -felt.pull.y);
        }
    }
    let (low, high) = tops.iter().fold((f64::MAX, f64::MIN), |(low, high), top| (low.min(*top), high.max(*top)));
    assert!(tops.len() > 100 && high - low < 0.01, "{} m uneven over {} squares", high - low, tops.len());
    assert!(held.steps[1].iter().all(|square| square.foam < 0.01), "the foam stays");
}

#[test]
fn stop_her_hard_and_it_runs_forward_climbs_and_comes_back() {
    let squares = squares(35, 100);
    let floor = vec![0.0; squares.len()];
    let mut basin = Basin::new(squares, &floor, Vec::new());
    fill(&mut basin, |_| 0.15);
    let front = |basin: &Basin| shown(basin, &floor).steps[1][squares.index(17, 0)].depth;
    let mut deepest = (0.0_f32, 0.0);
    let mut after = 0.0;
    for step in 0..1500 {
        let t = step as f64 * DT;
        // From 5 m/s to nothing within a second. Forward is -Z.
        let faster = if t < 1.0 { 5.0 } else { 0.0 };
        let motions = [0.0, faster * DT].map(|z| Motion { linear: DVec3::new(0.0, 0.0, z), angular: DVec3::ZERO });
        basin.step(&Felt::between(DQuat::IDENTITY, &motions[0], &motions[1], DT), &[], DT);
        if front(&basin) > deepest.0 {
            deepest = (front(&basin), t);
        }
        after = shown(&basin, &floor).steps[1][squares.index(17, 99)].depth.max(after);
    }
    assert!(deepest.0 > 0.7 && deepest.1 < 3.0, "{deepest:?}");
    assert!(after > 0.25, "{after} m at the back: it didn't come back");
}

#[test]
fn it_stops_at_what_is_too_high_and_goes_over_what_is_not() {
    let squares = squares(30, 5);
    let floor: Vec<f32> = (0..squares.len()).map(|i| if i % 30 == 15 { 0.25 } else { 0.0 }).collect();
    let beyond = |deep: f64| {
        let mut basin = Basin::new(squares, &floor, Vec::new());
        for x in 0..15 {
            for z in 0..5 {
                basin.add(squares.index(x, z), deep * 0.04, [0.0; 2], 0.0);
            }
        }
        for _ in 0..600 {
            basin.step(&Felt::still(DQuat::IDENTITY), &[], DT);
        }
        let held = shown(&basin, &floor);
        (0..5)
            .flat_map(|z| (16..30).map(move |x| (x, z)))
            .map(|(x, z)| held.steps[1][squares.index(x, z)].depth)
            .sum::<f32>()
    };
    assert_eq!(beyond(0.2), 0.0);
    assert!(beyond(0.5) > 5.0);
}

/// A tray whose whole right side is an edge, 0.5 m high.
fn tray(share: f32, sill: f32, lid: f32) -> (Vec<f32>, Basin) {
    let squares = squares(20, 5);
    let floor = vec![0.0; squares.len()];
    let edge = |z: usize| Opening { square: squares.index(19, z), out: [1, 0], sill, lid, share };
    let basin = Basin::new(squares, &floor, (0..5).map(edge).collect());
    (floor, basin)
}

#[test]
fn nothing_comes_through_a_wall() {
    let (_, mut basin) = tray(1.0, 0.5, f32::INFINITY);
    let still = Felt::still(DQuat::IDENTITY);
    // It beats against the wall as hard as it likes.
    for _ in 0..600 {
        basin.step(&still, &[Outside { level: 0.499, speed: [-8.0, 0.0], foam: 1.0 }; 5], DT);
    }
    assert!(basin.is_dry() && basin.book().came == 0.0);
}

#[test]
fn it_comes_in_over_the_edge_and_leaves_the_same_way() {
    let (floor, mut basin) = tray(1.0, 0.5, f32::INFINITY);
    let still = Felt::still(DQuat::IDENTITY);
    let high = Outside { level: 0.8, speed: [-1.0, 0.0], foam: 1.0 };
    basin.step(&still, &[high; 5], DT);
    // As over a weir a metre wide: 1.7 h^1.5, where h counts its speed too.
    let (flow, right): (f64, _) = (basin.flows().iter().sum(), 1.7 * (0.3 + 1.0 / 19.62_f64).powf(1.5));
    assert!((flow / right - 1.0).abs() < 0.05, "{flow} m³/s instead of {right}");
    for _ in 0..60 {
        basin.step(&still, &[high; 5], DT);
    }
    let came = basin.book().came;
    assert!((came - basin.volume()).abs() < 1e-9 && came > 0.1, "{came} m³");
    let foam = shown(&basin, &floor).steps[1].iter().map(|square| square.foam).fold(0.0, f32::max);
    assert!(foam > 0.5, "what comes in white is white");
    for _ in 0..3000 {
        basin.step(&still, &[Outside { speed: [0.0; 2], ..high }; 5], DT);
    }
    assert!((basin.volume() / (4.0 * 0.8) - 1.0).abs() < 0.05, "as high inside as outside: {}", basin.volume());
    for _ in 0..6000 {
        basin.step(&still, &[], DT);
    }
    assert!((basin.volume() / (4.0 * 0.5) - 1.0).abs() < 0.05, "down to the edge: {} m³", basin.volume());
    let book = basin.book();
    assert!((book.came - book.left - basin.volume()).abs() < 1e-9, "{book:?}");
}

#[test]
fn a_wall_with_openings_that_is_a_square_thick_keeps_nothing() {
    let run = |thick: usize| {
        let squares = squares(20 + thick, 5);
        let mut floor = vec![0.0; squares.len()];
        (0..5).for_each(|z| (20..20 + thick).for_each(|x| floor[squares.index(x, z)] = SOLID));
        let edge =
            |z: usize| Opening { square: squares.index(19, z), out: [1, 0], sill: 0.2, lid: f32::INFINITY, share: 1.0 };
        let mut basin = Basin::new(squares, &floor, (0..5).map(edge).collect());
        let mut all = Vec::new();
        for step in 0..900 {
            // First it comes in, then it runs out again.
            let level = if step < 200 { 0.6 } else { -1.0 };
            basin.step(&Felt::still(DQuat::IDENTITY), &[Outside { level, speed: [-1.0, 0.0], foam: 0.5 }; 5], DT);
            let book = basin.book();
            assert!((book.came - book.left - basin.volume()).abs() < 1e-9, "{book:?} {}", basin.volume());
            all.push(basin.volume());
        }
        let held = shown(&basin, &floor);
        assert!((0..squares.len()).all(|i| floor[i] < SOLID || held.steps[1][i].depth == 0.0));
        all
    };
    let (thin, thick) = (run(0), run(1));
    assert!(thin[199] > 1.0 && thin[899] < 0.8 * thin[199]);
    assert!(thin.iter().zip(&thick).all(|(a, b)| (a - b).abs() < 1e-3), "the same with a wall as with the rim");
}

/// Two that each took the whole push of the wall away made what stood there shoot out ever faster.
#[test]
fn holes_above_each_other_pull_no_harder_than_one() {
    let squares = squares(20, 5);
    let floor = vec![0.0; squares.len()];
    let holes = [(0.0, 0.2), (0.08, 0.6), (0.9, f32::INFINITY)];
    let at = |(sill, lid)| Opening { square: squares.index(19, 2), out: [1, 0], sill, lid, share: 1.0 };
    let mut basin = Basin::new(squares, &floor, holes.map(at).to_vec());
    for step in 0..(60.0 / DT) as usize {
        let t = step as f64 * DT;
        for z in 0..5 {
            basin.add(squares.index(2, z), 0.004, [0.0; 2], 0.0);
        }
        basin.step(&Felt::still(turned(0.0, 0.0, 0.1 * (1.5 * t).sin())), &[], DT);
        for square in shown(&basin, &floor).steps[1].iter().filter(|square| square.depth > 0.004) {
            let speed = square.speed[0].hypot(square.speed[1]);
            assert!(speed < 5.0, "{speed} m/s, {} m deep at {t} s", square.depth);
        }
    }
    assert!(basin.book().left > 10.0, "{:?}", basin.book());
}

#[test]
fn small_holes_drain_it_unless_the_water_outside_stands_as_high() {
    let still = Felt::still(DQuat::IDENTITY);
    let left = |level: f64| {
        let (_, mut basin) = tray(0.3, 0.0, 0.12);
        fill(&mut basin, |_| 0.3);
        for _ in 0..3600 {
            basin.step(&still, &[Outside { level, ..Outside::DRY }; 5], DT);
        }
        let book = basin.book();
        assert!((book.came - book.left - basin.volume()).abs() < 1e-9, "{book:?}");
        basin.volume() / 4.0
    };
    assert!(left(-1.0) < 0.05, "{}", left(-1.0));
    assert!((left(0.3) - 0.3).abs() < 0.01 && (left(0.5) - 0.5).abs() < 0.03, "{} {}", left(0.3), left(0.5));
}

#[test]
fn saved_and_loaded_it_goes_on_the_same() {
    let squares = squares(20, 40);
    let floor = rough(squares);
    let mut basin = Basin::new(squares, &floor, Vec::new());
    basin.add(squares.index(8, 12), 3.0, [1.0, 2.0], 0.5);
    for step in 0..200 {
        basin.step(&felt(step as f64 * DT), &[], DT);
    }
    let mut loaded: Basin = ron::from_str(&ron::to_string(&basin).unwrap()).unwrap();
    assert_eq!(loaded, basin);
    for step in 200..400 {
        basin.step(&felt(step as f64 * DT), &[], DT);
        loaded.step(&felt(step as f64 * DT), &[], DT);
    }
    assert_eq!(loaded, basin);
}

#[test]
#[ignore = "prints how long it takes"]
fn how_long_it_takes() {
    for much in [1.0, 5.0, 15.0, 30.0] {
        let squares = squares(35, 125);
        let floor = rough(squares);
        let mut basin = Basin::new(squares, &floor, Vec::new());
        basin.soaks = 2e-5;
        fill(&mut basin, |_| 0.1);
        let each = much / basin.volume() * 0.1;
        let mut basin = Basin::new(squares, &floor, Vec::new());
        basin.soaks = 2e-5;
        fill(&mut basin, |_| each);
        let mut times = Vec::new();
        for step in 0..1200 {
            let felt = felt(step as f64 * DT);
            let one = std::time::Instant::now();
            basin.step(&felt, &[], DT);
            times.push(one.elapsed().as_secs_f64() * 1e3);
        }
        let mean = times.iter().sum::<f64>() / 1200.0;
        times.sort_by(f64::total_cmp);
        println!("{much} m³: {mean:.3} ms a step, half below {:.3}, 1 in 100 above {:.3}", times[600], times[1188]);
    }
}
