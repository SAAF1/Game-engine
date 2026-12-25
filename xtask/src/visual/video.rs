use super::shot::{Scene, shoot};
use crate::{Outcome, run as start};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
    /// Name of a camera in the scenario
    #[arg(long)]
    camera: String,
    /// The whole scenario if left out
    #[arg(long)]
    seconds: Option<f64>,
    #[arg(long, default_value_t = 30)]
    fps: u32,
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
    extra.extend(["--film", &args.camera, "--fps", &fps]);
    if let Some(seconds) = &seconds {
        extra.extend(["--seconds", seconds]);
    }
    shoot(&args.scene.scenario, frames, &extra)?;
    if let Some(folder) = args.out.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    // H.264 with this pixel format, and the index at the front, plays on phones and in chat.
    start(
        Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-framerate", &fps, "-i"])
            .arg(frames.join("film_%05d.png"))
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart"])
            .arg(&args.out),
    )?;
    println!("wrote {}", args.out.display());
    Ok(())
}
