//! How long drawing pieces as beads takes on this machine's graphics card, without a window, each pass by itself.

use super::{
    Moment,
    drawer::{Drawer, Spares},
    field::Room,
    handfuls::{Asks, Without},
    stage::{Stage, View},
    tray::{Tray, VIEWS, boxes},
};
use crate::water::liquid::card;
use bevy::math::{UVec2, Vec3};
use std::time::{Duration, Instant};
use wgpu::*;

const BEADS: [u32; 2] = [75_000, 150_000];
/// Seconds after the water starts to come, how many pieces are aboard at two seconds, and the first of the ways. First
/// most is in the air, later most lies.
const TIMES: [(f32, f32, usize); 4] = [(1.1, 10_000.0, 0), (2.0, 10_000.0, 0), (1.1, 15_000.0, 3), (2.0, 15_000.0, 3)];
/// Pieces aboard at two seconds if each is two litres. Smaller ones make more of the same water.
const ABOARD: f32 = 7_100.0;
/// Of steps the beads get to find their places.
const LONG: usize = 12;

type Pass = fn(&Trial, &mut CommandEncoder);
const MOVE: Pass = |trial, encoder| trial.drawer.move_beads(encoder);
const PLATES: Pass = |trial, encoder| trial.drawer.draw_plates(encoder);
const SOFTLY: Pass = |trial, encoder| trial.drawer.draw_softly(encoder);
const SMOOTH: Pass = |trial, encoder| trial.drawer.even_out(encoder);
const COLOR: Pass = |trial, encoder| {
    trial.drawer.copy_scene(encoder);
    trial.stage.color(trial.device, &trial.drawer, encoder);
};
const PASSES: [(&str, &[Pass]); 6] = [
    ("move", &[MOVE]),
    ("plates", &[PLATES]),
    ("softly", &[SOFTLY]),
    ("smooth", &[SMOOTH]),
    ("color", &[COLOR]),
    ("together", &[MOVE, PLATES, SOFTLY, SMOOTH, COLOR]),
];

/// One spare after the other, so that each shows what it brings.
const ALL: Spares = Spares { plates: true, level: true, coarse: 2 };
const WAYS: [(&str, Spares, Without); 5] = [
    ("nothing spared", Spares { plates: false, level: false, ..ALL }, Without { lying: false, hidden: false }),
    ("plates hide", Spares { level: false, ..ALL }, Without { lying: false, hidden: false }),
    ("none inside", Spares { level: false, ..ALL }, Without { lying: false, hidden: true }),
    ("level", ALL, Without { lying: true, hidden: true }),
    ("third of size", Spares { coarse: 3, ..ALL }, Without { lying: true, hidden: true }),
];

struct Trial<'a> {
    device: &'a Device,
    queue: &'a Queue,
    drawer: Drawer,
    stage: &'a Stage,
}

impl Trial<'_> {
    fn run(&self, pictures: u32, passes: &[Pass]) -> Duration {
        let start = Instant::now();
        for _ in 0..pictures {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            passes.iter().for_each(|pass| pass(self, &mut encoder));
            self.queue.submit([encoder.finish()]);
        }
        self.device.poll(PollType::wait_indefinitely()).expect("the card answers");
        start.elapsed()
    }

    /// Milliseconds for a picture: the middle of several measurements, and how far apart those were.
    fn time(&self, passes: &[Pass]) -> (f32, f32) {
        const LONG: f32 = 0.12;
        let first = self.run(2, passes).as_secs_f32() / 2.0;
        let pictures = ((LONG / first) as u32).clamp(1, 200);
        // The card speeds up when it gets work.
        self.run(pictures, passes);
        let mut times: Vec<f32> =
            (0..7).map(|_| self.run(pictures, passes).as_secs_f32() * 1000.0 / pictures as f32).collect();
        times.sort_by(f32::total_cmp);
        (times[3], times[5] - times[1])
    }
}

/// Each finished line goes to `line`. `size` is the picture's.
pub fn measure(size: (u32, u32), minutes: f32, mut line: impl FnMut(String)) -> Result<(), String> {
    let start = Instant::now();
    let size = UVec2::from(size);
    let (device, queue, name) = card()?;
    line("Pieces of water drawn as beads joined to one skin, without a window".into());
    line(format!("graphics: {name}"));
    line(format!(
        "{} x {}, beads and skin at half that, or a third in the last way. The color is a stand-in for the sea's own.",
        size.x, size.y
    ));
    line("Milliseconds for each picture. Behind each, how much it varied. Goal: together at most 2.5.".into());
    line(
        "\"list\" is the processor's part: which piece gets how many beads, and handing everything to the card.".into(),
    );
    line("The ways are one saving after the other, each with those above it. Beads there are at most; fewer if all have as many as they may.".into());
    let heads: String = PASSES.iter().map(|(name, _)| format!(" {name:>12}")).collect();
    line(format!("{:>15} {:>10} {:>7} {:>7} {:>7}{heads} {:>6}", "way", "seen", "seconds", "pieces", "beads", "list"));
    for (when, pieces, first) in TIMES {
        let mut water = Tray::new(2.0 * ABOARD / pieces);
        while water.seconds() < when {
            water.step();
        }
        let moments: Vec<Moment> = (0..LONG).map(|_| water.step()).collect();
        let room = Room::of(&water.tank);
        let slots = moments.iter().flat_map(|moment| &moment.pieces).map(|piece| piece.slot + 1).max().unwrap_or(1);
        for (way, spares, without) in &WAYS[first..] {
            let stage = Stage::new(&device, &queue, &boxes(), size, *spares);
            for (name, eye, at) in VIEWS.into_iter().filter(|(name, ..)| name.starts_with("rail")) {
                let view = View { eye: Vec3::from_array(eye), at: Vec3::from_array(at), lens: 1.05 };
                let mut before = 0;
                for beads in BEADS {
                    if start.elapsed().as_secs_f32() > minutes * 60.0 {
                        line("The time was over, so the rest is missing.".into());
                        return Ok(());
                    }
                    let mut drawer = Drawer::new(&device, &queue, room.clone(), [slots, beads], Stage::LIT, *spares);
                    drawer.stand(&device, stage.around.clone());
                    drawer.look(&queue, view.look(size));
                    let mut lists = Vec::new();
                    let mut count = 0;
                    for moment in &moments {
                        let begin = Instant::now();
                        // Everybody wishes for as many as there may be, so that the number is the one asked for.
                        let (eye, ahead) = (view.eye, view.ahead());
                        let asks = Asks { eye, ahead, without: *without, wishes: 1000.0, room: beads };
                        drawer.take(&queue, moment, &asks);
                        lists.push(begin.elapsed().as_secs_f32() * 1000.0);
                        count = drawer.beads();
                        let mut encoder = device.create_command_encoder(&Default::default());
                        drawer.move_beads(&mut encoder);
                        stage.draw_scene(&device, &drawer, &mut encoder);
                        queue.submit([encoder.finish()]);
                    }
                    // All have as many as they may, so more room brings nothing.
                    if count == before {
                        continue;
                    }
                    before = count;
                    lists.sort_by(f32::total_cmp);
                    let trial = Trial { device: &device, queue: &queue, drawer, stage: &stage };
                    let times: String = PASSES
                        .iter()
                        .map(|(_, passes)| trial.time(passes))
                        .map(|(middle, spread)| format!(" {middle:>6.2} ±{spread:>4.2}"))
                        .collect();
                    let there = moments[LONG - 1].pieces.len();
                    line(format!(
                        "{way:>15} {name:>10} {when:>7} {there:>7} {count:>7}{times} {:>6.2}",
                        lists[LONG / 2]
                    ));
                }
            }
        }
    }
    Ok(())
}
