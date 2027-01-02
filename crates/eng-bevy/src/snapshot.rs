//! F9 silently saves the view: a picture and a text file that says how to get back to it. Dev builds only.

use crate::{
    cinema::OverheadLight,
    look::{Look, Quality},
    options::SceneOptions,
    scene::{CurrentFrame, Eye, SceneData, SceneSet},
};
use bevy::{
    prelude::*,
    render::view::window::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    window::PrimaryWindow,
};
use eng_sim::Light;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf, absolute},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

/// `<name>.snapshot.ron`, beside `<name>.png`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Relative to the folder the program was started in, normally the root of the repo.
    pub scenario: PathBuf,
    pub fake: bool,
    pub stand_ins: bool,
    pub seed: u64,
    pub time: f64,
    pub eye: Eye,
    pub light: Light,
    pub quality: Quality,
    /// What `--look` was. The scenario's own look needs no mention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<PathBuf>,
    #[serde(default)]
    pub wet: f32,
    #[serde(default)]
    pub rain: f32,
    #[serde(default)]
    pub mirror: bool,
    pub width: u32,
    pub height: u32,
    /// With `-dirty` if there were changes that weren't committed.
    pub commit: String,
}

pub const ENDING: &str = ".snapshot.ron";

impl Snapshot {
    /// `None` if `path` isn't named like a snapshot.
    pub fn load(path: &Path) -> Option<Result<Self, String>> {
        path.to_str()?.ends_with(ENDING).then(|| {
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
        })
    }

    /// The options that play the same scene, and a warning if the code has changed since.
    pub fn options(&self) -> SceneOptions {
        let now = commit();
        if now != self.commit || now.ends_with("-dirty") {
            eprintln!("note: taken at commit {}, and this is {now}, so the picture may differ", self.commit);
        }
        SceneOptions {
            scenario: self.scenario.clone(),
            fake: self.fake,
            stand_ins: self.stand_ins,
            quality: self.quality,
            light: Some(self.light),
            look: self.look.clone(),
            wet: self.wet,
            rain: self.rain,
            mirror: self.mirror,
            loose_wets_nothing: false,
            loose_without: Vec::new(),
            share: None,
            sea_rays: false,
            without: Vec::new(),
            coarse_shore: false,
            rays_first: false,
            many_skies: false,
            no_card_clusters: false,
            overhead: OverheadLight::default(),
            indoor_light: default(),
            last_steps: default(),
            saving: Vec::new(),
        }
    }
}

fn commit() -> String {
    let output = Command::new("git").args(["describe", "--always", "--dirty", "--abbrev=40", "--exclude=*"]).output();
    match output {
        Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout).trim().into(),
        _ => "unknown".into(),
    }
}

/// Adds the F9 key to a window. Pictures go in `out/snapshots`.
pub struct SnapshotKey {
    pub scene: SceneOptions,
}

#[derive(Resource)]
struct Source(SceneOptions);

impl Plugin for SnapshotKey {
    fn build(&self, app: &mut App) {
        // Saved relative if possible: absolute paths are different on every machine.
        let here = std::env::current_dir().unwrap_or_default();
        let full = absolute(&self.scene.scenario).unwrap_or_else(|_| self.scene.scenario.clone());
        let scenario = full.strip_prefix(&here).unwrap_or(&full).to_owned();
        app.insert_resource(Source(SceneOptions { scenario, ..self.scene.clone() }))
            .add_systems(Update, save.after(SceneSet::Camera));
    }
}

#[allow(clippy::too_many_arguments)]
fn save(
    keys: Res<ButtonInput<KeyCode>>,
    source: Res<Source>,
    data: Res<SceneData>,
    frame: Res<CurrentFrame>,
    eye: Res<Eye>,
    look: Res<Look>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    if !keys.just_pressed(KeyCode::F9) {
        return;
    }
    let mut snapshot = Snapshot {
        scenario: source.0.scenario.clone(),
        fake: source.0.fake,
        stand_ins: source.0.stand_ins,
        seed: data.scenario.seed,
        time: frame.0.time,
        eye: *eye,
        light: look.light,
        quality: look.quality,
        look: source.0.look.clone(),
        wet: source.0.wet,
        rain: source.0.rain,
        mirror: source.0.mirror,
        width: window.physical_width(),
        height: window.physical_height(),
        commit: String::new(),
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let name = PathBuf::from("out/snapshots").join(now.to_string());
    commands.spawn(Screenshot::primary_window()).observe(move |captured: On<ScreenshotCaptured>| {
        snapshot.commit = commit();
        let text = ron::ser::to_string_pretty(&snapshot, Default::default()).expect("plain data");
        let file = PathBuf::from(format!("{}{ENDING}", name.display()));
        let saved = std::fs::create_dir_all("out/snapshots").and_then(|()| std::fs::write(&file, text));
        match saved {
            Ok(()) => info!("saved {}", file.display()),
            Err(error) => error!("{}: {error}", file.display()),
        }
        save_to_disk(name.with_extension("png"))(captured);
    });
}
