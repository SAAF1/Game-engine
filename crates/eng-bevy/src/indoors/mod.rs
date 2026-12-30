//! Light inside things that shut it out: a scenario's `enclosures`. `eng-light` works out how much each room gets, on the
//! processor and only when something moves, and `volume.wesl` reads it. Everything that Bevy lights gets it, whatever it
//! is made of. It also opens the eye where it is dark.

mod news;
pub(crate) mod seen;
mod sky;

use crate::{
    changed::AreaChanged,
    cinema::{Cinema, Daylight, Dust, Flats, Sky, all_triangles, find_flats},
    lamps,
    look::Look,
    models::CameraCut,
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneData, SceneSet, Thing, to_render},
    shapes,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::Exposure,
    image::ImageSampler,
    light::{IrradianceVolume, LightProbe},
    prelude::*,
    render::{
        RenderApp,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
    shader::load_shader_library,
    tasks::{AsyncComputeTaskPool, Task, block_on},
};
use eng_core::{DVec3, Pose};
use eng_light::{Asked, Lamp, Lit, MOST, Settings, Solver, Triangle};
use eng_physics::{BodyKind, Shape};
use eng_sim::{Frame, Light};
use news::{Dots, News};
use sky::OpenSky;
use std::{f32::consts::PI, sync::Arc, time::Instant};

/// Metres around an enclosure in which its light turns into that of the open.
const MARGIN: f32 = 1.0;

/// How many times larger the boxes are that say which room a spot is in. To measure what a smaller picture would save.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct LargerBoxes(pub f32);

impl Default for LargerBoxes {
    fn default() -> Self {
        Self(1.0)
    }
}

/// After a change the light goes one bounce further each time. That many times are enough.
const BOUNCES: u32 = 8;

/// Seconds between two starts while a home keeps turning, as a ship does that rolls. The light may be that late: nobody
/// sees it, and the processors have other work.
const PAUSE: f32 = 0.12;
/// Bounces with each of those.
const AT_ONCE: u32 = 2;

/// Whether rooms have light of their own.
#[derive(Resource, clap::ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IndoorLight {
    #[default]
    On,
    /// Pictures wait for it. For those that are kept.
    Waiting,
    /// The whole sky shines through every wall. To measure the difference.
    Off,
    /// The same, but the eye, the dust and with them the lamps stay as they are with it. To measure only the light itself.
    Unlit,
}

impl IndoorLight {
    fn drawn(self) -> bool {
        !matches!(self, Self::Off | Self::Unlit)
    }
}

pub struct IndoorsPlugin;

impl Plugin for IndoorsPlugin {
    fn build(&self, app: &mut App) {
        news::build(app);
        seen::plugin(app);
        let on = resource_exists::<Cinema>.and_then(resource_exists::<SceneData>);
        app.init_resource::<IndoorLight>()
            .init_resource::<Homes>()
            .init_resource::<LargerBoxes>()
            .add_message::<AreaChanged>()
            .add_systems(Update, (look_up, hang, mark, brighten, open_eyes).chain().in_set(SceneSet::Draw).run_if(on))
            .add_systems(PostUpdate, find_flats.after(TransformSystems::Propagate).run_if(any_home));
    }
}

fn any_home(homes: Res<Homes>, light: Res<IndoorLight>) -> bool {
    light.drawn() && homes.all.as_ref().is_some_and(|all| !all.is_empty())
}

#[derive(Resource, Default)]
pub(crate) struct Homes {
    /// `None` before the first look at the scene.
    all: Option<Vec<Home>>,
    sky: Option<OpenSky>,
    /// What that was made for, and how many there have been.
    seen: (Option<Daylight>, u32),
}

/// For each enclosure whose rooms are known: which of the enclosures and which of its rooms a place is in, if any.
pub(crate) fn rooms<'a>(
    homes: Option<&'a Homes>,
    frame: &'a eng_sim::Frame,
) -> Vec<impl Fn(DVec3) -> Option<(usize, u16)> + use<'a>> {
    let all = homes.and_then(|homes| homes.all.as_ref()).into_iter().flatten().enumerate();
    all.filter_map(|(i, home)| {
        let base = frame.objects.iter().find(|object| object.name == home.of)?.value;
        let lit = home.lit.as_ref()?;
        Some(move |place: DVec3| {
            let at = (base.rotation.inverse() * (place - base.position)).as_vec3();
            let inside = at.cmpge(home.low).all() && at.cmple(home.high).all();
            lit.room_of(at).filter(|_| inside).map(|room| (i, room))
        })
    })
    .collect()
}

/// The rooms of one enclosure, for `walls.wesl`: what is drawn in the air stays in its own room with them.
#[derive(Clone, Debug)]
pub(crate) struct Walls {
    /// Which of the enclosures, as in [`rooms`].
    pub home: usize,
    /// From a place in Bevy's space to metres from the low corner of the rooms.
    pub from_world: Mat4,
    pub rooms: Handle<Image>,
}

impl Walls {
    /// Those around the eye, or the nearest.
    pub(crate) fn around(homes: Option<&Homes>, frame: &Frame, origin: &Origin, eye: Vec3) -> Option<Self> {
        let all = homes?.all.as_ref()?.iter().enumerate().filter_map(|(i, home)| {
            let base = frame.objects.iter().find(|object| object.name == home.of)?.value;
            let (_, rooms) = home.shown.as_ref()?;
            let turned = Mat4::from_quat(base.rotation.as_quat().inverse());
            let from_world =
                Mat4::from_translation(-home.low) * turned * Mat4::from_translation(-to_render(base.position, origin));
            let at = from_world.transform_point3(eye);
            let away = at.distance_squared(at.clamp(Vec3::ZERO, home.high - home.low));
            Some((away, Self { home: i, from_world, rooms: rooms.clone() }))
        });
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, walls)| walls)
    }
}

/// For whoever has a shader that asks which room a place is in.
pub(crate) fn add_walls(app: &mut App) {
    if app.get_sub_app(RenderApp).is_some() {
        load_shader_library!(app, "walls.wesl");
    }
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
    lamps: Vec<Lamp>,
    /// The number of the sky.
    sky: u32,
}

struct Work {
    solver: Solver,
    lit: Lit,
    dots: Dots,
    seconds: f32,
}

/// How often the light was worked out since that was last told, and the seconds it took together and at most.
#[derive(Default)]
struct Passes {
    count: u32,
    sum: f32,
    longest: f32,
}

impl Passes {
    const TELL: u32 = 100;

    fn add(&mut self, seconds: f32, of: &str) {
        *self = Self { count: self.count + 1, sum: self.sum + seconds, longest: self.longest.max(seconds) };
        if self.count == Self::TELL {
            let mean = self.sum / Self::TELL as f32;
            info!("light in {of}: {mean:.3} s each of the last {} times, {:.3} s at most", Self::TELL, self.longest);
            *self = Self::default();
        }
    }
}

struct Home {
    of: String,
    parts: Vec<Part>,
    low: Vec3,
    high: Vec3,
    settings: Settings,
    solver: Option<Solver>,
    /// All triangles where they were then.
    placed: Option<Arc<[Triangle]>>,
    task: Option<Task<Work>>,
    known: Option<Moment>,
    /// Metres to what stands in the world, when the light was worked out.
    away: f64,
    /// How often the light still has to go round.
    rest: u32,
    passes: Passes,
    /// When light was last begun to be worked out.
    last: Option<Instant>,
    /// Boxes around what is said to have changed since then, see [`area_changed`](crate::changed::area_changed).
    marked: Vec<(Vec3, Vec3)>,
    /// When something moved while all was still, and how many seconds the first new light took.
    began: Option<(Instant, Option<f32>)>,
    lit: Option<Lit>,
    shown: Option<(Entity, Handle<Image>)>,
}

const CRACK_RAYS: usize = 4096;
const MOST_CRACKS: usize = 5;
/// Fewer slip past the edges of what touches, not through a crack.
const FEWEST_RAYS: usize = 100;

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
            let all = all_triangles(&mesh, at.compute_affine());
            triangles.extend(all.into_iter().map(|corners| Triangle { corners, color, through: Vec3::ZERO }));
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
        let mut boxes = Vec::new();
        for part in parts.iter().filter(|part| part.own) {
            let at = seen_from(&base, &poses.iter().find(|(name, _)| *name == part.name)?.1);
            let (a, b) = around(&part.triangles, at);
            (low, high) = (low.min(a), high.max(b));
            boxes.extend(part.triangles.iter().map(|t| around(std::slice::from_ref(t), at)));
        }
        if !low.cmple(high).all() {
            return None;
        }
        // Nobody walks around masts and chimneys.
        high.y = high.y.min(thin_above(&boxes, low.y, high.y) + HEADROOM);
        let (low, high) = (low - MARGIN, high + MARGIN);
        Some(Home {
            of: enclosure.of.clone(),
            parts,
            low,
            high,
            settings: fitting(high - low),
            solver: None,
            placed: None,
            task: None,
            known: None,
            away: f64::INFINITY,
            rest: 0,
            passes: Passes::default(),
            last: None,
            marked: Vec::new(),
            began: None,
            lit: None,
            shown: None,
        })
    };
    let found: Vec<Home> = data.scenario.enclosures.iter().filter_map(home).collect();
    if found.len() < data.scenario.enclosures.len() {
        warn!("not every enclosure has a shape, so some rooms get no light of their own");
    }
    found
}

/// How far above the last wide thing the rooms' light still counts, for whoever stands on top of it. Metres.
const HEADROOM: f32 = 1.0;

/// The height above which only thin things go on, less than a twentieth as wide as the widest part.
fn thin_above(boxes: &[(Vec3, Vec3)], low: f32, high: f32) -> f32 {
    const STEP: f32 = 0.25;
    let mut wide = vec![0.0; ((high - low) / STEP).ceil() as usize + 1];
    for (a, b) in boxes {
        // All triangles of a thing together are about twice as wide as it is from above, however it is cut up.
        let steps = ((a.y - low) / STEP) as usize..=((b.y - low) / STEP) as usize;
        let share = (b.x - a.x) * (b.z - a.z) / steps.clone().count() as f32;
        wide[steps].iter_mut().for_each(|wide| *wide += share);
    }
    let widest = wide.iter().copied().fold(0.0, f32::max);
    let last = wide.iter().rposition(|wide| *wide > 0.05 * widest).unwrap_or(0);
    low + (last + 1) as f32 * STEP
}

/// Coarser where the light of so many rooms wouldn't fit into one picture otherwise.
fn fitting(size: Vec3) -> Settings {
    let fine = Settings::default();
    let layers = |coarser: f32| {
        let deep = |step: f32| (size.z / (step * coarser)).ceil() + 1.0;
        1.0 + deep(fine.fine) + MOST as f32 * deep(fine.spacing)
    };
    let coarser = (0..).map(|n| 1.0 + 0.1 * n as f32).find(|coarser| layers(*coarser) <= 2048.0).unwrap_or(1.0);
    Settings { spacing: fine.spacing * coarser, coarse: fine.coarse * coarser, fine: fine.fine * coarser, ..fine }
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
    (data, cinema, look, now): (Res<SceneData>, Res<Cinema>, Res<Look>, Res<Daylight>),
    (sky, images, larger): (Option<Res<Sky>>, Res<Assets<Image>>, Res<LargerBoxes>),
) {
    let Homes { all, sky: open, seen } = &mut *homes;
    let all = all.get_or_insert_with(|| self::homes(&data));
    if all.is_empty() {
        return;
    }
    if larger.is_changed() {
        for home in all.iter_mut() {
            let fine = fitting(home.high - home.low).fine * larger.0;
            if home.settings.fine != fine {
                home.settings.fine = fine;
                (home.solver, home.task, home.known, home.lit) = (None, None, None, None);
            }
        }
    }
    if cinema.is_changed() || look.is_changed() {
        *open = None;
    }
    if open.is_none()
        && let Some(sky) = sky
    {
        *open = OpenSky::new(&cinema, &now, &sky, &images, data.sea.as_ref());
        seen.0 = Some(*now);
        // Other light, so everything is done again.
        all.iter_mut().for_each(|home| home.known = None);
    } else if let Some(sky) = sky
        && seen.0.is_none_or(|before| now.differs(&before))
        && let Some(later) = OpenSky::new(&cinema, &now, &sky, &images, data.sea.as_ref())
    {
        *open = Some(later);
        *seen = (Some(*now), seen.1 + 1);
    }
}

/// Sails, awnings, curtains: no wall of any room, but they take light from what is behind them, and shine in the sun.
/// They are found once their model is there.
fn hang(mut homes: ResMut<Homes>, found: Query<(&Thing, &Flats), Added<Flats>>) {
    for home in homes.all.iter_mut().flatten() {
        for (thing, flats) in &found {
            let Thing::Object(name) = thing else { continue };
            let Some(own) = home.parts.iter().find(|part| part.name == *name).map(|part| part.own) else { continue };
            let sheets = flats.0.iter().flat_map(|flat| {
                let [a, b, c, d] = flat.corners;
                let (color, through) = (flat.color * (1.0 - flat.through), flat.color * flat.through);
                [[a, b, c], [a, c, d]].map(|corners| Triangle { corners, color, through })
            });
            home.parts.push(Part { name: name.clone(), triangles: sheets.collect(), own });
            // What was worked out without them is started over.
            home.known = None;
            home.placed = None;
        }
    }
}

/// Metres. What changes farther away keeps no light from a room that one would miss.
const FAR_ENOUGH: f32 = 20.0;

/// What is said to have changed is looked at again, whether or not it has moved.
fn mark(mut homes: ResMut<Homes>, frame: Res<CurrentFrame>, mut areas: MessageReader<AreaChanged>) {
    for area in areas.read() {
        for home in homes.all.iter_mut().flatten() {
            let Some(base) = frame.0.objects.iter().find(|object| object.name == home.of) else { continue };
            let corners = (0..8).map(|i| {
                let high = BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0);
                let corner = DVec3::select(high, area.high, area.low);
                base.value.point_to_local(corner).as_vec3()
            });
            let empty = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            let (low, high) = corners.fold(empty, |(low, high), at| (low.min(at), high.max(at)));
            // Without anything known, all is looked at anyway.
            let near = low.cmple(home.high + FAR_ENOUGH).all() && high.cmpge(home.low - FAR_ENOUGH).all();
            if home.known.is_some() && near {
                home.marked.push((low, high));
            }
        }
    }
}

impl Home {
    fn now(&self, frame: &Frame, lamps: &[eng_sim::Lamp], light: Light, sky: u32) -> Option<Moment> {
        let pose = |name: &str| {
            let there = !frame.gone.iter().any(|gone| gone == name);
            frame.objects.iter().find(|object| object.name == name).filter(|_| there).map(|object| object.value)
        };
        let base = frame.objects.iter().find(|object| object.name == self.of)?.value;
        let parts = self.parts.iter().map(|part| Some(seen_from(&base, &pose(&part.name)?))).collect();
        let (low, high) = (self.low.as_dvec3(), self.high.as_dvec3());
        let lamp = |(at, candelas, reach): (DVec3, Vec3, f32)| {
            let at = base.rotation.inverse() * (at - base.position);
            let near = at.distance(at.clamp(low, high)) < f64::from(reach);
            near.then(|| Lamp { at: at.as_vec3(), light: candelas / PI, reach })
        };
        let lamps = lamps::burning(lamps, light, frame).filter_map(lamp).collect();
        Some(Moment { base, parts, lamps, sky })
    }

    /// Metres to the nearest thing that stands in the world, but not less than across a room.
    fn away(&self, known: &Moment) -> f64 {
        let near = |(part, at): (&Part, &Option<(Vec3, Quat)>)| {
            let (low, high) = around(&part.triangles, (*at)?);
            Some((low - self.high).max(self.low - high).max(Vec3::ZERO).length())
        };
        let world = self.parts.iter().zip(&known.parts).filter(|(part, _)| !part.own);
        f64::from(world.filter_map(near).fold(f32::INFINITY, f32::min).max(5.0))
    }

    /// Boxes around whatever moved and whether the sky did, `None` if it has to be done all over.
    fn changed(&self, now: &mut Moment, exactly: bool) -> Changed {
        let known = self.known.as_ref()?;
        // The sky turns the other way then, and with it all light.
        let turned = if exactly { 0.5f64 } else { 1.0 }.to_radians();
        let mut other_sky = known.sky != now.sky;
        // Travelling only matters for what stands in the world: as much as it seems to turn.
        let moved = known.base.position.distance(now.base.position);
        if known.base.rotation.angle_between(now.base.rotation) > turned || moved > turned * self.away {
            // What stands in the world turns the other way too, close by.
            if self.parts.iter().any(|part| !part.own) {
                return None;
            }
            other_sky = true;
        }
        let as_before = |(a, b): (&Lamp, &Lamp)| a.at.distance(b.at) < 0.05 && Lamp { at: b.at, ..*a } == *b;
        if known.lamps.len() == now.lamps.len() && known.lamps.iter().zip(&now.lamps).all(as_before) {
            now.lamps.clone_from(&known.lamps);
        } else {
            other_sky = true;
        }
        let mut boxes = self.marked.clone();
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
        &mut self,
        mut solver: Solver,
        now: &Moment,
        sky: &OpenSky,
        changed: Changed,
    ) -> impl FnOnce(u32) -> Work + use<> {
        // While light goes on from wall to wall, all of them stay where they are.
        let still = changed.as_ref().is_some_and(|(boxes, _)| boxes.is_empty());
        let triangles = self.placed.take().filter(|_| still).unwrap_or_else(|| {
            let parts = self.parts.iter().zip(&now.parts);
            let placed = parts.flat_map(|(part, at)| {
                // What is gone keeps its place in the list, as nothing.
                let place = move |c: Vec3| at.map_or(Vec3::ZERO, |(at, turned)| at + turned * c);
                part.triangles.iter().map(move |t| Triangle { corners: t.corners.map(place), ..*t })
            });
            placed.collect()
        });
        self.placed = Some(triangles.clone());
        let (low, high, settings) = (self.low, self.high, self.settings);
        let same_walls = self.shown.is_some() && still;
        let (sky, base, lamps) = (sky.clone(), now.base.rotation.as_quat(), now.lamps.clone());
        move |times| {
            let began = Instant::now();
            let asked = Asked {
                triangles: &triangles,
                low,
                high,
                sky: &|way| sky.toward(base * way),
                sun: sky.sun.map(|(way, light)| (base.inverse() * way, light)),
                lamps: &lamps,
                settings,
            };
            let (boxes, other_sky) = changed.unzip();
            let mut lit = solver.solve(&asked, boxes.as_deref(), other_sky.unwrap_or(false));
            for _ in 1..times {
                lit = solver.solve(&asked, Some(&[]), false);
            }
            let dots = if same_walls { lit.packed_light() } else { lit.packed() };
            Work { solver, lit, dots: dots.into(), seconds: began.elapsed().as_secs_f32() }
        }
    }
}

type Changed = Option<(Vec<(Vec3, Vec3)>, bool)>;

fn brighten(
    mut commands: Commands,
    mut homes: ResMut<Homes>,
    (mut images, mut news): (ResMut<Assets<Image>>, ResMut<News>),
    (frame, origin, light): (Res<CurrentFrame>, Res<Origin>, Res<IndoorLight>),
    (data, daylight): (Res<SceneData>, Res<Daylight>),
    mut places: Query<&mut Transform, With<LightProbe>>,
) {
    let Homes { all, sky, seen } = &mut *homes;
    let (Some(all), Some(sky)) = (all, sky) else { return };
    let wait = *light == IndoorLight::Waiting;
    for home in all.iter_mut() {
        if !light.drawn() {
            if !home.marked.is_empty() {
                home.marked.clear();
                home.known = None;
            }
            if let Some((entity, _)) = home.shown.take() {
                commands.entity(entity).despawn();
            }
            continue;
        }
        if home.shown.is_none()
            && let Some(lit) = home.lit.take()
        {
            let dots = lit.packed().into();
            home.lit = Some(lit);
            home.show(dots, &mut commands, &mut images, &mut news);
        }
        if let Some(task) = home.task.take_if(|task| task.is_finished()) {
            home.done(block_on(task), &mut commands, &mut images, &mut news);
        }
        let Some(mut now) = home.now(&frame.0, &data.scenario.lamps, daylight.light, seen.1) else { continue };
        if home.task.is_none() {
            let changed = home.changed(&mut now, wait);
            let turned = changed.as_ref().is_none_or(|(_, other_sky)| *other_sky);
            let moved = changed.as_ref().is_none_or(|(boxes, other_sky)| *other_sky || !boxes.is_empty());
            // A door or a wall is done at once.
            let walls = changed.as_ref().is_none_or(|(boxes, _)| !boxes.is_empty());
            let early = home.last.is_some_and(|last| last.elapsed().as_secs_f32() < PAUSE);
            let start = wait || walls || !early;
            home.rest = if moved && start { BOUNCES } else { home.rest };
            if home.rest > 0 && start {
                home.last = Some(Instant::now());
                if moved {
                    home.began.get_or_insert((Instant::now(), None));
                }
                let solver = home.solver.take();
                let solver = solver.unwrap_or_else(|| Solver::new(home.low, home.high, home.settings));
                let work = home.work(solver, &now, sky, changed);
                if wait {
                    let first = home.lit.is_none();
                    let work = work(home.rest);
                    home.rest = 0;
                    if first {
                        home.tell_cracks(&work.solver);
                    }
                    home.done(work, &mut commands, &mut images, &mut news);
                } else {
                    let times = if walls { 1 } else { AT_ONCE.min(home.rest) };
                    home.rest -= times;
                    home.task = Some(AsyncComputeTaskPool::get().spawn(async move { work(times) }));
                }
                if moved {
                    // Small turns add up until they count.
                    let base = home.known.as_ref().filter(|_| !turned).map_or(now.base, |known| known.base);
                    let moment = Moment { base, ..now.clone() };
                    if turned {
                        home.away = home.away(&moment);
                    }
                    home.known = Some(moment);
                    home.marked.clear();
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

    /// Whoever made the model wants to know: light, smoke and fog all go through. Takes a moment, so a game that is being
    /// played doesn't look.
    fn tell_cracks(&self, solver: &Solver) {
        for eng_light::Crack { at, rays } in solver.cracks(CRACK_RAYS).into_iter().take(MOST_CRACKS) {
            if rays < FEWEST_RAYS {
                break;
            }
            warn!("{} isn't tight: a crack at ({:.1}, {:.1}, {:.1}) lets {rays} rays out", self.of, at.x, at.y, at.z);
        }
    }

    fn done(
        &mut self,
        Work { solver, lit, dots, seconds }: Work,
        commands: &mut Commands,
        images: &mut Assets<Image>,
        news: &mut News,
    ) {
        self.solver = Some(solver);
        self.passes.add(seconds, &self.of);
        self.lit = Some(lit);
        self.show(dots, commands, images, news);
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

    fn show(&mut self, dots: Dots, commands: &mut Commands, images: &mut Assets<Image>, news: &mut News) {
        if let Some((_, handle)) = self.shown.as_ref().filter(|_| dots.from != UVec3::ZERO) {
            news.0.push((handle.id(), dots));
            return;
        }
        let size = dots.size;
        let mut picture = Image::new(
            Extent3d { width: size.x, height: size.y, depth_or_array_layers: size.z },
            TextureDimension::D3,
            dots.bytes,
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        picture.sampler = ImageSampler::linear();
        match &self.shown {
            Some((_, handle)) => {
                let _ = images.insert(handle, picture);
            }
            None => {
                let voxels = images.add(picture);
                let volume = IrradianceVolume { voxels: voxels.clone(), intensity: 1.0, ..default() };
                let falloff = Vec3::splat(MARGIN * 0.8) / (self.high - self.low);
                let entity = commands.spawn((volume, LightProbe { falloff }, Transform::default())).id();
                info!(
                    "light for the {} rooms of {}, from {} to {}, a picture of {size}",
                    self.lit.as_ref().map_or(0, |lit| lit.rooms),
                    self.of,
                    self.low,
                    self.high
                );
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
    (homes, light, now): (Res<Homes>, Res<IndoorLight>, Res<Daylight>),
    (frame, eye, cut): (Res<CurrentFrame>, Res<Eye>, Res<CameraCut>),
    mut cameras: Query<&mut Exposure, With<SceneCamera>>,
    mut opened: Local<(f32, f64)>,
    (mut dust, origin): (ResMut<Dust>, Res<Origin>),
) {
    let (Some(all), Some(sky)) = (&homes.all, &homes.sky) else { return };
    let bright = |light: Vec3| light.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let mut wanted: f32 = 0.0;
    dust.much = 0.0;
    for (i, home) in all.iter().enumerate().filter(|_| *light != IndoorLight::Off) {
        let Some(base) = frame.0.objects.iter().find(|object| object.name == home.of) else { continue };
        let (Some(lit), base) = (&home.lit, base.value) else { continue };
        let at = (base.rotation.inverse() * (eye.position - base.position)).as_vec3();
        if at.cmpge(home.low).all() && at.cmple(home.high).all() {
            let darker = bright(sky.mean()) / bright(lit.around(at)).max(1e-3);
            wanted = wanted.max((darker.log2() * MADE_UP).clamp(0.0, WIDEST));
            let much = lit.indoors(at);
            if much > dust.much {
                let place = Transform::from_translation(to_render(base.position, &origin));
                let rides = place.with_rotation(base.rotation.as_quat()).to_matrix().inverse();
                *dust = Dust { much, rides, home: i };
            }
        }
    }
    let (open, since) = &mut *opened;
    let passed = (frame.0.time - *since) as f32;
    let part = if cut.0 || !(0.0..1.0).contains(&passed) { 1.0 } else { 1.0 - (-passed / SLOWNESS).exp() };
    *open += (wanted - *open) * part;
    *since = frame.0.time;
    for mut exposure in &mut cameras {
        let ev100 = now.ev100 - *open;
        if (exposure.ev100 - ev100).abs() > 1e-4 {
            exposure.ev100 = ev100;
        }
    }
}

#[cfg(test)]
impl Homes {
    /// A box in `of`'s own space whose air is room 1. All around it is outdoors.
    pub(crate) fn one_room(of: &str, low: Vec3, high: Vec3) -> Self {
        let fine = high - low;
        let labels = UVec3::splat(3);
        let belongs = (0..27).map(|i| eng_light::Belongs::to(u16::from(i == 13))).collect();
        let (points, faces, out) = (UVec3::ONE, vec![[Vec3::ZERO; 6]; 2], vec![[0.0; 6]; 2]);
        let lit = Lit { low: low - fine, spacing: fine, points, rooms: 2, fine, labels, belongs, faces, out };
        let home = Home {
            of: of.into(),
            parts: Vec::new(),
            low: low - fine,
            high: high + fine,
            settings: Settings::default(),
            solver: None,
            placed: None,
            task: None,
            known: None,
            away: f64::INFINITY,
            rest: 0,
            passes: Passes::default(),
            last: None,
            marked: Vec::new(),
            began: None,
            lit: Some(lit),
            shown: Some((Entity::PLACEHOLDER, Handle::default())),
        };
        Self { all: Some(vec![home]), ..default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changed::area_changed;
    use bevy::ecs::system::RunSystemOnce;
    use eng_core::DQuat;
    use eng_sim::SimApi;

    /// A closed box whose lid is taken off without anything having moved.
    #[test]
    fn a_change_that_nobody_moved_lets_light_in() {
        let mut homes = Homes::one_room("house", Vec3::splat(-2.0), Vec3::splat(2.0));
        let home = &mut homes.all.as_mut().unwrap()[0];
        let wall = |side: usize| {
            let at = |a: f32, b: f32| {
                let mut corner = [if side.is_multiple_of(2) { -2.0 } else { 2.0 }, a, b];
                corner.rotate_right(side / 2);
                Vec3::from(corner)
            };
            // They overlap at the edges, and no ray from a point of the grid goes straight along the seam in the middle.
            let [a, b, c, d] = [at(-2.1, -2.3), at(2.3, -2.3), at(2.3, 2.1), at(-2.1, 2.1)];
            [[a, b, c], [a, c, d]].map(|corners| Triangle { corners, color: Vec3::splat(0.5), through: Vec3::ZERO })
        };
        const LID: usize = 3;
        // What is gone keeps its place in the list, as nothing.
        let gone = |t: Triangle| Triangle { corners: [Vec3::ZERO; 3], ..t };
        let walls = |open: bool| {
            (0..6).flat_map(|side| wall(side).map(|t| if open && side == LID { gone(t) } else { t })).collect()
        };
        home.parts = vec![Part { name: "house".into(), triangles: walls(false), own: true }];
        home.settings = Settings { spacing: 1.0, rays: 128, ..Settings::default() };
        let pose = Pose { position: DVec3::X * 50.0, rotation: DQuat::from_rotation_y(1.0) };
        let mut frame = CurrentFrame::default();
        frame.0.objects.push(eng_sim::Named { name: "house".into(), value: pose });
        let mut world = World::new();
        world.insert_resource(homes);
        world.insert_resource(frame);
        world.init_resource::<Messages<AreaChanged>>();
        let sky = OpenSky::plain(Vec3::splat(1000.0));
        let light = |world: &mut World| {
            world.run_system_once(mark).unwrap();
            let frame = world.resource::<CurrentFrame>().0.clone();
            let home = &mut world.resource_mut::<Homes>().into_inner().all.as_mut().unwrap()[0];
            let mut now = home.now(&frame, &[], Light::Noon, 0).unwrap();
            let changed = home.changed(&mut now, true);
            let again = changed.as_ref().is_none_or(|(boxes, _)| !boxes.is_empty());
            let solver = home.solver.take().unwrap_or_else(|| Solver::new(home.low, home.high, home.settings));
            let Work { solver, lit, .. } = home.work(solver, &now, &sky, changed)(4);
            (home.solver, home.known) = (Some(solver), Some(now));
            home.marked.clear();
            (again, lit.around(Vec3::ZERO).y)
        };
        let (first, dark) = light(&mut world);
        // Of the thousand outside. Walls without any thickness are not quite tight.
        assert!(first && dark < 20.0, "{dark} in a closed box");
        world.resource_mut::<Homes>().all.as_mut().unwrap()[0].parts[0].triangles = walls(true);
        let (again, unseen) = light(&mut world);
        assert!(!again && (unseen - dark).abs() < 1.0, "{unseen} after {dark}, though nobody said so");
        let (above, below) =
            (pose.point_to_world(DVec3::new(-2.0, 1.9, -2.0)), pose.point_to_world(DVec3::new(2.0, 2.1, 2.0)));
        area_changed(&mut world.commands(), above, below);
        world.flush();
        let (again, bright) = light(&mut world);
        assert!(again && bright > 100.0, "{bright} with the lid off");
        world.resource_mut::<Messages<AreaChanged>>().clear();
        assert!(!light(&mut world).0, "it is told once");
    }

    /// A ship is made of hulls, whose triangles are stored in another way than those of boxes.
    #[test]
    fn a_ship_has_rooms_of_her_own() {
        // In a text file, Windows' backslashes would mean something else.
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..").replace('\\', "/");
        let text = format!(
            "#![enable(implicit_some)]
            (seed: 1, duration: 9.0, sea: \"{root}/scenarios/seas_strong.sea.ron\", enclosures: [(of: \"ship\", with: [])],
            objects: [(name: \"ship\", body: (kind: Dynamic, layer: Hull, shape: FromModel, pose: (position: (0.0, 0.0, 0.0),
            rotation: (0.0, 0.0, 0.0, 1.0)), motion: (linear: (0.0, 0.0, 0.0), angular: (0.0, 0.0, 0.0)), mass: 344723.0,
            center_of_mass: None, friction: 0.8, restitution: 0.0, continuous: false), float: None,
            model: \"{root}/assets/cooked/test_ship/test_ship\")], characters: [], events: [], cameras: [], shots: [])"
        );
        let file = std::env::temp_dir().join(format!("indoors-{}.scenario.ron", std::process::id()));
        std::fs::write(&file, text).unwrap();
        let sim = eng_sim::Sim::load(&file).unwrap();
        let data = SceneData::new(&sim, &file, false).unwrap();
        std::fs::remove_file(&file).unwrap();
        let homes = homes(&data);
        let home = homes.first().expect("the ship is an enclosure");
        println!("from {} to {}, {} triangles", home.low, home.high, home.parts[0].triangles.len());
        let triangles = &home.parts[0].triangles;
        let asked = Asked {
            triangles,
            low: home.low,
            high: home.high,
            sky: &|way| Vec3::splat(if way.y > 0.0 { 9000.0 } else { 500.0 }),
            sun: None,
            lamps: &[],
            // Enough to tell dark from bright.
            settings: Settings { spacing: 1.4, rays: 128, ..home.settings },
        };
        let began = Instant::now();
        let lit = eng_light::light(&asked);
        // Above the deck, and below it far from the hatch.
        let (above, below) = (lit.around(Vec3::new(0.0, 3.0, 6.0)).y, lit.around(Vec3::new(0.0, 0.5, 6.0)).y);
        println!(
            "{} rooms in {:.1} s: {above:.0} above deck, {below:.0} below",
            lit.rooms,
            began.elapsed().as_secs_f32()
        );
        assert!(above > 2000.0 && below < 0.1 * above, "{above} above deck and {below} below");
    }
}
