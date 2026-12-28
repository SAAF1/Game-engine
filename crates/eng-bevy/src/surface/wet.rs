//! "This place is wet": what splashed over a deck or a quay leaves it dark and shining until it dries.

use super::{Wetness, how_wet};
use crate::{
    cinema::{LitFromAbove, MOST_NEAR, Rain, Rainy, Roofs, rings},
    scene::{CurrentFrame, Eye, Origin, to_render},
};
use bevy::{asset::RenderAssetUsages, math::Affine3A, prelude::*, render::storage::ShaderBuffer};

/// Write one wherever water lands on something. Places near each other become one, so writing many costs nothing.
#[derive(Message, Clone, Copy, Debug)]
pub struct MakeWet {
    /// What is wet: the place moves along with it. An object of the scene, or any part of one.
    pub on: Entity,
    /// Where it is now, as Bevy has it.
    pub at: Vec3,
    /// Metres. The edge is ragged, and dry inside of it.
    pub radius: f32,
    /// 0 to 1. 0.3 is damp, 1 leaves puddles. Adds to what is there, but many small ones never leave puddles.
    pub amount: f32,
}

/// Places that are remembered at a time.
const MOST: usize = 32;
/// Seconds until the wettest place is dry.
const DRIES_IN: f64 = 240.0;

/// Wet through, without puddles. Many small splashes add up to this. The same as in `surface.wesl`.
const SOAKED: f32 = 0.7;

/// Seconds in which hard rain wets a dry deck.
const SOAKS_IN: f64 = 15.0;

/// How wet everything is now, from the scene's own wetness and from rain. What rain leaves dries slowly.
#[derive(Resource, Default)]
pub(crate) struct HowWet {
    now: f32,
    /// What rain alone has done.
    rained: f32,
    target: f32,
    time: f64,
    sails: Sails,
}

/// Rain darkens a sail from its head down, and it dries in the same order. Both are 0 at the head and 1 when the last patch
/// at the foot has followed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sails {
    wet: f32,
    dry: f32,
}

/// Seconds in which steady rain soaks a sail, and in which it dries.
const SAILS_SOAK_IN: f64 = 90.0;

impl Sails {
    /// Where they are after such weather has lasted. A drizzle never gets through to the foot.
    fn lasting(wet: f32) -> Self {
        Self { wet, dry: 0.0 }
    }

    fn moved(self, target: f32, passed: f64) -> Self {
        let [soaks, dries] = [SAILS_SOAK_IN, DRIES_IN].map(|time| (passed / time) as f32);
        if target > 0.0 {
            // Rain that is only easing off leaves them as wet as they are.
            return Self { wet: self.wet.max(target.min(self.wet + soaks)), dry: (self.dry - 4.0 * soaks).max(0.0) };
        }
        let dry = self.dry + dries;
        if dry < 1.0 { Self { wet: self.wet, dry } } else { Self::default() }
    }
}

/// After a longer jump in time, nobody knows when the rain stopped.
const JUMP: f64 = 5.0;

impl HowWet {
    pub(crate) fn get(&self) -> f32 {
        self.now
    }

    /// What rain has left on everything that it can drip from. Goes on when the rain is over.
    pub(crate) fn dripping(&self) -> f32 {
        self.rained
    }

    /// As a minute of hard rain leaves it.
    #[cfg(test)]
    pub(crate) fn after_rain() -> Self {
        let mut wet = Self::default();
        wet.follow(Wetness(0.0), Some(Rain(1.0)), 60.0);
        wet.follow(Wetness(0.0), None, 61.0);
        wet
    }

    fn follow(&mut self, wetness: Wetness, rain: Option<Rain>, time: f64) {
        let target = how_wet(Wetness(0.0), rain);
        let passed = time - self.time;
        // While time stands still, only someone who tries things out changes the rain.
        let other = passed == 0.0 && target != self.target;
        if other || !(0.0..JUMP).contains(&passed) {
            self.rained = target;
            self.sails = Sails::lasting(target);
        } else {
            let [soaks, dries] = [SOAKS_IN, DRIES_IN].map(|time| (passed / time) as f32);
            self.rained = target.clamp(self.rained - dries, self.rained + soaks);
            self.sails = self.sails.moved(target, passed);
        }
        (self.target, self.time) = (target, time);
        self.now = self.rained.max(how_wet(wetness, None));
    }
}

pub(super) fn soak(
    mut wet: ResMut<HowWet>,
    wetness: Res<Wetness>,
    rain: Option<Res<Rain>>,
    frame: Option<Res<CurrentFrame>>,
) {
    wet.follow(*wetness, rain.as_deref().copied(), frame.map_or(0.0, |frame| frame.0.time));
}

struct Place {
    on: Entity,
    /// Metres from the middle of what it is on, along its own axes.
    at: Vec3,
    radius: f32,
    amount: f32,
}

#[derive(Resource)]
pub(crate) struct WetPlaces {
    all: Vec<Place>,
    pub(super) buffer: Handle<ShaderBuffer>,
    time: Option<f64>,
    sent: Option<Sent>,
}

/// What every surface reads: how hard it rains, the time, how many places there are and how wet it is everywhere. Then how
/// far down sails are wet and dry again, and how many roofs keep light from above off. Then two for each place: where it is
/// with its radius, and how wet. Last the four columns of [`Roofs::boxes`] for each roof.
type Sent = [Vec4; ROOFS + 4 * MOST_NEAR];
/// Before the places.
const FIRST: usize = 2;
/// Before the roofs. The same as in `surface.wesl`.
const ROOFS: usize = FIRST + 2 * MOST;

fn buffer(sent: Sent) -> ShaderBuffer {
    ShaderBuffer::new(sent.to_vec(), RenderAssetUsages::RENDER_WORLD)
}

impl FromWorld for WetPlaces {
    fn from_world(world: &mut World) -> Self {
        let first = buffer([Vec4::ZERO; ROOFS + 4 * MOST_NEAR]);
        let buffer = world.get_resource_mut::<Assets<ShaderBuffer>>().map(|mut all| all.add(first));
        Self { all: Vec::new(), buffer: buffer.unwrap_or_default(), time: None, sent: None }
    }
}

impl WetPlaces {
    /// 0 without any.
    pub(crate) fn wettest(&self) -> f32 {
        self.all.iter().map(|place| place.amount).fold(0.0, f32::max)
    }

    fn dry(&mut self, time: f64) {
        let passed = time - self.time.replace(time).unwrap_or(time);
        if passed < 0.0 {
            // Someone went back to an earlier moment.
            self.all.clear();
        }
        for place in &mut self.all {
            place.amount -= (passed / DRIES_IN) as f32;
        }
        self.all.retain(|place| place.amount > 0.02);
    }

    fn add(&mut self, new: Place) {
        let near = |old: &&mut Place| old.on == new.on && old.at.distance(new.at) < 0.6 * old.radius.max(new.radius);
        if let Some(old) = self.all.iter_mut().find(near) {
            // A small splash doesn't soak all of a large place. The middle moves to where most of the water is.
            let amount = new.amount * (new.radius / old.radius).powi(2).min(1.0);
            let share = amount / (old.amount + amount);
            old.at = old.at.lerp(new.at, share);
            old.radius = old.radius.max(new.radius);
            let most = old.amount.max(amount).max(SOAKED);
            old.amount = (1.0 - (1.0 - old.amount) * (1.0 - amount)).min(most);
            return;
        }
        if self.all.len() == MOST {
            let driest = (0..MOST).min_by(|a, b| self.all[*a].amount.total_cmp(&self.all[*b].amount));
            self.all.swap_remove(driest.unwrap_or(0));
        }
        self.all.push(new);
    }
}

type Overhead<'w> =
    (Option<Res<'w, LitFromAbove>>, Option<Res<'w, Roofs>>, Option<Res<'w, Eye>>, Option<Res<'w, Origin>>);

pub(super) fn remember(
    mut news: MessageReader<MakeWet>,
    things: Query<&GlobalTransform>,
    mut places: ResMut<WetPlaces>,
    frame: Option<Res<CurrentFrame>>,
    (rain, rainy, everywhere): (Option<Res<Rain>>, Query<&Rainy>, Res<HowWet>),
    (above, roofs, eye, origin): Overhead,
    mut buffers: Option<ResMut<Assets<ShaderBuffer>>>,
) {
    let time = frame.map_or(0.0, |frame| frame.0.time);
    places.dry(time);
    for new in news.read() {
        let Ok(on) = things.get(new.on) else { continue };
        let good = new.at.is_finite() && new.radius > 0.0 && new.amount > 0.0;
        if good && everywhere.now < 1.0 {
            let at = unscaled(on).inverse().transform_point3(new.at);
            places.add(Place { on: new.on, at, radius: new.radius.min(20.0), amount: new.amount.min(1.0) });
        }
    }
    places.all.retain(|place| things.contains(place.on));
    let rain = rings(rain.as_deref(), &rainy);
    // Only drops need the time. Without them nothing has to be sent.
    let since = if rain > 0.0 { (time % 3600.0) as f32 } else { 0.0 };
    let mut now = [Vec4::ZERO; ROOFS + 4 * MOST_NEAR];
    now[0] = Vec4::new(rain, since, places.all.len() as f32, everywhere.now);
    let sails = everywhere.sails;
    // The scene's own wetness is no weather: it was always there.
    let set = if sails.wet == 0.0 { everywhere.now } else { sails.wet };
    now[1] = Vec4::new(set, sails.dry, 0.0, 0.0);
    for (slots, place) in now[FIRST..ROOFS].chunks_exact_mut(2).zip(&places.all) {
        let Ok(on) = things.get(place.on) else { continue };
        slots[0] = unscaled(on).transform_point3(place.at).extend(place.radius);
        slots[1].x = place.amount;
    }
    if let (true, Some(roofs), Some(eye), Some(origin)) =
        (above.is_some_and(|above| above.by_roofs()), roofs, eye, origin)
    {
        let boxes = roofs.boxes(to_render(eye.position, &origin));
        now[1].z = boxes.iter().filter(|into| into.w_axis.w > 0.0).count() as f32;
        for (columns, into) in now[ROOFS..].chunks_exact_mut(4).zip(boxes) {
            columns.copy_from_slice(&[into.x_axis, into.y_axis, into.z_axis, into.w_axis]);
        }
    }
    if places.sent != Some(now) {
        if let Some(mut old) = buffers.as_mut().and_then(|all| all.get_mut(&places.buffer)) {
            *old = buffer(now);
        }
        places.sent = Some(now);
    }
}

fn unscaled(thing: &GlobalTransform) -> Affine3A {
    Affine3A::from_rotation_translation(thing.rotation(), thing.translation())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (App, Entity) {
        let mut app = App::new();
        app.add_message::<MakeWet>().init_resource::<Wetness>().init_resource::<HowWet>().init_resource::<WetPlaces>();
        app.insert_resource(CurrentFrame::default()).add_systems(Update, (soak, remember).chain());
        let ship = app.world_mut().spawn(GlobalTransform::from_xyz(5.0, 0.0, 0.0)).id();
        (app, ship)
    }

    fn wet(on: Entity, x: f32) -> MakeWet {
        MakeWet { on, at: Vec3::new(x, 1.0, 0.0), radius: 2.0, amount: 0.5 }
    }

    fn sent(app: &mut App, time: f64) -> Sent {
        app.world_mut().resource_mut::<CurrentFrame>().0.time = time;
        app.update();
        app.world().resource::<WetPlaces>().sent.unwrap()
    }

    #[test]
    fn a_wet_place_moves_with_its_ship_and_dries() {
        let (mut app, ship) = world();
        app.world_mut().write_message(wet(ship, 6.0));
        assert_eq!(
            sent(&mut app, 10.0)[..3],
            [Vec4::new(0.0, 0.0, 1.0, 0.0), Vec4::ZERO, Vec4::new(6.0, 1.0, 0.0, 2.0)]
        );
        // She turns to the left and moves on.
        let turned = Transform::from_xyz(50.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(90f32.to_radians()));
        app.world_mut().entity_mut(ship).insert(GlobalTransform::from(turned));
        let later = sent(&mut app, 34.0);
        assert!(later[2].distance(Vec4::new(50.0, 1.0, -1.0, 2.0)) < 1e-4, "{}", later[2]);
        assert!((later[3].x - 0.4).abs() < 1e-4, "{}", later[3]);
        assert_eq!(sent(&mut app, 400.0)[0].z, 0.0);
    }

    #[test]
    fn places_near_each_other_become_one_and_the_driest_make_room() {
        let (mut app, ship) = world();
        for i in 0..100 {
            app.world_mut().write_message(wet(ship, 0.01 * i as f32));
        }
        let one = sent(&mut app, 0.0);
        assert!(one[0].z == 1.0 && one[3].x == SOAKED, "{} {}", one[0], one[3]);
        for i in 1..100 {
            app.world_mut().write_message(wet(ship, 10.0 * i as f32));
        }
        let many = sent(&mut app, 0.0);
        assert!(many[0].z == MOST as f32 && many[3..].iter().step_by(2).any(|wet| wet.x == SOAKED));
        // Whoever goes back in time finds a dry deck, and a lost ship takes her places along.
        assert_eq!(sent(&mut app, -1.0)[0].z, 0.0);
        app.world_mut().write_message(wet(ship, 0.0));
        sent(&mut app, 0.0);
        app.world_mut().despawn(ship);
        assert_eq!(sent(&mut app, 0.0)[0].z, 0.0);
    }

    #[test]
    fn a_small_splash_leaves_a_large_place_as_it_was() {
        let (mut app, ship) = world();
        app.world_mut().write_message(MakeWet { radius: 5.0, amount: 0.3, ..wet(ship, 0.0) });
        app.world_mut().write_message(MakeWet { radius: 0.2, amount: 1.0, ..wet(ship, 2.0) });
        let both = sent(&mut app, 0.0);
        assert!(both[0].z == 1.0 && both[2].x < 0.02 && both[3].x < 0.31, "{} {}", both[2], both[3]);
    }

    #[test]
    fn only_much_water_at_once_leaves_puddles() {
        let (mut app, ship) = world();
        for _ in 0..20 {
            app.world_mut().write_message(wet(ship, 0.0));
        }
        app.world_mut().write_message(MakeWet { amount: 0.9, ..wet(ship, 20.0) });
        app.world_mut().write_message(wet(ship, 20.0));
        let sent = sent(&mut app, 0.0);
        assert_eq!([sent[3].x, sent[5].x], [SOAKED, 0.9]);
    }

    #[test]
    fn what_rain_leaves_dries_slowly() {
        let mut wet = HowWet::default();
        let mut after = |wetness: f32, rain: f32, time: f64| {
            wet.follow(Wetness(wetness), Some(Rain(rain)), time);
            wet.get()
        };
        assert_eq!(after(0.0, 1.0, 100.0), 1.0);
        assert!((after(0.0, 0.0, 102.4) - 0.99).abs() < 1e-4);
        // Time stands still, then runs on.
        assert!((after(0.0, 0.0, 102.4) - 0.99).abs() < 1e-4);
        assert!((after(0.0, 0.0, 104.8) - 0.98).abs() < 1e-4);
        assert_eq!(after(0.4, 0.0, 50.0), 0.4, "someone went to an earlier moment");
        assert_eq!([after(0.0, 1.0, 50.0), after(0.0, 0.0, 50.0)], [1.0, 0.0], "someone tries out the rain");
    }

    #[test]
    fn sails_get_wet_and_dry_from_the_head_down() {
        let mut wet = HowWet::default();
        let mut after = |rain: f32, time: f64| {
            wet.follow(Wetness(0.0), Some(Rain(rain)), time);
            wet.sails
        };
        assert_eq!(after(0.0, 100.0), Sails::default());
        let soon = after(1.0, 104.5);
        assert!((soon.wet - 0.05).abs() < 1e-4 && soon.dry == 0.0, "{soon:?}");
        assert_eq!(after(1.0, 500.0), Sails { wet: 1.0, dry: 0.0 }, "it had been raining at a later moment");
        let later = after(0.0, 502.4);
        assert!(later.wet == 1.0 && (later.dry - 0.01).abs() < 1e-4, "{later:?}");
        assert_eq!(after(0.3, 504.8), Sails { wet: 1.0, dry: 0.0 }, "a new shower");
    }

    #[test]
    fn nonsense_wets_nothing() {
        let (mut app, ship) = world();
        app.world_mut().write_message(MakeWet { at: Vec3::NAN, ..wet(ship, 0.0) });
        app.world_mut().write_message(MakeWet { radius: 0.0, ..wet(ship, 0.0) });
        app.world_mut().write_message(MakeWet { amount: -1.0, ..wet(ship, 0.0) });
        assert_eq!(sent(&mut app, 0.0)[0].z, 0.0);
    }
}
