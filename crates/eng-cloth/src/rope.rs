//! The net one point wide: a rope, a cable, a chain, a vine, a torn strip. It hangs, lies on what is below it, and whips.
//!
//! A step is cut into small ones of one round each, more while it is fast. For cloth 8 rounds of one step are as good, but the end of a torn
//! rope goes so fast that it would pass its tie within one step and stretch by more than its length.

use crate::{AIR, Around, ClothError, Fold, Line, MOST, Pole, pole, thread::Piece, thread::Thread};
use eng_core::{DT, DVec3};

/// Push of the air on a round bar that lies across it, in units of `AIR / 2 * speed^2 * area`. Published.
const ACROSS: f64 = 1.1;
/// The same for air that runs along it.
const ALONG: f64 = 0.02;
/// A line rubs in itself as it moves. Nobody has good numbers for that, so these are chosen: a 10 m rope is still within
/// 12 s. So much of its motion is lost in a second, measured from what holds it.
const WASTED: f64 = 0.5;
/// And so many m/s in every second, however slow it is, as strands and links stick to each other. It lets a line hang a
/// hundredth of an arc off the book's curve at most.
const STICKS: f64 = 0.1;
/// Small steps in a step, at most.
const MOST_PARTS: f64 = 64.0;
/// Slower than this for so many steps, and it rests, m/s.
const STILL: f64 = 0.01;
const WAIT: u32 = 30;
/// A wind that changes by less doesn't wake it, m/s.
const BREATH: f64 = 0.5;
/// Nor a floor that moves by less, metres.
const SHIFT: f64 = 0.001;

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
    /// Where held points have to be, and where they were at the end of the last step.
    held: Vec<Option<DVec3>>,
    were: Vec<Option<DVec3>>,
    thread: Thread,
    /// Steps since something moved.
    still: u32,
    /// What was around when it came to rest.
    asleep: Option<Asleep>,
    /// Only kept to save time.
    pieces: Vec<Piece>,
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
            were: vec![None; points],
            thread: Thread { first: 0, next: 1, count: points, length: length / (points - 1) as f64 },
            still: 0,
            asleep: None,
            pieces: Vec::new(),
            places,
        })
    }

    pub fn places(&self) -> &[DVec3] {
        &self.places
    }

    /// Ties a point to a place. Call it again to carry the point along.
    pub fn hold(&mut self, point: usize, place: DVec3) {
        if self.held[point] != Some(place) {
            self.held[point] = Some(place);
            self.wake();
        }
    }

    /// The point is free again, with the speed it was carried at.
    pub fn let_go(&mut self, point: usize) {
        if self.held[point].take().is_some() {
            self.were[point] = None;
            self.wake();
        }
    }

    /// A tight line that lost its hold at `end`, the first or the last point, springs back along itself at this speed,
    /// m/s, as far as the next tie. It is one push. How fast is for others to say: stress / sqrt(stiffness x density).
    pub fn spring_back(&mut self, end: usize, speed: f64) {
        let last = self.places.len() - 1;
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
            were: self.were[of.clone()].to_vec(),
            thread: Thread { count: of.len(), ..self.thread },
            still: 0,
            asleep: None,
            pieces: Vec::new(),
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
        self.asleep = None;
        let count = self.places.len();
        // A point at an end has half as much line around it.
        let weight =
            |i: usize| self.line.weight * self.thread.length * if i == 0 || i == count - 1 { 0.5 } else { 1.0 };
        let light: Vec<f64> = (0..count).map(|i| if self.held[i].is_some() { 0.0 } else { 1.0 / weight(i) }).collect();
        // The middle of the line stays half its thickness off.
        let stouter = |pole: &Pole| Pole { radius: pole.radius + self.line.thick / 2.0, ..*pole };
        let poles: Vec<Pole> = around.poles.iter().map(stouter).collect();
        // A point that goes further than to its neighbour in one small step ends up where no pull can sort it out.
        let fastest = self.speeds.iter().fold(0.0, |most: f64, speed| most.max(speed.length_squared())).sqrt();
        let parts = around.rounds.max(1).max((2.0 * fastest * DT / self.thread.length).ceil().min(MOST_PARTS) as usize);
        for part in 1..=parts {
            self.part(part as f64 / parts as f64, DT / parts as f64, around, &poles, &light);
        }
        self.were.clone_from(&self.held);
        let quick = self.speeds.iter().any(|speed| speed.length_squared() > STILL * STILL);
        self.still = if quick { 0 } else { self.still + 1 };
        if self.still >= WAIT {
            self.speeds.fill(DVec3::ZERO);
            self.asleep = Some(Asleep::new(&self.places, around));
        }
    }

    /// One small step, which ends when `done` of the whole step is over.
    fn part(&mut self, done: f64, time: f64, around: &Around, poles: &[Pole], light: &[f64]) {
        let start = self.places.clone();
        for (i, held) in self.held.iter().enumerate() {
            if let &Some(to) = held {
                let place = self.were[i].unwrap_or(to).lerp(to, done);
                self.speeds[i] = (place - self.places[i]) / time;
                self.places[i] = place;
            }
        }
        self.slow_down(time, around, light);
        for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
            self.speeds[i] += around.gravity * time;
            self.places[i] += self.speeds[i] * time;
        }
        if self.line.bend > 0.0 {
            let gives = self.thread.length.powi(3) / (self.line.bend * time * time);
            for i in 2..start.len() {
                Fold { points: [i - 2, i - 1, i], gives }.straighten(&mut self.places, light);
            }
        }
        self.thread.pull_in(&mut self.places, light, &mut self.pieces);
        for i in (0..start.len()).filter(|&i| light[i] > 0.0) {
            self.speeds[i] = (self.places[i] - start[i]) / time;
        }
        if !poles.is_empty() {
            self.keep_off_poles(&start, poles, light);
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
            speed -= own * wasted + (own * (1.0 - wasted)).clamp_length_max(STICKS * time);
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
                        now.speed.length() < STILL && (off(was) - off(now)).abs() < SHIFT
                    }
                    _ => false,
                }
            })
    }
}
