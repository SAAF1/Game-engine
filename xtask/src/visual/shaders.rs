use super::shot::shoot;
use crate::{Outcome, cargo};
use std::{
    collections::BTreeSet,
    path::{PathBuf, absolute},
};

#[derive(clap::Args)]
pub struct Args {
    /// Check shaders already written here, instead of rendering a scene to collect them.
    #[arg(long)]
    from: Option<PathBuf>,
}

/// Rendering this scene and [`WET`] must use every shader the engine has, or it won't be checked.
const SCENE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios/fake.scenario.ron");
/// It is drawn again with each of these looks, whose shaders are otherwise never loaded.
const LOOKS: [&str; 3] = ["sea", "fog", "day"];
/// These are simulated: water that the simulation moves aboard, and water that is guessed to lie there.
const WET: [&str; 2] = ["loose_water", "wet_deck"];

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
            let beside = |name: &str| format!("{}/../{name}", env!("CARGO_MANIFEST_DIR"));
            // Smoothing over frames makes each picture slow. Small ones use every shader too.
            let small = ["--width", "320", "--height", "180"].map(String::from);
            let mut rounds = vec![(PathBuf::from(SCENE), vec!["--fake".to_string()])];
            for look in LOOKS {
                let look = ["--fake".into(), "--look".into(), beside(&format!("assets/looks/{look}.look.ron"))];
                rounds.push((SCENE.into(), look.into_iter().chain(small.clone()).collect()));
            }
            for name in WET {
                rounds.push((beside(&format!("scenarios/{name}.scenario.ron")).into(), small.to_vec()));
            }
            let (mut unused, mut used) = (BTreeSet::new(), BTreeSet::new());
            for (i, (scene, mut options)) in rounds.into_iter().enumerate() {
                // All number their files from 0.
                let part = full.join(i.to_string());
                options.extend(["--dump-shaders".into(), part.to_string_lossy().into_owned()]);
                let options: Vec<&str> = options.iter().map(String::as_str).collect();
                shoot(&scene, &PathBuf::from("out/shot").join(i.to_string()), &options)?;
                for file in std::fs::read_dir(&part).map_err(|e| e.to_string())?.flatten() {
                    let path = file.path();
                    if path.extension().is_some_and(|ending| ending == "wgsl") {
                        let name = file.file_name().to_string_lossy().into_owned();
                        std::fs::rename(path, full.join(format!("{i}-{name}"))).map_err(|e| e.to_string())?;
                        // The last part is a number.
                        used.extend(name.rsplit_once('-').map(|(shader, _)| shader.to_string()));
                    }
                }
                let list = std::fs::read_to_string(part.join("unused.txt")).map_err(|e| format!("unused.txt: {e}"))?;
                unused.extend(list.lines().map(String::from));
            }
            let never: Vec<_> = unused.difference(&used).cloned().collect();
            if !never.is_empty() {
                return Err(format!("no scene here uses {}, so it can't be checked", never.join(", ")));
            }
            folder
        }
    };
    let folder = absolute(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    crate::run(cargo(&["run", "--locked", "--quiet", "-p", "shader-check", "--"]).arg(folder))
}
