use super::shot::shoot;
use crate::{Outcome, cargo};
use std::path::{Path, PathBuf, absolute};

#[derive(clap::Args)]
pub struct Args {
    /// Check shaders already written here, instead of rendering a scene to collect them.
    #[arg(long)]
    from: Option<PathBuf>,
}

/// Rendering this scene must use every shader the engine has, or it won't be checked.
const SCENE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios/fake.scenario.ron");

pub fn run(args: Args) -> Outcome {
    let folder = match args.from {
        Some(folder) => folder,
        None => {
            let folder = PathBuf::from("out/shaders");
            // Old files would be checked again even if their shader is gone.
            if folder.exists() {
                std::fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            }
            let full = absolute(&folder).map_err(|e| e.to_string())?;
            shoot(Path::new(SCENE), Path::new("out/shot"), &["--fake", "--dump-shaders", &full.to_string_lossy()])?;
            folder
        }
    };
    let folder = absolute(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    crate::run(cargo(&["run", "--locked", "--quiet", "-p", "shader-check", "--"]).arg(folder))
}
