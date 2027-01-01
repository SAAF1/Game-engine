//! The expected answers for the net of cloth: step A3 of docs/specs/WIND-AND-CLOTH.md.
//! Written from the plan, without seeing the solver. The builder may not edit this file.

use eng_cloth::{Around, Net, Pole, Sheet};
use eng_core::{DT, DVec3, GRAVITY};

/// The plan's limits: rounds per step, largest error.
const LIMITS: [(usize, f64); 2] = [(8, 0.10), (16, 0.03)];
/// The plan's limit for the stretch of a thread.
const STRETCH: f64 = 0.06;
/// The plan's net for a sail.
const POINTS: [usize; 2] = [19, 15];
/// A ship's sail, metres.
const SAIL: [f64; 2] = [10.0, 8.0];
/// The ties of the strip tests are this part of the cloth's length apart.
const APART: f64 = 0.8;
/// What a wind of 10 m/s presses on a flat plate face on: 1.17 x half x 1.2 kg/m3 x 10 x 10.
const PRESSURE: f64 = 70.0;

// Helpers

fn net(sheet: &Sheet, place: impl Fn(usize, usize) -> DVec3) -> Net {
    let Ok(net) = Net::new(sheet, place) else { panic!("{sheet:?} should be a good cloth") };
    net
}

fn steps(seconds: f64) -> usize {
    (seconds / DT).round() as usize
}

fn number(sheet: &Sheet, across: usize, down: usize) -> usize {
    down * sheet.points[0] + across
}

/// Metres across and down of a point in the flat sheet.
fn flat(sheet: &Sheet, across: usize, down: usize) -> [f64; 2] {
    [
        sheet.size[0] * across as f64 / (sheet.points[0] - 1) as f64,
        sheet.size[1] * down as f64 / (sheet.points[1] - 1) as f64,
    ]
}

/// Ties points to where they are now.
fn hold_here(net: &mut Net, points: impl IntoIterator<Item = usize>) {
    for point in points {
        let place = net.places()[point];
        net.hold(point, place);
    }
}

/// How much longer the most stretched thread is than in the flat sheet: 0.06 is 6%.
fn stretch(sheet: &Sheet, places: &[DVec3]) -> f64 {
    let [wide, high] = sheet.points;
    let long = flat(sheet, 1, 1);
    let mut worst = -1.0;
    for down in 0..high {
        for across in 0..wide {
            let here = places[number(sheet, across, down)];
            assert!(here.is_finite(), "point {across}, {down} is at {here}");
            if across + 1 < wide {
                worst = f64::max(worst, here.distance(places[number(sheet, across + 1, down)]) / long[0] - 1.0);
            }
            if down + 1 < high {
                worst = f64::max(worst, here.distance(places[number(sheet, across, down + 1)]) / long[1] - 1.0);
            }
        }
    }
    worst
}

/// The x for which a rising `f` is `wanted`.
fn solve(f: impl Fn(f64) -> f64, wanted: f64, mut low: f64, mut high: f64) -> f64 {
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        (low, high) = if f(middle) < wanted { (middle, high) } else { (low, middle) };
    }
    0.5 * (low + high)
}

// The exact curves. Each gives the place (along the line between the ties, depth) of the thread's point that is
// `along` metres of cloth from the middle.

/// Arc of a circle. Half its angle is t and its radius r: cloth = 2 r t, ties = 2 r sin t.
fn arc(cloth: f64, ties: f64) -> impl Fn(f64) -> [f64; 2] {
    let t = solve(|t| -t.sin() / t, -ties / cloth, 1e-6, std::f64::consts::PI);
    let r = cloth / (2.0 * t);
    move |along| [r * (along / r).sin(), r * ((along / r).cos() - t.cos())]
}

/// Hanging chain y = a cosh(x / a). With u = ties / 2a: cloth = 2 a sinh u, ties = 2 a u.
fn chain(cloth: f64, ties: f64) -> impl Fn(f64) -> [f64; 2] {
    let u = solve(|u| u.sinh() / u, cloth / ties, 1e-6, 20.0);
    let a = ties / (2.0 * u);
    move |along| {
        let x = a * (along / a).asinh();
        [x, a * (u.cosh() - (x / a).cosh())]
    }
}

/// Holds a sail along two sides, nearer together than it is long, lets it come to rest and compares it with `exact`.
/// It starts as a sharp V, which has the right length but is neither curve. Across is +x and down is +z, so an even
/// pressure pushes to -y, the same way as the weight.
fn compare(around: Around, exact: impl Fn(f64) -> [f64; 2], limit: f64) {
    let sheet = Sheet::canvas(POINTS, SAIL);
    let rounds = around.rounds;
    let last = POINTS[0] - 1;
    let cloth = SAIL[0];
    let ties = APART * cloth;
    let fold = 0.5 * (cloth * cloth - ties * ties).sqrt();
    let mut net = net(&sheet, |across, down| {
        let [x, z] = flat(&sheet, across, down);
        let half = 1.0 - (2.0 * x / cloth - 1.0).abs();
        DVec3::new(APART * (x - 0.5 * cloth), -fold * half, z)
    });
    assert!(stretch(&sheet, net.places()).abs() < 1e-9, "the start is not stretched");
    hold_here(&mut net, (0..POINTS[1]).flat_map(|down| [number(&sheet, 0, down), number(&sheet, last, down)]));

    for _ in 0..steps(25.0) {
        net.step(&around);
    }
    // The mean of the last seconds, so that a last bit of swinging doesn't count.
    let count = steps(5.0);
    let mut mean = vec![DVec3::ZERO; net.places().len()];
    for _ in 0..count {
        net.step(&around);
        let longest = stretch(&sheet, net.places());
        assert!(longest < STRETCH, "{rounds} rounds: a thread is stretched by {:.1}%", 100.0 * longest);
        for (sum, place) in mean.iter_mut().zip(net.places()) {
            *sum += *place / count as f64;
        }
    }

    let [_, deep] = exact(0.0);
    for down in 0..POINTS[1] {
        let middle = -mean[number(&sheet, last / 2, down)].y;
        let error = middle / deep - 1.0;
        assert!(error.abs() < limit, "{rounds} rounds, row {down}: {middle:.3} m deep, not {deep:.3} m");
        // Not only the depth: every point is at its own place on the curve.
        for across in 0..=last {
            let [x, z] = flat(&sheet, across, down);
            let [along, depth] = exact(x - 0.5 * cloth);
            let off = mean[number(&sheet, across, down)].distance(DVec3::new(along, -depth, z));
            assert!(off < limit * deep, "{rounds} rounds: point {across}, {down} is {off:.3} m off the curve");
        }
    }
}

fn still(_: DVec3) -> DVec3 {
    DVec3::ZERO
}

// The curves

/// Guards this file itself: the exact curves have the right length, ties and depth.
#[test]
fn the_exact_curves_are_right() {
    // Half circle: ties 2, cloth pi, depth 1.
    let half = arc(std::f64::consts::PI, 2.0);
    assert!((half(0.0)[1] - 1.0).abs() < 1e-9);
    // Chain with a = 1 and ties at x = -1 and 1: cloth 2 sinh 1, depth cosh 1 - 1.
    let one = chain(2.0 * 1f64.sinh(), 2.0);
    assert!((one(0.0)[1] - (1f64.cosh() - 1.0)).abs() < 1e-9);

    fn check(curve: impl Fn(f64) -> [f64; 2], deep: f64) {
        for (end, sign) in [(curve(-5.0), -1.0), (curve(5.0), 1.0)] {
            assert!((end[0] - sign * 4.0).abs() < 1e-9 && end[1].abs() < 1e-9, "{end:?}");
        }
        let at = |i: usize| curve(i as f64 / 1000.0 - 5.0);
        let long: f64 = (0..10_000).map(|i| (at(i + 1)[0] - at(i)[0]).hypot(at(i + 1)[1] - at(i)[1])).sum();
        assert!((long - 10.0).abs() < 1e-5, "{long}");
        assert!((curve(0.0)[1] - deep).abs() < 1e-3, "{}", curve(0.0)[1]);
    }
    // 10 m of cloth, ties 8 m apart, worked out by hand: t = 1.1311 and u = 1.1827.
    check(arc(10.0, 8.0), 2.539);
    check(chain(10.0, 8.0), 2.654);
}

#[test]
fn even_pressure_makes_an_arc_of_a_circle() {
    for (rounds, limit) in LIMITS {
        let around =
            Around { gravity: DVec3::ZERO, pressure: PRESSURE, air: Some(&still), rounds, ..Default::default() };
        compare(around, arc(SAIL[0], APART * SAIL[0]), limit);
    }
}

#[test]
fn own_weight_makes_a_hanging_chain() {
    for (rounds, limit) in LIMITS {
        let around = Around { air: Some(&still), rounds, ..Default::default() };
        compare(around, chain(SAIL[0], APART * SAIL[0]), limit);
    }
}

// Wind

/// A flag on a pole at x = 0, in a wind along +x. It starts flat but 15 degrees out of the wind.
fn flag(sheet: &Sheet) -> Net {
    let (sin, cos) = 15f64.to_radians().sin_cos();
    let mut net = net(sheet, |across, down| {
        let [x, y] = flat(sheet, across, down);
        DVec3::new(x * cos, -y, x * sin)
    });
    hold_here(&mut net, (0..sheet.points[1]).map(|down| number(sheet, 0, down)));
    net
}

#[test]
fn a_flag_in_strong_wind_hardly_stretches() {
    let sheet = Sheet::canvas(POINTS, [3.0, 2.0]);
    let wind = |_| DVec3::new(10.0, 0.0, 0.0);
    let around = Around { air: Some(&wind), ..Default::default() };
    let mut net = flag(&sheet);
    for step in 0..steps(10.0) {
        net.step(&around);
        let longest = stretch(&sheet, net.places());
        assert!(longest < STRETCH, "step {step}: a thread is stretched by {:.1}%", 100.0 * longest);
    }
}

/// A square sail: its head along a yard, its two lower corners tied. They are 7.2 m below the yard and the sail is
/// 8 m high, so the wind can fill it.
#[test]
fn a_sail_in_strong_wind_hardly_stretches() {
    let sheet = Sheet::canvas(POINTS, SAIL);
    let wind = |_| DVec3::new(0.0, 0.0, 10.0);
    let around = Around { air: Some(&wind), ..Default::default() };
    let mut net = net(&sheet, |across, down| {
        let [x, y] = flat(&sheet, across, down);
        DVec3::new(x, -0.9 * y, 0.0)
    });
    let [last, foot] = [POINTS[0] - 1, POINTS[1] - 1];
    hold_here(&mut net, (0..=last).chain([number(&sheet, 0, foot), number(&sheet, last, foot)]));
    for step in 0..steps(10.0) {
        net.step(&around);
        let longest = stretch(&sheet, net.places());
        assert!(longest < STRETCH, "step {step}: a thread is stretched by {:.1}%", 100.0 * longest);
    }
    let belly = net.places()[number(&sheet, last / 2, foot / 2)].z;
    assert!(belly > 0.5, "the wind fills the sail: its middle is {belly:.2} m downwind");
}

/// Full cycles per second: how often it goes from clearly on one side of its mean to clearly on the other, by two.
/// Also half the width of the beat, as 1.4 x the root of the mean square.
fn beat(sideways: &[f64]) -> (f64, f64) {
    let count = sideways.len() as f64;
    let mean = sideways.iter().sum::<f64>() / count;
    let rms = (sideways.iter().map(|z| (z - mean).powi(2)).sum::<f64>() / count).sqrt();
    let band = 0.3 * rms;
    let mut side = 0.0;
    let mut turns = 0;
    for z in sideways.iter().map(|z| z - mean).filter(|z| z.abs() > band) {
        if side * z < 0.0 {
            turns += 1;
        }
        side = z;
    }
    (0.5 * f64::from(turns) / (count * DT), std::f64::consts::SQRT_2 * rms)
}

#[test]
fn the_beat_is_counted_right() {
    let turn = 2.0 * std::f64::consts::TAU * DT;
    let wave: Vec<f64> = (0..steps(20.0)).map(|i| 3.0 + 0.5 * (i as f64 * turn).sin()).collect();
    let (often, wide) = beat(&wave);
    assert!((often - 2.0).abs() < 0.06 && (wide - 0.5).abs() < 0.01, "{often} {wide}");
}

fn flag_beats(size: [f64; 2], speed: f64) {
    let sheet = Sheet::canvas(POINTS, size);
    let wind = |_| DVec3::new(speed, 0.0, 0.0);
    let around = Around { air: Some(&wind), ..Default::default() };
    let mut net = flag(&sheet);
    for _ in 0..steps(5.0) {
        net.step(&around);
    }
    let end = number(&sheet, POINTS[0] - 1, POINTS[1] / 2);
    let sideways: Vec<f64> = (0..steps(20.0))
        .map(|_| {
            net.step(&around);
            net.places()[end].z
        })
        .collect();
    let [length, _] = size;
    // It goes on: the last quarter still beats.
    for part in [&sideways[..], &sideways[steps(15.0)..]] {
        let (often, wide) = beat(part);
        let taneda = often * length / speed;
        assert!(wide > 0.02 * length, "{length} m flag at {speed} m/s comes to rest: it beats {wide:.4} m wide");
        assert!((0.1..=1.0).contains(&taneda), "{length} m flag at {speed} m/s: {often:.2} beats/s is {taneda:.2}");
    }
}

#[test]
fn a_flag_beats_in_a_breeze() {
    flag_beats([2.0, 1.3], 6.0);
}

#[test]
fn a_flag_beats_in_a_strong_wind() {
    flag_beats([2.0, 1.3], 12.0);
}

#[test]
fn a_big_flag_beats() {
    flag_beats([3.0, 2.0], 9.0);
}

/// Rule 2: what counts is the air as the cloth feels it. Wind takes a loose cloth along, never faster than itself.
#[test]
fn a_loose_cloth_goes_with_the_wind_and_not_faster() {
    let sheet = Sheet::canvas([9, 9], [2.0, 2.0]);
    let speed = 10.0;
    let wind = |_| DVec3::new(0.0, 0.0, speed);
    let around = Around { gravity: DVec3::ZERO, air: Some(&wind), ..Default::default() };
    let mut net = net(&sheet, |across, down| {
        let [x, y] = flat(&sheet, across, down);
        DVec3::new(x, -y, 0.0)
    });
    let mut before = middle(&net);
    let mut now = 0.0;
    for _ in 0..steps(5.0) {
        net.step(&around);
        let here = middle(&net);
        now = (here.z - before.z) / DT;
        assert!(now < speed * 1.001, "{now} m/s in a wind of {speed} m/s");
        before = here;
    }
    assert!(now > 0.5 * speed, "only {now} m/s after 5 s");
}

fn middle(net: &Net) -> DVec3 {
    net.places().iter().sum::<DVec3>() / net.places().len() as f64
}

// Poles

/// How far a place is outside a round pole with round ends. Less than 0 is inside.
fn gap(pole: &Pole, place: DVec3) -> f64 {
    let along = pole.to - pole.from;
    let part = ((place - pole.from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    place.distance(pole.from + part * along) - pole.radius
}

/// No point is inside, but for rounding. Gives whether any lies on the pole, which is within 1 mm of it.
fn outside(pole: &Pole, net: &Net, step: usize) -> bool {
    let mut touches = false;
    for (point, place) in net.places().iter().enumerate() {
        let gap = gap(pole, *place);
        assert!(gap > -1e-6, "step {step}: point {point} is {:.4} m inside the pole", -gap);
        touches |= gap < 1e-3;
    }
    touches
}

#[test]
fn a_cloth_blown_against_a_pole_stays_outside() {
    let sheet = Sheet::canvas(POINTS, [3.0, 2.4]);
    // A mast close behind a slack cloth that is held along both sides.
    let pole = Pole { from: DVec3::new(0.0, -4.0, 0.4), to: DVec3::new(0.0, 2.0, 0.4), radius: 0.25 };
    let poles = [pole];
    let wind = |_| DVec3::new(0.0, 0.0, 10.0);
    let around = Around { air: Some(&wind), poles: &poles, ..Default::default() };
    let mut net = net(&sheet, |across, down| {
        let [x, y] = flat(&sheet, across, down);
        DVec3::new(0.85 * (x - 1.5), -y, 0.0)
    });
    let last = POINTS[0] - 1;
    hold_here(&mut net, (0..POINTS[1]).flat_map(|down| [number(&sheet, 0, down), number(&sheet, last, down)]));
    let mut touched = 0;
    for step in 0..steps(8.0) {
        net.step(&around);
        touched += usize::from(outside(&pole, &net, step));
    }
    assert!(touched > steps(4.0), "the wind presses the cloth on the mast: it touches in {touched} steps");
}

#[test]
fn a_cloth_falling_on_a_pole_stays_outside() {
    let sheet = Sheet::canvas(POINTS, [3.0, 2.0]);
    let pole = Pole { from: DVec3::new(0.0, 0.0, -2.0), to: DVec3::new(0.0, 0.0, 2.0), radius: 0.25 };
    let poles = [pole];
    for air in [None, Some(&still as &dyn Fn(DVec3) -> DVec3)] {
        let around = Around { air, poles: &poles, ..Default::default() };
        let mut net = net(&sheet, |across, down| {
            let [x, z] = flat(&sheet, across, down);
            DVec3::new(x - 1.5, 1.0, z - 1.0)
        });
        let mut first = None;
        for step in 0..steps(4.0) {
            net.step(&around);
            if outside(&pole, &net, step) && first.is_none() {
                first = Some(step);
            }
            // Half a second after it lands it lies over the pole: the middle on top, both ends below.
            if first == Some(step.wrapping_sub(steps(0.5))) {
                let row = |across| net.places()[number(&sheet, across, POINTS[1] / 2)].y;
                let [left, top, right] = [row(0), row(POINTS[0] / 2), row(POINTS[0] - 1)];
                assert!(top > 0.2 && left < 0.0 && right < 0.0, "left {left}, middle {top}, right {right}");
            }
        }
        assert!(first.is_some(), "it never lands on the pole");
    }
}

/// One corner is carried over the end of a level pole. The cloth hangs from it, runs into the pole and is pulled over.
#[test]
fn a_cloth_dragged_over_a_pole_stays_outside() {
    let sheet = Sheet::canvas(POINTS, [2.0, 1.6]);
    // It ends in the middle of the cloth's way, so its round end is met too.
    let pole = Pole { from: DVec3::new(0.0, 0.0, 0.1), to: DVec3::new(0.0, 0.0, 3.0), radius: 0.12 };
    let poles = [pole];
    let around = Around { air: Some(&still), poles: &poles, ..Default::default() };
    for speed in [1.5, 4.0] {
        let start = DVec3::new(-1.5, 0.3, 0.0);
        let mut net = net(&sheet, |across, down| {
            let [z, y] = flat(&sheet, across, down);
            start + DVec3::new(0.0, -y, z)
        });
        let mut touched = 0;
        for step in 0..steps(6.0 / speed) {
            let tie = start + DVec3::X * speed * DT * (step + 1) as f64;
            net.hold(0, tie);
            net.step(&around);
            touched += usize::from(outside(&pole, &net, step));
            assert!(net.places()[0].distance(tie) < 1e-9, "the tied corner goes where it is carried");
        }
        assert!(touched > 5, "at {speed} m/s the cloth touches the pole in {touched} steps");
    }
}

// Ties

#[test]
fn a_point_let_go_keeps_the_speed_it_was_carried_at() {
    let sheet = Sheet::canvas([5, 4], [2.0, 1.5]);
    let around = Around { gravity: DVec3::ZERO, ..Default::default() };
    let mut net = net(&sheet, |across, down| {
        let [x, y] = flat(&sheet, across, down);
        DVec3::new(x, -y, 0.0)
    });
    let speed = DVec3::new(1.0, 0.5, -2.0);
    let start = net.places().to_vec();
    for step in 1..=30 {
        for (point, place) in start.iter().enumerate() {
            net.hold(point, *place + speed * DT * step as f64);
        }
        net.step(&around);
    }
    for point in 0..start.len() {
        net.let_go(point);
    }
    for _ in 0..60 {
        net.step(&around);
    }
    // All points had the same speed, so the cloth stays flat and flies on.
    for (now, place) in net.places().iter().zip(&start) {
        let wanted = *place + speed * DT * 90.0;
        assert!(now.distance(wanted) < 0.01, "at {now}, not at {wanted}");
    }
}

#[test]
fn a_loose_cloth_falls_as_everything_falls_without_air() {
    let sheet = Sheet::canvas([7, 5], [1.5, 1.0]);
    let mut net = net(&sheet, |across, down| {
        let [x, z] = flat(&sheet, across, down);
        DVec3::new(x, 0.0, z)
    });
    hold_here(&mut net, [0, 6]);
    net.let_go(0);
    net.let_go(6);
    for _ in 0..60 {
        net.step(&Around::default());
    }
    let wanted = -0.5 * GRAVITY;
    for place in net.places() {
        // Steps of 1/60 s may be off by one in sixty.
        assert!((place.y / wanted - 1.0).abs() < 0.03, "fell {} m in 1 s, not {wanted}", place.y);
    }
}

#[test]
fn a_cloth_at_rest_in_still_air_stays() {
    let sheet = Sheet::canvas([7, 5], [1.5, 1.0]);
    let mut net = net(&sheet, |across, down| {
        let [x, z] = flat(&sheet, across, down);
        DVec3::new(x, 0.0, z)
    });
    let start = net.places().to_vec();
    let around = Around { gravity: DVec3::ZERO, air: Some(&still), ..Default::default() };
    for _ in 0..120 {
        net.step(&around);
    }
    for (now, before) in net.places().iter().zip(&start) {
        assert!(now.distance(*before) < 1e-6, "moved from {before} to {now}");
    }
}

// The same again

fn bits(net: &Net) -> Vec<[u64; 3]> {
    net.places().iter().map(|place| place.to_array().map(f64::to_bits)).collect()
}

#[test]
fn the_same_run_gives_the_same_bits_also_from_a_copy_halfway() {
    let sheet = Sheet::canvas(POINTS, [3.0, 2.0]);
    let poles = [Pole { from: DVec3::new(1.5, -3.0, 0.7), to: DVec3::new(1.5, 1.0, 0.7), radius: 0.15 }];
    // A wind that differs from place to place, a pole, and ties that are carried along. After the copy one is let go.
    let wind = |place: DVec3| DVec3::new(8.0, 0.0, 2.0 + place.y.sin());
    let around = Around { air: Some(&wind), pressure: 5.0, poles: &poles, ..Default::default() };
    let foot = POINTS[1] - 1;
    let run = |net: &mut Net, from: usize, to: usize| {
        for step in from..to {
            for down in (0..=foot).filter(|down| *down != foot || step < 200) {
                let [_, y] = flat(&sheet, 0, down);
                net.hold(number(&sheet, 0, down), DVec3::new(0.0, -y, 0.2 * step as f64 * DT));
            }
            if step == 200 {
                net.let_go(number(&sheet, 0, foot));
            }
            net.step(&around);
        }
    };
    let mut first = flag(&sheet);
    run(&mut first, 0, 150);
    let mut copy = first.clone();
    let halfway = bits(&first);
    run(&mut first, 150, 300);
    assert_eq!(bits(&copy), halfway, "the copy stands on its own");
    run(&mut copy, 150, 300);
    assert_ne!(bits(&first), halfway, "it moves");
    assert!(bits(&first) == bits(&copy), "a copy taken halfway ends the same");

    let mut second = flag(&sheet);
    run(&mut second, 0, 300);
    assert!(bits(&first) == bits(&second), "the same run twice ends the same");
}

#[test]
fn a_cloth_that_cannot_be_is_refused() {
    let good = Sheet::canvas([4, 3], [1.0, 1.0]);
    let bad = [
        Sheet { points: [1, 3], ..good.clone() },
        Sheet { points: [4, 0], ..good.clone() },
        Sheet { size: [0.0, 1.0], ..good.clone() },
        Sheet { weight: 0.0, ..good.clone() },
    ];
    let place = |across: usize, down: usize| DVec3::new(across as f64, -(down as f64), 0.0);
    assert!(Net::new(&good, place).is_ok());
    for sheet in bad {
        assert!(Net::new(&sheet, place).is_err(), "{sheet:?}");
    }
}
