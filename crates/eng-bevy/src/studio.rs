//! Keeps a scene loaded and takes pictures on request, so that trying something out takes a second or two.
//! Dev builds only. `cargo xtask snap` sends an [`Order`] through Bevy Remote Protocol.

use crate::{
    capture::{Director, From, Step, Take, spawn_camera},
    cinema::{Cinema, Rain},
    look::{Look, Quality, Without},
    remote::RemoteServer,
    scene::{Eye, Hits, SceneCamera, SceneData, SceneSet, Thing},
    shaders::ShaderProblems,
    surface::Wetness,
};
use bevy::{
    camera::{primitives::Aabb, visibility::RenderLayers},
    prelude::*,
    remote::{BrpError, BrpResult, RemotePlugin, error_codes::INVALID_PARAMS},
};
use eng_core::DVec3;
use eng_sim::{Light, SimApi};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    marker::PhantomData,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Everything that is left out stays as it was for the last picture, except `focus`, `only` and `off`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    /// Where to save the picture: a PNG inside `out`.
    pub file: PathBuf,
    /// A camera of the scenario.
    pub camera: Option<String>,
    /// Or any other view: where from, what at, and the height of the view in degrees.
    pub view: Option<(DVec3, DVec3, f64)>,
    /// Seconds into the scenario. Going back plays it again from the start.
    pub at: Option<f64>,
    pub light: Option<Light>,
    pub quality: Option<Quality>,
    pub size: Option<(u32, u32)>,
    /// Turn and zoom until this object or character fills the picture.
    pub focus: Option<String>,
    /// Draw nothing but this object or character, and the sky.
    pub only: Option<String>,
    /// See [`Wetness`] and [`Rain`]. The light no longer has a say in what is given here.
    pub wet: Option<f32>,
    pub rain: Option<f32>,
    /// Effects to leave out: shadows, occlusion, smoothing, glow, wet_mirror, one_mirror_ray.
    #[serde(default)]
    pub off: Vec<String>,
    /// Stays until the studio closes.
    pub paint: Option<Paint>,
}

/// New values for the plain materials of one object or character.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Paint {
    pub on: String,
    /// sRGB, 0 to 1.
    pub color: Option<[f32; 3]>,
    pub roughness: Option<f32>,
    pub metallic: Option<f32>,
}

pub(crate) struct Studio<S> {
    scenario: PathBuf,
    sim: PhantomData<fn() -> S>,
}

impl<S> Studio<S> {
    pub fn new(scenario: &Path) -> Self {
        Self { scenario: scenario.to_owned(), sim: PhantomData }
    }
}

#[derive(Resource)]
struct Desk {
    scenario: PathBuf,
    waiting: Option<Order>,
    working: Option<Working>,
    /// Of the last order: its cost, or what went wrong.
    result: Option<Result<Value, String>>,
    from: Option<From>,
    at: f64,
    size: (u32, u32),
    wet: Option<f32>,
    rain: Option<f32>,
}

struct Working {
    started: Instant,
    focus: Option<String>,
    /// Pictures finished before this one.
    before: usize,
}

impl<S: SimApi + Send + Sync + 'static> Plugin for Studio<S> {
    fn build(&self, app: &mut App) {
        // It can draw a man without his ship.
        app.insert_resource(crate::scene::Crowd::BehindPlanksToo)
            .insert_resource(Desk {
                scenario: self.scenario.clone(),
                waiting: None,
                working: None,
                result: None,
                from: None,
                at: 0.0,
                size: (1280, 720),
                wet: None,
                rain: None,
            })
            .add_plugins((RemotePlugin::default()
                .with_method_main("studio.order", take_order)
                .with_method_main("studio.result", result),))
            .add_systems(First, rest)
            .add_systems(Update, (start::<S>, finish::<S>).chain().before(SceneSet::Camera))
            .add_systems(Update, weather.after(start::<S>).before(SceneSet::Camera))
            .add_systems(Update, focus.after(SceneSet::Camera).before(SceneSet::Draw));
    }
}

fn take_order(In(order): In<Option<Value>>, mut desk: ResMut<Desk>, data: Res<SceneData>) -> BrpResult {
    let refuse = |message: String| BrpError { code: INVALID_PARAMS, message, data: None };
    let mut order: Order = serde_json::from_value(order.unwrap_or_default()).map_err(|e| refuse(e.to_string()))?;
    if desk.waiting.is_some() || desk.working.is_some() {
        return Err(refuse("still busy with the last picture".into()));
    }
    let cameras: Vec<_> = data.scenario.cameras.iter().map(|c| c.name.as_str()).collect();
    if let Some(name) = &order.camera
        && !cameras.contains(&name.as_str())
    {
        return Err(refuse(format!("there is no camera `{name}`. The scenario has: {}", cameras.join(", "))));
    }
    let objects = data.scenario.objects.iter().map(|o| o.name.as_str());
    let things: Vec<_> = objects.chain(data.scenario.characters.iter().map(|c| c.name.as_str())).collect();
    for name in [&order.focus, &order.only, &order.paint.as_ref().map(|p| p.on.clone())].into_iter().flatten() {
        if !things.contains(&name.as_str()) {
            return Err(refuse(format!("there is no `{name}`. The scenario has: {}", things.join(", "))));
        }
    }
    without(&order.off).map_err(refuse)?;
    order.file = inside_out(&order.file).map_err(refuse)?;
    let last = data.scenario.duration + PAST_THE_END;
    if order.at.is_some_and(|at| !(0.0..=last).contains(&at)) {
        return Err(refuse(format!(
            "--at must be from 0 to {last} s, because the scenario lasts {} s",
            data.scenario.duration
        )));
    }
    let numbers = order
        .view
        .iter()
        .flat_map(|(from, to, degrees)| from.to_array().into_iter().chain(to.to_array()).chain([*degrees]));
    if !numbers.clone().all(f64::is_finite)
        || order.view.is_some_and(|(from, to, degrees)| from == to || !(0.1..=170.0).contains(&degrees))
    {
        return Err(refuse("a view needs two different places and 0.1 to 170 degrees".into()));
    }
    if order.size.is_some_and(|(width, height)| !(16..=8192).contains(&width) || !(16..=8192).contains(&height)) {
        return Err(refuse("a picture can be 16 to 8192 pixels wide and high".into()));
    }
    desk.result = None;
    desk.waiting = Some(order);
    Ok(json!("working"))
}

/// How long after its end a scenario may still be played, in seconds.
const PAST_THE_END: f64 = 60.0;

/// The full path, if it is a PNG in the folder `out`. Requests must not be able to overwrite anything else.
fn inside_out(file: &Path) -> Result<PathBuf, String> {
    let refuse = |why: String| format!("can't save {}: {why}", file.display());
    if file.extension().is_none_or(|e| e != "png") {
        return Err(refuse("the name must end in .png".into()));
    }
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else { return Err(refuse("no name".into())) };
    let folder = folder.canonicalize().map_err(|e| refuse(format!("{}: {e}", folder.display())))?;
    let out = Path::new("out").canonicalize().map_err(|e| refuse(format!("out: {e}")))?;
    if !folder.starts_with(&out) {
        return Err(refuse(format!("pictures go inside {}", out.display())));
    }
    let full = folder.join(name);
    // Also refuses a link that leads elsewhere.
    if full.symlink_metadata().is_ok_and(|found| !found.is_file()) {
        return Err(refuse("that isn't a normal file".into()));
    }
    Ok(full)
}

fn result(_: In<Option<Value>>, desk: Res<Desk>) -> BrpResult {
    Ok(match &desk.result {
        None => json!({"state": "working"}),
        Some(Ok(cost)) => json!({"state": "done", "cost": cost}),
        Some(Err(problem)) => json!({"state": "failed", "problem": problem}),
    })
}

/// Every light brings its own, so this says again what was asked for.
fn weather(desk: Res<Desk>, mut wetness: ResMut<Wetness>, mut rain: ResMut<Rain>) {
    if let Some(wet) = desk.wet {
        wetness.set_if_neq(Wetness(wet));
    }
    if let Some(wanted) = desk.rain {
        rain.set_if_neq(Rain(wanted));
    }
}

fn without(names: &[String]) -> Result<Without, String> {
    let mut without = Without::default();
    for name in names {
        *match name.as_str() {
            "shadows" => &mut without.shadows,
            "occlusion" => &mut without.occlusion,
            "smoothing" => &mut without.smoothing,
            "glow" => &mut without.glow,
            "wet_mirror" => &mut without.wet_mirror,
            "one_mirror_ray" => &mut without.one_mirror_ray,
            _ => {
                let names = "shadows, occlusion, smoothing, glow, wet_mirror, one_mirror_ray";
                return Err(format!("`{name}` can't be left out. Choose from {names}"));
            }
        } = true;
    }
    Ok(without)
}

/// Draws nothing and hardly uses the processor while there is nothing to do. The camera is removed, because
/// Bevy 0.20.1 crashes if one that is lit by the sky is only switched off.
fn rest(mut commands: Commands, desk: Res<Desk>, cameras: Query<Entity, With<SceneCamera>>) {
    if desk.waiting.is_none() && desk.working.is_none() {
        cameras.iter().for_each(|camera| commands.entity(camera).despawn());
        std::thread::sleep(Duration::from_millis(100));
    }
}

const NORMAL: RenderLayers = RenderLayers::layer(0);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn start<S: SimApi + Send + Sync + 'static>(
    mut commands: Commands,
    mut desk: ResMut<Desk>,
    mut director: ResMut<Director<S>>,
    mut hits: ResMut<Hits>,
    mut look: ResMut<Look>,
    mut effects: ResMut<Without>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (data, cinema): (Res<SceneData>, Option<Res<Cinema>>),
    old: Query<Entity, With<SceneCamera>>,
    things: Query<(Entity, &Thing)>,
    children: Query<&Children>,
    painted: Query<&MeshMaterial3d<StandardMaterial>>,
    meshes: Query<(), (With<Mesh3d>, bevy::ecs::query::Without<crate::character::NotWorn>)>,
    mut welcomed: Local<bool>,
) {
    if !matches!(director.step, Step::Next) {
        return;
    }
    if !std::mem::replace(&mut *welcomed, true) {
        println!("the studio is ready");
    }
    let Some(order) = desk.waiting.take() else { return };
    let started = Instant::now();
    let from = match (order.view, order.camera) {
        (Some((position, target, fov_deg)), _) => {
            let looking = Transform::default().looking_to((target - position).as_vec3(), Vec3::Y);
            From::Eye(Eye { position, rotation: looking.rotation.as_dquat(), fov_deg })
        }
        (None, Some(camera)) => From::Camera(camera),
        (None, None) => match (desk.from.clone(), data.scenario.cameras.first()) {
            (Some(last), _) => last,
            (None, Some(first)) => From::Camera(first.name.clone()),
            (None, None) => From::Eye(Eye::default()),
        },
    };
    desk.from = Some(from.clone());
    desk.at = order.at.unwrap_or(desk.at);
    if desk.at < director.player.get_mut().expect("nothing panics while holding this").sim().frame().time {
        match S::load(&desk.scenario) {
            // Compares the text, because the scene that is loaded was built from it.
            Ok(sim) if format!("{:?}", sim.scenario()) != format!("{:?}", data.scenario) => {
                desk.result = Some(Err("the scenario file has changed. Close the studio and open it again".into()));
                return;
            }
            Ok(sim) => director.start_over(sim),
            Err(error) => {
                desk.result = Some(Err(error.to_string()));
                return;
            }
        }
        hits.0.clear();
    }

    if let Some(light) = order.light
        && let Some(Err(problem)) = cinema.map(|cinema| cinema.in_light(light))
    {
        desk.result = Some(Err(problem));
        return;
    }
    let wanted = Look { light: order.light.unwrap_or(look.light), quality: order.quality.unwrap_or(look.quality) };
    look.set_if_neq(wanted);
    effects.set_if_neq(without(&order.off).unwrap_or_default());

    let of = |name: &str| things.iter().find(|(_, thing)| thing.name() == name).map(|(entity, _)| entity);
    // One object alone gets a layer that the camera then looks at. The sun shines on both.
    let alone = RenderLayers::layer(1);
    for (root, _) in &things {
        for entity in children.iter_descendants(root).filter(|e| meshes.contains(*e)) {
            commands.entity(entity).remove::<RenderLayers>();
        }
    }
    if let Some(root) = order.only.as_deref().and_then(of) {
        for entity in children.iter_descendants(root).filter(|e| meshes.contains(*e)) {
            commands.entity(entity).insert(NORMAL.union(&alone));
        }
    }
    if let Some(paint) = &order.paint
        && let Some(root) = of(&paint.on)
    {
        for entity in children.iter_descendants(root) {
            // A copy, because other objects may share the material.
            let Some(mut material) = painted.get(entity).ok().and_then(|m| materials.get(&m.0)).cloned() else {
                continue;
            };
            if let Some([red, green, blue]) = paint.color {
                material.base_color = Color::srgb(red, green, blue);
            }
            material.perceptual_roughness = paint.roughness.unwrap_or(material.perceptual_roughness);
            material.metallic = paint.metallic.unwrap_or(material.metallic);
            commands.entity(entity).insert(MeshMaterial3d(materials.add(material)));
        }
    }

    // A new camera each time: simpler than undoing everything the last light and quality added.
    old.iter().for_each(|camera| commands.entity(camera).despawn());
    desk.size = order.size.unwrap_or(desk.size);
    desk.wet = order.wet.or(desk.wet);
    desk.rain = order.rain.or(desk.rain);
    let layers = if order.only.is_some() { alone } else { NORMAL };
    director.last = None;
    director.target = spawn_camera(&mut commands, &mut images, desk.size.0, desk.size.1, layers);
    director.trouble = None;
    desk.working = Some(Working { started, focus: order.focus, before: director.report.shots.len() });
    let at = desk.at;
    director.todo.push_back(Take { at, from, file: order.file.to_string_lossy().into_owned() });
}

fn finish<S: SimApi + Send + Sync + 'static>(
    mut desk: ResMut<Desk>,
    mut director: ResMut<Director<S>>,
    shaders: Res<ShaderProblems>,
) {
    if desk.working.is_none() {
        return;
    }
    if director.pending == 0
        && let Some(problem) = director.trouble.take()
    {
        director.todo.clear();
        director.step = Step::Next;
        desk.result = Some(Err(problem));
        desk.working = None;
        return;
    }
    let Some(working) = &desk.working else { return };
    if director.report.shots.len() == working.before || director.pending > 0 {
        return;
    }
    let problems = shaders.list();
    desk.result = Some(if problems.is_empty() {
        let mut cost = serde_json::to_value(director.report.shots.last()).expect("plain data");
        cost["seconds"] = json!(working.started.elapsed().as_secs_f32());
        Ok(cost)
    } else {
        Err(problems.join("\n"))
    });
    desk.working = None;
}

/// Turns the camera and narrows its view, without moving it, so that perspective stays the same.
#[allow(clippy::type_complexity)]
fn focus(
    desk: Res<Desk>,
    things: Query<(Entity, &Thing)>,
    children: Query<&Children>,
    bounds: Query<&Aabb>,
    mut access: ParamSet<(TransformHelper, Query<(&mut Transform, &mut Projection), With<SceneCamera>>)>,
) {
    let Some(name) = desk.working.as_ref().and_then(|w| w.focus.as_ref()) else { return };
    let Some((root, _)) = things.iter().find(|(_, thing)| thing.name() == name) else { return };
    let places = access.p0();
    let Ok(place) = places.compute_global_transform(root) else { return };
    let back = place.affine().inverse();
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for entity in children.iter_descendants(root) {
        let (Ok(bounds), Ok(at)) = (bounds.get(entity), places.compute_global_transform(entity)) else { continue };
        let local = back * at.affine();
        for i in 0..8 {
            let sign = Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32) * 2.0 - Vec3::ONE;
            let corner = local.transform_point3(Vec3::from(bounds.center) + Vec3::from(bounds.half_extents) * sign);
            (low, high) = (low.min(corner), high.max(corner));
        }
    }
    if low.x > high.x {
        return;
    }
    for (mut transform, mut projection) in &mut access.p1() {
        // Both are relative to `Origin`. Objects are only moved after this, so at most one step behind.
        let center = place.transform_point((low + high) / 2.0);
        let radius = (high - low).length() / 2.0;
        let distance = center.distance(transform.translation);
        let up = transform.up();
        transform.look_at(center, up);
        if let Projection::Perspective(lens) = &mut *projection {
            lens.fov = if distance > radius { 2.0 * (radius / distance).asin() * 1.05 } else { lens.fov };
        }
    }
}

/// Reserves the studio's port. Do this before loading anything.
pub fn reserve() -> Result<RemoteServer, String> {
    RemoteServer::open(crate::remote::STUDIO_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_only_go_inside_out() {
        std::fs::create_dir_all("out/studio-test").unwrap();
        assert!(inside_out(Path::new("out/studio-test/a.png")).is_ok());
        for bad in
            ["a.png", "out/../a.png", "out/studio-test/../../a.png", "/tmp/a.png", "out/studio-test/a.txt", "out"]
        {
            assert!(inside_out(Path::new(bad)).is_err(), "{bad} was allowed");
        }
        std::fs::remove_dir_all("out").unwrap();
    }
}
