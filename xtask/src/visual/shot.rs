use crate::{Outcome, cargo};
use std::path::{Path, PathBuf, absolute};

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
    /// A `*.look.ron`, instead of the scenario's own look.
    #[arg(long)]
    pub look: Option<PathBuf>,
}

impl Scene {
    pub fn options(&self) -> Result<Vec<String>, String> {
        let mut options = vec!["--quality".into(), self.quality.clone()];
        if self.fake {
            options.push("--fake".into());
        }
        if self.stand_ins {
            options.push("--stand-ins".into());
        }
        if let Some(light) = &self.light {
            options.extend(["--light".into(), light.clone()]);
        }
        if let Some(look) = &self.look {
            // The programs start somewhere else.
            let full = absolute(look).map_err(|e| format!("{}: {e}", look.display()))?;
            options.extend(["--look".into(), full.display().to_string()]);
        }
        Ok(options)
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
    let options = args.scene.options()?;
    let mut extra: Vec<&str> = options.iter().map(String::as_str).collect();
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
    let full = |path: &Path| absolute(path).map_err(|e| format!("{}: {e}", path.display()));
    let mut command =
        cargo(&["run", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev", "--bin", "eng-shot"]);
    command.arg("--").arg(full(scenario)?).arg("--out").arg(full(out)?).args(extra);
    crate::run(&mut command)
}
