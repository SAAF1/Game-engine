//! How long drawing pieces as beads takes on this machine's graphics card, without a window, each pass by itself.

use super::{
    Moment,
    drawer::{Drawer, Room, View},
    handfuls::handfuls,
    stand_in::{StandIn, VIEWS, boxes},
};
use crate::water::liquid::card;
use bevy::math::Vec3;
use std::time::{Duration, Instant};
use wgpu::*;

/// Of pieces, and of beads for each of those.
const PIECES: [u32; 2] = [10_000, 15_000];
const BEADS: [u32; 2] = [75_000, 150_000];
/// Seconds after the water starts to come: much is in the air, much lies.
const WHEN: f32 = 2.0;
/// Pieces aboard at that time if each is two litres. Smaller ones make more of the same water.
const ABOARD: f32 = 7_100.0;
/// Of steps the beads get to find their places.
const LONG: usize = 12;

type Pass = fn(&Drawer, &mut CommandEncoder);
const PASSES: [(&str, &[Pass]); 5] = [
    ("move", &[Drawer::move_beads]),
    ("draw", &[Drawer::draw_beads]),
    ("smooth", &[Drawer::even_out]),
    ("color", &[Drawer::color]),
    ("together", &[Drawer::move_beads, Drawer::draw_beads, Drawer::even_out, Drawer::color]),
];

struct Trial<'a> {
    device: &'a Device,
    queue: &'a Queue,
    drawer: Drawer,
}

impl Trial<'_> {
    fn run(&self, pictures: u32, passes: &[Pass]) -> Duration {
        let start = Instant::now();
        for _ in 0..pictures {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            passes.iter().for_each(|pass| pass(&self.drawer, &mut encoder));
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
    let (device, queue, name) = card()?;
    line("Pieces of water drawn as beads joined to one skin, without a window".into());
    line(format!("graphics: {name}"));
    line(format!("{} x {}, beads and skin at half that. The color is a stand-in for the sea's own.", size.0, size.1));
    line("Milliseconds for each picture. Behind each, how much it varied. Goal: together at most 2.5.".into());
    line(
        "\"list\" is the processor's part: which piece gets how many beads, and handing everything to the card.".into(),
    );
    let heads: String = PASSES.iter().map(|(name, _)| format!(" {name:>14}")).collect();
    line(format!("{:>10} {:>7} {:>7}{heads} {:>7}", "seen", "pieces", "beads", "list"));
    for pieces in PIECES {
        let mut water = StandIn::new(2.0 * ABOARD / pieces as f32);
        while water.seconds() < WHEN {
            water.step();
        }
        let moments: Vec<Moment> = (0..LONG).map(|_| water.step()).collect();
        let solid = water.solid.clone();
        let room = Room { cells: water.cells(), cell: water.cell(), solid: &solid };
        let slots = moments.iter().flat_map(|moment| &moment.pieces).map(|piece| piece.slot + 1).max().unwrap_or(1);
        for (name, eye, at) in VIEWS.into_iter().filter(|(name, ..)| name.starts_with("rail")) {
            let view = View { eye: Vec3::from_array(eye), at: Vec3::from_array(at), lens: 1.05 };
            for beads in BEADS {
                if start.elapsed().as_secs_f32() > minutes * 60.0 {
                    line("The time was over, so the rest is missing.".into());
                    return Ok(());
                }
                let mut drawer = Drawer::new(&device, &queue, &room, slots, beads, &boxes(), size);
                drawer.look(&queue, view);
                let mut lists = Vec::new();
                let mut count = 0;
                for moment in &moments {
                    let begin = Instant::now();
                    // Everybody wishes for as many as there may be, so that the number is the one asked for.
                    let list = handfuls(&moment.pieces, view, 1000.0, beads);
                    drawer.take(&queue, moment, &list);
                    lists.push(begin.elapsed().as_secs_f32() * 1000.0);
                    count = list.len() * 4;
                    let mut encoder = device.create_command_encoder(&Default::default());
                    drawer.move_beads(&mut encoder);
                    drawer.draw_scene(&mut encoder);
                    queue.submit([encoder.finish()]);
                }
                lists.sort_by(f32::total_cmp);
                let trial = Trial { device: &device, queue: &queue, drawer };
                let times: String = PASSES
                    .iter()
                    .map(|(_, passes)| trial.time(passes))
                    .map(|(middle, spread)| format!(" {middle:>8.2} ±{spread:>4.2}"))
                    .collect();
                let there = moments[LONG - 1].pieces.len();
                line(format!("{name:>10} {there:>7} {count:>7}{times} {:>7.2}", lists[LONG / 2]));
            }
        }
    }
    Ok(())
}
