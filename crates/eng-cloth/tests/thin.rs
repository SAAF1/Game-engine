//! The expected answers for thin things that hang, lie and whip: step A4b of docs/specs/WIND-AND-CLOTH.md.
//! Written from the plan, without seeing the solver. The builder may not edit this file.

use eng_cloth::{Around, Floor, Line, LineKind, Rope};
use eng_core::{DT, DVec3, GRAVITY};

/// The plan's limits: off the book's curve (part of the length), stretch, speed (m/s) and when it must be that slow (s).
const OFF: f64 = 0.03;
const STRETCH: f64 = 0.5;
const SLOW: f64 = 0.05;
const WITHIN: f64 = 12.0;
/// The ropes here have 19 pieces and are torn at point 9.
const POINTS: usize = 20;
const TORN: usize = 9;
const GROUND: f64 = -1.2;

/// Text, density (kg/m3) and stiffness (GPa) of the material, length (m), speed of a torn end by rule 10 (m/s).
type Kind = (&'static str, f64, f64, f64, f64);
const HEMP: Kind = (r#"(of: "hemp", thick: 0.03, filled: 1.0, strand: 0.001, rub: 0.5)"#, 1000.0, 1.5, 4.6, 65.3);
const CABLE: Kind =
    (r#"(of: "mild-steel", thick: 0.012, filled: 1.0, strand: 0.0008, rub: 0.5)"#, 7850.0, 100.0, 10.0, 29.0);
const CHAIN: Kind =
    (r#"(of: "mild-steel", thick: 0.0113, filled: 1.783, strand: 0.0, rub: 0.5)"#, 7850.0, 60.0, 5.0, 15.5);
const TENT: Kind = (r#"(of: "nylon", thick: 0.004, filled: 1.0, strand: 0.0002, rub: 0.5)"#, 1380.0, 3.0, 6.0, 78.6);
const ROPES: [Kind; 4] = [HEMP, CABLE, CHAIN, TENT];

// Helpers

fn line(kind: Kind) -> Line {
    let Ok(read) = LineKind::read(kind.0) else { panic!("{} should be good", kind.0) };
    read.line(kind.1, kind.2)
}

fn rope(kind: Kind, place: impl Fn(usize) -> DVec3) -> Rope {
    let Ok(rope) = Rope::new(&line(kind), kind.3, POINTS, place) else { panic!("{} should be a good rope", kind.0) };
    rope
}

type Air<'a> = Option<&'a dyn Fn(DVec3) -> DVec3>;
type Ground<'a> = Option<&'a dyn Fn(DVec3) -> Option<Floor>>;

fn around<'a>(air: Air<'a>, floor: Ground<'a>) -> Around<'a> {
    Around { air, floor, ..Default::default() }
}

fn still(_: DVec3) -> DVec3 {
    DVec3::ZERO
}

/// An endless floor through (0, height, 0), leaning by `lean` and turning at `turning` about the z axis (rad, rad/s).
fn plane(height: f64, lean: f64, turning: f64) -> impl Fn(DVec3) -> Option<Floor> {
    let middle = DVec3::new(0.0, height, 0.0);
    let up = DVec3::new(-lean.sin(), lean.cos(), 0.0);
    move |at| {
        let place = at - up * (at - middle).dot(up);
        Some(Floor { place, up, speed: (DVec3::Z * turning).cross(place - middle) })
    }
}

fn steps(seconds: f64) -> usize {
    (seconds / DT).round() as usize
}

/// Nearly straight along x from (0, 0, 0), with a small sag and small bends. Every piece has its own length exactly.
fn nearly_straight(length: f64) -> Vec<DVec3> {
    let piece = length / (POINTS - 1) as f64;
    let mut places = vec![DVec3::ZERO];
    for i in 1..POINTS {
        let s = (i as f64 - 0.5) / (POINTS - 1) as f64;
        let (rise, side) = (0.05 * (13.0 * s).sin() - 0.08 * (1.0 - 2.0 * s), 0.05 * (9.0 * s + 1.0).sin());
        places.push(places[i - 1] + piece * DVec3::new(rise.cos() * side.cos(), rise.sin(), rise.cos() * side.sin()));
    }
    places
}

/// No piece is stretched too far and no point has sunk in by more than the rope is thick. The points are its middle
/// line, so its underside is half a thickness lower.
fn check(kind: Kind, places: &[DVec3], floor: Ground, when: usize) {
    let piece = kind.3 / (POINTS - 1) as f64;
    let thick = line(kind).thick;
    for (i, place) in places.iter().enumerate() {
        assert!(place.is_finite(), "{}, step {when}: point {i} is at {place}", kind.0);
        if let Some(next) = places.get(i + 1) {
            let long = place.distance(*next) / piece - 1.0;
            assert!(long <= STRETCH, "{}, step {when}: piece {i} is stretched by {:.0}%", kind.0, 100.0 * long);
        }
        if let Some(floor) = floor.and_then(|floor| floor(*place)) {
            let sunk = (floor.place - *place).dot(floor.up) + 0.5 * thick;
            assert!(sunk <= thick, "{}, step {when}: point {i} has sunk in by {sunk:.4} m", kind.0);
        }
    }
}

/// The fastest point between two whole steps, m/s.
fn fastest(before: &[DVec3], after: &[DVec3]) -> f64 {
    before.iter().zip(after).map(|(a, b)| a.distance(*b) / DT).fold(0.0, f64::max)
}

/// Steps until it says that it rests.
fn come_to_rest(rope: &mut Rope, around: &Around) {
    for _ in 0..steps(60.0) {
        rope.step(around);
        if rope.resting() {
            return;
        }
    }
    panic!("still not resting after a minute");
}

fn bits(places: &[DVec3]) -> Vec<[u64; 3]> {
    places.iter().map(|p| p.to_array().map(f64::to_bits)).collect()
}

// The book's curve

/// Hanging chain y = a cosh(x / a) from (0, 0) to (wide, rise): the place `along` metres of chain from the first tie.
/// With u = wide / 2a: sqrt(length^2 - rise^2) = 2 a sinh u. Its lowest point is at wide / 2 - a atanh(rise / length).
fn curve(length: f64, wide: f64, rise: f64) -> impl Fn(f64) -> DVec3 {
    let (mut u, mut high) = (1e-6, 20.0);
    for _ in 0..100 {
        let middle: f64 = 0.5 * (u + high);
        let long = middle.sinh() / middle * wide;
        (u, high) = if long.hypot(rise) < length { (middle, high) } else { (u, middle) };
    }
    let a = wide / (2.0 * u);
    let lowest = 0.5 * wide - a * (rise / length).atanh();
    let first = -a * (lowest / a).sinh();
    move |along| {
        let x = a * ((first + along) / a).asinh();
        DVec3::new(x + lowest, a * ((x / a).cosh() - (lowest / a).cosh()), 0.0)
    }
}

/// Guards this file itself.
#[test]
fn the_exact_curve_is_right() {
    // a = 1 between x = -1 and 1: length 2 sinh 1, depth cosh 1 - 1.
    let long = 2.0 * 1f64.sinh();
    assert!(curve(long, 2.0, 0.0)(0.5 * long).distance(DVec3::new(1.0, 1.0 - 1f64.cosh(), 0.0)) < 1e-9);
    // a = 1 between x = 0 and 2: from the lowest point up.
    let (long, rise) = (2f64.sinh(), 2f64.cosh() - 1.0);
    assert!(curve(long, 2.0, rise)(1f64.sinh()).distance(DVec3::new(1.0, 1f64.cosh() - 1.0, 0.0)) < 1e-9);
    // Ends and length of an uneven one.
    let uneven = curve(10.0, 6.0, -3.0);
    assert!(uneven(0.0).length() < 1e-9 && uneven(10.0).distance(DVec3::new(6.0, -3.0, 0.0)) < 1e-9);
}

#[test]
fn hanging_between_two_ties_it_follows_the_books_curve() {
    for kind in [HEMP, CABLE, CHAIN] {
        let length = kind.3;
        // How far apart the ties are, along and up, as part of the length.
        for (wide, rise) in [(0.95, 0.0), (0.8, 0.0), (0.5, 0.0), (0.8, 0.3), (0.5, -0.5)] {
            let (wide, rise) = (wide * length, rise * length);
            // It starts as a V, which isn't the curve. The middle piece cuts its corner, so that one starts short.
            let end = DVec3::new(wide, rise, 0.0);
            let fold = 0.5 * (length * length - end.length_squared()).sqrt();
            let corner = 0.5 * end + fold * DVec3::new(rise, -wide, 0.0) / end.length();
            let mut rope = rope(kind, |i| {
                let s = 2.0 * i as f64 / (POINTS - 1) as f64;
                if s < 1.0 { corner * s } else { corner.lerp(end, s - 1.0) }
            });
            rope.hold(0, DVec3::ZERO);
            rope.hold(POINTS - 1, end);
            let around = around(Some(&still), None);
            for step in 0..steps(30.0) {
                rope.step(&around);
                check(kind, rope.places(), None, step);
            }
            let exact = curve(length, wide, rise);
            for (i, place) in rope.places().iter().enumerate() {
                let off = place.distance(exact(length * i as f64 / (POINTS - 1) as f64)) / length;
                assert!(off <= OFF, "{}, ties {wide:.1}, {rise:.1}: point {i} is off by {:.1}%", kind.0, 100.0 * off);
            }
        }
    }
}

// A torn end

/// Springs back from `end`, held at the other one, over flat ground.
fn whip(kind: Kind, end: usize, air: Air) {
    let speed = kind.4;
    let start = nearly_straight(kind.3);
    let held = POINTS - 1 - end;
    let mut rope = rope(kind, |i| start[if end == 0 { held - i } else { i }]);
    rope.hold(held, DVec3::ZERO);
    let floor = plane(GROUND, 0.0, 0.0);
    let around = around(air, Some(&floor));
    let mut before = rope.places().to_vec();
    rope.spring_back(end, speed);

    // Energy per kilo of one whole piece. The last point may stand for a whole piece or, more exactly, for half a one.
    // The plan doesn't say, so one of the two sums must keep the limit all the time.
    let energy = |last: f64, before: &[DVec3], after: &[DVec3], speed: Option<f64>| -> f64 {
        let of = |i: usize| {
            let speed = speed.unwrap_or(before[i].distance(after[i]) / DT);
            0.5 * speed * speed + GRAVITY * before[i].y.min(after[i].y)
        };
        (0..POINTS).filter(|i| *i != held).map(|i| if i == end { last * of(i) } else { of(i) }).sum()
    };
    let given = [1.0, 0.5].map(|last| energy(last, &before, &before, Some(speed)));
    let mut most = [f64::MIN; 2];
    for step in 0..steps(WITHIN + 4.0) {
        rope.step(&around);
        let after = rope.places();
        check(kind, after, Some(&floor), step);
        assert!(after[held].length() < 1e-9, "the held end stays");
        if step == 0 {
            // It really got its speed.
            let moved = before[end].x - after[end].x;
            assert!(moved > 0.5 * speed * DT, "{}: the end moved only {moved:.3} m at {speed} m/s", kind.0);
        }
        // The speed is the mean of a step, which never shows more energy than there was. The height is the lower of
        // the two, for the same reason.
        for (most, last) in most.iter_mut().zip([1.0, 0.5]) {
            *most = f64::max(*most, energy(last, &before, after, None));
        }
        let fast = fastest(&before, after);
        assert!(step < steps(WITHIN) || fast < SLOW, "{}: {fast:.3} m/s in step {step}", kind.0);
        before.copy_from_slice(after);
    }
    let good = most.iter().zip(given).any(|(most, given)| *most <= given * (1.0 + 1e-9));
    assert!(good, "{}: energy {most:?} of {given:?}", kind.0);
}

#[test]
fn a_torn_end_whips_and_comes_to_rest_in_air() {
    for kind in ROPES {
        whip(kind, POINTS - 1, Some(&still));
    }
    whip(HEMP, 0, Some(&still));
}

#[test]
fn a_torn_end_whips_and_comes_to_rest_without_air() {
    for kind in ROPES {
        whip(kind, POINTS - 1, None);
    }
}

// Floors

#[test]
fn it_never_sinks_into_a_floor() {
    for kind in [HEMP, CABLE, CHAIN] {
        for lean in [0.0, 0.3] {
            // From just above, and from so high that it lands at about 20 m/s.
            for high in [0.5, 20.0] {
                let floor = plane(0.0, lean, 0.0);
                let start = nearly_straight(kind.3);
                let lift = DVec3::Y * (high + kind.3 * lean.tan());
                let mut rope = rope(kind, |i| start[i] + lift);
                let around = around(None, Some(&floor));
                for step in 0..steps(6.0) {
                    rope.step(&around);
                    check(kind, rope.places(), Some(&floor), step);
                }
            }
        }
    }
}

#[test]
fn it_stays_lying_on_a_rocking_deck() {
    // 4 degrees to each side in 6 seconds: far too little to throw it up or to slide at a friction of 0.5.
    let lean_at = |step: usize| 4f64.to_radians() * (std::f64::consts::TAU / 6.0 * step as f64 * DT).sin();
    for kind in [HEMP, CABLE, CHAIN] {
        let thick = line(kind).thick;
        // Laid down flat, half on each side of the axis.
        let start = nearly_straight(kind.3);
        let middle = DVec3::X * 0.5 * kind.3;
        let mut rope = rope(kind, |i| (start[i] - middle).with_y(0.5 * thick));
        let mut lay = Vec::new();
        for step in 1..=steps(30.0) {
            // Where the deck is at the end of the step, and how it moved during it.
            let lean = lean_at(step);
            let floor = plane(0.0, lean, (lean - lean_at(step - 1)) / DT);
            rope.step(&around(Some(&still), Some(&floor)));
            check(kind, rope.places(), Some(&floor), step);
            // Places as seen by someone on the deck: along it, above it and across.
            let (sin, cos) = lean.sin_cos();
            let seen = |p: &DVec3| DVec3::new(p.x * cos + p.y * sin, p.y * cos - p.x * sin, p.z);
            let on_deck: Vec<DVec3> = rope.places().iter().map(seen).collect();
            if step == steps(3.0) {
                lay = on_deck;
            } else if step > steps(3.0) {
                for (i, (now, then)) in on_deck.iter().zip(&lay).enumerate() {
                    assert!(now.y < thick + 0.01, "{}: point {i} is {:.3} m above the deck", kind.0, now.y);
                    let slid = (*now - *then).with_y(0.0).length();
                    assert!(slid < 0.05 * kind.3, "{}: point {i} slid {slid:.3} m over the deck", kind.0);
                }
            }
        }
    }
}

// Torn in the middle

/// Tears it at an inner point, which both halves keep.
fn tear(whole: Rope) -> [Rope; 2] {
    let places = whole.places().to_vec();
    let Ok(ends) = whole.tear(TORN) else { panic!("point {TORN} is an inner one") };
    assert_eq!(ends[0].places(), &places[..=TORN], "nothing jumps");
    assert_eq!(ends[1].places(), &places[TORN..], "nothing jumps");
    ends
}

#[test]
fn torn_in_the_middle_both_ends_go_on_as_they_were() {
    // Falling straight, without air: tearing takes no speed away.
    let around = around(None, None);
    let mut whole = rope(HEMP, |i| DVec3::X * HEMP.3 * i as f64 / (POINTS - 1) as f64);
    let mut before = Vec::new();
    for _ in 0..steps(1.0) {
        before = whole.places().to_vec();
        whole.step(&around);
    }
    let now = whole.places().to_vec();
    for (mut end, first) in tear(whole).into_iter().zip([0, TORN]) {
        end.step(&around);
        for (i, after) in end.places().iter().enumerate() {
            let (last, next) = (now[first + i] - before[first + i], *after - now[first + i]);
            let off = next.distance(last - DVec3::Y * GRAVITY * DT * DT);
            assert!(off < 0.05 * last.length(), "point {} moved {next} after {last}", first + i);
        }
    }
}

#[test]
fn torn_in_the_middle_both_ends_stay_and_come_to_rest() {
    for kind in [HEMP, CABLE, CHAIN] {
        let start = nearly_straight(kind.3);
        let mut whole = rope(kind, |i| start[i]);
        let ties = [start[0], start[POINTS - 1]];
        whole.hold(0, ties[0]);
        whole.hold(POINTS - 1, ties[1]);
        let floor = plane(GROUND, 0.0, 0.0);
        let around = around(Some(&still), Some(&floor));
        for _ in 0..steps(1.0) {
            whole.step(&around);
        }
        // Of each half: its tie, the number of the tied point and that of the torn one.
        let about = [(ties[0], 0, TORN), (ties[1], POINTS - 1 - TORN, 0)];
        for (mut end, (tie, held, torn)) in tear(whole).into_iter().zip(about) {
            for step in 0..steps(WITHIN + 3.0) {
                let before = end.places().to_vec();
                end.step(&around);
                check(kind, end.places(), Some(&floor), step);
                assert!(end.places()[held].distance(tie) < 1e-9, "the tied end stays tied");
                let fast = fastest(&before, end.places());
                assert!(step < steps(WITHIN) || fast < SLOW, "{}: still {fast:.3} m/s", kind.0);
            }
            assert!(end.places()[torn].y < 0.5 * GROUND, "the torn end hangs or lies");
            come_to_rest(&mut end, &around);
        }
    }
}

// At rest

#[test]
fn at_rest_nothing_moves_until_something_changes() {
    type Change = fn(&mut Rope);
    let wind = |_: DVec3| DVec3::new(3.0, 0.0, 20.0);
    let floor = plane(GROUND, 0.0, 0.0);
    let calm = around(Some(&still), Some(&floor));
    let cases: [(&str, Change, Around); 4] = [
        ("a tie moves", |rope| rope.hold(0, DVec3::Y * 0.2), around(Some(&still), Some(&floor))),
        ("a strong wind", |_| {}, around(Some(&wind), Some(&floor))),
        ("the floor is gone", |_| {}, around(Some(&still), None)),
        ("let go", |rope| rope.let_go(0), around(Some(&still), Some(&floor))),
    ];
    for kind in [HEMP, CABLE, CHAIN] {
        for (what, change, then) in &cases {
            // Tied at one end: a part hangs and the rest lies.
            let start = nearly_straight(kind.3);
            let mut rope = rope(kind, |i| start[i]);
            rope.hold(0, DVec3::ZERO);
            come_to_rest(&mut rope, &calm);
            let rest = rope.places().to_vec();
            for _ in 0..200 {
                // Tied again to the same place is no change.
                rope.hold(0, DVec3::ZERO);
                rope.step(&calm);
                assert!(rope.resting(), "{}: nothing changed, but it woke", kind.0);
                assert_eq!(bits(rope.places()), bits(&rest), "{}: it moved at rest", kind.0);
            }
            change(&mut rope);
            rope.step(then);
            assert!(!rope.resting(), "{}: {what}, and it still rests", kind.0);
            for _ in 0..steps(0.5) {
                rope.step(then);
            }
            let most = rope.places().iter().zip(&rest).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            assert!(most > 0.01, "{}: {what}, and it moved only {most:.4} m", kind.0);
        }
    }
}

// Text

#[test]
fn rope_cable_and_chain_differ_only_in_text() {
    // Worked out by hand: kg/m and N m2.
    for (kind, weight, bend) in [(HEMP, 0.70686, 0.066268), (CABLE, 0.88781, 0.45239), (CHAIN, 1.40368, 0.0)] {
        let line = line(kind);
        assert!((line.weight - weight).abs() < 1e-4 * weight, "{}: {} kg/m", kind.0, line.weight);
        assert!((line.bend - bend).abs() <= 1e-4 * bend, "{}: {} N m2", kind.0, line.bend);
    }
}

#[test]
fn nonsense_is_refused() {
    for good in ["thick: 0.03", "filled: 1.0", "strand: 0.001", "rub: 0.5"] {
        let (name, number) = good.split_at(good.find(' ').unwrap_or(0) + 1);
        for bad in [format!("{name}-{number}"), format!("{name}NaN"), format!("{name}inf"), format!("{good}, x: 3")] {
            let text = HEMP.0.replace(good, &bad);
            assert!(text != HEMP.0 && LineKind::read(&text).is_err(), "{text} should be refused");
        }
    }
    assert!(LineKind::read("a rope").is_err());

    let hemp = line(HEMP);
    let along = |i: usize| DVec3::X * i as f64;
    assert!(Rope::new(&hemp, 1.0, 2, along).is_ok());
    for points in [0, 1] {
        assert!(Rope::new(&hemp, 1.0, points, along).is_err(), "{points} points");
    }
    for length in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(Rope::new(&hemp, length, 5, along).is_err(), "{length} m");
    }
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(Rope::new(&hemp, 4.0, 5, |i| if i == 3 { DVec3::Y * bad } else { along(i) }).is_err(), "at {bad}");
    }
    // Only an inner point can tear.
    for (point, good) in [(0, false), (1, true), (18, true), (19, false), (100, false)] {
        assert_eq!(rope(HEMP, along).tear(point).is_ok(), good, "torn at point {point}");
    }
}

#[test]
fn the_same_run_gives_the_same_bits() {
    let run = || {
        let start = nearly_straight(HEMP.3);
        let mut rope = rope(HEMP, |i| start[i]);
        rope.hold(0, DVec3::ZERO);
        rope.spring_back(POINTS - 1, HEMP.4);
        let wind = |at: DVec3| DVec3::new(at.y, 0.0, 5.0 + at.x);
        let mut all = Vec::new();
        for step in 0..steps(5.0) {
            let angle = step as f64 * DT;
            let floor = plane(GROUND, 0.05 * angle.sin(), 0.05 * angle.cos());
            rope.step(&around(Some(&wind), Some(&floor)));
            all.extend(bits(rope.places()));
        }
        all
    };
    assert!(run() == run(), "two equal runs differ");
}
