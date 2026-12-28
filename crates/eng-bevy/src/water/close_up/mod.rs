//! Loose water near the eye as pieces that push on each other, see `README.md` in `water/liquid`. Off unless [`CloseUp`]
//! says so.
//!
//! It is a close-up, never a second truth: how much water there is and how fast it runs comes from [`Loose`], and what
//! comes over the rail from the [`Blows`]. Nothing is read back. The pieces live in a box in the hull's own space, that
//! wakes where a wave comes over the rail and sleeps again once the water there is only a sheet.

mod draw;
mod site;

use super::{
    Prepared,
    aboard::{Wetted, ship_from_render},
    blows::{Blow, Blows},
    film::Soak,
    held::Loose,
    liquid::{Feels, following::Born},
};
use crate::{
    play::{Passed, Trails},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet, to_render},
};
use bevy::{math::DVec2, prelude::*};
use eng_core::{DT, DVec3, GRAVITY, Motion, Pose};
use eng_ocean::basin::Felt;
use site::{NATURE, PIECE, Site};
use std::sync::Arc;

/// Whether loose water near the eye is made of pieces.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CloseUp(pub bool);

/// Metres from the eye beyond which nothing wakes.
const NEAR: f32 = 40.0;
/// A longer step in time is a jump, seconds.
const JUMP: f64 = 0.25;
/// Seconds without a wave after which it sleeps.
const TIRES: f64 = 12.0;
/// See `JOLT` in `held.rs`.
const JOLT: f64 = 40.0;

/// What the card has to do for one picture.
#[derive(Clone)]
struct Order {
    site: Arc<Site>,
    told: Vec<Vec4>,
    born: Vec<Born>,
    feels: Feels,
    steps: u32,
    seconds: f32,
    /// Everything begins anew, with what the map says.
    fresh: bool,
}

/// What the card has not been told yet, and where the box is now.
#[derive(Resource, Default)]
struct Orders {
    all: Vec<Order>,
    awake: Option<Awake>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Awake {
    ship_from_render: Mat4,
    render_from_box: Mat4,
    /// How far the hull's inside reaches to both sides, and how high her sides are.
    rails: Vec3,
    time: f32,
}

pub fn build(app: &mut App) {
    app.init_resource::<CloseUp>()
        .init_resource::<Orders>()
        .add_systems(Update, watch.after(Soak).in_set(SceneSet::Draw).run_if(resource_exists::<Prepared>.and_then(on)));
    draw::build(app);
}

fn on(on: Res<CloseUp>) -> bool {
    on.0
}

struct Watched {
    site: Arc<Site>,
    time: f64,
    /// When the last wave came.
    wave: f64,
    /// What the map said last.
    told: Vec<Vec4>,
    /// Of a step, that has not been played yet, seconds.
    rest: f64,
}

#[allow(clippy::too_many_arguments)]
fn watch(
    (frame, origin, trails, data): (Res<CurrentFrame>, Res<Origin>, Res<Trails>, Res<SceneData>),
    (loose, blows, wetted): (Res<Loose>, Res<Blows>, Res<Wetted>),
    camera: Query<&Transform, With<SceneCamera>>,
    mut watched: Local<Option<Watched>>,
    mut orders: ResMut<Orders>,
) {
    let Ok(eye) = camera.single() else { return };
    let now = frame.0.time;
    let wind = data.sea.as_ref().and_then(|sea| sea.wind.as_ref()).map_or(DVec2::ZERO, |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        DVec2::new(sin, -cos) * wind.wind_speed_10m
    });
    let pose = |name: &str| frame.0.objects.iter().find(|object| object.name == name).map(|object| object.value);
    let near = |name: &str, along: f64| {
        let at = pose(name)?.point_to_world(DVec3::new(0.0, 2.0, along));
        Some(to_render(at, &origin).distance(eye.translation)).filter(|far| *far < NEAR)
    };
    // The newest wave that comes over a rail near the eye.
    let newest = (blows.0.iter())
        .flat_map(|(name, blows)| blows.iter().map(move |blow| (name, blow)))
        .filter(|(name, blow)| blow.time <= now && blow.comes(wind).is_some() && near(name, blow.at.y).is_some())
        .max_by(|a, b| a.1.time.total_cmp(&b.1.time));
    if let Some((name, blow)) = newest {
        let along = blow.at.y as f32;
        let within = |watched: &Watched| watched.site.name == *name && watched.site.reaches(along);
        match watched.as_mut() {
            Some(watched) if within(watched) => watched.wave = blow.time,
            Some(watched) if watched.time >= blow.time && now - watched.wave < TIRES => {}
            _ => {
                let site = wetted.shape(name).and_then(|shape| Site::new(name, shape, along));
                *watched = site.map(|site| Watched {
                    site: Arc::new(site),
                    time: f64::NAN,
                    wave: blow.time,
                    told: Vec::new(),
                    rest: 0.0,
                });
            }
        }
    }
    if watched.as_ref().is_some_and(|watched| now - watched.wave > TIRES || pose(&watched.site.name).is_none()) {
        *watched = None;
    }
    let Some(watched) = watched.as_mut() else {
        orders.awake = None;
        return;
    };
    let site = watched.site.clone();
    let place = pose(&site.name).expect("looked up above");
    let ship_from_render = ship_from_render(&place, &origin);
    orders.awake = Some(Awake {
        ship_from_render,
        render_from_box: ship_from_render.inverse() * Mat4::from_translation(site.corner),
        rails: site.sides(),
        time: now.rem_euclid(3600.0) as f32,
    });
    if watched.time == now {
        return;
    }
    let passed = now - watched.time;
    // Also if it is new.
    let fresh = !(0.0..JUMP).contains(&passed);
    let (from, seconds) = if fresh { (now, 0.0) } else { (watched.time, passed) };
    let step = f64::from(NATURE.step);
    let steps = ((seconds + if fresh { 0.0 } else { watched.rest }) / step).floor();
    watched.rest = if fresh { 0.0 } else { seconds + watched.rest - steps * step };
    watched.time = now;
    match loose.0.get(&site.name) {
        Some(held) => watched.told = site.told(held, now),
        None if watched.told.is_empty() => watched.told = site.no_map(),
        None => {}
    }
    let told = watched.told.clone();
    let own = blows.0.iter().filter(|(name, _)| *name == site.name).flat_map(|(_, blows)| blows);
    let born: Vec<Born> = own.flat_map(|blow| over(blow, wind, &site, [from, now])).collect();
    let feels = felt(&trails.2.0, &site.name, [from, now]).map_or_else(Feels::default, |felt| Feels {
        pull: felt.pull.as_vec3(),
        turning: felt.turns.as_vec3(),
        turning_change: felt.turns_faster.as_vec3(),
        pivot: -site.corner,
    });
    orders.all.push(Order { site, told, born, feels, steps: steps as u32, seconds: seconds as f32, fresh });
}

/// How something moved from one step to the next.
fn motion(before: &Pose, after: &Pose) -> Motion {
    let turned = after.rotation * before.rotation.inverse();
    let turned = if turned.w < 0.0 { -turned } else { turned };
    Motion { linear: (after.position - before.position) / DT, angular: turned.to_scaled_axis() / DT }
}

/// What was felt in a hull over the steps between two moments, on average.
pub fn felt<'a>(path: impl IntoIterator<Item = &'a Arc<Passed>>, name: &str, [from, to]: [f64; 2]) -> Option<Felt> {
    let poses: Vec<Pose> = (path.into_iter())
        .filter(|step| step.time > from - 2.5 * DT && step.time < to + 0.5 * DT)
        .filter_map(|step| step.pose(name))
        .collect();
    let all: Vec<Felt> = (poses.windows(3))
        .map(|p| {
            let mut felt = Felt::between(p[2].rotation, &motion(&p[0], &p[1]), &motion(&p[1], &p[2]), DT);
            let still = Felt::still(p[2].rotation).pull;
            felt.pull = still + (felt.pull - still).clamp_length_max(JOLT);
            felt.turns_faster = felt.turns_faster.clamp_length_max(JOLT / 10.0);
            felt
        })
        .collect();
    let count = all.len() as f64;
    let mean = |of: fn(&Felt) -> DVec3| all.iter().map(of).sum::<DVec3>() / count;
    match poses.last() {
        _ if !all.is_empty() => {
            Some(Felt { pull: mean(|f| f.pull), turns: mean(|f| f.turns), turns_faster: mean(|f| f.turns_faster) })
        }
        last => last.map(|pose| Felt::still(pose.rotation)),
    }
}

/// A number from 0 to 1 that looks like chance.
fn chance(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

/// Smooth chance between whole numbers, from -1 to 1.
fn waves(at: f32, seed: u32) -> f32 {
    let (whole, part) = (at.floor(), at.fract().rem_euclid(1.0));
    let of = |i: f32| chance((i as i32 as u32).wrapping_mul(31).wrapping_add(seed)) * 2.0 - 1.0;
    of(whole) + (of(whole + 1.0) - of(whole)) * part * part * (3.0 - 2.0 * part)
}

/// How much water a wave brings over the rail, m³. The same amount lands in the hull's map, see `thrown` in `held.rs`.
fn amount(blow: &Blow, much: f64, half: f64) -> f64 {
    if blow.over > 0.0 {
        return much * 2.0 * half;
    }
    let rail = (2.0 * GRAVITY * blow.rail.max(0.0)).sqrt();
    let struck = blow.force * (blow.high + 0.4).min(2.5) * 0.9;
    struck * (1.0 - rail / blow.fastest()).clamp(0.0, 1.0) * much.min(1.0) * 2.0 * half
}

/// The pieces of one wave that pass over the rail between two moments, in the box's space.
fn over(blow: &Blow, wind: DVec2, site: &Site, [from, to]: [f64; 2]) -> Vec<Born> {
    /// Along the rail, metres.
    const STRIP: f32 = 0.1;
    /// How much later than the first of it the last places get any, in parts of how long it lasts.
    const LATEST: f32 = 0.5;
    let Some(comes) = blow.comes(wind).filter(|_| to > from) else { return Vec::new() };
    let part = |time: f64| ((time - blow.time - comes.after) / comes.lasts) as f32;
    let (first, last) = (part(from), part(to));
    if last <= 0.0 || first >= 1.0 + LATEST {
        return Vec::new();
    }
    // Slowly at first, then much, then less and less.
    let came = |part: f32| {
        let p = part.clamp(0.0, 1.0);
        p * p * (6.0 - 8.0 * p + 3.0 * p * p)
    };
    let (half, volume) = (comes.half as f32, amount(blow, comes.much, comes.half) as f32);
    let seed = (blow.seed * 1e3) as i64 as u32;
    let edge = blow.edge().as_vec2();
    let strips = (2.0 * half / STRIP).ceil() as i32;
    let mut born = Vec::new();
    for strip in 0..strips {
        let along = -half + (strip as f32 + 0.5) * STRIP;
        let off = (along / half).powi(2);
        let place = edge.y + along * blow.faces.x.abs() as f32;
        // Only over the sides, not over the bow.
        let Some(rail) = site.rail(blow.faces.x as f32, place).filter(|_| blow.faces.x.abs() > 0.7) else { continue };
        let later = LATEST * (0.6 * off + 0.4 * (0.5 + 0.5 * waves(along * 1.1, seed)));
        let lumps = 1.0 + 0.45 * waves(along * 2.3, seed ^ 77);
        // 4/3 makes up for the ends, where less comes.
        let share = 0.75 * (1.0 - off) * lumps * STRIP / half;
        let volume = volume * share * (came(last - later) - came(first - later));
        let count = volume / PIECE.powi(3);
        let tick = seed.wrapping_add((from * 960.0) as u32 * 7919).wrapping_add(strip as u32 * 104_729);
        let count = (count + chance(tick)) as u32;
        if count == 0 {
            continue;
        }
        let lively = 1.0 + 0.16 * waves(along * 3.7, seed ^ 5) + 0.12 * waves(last * 9.0 + along, seed ^ 9);
        let speed = Vec3::new(-rail.side * comes.inward as f32, comes.upward as f32, 0.0) * lively;
        let slant = 0.35 * waves(along * 1.7 + 40.0, seed ^ 3);
        let seconds = (to - from) as f32;
        // As thick as it has to be for its speed.
        let thick = (volume / (seconds * STRIP * speed.length())).max(PIECE);
        let across = Vec3::new(rail.side * speed.y.abs(), speed.x.abs(), 0.0).normalize();
        for i in 0..count {
            let any = |n: u32| chance(tick.wrapping_add(1 + i * 5 + n));
            let start = Vec3::new(rail.place.x + rail.side * 0.1, rail.place.y + PIECE, place);
            let place = start + across * thick * any(0) + speed * seconds * any(1) + Vec3::Z * STRIP * (any(2) - 0.5);
            let speed = speed + Vec3::new(0.0, 0.0, slant) + 0.25 * (Vec3::new(any(3), any(4), any(2)) - 0.5);
            born.push(Born { place: place - site.corner, speed, air: 0.3 + 0.3 * lumps * any(4) });
        }
    }
    born
}
