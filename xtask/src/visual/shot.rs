use crate::{Outcome, cargo};
use std::path::{Path, PathBuf, absolute};
use std::process::Command;

/// What `shot` and `view` have in common.
#[derive(clap::Args)]
pub struct Scene {
    pub scenario: PathBuf,
    /// Use made-up motion instead of the real simulation.
    #[arg(long)]
    pub fake: bool,
    /// Draw a collision shape where a model file is missing, instead of failing. `--fake` does this too.
    #[arg(long)]
    pub stand_ins: bool,
    /// low or medium
    #[arg(long, default_value = "medium")]
    pub quality: String,
    /// noon, morning, sunset or overcast, instead of the scenario's own light
    #[arg(long)]
    pub light: Option<String>,
}

impl Scene {
    pub fn options(&self) -> Vec<&str> {
        let mut options = vec!["--quality", &self.quality];
        if self.fake {
            options.push("--fake");
        }
        if self.stand_ins {
            options.push("--stand-ins");
        }
        if let Some(light) = &self.light {
            options.extend(["--light", light]);
        }
        options
    }
}

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
    /// Where the pictures go.
    #[arg(long, default_value = "out/shot")]
    out: PathBuf,
    /// 640 x 360, for a first look.
    #[arg(long, conflicts_with = "large")]
    quick: bool,
    /// Only the shots of this camera. If it has none, one at the time of the first shot.
    #[arg(long)]
    camera: Option<String>,
    /// 1920 x 1080 instead of 1280 x 720, for pictures people will look at.
    #[arg(long)]
    large: bool,
    /// Play everything this many metres further east and south. The pictures shouldn't change.
    #[arg(long)]
    shift: Option<f64>,
}

pub fn run(args: Args) -> Outcome {
    let mut extra = args.scene.options();
    if args.large {
        extra.extend(["--width", "1920", "--height", "1080"]);
    }
    if args.quick {
        extra.extend(["--width", "640", "--height", "360"]);
    }
    if let Some(camera) = &args.camera {
        extra.extend(["--camera", camera]);
    }
    let shift = args.shift.map(|metres| format!("--shift={metres}"));
    extra.extend(shift.as_deref());
    shoot(&args.scene.scenario, &args.out, &extra)
}

/// Runs `eng-shot`. Paths are made absolute because it starts in the workspace root.
pub fn shoot(scenario: &Path, out: &Path, extra: &[&str]) -> Outcome {
    crate::run(&mut command(scenario, out, extra)?)
}

/// The same with the code in another folder. Bevy isn't built again, because the build folder is shared.
pub fn shoot_from(code: &Path, scenario: &Path, out: &Path, extra: &[&str]) -> Outcome {
    let build = absolute(concat!(env!("CARGO_MANIFEST_DIR"), "/../target")).map_err(|e| e.to_string())?;
    let build = std::env::var_os("CARGO_TARGET_DIR").map_or(build, PathBuf::from);
    crate::run(command(scenario, out, extra)?.current_dir(code).env("CARGO_TARGET_DIR", build))
}

fn command(scenario: &Path, out: &Path, extra: &[&str]) -> Result<Command, String> {
    let full = |path: &Path| absolute(path).map_err(|e| format!("{}: {e}", path.display()));
    let mut command =
        cargo(&["run", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev", "--bin", "eng-shot"]);
    command.arg("--").arg(full(scenario)?).arg("--out").arg(full(out)?).args(extra);
    Ok(command)
}
