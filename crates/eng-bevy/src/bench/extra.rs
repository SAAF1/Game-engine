//! The dearest camera again, in Medium, with one thing changed at a time. Each change is one line of the report.
//! Whatever goes wrong with one of them only costs that line.

use super::*;
use crate::{
    look::Without, scene::SceneCamera, shaders::ShaderProblems, surface::ConstantNoise, water::KeepEveryPixel,
};

/// The one with the most work, in `benchmark.scenario.ron`. Other scenarios use their first.
const CAMERA: &str = "deck";
const SIZE: (u32, u32) = (1920, 1080);
const SETTLE: f32 = 1.0;
const FRAMES_SECONDS: f32 = 4.0;
const CARD_SECONDS: f32 = 2.5;
/// Seconds. A window hidden for this long won't come back, and the cameras are measured already.
const LONGEST_HIDDEN: f32 = 60.0;
/// No change is started later than this many seconds after the first camera.
const LONGEST_RUN: f32 = 220.0;

struct Change {
    name: &'static str,
    size: (u32, u32),
    without: Without,
    sea_keeps_pixels: bool,
    constant_noise: bool,
}

/// The most important first, because the time may run out.
/// `surfaces`: whether the scene has any with worn planks and dirt. Such a scene comes after the plain one, which has
/// shown already what the effects cost.
fn changes(surfaces: bool) -> Vec<Change> {
    let all = Without::default();
    let change = |name, without| Change { name, size: SIZE, without, sea_keeps_pixels: false, constant_noise: false };
    let first = change("1920 x 1080", all);
    let large = Change { size: (2560, 1600), ..change("2560 x 1600", all) };
    // If this differs from the first, the machine got slower or faster meanwhile.
    let again = change("like the first again", all);
    if surfaces {
        let plain = Change { constant_noise: true, ..change("surfaces without their noise", all) };
        return vec![first, large, plain, change("without shadows", Without { shadows: true, ..all }), again];
    }
    vec![
        first,
        large,
        change("without corner shading (SSAO)", Without { occlusion: true, ..all }),
        change("without smooth edges (SMAA)", Without { smoothing: true, ..all }),
        change("without sky light", Without { sky_light: true, ..all }),
        change("without shadows", Without { shadows: true, ..all }),
        Change { sea_keeps_pixels: true, ..change("sea without discard", all) },
        again,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// Decides whether there is time for another.
    Next,
    /// [`switch`] does it at the start of the next frame.
    Switch,
    Settle,
    /// Whole frames.
    Frames,
    /// The graphics card's work.
    Card,
}

/// While this exists, the cameras are done.
#[derive(Resource)]
pub(super) struct Extra {
    camera: Option<String>,
    changes: Vec<Change>,
    current: usize,
    step: Step,
    /// Since this step began.
    elapsed: f32,
    /// Since the last hitch or change of size.
    calm: f32,
    steady: bool,
    frames: Vec<f32>,
    size: (u32, u32),
    restarts: usize,
    /// The first one's frame and card times.
    first: Option<(f32, Option<f32>)>,
}

impl Extra {
    pub(super) fn new(cameras: &[&str], surfaces: bool) -> Self {
        let camera = cameras.iter().find(|name| **name == CAMERA).or(cameras.first());
        Self {
            camera: camera.map(|name| name.to_string()),
            changes: changes(surfaces),
            current: 0,
            step: Step::Next,
            elapsed: 0.0,
            calm: 0.0,
            steady: true,
            frames: Vec::new(),
            size: SIZE,
            restarts: 0,
            first: None,
        }
    }

    fn go(&mut self, step: Step) {
        (self.step, self.elapsed) = (step, 0.0);
        if step == Step::Settle {
            self.calm = 0.0;
            self.frames.clear();
        }
    }
}

pub(super) struct ExtraPlugin;

impl Plugin for ExtraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, switch.run_if(resource_exists::<Extra>))
            .add_systems(Update, measure.before(SceneSet::Camera).run_if(resource_exists::<Extra>));
    }
}

/// Before `look` runs, so that not one frame is drawn half changed.
#[allow(clippy::too_many_arguments)]
fn switch(
    mut extra: ResMut<Extra>,
    mut look: ResMut<Look>,
    mut without: ResMut<Without>,
    (mut water, mut noise): (ResMut<KeepEveryPixel>, ResMut<ConstantNoise>),
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    cameras: Query<Entity, With<SceneCamera>>,
    mut commands: Commands,
) {
    if extra.step != Step::Switch {
        return;
    }
    let Some(change) = extra.changes.get(extra.current) else { return };
    look.set_if_neq(Look { quality: Quality::Medium, ..*look });
    without.set_if_neq(change.without);
    water.set_if_neq(KeepEveryPixel(change.sea_keeps_pixels));
    noise.set_if_neq(ConstantNoise(change.constant_noise));
    if (window.physical_width(), window.physical_height()) != change.size {
        window.resolution.set_physical_resolution(change.size.0, change.size.1);
    }
    if let Some(camera) = &extra.camera {
        commands.insert_resource(ActiveCamera(camera.clone()));
    }
    // A camera is only dressed when it is new.
    cameras.iter().for_each(|camera| commands.entity(camera).despawn());
    commands.spawn((SceneCamera, Camera3d::default()));
    extra.restarts = 0;
    extra.go(Step::Settle);
}

#[allow(clippy::too_many_arguments)]
fn measure(
    mut extra: ResMut<Extra>,
    mut bench: ResMut<Bench>,
    time: Res<Time<Real>>,
    gpu: Res<GpuTimes>,
    shown: Res<Shown>,
    mut occluded: MessageReader<WindowOccluded>,
    window: Single<&Window, With<PrimaryWindow>>,
    problems: Res<ShaderProblems>,
    mut exit: MessageWriter<AppExit>,
) {
    let (extra, bench) = (&mut *extra, &mut *bench);
    let frame = time.delta_secs().max(f32::EPSILON);
    bench.running += frame;
    let occluded = occluded.read().last().map(|now| now.occluded);
    let hidden = bench.watch.look(shown.0.load(Ordering::Relaxed), occluded, frame);
    if extra.step == Step::Next {
        if extra.current == 0 {
            let camera = extra.camera.as_deref().unwrap_or("none");
            let text = format!("\ncamera {camera} again, in Medium. Each line changes one thing against the first:\n");
            bench.add(&text);
        }
        if let Some(why) = (bench.running > LONGEST_RUN).then_some("to keep this short") {
            leave_out_the_rest(extra, bench, why);
        }
        if extra.current >= extra.changes.len() {
            exit.write(bench.finish());
        }
        extra.go(Step::Switch);
        return;
    }
    if hidden {
        let before = bench.watch.hidden;
        bench.watch.hidden += frame;
        if before < TELL_HIDDEN && bench.watch.hidden >= TELL_HIDDEN {
            println!("The window can't be seen. Bring it to the front: this line will be measured again.");
        }
        if bench.watch.hidden > LONGEST_HIDDEN {
            leave_out_the_rest(extra, bench, "because the window stayed hidden");
        }
        return;
    }
    let size = (window.physical_width(), window.physical_height());
    let resized = std::mem::replace(&mut extra.size, size) != size;
    let was_hidden = std::mem::take(&mut bench.watch.hidden) > 0.0;
    // A new size is what the first step waits for.
    if was_hidden || (resized && extra.step != Step::Settle) {
        gpu.measure(false);
        extra.restarts += 1;
        if extra.restarts > MOST_RESTARTS {
            end(extra, bench, GAVE_UP);
        } else {
            extra.go(Step::Settle);
        }
        return;
    }
    extra.elapsed += frame;
    match extra.step {
        Step::Next | Step::Switch => {}
        Step::Settle => {
            extra.calm += frame;
            // Bevy leaves things out of the picture while their shaders are being prepared.
            if frame > HITCH || resized || !problems.list().is_empty() {
                extra.calm = 0.0;
            }
            extra.steady = extra.calm >= SETTLE;
            if !extra.steady && extra.elapsed < LONGEST_SETTLE {
                return;
            }
            let broken = problems.list();
            if broken.is_empty() {
                extra.go(Step::Frames);
            } else {
                eprintln!("{}", broken.join("\n"));
                end(extra, bench, "SKIPPED, a shader doesn't work here");
            }
        }
        Step::Frames => {
            extra.frames.push(frame * 1000.0);
            if extra.elapsed < FRAMES_SECONDS {
                return;
            }
            if gpu.supported() {
                gpu.measure(true);
                extra.go(Step::Card);
            } else {
                let line = describe(extra, None, false, bench.rate);
                end(extra, bench, &line);
            }
        }
        Step::Card => {
            let enough = extra.elapsed >= CARD_SECONDS && gpu.count() >= FEWEST_PICTURES;
            if !enough && extra.elapsed < LONGEST_PARTS {
                return;
            }
            let (times, _) = gpu.take();
            gpu.measure(false);
            let line = describe(extra, middles(&times), true, bench.rate);
            end(extra, bench, &line);
        }
    }
}

/// Writes the line of the current change and goes on to the next.
fn end(extra: &mut Extra, bench: &mut Bench, line: &str) {
    bench.add(&format!("  {}: {line}\n", extra.changes[extra.current].name));
    extra.current += 1;
    extra.go(Step::Next);
}

fn leave_out_the_rest(extra: &mut Extra, bench: &mut Bench, why: &str) {
    while extra.current < extra.changes.len() {
        end(extra, bench, &format!("SKIPPED, {why}"));
    }
}

/// `card` is the time of each part and of the whole.
fn describe(extra: &mut Extra, card: Option<([f32; PARTS.len()], f32)>, timer: bool, rate: Option<f32>) -> String {
    extra.frames.sort_by(f32::total_cmp);
    let frame = share(&extra.frames, 0.5);
    let whole = card.map(|(_, whole)| whole);
    let mut text = format!("frame {frame:.1} ms");
    if let Some((first, _)) = extra.first {
        write!(text, " ({:+.1})", frame - first).unwrap();
    }
    if let Some((parts, whole)) = card {
        write!(text, ", graphics card {whole:.2} ms").unwrap();
        if let Some((_, Some(first))) = extra.first {
            write!(text, " ({:+.2})", whole - first).unwrap();
        }
        let parts: Vec<_> = parts.iter().map(|part| format!("{part:.2}")).collect();
        write!(text, ", its parts {}", parts.join(" ")).unwrap();
    } else if timer {
        text += ", graphics card NOT MEASURED";
    }
    let (wide, high) = extra.size;
    if extra.size != extra.changes[extra.current].size {
        write!(text, ". Really {wide} x {high}, the window didn't fit").unwrap();
    }
    if !extra.steady {
        text += ". Never got steady";
    }
    if let Some(rate) = rate.filter(|&rate| held_back(frame, rate)) {
        write!(text, ". Maybe held back by the screen's {rate:.0} Hz").unwrap();
    }
    if extra.current == 0 {
        extra.first = Some((frame, whole));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra() -> Extra {
        Extra { frames: vec![9.0, 10.0, 90.0], ..Extra::new(&["water", "deck"], false) }
    }

    #[test]
    fn each_line_is_compared_with_the_first() {
        let mut extra = extra();
        let first = describe(&mut extra, Some(([1.0; PARTS.len()], 5.0)), true, None);
        assert_eq!(first, "frame 10.0 ms, graphics card 5.00 ms, its parts 1.00 1.00 1.00 1.00 1.00");
        (extra.current, extra.frames, extra.size) = (1, vec![30.0], (2560, 1500));
        let second = describe(&mut extra, Some(([2.0; PARTS.len()], 10.0)), true, None);
        let parts = "2.00 2.00 2.00 2.00 2.00";
        let line = format!("frame 30.0 ms (+20.0), graphics card 10.00 ms (+5.00), its parts {parts}");
        assert_eq!(second, format!("{line}. Really 2560 x 1500, the window didn't fit"));
    }

    #[test]
    fn a_first_line_without_times_leaves_nothing_to_compare_with() {
        let mut extra = extra();
        extra.current = 2;
        assert_eq!(describe(&mut extra, None, false, None), "frame 10.0 ms");
        assert_eq!(describe(&mut extra, None, true, Some(100.0)).matches("NOT MEASURED").count(), 1);
    }

    #[test]
    fn every_change_changes_one_thing() {
        for changes in [changes(false), changes(true)] {
            let (first, rest) = (&changes[0], &changes[1..changes.len() - 1]);
            for change in rest {
                let Without { shadows, occlusion, smoothing, glow, sky_light } = change.without;
                let switches =
                    [shadows, occlusion, smoothing, glow, sky_light, change.sea_keeps_pixels, change.constant_noise];
                let changed = switches.iter().filter(|on| **on).count() + (change.size != first.size) as usize;
                assert_eq!(changed, 1, "{}", change.name);
            }
        }
    }
}
