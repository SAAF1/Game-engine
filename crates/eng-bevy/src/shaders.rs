//! Writes the engine's own shaders as plain WGSL, with every import and switch filled in exactly as
//! the running pipelines used them. `cargo xtask shaders` feeds the result to `metal` and `dxc`.

use bevy::{
    platform::collections::HashSet,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{PipelineCache, PipelineDescriptor},
        renderer::RenderDevice,
    },
    shader::{Shader, ShaderCache, ShaderCacheSource, ShaderDefVal},
};
use std::path::PathBuf;

/// Writes into this folder while the app runs.
pub struct DumpShaders(pub PathBuf);

const OURS: &str = "embedded://eng_bevy/";

#[derive(Resource)]
struct Dump {
    folder: PathBuf,
    cache: ShaderCache<String, ()>,
    ours: HashSet<AssetId<Shader>>,
    names: bevy::platform::collections::HashMap<AssetId<Shader>, String>,
    seen: HashSet<(AssetId<Shader>, Vec<ShaderDefVal>)>,
}

impl Plugin for DumpShaders {
    fn build(&self, app: &mut App) {
        std::fs::create_dir_all(&self.0).expect("can't create the shader folder");
        let cache = ShaderCache::new((), |_, source, _| match source {
            ShaderCacheSource::Wgsl(text) => Ok(text),
            ShaderCacheSource::SpirV(_) => Ok(String::new()),
        });
        let dump = Dump { folder: self.0.clone(), cache, ours: default(), names: default(), seen: default() };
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
        if shader.path.starts_with(OURS) {
            dump.ours.insert(id);
        }
    }
}

fn write(mut dump: ResMut<Dump>, pipelines: Res<PipelineCache>, device: Res<RenderDevice>) {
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
            let name = dump.names[&key.0].trim_start_matches(OURS).replace(['/', '.'], "_");
            match dump.cache.get(0, key.0, &all) {
                Ok(text) => {
                    let file = dump.folder.join(format!("{name}-{}.wgsl", dump.seen.len()));
                    std::fs::write(&file, text.as_str()).expect("can't write a shader");
                    println!("wrote {}", file.display());
                    dump.seen.insert(key);
                }
                // Usually an import that is still loading. The next frame tries again.
                Err(error) => debug!("{name}: {error}"),
            }
        }
    }
}
