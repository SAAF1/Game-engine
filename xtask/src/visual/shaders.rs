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
/// It is drawn again with each of these looks, whose shaders are otherwise never loaded.
const LOOKS: [&str; 3] = ["sea", "fog", "day"];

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
            for (i, look) in std::iter::once(None).chain(LOOKS.map(Some)).enumerate() {
                // All number their files from 0.
                let part = full.join(i.to_string());
                let mut options = vec!["--fake", "--dump-shaders"];
                let text = part.to_string_lossy();
                options.push(&text);
                let look = look.map(|name| format!("{}/../assets/looks/{name}.look.ron", env!("CARGO_MANIFEST_DIR")));
                if let Some(look) = &look {
                    // Smoothing over frames makes each picture slow. Small ones use every shader too.
                    options.extend(["--look", look, "--width", "320", "--height", "180"]);
                }
                shoot(Path::new(SCENE), &PathBuf::from("out/shot").join(i.to_string()), &options)?;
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
