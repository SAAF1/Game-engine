use super::shot::{Scene, shoot};
use crate::{Outcome, run as start};
use std::path::{Path, PathBuf, absolute};
use std::process::Command;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
    /// Name of a camera in the scenario
    #[arg(long, required_unless_present = "replay")]
    camera: Option<String>,
    /// Film this recording of `cargo xtask view --record` instead, through the eyes of whoever was played.
    #[arg(long, conflicts_with_all = ["camera", "sounds", "fake"], value_parser = |file: &str| absolute(file).map(|full| full.display().to_string()))]
    replay: Option<String>,
    /// The whole scenario or recording if left out
    #[arg(long)]
    seconds: Option<f64>,
    #[arg(long, default_value_t = 30)]
    fps: u32,
    /// Give it sound. This folder says what things sound like: a `*.sounds.ron` and, if there are any, a
    /// `*.surfaces.ron` and a `*.weather.ron`.
    // The program starts in another folder.
    #[arg(long, conflicts_with = "fake", value_parser = |folder: &str| absolute(folder).map(|full| full.display().to_string()))]
    sounds: Option<String>,
    /// Hear it with the ears of this person, who looks the way the camera does. Otherwise the ears are at the camera.
    #[arg(long, requires = "sounds")]
    ears: Option<String>,
    #[arg(long, default_value = "out/video.mp4")]
    out: PathBuf,
}

pub fn run(args: Args) -> Outcome {
    let frames = Path::new("out/film");
    if frames.exists() {
        std::fs::remove_dir_all(frames).map_err(|e| format!("{}: {e}", frames.display()))?;
    }
    let (fps, seconds) = (args.fps.to_string(), args.seconds.map(|s| s.to_string()));
    let mut extra = args.scene.options();
    extra.extend(["--fps", &fps]);
    for (option, value) in [("--film", &args.camera), ("--replay", &args.replay)] {
        if let Some(value) = value {
            extra.extend([option, value]);
        }
    }
    if let Some(seconds) = &seconds {
        extra.extend(["--seconds", seconds]);
    }
    if let Some(folder) = &args.sounds {
        extra.extend(["--sounds", folder]);
    }
    if let Some(person) = &args.ears {
        extra.extend(["--ears", person]);
    }
    shoot(&args.scene.scenario, frames, &extra)?;
    if let Some(folder) = args.out.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error", "-y", "-framerate", &fps, "-i"]).arg(frames.join("film_%05d.png"));
    if args.sounds.is_some() {
        ffmpeg.arg("-i").arg(frames.join("sound.wav")).args(["-c:a", "aac", "-b:a", "192k"]);
    }
    // H.264 with this pixel format, and the index at the front, plays on phones and in chat.
    ffmpeg.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart"]);
    start(ffmpeg.arg(&args.out))?;
    println!("wrote {}", args.out.display());
    Ok(())
}
