//! Swaps shaders of Bevy's for ours: the smoothing over frames, which has to know about water, the glow, which can do with
//! fewer reads, the corner shading, which has nothing to do on the sea and the sky, the light in rooms, which must not
//! leak through walls, and the sun's shadows, which clouds throw too. Their Rust sides have no switch for that, and copies of them would be 500 lines or more each to keep up to date.

use bevy::{
    asset::{AssetPath, AssetTrackingSystems, io::embedded::EmbeddedAssetRegistry},
    prelude::*,
    shader::{Shader, Source},
};
use std::path::{Path, PathBuf};

const SMOOTH: &str = "bevy_anti_alias/taa/taa.wesl";
const GLOW: &str = "bevy_post_process/bloom/bloom.wesl";
const CORNERS: &str = "bevy_pbr/ssao/ssao.wesl";
const CORNERS_SMOOTH: &str = "bevy_pbr/ssao/spatial_denoise.wesl";
const ROOMS: &str = "bevy_pbr/light_probe/irradiance_volume.wesl";
const MIRRORS: &str = "bevy_pbr/light_probe/environment_map.wesl";
const SHADOWS: &str = "bevy_pbr/render/shadows.wesl";
pub(crate) const REPLACED: [&str; 7] = [SMOOTH, GLOW, CORNERS, CORNERS_SMOOTH, ROOMS, MIRRORS, SHADOWS];

const OURS: [(&str, &str); 7] = [
    (SMOOTH, include_str!("smooth.wesl")),
    (GLOW, include_str!("glow.wesl")),
    (CORNERS, include_str!("corners.wesl")),
    (CORNERS_SMOOTH, include_str!("corners_smooth.wesl")),
    (ROOMS, include_str!("../indoors/volume.wesl")),
    (MIRRORS, include_str!("../indoors/mirrors.wesl")),
    (SHADOWS, include_str!("shadows.wesl")),
];

/// For trying things out without a build of minutes: `ENG_SHADERS=<folder>` with files named as Bevy names them.
fn as_written(path: &str, ours: &str) -> String {
    #[cfg(feature = "dev")]
    if let Some(folder) = std::env::var_os("ENG_SHADERS")
        && let Some(name) = Path::new(path).file_name()
        && let Ok(text) = std::fs::read_to_string(Path::new(&folder).join(name))
    {
        return text;
    }
    #[cfg(not(feature = "dev"))]
    let _ = path;
    ours.to_owned()
}

/// The same for a shader of ours, right after it was embedded.
pub(super) fn try_out(app: &App, path: &'static str) {
    let Some(files) = app.world().get_resource::<EmbeddedAssetRegistry>() else { return };
    let text = as_written(path, "");
    if !text.is_empty() {
        files.insert_asset(PathBuf::from(path), Path::new(path), text.into_bytes());
    }
}

/// After Bevy's own plugins. They have begun to load their shaders by then, on other threads. So whichever of theirs was
/// read before ours lay there is swapped once more when it arrives, before anything is drawn with it.
pub(super) fn replace(app: &mut App) {
    let Some(files) = app.world().get_resource::<EmbeddedAssetRegistry>() else { return };
    for (path, ours) in OURS {
        files.insert_asset(PathBuf::from(path), Path::new(path), as_written(path, ours).into_bytes());
    }
    app.add_systems(PreUpdate, swap_late.after(AssetTrackingSystems));
}

fn swap_late(server: Res<AssetServer>, shaders: Option<ResMut<Assets<Shader>>>, mut done: Local<[bool; OURS.len()]>) {
    let Some(mut shaders) = shaders else { return };
    for ((path, ours), done) in OURS.into_iter().zip(&mut *done).filter(|(_, done)| !**done) {
        let Some(handle) = server.get_handle::<Shader>(AssetPath::from(format!("embedded://{path}"))) else { continue };
        let Some(shader) = shaders.get(&handle) else { continue };
        let ours = as_written(path, ours);
        if !matches!(&shader.source, Source::Wesl(text) if *text == ours) {
            let swapped = Shader { shader_defs: shader.shader_defs.clone(), ..Shader::from_wesl(ours, &shader.path) };
            let _ = shaders.insert(&handle, swapped);
        }
        *done = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::shader::ShaderLoader;

    #[test]
    fn also_swapped_when_bevy_was_faster() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Shader>();
        app.init_asset_loader::<ShaderLoader>();
        for (path, _) in OURS {
            let files = app.world().resource::<EmbeddedAssetRegistry>();
            files.insert_asset(PathBuf::from(path), Path::new(path), b"// Bevy's");
        }
        let load = |(path, _)| app.world().resource::<AssetServer>().load::<Shader>(format!("embedded://{path}"));
        let handles = OURS.map(load);
        let there = |app: &App| handles.iter().all(|handle| app.world().resource::<Assets<Shader>>().contains(handle));
        for _ in 0..1000 {
            app.update();
            if there(&app) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(there(&app));
        replace(&mut app);
        app.update();
        let shaders = app.world().resource::<Assets<Shader>>();
        for ((path, ours), handle) in OURS.iter().zip(&handles) {
            let shader = shaders.get(handle).unwrap();
            assert!(matches!(&shader.source, Source::Wesl(text) if text == ours), "{path}");
        }
    }
}
