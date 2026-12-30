//! Smoke, and the fire it comes out of. There is one system for all of it: puffs, from a tongue of flame to the last veil.
//!
//! Nothing is remembered between pictures. Whoever blows smoke says where, when and how, and the place, size and thinness
//! of every puff follow from that, the wind and the time. So a moment looks the same however one got there.

mod draw;
pub(crate) mod flashes;

pub(crate) use draw::SmokePlugin;
pub use draw::Smoky;
pub(crate) use flashes::{FLASHES, Flash, add_flashes};

use crate::{
    indoors,
    play::Trails,
    scene::{CurrentFrame, Eye, Origin, SceneCamera, SceneData, to_render},
};
use bevy::{camera::Exposure, platform::collections::HashMap, prelude::*, render::render_resource::ShaderType};
use eng_core::DVec3;
use eng_sim::Blown;
use flashes::{FIRST_ROOM, ONLY_SMOKE, OUTDOORS};
use std::f32::consts::TAU;

/// What any source blew out: by the name of the source, all of it. A source replaces its own list. For the same moment to
/// look the same however one got there, the list has to hold everything of the last [`Smokes::LASTS`] seconds, also after
/// a jump. The wind is the scene's.
#[derive(Resource, Clone, Debug, Default)]
pub struct Smokes(pub HashMap<String, Vec<Blown>>);

impl Smokes {
    /// Seconds after which nothing is left of it.
    pub const LASTS: f64 = 100.0;
}

/// What of the smoke is drawn, to measure what it costs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmokeWork {
    pub none: bool,
    /// As many puffs far away and later on as near the eye and at first.
    pub every_puff: bool,
    /// Puffs keep no light off each other.
    pub no_shadows: bool,
}

/// One puff, as the shader has it.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Puff {
    /// In Bevy's space.
    place: Vec3,
    /// Metres. Half the side of its card.
    radius: f32,
    /// The way that the stored picture's right side points, or zero if it only turns by `turn`.
    along: Vec3,
    turn: f32,
    color: Vec3,
    /// How much light its middle holds up: 1 lets 1/e through.
    thick: f32,
    /// Of the stored pictures, with the share of the next one after the point.
    step: f32,
    /// The last step it can go on to.
    last: f32,
    /// -1 mirrors the picture.
    mirror: f32,
    /// cd/m² of its hottest fire.
    fire: f32,
    /// Which cloud it is a part of, and which of all shades it is itself.
    cloud: u32,
    shade: u32,
    /// The number of the room it came out in, or [`NOWHERE`]. It is only drawn in there.
    room: f32,
}

/// What a puff, or a whole cloud, keeps off of the light of others: a soft ball.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Shade {
    place: Vec3,
    radius: f32,
    /// In its middle, as [`Puff::thick`].
    thick: f32,
    /// Of a cloud: its first puff in the list of puffs' shades, and how many it has.
    first: u32,
    count: u32,
}

/// The soft ball that keeps off as much light as all of `parts` do, and spreads as far.
fn as_one(parts: &[Shade]) -> Shade {
    let much = |shade: &Shade| shade.thick * shade.radius * shade.radius;
    let all: f32 = parts.iter().map(much).sum();
    let place = parts.iter().map(|part| part.place * much(part)).sum::<Vec3>() / all;
    // Seen from any side a puff is a bell curve of 0.1 r² each way, and a third of how far it lies apart adds to that.
    let spread = |part: &Shade| much(part) * (part.radius * part.radius + part.place.distance_squared(place) / 0.3);
    let square = parts.iter().map(spread).sum::<f32>() / all;
    Shade { place, radius: square.sqrt(), thick: all / square, ..default() }
}

/// The puffs in the picture, the farthest first, and the flashes, the strongest first. Light that puffs keep off each other
/// is worked out one by one within a cloud. Every other cloud counts as one ball, or each puff would ask every other one.
#[derive(Resource, Default, Clone)]
struct Puffs {
    puffs: Vec<Puff>,
    walls: Option<indoors::Walls>,
    clouds: Vec<Shade>,
    /// Of the puffs, cloud after cloud.
    shades: Vec<Shade>,
    flashes: Vec<Flash>,
}

/// Of [`Puff::room`]: outdoors.
const NOWHERE: f32 = -1.0;
/// Puffs of smoke that one source gets, and how many are left of them far away or late.
const PUFFS: u32 = 40;
const FEWEST: f64 = 7.0;
/// Metres from the eye up to which all of them are there.
const NEAR: f64 = 30.0;
/// Different recordings of a puff, and the steps of each.
const KINDS: [f32; 2] = [4.0, 16.0];
/// Steps of a puff, and of fire that turns into one, in the stored pictures.
const STEPS: [f32; 2] = [64.0, 16.0];
/// Colder smoke has no fire in it.
const GLOWS: f64 = 0.3;
/// Seconds after which air has taken smoke along.
const TAKEN: f64 = 0.8;
/// How fast smoke mixes with the air around it, m²/s.
const MIXES: f64 = 0.35;

/// From 0 to 1, always the same for the same numbers.
fn random(seed: u64, i: u32, which: u32) -> f64 {
    let mut h = seed ^ (u64::from(i) << 32 | u64::from(which)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((h ^ (h >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// The same however far the scene is from the middle of the world.
fn seed(blown: &Blown) -> u64 {
    let of = |x: f64| (x * 1000.0).round() as i64 as u64;
    of(blown.time).wrapping_mul(0x9e37_79b9).wrapping_add(of(blown.direction.x)).wrapping_mul(0x85eb_ca6b)
        ^ of(blown.smoke.amount)
        ^ of(blown.velocity.y)
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the air has taken something along that came out `age` seconds ago with `velocity`.
fn drift(velocity: DVec3, wind: DVec3, age: f64) -> DVec3 {
    let own = TAKEN * (1.0 - (-age / TAKEN).exp());
    velocity * own + wind * (age - own)
}

/// All puffs of one source, `now`.
fn puffs(blown: &Blown, wind: DVec3, now: f64, eye: Option<Vec3>, origin: &Origin, into: &mut Vec<Puff>) {
    let since = now - blown.time;
    if !(0.0..Smokes::LASTS).contains(&since) {
        return;
    }
    let smoke = &blown.smoke;
    let seed = seed(blown);
    // The side of a cube that holds all of it.
    let whole = smoke.amount.cbrt();
    // No two shots are quite the same.
    let reach = (1.0 + 0.9 * random(seed, 99, 1)) * whole;
    let color = Vec3::from(smoke.color);
    let (side, over) = blown.direction.any_orthonormal_pair();
    // At first one card shows the fire and what it turns into. The round puffs take over from it bit by bit.
    let fiery = smoke.heat > GLOWS;
    if fiery && since < 0.3 {
        // The stored picture begins 8% from its left side.
        let half = whole * (0.9 + 0.65 * since / (since + 0.5));
        // The tongue shoots out far, and what is left of it is round.
        let long = 1.0 + 0.7 * (-since / 0.12).exp();
        let step = f64::from(STEPS[1] - 1.0) * since / (since + 0.5);
        into.push(Puff {
            place: to_render(
                blown.place + blown.direction * (0.84 * half * long) + drift(blown.velocity, wind, since),
                origin,
            ),
            radius: half as f32,
            along: (blown.direction * long).as_vec3(),
            turn: 0.0,
            color,
            thick: (4.0 * (1.0 - smooth(0.08, 0.3, since))) as f32,
            step: STEPS[0] + step as f32,
            last: STEPS[0] + STEPS[1] - 1.0,
            mirror: if random(seed, 99, 0) < 0.5 { -1.0 } else { 1.0 },
            fire: (16_000.0 * smoke.heat) as f32,
            ..default()
        });
    }
    // Far away and later on fewer and larger puffs stand for the same smoke. They go one by one and slowly.
    let middle = blown.place + blown.direction * 0.7 * reach + drift(blown.velocity, wind, since);
    let far = eye.map_or(0.0, |eye| f64::from(to_render(middle, origin).distance(eye)));
    let share = (NEAR / far.max(NEAR)).sqrt() * (0.35 + 0.65 * (-since / 10.0).exp());
    let wanted = if eye.is_some() { (f64::from(PUFFS) * share).max(FEWEST) } else { f64::from(PUFFS) };
    let larger = (f64::from(PUFFS) / wanted).cbrt();
    let appears = if fiery { 0.12 } else { 0.05 };
    for i in 0..PUFFS {
        let own = |which| random(seed, i, which);
        let age = since - smoke.lasts * own(0);
        let there = (wanted - f64::from(i * 17 % PUFFS)).clamp(0.0, 1.0);
        if age <= 0.0 || there == 0.0 {
            continue;
        }
        // Most of it piles up at the front, because the front is slowed down first. The rest is the tail behind it.
        let part = ((f64::from(i) + own(7)) / f64::from(PUFFS)).powf(0.62);
        let far = reach * (0.06 + 0.94 * part) * (1.0 + 0.45 * age / (age + 2.0));
        let passed = smoke.speed * age / far;
        let gone = passed / (1.0 + passed);
        // A jet widens by about a quarter of its way, and rolls up into a ball at its end.
        let end = smooth(0.45, 0.8, part) * (1.0 - 0.5 * smooth(0.9, 1.0, part));
        let (angle, out) = (own(1) * f64::from(TAU), own(2).sqrt());
        let wide = 0.5 * smoke.width + (0.1 * far + 0.25 * whole * end) * gone;
        let aside = (side * angle.cos() + over * angle.sin()) * out * wide;
        let full = whole * 0.15 * (1.0 + 0.9 * own(3)) * (0.55 + 0.45 * smooth(0.0, 0.5, part));
        let slowed = 0.3 * smoke.width + full * gone;
        let radius = (slowed * slowed + 0.8 * MIXES * age).sqrt();
        let (up, around) = (own(4) * 2.0 - 1.0, own(5) * f64::from(TAU));
        let level = (1.0 - up * up).sqrt();
        let wander =
            DVec3::new(level * around.cos(), 0.6 * up, level * around.sin()) * 1.2 * (2.0 * MIXES * age).sqrt();
        let rises = smoke.heat * (0.25 + 0.35 * own(6)) * 14.0 * (1.0 - (-age / 14.0).exp());
        // Wind is weaker near the sea.
        let height = (blown.place.y + rises).clamp(0.5, 20.0);
        let wind = wind * (0.72 + 0.12 * (height / 10.0).ln() + 0.18 * own(7));
        let mut place = blown.place + blown.direction * far * gone + aside + wander + DVec3::Y * rises;
        place += drift(blown.velocity, wind, age);
        let kind = (own(8) * f64::from(KINDS[0])).floor() as f32 * KINDS[1];
        let step = f64::from(KINDS[1] - 1.0) * (0.25 * own(9) + 0.75 * age / (age + 4.0));
        // The same smoke, spread over more air.
        let thick = (0.5 + 0.5 * smooth(0.1, 0.6, part))
            // Some are thin from the start, so that not every edge is a wall.
            * (0.25 + 1.5 * own(13) * own(13))
            * (full / radius).powi(2)
            * smooth(0.0, appears, age)
            * (-age / 45.0).exp()
            * (1.0 - smooth(0.6 * Smokes::LASTS, 0.98 * Smokes::LASTS, since));
        into.push(Puff {
            place: to_render(place, origin),
            // The recordings leave room around the puff.
            radius: (radius * larger * 1.5) as f32,
            along: Vec3::ZERO,
            turn: (own(11) * f64::from(TAU) + (own(12) - 0.5) * 0.8 * age.sqrt()) as f32,
            color,
            thick: (thick * larger * there) as f32,
            step: kind + step as f32,
            last: kind + KINDS[1] - 1.0,
            mirror: if own(10) < 0.5 { -1.0 } else { 1.0 },
            fire: 0.0,
            ..default()
        });
    }
}

/// An eye that is wide open for the night narrows at once when something flashes. So a picture never gets more light from
/// fire than it can show, whatever it was set for, and by day fire looks the way it is.
#[derive(Clone, Copy)]
struct Squint {
    /// What cd/m² are multiplied by for the picture.
    exposure: f32,
    eye: Vec3,
}

impl Squint {
    /// Of light on white cloth as far from the flash as the eye is, where 3 is as white as the picture gets.
    const ONE: f32 = 8.0;
    /// Of all flashes together.
    const ALL: f32 = 12.0;
    /// Of fire itself. It may glow well beyond white.
    const FIRE: f32 = 30.0;

    /// The share that is left where there is `much` and `most` is the limit.
    fn left(much: f32, most: f32) -> f32 {
        (1.0 + (much / most).powi(2)).sqrt().recip()
    }

    /// How much a flash of so many `candelas` lights up what is around the eye.
    fn lights(self, candelas: f32, place: Vec3) -> f32 {
        candelas * self.exposure / (place.distance_squared(self.eye) + 25.0)
    }
}

/// The light of its fire, `now`.
fn flash(blown: &Blown, now: f64, origin: &Origin, squint: Squint) -> Option<Flash> {
    let since = now - blown.time;
    let heat = blown.smoke.heat;
    if heat <= GLOWS || !(0.0..0.6).contains(&since) {
        return None;
    }
    let whole = blown.smoke.amount.cbrt();
    let now = smooth(0.0, 0.015, since) * (-since / 0.09).exp() * (1.0 - smooth(0.3, 0.6, since));
    let place = to_render(blown.place + blown.direction * 0.35 * whole, origin);
    let peak = (3e4 * heat * whole * whole) as f32;
    // The eye narrows for the peak. If it did for each moment, a flash would stay white until it is nearly out.
    let candelas = peak * Squint::left(squint.lights(peak, place), Squint::ONE) * now as f32;
    Some(Flash { place, size: (0.2 * whole) as f32, candelas: Vec3::new(1.0, 0.38, 0.08) * candelas, spare: OUTDOORS })
}

fn wind_over(data: Option<&SceneData>) -> DVec3 {
    data.and_then(|data| data.sea.as_ref()?.wind.as_ref()).map_or(DVec3::ZERO, |wind| {
        let (sin, cos) = wind.heading_deg.to_radians().sin_cos();
        DVec3::new(sin, 0.0, -cos) * wind.wind_speed_10m
    })
}

/// What the scenario's events blew out.
fn gather(trails: Res<Trails>, mut smokes: ResMut<Smokes>) {
    if trails.is_changed() {
        let old = smokes.0.get("the scenario").map_or(0, Vec::len);
        if old > 0 || !trails.4.is_empty() {
            smokes.0.insert("the scenario".into(), trails.4.iter().copied().collect());
        }
    }
}

fn spread(
    (smokes, work): (Res<Smokes>, Res<SmokeWork>),
    (frame, eye, origin): (Res<CurrentFrame>, Res<Eye>, Res<Origin>),
    data: Option<Res<SceneData>>,
    (lamps, homes): (Query<(&PointLight, &GlobalTransform)>, Option<Res<indoors::Homes>>),
    cameras: Query<&Exposure, With<SceneCamera>>,
    mut all: ResMut<Puffs>,
) {
    if smokes.0.values().all(Vec::is_empty) || work.none {
        if !all.puffs.is_empty() || !all.flashes.is_empty() {
            *all = default();
        }
        return;
    }
    let (now, wind) = (frame.0.time, wind_over(data.as_deref()));
    let eye = to_render(eye.position, &origin);
    let squint = Squint { exposure: cameras.iter().next().map_or(0.0, Exposure::exposure), eye };
    let rooms = indoors::rooms(homes.as_deref(), &frame.0);
    let room = |place: Vec3| rooms.iter().find_map(|room| room(origin.0 + place.as_dvec3()));
    let Puffs { puffs: all, walls, clouds, shades, flashes } = &mut *all;
    *walls = indoors::Walls::around(homes.as_deref(), &frame.0, &origin, eye);
    all.clear();
    clouds.clear();
    shades.clear();
    flashes.clear();
    let mut own = Vec::new();
    for blown in smokes.0.values().flatten() {
        puffs(blown, wind, now, (!work.every_puff).then_some(eye), &origin, &mut own);
        own.retain(|puff| puff.thick > 1e-3);
        if !own.is_empty() {
            // Where that is now: the smoke may be far away, and the thing too.
            let from = frame.0.object(blown.from.0).map(|from| from.value.point_to_world(blown.from.1));
            let from = from.and_then(|from| rooms.iter().find_map(|room| room(from)));
            let here = from.filter(|(home, _)| walls.as_ref().is_some_and(|walls| walls.home == *home));
            let from = here.map_or(NOWHERE, |(_, room)| f32::from(room));
            let first = shades.len() as u32;
            for (i, puff) in (first..).zip(&mut own) {
                (puff.cloud, puff.shade, puff.room) = (clouds.len() as u32, i, from);
                shades.push(Shade { place: puff.place, radius: puff.radius, thick: puff.thick, ..default() });
            }
            clouds.push(Shade { first, count: own.len() as u32, ..as_one(&shades[first as usize..]) });
            all.append(&mut own);
        }
        flashes.extend(flash(blown, now, &origin, squint));
    }
    let lights: f32 = flashes.iter().map(|flash| squint.lights(flash.candelas.x, flash.place)).sum();
    flashes.iter_mut().for_each(|flash| flash.candelas *= Squint::left(lights, Squint::ALL));
    all.iter_mut().for_each(|puff| puff.fire *= Squint::left(puff.fire * squint.exposure, Squint::FIRE));
    // Whatever burns lights smoke too. Everything else already has the light of these.
    flashes.extend(lamps.iter().map(|(lamp, at)| Flash {
        place: at.translation(),
        size: lamp.radius.max(0.05),
        candelas: Vec3::from(lamp.color.to_linear().to_f32_array_no_alpha()) * lamp.intensity
            / (4.0 * std::f32::consts::PI),
        spare: ONLY_SMOKE,
    }));
    for flash in flashes.iter_mut().filter(|flash| flash.spare == OUTDOORS) {
        flash.spare = room(flash.place).map_or(OUTDOORS, |(_, number)| FIRST_ROOM + f32::from(number));
    }
    all.sort_by(|a, b| b.place.distance_squared(eye).total_cmp(&a.place.distance_squared(eye)));
    let shows = |flash: &Flash| flash.candelas.x / (flash.place.distance_squared(eye) + 100.0);
    flashes.sort_by(|a, b| shows(b).total_cmp(&shows(a)));
    flashes.truncate(flashes::MOST);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use eng_sim::{Name, Smoke};

    fn blown(time: f64, x: f64, heat: f64) -> Blown {
        let smoke = Smoke { amount: 60.0, speed: 90.0, width: 0.3, heat, lasts: 0.05, color: [0.9; 3] };
        Blown {
            time,
            place: DVec3::new(x, 2.0, 0.0),
            direction: DVec3::X,
            velocity: DVec3::ZERO,
            from: (Name::made("gun"), DVec3::ZERO),
            smoke,
        }
    }

    fn world(all: Vec<Blown>) -> World {
        let mut world = World::new();
        world.insert_resource(Smokes([("test".into(), all)].into_iter().collect()));
        world.init_resource::<SmokeWork>();
        world.init_resource::<CurrentFrame>();
        world.init_resource::<Eye>();
        world.init_resource::<Origin>();
        world.init_resource::<Puffs>();
        world
    }

    fn at(world: &mut World, time: f64) -> Puffs {
        world.resource_mut::<CurrentFrame>().0.time = time;
        world.run_system_once(spread).unwrap();
        world.resource::<Puffs>().clone()
    }

    #[test]
    fn smoke_stays_in_the_room_it_came_out_in() {
        let mut world = world(vec![blown(1.0, 0.0, 1.0), blown(1.0, 5.0, 1.0)]);
        let object = |name: &str, x: f64| eng_sim::Named {
            name: name.into(),
            value: eng_core::Pose { position: DVec3::X * x, ..default() },
        };
        // The second one's source is the third thing by now.
        world.resource_mut::<Smokes>().0.get_mut("test").unwrap()[1].from = (Name::made("other"), DVec3::ZERO);
        let frame = &mut world.resource_mut::<CurrentFrame>().0;
        frame.objects = vec![object("gun", 0.0), object("new", 0.0), object("other", 5.0)];
        frame.names = ["gun", "new", "other"].map(Name::made).into();
        world.insert_resource(indoors::Homes::one_room("gun", Vec3::new(4.0, -1.0, -1.0), Vec3::new(6.0, 1.0, 1.0)));
        let all = at(&mut world, 9.0);
        assert!(all.walls.is_some());
        for puff in &all.puffs {
            let from_first = puff.cloud == 0;
            assert_eq!(puff.room, if from_first { NOWHERE } else { 1.0 }, "wherever the wind took it");
        }
    }

    #[test]
    fn a_moment_looks_the_same_after_a_jump() {
        let all = vec![blown(1.0, 0.0, 1.0), blown(1.4, 5.0, 1.0)];
        let mut played = world(all.clone());
        for step in 0..200 {
            at(&mut played, f64::from(step) * 0.05);
        }
        at(&mut played, 60.0);
        for time in [1.1, 2.0, 9.0] {
            let (before, after) = (at(&mut played, time), at(&mut world(all.clone()), time));
            assert!(!before.puffs.is_empty() && before.puffs == after.puffs && before.flashes == after.flashes);
        }
    }

    #[test]
    fn smoke_comes_and_goes() {
        let mut world = world(vec![blown(1.0, 0.0, 1.0)]);
        assert!(at(&mut world, 0.9).puffs.is_empty());
        let (early, late) = (at(&mut world, 4.0).puffs, at(&mut world, 60.0).puffs);
        let most = |puffs: &[Puff]| puffs.iter().map(|puff| puff.thick).fold(0.0, f32::max);
        assert!(most(&late) > 0.0 && most(&late) < 0.1 * most(&early), "{} {}", most(&early), most(&late));
        assert!(at(&mut world, 1.0 + Smokes::LASTS).puffs.is_empty());
        world.resource_mut::<SmokeWork>().none = true;
        assert!(at(&mut world, 4.0).puffs.is_empty());
    }

    #[test]
    fn only_fire_flashes_and_the_strongest_count() {
        assert!(at(&mut world(vec![blown(1.0, 0.0, 0.0)]), 1.03).flashes.is_empty());
        let mut many = world((0..40).map(|i| blown(1.0, f64::from(i) * 30.0, 1.0)).collect());
        let flashes = at(&mut many, 1.03).flashes;
        assert_eq!(flashes.len(), flashes::MOST);
        assert!(flashes.iter().all(|flash| flash.place.x < 30.0 * 16.0), "the near ones");
        assert!(at(&mut many, 2.0).flashes.is_empty());
    }

    #[test]
    fn a_broadside_never_blinds() {
        let lights = |ev100: f32, guns: i32, time: f64| {
            let mut world = world((0..guns).map(|i| blown(1.0, f64::from(i) * 3.0, 1.0)).collect());
            world.spawn((SceneCamera, Exposure { ev100 }));
            let (all, exposure) = (at(&mut world, time), Exposure { ev100 }.exposure());
            let squint = Squint { exposure, eye: Vec3::ZERO };
            assert!(all.puffs.iter().all(|puff| puff.fire * exposure <= Squint::FIRE));
            all.flashes.iter().map(|flash| squint.lights(flash.candelas.x, flash.place)).sum::<f32>()
        };
        let (night, day) = (-1.4, 13.5);
        assert!(lights(night, 1, 1.02) > 1.0, "still bright");
        assert!(lights(night, 16, 1.02) <= Squint::ALL);
        assert!(lights(night, 1, 1.3) < 0.1 * lights(night, 1, 1.02), "as short by night as by day");
        let (one, two) = (lights(day, 1, 1.02), lights(day + 1.0, 1, 1.02));
        assert!((one / two - 2.0).abs() < 0.1, "by day nothing is held back");
    }

    #[test]
    fn a_cloud_keeps_off_as_much_light_as_its_puffs() {
        let part = |x: f32, radius, thick| Shade { place: Vec3::new(x, 0.0, 0.0), radius, thick, ..default() };
        let one = part(3.0, 2.0, 0.7);
        assert!((as_one(&[one]).thick - 0.7).abs() < 1e-5 && (as_one(&[one]).radius - 2.0).abs() < 1e-5);
        let two = as_one(&[part(-4.0, 1.0, 1.0), part(4.0, 1.0, 1.0)]);
        assert!(two.place.length() < 1e-5 && two.radius > 4.0 && two.radius < 8.0, "{two:?}");
        assert!((two.thick * two.radius * two.radius - 2.0).abs() < 1e-4, "as much in all");
    }

    #[test]
    fn every_puff_knows_its_shade() {
        let mut world = world(vec![blown(1.0, 0.0, 1.0), blown(1.2, 50.0, 1.0)]);
        let all = at(&mut world, 3.0);
        assert_eq!((all.clouds.len(), all.shades.len()), (2, all.puffs.len()));
        for puff in &all.puffs {
            let cloud = all.clouds[puff.cloud as usize];
            assert!((cloud.first..cloud.first + cloud.count).contains(&puff.shade));
            assert_eq!(all.shades[puff.shade as usize].place, puff.place);
        }
    }

    #[test]
    fn wind_takes_it_along() {
        let (wind, long) = (DVec3::new(0.0, 0.0, 5.0), 40.0);
        let moved = drift(DVec3::ZERO, wind, long);
        assert!(moved.z > 190.0 && moved.z < 200.0, "{moved}");
        // It leaves a moving source behind.
        assert!(drift(wind, DVec3::ZERO, long).z < 5.0);
    }
}
