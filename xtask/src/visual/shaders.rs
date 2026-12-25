use super::shot::shoot;
use crate::{Outcome, cargo};
use std::path::{Path, PathBuf, absolute};

#[derive(clap::Args)]
pub struct Args {
    /// Check shaders already written here, instead of rendering a scene to collect them.
    #[arg(long)]
    from: Option<PathBuf>,
}

/// Rendering these scenes must use every shader the engine has, or it won't be checked. The second one has the
/// new look, whose shaders the first never loads.
const SCENES: [&str; 2] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios/fake.scenario.ron"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios/look.scenario.ron"),
];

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
            for (i, scene) in SCENES.iter().enumerate() {
                // Both number their files from 0.
                let part = full.join(i.to_string());
                let mut options = vec!["--fake", "--dump-shaders"];
                let text = part.to_string_lossy();
                options.push(&text);
                if i > 0 {
                    // Smoothing over frames makes each picture slow. One small one uses every shader too.
                    options.extend(["--width", "320", "--height", "180", "--camera", "water"]);
                }
                shoot(Path::new(scene), &PathBuf::from("out/shot").join(i.to_string()), &options)?;
                for file in std::fs::read_dir(&part).map_err(|e| e.to_string())?.flatten() {
                    let name = format!("{i}-{}", file.file_name().to_string_lossy());
                    std::fs::rename(file.path(), full.join(name)).map_err(|e| e.to_string())?;
                }
            }
            folder
        }
    };
    let folder = absolute(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    crate::run(cargo(&["run", "--locked", "--quiet", "-p", "shader-check", "--"]).arg(folder))
}
