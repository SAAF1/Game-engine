//! `cargo xtask shot`, `video` and `reopen` run this. Separate from xtask so that simulation work never builds Bevy.

use bevy::app::AppExit;
use clap::Parser;
use eng_audio::Sounds;
use eng_bevy::{
    capture::{CaptureSettings, From, Take, capture, film},
    eyes::Eyes,
    heard::Heard,
    options::SceneOptions,
    replayed::Replayed,
    shifted::Shifted,
    snapshot::Snapshot,
};
use eng_core::DVec3;
use eng_input::PlayerId;
use eng_sim::{Sim, SimApi, fake::FakeSim};
use std::path::{Path, PathBuf};

/// Render every shot of a scenario to PNG, without a window. Give a `.snapshot.ron` to render that view again.
#[derive(Parser)]
struct Args {
    #[command(flatten)]
    scene: SceneOptions,
    #[arg(long, default_value = "out/shot")]
    out: PathBuf,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Also write the engine's shaders as plain WGSL into this folder.
    #[arg(long)]
    dump_shaders: Option<PathBuf>,
    /// Only the shots of this camera. If it has none, one at the time of the first shot.
    #[arg(long)]
    camera: Option<String>,
    /// Play everything this many metres further east and south. The pictures shouldn't change.
    #[arg(long, default_value_t = 0.0)]
    shift: f64,
    /// Instead of the shots, write every picture of a film from this camera.
    #[arg(long)]
    film: Option<String>,
    #[arg(long, default_value_t = 30)]
    fps: u32,
    /// When the film starts, seconds.
    #[arg(long, default_value_t = 0.0)]
    start: f64,
    /// Length of the film. The rest of the scenario if left out.
    #[arg(long)]
    seconds: Option<f64>,
    /// Also write what is heard during the film, as `sound.wav`. This folder says what things sound like: a `*.sounds.ron`
    /// and, if there are any, a `*.surfaces.ron` and a `*.weather.ron`.
    #[arg(long, requires = "film", conflicts_with_all = ["fake", "studio"])]
    sounds: Option<PathBuf>,
    /// Hear it with the ears of this person, who looks the way the camera does. Otherwise the ears are at the camera.
    #[arg(long, requires = "sounds")]
    ears: Option<String>,
    /// Film this recording of `eng-view --record` instead, through the eyes of whoever was played.
    #[arg(long, conflicts_with_all = ["film", "sounds", "fake", "studio", "camera"])]
    replay: Option<PathBuf>,
    /// Draw nothing yet. Stay open and take pictures when `cargo xtask snap` asks.
    #[arg(long)]
    studio: bool,
    #[arg(skip)]
    take: Option<Take>,
    #[arg(skip)]
    eyes: Option<Eyes>,
}

fn main() -> AppExit {
    let mut args = Args::parse();
    match Snapshot::load(&args.scene.scenario) {
        None => {}
        Some(Err(error)) => {
            eprintln!("{error}");
            return AppExit::error();
        }
        Some(Ok(snapshot)) => {
            args.scene = snapshot.options();
            (args.width, args.height) = (snapshot.width, snapshot.height);
            args.take = Some(Take { at: snapshot.time, from: From::Eye(snapshot.eye), file: "reopened.png".into() });
        }
    }
    let done = match (args.sounds.clone(), args.replay.clone()) {
        (Some(sounds), _) => with_sound(args, &sounds),
        (_, Some(recording)) => again(args, &recording),
        _ if args.scene.fake => load::<FakeSim>(&args).map(|sim| run(sim, args)),
        _ => load::<Sim>(&args).map(|sim| run(sim, args)),
    };
    done.unwrap_or_else(|problem| {
        eprintln!("{problem}");
        AppExit::error()
    })
}

impl Args {
    /// Every picture of the film, if one was asked for, in a scenario so many seconds long.
    fn film(&self, duration: f64) -> Option<Vec<Take>> {
        let seconds = self.seconds.unwrap_or(duration - self.start);
        let camera = self.film.clone().map(From::Camera);
        let from = camera.or(self.eyes.is_some().then_some(From::Eyes))?;
        Some(film(&from, self.fps, self.start, seconds))
    }
}

fn load<S: SimApi>(args: &Args) -> Result<S, String> {
    S::load(&args.scene.scenario).map_err(|e| e.to_string())
}

/// Films and listens in the same run.
fn with_sound(args: Args, folder: &Path) -> Result<AppExit, String> {
    let camera = args.film.as_deref().ok_or("sound needs a film")?;
    let sounds = Sounds::load(folder).map_err(|e| e.to_string())?;
    let heard = Heard::record(load(&args)?, sounds, camera, args.ears.as_deref())?;
    let (track, file, start) = (heard.track(), args.out.join("sound.wav"), args.start);
    // As long as its pictures, of which there is a whole number.
    let pictures = args.film(heard.scenario().duration).map_or(0, |film| film.len());
    let seconds = pictures as f64 / f64::from(args.fps);
    let exit = run(heard, args);
    if exit == AppExit::Success {
        track.write(&file, start, seconds)?;
        println!("wrote {}", file.display());
    }
    Ok(exit)
}

fn run<S: SimApi + Send + Sync + 'static>(sim: S, args: Args) -> AppExit {
    let duration = sim.scenario().duration;
    play(sim, duration, args)
}

/// Films a recording from its beginning to its end.
fn again(mut args: Args, recording: &Path) -> Result<AppExit, String> {
    let replayed = Replayed::open(&args.scene.scenario, recording).map_err(|e| e.to_string())?;
    args.eyes = Some(replayed.eyes(PlayerId(0)).map_err(|e| e.to_string())?);
    let seconds = replayed.seconds();
    Ok(play(replayed, seconds, args))
}

fn play<S: SimApi + Send + Sync + 'static>(sim: S, seconds: f64, args: Args) -> AppExit {
    let filming = args.film(seconds);
    let settings = CaptureSettings {
        out: args.out,
        width: args.width,
        height: args.height,
        quality: args.scene.quality,
        light: args.scene.light,
        look: args.scene.look.clone(),
        wetness: args.scene.wet,
        rain: args.scene.rain,
        mirror: args.scene.mirror,
        loose_wets_nothing: args.scene.loose_wets_nothing,
        loose_without: args.scene.loose_without.clone(),
        share: args.scene.share.unwrap_or(1.0),
        sea_rays: args.scene.sea_rays,
        coarse_shore: args.scene.coarse_shore,
        many_skies: args.scene.many_skies,
        no_card_clusters: args.scene.no_card_clusters,
        overhead: args.scene.overhead,
        indoor_light: args.scene.indoor_light,
        last_steps: args.scene.last_steps,
        saving: args.scene.saving.clone(),
        without: args.scene.without.clone(),
        camera: args.camera,
        eyes: args.eyes,
        allow_stand_ins: args.scene.allow_stand_ins(),
        studio: args.studio,
        takes: filming.or(args.take.map(|take| vec![take])).or(args.studio.then(Vec::new)),
        dump_shaders: args.dump_shaders,
    };
    capture(Shifted::new(sim, DVec3::new(args.shift, 0.0, args.shift)), &args.scene.scenario, settings)
}
