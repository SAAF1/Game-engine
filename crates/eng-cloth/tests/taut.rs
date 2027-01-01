//! More expected answers for thin things, written after a review of step A4b: taut lines, ties that jump, lines that
//! hang free, and builds that are wrong in a way `thin.rs` doesn't see.
//! Written from the plan and the review, without seeing the solver. The builder may not edit this file.

use eng_cloth::{Around, Floor, Line, LineKind, Rope};
use eng_core::{DT, DVec3, GRAVITY};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The plan's limits: stretch, speed (m/s) and when a free line must be that slow (s).
const STRETCH: f64 = 0.5;
const SLOW: f64 = 0.05;
const WITHIN: f64 = 12.0;
/// The review's limit: when a taut line must be that slow (s).
const TAUT_WITHIN: f64 = 2.0;
/// Chosen here: when it must also say that it rests (s), and what part of a piece a piece of a taut line may be longer
/// than its even share. Real hemp gives about 0.003 % under its own weight, so that is all for the solver.
const TAUT_RESTS: f64 = 4.0;
const UNEVEN: f64 = 0.01;
const JUMP: f64 = 10.0;
const POINTS: usize = 20;
const LAST: usize = POINTS - 1;

/// Text, density (kg/m3) and stiffness (GPa) of the material, length (m), speed of a torn end by rule 10 (m/s).
type Kind = (&'static str, f64, f64, f64, f64);
const HEMP: Kind = (r#"(of: "hemp", thick: 0.03, filled: 1.0, strand: 0.001, rub: 0.5)"#, 1000.0, 1.5, 4.6, 65.3);
const CABLE: Kind =
    (r#"(of: "mild-steel", thick: 0.012, filled: 1.0, strand: 0.0008, rub: 0.5)"#, 7850.0, 100.0, 10.0, 29.0);
const CHAIN: Kind =
    (r#"(of: "mild-steel", thick: 0.0113, filled: 1.783, strand: 0.0, rub: 0.5)"#, 7850.0, 60.0, 5.0, 15.5);
/// The fastest of all at rule 10's speed.
const TENT: Kind = (r#"(of: "nylon", thick: 0.004, filled: 1.0, strand: 0.0002, rub: 0.5)"#, 1380.0, 3.0, 6.0, 78.6);
const KINDS: [Kind; 3] = [HEMP, CABLE, CHAIN];

fn line(kind: Kind) -> Line {
    let Ok(read) = LineKind::read(kind.0) else { panic!("{} should be good", kind.0) };
    read.line(kind.1, kind.2)
}

/// With these points held where they are.
fn rope_of(kind: Kind, points: usize, held: &[usize], place: impl Fn(usize) -> DVec3) -> Rope {
    let Ok(mut rope) = Rope::new(&line(kind), kind.3, points, &place) else { panic!("{} is a good rope", kind.0) };
    held.iter().for_each(|tie| rope.hold(*tie, place(*tie)));
    rope
}

fn all<T: Copy>(with: &[T]) -> impl Iterator<Item = (Kind, T)> {
    KINDS.into_iter().flat_map(|kind| with.iter().map(move |with| (kind, *with)))
}

/// Straight from (0, 0, 0) towards `to`, at its own length.
fn straight(kind: Kind, to: DVec3, held: &[usize]) -> Rope {
    rope_of(kind, POINTS, held, |i| to * piece(kind) * i as f64)
}

/// Evenly stretched between two ties by `asked`, as part of its length.
fn taut(kind: Kind, to: DVec3, asked: f64) -> Rope {
    straight(kind, to * (1.0 + asked), &[0, LAST])
}

/// On the book's curve between two places `wide` apart.
fn hanging(kind: Kind, wide: f64, held: &[usize]) -> Rope {
    let hangs = curve(kind.3, wide);
    rope_of(kind, POINTS, held, |i| hangs(i as f64 * piece(kind)))
}

/// Held at the first point, and the last one springs back.
fn torn(kind: Kind, points: usize) -> Rope {
    torn_from(kind, points, 1.0)
}

/// The same with bends so many times as big.
fn torn_from(kind: Kind, points: usize, bends: f64) -> Rope {
    let start = bent(kind.3, points, bends);
    let mut rope = rope_of(kind, points, &[0], |i| start[i]);
    rope.spring_back(points - 1, kind.4);
    rope
}

fn piece(kind: Kind) -> f64 {
    kind.3 / LAST as f64
}

const NOTHING: Around =
    Around { gravity: DVec3::new(0.0, -GRAVITY, 0.0), pressure: 0.0, air: None, poles: &[], floor: None, rounds: 8 };
const AIR: Around = Around { air: Some(&|_| DVec3::ZERO), ..NOTHING };

fn steps(seconds: f64) -> usize {
    (seconds / DT).round() as usize
}

/// Nearly straight along x from (0, 0, 0), with a small sag and small bends. Every piece has its own length exactly.
fn nearly_straight(length: f64, points: usize) -> Vec<DVec3> {
    bent(length, points, 1.0)
}

fn bent(length: f64, points: usize, bends: f64) -> Vec<DVec3> {
    let piece = length / (points - 1) as f64;
    let mut places = vec![DVec3::ZERO];
    for i in 1..points {
        let s = (i as f64 - 0.5) / (points - 1) as f64;
        let (rise, side) = (0.05 * (13.0 * s).sin() - 0.08 * (1.0 - 2.0 * s), 0.05 * (9.0 * s + 1.0).sin());
        let (rise, side) = (bends * rise, bends * side);
        places.push(places[i - 1] + piece * DVec3::new(rise.cos() * side.cos(), rise.sin(), rise.cos() * side.sin()));
    }
    places
}

/// How far the longest piece is stretched, as part of its length. Also sees places that are no numbers.
fn stretch(places: &[DVec3], piece: f64) -> f64 {
    assert!(places.iter().all(|place| place.is_finite()), "a place is no number");
    places.windows(2).map(|two| two[0].distance(two[1]) / piece - 1.0).fold(f64::MIN, f64::max)
}

/// One step. Gives the speed of the fastest point, m/s.
fn step(rope: &mut Rope, around: &Around) -> f64 {
    let before = rope.places().to_vec();
    rope.step(around);
    before.iter().zip(rope.places()).map(|(a, b)| a.distance(*b) / DT).fold(0.0, f64::max)
}

/// In still air, no piece is stretched by more than `most` and no point is faster than `limit` of the step.
fn watch(rope: &mut Rope, (kind, what): (Kind, &str), seconds: f64, most: f64, limit: impl Fn(usize) -> f64) {
    for now in 0..steps(seconds) {
        let (fast, long) = (step(rope, &AIR), stretch(rope.places(), kind.3 / (rope.places().len() - 1) as f64));
        assert!(long <= most, "{}, {what}, step {now}: a piece is stretched by {long:.4}", kind.0);
        assert!(fast <= limit(now), "{}, {what}, step {now}: {fast:.3} m/s", kind.0);
    }
}

/// No limit before `from`, then this one.
fn after(from: f64, limit: f64) -> impl Fn(usize) -> f64 {
    move |now| if now < steps(from) { f64::INFINITY } else { limit }
}

fn run(rope: &mut Rope, around: &Around, seconds: f64) {
    (0..steps(seconds)).for_each(|_| rope.step(around));
}

fn come_to_rest(rope: &mut Rope, around: &Around) {
    assert!((0..steps(60.0)).any(|_| (rope.step(around), rope.resting()).1), "still not resting after a minute");
}

/// A level hanging chain y = a cosh(x / a) between ties `wide` apart: the place `along` metres from the first one.
fn curve(length: f64, wide: f64) -> impl Fn(f64) -> DVec3 {
    let (mut u, mut high) = (1e-6, 20.0);
    for _ in 0..100 {
        let middle: f64 = 0.5 * (u + high);
        (u, high) = if middle.sinh() / middle * wide < length { (middle, high) } else { (u, middle) };
    }
    let a = wide / (2.0 * u);
    move |along| {
        let x = a * ((along - 0.5 * length) / a).asinh();
        DVec3::new(x + 0.5 * wide, a * ((x / a).cosh() - u.cosh()), 0.0)
    }
}

/// Ties stay from now on. `asked`: how far they stretch the line, as part of its length.
fn must_rest_taut(rope: &mut Rope, kind: Kind, asked: f64, what: &str) {
    watch(rope, (kind, what), TAUT_RESTS, asked.max(0.0) + UNEVEN, after(TAUT_WITHIN, SLOW));
    for _ in 0..steps(2.0) {
        assert!(rope.resting(), "{}, {what}: doesn't rest", kind.0);
        watch(rope, (kind, what), DT, asked.max(0.0) + UNEVEN, |_| SLOW);
    }
}

#[test]
fn a_taut_line_rests() {
    for (kind, asked) in all(&[-0.0001, 0.0, 0.0001, 0.005, 0.01, 0.05]) {
        for to in [DVec3::X, DVec3::Y] {
            // Level and a hair too long, it starts on the book's curve: straight, it would have to fall and swing.
            let slack = asked < 0.0 && to == DVec3::X;
            let mut even =
                if slack { hanging(kind, kind.3 * (1.0 + asked), &[0, LAST]) } else { taut(kind, to, asked) };
            must_rest_taut(&mut even, kind, asked, &format!("{to}, stretched by {asked}"));
            // From its own length, one tie is carried out in a second.
            let mut carried = taut(kind, to, 0.0);
            for now in 1..=steps(1.0) {
                carried.hold(LAST, to * kind.3 * (1.0 + asked * now as f64 * DT));
                watch(&mut carried, (kind, "on the way"), DT, asked.max(0.0) + UNEVEN, |_| f64::INFINITY);
            }
            must_rest_taut(&mut carried, kind, asked, &format!("{to}, carried out by {asked}"));
        }
    }
}

#[test]
fn half_taut_and_half_slack_it_rests() {
    for (kind, asked) in all(&[0.005, 0.01, 0.05]) {
        // 9 pieces are stretched. The other 10 start on the book's curve, so they have no reason to swing either.
        let (taut, slack) = (DVec3::X * piece(kind) * (1.0 + asked), 10.0 * piece(kind));
        let hangs = curve(slack, slack * (1.0 - asked));
        let place = |i: usize| taut * i.min(9) as f64 + hangs(i.max(9).abs_diff(9) as f64 * piece(kind));
        let mut rope = rope_of(kind, POINTS, &[0, 9, LAST], place);
        must_rest_taut(&mut rope, kind, asked, &format!("half of it stretched by {asked}"));
    }
}

/// A taut line only passes the movement on, so no point moves more than the tie. Waves don't add up: the slowest beat of
/// these lines at 1 % is over 10 a second. Half as much again is for the solver.
#[test]
fn when_a_tie_moves_to_and_fro_nothing_is_much_faster() {
    for (kind, (to, beat)) in all(&[(DVec3::X, 1.0), (DVec3::X, 5.0), (DVec3::Z, 1.0)]) {
        let mut rope = taut(kind, DVec3::X, 0.01);
        run(&mut rope, &AIR, 3.0);
        // 2 cm there and back, starting gently.
        let turn = std::f64::consts::TAU * beat;
        for now in 1..=steps(5.0) {
            let away = to * 0.01 * (1.0 - (turn * now as f64 * DT).cos());
            rope.hold(LAST, DVec3::X * kind.3 * 1.01 + away);
            let fast = step(&mut rope, &AIR);
            assert!(fast <= 1.5 * 0.01 * turn, "{}, {beat} a second along {to}, step {now}: {fast:.3} m/s", kind.0);
        }
    }
}

/// Without `spring_back` it only falls, the tip of a stiff rod at most at 1.5 g. Giving up the stretch may take 0.1 s.
/// After that, half a metre a second is left for it, where real hemp would have 60.
#[test]
fn let_go_when_taut_it_only_falls() {
    for (kind, ends) in all::<&[usize]>(&[&[LAST], &[0, LAST]]) {
        let mut rope = taut(kind, DVec3::X, 0.05);
        run(&mut rope, &AIR, 3.0);
        ends.iter().for_each(|end| rope.let_go(*end));
        let limit = |now| if now < steps(0.1) { f64::INFINITY } else { 1.5 * GRAVITY * (now + 1) as f64 * DT + 0.5 };
        watch(&mut rope, (kind, "let go"), 0.5, 0.05 + UNEVEN, limit);
        assert!(stretch(rope.places(), piece(kind)) < 0.05, "{}: it is still stretched", kind.0);
    }
}

/// First the step of the jump, then how it goes on. `asked` as above. All these lines start hanging at rest. One that
/// falls from level cracks like a whip instead: in a fine sum its tip gets 2 to 3 times as fast as its fall explains.
fn must_stay_calm(rope: &mut Rope, kind: Kind, asked: f64, what: &str) {
    watch(rope, (kind, what), 5.0, asked + STRETCH, after(DT, (2.0 * GRAVITY * JUMP).sqrt()));
}

#[test]
fn a_tie_may_jump() {
    // Held before, or for the first time. First the other end is free.
    for (kind, before) in all(&[true, false]) {
        for to in [DVec3::X, DVec3::Y] {
            let mut rope = straight(kind, -DVec3::Y, if before { &[0] } else { &[] });
            if before {
                come_to_rest(&mut rope, &AIR);
            }
            rope.hold(0, to * JUMP);
            must_stay_calm(&mut rope, kind, 0.0, &format!("one tie to {to}, held before: {before}"));
        }
        // The other end is held, so the ties themselves ask for a stretch.
        let wide = 0.8 * kind.3;
        let mut rope = hanging(kind, wide, if before { &[0, LAST] } else { &[0] });
        if before {
            come_to_rest(&mut rope, &AIR);
        }
        rope.hold(LAST, DVec3::X * (wide + JUMP));
        must_stay_calm(
            &mut rope,
            kind,
            (wide + JUMP) / kind.3 - 1.0,
            &format!("one of two ties, held before: {before}"),
        );
    }
}

#[test]
fn when_all_ties_jump_together_the_line_is_simply_elsewhere() {
    for kind in KINDS {
        let mut rope = hanging(kind, 0.8 * kind.3, &[0, LAST]);
        come_to_rest(&mut rope, &AIR);
        let jump = DVec3::new(0.6, 0.0, 0.8) * JUMP;
        let right: Vec<DVec3> = rope.places().iter().map(|place| *place + jump).collect();
        [0, LAST].into_iter().for_each(|tie| rope.hold(tie, right[tie]));
        for now in 0..steps(1.0) {
            rope.step(&AIR);
            // 1 cm at once. It rested at up to a few cm/s, so it may find another cm later.
            let most = if now == 0 { 0.01 } else { 0.02 };
            let off = rope.places().iter().zip(&right).map(|(a, b)| a.distance(*b)).fold(0.0, f64::max);
            assert!(off <= most, "{}, step {now}: a point is off by {off:.3} m", kind.0);
        }
    }
}

#[test]
fn hanging_free_it_comes_to_rest() {
    for (kind, whips) in all(&[false, true]) {
        let mut rope = if whips { torn(kind, POINTS) } else { straight(kind, DVec3::X, &[0]) };
        watch(&mut rope, (kind, "hanging free"), WITHIN + 4.0, STRETCH, after(WITHIN, SLOW));
    }
}

/// What calms a hanging line must not slow a whip. All points fly towards the tie and past it. Point i flies free until
/// it is as far on the other side, after 2 i pieces. Until then it has all its energy. 5 % is for the solver: a brake
/// of 0.13 a second would use it up in 0.2 s, one that calms a swing in 12 s needs about 0.8.
#[test]
fn a_whip_keeps_its_energy() {
    for kind in KINDS {
        let mut rope = straight(kind, DVec3::X, &[0]);
        rope.spring_back(LAST, kind.4);
        for now in 1..=steps(0.2) {
            let before = rope.places().to_vec();
            rope.step(&NOTHING);
            let passed = kind.4 * now as f64 * DT / (2.0 * piece(kind));
            for i in (1..POINTS).filter(|i| *i as f64 > passed + 1.0) {
                let (from, to) = (before[i], rope.places()[i]);
                let energy = 0.5 * (from.distance(to) / DT).powi(2) + GRAVITY * 0.5 * (from.y + to.y);
                let left = energy / (0.5 * kind.4 * kind.4);
                assert!(left > 0.95, "{}, step {now}: point {i} has only {left:.3} of its energy", kind.0);
            }
        }
    }
}

#[test]
fn a_floor_that_only_turns_wakes_it() {
    // It turns about whatever point is asked for, so the place below each point stays the same.
    let leaning = |degrees: f64| {
        let up = DVec3::Y.rotate_z(degrees.to_radians());
        move |at: DVec3| Some(Floor { place: at.with_y(0.0), up, speed: DVec3::ZERO })
    };
    for (kind, degrees) in all(&[3.0, -3.0, 10.0]) {
        let (flat, turned, start) = (leaning(0.0), leaning(degrees), nearly_straight(kind.3, POINTS));
        let mut rope = rope_of(kind, POINTS, &[], |i| start[i].with_y(0.5 * line(kind).thick));
        come_to_rest(&mut rope, &Around { floor: Some(&flat), ..AIR });
        rope.step(&Around { floor: Some(&turned), ..AIR });
        assert!(!rope.resting(), "{}: the floor turned by {degrees} degrees, and it still rests", kind.0);
    }
}

/// A steel rod, held at two neighbouring points like a shelf beam, sinks at its tip by weight x length^4 / (8 x bend).
#[test]
fn a_stiff_line_carries_itself() {
    const ROD: Kind = (r#"(of: "steel", thick: 0.02, filled: 1.0, strand: 0.012, rub: 0.5)"#, 7850.0, 200.0, 2.0, 0.0);
    for points in [8, POINTS] {
        let piece = ROD.3 / (points - 1) as f64;
        let mut rod = rope_of(ROD, points, &[0, 1], |i| DVec3::X * piece * i as f64);
        // It may still swing a little, so: the mean of the last 4 seconds.
        run(&mut rod, &AIR, 8.0);
        let mean = |_| (rod.step(&AIR), rod.places()[points - 1].y).1 / steps(4.0) as f64;
        let sag = -(0..steps(4.0)).map(mean).sum::<f64>();
        let free = ROD.3 - piece;
        let right = line(ROD).weight * GRAVITY * free.powi(4) / (8.0 * line(ROD).bend);
        assert!(sag > 0.5 * right && sag < 2.0 * right, "{points} points: sinks by {sag:.4} m instead of {right:.4}");
    }
}

#[test]
fn it_falls_as_the_sums_say() {
    let mut rope = straight(HEMP, DVec3::X, &[]);
    run(&mut rope, &NOTHING, 2.0);
    for (i, place) in rope.places().iter().enumerate() {
        let part = -place.y / (0.5 * GRAVITY * 2.0 * 2.0);
        assert!((part - 1.0).abs() < 0.01, "point {i} fell {part:.3} of what it should");
    }
    // A light one in still air falls steadily once drag carries its weight.
    const LIGHT: Kind = (r#"(of: "straw", thick: 0.01, filled: 1.0, strand: 0.0, rub: 0.5)"#, 100.0, 1.0, 4.0, 0.0);
    let mut rope = straight(LIGHT, DVec3::X, &[]);
    run(&mut rope, &AIR, 2.0);
    let before = rope.places()[POINTS / 2];
    run(&mut rope, &AIR, 1.0);
    let speed = before.y - rope.places()[POINTS / 2].y;
    let right = (line(LIGHT).weight * GRAVITY / (1.1 * 1.225 / 2.0 * line(LIGHT).thick)).sqrt();
    assert!((speed / right - 1.0).abs() < 0.1, "it falls at {speed:.2} m/s instead of {right:.2}");
}

#[test]
fn springing_back_every_point_up_to_the_tie_moves() {
    const TIE: usize = 7;
    // Level, and straight or a third of a circle.
    for (kind, (end, turn)) in all(&[(0, 0.0), (LAST, 0.0), (0, 0.11), (LAST, 0.11)]) {
        let mut start = vec![DVec3::ZERO];
        for i in 0..LAST {
            let (sin, cos) = (turn * i as f64).sin_cos();
            start.push(start[i] + piece(kind) * DVec3::new(cos, 0.0, sin));
        }
        let mut rope = rope_of(kind, POINTS, &[TIE], |i| start[i]);
        rope.spring_back(end, 2.0);
        rope.step(&NOTHING);
        for (i, place) in rope.places().iter().enumerate() {
            let moved = (*place - start[i]).with_y(0.0) / DT;
            // Towards the next point on the way to the tie. The other side of the tie stays.
            let right = match end {
                0 if i < TIE => (start[i + 1] - start[i]).normalize() * 2.0,
                LAST if i > TIE => (start[i - 1] - start[i]).normalize() * 2.0,
                _ => DVec3::ZERO,
            };
            assert!(moved.distance(right) < 0.2, "{}, from {end}: {i} goes at {moved}, not {right}", kind.0);
        }
    }
}

#[test]
fn many_points_and_a_fast_whip_stretch_it_no_more() {
    for (kind, points) in all(&[16, 32, 64]) {
        watch(&mut torn(kind, points), (kind, &format!("{points} points")), 3.0, STRETCH, |_| f64::INFINITY);
    }
}

/// How a line whips hangs on its first small bends, so each is torn from eight shapes.
const BENDS: [f64; 8] = [0.4, 0.6, 0.8, 1.0, 1.2, 1.4, 1.6, 1.8];

/// What is stopped at speed u stretches by u / c, c being the speed of sound in it: 1,225 m/s in hemp and 1,474 in nylon.
/// At rule 10's speed that is 5.3 %, just what it bore before it parted. The crack of the tip makes more of it: up to
/// 7.3 % in a fine sum of springs and masses as stiff as the real stuff. 20 % is chosen here, to leave the solver room.
#[test]
fn a_line_of_many_points_stretches_little_as_it_whips() {
    for kind in [HEMP, TENT] {
        for around in [&AIR, &NOTHING] {
            for bends in BENDS {
                let mut rope = torn_from(kind, 128, bends);
                for now in 0..steps(2.0) {
                    rope.step(around);
                    let long = stretch(rope.places(), kind.3 / 127.0);
                    assert!(long < 0.2, "{}, bends {bends}, step {now}: stretched by {long:.2}", kind.0);
                }
            }
        }
    }
}

/// A whip cracks: as less and less of it still flies, what is left gets faster. In the same fine
/// sum with 64 points, the end gets 2.0 times (hemp) and 1.7 times (nylon) as fast as it was sent, as the mean of these
/// shapes. The solver's bigger steps lose much of that. Chosen here: a quarter of hemp's gain must stay.
#[test]
fn the_tip_of_a_whip_gets_faster() {
    for kind in [HEMP, TENT] {
        for around in [&AIR, &NOTHING] {
            let top = |bends: f64| {
                let mut rope = torn_from(kind, 64, bends);
                let speed = |_| {
                    let before = rope.places()[63];
                    rope.step(around);
                    before.distance(rope.places()[63]) / DT
                };
                (0..steps(1.0)).map(speed).fold(0.0, f64::max)
            };
            let gain = BENDS.into_iter().map(top).sum::<f64>() / BENDS.len() as f64 / kind.4;
            assert!(gain > 1.25, "{}: the tip gets only {gain:.2} times as fast", kind.0);
        }
    }
}

/// Just steep enough to slide: friction 0.5 holds up to 26.6 degrees. It starts so slowly that it needs some steps to
/// reach 1 cm/s: 7 at 27 degrees, 2 at 28. Still it must go g (sin - 0.5 cos) t^2 / 2, as any block does.
#[test]
fn on_a_slope_just_too_steep_it_slides() {
    for (kind, degrees) in all(&[27.0f64, 28.0]) {
        let lean = degrees.to_radians();
        let (up, down) = (DVec3::Y.rotate_z(lean), -DVec3::X.rotate_z(lean));
        let floor = |at: DVec3| Some(Floor { place: at - up * at.dot(up), up, speed: DVec3::ZERO });
        for along in [DVec3::Z, down] {
            let start = |i: usize| up * 0.5 * line(kind).thick + along * piece(kind) * i as f64;
            let mut rope = rope_of(kind, POINTS, &[], start);
            run(&mut rope, &Around { floor: Some(&floor), ..AIR }, 1.0);
            let right = 0.5 * GRAVITY * (lean.sin() - 0.5 * lean.cos());
            for (i, place) in rope.places().iter().enumerate() {
                let slid = (*place - start(i)).dot(down);
                let off = (slid / right - 1.0).abs();
                assert!(off < 0.1, "{}, {degrees} degrees: point {i} slid {slid:.4} m, not {right:.4}", kind.0);
            }
        }
    }
}

/// Still for an instant is not at rest: let fall from level, and small swings. It may only rest when it hangs straight
/// down within 2 % of its length. Leaning more, it would be faster than 5 cm/s after a quarter of a second.
#[test]
fn it_rests_only_where_it_can_stay() {
    for (kind, lean) in all(&[0.03, 0.05, std::f64::consts::FRAC_PI_2]) {
        let mut rope = straight(kind, DVec3::new(lean.sin(), -lean.cos(), 0.0), &[0]);
        for now in 0..steps(20.0) {
            rope.step(&AIR);
            let off = rope.places()[LAST].distance(-DVec3::Y * kind.3) / kind.3;
            assert!(!rope.resting() || off < 0.02, "{}, lean {lean:.2}, step {now}: rests {off:.3} off", kind.0);
        }
        assert!(rope.resting(), "{}, lean {lean:.2}: it never rests", kind.0);
    }
}

/// An end point stands for half a piece. Of three points, two fly towards the third and take it along. Then all go on
/// with the momentum they had: 1.5 of 2 pieces at full speed make 0.75 of it. Whole end points would make 2/3.
#[test]
fn an_end_point_weighs_half_a_piece() {
    for kind in KINDS {
        let mut rope = rope_of((kind.0, kind.1, kind.2, 0.6, 0.0), 3, &[0], |i| DVec3::X * 0.3 * i as f64);
        rope.spring_back(2, 10.0);
        rope.let_go(0);
        run(&mut rope, &NOTHING, 4.0);
        // The middle of its weight began at 0.3 m.
        let places = rope.places();
        let middle = 0.25 * places[0].x + 0.5 * places[1].x + 0.25 * places[2].x;
        let part = (0.3 - middle) / (10.0 * 4.0);
        assert!((part - 0.75).abs() < 0.03, "{}: goes on at {part:.3} of the speed", kind.0);
    }
}

#[test]
fn a_copy_goes_on_to_the_same_bits() {
    let wind = |at: DVec3| DVec3::new(at.y, 0.0, 5.0 + at.x);
    let around = Around { air: Some(&wind), ..NOTHING };
    // Copied in full flight, and later.
    for (kind, when) in all(&[0.1, 2.0]) {
        let mut rope = torn(kind, POINTS);
        run(&mut rope, &around, when);
        let mut copy = rope.clone();
        for now in 0..steps(2.0) {
            rope.step(&around);
            copy.step(&around);
            // Debug text has every digit and the sign of zero.
            let same = format!("{:?}", rope.places()) == format!("{:?}", copy.places());
            assert!(same, "{}, step {now}: the copy differs", kind.0);
            assert_eq!(rope.resting(), copy.resting(), "{}, step {now}", kind.0);
        }
    }
}

#[test]
fn nonsense_panics() {
    let panics = |what: &str, act: fn(&mut Rope)| {
        let mut rope = straight(HEMP, DVec3::X, &[]);
        assert!(catch_unwind(AssertUnwindSafe(|| act(&mut rope))).is_err(), "{what} should panic");
    };
    panics("a tie at no number", |rope| rope.hold(0, DVec3::X * f64::NAN));
    panics("a tie at infinity", |rope| rope.hold(3, DVec3::Y * f64::INFINITY));
    panics("a speed that is no number", |rope| rope.spring_back(0, f64::NAN));
    panics("an endless speed", |rope| rope.spring_back(LAST, f64::NEG_INFINITY));
    panics("springing back from the second point", |rope| rope.spring_back(1, 5.0));
    panics("springing back from the last but one", |rope| rope.spring_back(LAST - 1, 5.0));
}
