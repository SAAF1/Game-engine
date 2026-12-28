//! Makes a scene heavier, to find out what breaks first: every floating thing with a model of its own, larger, and with
//! more people. Writes ordinary files, so that every program can play the result.

use eng_assets::AssetManifest;
use eng_core::{DVec3, Motion, Pose};
use eng_physics::{BodyDesc, BodyKind, CharacterDesc, Layer, PhysicsApi, PhysicsError, Shape, World};
use eng_sim::{Follow, Person, Scenario};
use std::path::{Path, PathBuf};

#[derive(clap::Args, Clone, Copy, Debug, PartialEq)]
pub struct Bigger {
    /// For tests of speed: play a copy of the scenario in which every floating model has files of its own, so that no two
    /// share meshes, materials or pictures
    #[arg(long, requires = "benchmark")]
    pub own_models: bool,
    /// The same, and those models are this many times as large, with everything around them
    #[arg(long, requires = "benchmark", default_value_t = 1.0)]
    pub stretch: f64,
    /// The same, with this many people on each. Those who are more than now stand on two floors below the others, for
    /// which it needs a `--stretch` of at least 1.5
    #[arg(long, requires = "benchmark", default_value_t = 0)]
    pub people_each: usize,
}

/// Between two floors, metres.
const STOREY: f64 = 2.1;
const FLOORS: usize = 2;
/// Free space around everyone, metres.
const SPARE: f64 = 0.05;

impl Bigger {
    /// The scenario to play instead of `file`, which lies beside it. The models go into a folder beside their own.
    pub fn write(&self, file: &Path) -> Result<PathBuf, String> {
        if !self.own_models && self.stretch == 1.0 && self.people_each == 0 {
            return Ok(file.to_owned());
        }
        if !(1.0..=4.0).contains(&self.stretch) || self.people_each > 0 && self.stretch < 1.5 {
            return Err("--stretch must be 1 to 4, and at least 1.5 with --people-each".into());
        }
        let mut scene = Scenario::load(file).map_err(|e| e.to_string())?;
        let by = self.stretch;
        let ships: Vec<(usize, String)> = (scene.objects.iter().enumerate())
            .filter(|(_, object)| object.push.is_some())
            .filter_map(|(i, object)| Some((i, object.model.clone()?)))
            .collect();
        let before: Vec<Pose> = ships.iter().map(|(i, _)| scene.objects[*i].body.pose).collect();
        if before.is_empty() {
            return Err(format!("nothing in {} has a model and something that pushes it", file.display()));
        }
        // Everything keeps its place on or beside the thing nearest to it.
        let apart = DVec3::new(by, 1.0, by);
        let nearest = |at: DVec3| {
            let far = |i: &usize| before[*i].position.distance_squared(at);
            (0..before.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
        };
        let moved = |at: DVec3| {
            let old = before[nearest(at)];
            let new = Pose { position: old.position * apart, ..old };
            new.point_to_world(old.point_to_local(at) * by)
        };
        let mut aboard = vec![Vec::new(); ships.len()];
        for person in &mut scene.characters {
            let on = nearest(person.value.position);
            aboard[on].push(before[on].point_to_local(person.value.position) * by);
            person.value.position = moved(person.value.position);
        }
        for object in &mut scene.objects {
            object.body.pose.position = moved(object.body.pose.position);
        }
        let (volume, turning) = (by.powi(3), by.powi(4));
        for (number, (i, model)) in ships.iter().enumerate() {
            let object = &mut scene.objects[*i];
            object.body.mass *= volume;
            object.body.center_of_mass = object.body.center_of_mass.map(|at| at * by);
            if let Some(push) = &mut object.push {
                push.force *= volume;
                push.at *= by;
                for sail in push.sails.iter_mut().flat_map(|sails| &mut sails.each) {
                    sail.at *= by;
                    sail.area *= by * by;
                }
                if let Some(helm) = &mut push.helm {
                    helm.at *= by;
                    helm.force *= turning;
                    helm.most *= turning;
                    helm.reach *= by;
                    helm.course.iter_mut().for_each(|(x, z)| (*x, *z) = (*x * by, *z * by));
                }
            }
            let people = &aboard[number];
            let more = self.people_each.saturating_sub(people.len());
            let floors = if more > 0 { floors(people) } else { Vec::new() };
            let name = format!("{number}");
            let (model, colliders) = copy(&file.with_file_name(format!("{model}.model.ron")), &name, by, &floors)?;
            object.model = Some(model);
            let pose = object.body.pose;
            let like = scene.characters.iter().find(|person| nearest(person.value.position / apart) == number);
            let Some(like) = like.cloned().filter(|_| more > 0) else { continue };
            let wider = CharacterDesc { radius: like.value.radius + SPARE, ..like.value };
            let fit = |at: &[DVec3]| fit(&colliders, &wider, at).map_err(|e| e.to_string());
            for at in places(&floors, more, fit)? {
                let mut person =
                    Person { name: format!("more {}", scene.characters.len()), stands: None, ..like.clone() };
                person.value.position = pose.point_to_world(at);
                scene.characters.push(person);
            }
        }
        for camera in &mut scene.cameras {
            // What stands still in the world has nothing to do with a size.
            if camera.follow != Follow::World {
                camera.position *= by;
                camera.look_at *= by;
                camera
                    .path
                    .iter_mut()
                    .for_each(|key| (key.position, key.look_at) = (key.position * by, key.look_at * by));
            }
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy().replace(".scenario.ron", "");
        let result = file.with_file_name(format!("{name}.bigger.scenario.ron"));
        save(&result, &scene)?;
        Ok(result)
    }
}

/// Middle and half size of each floor below people who stand at `people`.
fn floors(people: &[DVec3]) -> Vec<(DVec3, DVec3)> {
    let low = people.iter().copied().fold(DVec3::INFINITY, DVec3::min);
    let high = people.iter().copied().fold(DVec3::NEG_INFINITY, DVec3::max);
    let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5);
    // They stand up to a metre above the planks at first, and fall.
    (0..FLOORS)
        .map(|floor| low.y - 1.2 - STOREY * (floor as f64 + 1.0))
        .map(|top| (middle.with_y(top - 0.05), half.with_y(0.05)))
        .collect()
}

/// Places for `many` people on `floors`, evenly, and only such that `fit`.
fn places(
    floors: &[(DVec3, DVec3)],
    many: usize,
    fit: impl Fn(&[DVec3]) -> Result<Vec<DVec3>, String>,
) -> Result<Vec<DVec3>, String> {
    let each = many.div_ceil(floors.len().max(1));
    let mut places = Vec::new();
    for floor in floors {
        // Closer rows until enough of them fit.
        let mut tried = each;
        let fitting = loop {
            let fitting = fit(&rows(floor, tried))?;
            if fitting.len() >= each {
                break fitting;
            }
            tried += tried / 10 + 1;
            if tried > each * 4 {
                return Err(format!("no room for {each} people on a floor, only for {}", fitting.len()));
            }
        };
        places.extend((0..each).map(|i| fitting[i * fitting.len() / each]));
    }
    places.truncate(many);
    Ok(places)
}

/// `many` places in rows on a floor.
fn rows((middle, half): &(DVec3, DVec3), many: usize) -> Vec<DVec3> {
    let across = ((many as f64 * half.x / half.z).sqrt().ceil() as usize).max(1);
    let along = many.div_ceil(across);
    let share = |i: usize, of: usize| ((i as f64 + 0.5) / of as f64 * 2.0 - 1.0) * 0.95;
    let at = |i: usize| DVec3::new(share(i % across, across), 0.0, share(i / across, along));
    (0..many).map(|i| *middle + at(i) * *half + DVec3::Y * (half.y + 0.02)).collect()
}

/// Where someone like `who` stands at those of `places` in `shape` that have room.
fn fit(shape: &Shape, who: &CharacterDesc, places: &[DVec3]) -> Result<Vec<DVec3>, PhysicsError> {
    let mut world = World::new();
    world.add_body(&BodyDesc {
        kind: BodyKind::Static,
        layer: Layer::Hull,
        shape: shape.clone(),
        pose: Pose::IDENTITY,
        motion: Motion::default(),
        mass: 1.0,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    })?;
    // Nobody pushes anybody, so they can all try at once.
    let people: Vec<_> = (places.iter())
        .filter_map(|at| Some((*at, world.add_character(&CharacterDesc { position: *at, ..*who }).ok()?)))
        .collect();
    for _ in 0..60 {
        world.step()?;
    }
    // Up or down is fine: a deck of the ship itself may lie a little higher than the floor.
    let stays = |(at, id): &(DVec3, _)| {
        let now = world.character(*id).ok().filter(|now| now.resting)?.position;
        (now.with_y(at.y).distance(*at) < SPARE && (now.y - at.y).abs() < STOREY / 2.0).then_some(now)
    };
    Ok(people.iter().filter_map(stays).collect())
}

/// Copies a model with all its files, `by` times as large and with more `floors`. Returns its new name and its
/// collision shape.
fn copy(manifest: &Path, name: &str, by: f64, floors: &[(DVec3, DVec3)]) -> Result<(String, Shape), String> {
    let mut model = AssetManifest::load(manifest).map_err(|e| e.to_string())?;
    let folder = manifest.parent().and_then(Path::parent).ok_or("a model needs a folder of its own")?;
    // A folder in a folder: pictures lie beside the model's folder, and each copy has pictures of its own too.
    let folder = folder.join("own_models").join(name).join("model");
    let problem = |e: std::io::Error| format!("{}: {e}", folder.display());
    std::fs::create_dir_all(&folder).map_err(problem)?;
    // A package may hold only one of the two files. The program does without the other.
    model.gltf_path_astc = model.gltf_path_astc.take().filter(|file| manifest.with_file_name(file).exists());
    for file in std::iter::once(&mut model.gltf_path).chain(&mut model.gltf_path_astc) {
        let old = std::fs::read(manifest.with_file_name(&*file)).map_err(|e| format!("{}: {e}", file.display()))?;
        *file = file.file_name().unwrap_or_default().into();
        let (new, others) = larger(&old, by)?;
        std::fs::write(folder.join(&*file), new).map_err(problem)?;
        for other in others {
            let to = folder.join(&other);
            std::fs::create_dir_all(to.parent().unwrap_or(&folder)).map_err(problem)?;
            std::fs::copy(manifest.with_file_name(&other), to).map_err(|e| format!("{other}: {e}"))?;
        }
    }
    let mut colliders = model.colliders.take().unwrap_or(Shape::Compound { parts: Vec::new() });
    stretch(&mut colliders, by);
    if let Shape::Compound { parts } = &mut colliders {
        let slab = |(at, half): &(DVec3, DVec3)| {
            (Pose { position: *at, ..Pose::IDENTITY }, Shape::Box { half: half.as_vec3() })
        };
        parts.extend(floors.iter().map(slab));
    }
    model.colliders = Some(colliders.clone());
    model.center_of_mass = model.center_of_mass.map(|at| at * by);
    for column in model.float.iter_mut().flat_map(|float| &mut float.columns) {
        column.bottom *= by;
        column.height *= by;
        column.area *= by * by;
    }
    model.interior_mask.iter_mut().flat_map(|mask| &mut mask.vertices).for_each(|at| *at *= by as f32);
    model.sockets.iter_mut().for_each(|socket| socket.pose.position *= by);
    let stem = manifest.file_name().unwrap_or_default().to_string_lossy().replace(".model.ron", "");
    let folder = std::path::absolute(&folder).map_err(|e| e.to_string())?;
    let result = folder.join(&stem).display().to_string();
    save(&folder.join(format!("{stem}.model.ron")), &model)?;
    Ok((result, colliders))
}

fn stretch(shape: &mut Shape, by: f64) {
    let each = by as f32;
    match shape {
        Shape::Box { half } => *half *= each,
        Shape::Sphere { radius } => *radius *= each,
        Shape::Capsule { half_height, radius } => (*half_height, *radius) = (*half_height * each, *radius * each),
        Shape::Hull { points } | Shape::Mesh { vertices: points, .. } => points.iter_mut().for_each(|at| *at *= each),
        Shape::Compound { parts } => parts.iter_mut().for_each(|(pose, part)| {
            pose.position *= by;
            stretch(part, by);
        }),
        Shape::Ground(_) | Shape::FromModel => {}
    }
}

/// The same `.glb` file with every outermost node `by` times as large, and the files it needs beside itself.
fn larger(glb: &[u8], by: f64) -> Result<(Vec<u8>, Vec<String>), String> {
    let word = |at: usize| glb.get(at..at + 4).map(|word| u32::from_le_bytes(word.try_into().unwrap()));
    let long = word(12).filter(|_| glb.starts_with(b"glTF")).ok_or("not a .glb file")? as usize;
    let text = glb.get(20..20 + long).ok_or("a .glb file that ends too early")?;
    let mut json: serde_json::Value = serde_json::from_slice(text).map_err(|e| e.to_string())?;
    let list = |json: &serde_json::Value| json.as_array().cloned().unwrap_or_default();
    let outermost: Vec<_> = list(&json["scenes"]).iter().flat_map(|scene| list(&scene["nodes"])).collect();
    for node in outermost.iter().filter_map(|node| node.as_u64()) {
        let node = &mut json["nodes"][node as usize];
        if !node["matrix"].is_null() {
            return Err("a node with a matrix can't be made larger".into());
        }
        for (what, usual) in [("translation", 0.0), ("scale", 1.0)] {
            let now = |i: usize| node[what][i].as_f64().unwrap_or(usual) * by;
            node[what] = serde_json::json!([now(0), now(1), now(2)]);
        }
    }
    let needed = [list(&json["images"]), list(&json["buffers"])].concat();
    let needed = needed.iter().filter_map(|file| file["uri"].as_str());
    let needed = needed.filter(|uri| !uri.starts_with("data:")).map(str::to_string).collect();
    let mut text = json.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let rest = &glb[20 + long..];
    let whole = 20 + text.len() + rest.len();
    let head = [&glb[..8], &(whole as u32).to_le_bytes(), &(text.len() as u32).to_le_bytes(), &glb[16..20]].concat();
    Ok(([&head, &text[..], rest].concat(), needed))
}

fn save(file: &Path, what: &impl serde::Serialize) -> Result<(), String> {
    let text = ron::to_string(what).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| format!("{}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_model_keeps_everything_but_its_size() {
        let nodes = r#"{"images":[{"uri":"../a.png"},{}],"scenes":[{"nodes":[1]}],"nodes":[{"name":"b"},{"children":[0],"translation":[1,2,3]}]}"#;
        let mut glb = [&b"glTF\x02\0\0\0"[..], &[0; 4], &(nodes.len() as u32).to_le_bytes(), b"JSON"].concat();
        glb.extend([nodes.as_bytes(), b"\x04\0\0\0BIN\0abcd"].concat());
        let (large, needed) = larger(&glb, 2.0).unwrap();
        assert_eq!(needed, ["../a.png"]);
        assert_eq!(u32::from_le_bytes(large[8..12].try_into().unwrap()) as usize, large.len());
        assert!(large.ends_with(b"\x04\0\0\0BIN\0abcd"));
        let long = u32::from_le_bytes(large[12..16].try_into().unwrap()) as usize;
        let json: serde_json::Value = serde_json::from_slice(&large[20..20 + long]).unwrap();
        assert_eq!(json["nodes"][1]["translation"], serde_json::json!([2.0, 4.0, 6.0]));
        assert_eq!(json["nodes"][1]["scale"], serde_json::json!([2.0, 2.0, 2.0]));
        assert_eq!(json["nodes"][0], serde_json::json!({"name": "b"}));
    }

    #[test]
    fn everyone_gets_a_place_of_his_own() {
        let floors = floors(&[DVec3::new(-4.0, 3.0, -15.0), DVec3::new(4.0, 3.0, 15.0)]);
        let places = places(&floors, 700, |at| Ok(at.to_vec())).unwrap();
        assert_eq!(places.len(), 700);
        for (i, at) in places.iter().enumerate() {
            assert!(places[..i].iter().all(|other| other.distance(*at) > 0.6), "two people at {at}");
        }
    }

    #[test]
    fn nobody_stands_where_there_is_no_room() {
        let floor = (DVec3::ZERO, DVec3::new(4.0, 0.05, 8.0));
        let part = |position, half: DVec3| (Pose { position, ..Pose::IDENTITY }, Shape::Box { half: half.as_vec3() });
        // Two walls with 0.4 m between them.
        let wall = |x| part(DVec3::new(x, 1.0, 0.0), DVec3::new(0.1, 1.0, 8.0));
        let shape = Shape::Compound { parts: vec![part(floor.0, floor.1), wall(-0.3), wall(0.3)] };
        let who = CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position: DVec3::ZERO };
        assert!(rows(&floor, 100).iter().any(|at| at.x.abs() < 0.7));
        let places = places(&[floor], 100, |at| fit(&shape, &who, at).map_err(|e| e.to_string())).unwrap();
        assert_eq!(places.len(), 100);
        assert!(places.iter().all(|at| at.x.abs() > 0.7), "{places:?}");
    }
}
