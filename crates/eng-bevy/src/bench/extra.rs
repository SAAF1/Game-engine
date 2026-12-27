//! The dearest camera again, in Medium, with one thing changed at a time. Each change is one line of the report.
//! Whatever goes wrong with one of them only costs that line.

use super::*;
use crate::{
    cinema::{Cinema, DrawnShare, Occlusion},
    look::Without,
    models::WithoutCoarsest,
    scene::{SceneCamera, Thing},
    shaders::ShaderProblems,
    surface::SurfaceNoise,
    water::{KeepEveryPixel, SeaWork, WaterMirror},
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
/// In a list of costs every change is measured several times, so each time may be short. On a machine that never gets
/// steady, waiting longer wouldn't help.
const COSTS_FRAMES_SECONDS: f32 = 2.0;
const COSTS_CARD_SECONDS: f32 = 1.5;
const COSTS_LONGEST_SETTLE: f32 = 4.0;

struct Change {
    name: &'static str,
    size: (u32, u32),
    without: Without,
    sea_keeps_pixels: bool,
    sea: SeaWork,
    surface_noise: SurfaceNoise,
    /// How many of the people are drawn. All of them if `None`.
    people: Option<usize>,
    without_coarsest: usize,
    share: f32,
    /// Three directions of corner shading in every picture, instead of one.
    shaded_at_once: bool,
    /// `None` leaves it as the program was started.
    mirror: Option<bool>,
    without_sea: bool,
}

/// The most important first, because the time may run out.
/// What a scene holds decides what is worth switching. The plain scene shows what the effects cost, one with worn
/// surfaces what those cost, and one with modelled people what they cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Plain,
    Surfaces,
    People,
    /// What each effect costs, at this size. See [`super::Costs`].
    Costs(Costs),
}

fn changes(kind: Kind) -> Vec<Change> {
    let all = Without::default();
    let change = |name, without| Change {
        name,
        size: SIZE,
        without,
        sea_keeps_pixels: false,
        sea: SeaWork::default(),
        surface_noise: SurfaceNoise::Stored,
        people: None,
        without_coarsest: 0,
        share: 1.0,
        shaded_at_once: false,
        mirror: None,
        without_sea: false,
    };
    if let Kind::Costs(Costs { size, only, .. }) = kind {
        let mut lines: Vec<_> = costs(size).into_iter().map(|part| part(change("", all))).collect();
        let first = lines.remove(0);
        lines.retain(|line| only.split(',').any(|word| line.name.contains(word.trim())));
        lines.insert(0, first);
        return lines;
    }
    let first = change("1920 x 1080", all);
    let large = Change { size: (2560, 1600), ..change("2560 x 1600", all) };
    // If this differs from the first, the machine got slower or faster meanwhile.
    let again = change("like the first again", all);
    if kind == Kind::People {
        let one = Change { people: Some(1), ..change("with one of the people in the picture", all) };
        let none = Change {
            people: Some(0),
            ..change("without people in the picture (they still move, and keep their close-up shadow map)", all)
        };
        return vec![first, large, none, one, again];
    }
    if kind == Kind::Surfaces {
        let plain = Change { surface_noise: SurfaceNoise::Constant, ..change("surfaces without their noise", all) };
        return vec![first, large, plain, change("without shadows", Without { shadows: true, ..all }), again];
    }
    vec![
        first,
        large,
        change("without corner shading (SSAO) and without the depth pass it needs", Without { occlusion: true, ..all }),
        change("without smooth edges (SMAA)", Without { smoothing: true, ..all }),
        change("without sky light", Without { sky_light: true, ..all }),
        change("without shadows", Without { shadows: true, ..all }),
        Change { sea_keeps_pixels: true, ..change("sea without discard", all) },
        again,
    ]
}

/// How many lines a list of costs has, without the first.
pub(super) fn cost_count(costs: Costs) -> usize {
    changes(Kind::Costs(costs)).len() - 1
}

/// The first is what every other one is compared with.
fn costs(size: (u32, u32)) -> Vec<Box<dyn Fn(Change) -> Change>> {
    let all = Without::default();
    let line = |name: &'static str, change: fn(&mut Change)| -> Box<dyn Fn(Change) -> Change> {
        Box::new(move |mut plain| {
            (plain.name, plain.size, plain.mirror) = (name, size, Some(true));
            plain.without = all;
            change(&mut plain);
            plain
        })
    };
    vec![
        line("everything", |_| {}),
        line("sea", |change| change.without_sea = true),
        line("working out the waves", |change| change.sea.frozen = true),
        line("following rays to the sea only once (below zero is what that saves)", |change| {
            change.sea.traced_twice = true;
        }),
        line("keeping the waves from picture to picture (below zero is what that saves)", |change| {
            change.sea.added_up = true;
        }),
        line("near a shore, reading the waves instead of adding them up for each pixel (the same)", |change| {
            change.sea.added_up_per_pixel = true;
        }),
        line("mirror", |change| change.mirror = Some(false)),
        line("corner shading", |change| change.without.occlusion = true),
        line("corner shading in one direction per picture (below zero is what that saves)", |change| {
            change.shaded_at_once = true;
        }),
        line("surface noise", |change| change.surface_noise = SurfaceNoise::Constant),
        line("reading surface noise instead of working it out (below zero is what that saves)", |change| {
            change.surface_noise = SurfaceNoise::WorkedOut;
        }),
        line("haze and drizzle", |change| change.without.haze = true),
        line("smoothing", |change| change.without.smoothing = true),
        line("shadows", |change| change.without.shadows = true),
        line("glow", |change| change.without.glow = true),
        line("sharpness and grain", |change| change.without.finish = true),
        line("people", |change| change.people = Some(0)),
        line("small things' coarsest detail level (below zero is what that saves)", |change| {
            change.without_coarsest = 1
        }),
        line("small things' two coarsest detail levels (the same)", |change| change.without_coarsest = 2),
        line("three quarters of all pixels", |change| {
            change.size = (change.size.0 / 2, change.size.1 / 2);
        }),
        line("drawing at two thirds and building the picture up", |change| change.share = 2.0 / 3.0),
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
    /// Frames since this step began.
    pictures: usize,
    steady: bool,
    frames: Vec<f32>,
    size: (u32, u32),
    restarts: usize,
    /// The first one's frame and card times.
    first: Option<(f32, Option<f32>)>,
    costs: Option<Costs>,
    /// What was measured of each change, in the order it happened. `None` where it failed.
    rounds: Vec<(usize, Option<Cost>)>,
}

impl Extra {
    pub(super) fn new(cameras: &[&str], kind: Kind) -> Self {
        let camera = cameras.iter().find(|name| **name == CAMERA).or(cameras.first());
        Self {
            camera: camera.map(|name| name.to_string()),
            changes: changes(kind),
            current: 0,
            step: Step::Next,
            elapsed: 0.0,
            calm: 0.0,
            pictures: 0,
            steady: true,
            frames: Vec::new(),
            size: SIZE,
            restarts: 0,
            first: None,
            costs: None,
            rounds: Vec::new(),
        }
    }

    pub(super) fn costs(cameras: &[&str], costs: Costs) -> Self {
        Self { costs: Some(costs), size: costs.size, ..Self::new(cameras, Kind::Costs(costs)) }
    }

    fn go(&mut self, step: Step) {
        (self.step, self.elapsed, self.pictures) = (step, 0.0, 0);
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
    (mut water, mut work, mut noise): (ResMut<KeepEveryPixel>, ResMut<SeaWork>, ResMut<SurfaceNoise>),
    (mut share, mut mirror, mut coarsest): (ResMut<DrawnShare>, ResMut<WaterMirror>, ResMut<WithoutCoarsest>),
    (sea, cinema): (Query<Entity, Sea>, Option<ResMut<Cinema>>),
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    cameras: Query<Entity, With<SceneCamera>>,
    mut things: Query<(&Thing, &mut Visibility)>,
    mut commands: Commands,
) {
    if extra.step != Step::Switch {
        return;
    }
    let Some(change) = extra.changes.get(extra.current) else { return };
    look.set_if_neq(Look { quality: Quality::Medium, ..*look });
    without.set_if_neq(change.without);
    water.set_if_neq(KeepEveryPixel(change.sea_keeps_pixels));
    work.set_if_neq(change.sea);
    noise.set_if_neq(change.surface_noise);
    share.set_if_neq(DrawnShare(change.share));
    coarsest.set_if_neq(WithoutCoarsest(change.without_coarsest));
    if let Some(on) = change.mirror
        && mirror.0 != on
    {
        mirror.0 = on;
    }
    if let Some(mut cinema) = cinema.filter(|_| extra.costs.is_some()) {
        // The sky and the rest of the look stay as they are.
        let shading = if change.shaded_at_once { Occlusion::High } else { Occlusion::OverFrames };
        cinema.bypass_change_detection().shade_corners(shading);
    }
    // See `super::measure`.
    for sea in &sea {
        commands.entity(sea).insert(RenderLayers::layer(if change.without_sea { 31 } else { 0 }));
    }
    if (window.physical_width(), window.physical_height()) != change.size {
        window.resolution.set_physical_resolution(change.size.0, change.size.1);
    }
    let people = things.iter_mut().filter(|(thing, _)| matches!(thing, Thing::Character(_)));
    for (i, (_, mut visibility)) in people.enumerate() {
        let shown = change.people.is_none_or(|most| i < most);
        visibility.set_if_neq(if shown { Visibility::default() } else { Visibility::Hidden });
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
            if let Some(costs) = extra.costs {
                if extra.rounds.is_empty() {
                    let (wide, high) = costs.size;
                    bench.add(&format!("\ncamera {camera}, everything on, {wide} x {high}. What each part costs:\n"));
                }
            } else {
                let text =
                    format!("\ncamera {camera} again, in Medium. Each line changes one thing against the first:\n");
                bench.add(&text);
            }
        }
        if extra.costs.is_some_and(|costs| costs.done(&extra.rounds, bench.running)) {
            bench.add(&table(extra));
            exit.write(bench.finish());
            return;
        }
        if let Some(why) = (extra.costs.is_none() && bench.running > LONGEST_RUN).then_some("to keep this short") {
            leave_out_the_rest(extra, bench, why);
        }
        if extra.current >= extra.changes.len() {
            exit.write(bench.finish());
        }
        extra.go(Step::Switch);
        return;
    }
    if hidden {
        if bench.watch.hide(frame) {
            println!("The window can't be seen. Bring it to the front: this line will be measured again.");
        }
        if bench.watch.hidden > LONGEST_HIDDEN {
            leave_out_the_rest(extra, bench, "because the window stayed hidden");
        }
        return;
    }
    let size = (window.physical_width(), window.physical_height());
    let resized = std::mem::replace(&mut extra.size, size) != size;
    let was_hidden = bench.watch.show();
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
    extra.pictures += 1;
    match extra.step {
        Step::Next | Step::Switch => {}
        Step::Settle => {
            extra.calm += frame;
            let broken = problems.list();
            let unprepared = !broken.is_empty() || extra.pictures < FEWEST_BEFORE;
            if frame > HITCH || resized || unprepared {
                extra.calm = 0.0;
            }
            extra.steady = extra.calm >= SETTLE;
            let longest = match extra.costs {
                _ if unprepared => LONGEST_SHADERS,
                Some(_) => COSTS_LONGEST_SETTLE,
                None => LONGEST_SETTLE,
            };
            if !extra.steady && extra.elapsed < longest {
                return;
            }
            if broken.is_empty() {
                extra.go(Step::Frames);
            } else {
                not_ready(extra, bench, &broken);
            }
        }
        Step::Frames => {
            extra.frames.push(frame * 1000.0);
            if extra.elapsed < if extra.costs.is_some() { COSTS_FRAMES_SECONDS } else { FRAMES_SECONDS } {
                return;
            }
            if gpu.supported() {
                gpu.measure(true);
                extra.go(Step::Card);
            } else {
                finish(extra, bench, None, false, &problems.list());
            }
        }
        Step::Card => {
            let seconds = if extra.costs.is_some() { COSTS_CARD_SECONDS } else { CARD_SECONDS };
            let enough = extra.elapsed >= seconds && gpu.count() >= FEWEST_PICTURES;
            if !enough && extra.elapsed < LONGEST_PARTS {
                return;
            }
            let (times, _) = gpu.take();
            gpu.measure(false);
            finish(extra, bench, middles(&times), true, &problems.list());
        }
    }
}

type Card = Option<([f32; PARTS.len()], f32)>;

/// Asks for the shaders again, because one can also be missing later.
fn finish(extra: &mut Extra, bench: &mut Bench, card: Card, timer: bool, broken: &[String]) {
    if !broken.is_empty() {
        return not_ready(extra, bench, broken);
    }
    if extra.costs.is_some() {
        extra.frames.sort_by(f32::total_cmp);
        let measured = (share(&extra.frames, 0.5), card.map(|(_, whole)| whole));
        let line = remember(extra, Some(measured));
        return next_cost(extra, bench, &line);
    }
    let line = describe(extra, card, timer, bench.rate);
    end(extra, bench, &line);
}

fn not_ready(extra: &mut Extra, bench: &mut Bench, broken: &[String]) {
    eprintln!("{}", broken.join("\n"));
    end(extra, bench, "NOT MEASURED, its shaders weren't ready");
}

/// Writes the line of the current change and goes on to the next.
fn end(extra: &mut Extra, bench: &mut Bench, line: &str) {
    if extra.costs.is_some() {
        let line = format!("  {}: {line}\n", extra.changes[extra.current].name);
        remember(extra, None);
        return next_cost(extra, bench, &line);
    }
    bench.add(&format!("  {}: {line}\n", extra.changes[extra.current].name));
    extra.current += 1;
    extra.go(Step::Next);
}

/// Everything, then without one thing, then everything again: so a machine that gets slower or faster meanwhile does so on
/// both sides of each change.
fn next_cost(extra: &mut Extra, bench: &mut Bench, line: &str) {
    bench.add(line);
    let changes = extra.rounds.iter().filter(|(change, _)| *change > 0).count();
    let after_a_change = extra.rounds.last().is_some_and(|(change, _)| *change > 0);
    extra.current = if after_a_change { 0 } else { changes % (extra.changes.len() - 1) + 1 };
    extra.go(Step::Next);
}

/// Keeps a time, or that there is none. Returns what can be said by now.
fn remember(extra: &mut Extra, measured: Option<(f32, Option<f32>)>) -> String {
    extra.rounds.push((extra.current, measured));
    match (extra.rounds.len(), measured) {
        (1, Some((frame, card))) => {
            let card = card.map_or(String::new(), |card| format!(", graphics card {card:.2} ms"));
            format!("  everything: frame {frame:.1} ms{card}\n")
        }
        _ => match differences(&extra.rounds).last() {
            Some((change, cost)) if extra.current == 0 => {
                format!("  {}: {}\n", extra.changes[*change].name, say(*cost))
            }
            _ => String::new(),
        },
    }
}

/// How much quicker each change was than what was measured right before and after it: frame and card.
type Cost = (f32, Option<f32>);

fn differences(rounds: &[(usize, Option<Cost>)]) -> Vec<(usize, Cost)> {
    let of = |three: &[(usize, Option<Cost>)]| {
        let [(0, Some(before)), (change, Some(there)), (0, Some(after))] = three else { return None };
        let card = |cost: &Cost| cost.1;
        let card = card(before).zip(card(after)).zip(card(there)).map(|((a, b), there)| (a + b) / 2.0 - there);
        Some((*change, ((before.0 + after.0) / 2.0 - there.0, card)))
    };
    rounds.windows(3).filter_map(of).collect()
}

fn say((frame, card): Cost) -> String {
    match card {
        Some(card) => format!("{card:.2} ms of the graphics card, {frame:.1} ms of the frame"),
        None => format!("{frame:.1} ms of the frame"),
    }
}

/// The middle of all rounds, and how far they were apart.
fn table(extra: &Extra) -> String {
    let differences = differences(&extra.rounds);
    let whole: Vec<Cost> =
        extra.rounds.iter().filter(|(change, _)| *change == 0).filter_map(|(_, cost)| *cost).collect();
    let mut text = format!(
        "\nIn the middle of {} rounds (lowest to highest):\n",
        differences.len().div_ceil(extra.changes.len() - 1)
    );
    for (i, change) in extra.changes.iter().enumerate() {
        let costs: Vec<Cost> = match i {
            0 => whole.clone(),
            _ => differences.iter().filter(|(change, _)| *change == i).map(|(_, cost)| *cost).collect(),
        };
        let mut frames: Vec<f32> = costs.iter().map(|cost| cost.0).collect();
        let mut cards: Vec<f32> = costs.iter().filter_map(|cost| cost.1).collect();
        if frames.is_empty() {
            writeln!(text, "  {}: NOT MEASURED", change.name).unwrap();
            continue;
        }
        frames.sort_by(f32::total_cmp);
        cards.sort_by(f32::total_cmp);
        write!(text, "  {}: ", change.name).unwrap();
        for (what, times) in [("graphics card", &cards), ("frame", &frames)] {
            if let (Some(least), Some(most)) = (times.first(), times.last()) {
                write!(text, "{what} {:.2} ms ({least:.2} to {most:.2})  ", share(times, 0.5)).unwrap();
            }
        }
        text.truncate(text.trim_end().len());
        text += "\n";
    }
    text
}

fn leave_out_the_rest(extra: &mut Extra, bench: &mut Bench, why: &str) {
    while extra.current < extra.changes.len() {
        end(extra, bench, &format!("SKIPPED, {why}"));
    }
}

/// `card` is the time of each part and of the whole.
fn describe(extra: &mut Extra, card: Card, timer: bool, rate: Option<f32>) -> String {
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
        Extra { frames: vec![9.0, 10.0, 90.0], ..Extra::new(&["water", "deck"], Kind::Plain) }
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
    fn a_cost_is_what_is_missing_beside_its_neighbours() {
        let mut extra = Extra::costs(&["deck"], Costs { size: (1280, 720), minutes: 1.0, only: "" });
        for (current, frame) in [(0, 50.0), (1, 40.0), (0, 54.0), (2, 53.0), (0, 58.0)] {
            extra.current = current;
            remember(&mut extra, Some((frame, Some(frame - 10.0))));
        }
        assert_eq!(differences(&extra.rounds), [(1, (12.0, Some(12.0))), (2, (3.0, Some(3.0)))]);
        let text = table(&extra);
        assert!(text.contains("everything: graphics card 44.00 ms (40.00 to 48.00)  frame 54.00 ms"), "{text}");
        assert!(text.contains("sea: graphics card 12.00 ms (12.00 to 12.00)"), "{text}");
        assert!(text.contains("corner shading: NOT MEASURED"), "{text}");
    }

    #[test]
    fn a_cost_without_a_neighbour_is_left_out() {
        let time = Some((10.0, None));
        assert!(differences(&[(0, time), (1, time), (0, None), (2, time), (0, time)]).is_empty());
    }

    #[test]
    fn costs_take_whole_rounds_until_the_time_is_over() {
        let costs = Costs { size: (1280, 720), minutes: 2.0, only: "" };
        let round: Vec<_> =
            (1..changes(Kind::Costs(costs)).len()).flat_map(|i| [(0, None::<Cost>), (i, None)]).collect();
        let whole: Vec<_> = round.iter().copied().chain([(0, None)]).collect();
        assert!(!costs.done(&whole[..0], 500.0) && !costs.done(&whole, 60.0), "there is time for another");
        assert!(costs.done(&whole, 121.0) && !costs.done(&round, 121.0), "the last one needs its neighbour");
    }

    #[test]
    fn a_few_lines_can_be_picked() {
        let picked = |only| Costs { size: (1280, 720), minutes: 1.0, only };
        let names: Vec<_> = changes(Kind::Costs(picked("glow, mirror"))).iter().map(|change| change.name).collect();
        assert_eq!(names, ["everything", "mirror", "glow"]);
        assert_eq!(picked("no such thing").count(), 0);
        assert!(picked("").count() > 10);
    }

    #[test]
    fn every_change_changes_one_thing() {
        for changes in [
            Kind::Plain,
            Kind::Surfaces,
            Kind::People,
            Kind::Costs(Costs { size: (2560, 1440), minutes: 5.0, only: "" }),
        ]
        .map(changes)
        {
            let (first, rest) = (&changes[0], &changes[1..]);
            for change in rest.iter().filter(|change| change.name != "like the first again") {
                let Without { shadows, occlusion, smoothing, glow, sky_light, haze, finish } = change.without;
                let switches = [
                    shadows,
                    occlusion,
                    smoothing,
                    glow,
                    sky_light,
                    change.sea_keeps_pixels,
                    change.surface_noise != first.surface_noise,
                    haze,
                    finish,
                    change.people.is_some(),
                    change.without_coarsest != first.without_coarsest,
                    change.share != first.share,
                    change.shaded_at_once,
                    change.mirror != first.mirror,
                    change.without_sea,
                    change.sea != first.sea,
                ];
                let changed = switches.iter().filter(|on| **on).count() + (change.size != first.size) as usize;
                assert_eq!(changed, 1, "{}", change.name);
            }
        }
    }
}
