//! Light inside things that shut it out: a scenario's `enclosures`. `eng-light` works out how much each room gets, on the
//! processor and only when something moves, and `volume.wesl` reads it. Everything that Bevy lights gets it, whatever it
//! is made of. It also opens the eye where it is dark.

mod sky;

use crate::{
    cinema::{Cinema, Sky},
    look::Look,
    models::CameraCut,
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneData, SceneSet, to_render},
    shapes,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    image::ImageSampler,
    light::{IrradianceVolume, LightProbe},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, block_on},
};
use eng_core::Pose;
use eng_light::{Asked, Lit, Settings, Solver, Triangle};
use eng_physics::{BodyKind, Shape};
use eng_sim::Frame;
use sky::OpenSky;
use std::time::Instant;

/// Metres around an enclosure in which its light turns into that of the open.
const MARGIN: f32 = 1.0;

/// After a change the light goes one bounce further each time. That many times are enough.
const BOUNCES: u32 = 8;

/// Whether rooms have light of their own.
#[derive(Resource, clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndoorLight {
    #[default]
    On,
    /// Pictures wait for it. For those that are kept.
    Waiting,
    /// The whole sky shines through every wall. To measure the difference.
    Off,
}

pub struct IndoorsPlugin;

impl Plugin for IndoorsPlugin {
    fn build(&self, app: &mut App) {
        let on = resource_exists::<Cinema>.and_then(resource_exists::<SceneData>);
        app.init_resource::<IndoorLight>()
            .init_resource::<Homes>()
            .add_systems(Update, (look_up, brighten, open_eyes).chain().in_set(SceneSet::Draw).run_if(on));
    }
}

#[derive(Resource, Default)]
struct Homes {
    /// `None` before the first look at the scene.
    all: Option<Vec<Home>>,
    sky: Option<OpenSky>,
}

struct Part {
    name: String,
    triangles: Vec<Triangle>,
    /// Part of the enclosure. Everything else only throws shadows and light on it.
    own: bool,
}

/// Where everything was when the light was worked out, seen from the enclosure.
#[derive(Clone)]
struct Moment {
    base: Pose,
    /// `None` for what is gone.
    parts: Vec<Option<(Vec3, Quat)>>,
}

struct Work {
    solver: Solver,
    lit: Lit,
}

struct Home {
    of: String,
    parts: Vec<Part>,
    low: Vec3,
    high: Vec3,
    solver: Option<Solver>,
    task: Option<Task<Work>>,
    known: Option<Moment>,
    /// How often the light still has to go round.
    rest: u32,
    /// When something moved while all was still, and how many seconds the first new light took.
    began: Option<(Instant, Option<f32>)>,
    lit: Option<Lit>,
    shown: Option<(Entity, Handle<Image>)>,
}

/// How a thing is painted that has no paint of its own.
const PLAIN: [f32; 3] = [0.5, 0.45, 0.4];

fn homes(data: &SceneData) -> Vec<Home> {
    let part = |object: &eng_sim::Object, own: bool| {
        let shape = match &object.body.shape {
            Shape::FromModel => data.models.get(&object.name)?.colliders.as_ref()?,
            shape => shape,
        };
        let [r, g, b] = object.paint.map_or(PLAIN, |paint| paint.color);
        let color = Color::srgb(r, g, b).to_linear().to_vec3();
        let mut triangles = Vec::new();
        for (mesh, at) in shapes::meshes(shape).0 {
            let corners = mesh.triangles().ok()?.map(|t| t.vertices.map(|corner| at.transform_point(corner)));
            triangles.extend(corners.map(|corners| Triangle { corners, color }));
        }
        Some(Part { name: object.name.clone(), triangles, own })
    };
    let home = |enclosure: &eng_sim::Enclosure| {
        let own = |name: &String| *name == enclosure.of || enclosure.with.contains(name);
        let parts: Vec<Part> = (data.scenario.objects.iter())
            .filter(|object| own(&object.name) || object.body.kind == BodyKind::Static)
            .filter_map(|object| part(object, own(&object.name)))
            .collect();
        let poses: Vec<(String, Pose)> =
            data.scenario.objects.iter().map(|object| (object.name.clone(), object.body.pose)).collect();
        let base = poses.iter().find(|(name, _)| *name == enclosure.of)?.1;
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for part in parts.iter().filter(|part| part.own) {
            let at = seen_from(&base, &poses.iter().find(|(name, _)| *name == part.name)?.1);
            let (a, b) = around(&part.triangles, at);
            (low, high) = (low.min(a), high.max(b));
        }
        (low.cmple(high).all()).then_some(Home {
            of: enclosure.of.clone(),
            parts,
            low: low - MARGIN,
            high: high + MARGIN,
            solver: None,
            task: None,
            known: None,
            rest: 0,
            began: None,
            lit: None,
            shown: None,
        })
    };
    data.scenario.enclosures.iter().filter_map(home).collect()
}

fn seen_from(base: &Pose, pose: &Pose) -> (Vec3, Quat) {
    let back = base.rotation.inverse();
    ((back * (pose.position - base.position)).as_vec3(), (back * pose.rotation).as_quat())
}

/// A box around it.
fn around(triangles: &[Triangle], (at, turned): (Vec3, Quat)) -> (Vec3, Vec3) {
    let corners = triangles.iter().flat_map(|t| t.corners).map(|corner| at + turned * corner);
    corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)))
}

fn look_up(
    mut homes: ResMut<Homes>,
    (data, cinema, look): (Res<SceneData>, Res<Cinema>, Res<Look>),
    (sky, images): (Option<Res<Sky>>, Res<Assets<Image>>),
) {
    let Homes { all, sky: open } = &mut *homes;
    let all = all.get_or_insert_with(|| self::homes(&data));
    if all.is_empty() {
        return;
    }
    if cinema.is_changed() || look.is_changed() {
        *open = None;
    }
    if open.is_none()
        && let Some(sky) = sky
    {
        *open = OpenSky::new(&cinema, &look, &sky, &images);
        // Other light, so everything is done again.
        all.iter_mut().for_each(|home| home.known = None);
    }
}

impl Home {
    fn now(&self, frame: &Frame) -> Option<Moment> {
        let pose = |name: &str| {
            let there = !frame.gone.iter().any(|gone| gone == name);
            frame.objects.iter().find(|object| object.name == name).filter(|_| there).map(|object| object.value)
        };
        let base = frame.objects.iter().find(|object| object.name == self.of)?.value;
        let parts = self.parts.iter().map(|part| Some(seen_from(&base, &pose(&part.name)?))).collect();
        Some(Moment { base, parts })
    }

    /// Boxes around whatever moved and whether the sky did, `None` if it has to be done all over.
    fn changed(&self, now: &mut Moment, exactly: bool) -> Changed {
        let known = self.known.as_ref()?;
        // The sky turns the other way then, and with it all light.
        let turned = if exactly { 0.1f64 } else { 2.0 };
        let mut other_sky = false;
        if known.base.rotation.angle_between(now.base.rotation) > turned.to_radians()
            || known.base.position.distance(now.base.position) > if exactly { 0.02 } else { 0.5 }
        {
            // What stands in the world turns the other way too, close by.
            if self.parts.iter().any(|part| !part.own) {
                return None;
            }
            other_sky = true;
        }
        let mut boxes = Vec::new();
        for ((part, before), now) in self.parts.iter().zip(&known.parts).zip(&mut now.parts) {
            let same = match (&before, &now) {
                // Those that stand in the world seem to move whenever the enclosure does.
                (Some(_), Some(_)) if !part.own => true,
                (Some((a, r)), Some((b, s))) => a.distance(*b) < 0.002 && r.angle_between(*s) < 0.003,
                (None, None) => true,
                _ => false,
            };
            if same {
                *now = *before;
            } else {
                boxes.extend(before.iter().chain(now.iter()).map(|at| around(&part.triangles, *at)));
            }
        }
        Some((boxes, other_sky))
    }

    fn work(
        &self,
        mut solver: Solver,
        now: &Moment,
        sky: &OpenSky,
        changed: Changed,
    ) -> impl FnOnce(u32) -> Work + use<> {
        let mut triangles = Vec::new();
        for (part, at) in self.parts.iter().zip(&now.parts) {
            let Some((at, turned)) = at else { continue };
            let placed = |t: &Triangle| Triangle { corners: t.corners.map(|c| *at + *turned * c), ..*t };
            triangles.extend(part.triangles.iter().map(placed));
        }
        let (low, high, sky, base) = (self.low, self.high, sky.clone(), now.base.rotation.as_quat());
        move |times| {
            let asked = Asked {
                triangles: &triangles,
                low,
                high,
                sky: &|way| sky.toward(base * way),
                sun: sky.sun.map(|(way, light)| (base.inverse() * way, light)),
                settings: Settings::default(),
            };
            let (boxes, other_sky) = changed.unzip();
            let mut lit = solver.solve(&asked, boxes.as_deref(), other_sky.unwrap_or(false));
            for _ in 1..times {
                lit = solver.solve(&asked, Some(&[]), false);
            }
            Work { solver, lit }
        }
    }
}

type Changed = Option<(Vec<(Vec3, Vec3)>, bool)>;

fn brighten(
    mut commands: Commands,
    mut homes: ResMut<Homes>,
    mut images: ResMut<Assets<Image>>,
    (frame, origin, light): (Res<CurrentFrame>, Res<Origin>, Res<IndoorLight>),
    mut places: Query<&mut Transform, With<LightProbe>>,
) {
    let Homes { all, sky } = &mut *homes;
    let (Some(all), Some(sky)) = (all, sky) else { return };
    let wait = *light == IndoorLight::Waiting;
    for home in all.iter_mut() {
        if *light == IndoorLight::Off {
            if let Some((entity, _)) = home.shown.take() {
                commands.entity(entity).despawn();
            }
            continue;
        }
        if home.shown.is_none()
            && let Some(lit) = home.lit.take()
        {
            home.show(lit, &mut commands, &mut images);
        }
        if let Some(task) = home.task.take_if(|task| task.is_finished()) {
            home.done(block_on(task), &mut commands, &mut images);
        }
        let Some(mut now) = home.now(&frame.0) else { continue };
        if home.task.is_none() {
            let changed = home.changed(&mut now, wait);
            let turned = changed.as_ref().is_none_or(|(_, other_sky)| *other_sky);
            let moved = changed.as_ref().is_none_or(|(boxes, other_sky)| *other_sky || !boxes.is_empty());
            home.rest = if moved { BOUNCES } else { home.rest };
            if home.rest > 0 {
                let solver = home.solver.take();
                let solver = solver.unwrap_or_else(|| Solver::new(home.low, home.high, Settings::default()));
                let work = home.work(solver, &now, sky, changed);
                if wait {
                    let work = work(home.rest);
                    home.rest = 0;
                    home.done(work, &mut commands, &mut images);
                } else {
                    home.rest -= 1;
                    home.task = Some(AsyncComputeTaskPool::get().spawn(async move { work(1) }));
                }
                if moved {
                    home.began.get_or_insert((Instant::now(), None));
                    // Small turns add up until they count.
                    let base = home.known.as_ref().filter(|_| !turned).map_or(now.base, |known| known.base);
                    home.known = Some(Moment { base, ..now.clone() });
                }
            }
        }
        // It rides along, also while newer light is being worked out.
        if let Some((entity, _)) = &home.shown {
            let place = Transform {
                translation: to_render(now.base.point_to_world(home.middle().as_dvec3()), &origin),
                rotation: now.base.rotation.as_quat(),
                scale: home.high - home.low,
            };
            match places.get_mut(*entity) {
                Ok(mut at) => *at = place,
                Err(_) => {
                    commands.entity(*entity).insert(place);
                }
            }
        }
    }
}

impl Home {
    fn middle(&self) -> Vec3 {
        (self.low + self.high) * 0.5
    }

    fn done(&mut self, Work { solver, lit }: Work, commands: &mut Commands, images: &mut Assets<Image>) {
        self.solver = Some(solver);
        self.show(lit, commands, images);
        if let Some((began, first)) = &mut self.began {
            let first = *first.get_or_insert(began.elapsed().as_secs_f32());
            if self.rest == 0 {
                info!(
                    "light in {}: new after {first:.3} s, all of it after {:.3} s",
                    self.of,
                    began.elapsed().as_secs_f32()
                );
                self.began = None;
            }
        }
    }

    fn show(&mut self, lit: Lit, commands: &mut Commands, images: &mut Assets<Image>) {
        let (size, dots) = lit.packed();
        let numbers = dots.iter().flat_map(|dot| dot.to_array()).map(|n| half::f16::from_f32(n.min(65504.0)));
        let mut picture = Image::new(
            Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
            TextureDimension::D3,
            numbers.flat_map(|n| n.to_le_bytes()).collect(),
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        picture.sampler = ImageSampler::linear();
        self.lit = Some(lit);
        match &self.shown {
            Some((_, handle)) => {
                let _ = images.insert(handle, picture);
            }
            None => {
                let voxels = images.add(picture);
                let volume = IrradianceVolume { voxels: voxels.clone(), intensity: 1.0, ..default() };
                let falloff = Vec3::splat(MARGIN * 0.8) / (self.high - self.low);
                let entity = commands.spawn((volume, LightProbe { falloff }, Transform::default())).id();
                self.shown = Some((entity, voxels));
            }
        }
    }
}

/// How far the eye opens at most, in doublings of light.
const WIDEST: f32 = 7.0;
/// How much of the darkness it makes up for. A room should still look darker than the garden.
const MADE_UP: f32 = 0.82;
/// Seconds until it is two thirds of the way.
const SLOWNESS: f32 = 0.6;

fn open_eyes(
    (homes, light, cinema): (Res<Homes>, Res<IndoorLight>, Res<Cinema>),
    (frame, eye, cut): (Res<CurrentFrame>, Res<Eye>, Res<CameraCut>),
    mut cameras: Query<&mut Exposure, With<SceneCamera>>,
    mut opened: Local<(f32, f64)>,
) {
    let (Some(all), Some(sky)) = (&homes.all, &homes.sky) else { return };
    let bright = |light: Vec3| light.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let mut wanted: f32 = 0.0;
    for home in all.iter().filter(|_| *light != IndoorLight::Off) {
        let (Some(lit), Some(now)) = (&home.lit, home.now(&frame.0)) else { continue };
        let at = (now.base.rotation.inverse() * (eye.position - now.base.position)).as_vec3();
        if at.cmpge(home.low).all() && at.cmple(home.high).all() {
            let darker = bright(sky.mean()) / bright(lit.around(at)).max(1e-3);
            wanted = wanted.max((darker.log2() * MADE_UP).clamp(0.0, WIDEST));
        }
    }
    let (open, since) = &mut *opened;
    let passed = (frame.0.time - *since) as f32;
    let part = if cut.0 || !(0.0..1.0).contains(&passed) { 1.0 } else { 1.0 - (-passed / SLOWNESS).exp() };
    *open += (wanted - *open) * part;
    *since = frame.0.time;
    for mut exposure in &mut cameras {
        let ev100 = cinema.choice.ev100 - *open;
        if (exposure.ev100 - ev100).abs() > 1e-4 {
            exposure.ev100 = ev100;
        }
    }
}
