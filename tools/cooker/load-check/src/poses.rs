//! Plays a cooked model in Bevy, without a GPU, and compares its vertices with the source model's.

use bevy::{
    animation::AnimationPlugin,
    asset::{AssetPlugin, LoadState, RecursiveDependencyLoadState},
    gltf::{Gltf, GltfAssetLabel, GltfPlugin},
    image::{CompressedImageFormatSupport, CompressedImageFormats, ImagePlugin},
    mesh::{
        MeshPlugin, VertexAttributeValues,
        morph::MorphWeights,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
    render::render_resource::{AstcBlock, AstcChannel, TextureFormat},
    world_serialization::WorldSerializationPlugin,
};
use eng_assets::AssetManifest;
use serde::Deserialize;
use std::{collections::HashMap, path::Path, time::Duration};

/// Written by the cooker from the **source** file.
#[derive(Deserialize)]
struct Expected {
    skins: usize,
    animations: Vec<String>,
    /// In the file's own order.
    textures: Vec<Texture>,
    /// In millimetres.
    allowed: f32,
    moments: Vec<Moment>,
}

#[derive(Deserialize)]
struct Texture {
    /// Color, as opposed to normals or roughness.
    srgb: bool,
}

#[derive(Deserialize)]
struct Moment {
    label: String,
    clip: Option<String>,
    #[serde(default)]
    time: f32,
    /// This face shape fully on, all others off.
    face_shape: Option<usize>,
    /// By node name.
    parts: HashMap<String, Part>,
}

#[derive(Deserialize)]
struct Part {
    joints: usize,
    face_shapes: usize,
    vertices: usize,
    /// (vertex, world position)
    points: Vec<(usize, Vec3)>,
}

pub fn check(manifest_path: &Path, expected: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(expected).map_err(|e| format!("{}: {e}", expected.display()))?;
    let expected: Expected = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", expected.display()))?;
    let manifest = AssetManifest::load(manifest_path).map_err(|e| e.to_string())?;
    let mut lines = vec![one_file(manifest_path, &manifest.gltf_path, &manifest, &expected)?];
    if let Some(astc) = &manifest.gltf_path_astc {
        lines.push(one_file(manifest_path, astc, &manifest, &expected)?);
    }
    Ok(lines.join("\n"))
}

fn one_file(
    manifest_path: &Path,
    gltf_path: &Path,
    manifest: &AssetManifest,
    expected: &Expected,
) -> Result<String, String> {
    let name = gltf_path.display().to_string();
    let folder = manifest_path.parent().unwrap_or(Path::new("."));
    let folder = std::path::absolute(folder).map_err(|e| e.to_string())?;
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: folder.display().to_string(), ..default() },
        TransformPlugin,
        ImagePlugin::default(),
        MeshPlugin,
        AnimationPlugin,
        WorldSerializationPlugin,
        GltfPlugin::default(),
    ));
    // There is no GPU to ask. Loading still checks the size and format of every texture.
    app.insert_resource(CompressedImageFormatSupport(CompressedImageFormats::all()));
    app.finish();
    app.cleanup();

    let handle: Handle<Gltf> = app.world().resource::<AssetServer>().load(gltf_path.to_owned());
    for tries in 0.. {
        app.update();
        let server = app.world().resource::<AssetServer>();
        if let LoadState::Failed(error) = server.load_state(&handle) {
            return Err(format!("{name}: Bevy can't load it: {error}"));
        }
        match server.recursive_dependency_load_state(&handle) {
            RecursiveDependencyLoadState::Loaded => break,
            RecursiveDependencyLoadState::Failed(error) => return Err(format!("{name}: {error}")),
            _ if tries > 6000 => return Err(format!("{name}: still loading after a minute")),
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    }

    let world = app.world_mut();
    let gltf = world.resource::<Assets<Gltf>>().get(&handle).expect("just loaded");
    let (skins, scene) = (gltf.skins.len(), gltf.default_scene.clone().unwrap_or(gltf.scenes[0].clone()));
    let clips: HashMap<String, Handle<AnimationClip>> =
        gltf.named_animations.iter().map(|(name, clip)| (name.to_string(), clip.clone())).collect();
    same(&name, "skins", skins, expected.skins)?;
    same(&name, "animations", clips.len(), expected.animations.len())?;
    let server = world.resource::<AssetServer>();
    let images = world.resource::<Assets<Image>>();
    // Bevy keeps a few images of its own.
    let cooked = images.iter().filter(|(_, image)| image.is_compressed()).count();
    same(&name, "textures", cooked, expected.textures.len())?;
    let astc = manifest.gltf_path_astc.as_deref() == Some(gltf_path);
    for (index, texture) in expected.textures.iter().enumerate() {
        let label = GltfAssetLabel::Texture(index).from_asset(gltf_path.to_owned());
        let image = server.get_handle::<Image>(label).and_then(|handle| images.get(&handle));
        let image = image.ok_or(format!("{name}: texture {index} isn't loaded"))?;
        let wanted = match (astc, texture.srgb) {
            (false, true) => TextureFormat::Bc7RgbaUnormSrgb,
            (false, false) => TextureFormat::Bc7RgbaUnorm,
            (true, true) => TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::UnormSrgb },
            (true, false) => TextureFormat::Astc { block: AstcBlock::B4x4, channel: AstcChannel::Unorm },
        };
        let format = image.texture_descriptor.format;
        if format != wanted {
            return Err(format!("{name}: texture {index} is {format:?}, but should be {wanted:?}"));
        }
        let largest = image.width().max(image.height());
        same(&name, "mipmap levels", image.texture_descriptor.mip_level_count, largest.ilog2() + 1)?;
    }

    let (graph, nodes) = AnimationGraph::from_clips(expected.animations.iter().map(|clip| clips[clip].clone()));
    let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
    world.spawn(WorldAssetRoot(scene));
    app.update();
    app.update();

    for level in &manifest.lods {
        for node in &level.nodes {
            find(app.world_mut(), node).map_err(|e| format!("{name}: detail level: {e}"))?;
        }
    }

    // A clip leaves joints it doesn't move alone, so every moment starts from the rest pose.
    let world = app.world_mut();
    let rest: Vec<(Entity, Transform)> =
        world.query::<(Entity, &Transform)>().iter(world).map(|(e, t)| (e, *t)).collect();
    let still: Vec<(Entity, Vec<f32>)> =
        world.query::<(Entity, &MorphWeights)>().iter(world).map(|(e, w)| (e, w.weights().to_vec())).collect();

    let (mut worst, mut worst_at, mut compared) = (0.0_f32, String::new(), 0);
    for moment in &expected.moments {
        let world = app.world_mut();
        for (entity, transform) in &rest {
            *world.get_mut::<Transform>(*entity).expect("nothing is removed") = *transform;
        }
        for (entity, weights) in &still {
            let mut current = world.get_mut::<MorphWeights>(*entity).expect("nothing is removed");
            current.weights_mut().copy_from_slice(weights);
        }
        let players: Vec<Entity> = world.query_filtered::<Entity, With<AnimationPlayer>>().iter(world).collect();
        for player in players {
            world.entity_mut(player).insert(AnimationGraphHandle(graph.clone()));
            let mut player = world.get_mut::<AnimationPlayer>(player).expect("just found");
            player.stop_all();
            if let Some(clip) = &moment.clip {
                let index = expected.animations.iter().position(|name| name == clip).expect("written together");
                player.start(nodes[index]).pause().seek_to(moment.time);
            }
        }
        if let Some(shape) = moment.face_shape {
            for mut weights in world.query::<&mut MorphWeights>().iter_mut(world) {
                for (i, weight) in weights.weights_mut().iter_mut().enumerate() {
                    *weight = if i == shape { 1.0 } else { 0.0 };
                }
            }
        }
        // One update to pose the joints, and a second in case a player only now got its clips.
        app.update();
        app.update();
        for (node, part) in &moment.parts {
            let place = format!("{name}: {node}, {}", moment.label);
            let distance = compare(app.world_mut(), node, part).map_err(|e| format!("{place}: {e}"))?;
            compared += part.points.len();
            if distance.is_nan() || distance > worst {
                (worst, worst_at) = (distance, format!("{node}, {}", moment.label));
            }
        }
    }
    if worst.is_nan() || worst > expected.allowed {
        return Err(format!("{name}: a vertex is {worst:.3} mm off ({worst_at}); {} mm is allowed", expected.allowed));
    }
    if compared == 0 {
        return Err(format!("{name}: nothing was compared"));
    }
    Ok(format!(
        "{name}: loads in Bevy. {skins} skins, {} animations, {compared} vertices in {} poses, at most {worst:.4} mm off ({worst_at})",
        clips.len(),
        expected.moments.len(),
    ))
}

fn same<T: PartialEq + std::fmt::Display>(file: &str, what: &str, found: T, wanted: T) -> Result<(), String> {
    if found == wanted { Ok(()) } else { Err(format!("{file}: {found} {what} in Bevy, {wanted} in the source")) }
}

/// The entity of a drawn node: the one with a mesh child.
fn find(world: &mut World, node: &str) -> Result<(Entity, Entity), String> {
    let mut query = world.query::<(&Name, Entity, &Children)>();
    let candidates: Vec<(Entity, Vec<Entity>)> = query
        .iter(world)
        .filter(|(name, ..)| name.as_str() == node)
        .map(|(_, entity, children)| (entity, children.to_vec()))
        .collect();
    let mut found = candidates
        .into_iter()
        .filter_map(|(e, children)| Some((e, children.into_iter().find(|c| world.get::<Mesh3d>(*c).is_some())?)));
    found.next().ok_or(format!("no node `{node}` with a mesh"))
}

/// Does on the CPU what Bevy's vertex shader does, with the joints and weights Bevy worked out.
/// Returns the largest distance in millimetres.
fn compare(world: &mut World, node: &str, part: &Part) -> Result<f32, String> {
    let (parent, primitive) = find(world, node)?;
    let mesh = world.get::<Mesh3d>(primitive).expect("found by its mesh");
    let mesh = world.resource::<Assets<Mesh>>().get(mesh).ok_or("its mesh isn't loaded")?;
    same("mesh", "vertices", mesh.count_vertices(), part.vertices)?;
    let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
        return Err("no positions".into());
    };
    let morphs = mesh.morph_targets().map(|m| m.len() / part.vertices).unwrap_or(0);
    same("mesh", "face shapes", morphs, part.face_shapes)?;
    let shapes: Vec<(usize, f32)> = match world.get::<MorphWeights>(parent) {
        Some(weights) => weights.weights().iter().copied().enumerate().filter(|(_, w)| *w != 0.0).collect(),
        None => Vec::new(),
    };

    let skin = world.get::<SkinnedMesh>(primitive);
    same("mesh", "joints", skin.map_or(0, |s| s.joints.len()), part.joints)?;
    let place = |entity: Entity| world.get::<GlobalTransform>(entity).expect("everything has one").to_matrix();
    let joints: Vec<Mat4> = match skin {
        Some(skin) => {
            let inverse = world.resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes);
            let inverse = inverse.ok_or("no inverse bind poses")?;
            skin.joints.iter().zip(inverse.iter()).map(|(joint, inverse)| place(*joint) * *inverse).collect()
        }
        None => Vec::new(),
    };
    let still = place(primitive);
    let (indices, weights) =
        match (mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)) {
            (Some(VertexAttributeValues::Uint16x4(i)), Some(VertexAttributeValues::Float32x4(w))) => {
                (i.as_slice(), w.as_slice())
            }
            (None, None) if skin.is_none() => (&[][..], &[][..]),
            _ => return Err("skinned, but without joint indices and weights".into()),
        };

    let mut worst = 0.0_f32;
    for &(vertex, wanted) in &part.points {
        let mut p = Vec3::from(positions[vertex]);
        for &(shape, weight) in &shapes {
            p += mesh.morph_targets().expect("counted above")[shape * part.vertices + vertex].position * weight;
        }
        let moved = if joints.is_empty() {
            still.transform_point3(p)
        } else {
            let mut sum = Mat4::ZERO;
            for (joint, weight) in indices[vertex].iter().zip(weights[vertex]) {
                sum += joints[*joint as usize] * weight;
            }
            sum.transform_point3(p)
        };
        let distance = moved.distance(wanted) * 1000.0;
        if distance.is_nan() {
            return Ok(distance);
        }
        worst = worst.max(distance);
    }
    Ok(worst)
}

#[cfg(test)]
mod tests {
    use super::*;

    const COOKED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/cooked/test_character/");

    fn files() -> (std::path::PathBuf, Expected) {
        let folder = Path::new(COOKED);
        let expected = std::fs::read_to_string(folder.join("test_character.poses.json")).unwrap();
        (folder.join("test_character.model.ron"), serde_json::from_str(&expected).unwrap())
    }

    fn problem(path: &Path, expected: &Expected) -> String {
        let manifest = AssetManifest::load(path).unwrap();
        one_file(path, &manifest.gltf_path, &manifest, expected).unwrap_err()
    }

    /// Gate 3, for the character: nothing lost, and every pose as in the source.
    #[test]
    fn the_test_character_moves_in_bevy_as_in_its_source() {
        let (manifest, _) = files();
        println!("{}", check(&manifest, &Path::new(COOKED).join("test_character.poses.json")).unwrap());
    }

    #[test]
    fn a_vertex_two_millimetres_off_is_caught() {
        let (path, mut expected) = files();
        expected.moments.last_mut().unwrap().parts.values_mut().next().unwrap().points[3].1.y += 0.002;
        let error = problem(&path, &expected);
        assert!(error.contains("mm off"), "{error}");
    }

    #[test]
    fn a_texture_read_the_wrong_way_is_caught() {
        let (path, mut expected) = files();
        expected.textures[1].srgb = true;
        let error = problem(&path, &expected);
        assert!(error.contains("texture 1 is Bc7RgbaUnorm, but"), "{error}");
    }

    /// Flattens each face shape in turn, in the cooked file itself.
    #[test]
    fn a_lost_face_shape_is_caught() {
        let (path, expected) = files();
        let glb = std::fs::read(Path::new(COOKED).join("test_character.glb")).unwrap();
        let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + length]).unwrap();
        let number = |value: &serde_json::Value| value.as_u64().unwrap_or(0) as usize;
        let folder = std::env::temp_dir().join(format!("load-check-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(&path, folder.join("test_character.model.ron")).unwrap();
        let heads: Vec<_> = json["meshes"].as_array().unwrap().iter().filter(|m| !m["weights"].is_null()).collect();
        assert_eq!(heads.len(), 3);
        let mut missed = Vec::new();
        for shape in 0..30 {
            // A different level each time: every level is covered ten times.
            let head = heads[shape % 3];
            let accessor = &json["accessors"][number(&head["primitives"][0]["targets"][shape]["POSITION"])];
            let view = &json["bufferViews"][number(&accessor["bufferView"])];
            let (size, stride) = (12, number(&view["byteStride"]).max(12));
            let start = 28 + length + number(&view["byteOffset"]) + number(&accessor["byteOffset"]);
            let mut broken = glb.clone();
            for vertex in 0..number(&accessor["count"]) {
                broken[start + vertex * stride..][..size].fill(0);
            }
            std::fs::write(folder.join("test_character.glb"), broken).unwrap();
            let manifest = AssetManifest::load(&path).unwrap();
            match one_file(&folder.join("test_character.model.ron"), &manifest.gltf_path, &manifest, &expected) {
                Err(error) if error.contains(&format!("face shape {shape})")) => {}
                other => missed.push((shape, other)),
            }
        }
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(missed.is_empty(), "{missed:?}");
    }
}
