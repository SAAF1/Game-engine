//! The lamps of a scene: a light, and the glass one sees glow. A scene without any, or in a light in which none burns, has
//! nothing of them.

mod direct;
mod turns;

use crate::{
    cinema::Daylight,
    indoors::{Homes, rooms},
    look::{Look, Quality, Without},
    scene::{CurrentFrame, Origin, SceneCamera, SceneData, SceneSet, place_things, to_render},
};
use bevy::{camera::Exposure, light::NotShadowCaster, prelude::*};
use eng_core::{DQuat, DVec3, Pose};
use eng_sim::{Follow, Frame, Lamp, Light};
use std::f32::consts::PI;
use turns::{Carried, Stirred};

pub(crate) struct LampPlugin;

impl Plugin for LampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreUpdate, light_lamps.run_if(resource_exists::<SceneData>)).add_systems(
            Update,
            (hang_lamps.after(place_things), glow_as_seen, only_what_shows)
                .in_set(SceneSet::Draw)
                .run_if(resource_exists::<SceneData>),
        );
        direct::add(app);
        turns::add(app);
    }
}

/// Which of the scenario's lamps this belongs to, and which part of it this is.
#[derive(Component, Clone, Copy)]
enum Part {
    /// The light, with the glass and iron around it.
    Lantern(usize),
    /// What it hangs on.
    Arm(usize),
}

/// The part that glows, and how brightly, in cd/m².
#[derive(Component)]
struct Glass(LinearRgba, f32);

/// A lens shows a flame as white with a halo, however bright it really is. More than this, times what is white in the picture,
/// would only make the halo cover everything around it.
const MOST_GLOW: f32 = 24.0;

/// How bright a lamp has to make a white wall one metre away, times what is white in the picture, before its light is worked
/// out at all. By day that costs a lot, with its shadows, and nobody sees it.
const FAINTEST: f32 = 0.005;

fn light_lamps(
    mut commands: Commands,
    (data, daylight): (Res<SceneData>, Option<Res<Daylight>>),
    (look, without): (Option<Res<Look>>, Option<Res<Without>>),
    mut lit_for: Local<Option<Light>>,
    old: Query<Entity, With<Part>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(look) = look else { return };
    // In a day that goes by they are lit in the evening.
    let light = daylight.map_or(look.light, |now| now.light);
    let same = lit_for.replace(light) == Some(light);
    if data.scenario.lamps.is_empty() || same && !look.is_changed() && !without.as_ref().is_some_and(|w| w.is_changed())
    {
        return;
    }
    old.iter().for_each(|entity| commands.entity(entity).despawn());
    if without.as_ref().is_some_and(|w| w.lamps) {
        return;
    }
    let shadows = look.quality != Quality::Low && !without.is_some_and(|w| w.shadows);
    for (i, lamp) in data.scenario.lamps.iter().enumerate().filter(|(_, lamp)| lamp.burns.contains(&light)) {
        let iron =
            StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.05), perceptual_roughness: 0.6, ..default() };
        let iron = MeshMaterial3d(materials.add(iron));
        let glass = StandardMaterial { base_color: Color::BLACK, ..default() };
        let size = lamp.size;
        let plate = Mesh3d(meshes.add(Cylinder::new(0.62 * size, 0.12 * size)));
        let hood = Mesh3d(meshes.add(Cone::new(0.62 * size, 0.5 * size)));
        let bar = Mesh3d(meshes.add(Cylinder::new(0.035 * size, 1.4 * size)));
        let (glow, nits) = shine(lamp);
        if let Some(hangs) = lamp.hangs {
            let length = (hook(lamp, hangs.rope) - hangs.arm).length() as f32;
            let arm = Mesh3d(meshes.add(Cylinder::new(0.09 * size, length)));
            commands.spawn((Part::Arm(i), arm, iron.clone(), Transform::default(), NotShadowCaster));
        }
        commands
            .spawn((
                Part::Lantern(i),
                (Carried::default(), Stirred::default()),
                PointLight {
                    color: glow.into(),
                    intensity: lamp.lumens,
                    range: lamp.reach,
                    radius: 0.5 * size,
                    shadow_maps_enabled: shadows && lamp.shadows,
                    ..default()
                },
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|lantern| {
                let seen = || (NotShadowCaster, Visibility::Visible);
                // None of it may stand in the way of the light, which starts in its middle. All of it is there while the light
                // is too faint to show.
                lantern.spawn((
                    Glass(glow, nits),
                    Mesh3d(meshes.add(Capsule3d::new(0.42 * size, 0.5 * size))),
                    MeshMaterial3d(materials.add(glass)),
                    seen(),
                ));
                lantern.spawn((plate, iron.clone(), Transform::from_xyz(0.0, -0.74 * size, 0.0), seen()));
                lantern.spawn((hood, iron.clone(), Transform::from_xyz(0.0, 0.9 * size, 0.0), seen()));
                for corner in 0..4 {
                    let (sin, cos) = (corner as f32 * 0.5 * PI + 0.25 * PI).sin_cos();
                    let at = Transform::from_xyz(0.5 * size * sin, 0.0, 0.5 * size * cos);
                    lantern.spawn((bar.clone(), iron.clone(), at, seen()));
                }
                if let Some(hangs) = lamp.hangs {
                    let rope = Mesh3d(meshes.add(Cylinder::new(0.03 * size, hangs.rope)));
                    let at = Transform::from_xyz(0.0, 0.5 * hangs.rope, 0.0);
                    lantern.spawn((rope, iron.clone(), at, seen()));
                }
            });
    }
}

/// Where a lamp on this much rope hangs, in the space of what carries it.
fn hook(lamp: &Lamp, rope: f32) -> DVec3 {
    lamp.position + DVec3::Y * rope as f64
}

/// What a lamp goes along with.
fn carried(lamp: &Lamp, frame: &Frame) -> Pose {
    let object = |name: &str| frame.objects.iter().find(|o| o.name == name).map(|o| o.value).unwrap_or_default();
    match &lamp.follow {
        Follow::World => Pose::IDENTITY,
        Follow::FollowPosition(name) => Pose { rotation: DQuat::IDENTITY, ..object(name) },
        Follow::FollowPose(name) => object(name),
    }
}

/// Where its flame is.
fn middle(lamp: &Lamp, base: &Pose) -> DVec3 {
    match lamp.hangs {
        None => base.point_to_world(lamp.position),
        // A rope this short swings to and fro in a second or two, far faster than a ship rolls: it hangs straight down.
        Some(hangs) => base.point_to_world(hook(lamp, hangs.rope)) - DVec3::Y * hangs.rope as f64,
    }
}

/// Where the lamps are that burn, their candelas and how far they reach.
pub(crate) fn burning<'a>(
    lamps: &'a [Lamp],
    light: Light,
    frame: &'a Frame,
) -> impl Iterator<Item = (DVec3, Vec3, f32)> + 'a {
    lamps.iter().filter(move |lamp| lamp.burns.contains(&light)).map(|lamp| {
        let candelas = shine(lamp).0.to_vec3() * (lamp.lumens / (4.0 * PI));
        (middle(lamp, &carried(lamp, frame)), candelas, lamp.reach)
    })
}

/// The color, of which the brightest part is 1, and the brightness of the glass.
fn shine(lamp: &Lamp) -> (LinearRgba, f32) {
    let most = lamp.color.into_iter().fold(0.0, f32::max);
    let [r, g, b] = lamp.color.map(|part| part / most);
    // As a ball that shines evenly: candelas over the disc one sees.
    (LinearRgba::rgb(r, g, b), lamp.lumens / (4.0 * PI) / (0.25 * PI * lamp.size * lamp.size))
}

fn hang_lamps(
    data: Res<SceneData>,
    (frame, origin, homes): (Res<CurrentFrame>, Res<Origin>, Option<Res<Homes>>),
    mut lamps: Query<(&Part, &mut Transform, Option<&mut Carried>)>,
) {
    let rooms = rooms(homes.as_deref(), &frame.0);
    for (part, mut transform, carried_by) in &mut lamps {
        let (Part::Lantern(i) | Part::Arm(i)) = *part;
        let Some(lamp) = data.scenario.lamps.get(i) else { continue };
        let base = carried(lamp, &frame.0);
        let (middle, turn) = match (part, lamp.hangs) {
            (Part::Lantern(_), None) => (middle(lamp, &base), base.rotation),
            (Part::Lantern(_), Some(_)) => {
                let upright = DQuat::from_rotation_arc((base.rotation * DVec3::Y).normalize(), DVec3::Y);
                (middle(lamp, &base), upright * base.rotation)
            }
            (Part::Arm(_), hangs) => {
                let Some(hangs) = hangs else { continue };
                let hook = hook(lamp, hangs.rope);
                let along = (hook - hangs.arm).try_normalize().unwrap_or(DVec3::Y);
                let turn = base.rotation * DQuat::from_rotation_arc(DVec3::Y, along);
                (base.point_to_world((hook + hangs.arm) / 2.0), turn)
            }
        };
        transform.translation = to_render(middle, &origin);
        transform.rotation = turn.as_quat();
        if let Some(mut carried_by) = carried_by {
            let room = rooms.iter().find_map(|room| room(middle)).map(|(_, number)| number);
            *carried_by = Carried { turn: base.rotation.as_quat(), room };
        }
    }
}

fn glow_as_seen(
    cameras: Query<&Exposure, With<SceneCamera>>,
    glasses: Query<(&Glass, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(exposure) = cameras.iter().next() else { return };
    for (Glass(color, nits), material) in &glasses {
        let wanted = *color * nits.min(MOST_GLOW / exposure.exposure());
        if materials.get(material).is_some_and(|now| now.emissive != wanted)
            && let Some(mut material) = materials.get_mut(material)
        {
            material.emissive = wanted;
        }
    }
}

fn only_what_shows(
    cameras: Query<&Exposure, With<SceneCamera>>,
    mut lamps: Query<(&PointLight, &mut Visibility), With<Part>>,
) {
    let Some(exposure) = cameras.iter().next() else { return };
    for (lamp, mut visibility) in &mut lamps {
        let wall = lamp.intensity / (4.0 * PI) / PI * exposure.exposure();
        visibility.set_if_neq(if wall > FAINTEST { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use eng_sim::{Hanging, Named, SimApi, fake::FakeSim};
    use std::path::Path;

    #[test]
    fn lamps_burn_only_in_their_light_and_go_with_what_carries_them() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios/fake.scenario.ron");
        let mut data = SceneData::new(&FakeSim::load(&file).unwrap(), &file, true).unwrap();
        let ship = data.scenario.objects[0].name.clone();
        data.scenario.lamps = vec![Lamp {
            follow: Follow::FollowPose(ship.clone()),
            shadows: true,
            ..ron::from_str("(name: \"mast\", position: (0.0, 3.0, 1.0), lumens: 90.0)").unwrap()
        }];
        let mut world = World::new();
        world.insert_resource(data);
        world.init_resource::<Origin>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut frame = CurrentFrame::default();
        let turned = Pose { position: DVec3::X * 5.0, rotation: DQuat::from_rotation_x(std::f64::consts::PI) };
        frame.0.objects.push(Named { name: ship, value: turned });
        world.insert_resource(frame);
        for (light, quality, lit) in [
            (Light::Noon, Quality::Medium, 0),
            (Light::Night, Quality::Medium, 1),
            (Light::Night, Quality::Low, 1),
            (Light::Overcast, Quality::Medium, 0),
        ] {
            world.insert_resource(Look { light, quality });
            world.run_system_once(light_lamps).unwrap();
            world.run_system_once(hang_lamps).unwrap();
            let mut lamps = world.query::<(&PointLight, &Transform)>();
            assert_eq!(lamps.iter(&world).count(), lit, "{light:?}");
            for (lamp, at) in lamps.iter(&world) {
                assert_eq!(lamp.shadow_maps_enabled, quality == Quality::Medium);
                assert!(at.translation.distance(Vec3::new(5.0, -3.0, -1.0)) < 1e-5, "{at:?}");
            }
        }
        // On a rope it stays upright below its hook, which leans with the ship. The arm goes with the ship.
        world.resource_mut::<SceneData>().scenario.lamps[0].hangs =
            Some(Hanging { rope: 1.0, arm: DVec3::new(0.0, 4.0, 0.0) });
        world.insert_resource(Look { light: Light::Night, quality: Quality::Medium });
        world.run_system_once(light_lamps).unwrap();
        world.run_system_once(hang_lamps).unwrap();
        let mut parts = world.query::<(&Part, &Transform)>();
        for (part, at) in parts.iter(&world) {
            let wanted = if matches!(part, Part::Lantern(_)) { [5.0, -5.0, -1.0] } else { [5.0, -4.0, -0.5] };
            assert!(at.translation.distance(wanted.into()) < 1e-5, "{at:?}");
            assert!(!matches!(part, Part::Lantern(_)) || at.up().y > 0.999, "{at:?}");
        }
        assert_eq!(parts.iter(&world).count(), 2);
        world.insert_resource(Look { light: Light::Noon, quality: Quality::Medium });
        world.run_system_once(light_lamps).unwrap();
        // None of its parts may stay behind.
        assert_eq!(world.query::<&Mesh3d>().iter(&world).count(), 0);
    }
}
