//! Writes the engine's own shaders as plain WGSL, with every import and switch filled in exactly as
//! the running pipelines used them. `cargo xtask shaders` feeds the result to `metal` and `dxc`.

use crate::cinema::replaced::REPLACED;
use bevy::{
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor},
        renderer::RenderDevice,
    },
    shader::{Shader, ShaderCache, ShaderCacheSource, ShaderDefVal, Source},
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What is wrong with the shaders right now, refreshed every frame. Empty when all is well.
/// Bevy only logs a broken shader and leaves the object out, which a picture alone can hide.
#[derive(Resource, Clone, Default)]
pub struct ShaderProblems {
    pipelines: Arc<Mutex<Vec<String>>>,
    dump: Arc<Mutex<Vec<String>>>,
}

impl ShaderProblems {
    pub fn list(&self) -> Vec<String> {
        [&self.pipelines, &self.dump].into_iter().flat_map(|part| part.lock().unwrap().clone()).collect()
    }
}

/// Keeps [`ShaderProblems`] up to date.
pub struct WatchShaders;

impl Plugin for WatchShaders {
    fn build(&self, app: &mut App) {
        let problems = ShaderProblems::default();
        app.insert_resource(problems.clone());
        app.sub_app_mut(RenderApp)
            .insert_resource(problems)
            .add_systems(Render, watch_pipelines.after(RenderSystems::Render));
    }
}

fn watch_pipelines(pipelines: Res<PipelineCache>, problems: Res<ShaderProblems>) {
    let broken = pipelines.pipelines().filter_map(|pipeline| {
        let state = match &pipeline.state {
            CachedPipelineState::Ok(_) => return None,
            CachedPipelineState::Err(error) => error.to_string(),
            _ => "never became ready".into(),
        };
        let label = match &pipeline.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => &d.label,
            PipelineDescriptor::ComputePipelineDescriptor(d) => &d.label,
            PipelineDescriptor::MeshPipelineDescriptor(d) => &d.label,
        };
        Some(format!("pipeline {}: {state}", label.as_deref().unwrap_or("without a name")))
    });
    *problems.pipelines.lock().unwrap() = broken.collect();
}

/// Writes into this folder while the app runs.
pub struct DumpShaders(pub PathBuf);

/// The file for the shaders that a scene has loaded and not used, so that it can't check them. Another scene has to.
const UNUSED: &str = "unused.txt";
const OURS: &str = "embedded://eng_bevy/";

#[derive(Resource)]
struct Dump {
    folder: PathBuf,
    cache: ShaderCache<String, ()>,
    ours: HashSet<AssetId<Shader>>,
    /// Ours that some pipeline should be using: files with an entry point, not import-only ones.
    entry_points: HashSet<AssetId<Shader>>,
    names: HashMap<AssetId<Shader>, String>,
    seen: HashSet<(AssetId<Shader>, Vec<ShaderDefVal>)>,
}

impl Plugin for DumpShaders {
    fn build(&self, app: &mut App) {
        std::fs::create_dir_all(&self.0).expect("can't create the shader folder");
        let cache = ShaderCache::new((), |_, source, _| match source {
            ShaderCacheSource::Wgsl(text) => Ok(text),
            ShaderCacheSource::SpirV(_) => Ok(String::new()),
        });
        let dump = Dump {
            folder: self.0.clone(),
            cache,
            ours: default(),
            entry_points: default(),
            names: default(),
            seen: default(),
        };
        app.sub_app_mut(RenderApp)
            .insert_resource(dump)
            .add_systems(ExtractSchedule, collect)
            .add_systems(Render, write.after(RenderSystems::Render));
    }
}

fn collect(mut dump: ResMut<Dump>, shaders: bevy::render::Extract<Res<Assets<Shader>>>) {
    for (id, shader) in shaders.iter() {
        if dump.names.contains_key(&id) {
            continue;
        }
        dump.cache.set_shader(id, shader.clone());
        dump.names.insert(id, shader.path.clone());
        let replaced = REPLACED.iter().any(|path| shader.path.ends_with(path));
        if shader.path.starts_with(OURS) || replaced {
            dump.ours.insert(id);
            // Only for pipelines that use it: Bevy loads these even when nothing glows or is smoothed over frames.
            if replaced {
                continue;
            }
            if let Source::Wesl(text) | Source::Wgsl(text) = &shader.source
                && ["@vertex", "@fragment", "@compute"].iter().any(|stage| text.contains(stage))
            {
                dump.entry_points.insert(id);
            }
        }
    }
}

/// Without the number and the ending.
fn file_name(shader: &str) -> String {
    shader.trim_start_matches(OURS).replace(['/', '.', ':'], "_")
}

fn write(
    mut dump: ResMut<Dump>,
    pipelines: Res<PipelineCache>,
    device: Res<RenderDevice>,
    problems: Res<ShaderProblems>,
) {
    let mut missing = Vec::new();
    let dump = &mut *dump;
    let storage = device.limits().max_storage_buffers_per_shader_stage;
    // Bevy adds these to every shader itself (`PipelineCache::new`).
    let everywhere = [
        ShaderDefVal::UInt("AVAILABLE_STORAGE_BUFFER_BINDINGS".into(), storage),
        ShaderDefVal::Bool("AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_3".into(), storage >= 3),
        ShaderDefVal::Bool("AVAILABLE_STORAGE_BUFFER_BINDINGS__GE_6".into(), storage >= 6),
    ];
    for pipeline in pipelines.pipelines() {
        let stages: Vec<_> = match &pipeline.descriptor {
            PipelineDescriptor::RenderPipelineDescriptor(d) => {
                let vertex = Some((&d.vertex.shader, &d.vertex.shader_defs));
                vertex.into_iter().chain(d.fragment.as_ref().map(|f| (&f.shader, &f.shader_defs))).collect()
            }
            PipelineDescriptor::ComputePipelineDescriptor(d) => vec![(&d.shader, &d.shader_defs)],
            PipelineDescriptor::MeshPipelineDescriptor(_) => continue,
        };
        for (shader, defs) in stages {
            let key = (shader.id(), defs.clone());
            if !dump.ours.contains(&key.0) || dump.seen.contains(&key) {
                continue;
            }
            let all: Vec<_> = everywhere.iter().chain(defs).cloned().collect();
            let name = file_name(&dump.names[&key.0]);
            match dump.cache.get(0, key.0, &all) {
                Ok(text) => {
                    let file = dump.folder.join(format!("{name}-{}.wgsl", dump.seen.len()));
                    std::fs::write(&file, text.as_str()).expect("can't write a shader");
                    println!("wrote {}", file.display());
                    dump.seen.insert(key);
                }
                // Usually an import that is still loading. The next frame tries again.
                Err(error) => missing.push(format!("{name} was not written: {error}")),
            }
        }
    }
    let used: HashSet<_> = dump.seen.iter().map(|(id, _)| *id).collect();
    let mut unused: Vec<_> = dump.entry_points.difference(&used).map(|id| file_name(&dump.names[id])).collect();
    unused.sort_unstable();
    std::fs::write(dump.folder.join(UNUSED), unused.join("\n")).expect("can't write a list of shaders");
    *problems.dump.lock().unwrap() = missing;
}
