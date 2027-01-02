//! `cargo xtask view` runs this. Without the feature `dev` it is also what people download.

use bevy::app::AppExit;
use clap::Parser;
use eng_audio::Sounds;
use eng_bevy::{
    bench::{Benchmark, Costs, Part, Upscaler, begin, finished, loose, pace::Pace},
    bench_physics,
    controls::{Controls, Steered, usual_keys},
    heard::{Aloud, Inside, SeenFrom, Whose, speakers},
    options::SceneOptions,
    replayed::Replayed,
    view::{CONTROLS, Through, ViewSettings, view},
    water::beads,
};
use eng_input::PlayerId;
use eng_rules::{NoRules, Ruled};
use eng_sim::{Sim, SimApi, SimError, bigger::Bigger, fake::FakeSim};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// Play a scenario in a window.
#[derive(Parser)]
#[command(after_help = CONTROLS)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
    /// Measure speed at 1920 x 1080, write a report to this file and quit.
    #[arg(long)]
    benchmark: Option<PathBuf>,
    /// How long the benchmark times whole frames, for each camera. The graphics card takes 7 more, and the
    /// changes to the picture about 8 each.
    #[arg(long, default_value_t = 12.0)]
    seconds: f32,
    /// Instead of opening a window, measure only what the simulation costs the processor. Takes about 45 seconds.
    #[arg(long, requires = "benchmark")]
    processor: bool,
    /// What enlarges the picture in the benchmark. Only `off` works so far.
    #[arg(long, value_enum, default_value_t, requires = "benchmark")]
    upscaler: Upscaler,
    /// Instead of every camera, list what each part of the picture costs: the sea, the mirror, haze and so on.
    #[arg(long, requires = "benchmark", conflicts_with = "processor")]
    costs: bool,
    /// The size for `--costs`, and for `--pace` in a window.
    #[arg(long, value_parser = size, default_value = "2560x1440")]
    size: (u32, u32),
    /// How long `--costs` measures. It always finishes one round, which takes about three.
    #[arg(long, default_value_t = 5.0)]
    minutes: f32,
    /// Only these lines of `--costs`, such as `mirror,glow`: more rounds in the same time.
    #[arg(long, default_value = "", hide_default_value = true)]
    only: String,
    /// Instead, one part of the test for a real graphics card, at `--size` and at most `--minutes` long: `a` what the
    /// newest savings bring, `b` where the time goes, `c` shadows, `d` how much fits. Always at the highest quality. `x`, `y` and `z` need no window.
    #[arg(long, value_enum, requires = "benchmark", conflicts_with_all = ["costs", "processor", "only"])]
    mac_test: Option<Part>,
    /// Instead, only how evenly pictures follow each other, for `--seconds` with each camera: how many of them took 1, 2, 3
    /// or 4 steps of the screen.
    #[arg(long, requires = "benchmark", conflicts_with_all = ["costs", "processor", "mac_test"])]
    pace: bool,
    /// Let `--pace` wait for the screen, as the game does.
    #[arg(long, requires = "pace")]
    wait_for_screen: bool,
    /// Let `--pace` fill the screen, whatever its size.
    #[arg(long, requires = "pace")]
    full_screen: bool,
    /// Draw no more dots than a window of 2560 x 1440 has, also in a benchmark. Otherwise it always does.
    #[arg(long, conflicts_with = "around")]
    capped: bool,
    #[command(flatten)]
    larger: Larger,
    /// Look around with the mouse: drag to turn, scroll to zoom. Draws fewer pixels if the computer is slow.
    #[arg(long, conflicts_with = "benchmark")]
    around: bool,
    /// Play the simulation before each picture instead of beside it, to compare
    #[arg(long)]
    in_line: bool,
    /// Play this many seconds before anything is shown or measured. Every round of `--mac-test` begins there too.
    #[arg(long, default_value_t = 0.0)]
    from: f64,
    /// Begin with this camera of the scenario instead of the first. `--benchmark` then measures no other.
    #[arg(long, conflicts_with = "around")]
    camera: Option<String>,
    /// Stops to step through with the space bar while looking around: a `*.tour.ron`.
    #[arg(long, requires = "around")]
    tour: Option<PathBuf>,
    /// Play this person of the scenario, seen through their eyes. With keys and mouse
    #[arg(long, conflicts_with_all = ["benchmark", "around", "from", "camera", "fake"])]
    play: Option<String>,
    /// Record that into this file: every 10 s, and when the window closes
    #[arg(long, requires = "play")]
    record: Option<PathBuf>,
    /// See such a recording again, through the same eyes. Closes at its end
    #[arg(long, conflicts_with_all = ["play", "benchmark", "around", "from", "camera", "fake"])]
    replay: Option<PathBuf>,
    /// Play sound. This folder says what things sound like: a `*.sounds.ron` and, if there are any, a `*.surfaces.ron` and a
    /// `*.weather.ron`. The ears are where the picture is seen from
    #[arg(long, conflicts_with_all = ["benchmark", "around", "fake"])]
    sounds: Option<PathBuf>,
    /// Open on a Mac's built-in screen, even if another one is the main one. `--benchmark` always does.
    #[arg(long)]
    own_screen: bool,
}

/// See [`Bigger`].
#[derive(clap::Args)]
struct Larger {
    /// For tests of speed: play a copy of the scenario in which every floating model has files of its own, so that no two
    /// share meshes, materials or pictures
    #[arg(long, requires = "benchmark")]
    own_models: bool,
    /// The same, and those models are this many times as large, with everything around them
    #[arg(long, requires = "benchmark", default_value_t = 1.0)]
    stretch: f64,
    /// The same, with this many people on each. Those who are more than now stand on two floors below the others, for
    /// which it needs a `--stretch` of at least 1.5
    #[arg(long, requires = "benchmark", default_value_t = 0)]
    people_each: usize,
}

fn size(text: &str) -> Result<(u32, u32), String> {
    let side = |text: &str| text.parse().ok().filter(|side| (64..=8192).contains(side));
    let sides = text.split_once('x').and_then(|(wide, high)| side(wide).zip(side(high)));
    sides.ok_or("expected a width and a height such as 2560x1440".into())
}

fn main() -> AppExit {
    let Args {
        mut scene,
        benchmark,
        seconds,
        processor,
        upscaler,
        costs,
        size,
        minutes,
        only,
        mac_test,
        pace,
        wait_for_screen,
        full_screen,
        capped,
        larger: Larger { own_models, stretch, people_each },
        around,
        tour,
        in_line,
        from,
        camera,
        play,
        record,
        replay,
        sounds,
        own_screen,
    } = Args::parse();
    if upscaler == Upscaler::Metalfx {
        eprintln!("MetalFX isn't built in yet, so nothing was measured. Leave out --upscaler to measure without it");
        return AppExit::error();
    }
    match (Bigger { own_models, stretch, people_each }).write(&scene.scenario) {
        Ok(scenario) => scene.scenario = scenario,
        Err(problem) => {
            eprintln!("{problem}");
            return AppExit::error();
        }
    }
    if let Some(report) = benchmark.as_deref().filter(|_| processor) {
        return measure_processor(&scene.scenario, report);
    }
    if let Some(report) = benchmark.as_deref().filter(|_| mac_test == Some(Part::Y)) {
        return without_window(report, |line| {
            loose::measure(minutes, &scene.scenario, line);
            Ok(())
        });
    }
    if let Some(report) = benchmark.as_deref().filter(|_| mac_test == Some(Part::Z)) {
        return without_window(report, |line| beads::timing::measure(size, minutes, line));
    }
    // It lives as long as the program anyway.
    let part = mac_test;
    let costs = (costs || part.is_some()).then_some(Costs { size, minutes, only: only.leak(), part });
    if costs.is_some_and(|costs| costs.count() == 0) {
        eprintln!("no line of the list of costs holds one of the words of --only");
        return AppExit::error();
    }
    let pace = pace.then_some(Pace { waits: wait_for_screen, full: full_screen, size });
    let benchmark = benchmark.map(|report| Benchmark { report, seconds, upscaler, costs, pace, scene: String::new() });
    #[cfg(feature = "dev")]
    if let Some(snapshot) = eng_bevy::snapshot::Snapshot::load(&scene.scenario) {
        return match snapshot {
            Ok(snapshot) => {
                let start = Some((snapshot.time, snapshot.eye));
                open(ViewSettings {
                    scene: snapshot.options(),
                    start,
                    from,
                    camera,
                    benchmark,
                    around,
                    tour,
                    in_line,
                    own_screen,
                    capped,
                    through: None,
                    ears: None,
                })
            }
            Err(error) => {
                eprintln!("{error}");
                AppExit::error()
            }
        };
    }
    let settings = ViewSettings {
        scene,
        start: None,
        from,
        camera,
        benchmark,
        around,
        tour,
        in_line,
        own_screen,
        capped,
        through: None,
        ears: None,
    };
    let sounds = sounds.as_deref();
    let done = match (play, replay) {
        (Some(person), _) => steer(settings, person, record.as_deref(), sounds),
        (None, Some(recording)) => again(settings, &recording, sounds),
        (None, None) if sounds.is_some() => look_on(settings, sounds),
        (None, None) => return open(settings),
    };
    done.unwrap_or_else(|problem| {
        eprintln!("{problem}");
        AppExit::error()
    })
}

/// Opens the window, with sound if there is a folder for it.
fn show<S: Inside + Send + 'static>(
    sim: S,
    settings: ViewSettings,
    sounds: Option<&Path>,
    whose: Whose,
) -> Result<AppExit, String> {
    let Some(folder) = sounds else { return view(sim, settings) };
    let sounds = Sounds::load(folder).map_err(|e| e.to_string())?;
    let card = speakers(sounds, sim.scenario());
    view(Aloud::new(sim, card, whose, |why| eprintln!("{why}"))?, settings)
}

fn look_on(mut settings: ViewSettings, sounds: Option<&Path>) -> Result<AppExit, String> {
    let sim = Sim::load(&settings.scene.scenario).map_err(|e| e.to_string())?;
    let ears = SeenFrom::default();
    settings.ears = Some(ears.clone());
    show(sim, settings, sounds, Whose::Picture(ears))
}

fn steer(
    mut settings: ViewSettings,
    person: String,
    record: Option<&Path>,
    sounds: Option<&Path>,
) -> Result<AppExit, String> {
    let failed = |problem: SimError| problem.to_string();
    let (controls, player) = (Controls::default(), PlayerId(0));
    let ruled = Ruled::<NoRules>::plain(&settings.scene.scenario, &[person]).map_err(failed)?;
    let mut steered = Steered::new(ruled, usual_keys(false), controls.clone());
    if let Some(file) = record {
        steered.record(file).map_err(failed)?;
    }
    let eyes = steered.eyes(player).map_err(failed)?;
    settings.through = Some(Through::Play(eyes.clone(), controls));
    show(steered, settings, sounds, Whose::Player(eyes))
}

fn again(mut settings: ViewSettings, recording: &Path, sounds: Option<&Path>) -> Result<AppExit, String> {
    let failed = |problem: SimError| problem.to_string();
    let replayed = Replayed::open(&settings.scene.scenario, recording).map_err(failed)?;
    let eyes = replayed.eyes(PlayerId(0)).map_err(failed)?;
    settings.through = Some(Through::Replay(eyes.clone(), replayed.seconds()));
    show(replayed, settings, sounds, Whose::Player(eyes))
}

fn measure_processor(scenario: &Path, report: &Path) -> AppExit {
    println!("First the processor. This takes about 45 seconds, without a window.");
    without_window(report, |line| {
        bench_physics::measure(scenario, Duration::from_secs(5), line);
        Ok(())
    })
}

/// Saves every line that `measure` hands over.
fn without_window(report: &Path, measure: impl FnOnce(&mut dyn FnMut(String)) -> Result<(), String>) -> AppExit {
    let save = |text: &str| std::fs::write(report, text).map_err(|e| format!("{}: {e}", report.display()));
    let done = begin(report).and_then(|_alone| {
        let mut text = String::new();
        measure(&mut |line| {
            println!("{line}");
            text += &(line + "\n");
            // Something is left if this ends too early. The last time tells whether it can be saved at all.
            let _ = save(&format!("NOT FINISHED\n{text}"));
        })?;
        save(&text)
    });
    match done {
        Ok(()) => AppExit::Success,
        Err(problem) => {
            eprintln!("{problem}");
            AppExit::error()
        }
    }
}

fn open(settings: ViewSettings) -> AppExit {
    let report = settings.benchmark.as_ref().map(|benchmark| benchmark.report.clone());
    let failed = |problem: String| {
        eprintln!("{problem}");
        AppExit::error()
    };
    let _alone = match report.as_deref().map(begin).transpose() {
        Ok(alone) => alone,
        Err(problem) => return failed(problem),
    };
    let exit = if settings.scene.fake { run::<FakeSim>(settings) } else { run::<Sim>(settings) };
    match report.filter(|_| exit.is_success()).map(|report| finished(&report)) {
        Some(Err(problem)) => failed(problem),
        _ => exit,
    }
}

fn run<S: SimApi + Send + 'static>(settings: ViewSettings) -> AppExit {
    match S::load(&settings.scene.scenario).map_err(|e| e.to_string()).and_then(|sim| view(sim, settings)) {
        Ok(exit) => exit,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}
