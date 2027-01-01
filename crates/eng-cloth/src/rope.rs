//! The net one point wide: a rope, a cable, a chain, a vine, a torn strip. It hangs, lies on what is below it, and whips.
//!
//! A step is cut into small ones of one round each, more while it is fast. For cloth 8 rounds of one step are as good,
//! but the end of a torn rope goes so fast that it would pass its tie within one step and stretch by more than its length.

use crate::{AIR, Around, ClothError, Line, MOST, Pole, pole, stiff::Stiff, thread::Piece, thread::Thread};
use eng_core::{DT, DVec3};

/// Push of the air on a round bar that lies across it, in units of `AIR / 2 * speed^2 * area`. Published.
const ACROSS: f64 = 1.1;
/// The same for air that runs along it.
const ALONG: f64 = 0.02;
/// A line rubs in itself as it moves. Nobody has good numbers for that, so these are chosen: a 10 m cable is still within
/// 12 s. So much of its motion is lost in a second, measured from what holds it.
const WASTED: f64 = 1.3;
/// But no more than so many m/s in every second: it ends the slow swinging and leaves the whip its speed.
const MOST_WASTED: f64 = 1.7;
/// And so many m/s in every second, however slow it is, as strands and links stick to each other. It lets a line hang a
/// hundredth of an arc off the book's curve at most.
const STICKS: f64 = 0.1;
/// A line that its ties pulled longer gets shorter again by this share of its length in a second. Slow, as springing back
/// is for others to say: see [`Rope::spring_back`].
const SHORTENS: f64 = 0.05;
/// A tie whose speed changes by more than this from one step to the next didn't move there, it was put there, m/s.
const PUT: f64 = 50.0;
/// How often a line is pulled to its length after that.
const TIDIED: usize = 16;
/// How often a small step pulls a line to its length, at most: until no piece is longer than it may be by this share.
const PULLED: usize = 8;
const LOOSE: f64 = 0.02;
/// Small steps in a step, at most.
const MOST_PARTS: f64 = 256.0;
/// Slower than this for so many steps, and it rests, m/s.
const STILL: f64 = 0.01;
const WAIT: u32 = 30;
/// A wind that changes by less doesn't wake it, m/s.
const BREATH: f64 = 0.5;
/// Nor a floor that moves by less, metres.
const SHIFT: f64 = 0.001;
/// Nor one that turns by less, radians.
const TURN: f64 = 0.001;

/// What is below or beside a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// A place on its surface, where it is at the end of the step.
    pub place: DVec3,
    /// Out of it, 1 long.
    pub up: DVec3,
    /// How that place moves, m/s.
    pub speed: DVec3,
}

/// A line that moves. Its points are numbered from one end to the other and lie on its middle line.
#[derive(Clone, Debug)]
pub struct Rope {
    line: Line,
    places: Vec<DVec3>,
    speeds: Vec<DVec3>,
    /// Where held points have to be at the end of a step.
    held: Vec<Option<DVec3>>,
    thread: Thread,
    /// How long each piece may be: longer than in `thread` if the ties on both sides ask for that.
    long: Vec<f64>,
    /// Steps since something moved.
    still: u32,
    /// What was around when it came to rest.
    asleep: Option<Asleep>,
    /// Only kept to save time.
    pieces: Vec<Piece>,
    moves: Vec<DVec3>,
}

/// What stays the same in all small steps of a step.
struct Step<'a> {
    /// Where the points were before the first.
    start: Vec<DVec3>,
    /// Seconds of each.
    time: f64,
    around: &'a Around<'a>,
    poles: Vec<Pole>,
    /// How easily each point moves, 1/kg. A held one doesn't.
    light: Vec<f64>,
    stiff: Option<Stiff>,
}

#[derive(Clone, Debug)]
struct Asleep {
    gravity: DVec3,
    poles: Vec<Pole>,
    air: Vec<DVec3>,
    floor: Vec<Option<Floor>>,
    /// The next point to look at.
    next: usize,
}

impl Rope {
    /// A line at rest, `length` metres in all, with each of its evenly spread points where `place` says.
    pub fn new(line: &Line, length: f64, points: usize, place: impl Fn(usize) -> DVec3) -> Result<Self, ClothError> {
        line.check()?;
        if !(2..=MOST).contains(&points) {
            return Err(ClothError::Invalid(format!("a line has from 2 to {MOST} points, not {points}")));
        }
        if !(length.is_finite() && length > 0.0) {
            return Err(ClothError::Invalid(format!("the length of a line must be more than 0, not {length}")));
        }
        let places: Vec<DVec3> = (0..points).map(place).collect();
        if let Some(i) = places.iter().position(|p| !p.is_finite()) {
            return Err(ClothError::Invalid(format!("point {i} of a line is nowhere")));
        }
        Ok(Self {
            line: *line,
            speeds: vec![DVec3::ZERO; points],
            held: vec![None; points],
            long: vec![length / (points - 1) as f64; points - 1],
            thread: Thread { first: 0, next: 1, count: points, length: length / (points - 1) as f64 },
            still: 0,
            asleep: None,
            pieces: Vec::new(),
            moves: Vec::new(),
            places,
        })
    }

    pub fn places(&self) -> &[DVec3] {
        &self.places
    }

    /// Ties a point to a place, where it is at the end of the next step. Call it again to carry the point along. A tie that
    /// jumps takes the line along without throwing it.
    ///
    /// # Panics
    /// If the place isn't finite: one such number would spread over the whole line.
    pub fn hold(&mut self, point: usize, place: DVec3) {
        assert!(place.is_finite(), "point {point} of a line can't be held at {place}");
        if self.held[point] != Some(place) {
            self.held[point] = Some(place);
            self.wake();
        }
    }

    /// The point is free again, with the speed it was carried at.
    pub fn let_go(&mut self, point: usize) {
        if self.held[point].take().is_some() {
            self.wake();
        }
    }

    /// A tight line that lost its hold at `end`, the first or the last point, springs back along itself at this speed,
    /// m/s, as far as the next tie. It is one push. How fast is for others to say: stress / sqrt(stiffness x density).
    ///
    /// # Panics
    /// If `end` is an inner point or the speed isn't finite.
    pub fn spring_back(&mut self, end: usize, speed: f64) {
        let last = self.places.len() - 1;
        assert!(end == 0 || end == last, "point {end} of a line is no end: they are 0 and {last}");
        assert!(speed.is_finite(), "a line can't spring back at {speed} m/s");
        let free = |i: &usize| self.held[*i].is_none();
        let way: Vec<(usize, usize)> = if end == 0 {
            (0..last).take_while(free).map(|i| (i, i + 1)).collect()
        } else {
            (1..=last).rev().take_while(free).map(|i| (i, i - 1)).collect()
        };
        for (i, next) in way {
            self.speeds[i] += (self.places[next] - self.places[i]).normalize_or_zero() * speed;
        }
        self.wake();
    }

    /// Torn at an inner point, which both halves keep.
    pub fn tear(self, point: usize) -> Result<[Self; 2], ClothError> {
        let count = self.places.len();
        if point == 0 || point + 1 >= count {
            return Err(ClothError::Invalid(format!("a line of {count} points can't be torn at point {point}")));
        }
        let part = |of: std::ops::Range<usize>| Self {
            line: self.line,
            places: self.places[of.clone()].to_vec(),
            speeds: self.speeds[of.clone()].to_vec(),
            held: self.held[of.clone()].to_vec(),
            long: self.long[of.start..of.end - 1].to_vec(),
            thread: Thread { count: of.len(), ..self.thread },
            still: 0,
            asleep: None,
            pieces: Vec::new(),
            moves: Vec::new(),
        };
        Ok([part(0..point + 1), part(point..count)])
    }

    /// It lies or hangs still. A step then only looks whether something around it has changed.
    pub fn resting(&self) -> bool {
        self.asleep.is_some()
    }

    fn wake(&mut self) {
        self.still = 0;
        self.asleep = None;
    }

    /// Moves the line by one step of [`eng_core::DT`], in as many small ones as `around` has rounds.
    pub fn step(&mut self, around: &Around) {
        if self.asleep.as_mut().is_some_and(|asleep| asleep.undisturbed(&self.places, around)) {
            return;
        }
        if self.resting() {
            self.wake();
        }
        let count = self.places.len();
        // A point at an end has half as much line around it.
        let weight =
            |i: usize| self.line.weight * self.thread.length * if i == 0 || i == count - 1 { 0.5 } else { 1.0 };
        let light: Vec<f64> = (0..count).map(|i| if self.held[i].is_some() { 0.0 } else { 1.0 / weight(i) }).collect();
        // The middle of the line stays half its thickness off.
        let stouter = |pole: &Pole| Pole { radius: pole.radius + self.line.thick / 2.0, ..*pole };
        let poles: Vec<Pole> = around.poles.iter().map(stouter).collect();
        self.put(&light);
        // A point that goes further than to its neighbour in one small step ends up where no pull can sort it out.
        let carried = self.held.iter().zip(&self.places).filter_map(|(to, place)| Some((to.as_ref()? - place) / DT));
        let fastest = self.speeds.iter().copied().chain(carried).map(DVec3::length_squared).fold(0.0, f64::max).sqrt();
        let parts = around.rounds.max(1).max((2.0 * fastest * DT / self.thread.length).ceil().min(MOST_PARTS) as usize);
        let start = self.places.clone();
        let time = DT / parts as f64;
        let stiff = (self.line.bend > 0.0).then(|| Stiff::new(self.line.bend, self.thread.length, time, &light));
        let step = Step { start, time, around, poles, light, stiff };
        for part in 1..=parts {
            self.part(&step, part as f64 / parts as f64);
        }
        let quick = self.speeds.iter().any(|speed| speed.length_squared() > STILL * STILL);
        self.still = if quick { 0 } else { self.still + 1 };
        if self.still >= WAIT {
            self.speeds.fill(DVec3::ZERO);
            self.asleep = Some(Asleep::new(&self.places, around));
        }
    }

    /// Carries the line along with ties that were put elsewhere, each point by as much as the ties on both sides of it.
    fn put(&mut self, light: &[f64]) {
        let went = |i: usize| {
            let way = self.held[i]? - self.places[i];
            Some(if (way / DT - self.speeds[i]).length() > PUT { way } else { DVec3::ZERO })
        };
        let ties: Vec<(usize, DVec3)> = (0..light.len()).filter_map(|i| Some((i, went(i)?))).collect();
        if ties.iter().all(|(_, way)| *way == DVec3::ZERO) {
            return;
        }
        for i in 0..light.len() {
            let after = ties.partition_point(|(tie, _)| *tie < i);
            let way = match (after.checked_sub(1).map(|n| ties[n]), ties.get(after)) {
                (Some((a, from)), Some(&(b, to))) => from.lerp(to, (i - a) as f64 / (b - a) as f64),
                (Some((_, way)), None) | (None, Some(&(_, way))) => way,
                (None, None) => DVec3::ZERO,
            };
            self.places[i] += way;
        }
        self.stretch(0.0);
        for _ in 0..TIDIED {
            self.thread.pull_in(|n| self.long[n], &mut self.places, light, &mut self.pieces);
        }
        // Rounds never quite straighten what has to be straight.
        for two in ties.windows(2) {
            let [(a, _), (b, _)] = *two else { continue };
            let (from, to) = (self.places[a], self.places[b]);
            if from.distance(to) >= (b - a) as f64 * self.thread.length {
                (a + 1..b).for_each(|i| self.places[i] = from.lerp(to, (i - a) as f64 / (b - a) as f64));
            }
        }
    }

    /// How long the pieces have to be for the ties to be where they are. Nothing could pull them shorter than that.
    fn stretch(&mut self, time: f64) {
        let length = self.thread.length;
        let mut tie = None;
        for i in 0..self.places.len() {
            let last = i + 1 == self.places.len();
            if self.held[i].is_none() && !last {
                continue;
            }
            let from = tie.unwrap_or(0);
            // Ties that come closer let it get shorter as fast as they do.
            let (asked, closer) = match (tie, self.held[i]) {
                (Some(tie), Some(_)) => {
                    let share = 1.0 / (i - tie) as f64;
                    let closer = self.speeds[i].distance(self.speeds[tie]);
                    (self.places[i].distance(self.places[tie]) * share, closer * share)
                }
                _ => (length, 0.0),
            };
            for long in &mut self.long[from..i] {
                *long = asked.max(*long - (SHORTENS * length + closer) * time).max(length);
            }
            tie = Some(i);
        }
    }

    /// One small step, which ends when `done` of the whole step is over.
    fn part(&mut self, step: &Step, done: f64) {
        let Step { time, around, ref light, .. } = *step;
        let start = self.places.clone();
        for (i, held) in self.held.iter().enumerate() {
            if let &Some(to) = held {
                let place = step.start[i].lerp(to, done);
                self.speeds[i] = (place - self.places[i]) / time;
                self.places[i] = place;
            }
        }
        self.stretch(time);
        self.slow_down(time, around, light);
        for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
            self.speeds[i] += around.gravity * time;
            self.places[i] += self.speeds[i] * time;
        }
        if let Some(stiff) = &step.stiff {
            stiff.straighten(&mut self.places, &mut self.moves);
        }
        for _ in 0..PULLED {
            self.thread.pull_in(|n| self.long[n], &mut self.places, light, &mut self.pieces);
            // One pull is exact for a line that hardly turns in it. A tight curl needs more.
            let mut pieces = self.places.windows(2).zip(&self.long);
            if pieces.all(|(two, long)| two[0].distance_squared(two[1]) <= (long * (1.0 + LOOSE)).powi(2)) {
                break;
            }
        }
        for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
            self.speeds[i] = (self.places[i] - start[i]) / time;
        }
        if !step.poles.is_empty() {
            self.keep_off_poles(&start, &step.poles, light);
        }
        if let Some(floor) = around.floor {
            for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
                if let Some(floor) = floor(self.places[i]) {
                    self.lie(i, &floor, (1.0 - done) * DT, time);
                }
            }
        }
    }

    /// By the air, and by itself.
    fn slow_down(&mut self, time: f64, around: &Around, light: &[f64]) {
        let last = self.places.len() - 1;
        let mean = |speeds: &mut dyn Iterator<Item = DVec3>| {
            let (sum, count) = speeds.fold((DVec3::ZERO, 0.0), |(sum, count), speed| (sum + speed, count + 1.0));
            (count > 0.0).then(|| sum / count)
        };
        let speeds = &self.speeds;
        // What carries it doesn't slow it down, and a line that falls free doesn't brake itself.
        let carried = mean(&mut (0..=last).filter(|&i| light[i] == 0.0).map(|i| speeds[i]))
            .or_else(|| mean(&mut speeds.iter().copied()))
            .unwrap_or_default();
        let wasted = WASTED * time / (1.0 + WASTED * time);
        for i in (0..=last).filter(|&i| light[i] > 0.0) {
            let mut speed = self.speeds[i];
            let own = speed - carried;
            let rubbed = (own * wasted).clamp_length_max(MOST_WASTED * time);
            speed -= rubbed + (own - rubbed).clamp_length_max(STICKS * time);
            self.speeds[i] = speed;
            let Some(air) = around.air else { continue };
            let way = (self.places[(i + 1).min(last)] - self.places[i.saturating_sub(1)]).normalize_or_zero();
            let felt = air(self.places[i]) - speed;
            let along = way * felt.dot(way);
            // Worked out for the speed it has in the end, so that it never blows a light line back and forth.
            let taken = AIR / 2.0 * self.line.thick / self.line.weight * felt.length() * time;
            let share = |push: f64| taken * push / (1.0 + taken * push);
            self.speeds[i] = speed + (felt - along) * share(ACROSS) + along * share(ALONG);
        }
    }

    fn keep_off_poles(&mut self, start: &[DVec3], poles: &[Pole], light: &[f64]) {
        let free = self.places.clone();
        pole::keep_all_out(poles, start, &mut self.places, light);
        for (i, free) in free.into_iter().enumerate() {
            // Being pushed out of a pole is no throw: only what went into it is taken away.
            let out = (self.places[i] - free).normalize_or_zero();
            let into = self.speeds[i].dot(out).min(0.0);
            self.speeds[i] -= out * into;
        }
    }

    /// Keeps a point on a floor that is where it says after `ahead` more seconds.
    fn lie(&mut self, i: usize, floor: &Floor, ahead: f64, time: f64) {
        let up = floor.up;
        let deep = self.line.thick / 2.0 - (self.places[i] - (floor.place - floor.speed * ahead)).dot(up);
        if deep <= 0.0 {
            return;
        }
        let slides = self.speeds[i] - floor.speed;
        let into = slides.dot(up);
        let aside = slides - up * into;
        // It is pressed on by as much as the floor stops, and rubs by a share of that.
        let held = (self.line.rub * (-into).max(0.0)).min(aside.length());
        let rubbed = aside.normalize_or_zero() * held;
        self.places[i] += up * deep - rubbed * time;
        self.speeds[i] = floor.speed + aside - rubbed + up * into.max(0.0);
    }
}

impl Asleep {
    fn new(places: &[DVec3], around: &Around) -> Self {
        Self {
            gravity: around.gravity,
            poles: around.poles.to_vec(),
            air: around.air.map_or_else(Vec::new, |air| places.iter().map(|&p| air(p)).collect()),
            floor: around.floor.map_or_else(Vec::new, |floor| places.iter().map(|&p| floor(p)).collect()),
            next: 0,
        }
    }

    /// Looks at three points, others in each step, so that a line of any length costs the same.
    fn undisturbed(&mut self, places: &[DVec3], around: &Around) -> bool {
        let count = places.len();
        self.next = (self.next + 1) % count;
        self.gravity == around.gravity
            && self.poles == around.poles
            && [0, count / 3, 2 * count / 3].into_iter().map(|off| (self.next + off) % count).all(|i| {
                let (was, now) = (self.air.get(i), around.air.map(|air| air(places[i])));
                let air = was.copied().unwrap_or_default().distance(now.unwrap_or_default()) < BREATH;
                air && match (self.floor.get(i).copied().flatten(), around.floor.and_then(|floor| floor(places[i]))) {
                    (None, None) => true,
                    (Some(was), Some(now)) => {
                        let off = |floor: Floor| (places[i] - floor.place).dot(floor.up);
                        let still = now.speed.length() < STILL && was.up.distance(now.up) < TURN;
                        still && (off(was) - off(now)).abs() < SHIFT
                    }
                    _ => false,
                }
            })
    }
}
