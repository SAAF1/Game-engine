//! Lights that shine every way take turns to draw their shadows. Each has to draw the scene six times, and what stands
//! around a lamp looks the same from it for a while: in a house for good, and in anything that moves, as the lamp goes along.
//! What has turned meanwhile, as a ship does, is turned back where the shadow is read, in `shadows.wesl`.

use bevy::{
    pbr::{GlobalClusterableObjectMeta, GpuClusteredLight, LightEntity, Shadow, SkipGpuPreprocess},
    platform::collections::HashMap,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        render_phase::{BinnedRenderPhase, ViewBinnedRenderPhases},
        render_resource::BindingResource,
        renderer::RenderQueue,
        view::{ExtractedView, RetainedViewEntity},
    },
};
use std::collections::BTreeMap;

/// How whatever carries a light, and all that it shines on, is turned. A light without it hangs in something that never turns.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Carried(pub Quat);

/// A shadow is at least this many pictures old before it is drawn again.
const LEAST: usize = 3;
/// Radians for each step of a turn as the shader reads it, and how many steps there are to each side.
const STEP: f32 = 0.0005;
const STEPS: f32 = 127.0;

pub(super) fn add(app: &mut App) {
    // There is none without graphics, as in tests.
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Turning>()
        .init_resource::<Kept>()
        .init_resource::<Waiting>()
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Render,
            (
                take_turns.after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render),
                put_back.in_set(RenderSystems::Cleanup),
            ),
        );
}

#[derive(Resource, Default)]
struct Turning(HashMap<Entity, Quat>);

fn extract(lights: Extract<Query<(Entity, &Carried)>>, mut turning: ResMut<Turning>) {
    turning.0.clear();
    turning.0.extend(lights.iter().map(|(light, carried)| (light, carried.0)));
}

/// What the kept shadows show.
#[derive(Resource, Default)]
struct Kept {
    /// By their place in the picture of all shadows: the light, and how all was turned.
    lights: BTreeMap<usize, (Entity, Quat)>,
    pictures: usize,
}

impl Kept {
    /// Which of these are drawn now. `lights` are all there are, by their places, and how each is turned.
    fn next(&mut self, lights: &BTreeMap<usize, (Entity, Quat)>) -> Vec<usize> {
        self.pictures = self.pictures.wrapping_add(1);
        let of = |lights: &BTreeMap<usize, (Entity, Quat)>| -> Vec<_> {
            lights.iter().map(|(place, light)| (*place, light.0)).collect()
        };
        // With one more or less there is another picture, and nothing in it.
        let all = of(lights) != of(&self.lights);
        let every = lights.len().max(LEAST);
        let due: Vec<usize> = (0..)
            .zip(lights)
            .filter(|(i, (place, (_, turn)))| {
                all || self.pictures % every == *i || turned(self.lights[*place].1, *turn).is_none()
            })
            .map(|(_, (place, _))| *place)
            .collect();
        self.lights.retain(|place, _| lights.contains_key(place));
        for place in &due {
            self.lights.insert(*place, lights[place]);
        }
        due
    }
}

/// The way back from `now` to `then` as a number that the shader takes apart, or nothing if it is too far.
fn turned(then: Quat, now: Quat) -> Option<f32> {
    let steps = ((then * now.inverse()).to_scaled_axis() / STEP).round();
    // All whole numbers up to 2^24 fit into 32 bits, and none of these is 0, as it is for a light nobody turns.
    (steps.abs().max_element() <= STEPS).then(|| (steps + STEPS + 1.0).dot(Vec3::new(1.0, 256.0, 65536.0)))
}

/// The phases of the lights whose turn it isn't. Bevy clears a shadow before drawing it, unless it finds no phase.
#[derive(Resource, Default)]
struct Waiting(Vec<(Entity, RetainedViewEntity, BinnedRenderPhase<Shadow>)>);

fn take_turns(
    mut commands: Commands,
    views: Query<(Entity, &ExtractedView, &LightEntity)>,
    (turning, queue, meta): (Res<Turning>, Res<RenderQueue>, Res<GlobalClusterableObjectMeta>),
    mut kept: ResMut<Kept>,
    mut waiting: ResMut<Waiting>,
    mut phases: ResMut<ViewBinnedRenderPhases<Shadow>>,
) {
    let place = |light: &LightEntity| match light {
        LightEntity::Point { light_entity, .. } => meta.entity_to_index.get(light_entity).copied(),
        _ => None,
    };
    let mut lights = BTreeMap::new();
    for (_, view, light) in &views {
        let light_itself = *view.retained_view_entity.main_entity;
        if let Some(place) = place(light) {
            lights.insert(place, (light_itself, turning.0.get(&light_itself).copied().unwrap_or_default()));
        }
    }
    let due = kept.next(&lights);
    for (entity, view, light) in &views {
        if place(light).is_some_and(|place| !due.contains(&place))
            && let Some(phase) = phases.remove(&view.retained_view_entity)
        {
            commands.entity(entity).insert(SkipGpuPreprocess);
            waiting.0.push((entity, view.retained_view_entity, phase));
        }
    }
    let Some(BindingResource::Buffer(buffer)) = meta.gpu_clustered_lights.binding() else { return };
    for (place, (_, now)) in &lights {
        let back = turned(kept.lights[place].1, *now).unwrap_or(0.0);
        // Only spot lights use `spot_light_tan_angle`: after three of four numbers each, and three more.
        let at = place * size_of::<GpuClusteredLight>() + 60;
        queue.write_buffer(buffer.buffer, at as u64, &back.to_le_bytes());
    }
}

fn put_back(mut commands: Commands, mut waiting: ResMut<Waiting>, mut phases: ResMut<ViewBinnedRenderPhases<Shadow>>) {
    for (entity, view, phase) in waiting.0.drain(..) {
        phases.insert(view, phase);
        if let Ok(mut entity) = commands.get_entity(entity) {
            entity.remove::<SkipGpuPreprocess>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamps(count: u32, turn: Quat) -> BTreeMap<usize, (Entity, Quat)> {
        (0..count).map(|i| (i as usize, (Entity::from_raw_u32(i + 1).unwrap(), turn))).collect()
    }

    #[test]
    fn each_shadow_is_drawn_at_first_and_then_in_turn() {
        let mut kept = Kept::default();
        let mut next = |count, turn| kept.next(&lamps(count, turn));
        assert_eq!(next(4, Quat::IDENTITY), [0, 1, 2, 3]);
        let mut seen: Vec<usize> = (0..4).flat_map(|_| next(4, Quat::from_rotation_z(0.01))).collect();
        seen.sort();
        assert_eq!(seen, [0, 1, 2, 3], "one in each picture");
        assert_eq!(next(5, Quat::from_rotation_z(0.01)).len(), 5, "all are elsewhere once there is one more");
        assert_eq!(next(5, Quat::from_rotation_z(0.2)).len(), 5, "too far to turn back");
        assert_eq!((0..LEAST).map(|_| next(1, Quat::IDENTITY).len()).sum::<usize>(), 2, "first, and one turn");
    }

    #[test]
    fn a_shadow_is_found_where_it_was_drawn() {
        let (then, now) = (Quat::from_rotation_z(0.31), Quat::from_rotation_x(0.02) * Quat::from_rotation_z(0.35));
        let number = turned(then, now).unwrap();
        // As in `shadows.wesl`.
        let digits = Vec3::new(number % 256.0, (number / 256.0).floor() % 256.0, (number / 65536.0).floor());
        let back = (digits - (STEPS + 1.0)) * STEP;
        let place = Vec3::new(1.0, 2.0, -2.0);
        let seen = now * place;
        let found = seen + back.cross(seen + 0.5 * back.cross(seen));
        assert!(found.distance(then * place) < 0.002, "{found} instead of {}", then * place);
        assert_eq!(turned(then, then), Some((STEPS + 1.0) * (1.0 + 256.0 + 65536.0)));
        assert_eq!(turned(then, then * Quat::from_rotation_y(0.1)), None);
    }
}
