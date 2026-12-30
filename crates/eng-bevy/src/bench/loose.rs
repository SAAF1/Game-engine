//! How long loose water takes on this machine's processor: [`eng_ocean::pieces`] in a few rolling boxes, by itself,
//! and in whatever a scenario pushes over a sea. The check number behind each line is the same on every machine that runs it.

use bevy::math::{DQuat, DVec3, Vec3};
use eng_ocean::pieces::{Cells, Felt, Kind, Part, Put, Settings, Tank};
use eng_sim::{Loose, Scenario, Sim, SimApi};
use std::path::Path;
use std::time::Instant;

const DT: f32 = 1.0 / 60.0;
/// Steps that nobody times, so that the water is on its way.
const FIRST: u32 = 120;
const STEPS: u32 = 1200;
/// Of all pieces once more, to see whether it stays the same.
const COARSE: Settings = Settings { cell: 0.25, piece: 4000, most: 40_000, rounds: 30, room_rounds: 15, lively: 0.97 };

/// An open box or a closed one, with a block standing in it.
#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    /// Metres of room between the walls.
    size: Vec3,
    open: bool,
    /// Cubic metres.
    water: f32,
}

const TRAY: Scene = Scene { name: "20 m3 in an open tray", size: Vec3::new(8.0, 1.0, 25.0), open: true, water: 20.0 };
const ROOM: Scene = Scene { name: "60 m3 in a closed room", size: Vec3::new(7.0, 3.0, 12.0), open: false, water: 60.0 };

const SMALL: Scene = Scene { name: "5 m3 in a small room", size: Vec3::new(4.0, 2.0, 2.0), open: false, water: 5.0 };
/// Steps in ten minutes, and what [`SMALL`] has to show after them, from a server with an x86 processor.
const LONG: u32 = 36_000;
const SAME: u64 = 0x4d48_501e_735b_2156;

impl Scene {
    fn tank(self, settings: Settings) -> Tank {
        let count = (self.size / settings.cell).round();
        // Walls all around, and above the tray two metres of air that water can leave.
        let above = if self.open { (2.0 / settings.cell).round() as usize } else { 0 };
        let inside = count.to_array().map(|count| count as usize);
        let count = [inside[0] + 2, inside[1] + 2 + above, inside[2] + 2];
        let corner = Vec3::new(-0.5 * count[0] as f32, -1.0, -0.5 * count[2] as f32) * settings.cell;
        let post = |x: usize, z: usize| {
            let near = |at: usize, count: usize| (at as f32 - 0.5 * count as f32).abs() * settings.cell < 0.8;
            near(x, count[0]) && near(z, count[2])
        };
        let mut tank = Tank::new(settings, Cells { count, corner }, |[x, y, z]| {
            let side = x == 0 || z == 0 || x + 1 == count[0] || z + 1 == count[2];
            let low = y <= inside[1];
            if y == 0 || side && low || post(x, z) && low || !self.open && y > inside[1] {
                Kind::Wall
            } else if side || y + 1 == count[1] {
                Kind::Out
            } else {
                Kind::Free
            }
        });
        // Shovelled in until all of it is there, for the post takes none.
        let half = 0.5 * self.size;
        let mut missing = (self.water * 1e6) as u32;
        while missing >= settings.piece {
            let place = Vec3::new(0.0, half.y, 0.0);
            missing -= tank.put(&Put { place, half, speed: Vec3::ZERO, amount: missing, air: 0.0, over: 0.0 });
        }
        tank
    }
}

/// It rolls 15 degrees to either side every seven seconds and pitches a little. Without a sine, which differs by machine.
fn felt(step: u32) -> Felt {
    let swing = |long: u32| {
        let at = (step % long) as f64 / long as f64 * 4.0;
        // Parabolas, and how fast they change for each step.
        let (sign, at) = if at < 2.0 { (1.0, at) } else { (-1.0, at - 2.0) };
        [sign * at * (2.0 - at), sign * (2.0 - 2.0 * at) * 4.0 / long as f64 * 60.0]
    };
    let ([roll, rolls], [pitch, pitches]) = (swing(420), swing(300));
    let (roll, pitch) = (roll * 0.26, pitch * 0.07);
    let rotation = DQuat::from_xyzw(0.5 * pitch, 0.0, 0.5 * roll, 1.0).normalize();
    Felt { turns: DVec3::new(0.07 * pitches, 0.0, 0.26 * rolls), ..Felt::still(rotation) }
}

/// Milliseconds of each step in its three parts.
fn run(tank: &mut Tank) -> Vec<[f32; 3]> {
    for step in 0..FIRST {
        tank.step(&felt(step), DT);
    }
    (FIRST..FIRST + STEPS)
        .map(|step| {
            let mut times = [0.0; 3];
            let mut last = Instant::now();
            tank.step_in_parts(&felt(step), DT, |part| {
                let now = Instant::now();
                let part = match part {
                    Part::Give => 0,
                    Part::Press => 1,
                    Part::Take => 2,
                };
                times[part] = (now - last).as_secs_f32() * 1000.0;
                last = now;
            });
            times
        })
        .collect()
}

fn report(name: &str, tank: &Tank, times: &[[f32; 3]]) -> String {
    let mean = |of: &dyn Fn(&[f32; 3]) -> f32| times.iter().map(of).sum::<f32>() / times.len() as f32;
    let mut whole: Vec<f32> = times.iter().map(|times| times.iter().sum()).collect();
    whole.sort_by(f32::total_cmp);
    let parts = [0, 1, 2].map(|part| mean(&|times| times[part]));
    format!(
        "{name:<44} {:>7} {:>7} {:>6.2} {:>6.2} {:>6.2} {:>6.2} {:>6.2} {:>6.2}  {:016x}",
        tank.pieces().len(),
        tank.full(),
        mean(&|times| times.iter().sum()),
        whole[whole.len() * 99 / 100],
        whole[whole.len() - 1],
        parts[0],
        parts[1],
        parts[2],
        tank.check(),
    )
}

/// Ten minutes in a row, where the smallest difference between two machines has grown into another sea.
fn long() -> String {
    let start = Instant::now();
    let mut tank = SMALL.tank(Settings::default());
    (0..LONG).for_each(|step| tank.step(&felt(step), DT));
    let (check, took) = (tank.check(), start.elapsed().as_secs_f32());
    let same = if check == SAME { "the same" } else { "NOT THE SAME" };
    format!("Ten minutes of {} in {took:.0} s: check number {check:016x}, {same} as on a server.", SMALL.name)
}

/// Steps of the scenario, 90 seconds of it.
const AT_SEA: u32 = 5400;

/// The whole simulation of `scenario` without loose water and with it, in everything that has a push and a model.
fn at_sea(scenario: &Path, line: &mut impl FnMut(String)) -> Result<(), String> {
    let mut scene = Scenario::load(scenario).map_err(|e| e.to_string())?;
    let name = scenario.file_name().unwrap_or_default().to_string_lossy().replace(".scenario.ron", "");
    // Beside it, for the names of files in it count from there.
    let copy = scenario.with_file_name(format!("{name}.loose.scenario.ron"));
    line(format!("The whole simulation of {name}, {AT_SEA} steps:"));
    for (loose, what) in [(None, "without loose water"), (Some(Loose::default()), "with it")] {
        let holds = scene.objects.iter_mut().filter(|object| object.push.is_some() && object.model.is_some());
        holds.for_each(|object| object.loose.clone_from(&loose));
        let text = ron::to_string(&scene).map_err(|e| e.to_string())?;
        std::fs::write(&copy, text).map_err(|e| format!("{}: {e}", copy.display()))?;
        let sim = Sim::load(&copy).map_err(|e| e.to_string());
        let _ = std::fs::remove_file(&copy);
        let mut sim = sim?;
        let (mut times, mut pieces, mut most) = (Vec::new(), 0, 0);
        for _ in 0..AT_SEA {
            let start = Instant::now();
            sim.step().map_err(|e| e.to_string())?;
            times.push(start.elapsed().as_secs_f32() * 1000.0);
            let now = scene.objects.iter().filter_map(|object| sim.loose(&object.name));
            let now: usize = now.map(|tank| tank.pieces().len()).sum();
            (pieces, most) = (pieces + now, most.max(now));
        }
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        times.sort_by(f32::total_cmp);
        let (slow, worst) = (times[times.len() * 99 / 100], times[times.len() - 1]);
        let tanks = scene.objects.iter().filter_map(|object| sim.loose(&object.name));
        let check = tanks.fold(0, |all: u64, tank| all.rotate_left(1) ^ tank.check());
        let pieces = pieces / times.len();
        line(format!(
            "  {what}: {mean:.2} ms a step, 1 % take {slow:.2}, worst {worst:.2}, {pieces} pieces, at most {most}, {check:016x}"
        ));
    }
    Ok(())
}

/// Each finished line goes to `line`.
pub fn measure(minutes: f32, scenario: &Path, mut line: impl FnMut(String)) {
    let start = Instant::now();
    line(format!("Loose water on the processor, {STEPS} steps of a sixtieth of a second each. Milliseconds a step."));
    line(format!("processor: {} {}", std::env::consts::OS, std::env::consts::ARCH));
    line(long());
    if let Err(problem) = at_sea(scenario, &mut line) {
        line(problem);
    }
    line(format!(
        "{:<44} {:>7} {:>7} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}  check number",
        "", "pieces", "full", "all", "1 %", "worst", "give", "press", "take"
    ));
    for (settings, size) in [(Settings::default(), "0.2 m, 2 l"), (COARSE, "0.25 m, 4 l")] {
        for (scene, boxes) in [(TRAY, 1), (ROOM, 1), (TRAY, 4), (ROOM, 4)] {
            if start.elapsed().as_secs_f32() > minutes * 60.0 {
                return line("The time was over, so some lines are missing.".into());
            }
            let tanks: Vec<_> = std::thread::scope(|scope| {
                let one = || {
                    let mut tank = scene.tank(settings);
                    let times = run(&mut tank);
                    (tank, times)
                };
                let threads: Vec<_> = (0..boxes).map(|_| scope.spawn(one)).collect();
                threads.into_iter().map(|thread| thread.join().expect("the water runs")).collect()
            });
            // All of them do the same. The slowest is the one to wait for.
            let sum = |times: &[[f32; 3]]| times.iter().flatten().sum::<f32>();
            let (tank, times) = tanks.iter().max_by(|a, b| sum(&a.1).total_cmp(&sum(&b.1))).expect("at least one");
            let many = if boxes > 1 { format!(", {boxes} at once") } else { String::new() };
            line(report(&format!("{size}: {}{many}", scene.name), tank, times));
        }
    }
}
