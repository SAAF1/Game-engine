//! How long the liquid takes on this machine's graphics card, alone and without a window: moving it and drawing it as
//! plain balls, each by itself.

use super::{
    Feels, Liquid, Nature, PIECE, Piece, Space,
    balls::{Balls, Block},
    card, filled,
};
use bevy::math::Vec3;
use std::time::{Duration, Instant};
use wgpu::*;

/// Metres. As much room as water over a storm-swept deck of 25 m needs.
const SIZE: Vec3 = Vec3::new(28.0, 8.0, 10.0);
const NATURE: Nature = Nature { piece: 0.1, step: 1.0 / 240.0, sound: 16.0, thick: 0.0005 };
const CELL: f32 = 0.18;
/// Steps for a picture, at 60 pictures a second.
const STEPS: u32 = 4;
const COUNTS: [u32; 4] = [50_000, 100_000, 200_000, 400_000];
/// The first number of pieces that costs too much ends the list, so that no card is kept busy for minutes.
const TOO_SLOW: Duration = Duration::from_millis(250);

struct Trial<'a> {
    device: &'a Device,
    queue: &'a Queue,
    liquid: Liquid,
    balls: Balls,
    pictures: u32,
}

impl<'a> Trial<'a> {
    fn new(device: &'a Device, queue: &'a Queue, count: u32, size: (u32, u32)) -> Self {
        let space = Space::around(SIZE, CELL);
        let edge = 2.0 * CELL;
        let post = |at: Vec3| ((at.x - 14.0).powi(2) + (at.z - 5.0).powi(2)).sqrt() - 0.4;
        let mut pieces = filled(&space, NATURE.piece, |at| {
            let wide = at.z > edge && at.z < space.size().z - edge;
            wide && at.x > edge && at.x < space.size().x - edge && at.y > edge && at.y < edge + 2.0 && post(at) > 0.0
        });
        // Water dammed up at one end.
        pieces.sort_by(|a, b| a.place.x.total_cmp(&b.place.x));
        pieces.truncate(count as usize);
        let liquid = Liquid::new(device, space, NATURE, &pieces, &space.walls(post));
        let floor = Vec3::new(space.size().x, edge, space.size().z);
        let floor = Block { from: Vec3::ZERO, to: floor, color: Vec3::new(0.4, 0.3, 0.2) };
        let balls = Balls::new(device, &liquid, &[floor], size);
        // Near enough for the water to fill much of the picture.
        balls.look(queue, Vec3::new(14.0, 7.0, 17.0), Vec3::new(14.0, 1.0, 5.0), 1.0, 0.62 * NATURE.piece);
        Self { device, queue, liquid, balls, pictures: 0 }
    }

    /// `pictures` in a row, until the card is done with them.
    fn run(&mut self, pictures: u32, moves: bool, draws: bool) -> Duration {
        let start = Instant::now();
        for _ in 0..pictures {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            if moves {
                // It rolls, so that the water never rests.
                let roll = (self.pictures as f32 / 60.0 * 1.2).sin() * 0.35;
                self.liquid
                    .feel(self.queue, Feels { pull: Vec3::new(roll, -1.0, roll / 2.0) * 9.81, ..Default::default() });
                self.liquid.move_on(&mut encoder, STEPS);
                self.pictures += 1;
            }
            if draws {
                self.balls.draw(&mut encoder, self.liquid.count());
            }
            self.queue.submit([encoder.finish()]);
        }
        self.device.poll(PollType::wait_indefinitely()).expect("the card answers");
        start.elapsed()
    }

    /// Milliseconds for a picture: the middle of several measurements, and how far apart those were.
    fn time(&mut self, moves: bool, draws: bool) -> (f32, f32) {
        const LONG: f32 = 0.12;
        let first = self.run(2, moves, draws).as_secs_f32() / 2.0;
        let pictures = ((LONG / first) as u32).clamp(1, 60);
        // The card speeds up when it gets work.
        self.run(pictures, moves, draws);
        let mut times: Vec<f32> =
            (0..7).map(|_| self.run(pictures, moves, draws).as_secs_f32() * 1000.0 / pictures as f32).collect();
        times.sort_by(f32::total_cmp);
        (times[3], times[5] - times[1])
    }

    /// Puts pieces of the same cell side by side. On the processor, only to see what it would bring.
    fn sort(&self) {
        let data = super::read(self.device, self.queue, &self.liquid.pieces, self.liquid.count() as u64 * PIECE as u64);
        let mut pieces: Vec<&[u8]> = data.chunks_exact(PIECE).collect();
        pieces.sort_by_cached_key(|piece| {
            let at = |i: usize| f32::from_ne_bytes(piece[i * 4..][..4].try_into().expect("four bytes"));
            let [x, y, z] = [0, 1, 2].map(|i| (at(i) / CELL) as u32);
            (z, y, x)
        });
        self.queue.write_buffer(&self.liquid.pieces, 0, &pieces.concat());
    }

    /// What is wrong with the pieces, if anything.
    fn trouble(&self) -> Option<String> {
        let (low, high) = (2.0 * CELL - 0.02, self.liquid.space.size() - 2.0 * CELL + 0.02);
        let fine = |p: &Piece| {
            p.place.is_finite() && p.speed.is_finite() && p.place.min_element() > low && p.place.cmplt(high).all()
        };
        let bad = self.liquid.read(self.device, self.queue).iter().filter(|piece| !fine(piece)).count();
        (bad > 0).then(|| format!("WRONG: {bad} pieces are outside the box or nowhere"))
    }
}

/// Each finished line goes to `line`. `size` is the picture's, whose width must be a multiple of 64.
pub fn measure(size: (u32, u32), minutes: f32, mut line: impl FnMut(String)) -> Result<(), String> {
    let start = Instant::now();
    let (device, queue, name) = card()?;
    let space = Space::around(SIZE, CELL);
    line(format!(
        "The liquid alone, {STEPS} steps for a picture, {} cells of {CELL} m, pieces of {} m",
        space.count(),
        NATURE.piece
    ));
    line(format!("graphics: {name}"));
    line(format!("drawn as plain balls at {} x {}", size.0, size.1));
    line("Milliseconds for each picture. Behind each, how much it varied.".into());
    line(format!(
        "{:>8} {:>15} {:>15} {:>15} {:>15} {:>15}",
        "pieces", "move, orderly", "move, mixed up", "move, sorted", "draw", "both"
    ));
    let mut empty = Trial::new(&device, &queue, 1, size);
    let (middle, spread) = empty.time(true, false);
    line(format!("{:>8} {middle:>9.2} ±{spread:>4.2}   (the cells alone)", 1));
    for count in COUNTS {
        let mut trial = Trial::new(&device, &queue, count, size);
        if trial.run(2, true, true) > 2 * TOO_SLOW {
            line(format!("{count:>8} too slow to measure"));
            break;
        }
        let mut times = vec![trial.time(true, false)];
        // Ten seconds of rolling mix the pieces up.
        while trial.pictures < 600 {
            trial.run(10, true, false);
        }
        times.push(trial.time(true, false));
        trial.sort();
        times.push(trial.time(true, false));
        times.push(trial.time(false, true));
        times.push(trial.time(true, true));
        let times: String = times.iter().map(|(middle, spread)| format!(" {middle:>9.2} ±{spread:>4.2}")).collect();
        line(format!("{:>8}{times}", trial.liquid.count()));
        if let Some(trouble) = trial.trouble() {
            line(trouble);
        }
        if start.elapsed().as_secs_f32() > minutes * 60.0 {
            line("The time was over, so larger numbers are missing.".into());
            break;
        }
    }
    Ok(())
}
