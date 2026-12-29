//! Which people the planks of a ship hide, so that nobody moves them.
//!
//! For a place on board, rays go out from everywhere a body there can be, in all directions. What is kept is how far one
//! gets at most in each direction before planks stop it. Someone is hidden if whoever looks is further away than that.
//! So a hatch or an open gun port counts as what it is, and nobody has to say where they are. It is worked out beside
//! the pictures, only where people stand, and lasts, because it is in the ship's own space. Until then he is seen.

mod outlook;

use crate::{
    models::{Model, SceneStatus},
    scene::Thing,
    surface::SurfaceMaterial,
};
use bevy::{
    math::Vec3A,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    render::render_resource::Face,
    tasks::{Task, TaskPool, TaskPoolBuilder, available_parallelism, block_on, poll_once},
};
use outlook::Outlook;
use std::{f32::consts::PI, sync::Arc};

/// Metres. A place on board is a cube this wide for his feet.
const PLACE: f32 = 0.5;
/// How high above his feet the middle of a body is.
const MIDDLE: f32 = 1.0;
/// Whoever is nearer than this sees him. From here on a body is small enough to be looked at from its middle.
const NEAR: f32 = 3.0;
/// Each side of a cube of directions has this many squares each way, so one is about 5 degrees wide.
const SQUARES: usize = 16;
const DIRECTIONS: usize = 6 * SQUARES * SQUARES;
/// How many rays go out in each direction, each from another part of the body.
const RAYS: usize = 8;
/// How many more look for the edges of an opening, for each direction in which one got out.
const AROUND: usize = 48;
/// How many look past the furthest that one got in each direction.
const FURTHER: usize = 8;
/// Where a body may be, for the rays to start from.
const STARTS: usize = 1024;
/// How many look how wide an opening is, in each direction where there is one.
const WIDTH: usize = 128;
/// Square metres. This much of a picture taken from beside him can hold a part of him, see [`Reach::new`].
const ROOM: f32 = 3.0;
/// Metres. From here on it counts how much of someone shows through an opening.
const FAR: f32 = 30.0;
/// Someone of whom fewer dots than this can show through an opening is left out. It is dark in there.
const FEWEST_DOTS: f32 = 8.0;
/// On someone smaller than this many dots per metre, inside a ship, nobody misses the shadow that he throws in there.
const SHADOW_DOTS: f32 = 40.0;
/// A model smaller than this holds nobody.
const SMALLEST: f32 = 4.0;
/// People who lean more than this aren't looked at. A ship leans too, and the body is looked at in its space.
const UPRIGHT: f32 = 0.8;
/// So many places of an eye are worked out at once.
const AHEAD: usize = 2;
/// This part of all cores works places out, beside the pictures. It takes a few seconds after the start.
const CORES: f32 = 0.5;

/// Everything about a model that stops a look: triangles in boxes in boxes.
pub(crate) struct Walls {
    boxes: Vec<Bounds>,
    triangles: Vec<Triangle>,
}

struct Triangle {
    corner: Vec3A,
    sides: [Vec3A; 2],
    /// Stops a look at its back too.
    both: bool,
}

/// Which sides of a plank stop a ray, if only its front is drawn.
#[derive(Clone, Copy)]
enum Stops {
    Both,
    /// Those that it leaves through, for a look that comes the other way.
    Leaving,
    /// Those that it comes upon, for a look along the ray.
    Coming,
}

#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3A,
    high: Vec3A,
    /// The first triangle and how many, or the second of the two boxes within and 0. The first one comes next.
    first: u32,
    count: u32,
}

impl Bounds {
    fn around(corners: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
        corners.fold((Vec3::MAX, Vec3::MIN), |(low, high), corner| (low.min(corner), high.max(corner)))
    }

    /// How far a ray goes until it is in this box, if it gets there before `most`.
    fn entered(&self, from: Vec3A, over: Vec3A, most: f32) -> Option<f32> {
        let (a, b) = ((self.low - from) * over, (self.high - from) * over);
        let (into, out) = (a.min(b).max_element().max(0.0), a.max(b).min_element().min(most));
        (into <= out).then_some(into)
    }
}

/// Sorts these into two halves, so that a ray has the least to do, and says how many are in the first one. None, if they
/// are better left together.
fn split(part: &mut [(Vec3, [Vec3; 3], bool)], wide: Vec3) -> usize {
    const SLICES: usize = 16;
    if part.len() <= 2 {
        return 0;
    }
    let area = |wide: Vec3| wide.x * wide.y + wide.y * wide.z + wide.z * wide.x;
    let (low, high) = Bounds::around(part.iter().map(|(middle, ..)| *middle));
    let slice = |at: Vec3| ((at - low) / (high - low).max(Vec3::splat(1e-6)) * SLICES as f32).min(Vec3::splat(15.0));
    let mut slices = [[(Vec3::MAX, Vec3::MIN, 0); SLICES]; 3];
    for (middle, corners, _) in &*part {
        let (at, (low, high)) = (slice(*middle), Bounds::around(corners.iter().copied()));
        for (axis, slices) in slices.iter_mut().enumerate() {
            let slice = &mut slices[at[axis] as usize];
            *slice = (slice.0.min(low), slice.1.max(high), slice.2 + 1);
        }
    }
    let both = |a: (Vec3, Vec3, usize), b: &(Vec3, Vec3, usize)| (a.0.min(b.0), a.1.max(b.1), a.2 + b.2);
    let work = |(low, high, count): (Vec3, Vec3, usize)| area((high - low).max(Vec3::ZERO)) * count as f32;
    // A box costs about as much as a triangle.
    let mut best = (area(wide) * (part.len() as f32 - 1.0), None);
    for (axis, slices) in slices.iter().enumerate() {
        for at in 1..SLICES {
            let half = |some: &[_]| some.iter().fold((Vec3::MAX, Vec3::MIN, 0), both);
            let (a, b) = (half(&slices[..at]), half(&slices[at..]));
            if a.2 > 0 && b.2 > 0 && work(a) + work(b) < best.0 {
                best = (work(a) + work(b), Some((axis, at)));
            }
        }
    }
    match best.1 {
        Some((axis, at)) => {
            part.sort_unstable_by_key(|(middle, ..)| slice(*middle)[axis] as usize >= at);
            part.iter().take_while(|(middle, ..)| (slice(*middle)[axis] as usize) < at).count()
        }
        None if part.len() <= 8 => 0,
        None => part.len() / 2,
    }
}

impl Walls {
    /// Triangles, and whether each stops a look at its back too.
    fn new(all: Vec<([Vec3; 3], bool)>) -> Self {
        let mut all: Vec<_> = all.into_iter().map(|(t, both)| ((t[0] + t[1] + t[2]) / 3.0, t, both)).collect();
        let mut boxes = Vec::new();
        // The place in `boxes` of the one that this is the second half of.
        let mut todo = vec![(0, all.len(), None)];
        while let Some((from, to, half_of)) = todo.pop() {
            let now = boxes.len() as u32;
            if let Some(parent) = half_of {
                let parent: &mut Bounds = &mut boxes[parent as usize];
                parent.first = now;
            }
            let part = &mut all[from..to];
            let (low, high) = Bounds::around(part.iter().flat_map(|(_, t, _)| *t));
            let half = split(part, high - low);
            boxes.push(Bounds {
                low: low.into(),
                high: high.into(),
                first: from as u32,
                count: if half == 0 { part.len() as u32 } else { 0 },
            });
            if half > 0 {
                todo.extend([(from + half, to, Some(now)), (from, from + half, None)]);
            }
        }
        let triangles = all
            .into_iter()
            .map(|(_, [a, b, c], both)| Triangle { corner: a.into(), sides: [(b - a).into(), (c - a).into()], both })
            .collect();
        Self { boxes, triangles }
    }

    fn holds(&self, at: Vec3) -> bool {
        self.boxes.first().is_some_and(|all| all.low.cmple(at.into()).all() && all.high.cmpge(at.into()).all())
    }

    /// How far a look gets, from someone out to whoever sees him. The back of a plank drawn only from its front stops
    /// nothing, unless `any`.
    fn reach(&self, from: Vec3, way: Vec3, most: f32, any: bool) -> f32 {
        self.stopped(from, way, most, if any { Stops::Both } else { Stops::Leaving })
    }

    fn stopped(&self, from: Vec3, way: Vec3, most: f32, stops: Stops) -> f32 {
        let (from, way) = (Vec3A::from(from), Vec3A::from(way));
        let (over, mut most) = (way.recip(), most);
        // The nearer half first, so that a hit there spares the other one. Halves are equal, so 64 are more than enough.
        let (mut todo, mut count) = ([(0_u32, 0.0_f32); 64], 1);
        if self.boxes.is_empty() {
            return most;
        }
        while count > 0 {
            count -= 1;
            let (at, into) = todo[count];
            if into > most {
                continue;
            }
            let now = &self.boxes[at as usize];
            if now.count == 0 {
                let halves =
                    [at + 1, now.first].map(|half| (half, self.boxes[half as usize].entered(from, over, most)));
                let swap = halves[0].1 < halves[1].1;
                for (half, into) in if swap { [halves[1], halves[0]] } else { halves } {
                    if let Some(into) = into {
                        todo[count] = (half, into);
                        count += 1;
                    }
                }
                continue;
            }
            for Triangle { corner, sides: [a, b], both } in &self.triangles[now.first as usize..][..now.count as usize]
            {
                let across = way.cross(*b);
                let facing = a.dot(across);
                // Below zero, the ray leaves through the side that is drawn.
                let drawn = match stops {
                    Stops::Both => true,
                    Stops::Leaving => facing < 0.0,
                    Stops::Coming => facing > 0.0,
                };
                if facing.abs() < 1e-12 || !(drawn || *both) {
                    continue;
                }
                let from = from - *corner;
                let u = from.dot(across) / facing;
                let along = from.cross(*a);
                let (v, far) = (way.dot(along) / facing, b.dot(along) / facing);
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0 && far < most {
                    most = far;
                }
            }
        }
        most
    }
}

/// What a look from one place on board does in each direction.
enum Reach {
    Everywhere,
    Each {
        /// How far it gets, in half metres. [`u8::MAX`] is without an end.
        far: Box<[u8; DIRECTIONS]>,
        /// The share of all looks from a body there that get out, in 255ths. More rather than less.
        open: Box<[u8; DIRECTIONS]>,
    },
}

/// Who looks, and how large he sees things.
#[derive(Clone, Copy)]
pub(crate) struct Eye {
    pub at: Vec3,
    /// How many dots, of 1440 lines, a metre covers that is one metre away. `None` counts every dot.
    pub dots: Option<f32>,
}

impl Eye {
    pub fn new(at: Vec3, fov: f32) -> Self {
        Self { at, dots: Some(720.0 / (fov * 0.5).tan()) }
    }
}

fn direction(way: Vec3) -> usize {
    let axis = way.abs().max_position();
    let side = axis * 2 + usize::from(way[axis] < 0.0);
    let square = |x: f32| (((x / way[axis].abs() + 1.0) * 0.5 * SQUARES as f32) as usize).min(SQUARES - 1);
    (side * SQUARES + square(way[(axis + 1) % 3])) * SQUARES + square(way[(axis + 2) % 3])
}

/// The way that `x` and `y`, from 0 to 1, are in this direction's square.
fn way(direction: usize, x: f32, y: f32) -> Vec3 {
    let (side, square) = (direction / (SQUARES * SQUARES), direction % (SQUARES * SQUARES));
    let axis = side / 2;
    let mut way = Vec3::ZERO;
    way[axis] = if side % 2 == 0 { 1.0 } else { -1.0 };
    way[(axis + 1) % 3] = ((square / SQUARES) as f32 + x) / SQUARES as f32 * 2.0 - 1.0;
    way[(axis + 2) % 3] = ((square % SQUARES) as f32 + y) / SQUARES as f32 * 2.0 - 1.0;
    way.normalize()
}

fn halves(metres: f32) -> u8 {
    (metres * 2.0).ceil().min(254.0) as u8
}

/// Evenly spread numbers from 0 to 1, always the same.
fn spread<const N: usize>(i: usize) -> [f32; N] {
    // One over powers of the root of x^7 = x + 1. Six numbers are the most, or they depend on each other.
    std::array::from_fn(|n| (0.5 + (i + 1) as f64 * 0.898_653_712_628_699_2_f64.powi(n as i32 + 1)).fract() as f32)
}

impl Reach {
    fn new(walls: &Walls, place: IVec3) -> Self {
        let low = place.as_vec3() * PLACE;
        let middle = low + Vec3::new(PLACE / 2.0, PLACE / 2.0 + MIDDLE, PLACE / 2.0);
        let start = |i: usize| {
            let [x, y, z, high, round, out] = spread(i);
            let inside = low + Vec3::new(x, y, z) * PLACE + Vec3::Y * MIDDLE;
            // Arms reach out, and he leans in the ship's space when it does.
            let wide = (0.6 + 0.3 * high) * out.sqrt();
            let (sin, cos) = (round * 2.0 * PI).sin_cos();
            let part = Vec3::new(cos * wide, high * 2.0 - MIDDLE, sin * wide);
            // No part of him is on the other side of a plank.
            let far = part.length();
            (walls.reach(inside, part / far, far, true) >= far).then_some(inside + part * 0.98)
        };
        let starts: Vec<Vec3> = (0..STARTS).filter_map(start).collect();
        if starts.is_empty() {
            return Self::Everywhere;
        }
        let ray = |i: usize| {
            let [x, y] = spread(i);
            // A step that shares no divisor with how many there are, so that each direction gets others.
            (starts[(i * 61 + i / DIRECTIONS) % starts.len()], way(i % DIRECTIONS, x, y))
        };
        let goes = |(from, way): (Vec3, Vec3)| walls.reach(from, way, f32::INFINITY, false);
        // On an open deck there is nothing to win.
        let some = (0..256).filter(|i| goes(ray(i * (DIRECTIONS / 256))).is_infinite()).count();
        if some > 256 / 4 {
            return Self::Everywhere;
        }
        let mut reached = [0; DIRECTIONS];
        // Rays that got out in a direction where none had before.
        let mut out = Vec::new();
        // In each direction the ray that got furthest, so it went through something.
        let mut best = [(0.0_f32, Vec3::ZERO, Vec3::Z); DIRECTIONS];
        let mut go = |(from, way): (Vec3, Vec3), out: &mut Vec<(Vec3, Vec3)>, best: &mut [(f32, Vec3, Vec3)]| {
            let reach = goes((from, way));
            if reach.is_infinite() && std::mem::replace(&mut reached[direction(way)], u8::MAX) != u8::MAX {
                out.push((from, way));
            }
            let best = &mut best[direction(way)];
            if reach > best.0 {
                *best = (reach, from, way);
            }
            // Near him, somewhere on the ray is in another direction from his middle than its end.
            let mut along = NEAR - 1.0;
            while along < 60.0 {
                let from_middle = from + way * along.min(reach) - middle;
                let now = &mut reached[direction(from_middle)];
                *now = (*now).max(halves(from_middle.length()));
                if along >= reach {
                    break;
                }
                along *= 1.2;
            }
        };
        (0..DIRECTIONS * RAYS).for_each(|i| go(ray(i), &mut out, &mut best));
        // Where one got out, others look for the edges of that opening, from all parts of him.
        let mut tried = 0;
        for at in 0..DIRECTIONS * FURTHER {
            let (reach, from, way) = best[at % DIRECTIONS];
            if reach.is_finite() {
                tried += 1;
                let [x, y, z, part] = spread(tried);
                let through = from + way * reach + (Vec3::new(x, y, z) - 0.5) * 0.6;
                let from = starts[((part * starts.len() as f32) as usize).min(starts.len() - 1)];
                go((from, (through - from).normalize_or(way)), &mut out, &mut best);
            }
        }
        while let Some((from, way)) = out.pop() {
            for _ in 0..AROUND {
                tried += 1;
                let [far, x, y, z, part] = spread(tried);
                let aside = (Vec3::new(x, y, z) - 0.5) * 0.6;
                let through = from + way * (0.5 + 12.0 * far * far) + aside;
                let from = starts[((part * starts.len() as f32) as usize).min(starts.len() - 1)];
                go((from, (through - from).normalize_or(way)), &mut out, &mut best);
            }
        }
        // Between the rays, and a moment ahead, so that he moves before he comes into sight.
        let wider = |all: &[u8; DIRECTIONS]| -> Box<[u8; DIRECTIONS]> {
            let most = |i: usize| {
                let (side, x, y) = (i / (SQUARES * SQUARES), i / SQUARES % SQUARES, i % SQUARES);
                let around = [-0.5, 0.5, 1.5].iter().flat_map(|a| [-0.5, 0.5, 1.5].map(|b| (*a, b)));
                let near = |(a, b)| all[direction(way((side * SQUARES + x) * SQUARES + y, a, b))];
                around.map(near).max().unwrap_or(0)
            };
            (0..DIRECTIONS).map(most).collect::<Vec<_>>().try_into().unwrap()
        };
        let open = |i: usize| {
            if reached[i] != u8::MAX {
                return 0;
            }
            let gets_out = |n: &usize| {
                let [x, y, part] = spread(i * WIDTH + n);
                goes((starts[((part * starts.len() as f32) as usize).min(starts.len() - 1)], way(i, x, y)))
                    .is_infinite()
            };
            let out = (0..WIDTH).filter(gets_out).count();
            // Nothing that got through is still an opening.
            ((out + 1) * 255).div_ceil(WIDTH + 1) as u8
        };
        let open: Vec<u8> = (0..DIRECTIONS).map(open).collect();
        Self::Each { far: wider(&reached), open: wider(&open.try_into().unwrap()) }
    }

    /// Whether anyone `to` metres away in this direction sees him.
    fn sees(&self, way: Vec3, to: f32) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Each { far, .. } => {
                let reach = far[direction(way)];
                reach == u8::MAX || to < NEAR || to <= f32::from(reach) / 2.0 + 0.5
            }
        }
    }

    /// Whether so little of him shows that someone at `to` who sees things this large doesn't miss him.
    fn hardly(&self, to: Vec3, dots: f32) -> bool {
        let (far, dots) = (to.length(), dots / to.length());
        match self {
            Self::Everywhere => false,
            Self::Each { open, .. } => {
                far > FAR && f32::from(open[direction(to)]) / 255.0 * ROOM * dots * dots < FEWEST_DOTS
            }
        }
    }
}

/// One model file, for all ships made from it.
struct Hull {
    walls: Option<Arc<Walls>>,
    building: Option<Task<Walls>>,
    places: HashMap<IVec3, Reach>,
    wanted: HashSet<IVec3>,
    going: HashMap<IVec3, Task<Reach>>,
    /// What an eye at each place where one was sees of the open.
    outlooks: HashMap<IVec3, Outlook>,
    looking: HashMap<IVec3, Task<Outlook>>,
    looked_from: Option<IVec3>,
    /// Nobody aboard was asked for yet.
    new: bool,
}

/// What hides people, for each model file.
#[derive(Resource, Default)]
pub(crate) struct Hulls {
    each: HashMap<AssetId<Gltf>, Hull>,
    /// Threads of its own. Bevy's for such work are few, and shaders wait for them too.
    workers: Option<TaskPool>,
}

/// On a thing whose planks may hide people.
#[derive(Component)]
pub(crate) struct Hides(AssetId<Gltf>);

/// On a model that was looked at for [`Hides`].
#[derive(Component)]
pub(crate) struct LookedAt;

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Hulls>().add_systems(
        Update,
        // Without materials nothing is drawn that a man could hide behind.
        (build.run_if(resource_exists::<Assets<SurfaceMaterial>>), look_out)
            .chain()
            .after(crate::scene::place_things)
            .in_set(crate::scene::SceneSet::Draw),
    );
}

type Paint = AnyOf<(&'static MeshMaterial3d<StandardMaterial>, &'static MeshMaterial3d<SurfaceMaterial>)>;

/// Reads the triangles of each new model that is large enough.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn build(
    mut commands: Commands,
    status: Res<SceneStatus>,
    new: Query<(Entity, &Model, &ChildOf), Without<LookedAt>>,
    things: Query<&Thing>,
    drawn: Query<(&Mesh3d, Paint)>,
    (meshes, plain, surfaces): (Res<Assets<Mesh>>, Res<Assets<StandardMaterial>>, Res<Assets<SurfaceMaterial>>),
    places: TransformHelper,
    mut hulls: ResMut<Hulls>,
) {
    if *status != SceneStatus::Ready {
        return;
    }
    for (entity, model, above) in &new {
        let Some(parts) = model.finest() else { continue };
        commands.entity(entity).insert(LookedAt);
        let thing = above.parent();
        if !matches!(things.get(thing), Ok(Thing::Object(_))) || model.radius().is_none_or(|radius| radius < SMALLEST) {
            continue;
        }
        commands.entity(thing).insert(Hides(model.file()));
        if hulls.each.contains_key(&model.file()) {
            continue;
        }
        let mut all = Vec::new();
        for part in parts {
            let Ok((mesh, paint)) = drawn.get(part) else { continue };
            let paint = match paint {
                (Some(paint), _) => plain.get(&paint.0),
                (_, Some(paint)) => surfaces.get(&paint.0).map(|surface| &surface.base),
                _ => None,
            };
            // Cloth lets light through, and moves.
            let solid = |paint: &&StandardMaterial| {
                paint.alpha_mode == AlphaMode::Opaque
                    && paint.diffuse_transmission == 0.0
                    && paint.specular_transmission == 0.0
                    && paint.cull_mode != Some(Face::Front)
            };
            let Some(paint) = paint.filter(solid) else { continue };
            let (Ok(place), Ok(whole)) =
                (places.compute_global_transform(part), places.compute_global_transform(thing))
            else {
                continue;
            };
            let place = place.reparented_to(&whole);
            let Some(triangles) = meshes.get(&mesh.0).and_then(|mesh| mesh.triangles().ok()) else { continue };
            let both = paint.cull_mode.is_none();
            all.extend(triangles.map(|t| (t.vertices.map(|corner| place.transform_point(corner)), both)));
        }
        let building = Some(workers(&mut hulls.workers).spawn(async move { Walls::new(all) }));
        hulls.each.insert(model.file(), Hull { building, ..Hull::new(None) });
    }
}

/// Works out the places where people stand by now, and the one where the eye is.
pub(crate) fn look_out(mut hulls: ResMut<Hulls>) {
    let hulls = &mut *hulls;
    for hull in hulls.each.values_mut() {
        if let Some(walls) = hull.building.as_mut().and_then(|building| block_on(poll_once(building))) {
            (hull.walls, hull.building) = (Some(Arc::new(walls)), None);
        }
        let Hull { walls: Some(walls), places, wanted, going, outlooks, looking, looked_from, .. } = hull else {
            continue;
        };
        looking.retain(|place, task| {
            let found = block_on(poll_once(task));
            let done = found.is_some();
            outlooks.extend(found.map(|outlook| (*place, outlook)));
            !done
        });
        // Whoever moves fast leaves places behind before they are worked out.
        if let Some(place) = looked_from.take().filter(|place| looking.len() < AHEAD && !looking.contains_key(place)) {
            let walls = walls.clone();
            let look = async move { Outlook::new(&walls, place) };
            looking.insert(place, workers(&mut hulls.workers).spawn(look));
        }
        going.retain(|place, task| {
            let found = block_on(poll_once(task));
            let done = found.is_some();
            places.extend(found.map(|reach| (*place, reach)));
            !done
        });
        for place in wanted.drain() {
            if !going.contains_key(&place) && !places.contains_key(&place) {
                let walls = walls.clone();
                let look = async move { Reach::new(&walls, place) };
                going.insert(place, workers(&mut hulls.workers).spawn(look));
            }
        }
    }
}

fn workers(now: &mut Option<TaskPool>) -> &TaskPool {
    now.get_or_insert_with(|| {
        let threads = (available_parallelism() as f32 * CORES).ceil() as usize;
        TaskPoolBuilder::new().num_threads(threads).thread_name("Behind planks".into()).build()
    })
}

impl Hull {
    fn new(walls: Option<Arc<Walls>>) -> Self {
        let (building, places, wanted, going) = default();
        let (outlooks, looking, looked_from) = default();
        Self { walls, building, places, wanted, going, outlooks, looking, looked_from, new: true }
    }
}

/// A ship that is drawn now, and where.
pub(crate) struct Around<'a> {
    hull: &'a mut Hull,
    ships: Vec<(Vec3, Quat)>,
}

impl Hulls {
    /// Those that hide anyone now. `ships` are the places of all that are drawn.
    pub(crate) fn around<'a>(&'a mut self, ships: impl Iterator<Item = (&'a Hides, Vec3, Quat)>) -> Vec<Around<'a>> {
        let mut at: HashMap<AssetId<Gltf>, Vec<(Vec3, Quat)>> = HashMap::default();
        ships.for_each(|(hides, place, turned)| at.entry(hides.0).or_default().push((place, turned)));
        let ready = self.each.iter_mut().filter(|(_, hull)| hull.walls.is_some());
        ready.filter_map(|(file, hull)| Some(Around { hull, ships: at.remove(file)? })).collect()
    }
}

/// Has everyone's place worked out ahead, on a ship that was just loaded, in sight or not.
pub(crate) fn ask_ahead(around: &mut [Around], everyone: impl Iterator<Item = (Vec3, Quat)>) {
    let mut new: Vec<_> = around
        .iter_mut()
        .filter_map(|Around { hull, ships }| {
            std::mem::take(&mut hull.new).then(|| Around { hull, ships: ships.clone() })
        })
        .collect();
    if !new.is_empty() {
        everyone.for_each(|(feet, turned)| {
            hidden(
                &mut new,
                feet,
                turned,
                Eye { at: Vec3::ZERO, dots: None },
                false,
                (std::iter::empty(), std::iter::empty()),
            );
        });
    }
}

/// Whether planks hide someone whose feet are at `feet` from whoever is at `eye`, and keep the light of all `suns` and
/// `lamps` off him. The suns shine this way, the lamps hang there. Whoever is far away doesn't miss a few dots of him, nor his shadow on the planks inside.
pub(crate) fn hidden(
    around: &mut [Around],
    feet: Vec3,
    turned: Quat,
    eye: Eye,
    in_view: bool,
    (suns, lamps): (impl Iterator<Item = Vec3> + Clone, impl Iterator<Item = Vec3> + Clone),
) -> bool {
    around.iter_mut().any(|Around { hull, ships }| {
        let Hull { walls: Some(walls), places, wanted, .. } = &mut **hull else { return false };
        ships.iter().any(|(at, ship)| {
            let back = ship.inverse();
            let own = back * (feet - at);
            if !walls.holds(own) || (back * turned * Vec3::Y).y < UPRIGHT {
                return false;
            }
            let place = (own / PLACE).floor().as_ivec3();
            let Some(reach) = places.get(&place) else {
                wanted.insert(place);
                return false;
            };
            let middle = (place.as_vec3() + 0.5) * PLACE + Vec3::Y * MIDDLE;
            let looker = back * (eye.at - at);
            let to = looker - middle;
            // Whoever is aboard as well may look along the whole deck.
            let dots = eye.dots.filter(|_| !walls.holds(looker));
            let hardly = dots.is_some_and(|dots| reach.hardly(to, dots));
            if in_view && !hardly && reach.sees(to, to.length()) {
                return false;
            }
            let small = dots.is_some_and(|dots| to.length() > FAR && dots / to.length() < SHADOW_DOTS);
            let shadow_matters = !small || matches!(reach, Reach::Everywhere);
            let from_lamp = |lamp: Vec3| {
                let to = back * (lamp - at) - middle;
                reach.sees(to, to.length())
            };
            let lit =
                || suns.clone().any(|light| reach.sees(back * -light, f32::INFINITY)) || lamps.clone().any(from_lamp);
            !(shadow_matters && lit())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed room, 8 x 2.2 x 16 m, whose planks are drawn from both sides, with a hatch and a gun port in it.
    pub(super) fn room(hatch: f32, port: f32) -> Walls {
        let mut all = Vec::new();
        let mut plank = |at: Vec3, a: Vec3, b: Vec3| {
            let corners = [at, at + a, at + a + b, at + b];
            all.extend([[0, 1, 2], [0, 2, 3]].map(|t| (t.map(|i| corners[i]), true)));
        };
        let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
        plank(Vec3::new(-4.0, 0.0, -8.0), x * 8.0, z * 16.0);
        plank(Vec3::new(-4.0, 0.0, -8.0), x * 8.0, y * 2.2);
        plank(Vec3::new(-4.0, 0.0, 8.0), x * 8.0, y * 2.2);
        plank(Vec3::new(-4.0, 0.0, -8.0), z * 16.0, y * 2.2);
        // The hatch is in the middle of the deck above.
        let deck = Vec3::new(-4.0, 2.2, -8.0);
        plank(deck, x * 8.0, z * (8.0 - hatch));
        plank(deck + z * (8.0 + hatch), x * 8.0, z * (8.0 - hatch));
        plank(deck + z * (8.0 - hatch), x * (4.0 - hatch), z * hatch * 2.0);
        plank(deck + z * (8.0 - hatch) + x * (4.0 + hatch), x * (4.0 - hatch), z * hatch * 2.0);
        // The port is at the right, a metre above the floor and 3 m ahead of the middle.
        let side = Vec3::new(4.0, 0.0, -8.0);
        plank(side, z * 16.0, y * (1.0 - port));
        plank(side + y * (1.0 + port), z * 16.0, y * (1.2 - port));
        plank(side + y * (1.0 - port), z * (5.0 - port), y * port * 2.0);
        plank(side + y * (1.0 - port) + z * (5.0 + port), z * (11.0 - port), y * port * 2.0);
        Walls::new(all)
    }

    fn place(feet: Vec3) -> IVec3 {
        (feet / PLACE).floor().as_ivec3()
    }

    fn sees(reach: &Reach, feet: Vec3, eye: Vec3) -> bool {
        let from = eye - (place(feet).as_vec3() + 0.5) * PLACE - Vec3::Y * MIDDLE;
        reach.sees(from, from.length())
    }

    #[test]
    fn whoever_shows_through_a_hatch_or_a_gun_port_is_seen() {
        let walls = room(1.0, 0.25);
        let (mut hidden, mut shows) = (0, 0);
        for man in 0..24 {
            let [x, z, ..] = spread::<4>(man);
            let feet = Vec3::new(x * 7.0 - 3.5, 0.05, z * 15.0 - 7.5);
            let reach = Reach::new(&walls, place(feet));
            for look in 0..600 {
                let [x, y, z, far] = spread::<4>(look + man * 600);
                let way = Vec3::new(x * 2.0 - 1.0, y * 1.2 - 0.2, z * 2.0 - 1.0).normalize();
                // On deck, beside the ship and far away. Never in the planks.
                let eye = Vec3::Y * 2.0 + way * (9.0 + 80.0 * far * far);
                let part = |i: usize| {
                    let [high, round, ..] = spread::<4>(i);
                    feet + Vec3::new((round * 2.0 * PI).cos() * 0.25, high * 1.75, (round * 2.0 * PI).sin() * 0.25)
                };
                let shown = |part: &Vec3| {
                    let away = eye - *part;
                    walls.reach(*part, away.normalize(), away.length(), true) >= away.length()
                };
                let many = (0..240).map(part).filter(shown).count();
                let truly = many > 0;
                let sees = sees(&reach, feet, eye);
                assert!(sees || !truly, "{many} parts of 240 of a man at {feet} show from {eye}");
                hidden += usize::from(!sees);
                shows += usize::from(truly);
            }
        }
        assert!(shows > 300, "too few looks through an opening to say anything: {shows}");
        assert!(hidden > 24 * 600 * 6 / 10, "only {hidden} of {} looks are kept off, {shows} truly show", 24 * 600);
    }

    /// Counts what really shows, dot by dot.
    #[test]
    fn only_men_of_whom_a_few_dots_show_are_left_out_from_afar() {
        let walls = room(1.0, 0.25);
        let dots = Eye::new(Vec3::ZERO, 0.8).dots.unwrap();
        let (mut out, mut kept) = (0, 0);
        for man in 0..24 {
            let [x, z, ..] = spread::<4>(man);
            let feet = Vec3::new(x * 7.0 - 3.5, 0.05, z * 15.0 - 7.5);
            let reach = Reach::new(&walls, place(feet));
            let middle = (place(feet).as_vec3() + 0.5) * PLACE + Vec3::Y * MIDDLE;
            for look in 0..800 {
                let [x, y, z, far] = spread::<4>(look + man * 800);
                let way = Vec3::new(x * 2.0 - 1.0, y * 0.8 - 0.1, z * 2.0 - 1.0).normalize();
                let to = way * (35.0 + 150.0 * far);
                if !reach.sees(to, to.length()) {
                    continue;
                }
                if !reach.hardly(to, dots) {
                    kept += 1;
                    continue;
                }
                out += 1;
                // He is a board half a metre wide that faces whoever looks.
                let aside = way.cross(Vec3::Y).normalize();
                let shows = |i: &usize| {
                    let [across, high] = spread(*i);
                    let part = feet + aside * (across - 0.5) * 0.5 + Vec3::Y * high * 1.8;
                    let away = middle + to - part;
                    walls.reach(part, away.normalize(), away.length(), true) >= away.length()
                };
                let area = (0..400).filter(shows).count() as f32 / 400.0 * 0.9;
                let shown = area * (dots / to.length()).powi(2);
                assert!(shown < FEWEST_DOTS * 1.5, "{shown} dots of a man at {feet} from {to}");
            }
        }
        assert!(out > 100 && kept > 100, "{out} left out, {kept} kept");
        // Nobody misses him from afar, but through a spyglass.
        let eye = (0..DIRECTIONS).map(|i| way(i, 0.5, 0.5) * 150.0);
        let reach = Reach::new(&walls, place(Vec3::new(3.0, 0.05, 1.0)));
        assert!(
            eye.clone().filter(|to| reach.hardly(*to, dots * 20.0)).count()
                < eye.filter(|to| reach.hardly(*to, dots)).count()
        );
    }

    #[test]
    fn whoever_stands_in_the_same_room_or_on_deck_is_seen() {
        let walls = room(0.0, 0.0);
        let below = Vec3::new(-2.0, 0.05, -6.0);
        let reach = Reach::new(&walls, place(below));
        for eye in [Vec3::new(3.5, 1.7, 7.5), Vec3::new(-2.0, 1.0, -3.0), Vec3::new(-2.0, 1.7, -6.0)] {
            assert!(sees(&reach, below, eye), "from {eye}");
        }
        assert!(!sees(&reach, below, Vec3::new(3.5, 8.0, 7.5)));
        assert!(!sees(&reach, below, Vec3::new(0.0, 40.0, 0.0)));
        assert!(matches!(Reach::new(&walls, place(Vec3::new(0.0, 2.25, 0.0))), Reach::Everywhere));
    }

    /// Each man shows at first, until his place is known, and then the ship may turn and move.
    #[test]
    fn planks_hide_people_wherever_the_ship_is() {
        let mut hulls = Hulls::default();
        let file = AssetId::<Gltf>::default();
        let walls = Some(Arc::new(room(0.0, 0.0)));
        hulls.each.insert(file, Hull::new(walls));
        let mut world = World::new();
        world.insert_resource(hulls);
        let hides = Hides(file);
        let (at, turned) = (Vec3::new(50.0, 1.0, -20.0), Quat::from_euler(EulerRot::YXZ, 1.0, 0.1, 0.2));
        let feet = at + turned * Vec3::new(1.0, 0.1, 2.0);
        let ask = |world: &mut World, eye: Vec3, sun: Vec3, lamp: Option<Vec3>| {
            let mut hulls = world.resource_mut::<Hulls>();
            let mut around = hulls.around([(&hides, at, turned)].into_iter());
            hidden(
                &mut around,
                feet,
                Quat::IDENTITY,
                Eye { at: eye, dots: None },
                true,
                (std::iter::once(sun), lamp.into_iter()),
            )
        };
        let (far, light) = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(0.3, -1.0, 0.0).normalize());
        assert!(!ask(&mut world, far, light, None), "nobody knows yet");
        let schedule = &mut Schedule::default();
        schedule.add_systems(look_out);
        for _ in 0..2000 {
            schedule.run(&mut world);
            if ask(&mut world, far, light, None) {
                let (inside, outside) = (at + turned * Vec3::new(-3.0, 1.0, -6.0), at + turned * Vec3::Y * 9.0);
                assert!(!ask(&mut world, inside, light, None), "from the same room");
                assert!(!ask(&mut world, far, light, Some(inside)), "a lamp in the same room");
                assert!(ask(&mut world, far, light, Some(outside)), "a lamp on deck");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("he is never hidden");
    }
}
