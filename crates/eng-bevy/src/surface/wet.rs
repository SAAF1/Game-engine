//! "This place is wet": what splashed over a deck or a quay leaves it dark and shining until it dries.

use super::Wetness;
use crate::{
    cinema::{Rain, Rainy, rings},
    scene::CurrentFrame,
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
    /// 0 to 1. 0.3 is damp, 1 leaves puddles. Adds to what is there.
    pub amount: f32,
}

/// Places that are remembered at a time.
const MOST: usize = 32;
/// Seconds until the wettest place is dry.
const DRIES_IN: f64 = 240.0;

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

/// What every surface reads: how hard it rains, the time and how many places there are. Then two for each place: where it is
/// with its radius, and how wet.
type Sent = [Vec4; 1 + 2 * MOST];

fn buffer(sent: Sent) -> ShaderBuffer {
    ShaderBuffer::new(sent.to_vec(), RenderAssetUsages::RENDER_WORLD)
}

impl FromWorld for WetPlaces {
    fn from_world(world: &mut World) -> Self {
        let first = buffer([Vec4::ZERO; 1 + 2 * MOST]);
        let buffer = world.get_resource_mut::<Assets<ShaderBuffer>>().map(|mut all| all.add(first));
        Self { all: Vec::new(), buffer: buffer.unwrap_or_default(), time: None, sent: None }
    }
}

impl WetPlaces {
    pub(crate) fn any(&self) -> bool {
        !self.all.is_empty()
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
            // The middle moves to where most of the water is.
            let share = new.amount / (old.amount + new.amount);
            old.at = old.at.lerp(new.at, share);
            old.radius = old.radius.max(new.radius);
            old.amount = 1.0 - (1.0 - old.amount) * (1.0 - new.amount);
            return;
        }
        if self.all.len() == MOST {
            let driest = (0..MOST).min_by(|a, b| self.all[*a].amount.total_cmp(&self.all[*b].amount));
            self.all.swap_remove(driest.unwrap_or(0));
        }
        self.all.push(new);
    }
}

pub(super) fn remember(
    mut news: MessageReader<MakeWet>,
    things: Query<&GlobalTransform>,
    mut places: ResMut<WetPlaces>,
    frame: Option<Res<CurrentFrame>>,
    (rain, rainy, wetness): (Option<Res<Rain>>, Query<&Rainy>, Res<Wetness>),
    mut buffers: Option<ResMut<Assets<ShaderBuffer>>>,
) {
    let time = frame.map_or(0.0, |frame| frame.0.time);
    places.dry(time);
    for new in news.read() {
        let Ok(on) = things.get(new.on) else { continue };
        let good = new.at.is_finite() && new.radius > 0.0 && new.amount > 0.0;
        if good && wetness.0 < 1.0 {
            let at = unscaled(on).inverse().transform_point3(new.at);
            places.add(Place { on: new.on, at, radius: new.radius.min(20.0), amount: new.amount.min(1.0) });
        }
    }
    places.all.retain(|place| things.contains(place.on));
    let rain = rings(rain.as_deref(), &rainy);
    // Only drops need the time. Without them nothing has to be sent.
    let since = if rain > 0.0 { (time % 3600.0) as f32 } else { 0.0 };
    let mut now = [Vec4::ZERO; 1 + 2 * MOST];
    now[0] = Vec4::new(rain, since, places.all.len() as f32, 0.0);
    for (slots, place) in now[1..].chunks_exact_mut(2).zip(&places.all) {
        let Ok(on) = things.get(place.on) else { continue };
        slots[0] = unscaled(on).transform_point3(place.at).extend(place.radius);
        slots[1].x = place.amount;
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
        app.add_message::<MakeWet>().init_resource::<Wetness>().init_resource::<WetPlaces>();
        app.insert_resource(CurrentFrame::default()).add_systems(Update, remember);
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
        assert_eq!(sent(&mut app, 10.0)[..2], [Vec4::new(0.0, 0.0, 1.0, 0.0), Vec4::new(6.0, 1.0, 0.0, 2.0)]);
        // She turns to the left and moves on.
        let turned = Transform::from_xyz(50.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(90f32.to_radians()));
        app.world_mut().entity_mut(ship).insert(GlobalTransform::from(turned));
        let later = sent(&mut app, 34.0);
        assert!(later[1].distance(Vec4::new(50.0, 1.0, -1.0, 2.0)) < 1e-4, "{}", later[1]);
        assert!((later[2].x - 0.4).abs() < 1e-4, "{}", later[2]);
        assert_eq!(sent(&mut app, 400.0)[0].z, 0.0);
    }

    #[test]
    fn places_near_each_other_become_one_and_the_driest_make_room() {
        let (mut app, ship) = world();
        for i in 0..100 {
            app.world_mut().write_message(wet(ship, 0.01 * i as f32));
        }
        let one = sent(&mut app, 0.0);
        assert!(one[0].z == 1.0 && one[2].x > 0.99, "{} {}", one[0], one[2]);
        for i in 1..100 {
            app.world_mut().write_message(wet(ship, 10.0 * i as f32));
        }
        let many = sent(&mut app, 0.0);
        assert!(many[0].z == MOST as f32 && many[2..].iter().any(|wet| wet.x > 0.99));
        // Whoever goes back in time finds a dry deck, and a lost ship takes her places along.
        assert_eq!(sent(&mut app, -1.0)[0].z, 0.0);
        app.world_mut().write_message(wet(ship, 0.0));
        sent(&mut app, 0.0);
        app.world_mut().despawn(ship);
        assert_eq!(sent(&mut app, 0.0)[0].z, 0.0);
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
