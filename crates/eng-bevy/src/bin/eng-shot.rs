//! `cargo xtask shot`, `video` and `reopen` run this. Separate from xtask so that simulation work never builds Bevy.

use bevy::app::AppExit;
use clap::Parser;
use eng_bevy::{
    capture::{CaptureSettings, From, Take, capture, film},
    options::SceneOptions,
    shifted::Shifted,
    snapshot::Snapshot,
};
use eng_core::DVec3;
use eng_sim::{Sim, SimApi, fake::FakeSim};
use std::path::PathBuf;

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
    /// Draw nothing yet. Stay open and take pictures when `cargo xtask snap` asks.
    #[arg(long)]
    studio: bool,
    #[arg(skip)]
    take: Option<Take>,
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
    if args.scene.fake { run::<FakeSim>(args) } else { run::<Sim>(args) }
}

fn run<S: SimApi + Send + Sync + 'static>(args: Args) -> AppExit {
    let sim = match S::load(&args.scene.scenario) {
        Ok(sim) => sim,
        Err(error) => {
            eprintln!("{error}");
            return AppExit::error();
        }
    };
    let duration = sim.scenario().duration;
    let filming =
        args.film.map(|camera| film(&camera, args.fps, args.start, args.seconds.unwrap_or(duration - args.start)));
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
        unseen_sea: args.scene.unseen_sea,
        last_steps: args.scene.last_steps,
        camera: args.camera,
        allow_stand_ins: args.scene.allow_stand_ins(),
        studio: args.studio,
        takes: filming.or(args.take.map(|take| vec![take])).or(args.studio.then(Vec::new)),
        dump_shaders: args.dump_shaders,
    };
    capture(Shifted::new(sim, DVec3::new(args.shift, 0.0, args.shift)), &args.scene.scenario, settings)
}
