use super::source;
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
    /// noon, morning, sunset, overcast or night, instead of the scenario's own light
    #[arg(long)]
    pub light: Option<String>,
    /// A `*.look.ron`, instead of the scenario's own look.
    // The programs start in another folder.
    #[arg(long, value_parser = |look: &str| absolute(look).map(|full| full.display().to_string()))]
    pub look: Option<String>,
    /// How wet everything is, from 0 (dry) to 1 (streaming)
    #[arg(long)]
    pub wet: Option<String>,
    /// How hard it rains, from 0 (dry) through 0.2 (a light drizzle) to 1 (a heavy storm)
    #[arg(long)]
    pub rain: Option<String>,
    /// Mirror ships in the water
    #[arg(long)]
    pub mirror: bool,
    /// Draw models made of pieces without these: `stone/57`, or `wall:stone/57` for the object `wall` alone
    #[arg(long)]
    pub without: Option<String>,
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
        if let Some(look) = &self.look {
            options.extend(["--look", look]);
        }
        if self.mirror {
            options.push("--mirror");
        }
        if let Some(wet) = &self.wet {
            options.extend(["--wet", wet]);
        }
        if let Some(rain) = &self.rain {
            options.extend(["--rain", rain]);
        }
        if let Some(pieces) = &self.without {
            options.extend(["--without", pieces]);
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

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Runs `eng-shot`, built from the code here.
pub fn shoot(scenario: &Path, out: &Path, extra: &[&str]) -> Outcome {
    shoot_from(Path::new(ROOT), scenario, out, extra)
}

/// The same with the code in another folder. Bevy isn't built again, because the build folder is shared.
pub fn shoot_from(code: &Path, scenario: &Path, out: &Path, extra: &[&str]) -> Outcome {
    let full = |path: &Path| absolute(path).map_err(|e| format!("{}: {e}", path.display()));
    let build = full(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../target")))?;
    let build = std::env::var_os("CARGO_TARGET_DIR").map_or(build, PathBuf::from);
    let build = full(&build)?;
    let program = source::build(code, &build, |fingerprint| {
        let mut cargo = cargo(&["build", "--locked", "--quiet", "-p", "eng-bevy", "--features", "dev"]);
        cargo.args(["--bin", "eng-shot"]).current_dir(code);
        cargo.env("CARGO_TARGET_DIR", &build).env("ENG_SOURCE", fingerprint);
        cargo
    })?;
    // Not `cargo run`, which might build once more. The paths are absolute, because the program starts in the
    // folder of its code.
    let mut run = Command::new(&program.file);
    if let Some(warning) = crate::sim::other_forces(scenario) {
        eprintln!("{warning}");
    }
    run.current_dir(code).arg(full(scenario)?).arg("--out").arg(full(out)?).args(extra);
    crate::run(&mut run)?;
    if extra.contains(&"--studio") {
        return Ok(());
    }
    source::check(out, &program.fingerprint, code != Path::new(ROOT))
}
