//! Lights that shine every way take turns to draw their shadows. Each has to draw the scene six times, and what stands
//! around a lamp looks the same from it for a while: in a house for good, and in anything that moves, as the lamp goes along.
//! What has turned meanwhile, as a ship does, is turned back where the shadow is read, in `shadows.wesl`. While nothing
//! around it stirs, a lamp gives up its turn.

use crate::{
    changed::AreaChanged,
    models::pick_levels,
    scene::{Origin, to_render},
};
use bevy::{
    camera::{primitives::Aabb, visibility::CubemapVisibleEntities},
    math::{Affine3A, Vec3A},
    mesh::skinning::SkinnedMesh,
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
pub(super) struct Carried {
    pub turn: Quat,
    /// The room it is in, if any.
    pub room: Option<u16>,
}

/// Counts up whenever something in this light has moved, as seen from whatever carries it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(super) struct Stirred(u32);

/// A shadow is at least this many pictures old before it is drawn again.
const LEAST: usize = 3;
/// It is drawn again after this many turns even if nothing seems to have moved: cloth only moves on the graphics card.
const SELDOM: u32 = 8;
/// Metres that count as having moved. The edges of these shadows are softer than that.
const MOVED: f32 = 0.01;
/// The same with [`KeepShadowsLonger`]: a lamp that swings on a short rope stays within it for longer.
const MOVED_FAR: f32 = 0.04;
/// Radians for each step of a turn as the shader reads it, and how many steps there are to each side.
const STEP: f32 = 0.0005;
const STEPS: f32 = 127.0;

/// `POINT_LIGHT_FLAGS_SHADOWS_ENABLED_BIT` and `…AFFECTS_LIGHTMAPPED_MESH_DIFFUSE_BIT` in Bevy's shaders.
const SHADOWS_ENABLED: u32 = 1 | 1 << 3;

/// Shadows of lamps stay until something has moved by [`MOVED_FAR`].
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KeepShadowsLonger(pub bool);

pub(super) fn add(app: &mut App) {
    app.init_resource::<KeepShadowsLonger>().add_message::<AreaChanged>();
    app.add_systems(PostUpdate, stir.after(pick_levels));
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

/// Where everything in the light of a lamp was when it last stirred, as seen from what carries the lamp. `None` for people,
/// who always move.
type Around = HashMap<Entity, Option<Affine3A>>;

fn stir(
    mut lamps: Query<(Entity, &Carried, &GlobalTransform, &PointLight, &CubemapVisibleEntities, &mut Stirred)>,
    bodies: Query<(&GlobalTransform, Option<&Aabb>, Has<SkinnedMesh>)>,
    (mut areas, origin, longer): (MessageReader<AreaChanged>, Option<Res<Origin>>, Res<KeepShadowsLonger>),
    mut before: Local<HashMap<Entity, Around>>,
) {
    let origin = Origin(origin.map_or(eng_core::DVec3::ZERO, |origin| origin.0));
    let areas: Vec<_> =
        areas.read().map(|area| (to_render(area.low, &origin), to_render(area.high, &origin))).collect();
    let enough = if longer.0 { MOVED_FAR } else { MOVED };
    before.retain(|lamp, _| lamps.contains(*lamp));
    for (lamp, carried, place, light, sides, mut stirred) in &mut lamps {
        let back = Affine3A::from_rotation_translation(carried.turn, place.translation()).inverse();
        let known = before.entry(lamp).or_default();
        let mut count = 0;
        let at = place.translation();
        let reached = |(low, high): &(Vec3, Vec3)| at.distance(at.clamp(*low, *high)) < light.range;
        let mut same = !areas.iter().any(reached);
        let mut now = Around::default();
        for mesh in sides.iter().flat_map(|side| &side.entities) {
            let Ok((body, bounds, person)) = bodies.get(*mesh) else { continue };
            let at = (!person).then(|| back * body.affine());
            if now.insert(*mesh, at).is_some() {
                continue;
            }
            count += 1;
            same &= match (known.get(mesh), at) {
                (Some(Some(was)), Some(at)) => moved(was, &at, bounds) < enough,
                _ => false,
            };
        }
        if !same || count != known.len() {
            *known = now;
            stirred.0 = stirred.0.wrapping_add(1);
        }
    }
}

/// How far any part of a thing can have moved at most.
fn moved(was: &Affine3A, now: &Affine3A, bounds: Option<&Aabb>) -> f32 {
    let (center, half) = bounds.map_or((Vec3A::ZERO, Vec3A::ONE), |bounds| (bounds.center, bounds.half_extents));
    let turned = now.matrix3 - was.matrix3;
    let across = turned.x_axis.abs() * half.x + turned.y_axis.abs() * half.y + turned.z_axis.abs() * half.z;
    (now.transform_point3a(center) - was.transform_point3a(center)).length() + across.length()
}

#[derive(Resource, Default)]
struct Turning(HashMap<Entity, (Carried, u32)>);

fn extract(lights: Extract<Query<(Entity, &Carried, &Stirred)>>, mut turning: ResMut<Turning>) {
    turning.0.clear();
    turning.0.extend(lights.iter().map(|(light, carried, stirred)| (light, (*carried, stirred.0))));
}

/// A light, how all around it is turned, and what [`Stirred`] says.
type Shown = (Entity, Quat, u32);

/// What the kept shadows show.
#[derive(Resource, Default)]
struct Kept {
    /// By their place in the picture of all shadows. The last number counts the turns given up since.
    lights: BTreeMap<usize, (Shown, u32)>,
    pictures: usize,
}

impl Kept {
    /// Which of these are drawn now. `lights` are all there are, by their places.
    fn next(&mut self, lights: &BTreeMap<usize, Shown>) -> Vec<usize> {
        self.pictures = self.pictures.wrapping_add(1);
        // With one more or less there is another picture, and nothing in it.
        let all = !lights.iter().map(|(place, light)| (place, light.0)).eq(self.lights.iter().map(|(p, l)| (p, l.0.0)));
        let every = lights.len().max(LEAST);
        let mut due = Vec::new();
        for (i, (place, light)) in lights.iter().enumerate() {
            let its_turn = self.pictures % every == i;
            let now = all
                || self.lights.get_mut(place).is_none_or(|((_, turn, stirred), waited)| {
                    *waited += its_turn as u32;
                    turned(*turn, light.1).is_none() || its_turn && (*stirred != light.2 || *waited >= SELDOM)
                });
            if now {
                due.push(*place);
            }
        }
        self.lights.retain(|place, _| lights.contains_key(place));
        for place in &due {
            self.lights.insert(*place, (lights[place], 0));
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
            // What isn't a lamp of ours may stir all the time.
            let unknown = (Carried::default(), kept.pictures as u32);
            let (carried, stirred) = turning.0.get(&light_itself).copied().unwrap_or(unknown);
            lights.insert(place, (light_itself, carried.turn, stirred));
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
    for (place, (_, now, _)) in &lights {
        let back = turned(kept.lights[place].0.1, *now).unwrap_or(0.0);
        // Only spot lights use `spot_light_tan_angle`: after three of four numbers each, and three more.
        let at = place * size_of::<GpuClusteredLight>() + 60;
        queue.write_buffer(buffer.buffer, at as u64, &back.to_le_bytes());
    }
    // A lamp without shadows would shine through every wall. So it says it had some, and which room it is in, for the shader
    // to tell who gets its light: less than zero, as no way back is.
    for (light, (carried, _)) in &turning.0 {
        let Some(place) = meta.entity_to_index.get(light).filter(|place| !lights.contains_key(place)) else { continue };
        let at = place * size_of::<GpuClusteredLight>() + 48;
        queue.write_buffer(buffer.buffer, at as u64, &SHADOWS_ENABLED.to_le_bytes());
        let room = -1.0 - carried.room.map_or(0.0, |room| 1.0 + f32::from(room));
        queue.write_buffer(buffer.buffer, at as u64 + 12, &room.to_le_bytes());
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
    use crate::changed::area_changed;
    use eng_core::DVec3;

    fn lamps(count: u32, turn: Quat, stirred: u32) -> BTreeMap<usize, Shown> {
        (0..count).map(|i| (i as usize, (Entity::from_raw_u32(i + 1).unwrap(), turn, stirred))).collect()
    }

    #[test]
    fn each_shadow_is_drawn_at_first_and_then_in_turn() {
        let mut kept = Kept::default();
        let mut stirred = 0;
        let mut next = |count, turn| {
            stirred += 1;
            kept.next(&lamps(count, turn, stirred))
        };
        assert_eq!(next(4, Quat::IDENTITY), [0, 1, 2, 3]);
        let mut seen: Vec<usize> = (0..4).flat_map(|_| next(4, Quat::from_rotation_z(0.01))).collect();
        seen.sort();
        assert_eq!(seen, [0, 1, 2, 3], "one in each picture");
        assert_eq!(next(5, Quat::from_rotation_z(0.01)).len(), 5, "all are elsewhere once there is one more");
        assert_eq!(next(5, Quat::from_rotation_z(0.2)).len(), 5, "too far to turn back");
        assert_eq!((0..LEAST).map(|_| next(1, Quat::IDENTITY).len()).sum::<usize>(), 2, "first, and one turn");
    }

    #[test]
    fn a_lamp_gives_up_its_turn_while_nothing_stirs() {
        let mut kept = Kept::default();
        let mut drawn = |pictures: usize, turn: Quat, stirred| {
            (0..pictures).map(|_| kept.next(&lamps(1, turn, stirred)).len()).sum::<usize>()
        };
        assert_eq!(drawn(1, Quat::IDENTITY, 0), 1);
        assert_eq!(
            drawn(LEAST * SELDOM as usize - 2, Quat::from_rotation_z(0.01), 0),
            0,
            "turning along is not moving"
        );
        assert_eq!(drawn(LEAST, Quat::from_rotation_z(0.01), 0), 1, "once in a while, to be sure");
        assert_eq!(drawn(LEAST, Quat::from_rotation_z(0.01), 1), 1, "something moved");
        assert_eq!(drawn(LEAST, Quat::from_rotation_z(0.2), 1), 1, "too far to turn back");
    }

    #[test]
    fn a_change_beside_a_lamp_draws_its_shadow_again() {
        let mut app = App::new();
        app.init_resource::<KeepShadowsLonger>().add_message::<AreaChanged>();
        app.insert_resource(Origin(DVec3::X * 1000.0)).add_systems(Update, stir);
        let light = PointLight { range: 5.0, ..default() };
        let wall = app.world_mut().spawn(GlobalTransform::from_xyz(2.0, 0.0, 0.0)).id();
        let mut sides = CubemapVisibleEntities::default();
        sides.get_mut(0).entities.push(wall);
        let place = GlobalTransform::default();
        let lamp = app.world_mut().spawn((light, place, Carried::default(), Stirred::default(), sides)).id();
        let mut after = |what: fn(&mut Commands), wall_at: f32| {
            app.world_mut().entity_mut(wall).insert(GlobalTransform::from_xyz(wall_at, 0.0, 0.0));
            what(&mut app.world_mut().commands());
            app.update();
            app.world().get::<Stirred>(lamp).unwrap().0
        };
        let first = after(|_| {}, 2.0);
        assert_eq!(after(|_| {}, 2.0), first, "nothing moved");
        // The light reaches five metres, and Bevy's middle is a kilometre away from the world's.
        let far =
            |commands: &mut Commands| area_changed(commands, DVec3::new(1006.0, -1.0, -1.0), DVec3::splat(1009.0));
        assert_eq!(after(far, 2.0), first, "its light doesn't get there");
        let near = |commands: &mut Commands| {
            area_changed(commands, DVec3::new(1004.0, 1.0, 1.0), DVec3::new(1002.0, -1.0, -1.0))
        };
        assert_eq!(after(near, 2.0), first + 1, "a hole in the wall");
        assert_eq!(after(|_| {}, 2.0), first + 1, "it is told once");
        assert_eq!(after(|_| {}, 2.02), first + 2, "it moved");
        app.insert_resource(KeepShadowsLonger(true));
        let mut moved = |wall_at: f32| {
            app.world_mut().entity_mut(wall).insert(GlobalTransform::from_xyz(wall_at, 0.0, 0.0));
            app.update();
            app.world().get::<Stirred>(lamp).unwrap().0
        };
        assert_eq!(moved(2.05), first + 2, "not far enough");
        assert_eq!(moved(2.07), first + 3, "small steps add up");
    }

    #[test]
    fn a_long_thing_moves_at_its_ends() {
        let long = Aabb { center: Vec3A::ZERO, half_extents: Vec3A::new(5.0, 0.1, 0.1) };
        let turned = Affine3A::from_rotation_z(0.004);
        assert!(moved(&Affine3A::IDENTITY, &turned, Some(&long)) > 0.019);
        assert!(moved(&Affine3A::IDENTITY, &turned, None) < MOVED);
        assert!(moved(&Affine3A::IDENTITY, &Affine3A::from_translation(Vec3::X * 0.02), None) > MOVED);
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
