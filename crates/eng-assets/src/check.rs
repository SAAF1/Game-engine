//! Finds mistakes in a manifest while the message can still say what to fix.

use crate::*;
use std::collections::{HashMap, HashSet};
use std::path::Component;

pub(crate) type Check = Result<(), String>;

pub(crate) fn ensure(good: bool, problem: impl FnOnce() -> String) -> Check {
    if good { Ok(()) } else { Err(problem()) }
}

impl AssetManifest {
    /// Checks everything that can be checked without other files.
    pub fn check(&self) -> Check {
        inside("gltf_path", &self.gltf_path)?;
        if let Some(path) = &self.gltf_path_astc {
            inside("gltf_path_astc", path)?;
        }
        if let Some(path) = &self.pieces {
            inside("pieces", path)?;
        }
        self.check_lods()?;
        if let Some(shape) = &self.colliders {
            check_shape(shape, "colliders")?;
        }
        if let Some(ground) = &self.ground {
            inside("ground.file", &ground.file)?;
            check_pose(&ground.pose, "ground")?;
            ensure(ground.low.is_finite() && ground.high.is_finite() && ground.low < ground.high, || {
                format!("ground: low is {} and high is {}; low must be below high", ground.low, ground.high)
            })?;
        }
        if let Some(center) = self.center_of_mass {
            ensure(center.is_finite(), || "center_of_mass isn't a finite point".into())?;
        }
        if let Some(float) = &self.float {
            check_float(float)?;
        }
        if let Some(mask) = &self.interior_mask {
            check_mask(mask).map_err(|problem| format!("interior_mask: {problem}"))?;
        }
        self.holes.iter().try_for_each(Hole::check)?;
        let mut names = HashSet::new();
        for Socket { name, pose } in &self.sockets {
            ensure(!name.is_empty(), || "a socket has no name".into())?;
            ensure(names.insert(name), || format!("two sockets are called `{name}`; rename one"))?;
            check_pose(pose, &format!("socket `{name}`"))?;
        }
        Ok(())
    }

    fn check_lods(&self) -> Check {
        let mut above = f32::INFINITY;
        for (i, lod) in self.lods.iter().enumerate() {
            let height = lod.min_screen_height;
            ensure(!lod.nodes.is_empty(), || format!("lods[{i}] lists no nodes, so nothing would be drawn"))?;
            ensure((0.0..=20.0).contains(&height), || {
                format!("lods[{i}].min_screen_height is {height}; it counts in heights of the picture, 0 to 20")
            })?;
            ensure(height < above, || {
                format!(
                    "lods[{i}].min_screen_height is {height}, not below the one before; list the most detailed first"
                )
            })?;
            above = height;
        }
        Ok(())
    }

    /// Checks that the glTF files exist beside the manifest at `path` and have every node that `lods` names.
    pub fn check_gltf(&self, path: &Path) -> Result<(), AssetError> {
        for file in std::iter::once(&self.gltf_path).chain(&self.gltf_path_astc) {
            let file = path.parent().unwrap_or(Path::new("")).join(file);
            let fail = |message: String| AssetError { path: file.clone(), message };
            let names = node_names(&file).map_err(fail)?;
            for lod in &self.lods {
                for node in &lod.nodes {
                    ensure(names.contains(node), || {
                        format!("has no node `{node}`, which {} lists; cook the model again", path.display())
                    })
                    .map_err(fail)?;
                }
            }
        }
        self.check_pieces(path)
    }

    /// Checks that the glTF files were made with the list of pieces beside them. Their corners have its numbers, so with
    /// another list the wrong pieces would vanish. `path` is where this manifest was read from.
    pub fn check_pieces(&self, path: &Path) -> Result<(), AssetError> {
        let Some(list) = &self.pieces else { return Ok(()) };
        let folder = path.parent().unwrap_or(Path::new(""));
        let fail = |file: &Path, message: String| AssetError { path: file.to_owned(), message };
        let text = std::fs::read(folder.join(list)).map_err(|e| fail(&folder.join(list), e.to_string()))?;
        // FNV-1a, as `markOf` in the cooker.
        let mark = text.iter().fold(0x811c_9dc5_u32, |mark, byte| (mark ^ u32::from(*byte)).wrapping_mul(0x0100_0193));
        for file in std::iter::once(&self.gltf_path).chain(&self.gltf_path_astc).map(|file| folder.join(file)) {
            let made = gltf_json(&file).map_err(|e| fail(&file, e))?["scenes"][0]["extras"]["pieces"].as_u64();
            ensure(made == Some(mark.into()), || {
                format!("wasn't made with {}, which lists its pieces; cook the model again", list.display())
            })
            .map_err(|e| fail(&file, e))?;
        }
        Ok(())
    }
}

/// Names of all nodes in a `.glb`.
fn node_names(file: &Path) -> Result<HashSet<String>, String> {
    let json = gltf_json(file)?;
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    Ok(nodes.iter().filter_map(|node| node["name"].as_str().map(str::to_owned)).collect())
}

/// What a `.glb` says of itself, without its numbers.
fn gltf_json(file: &Path) -> Result<serde_json::Value, String> {
    use std::io::Read;
    let mut glb = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut head = [0; 20];
    glb.read_exact(&mut head).map_err(|_| "isn't a .glb file")?;
    ensure(head.starts_with(b"glTF"), || "isn't a .glb file".into())?;
    let length = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
    let mut json = Vec::new();
    glb.take(length.into()).read_to_end(&mut json).map_err(|e| e.to_string())?;
    serde_json::from_slice(&json).map_err(|e| format!("broken .glb: {e}"))
}

pub(crate) fn inside(field: &str, path: &Path) -> Check {
    // On Linux `..\x.png` and `C:\x.png` are ordinary names, but the same file has to work on Windows.
    let everywhere = path.to_str().is_some_and(|text| !text.contains(['\\', ':']));
    let plain = everywhere && path.components().all(|part| matches!(part, Component::Normal(_)));
    ensure(plain && path.components().next().is_some(), || {
        format!(
            "{field} is \"{}\"; it must be a path from the manifest's own folder, with `/` between folders and without `..`",
            path.display()
        )
    })
}

pub(crate) fn check_pose(pose: &Pose, place: &str) -> Check {
    ensure(pose.position.is_finite(), || format!("{place}: position isn't finite"))?;
    ensure((pose.rotation.length() - 1.0).abs() < 1e-3, || {
        format!("{place}: rotation {:?} doesn't have length 1; write it as (x, y, z, w)", pose.rotation.to_array())
    })
}

pub(crate) fn check_shape(shape: &Shape, place: &str) -> Check {
    let size = |name: &str, value: f32| {
        ensure(value.is_finite() && value > 0.0, || format!("{place}: {name} is {value}; it must be above 0"))
    };
    match shape {
        Shape::Box { half } => {
            ["half.x", "half.y", "half.z"].iter().zip(half.to_array()).try_for_each(|(n, v)| size(n, v))
        }
        Shape::Sphere { radius } => size("radius", *radius),
        Shape::Capsule { half_height, radius } | Shape::Cylinder { half_height, radius } => {
            size("half_height", *half_height).and(size("radius", *radius))
        }
        Shape::Hull { points } => {
            ensure(points.iter().all(|p| p.is_finite()), || format!("{place}: a point isn't finite"))?;
            ensure(!flat(points), || format!("{place}: the hull's {} points don't enclose any space", points.len()))
        }
        Shape::Compound { parts } => {
            ensure(!parts.is_empty(), || format!("{place}: the compound has no parts"))?;
            for (i, (pose, part)) in parts.iter().enumerate() {
                let place = format!("{place}, part {i}");
                check_pose(pose, &place)?;
                check_shape(part, &place)?;
            }
            Ok(())
        }
        Shape::Mesh { vertices, triangles } => {
            ensure(!triangles.is_empty(), || format!("{place}: the mesh has no triangles"))?;
            ensure(vertices.iter().all(|v| v.is_finite()), || format!("{place}: a vertex isn't finite"))?;
            ensure(triangles.iter().flatten().all(|i| (*i as usize) < vertices.len()), || {
                format!("{place}: a triangle uses a vertex that doesn't exist")
            })
        }
        Shape::Ground(ground) => ground.check().map_err(|e| format!("{place}: {e}")),
        Shape::Parts(_) => Err(format!("{place}: Parts is only for what a simulation writes itself")),
        Shape::FromModel => Err(format!("{place}: FromModel is only for scenarios; a model needs a real shape")),
    }
}

/// Whether all points lie within a tenth of a millimetre of one plane.
fn flat(points: &[Vec3]) -> bool {
    let Some(&a) = points.first() else { return true };
    let far = |score: &dyn Fn(Vec3) -> f32| points.iter().copied().max_by(|p, q| score(*p).total_cmp(&score(*q)));
    let b = far(&|p| p.distance(a)).unwrap_or(a) - a;
    let normal = b.cross(far(&|p| b.cross(p - a).length()).unwrap_or(a) - a).normalize_or_zero();
    points.iter().all(|p| normal.dot(*p - a).abs() < 1e-4)
}

fn check_float(float: &HullFloat) -> Check {
    ensure(!float.columns.is_empty(), || "float has no columns, so the model would sink".into())?;
    for (i, column) in float.columns.iter().enumerate() {
        ensure(
            column.bottom.is_finite()
                && column.height.is_finite()
                && column.height > 0.0
                && column.area.is_finite()
                && column.area > 0.0,
            || format!("float.columns[{i}]: height and area must be above 0, and bottom finite"),
        )?;
    }
    for (name, drag) in [("drag_vertical", float.drag_vertical), ("drag_horizontal", float.drag_horizontal)] {
        ensure((0.0..DRAG_LIMIT).contains(&drag), || {
            format!("float.{name} is {drag}; it must be from 0 to less than {DRAG_LIMIT}")
        })?;
    }
    let problem = float.slices.and_then(|slices| slices.problem());
    ensure(problem.is_none(), || format!("float.slices: {}", problem.unwrap_or_default()))?;
    Ok(())
}

fn check_mask(MaskMesh { vertices, triangles }: &MaskMesh) -> Check {
    ensure(vertices.iter().all(|v| v.is_finite()), || "a vertex isn't finite".into())?;
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    let mut volume = 0.0_f64;
    for &[a, b, c] in triangles {
        let corner = |i: u32| vertices.get(i as usize).map(|v| v.as_dvec3()).ok_or(format!("vertex {i} doesn't exist"));
        let (pa, pb, pc) = (corner(a)?, corner(b)?, corner(c)?);
        volume += pa.dot(pb.cross(pc)) / 6.0;
        for edge in [(a, b), (b, c), (c, a)] {
            *edges.entry(edge).or_default() += 1;
        }
    }
    for (&(a, b), &uses) in &edges {
        let back = edges.get(&(b, a)).copied().unwrap_or(0);
        ensure(uses == back, || {
            format!(
                "it isn't closed at the edge between vertices {a} and {b}; every edge needs a triangle on both sides, wound the same way"
            )
        })?;
    }
    ensure(volume > 0.0, || "it is empty or inside out; triangles must be counter-clockwise from outside".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake() -> AssetManifest {
        AssetManifest::load(&repo("scenarios/fake-hull.model.ron")).unwrap()
    }

    fn repo(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
    }

    #[track_caller]
    fn refused(change: impl FnOnce(&mut AssetManifest), because: &str) {
        let mut manifest = fake();
        change(&mut manifest);
        let problem = manifest.check().unwrap_err();
        assert!(problem.contains(because), "{problem}");
    }

    #[test]
    fn the_hand_written_manifest_is_fine() {
        // A ship can be taller than the picture and still be far enough away for a coarser level.
        let lod = |height| Lod { nodes: vec!["a".into()], min_screen_height: height };
        let mut manifest = fake();
        manifest.lods = vec![lod(20.0), lod(2.5), lod(0.0)];
        manifest.check().unwrap();
    }

    #[test]
    fn mistakes_are_explained() {
        let lod = |height| Lod { nodes: vec!["a".into()], min_screen_height: height };
        refused(|m| m.gltf_path = "../elsewhere.glb".into(), "without `..`");
        refused(|m| m.gltf_path = "/tmp/a.glb".into(), "manifest's own folder");
        refused(|m| m.pieces = Some("../wall.pieces.ron".into()), "without `..`");
        refused(|m| m.lods = vec![lod(0.1), lod(0.3)], "most detailed first");
        for height in [21.0, -0.1, f32::INFINITY, f32::NAN] {
            refused(|m| m.lods = vec![lod(height)], "0 to 20");
        }
        refused(|m| m.lods = vec![lod(2.0), lod(2.0)], "most detailed first");
        refused(|m| m.lods = vec![Lod { nodes: vec![], min_screen_height: 0.0 }], "nothing would be drawn");
        refused(|m| m.colliders = Some(Shape::FromModel), "only for scenarios");
        refused(|m| m.colliders = Some(Shape::Compound { parts: vec![] }), "no parts");
        refused(
            |m| m.colliders = Some(Shape::Hull { points: vec![Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::ONE.with_z(0.0)] }),
            "enclose",
        );
        refused(|m| m.float.as_mut().unwrap().columns[3].area = 0.0, "float.columns[3]");
        refused(|m| m.holes = vec![Hole { middle: Vec3::ZERO, half: Vec3::X }], "a size above 0");
        refused(|m| m.sockets.push(m.sockets[0].clone()), "two sockets");
        refused(|m| m.sockets[0].pose.rotation = DQuat::from_xyzw(0.0, 0.0, 0.0, 2.0), "length 1");
    }

    #[test]
    fn a_mask_must_be_closed_and_face_outwards() {
        refused(|m| m.interior_mask.as_mut().unwrap().triangles.truncate(11), "isn't closed");
        refused(|m| m.interior_mask.as_mut().unwrap().triangles.iter_mut().for_each(|t| t.reverse()), "inside out");
        refused(|m| m.interior_mask.as_mut().unwrap().triangles[0] = [0, 1, 99], "vertex 99");
    }

    #[test]
    fn a_missing_model_file_is_named() {
        let error = fake().check_gltf(&repo("scenarios/fake-hull.model.ron")).unwrap_err();
        assert!(error.path.ends_with("fake-hull.glb"));
    }

    #[test]
    fn the_cooked_character_is_complete() {
        let path = repo("assets/cooked/test_character/test_character.model.ron");
        let manifest = AssetManifest::load(&path).unwrap();
        manifest.check_gltf(&path).unwrap();
        assert_eq!(manifest.lods.len(), 3);
        assert!(manifest.gltf_for(false).ends_with("test_character.astc.glb"));
    }

    /// `name` in the folder for temporary files, with a manifest that has colliders of its own and a `list` of pieces.
    fn with_pieces(name: &str, mark: u32) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("eng-assets-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = r#"#![enable(implicit_some)] (gltf_path: "a.glb", pieces: "list", lods: [], sockets: [], colliders: Box(half: (1.0, 1.0, 1.0)))"#;
        std::fs::write(folder.join("a.model.ron"), text).unwrap();
        let json = format!(r#"{{"scenes":[{{"extras":{{"pieces":{mark}}}}}]}}"#);
        let sizes = [0, 0, json.len() as u32, 0].map(u32::to_le_bytes).concat();
        std::fs::write(folder.join("a.glb"), [b"glTF", &sizes[..], json.as_bytes()].concat()).unwrap();
        folder.join("a.model.ron")
    }

    #[test]
    fn a_missing_list_of_pieces_is_named_even_beside_own_colliders() {
        let error = AssetManifest::load(&with_pieces("missing", 0)).unwrap_err();
        assert!(error.path.ends_with("list"), "{error}");
    }

    #[test]
    fn a_picture_made_with_another_list_is_refused() {
        // What the cooker's own test has for the same text.
        let path = with_pieces("another", 0x1a47_e90b);
        let list = path.with_file_name("list");
        let manifest = AssetManifest { pieces: Some("list".into()), gltf_path: "a.glb".into(), ..fake() };
        std::fs::write(&list, "abc").unwrap();
        manifest.check_pieces(&path).unwrap();
        std::fs::write(&list, "abd").unwrap();
        let error = manifest.check_pieces(&path).unwrap_err();
        assert!(error.message.contains("cook the model again") && error.path.ends_with("a.glb"), "{error}");
    }
}
