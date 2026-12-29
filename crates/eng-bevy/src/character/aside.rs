//! Puts the joints of people whom nobody sees aside.
//!
//! A man has about sixty joints. They stand still while he is hidden, but Bevy goes through all joints there are several
//! times in every picture, to find out which ones move. With thousands of men below deck that alone takes milliseconds.

use super::{Gaze, moves};
use crate::{
    models::{Model, SceneStatus},
    scene::{Crowd, SceneCamera, SceneSet, Thing, far, place_things},
};
use bevy::{
    ecs::entity_disabling::Disabled,
    mesh::{
        VertexAttributeValues as Values,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    platform::collections::HashMap,
    prelude::*,
};

/// On a man whose joints are put aside.
#[derive(Component)]
struct Aside;

/// On a man who stands still far away, see [`Crowd::FarStandStill`]: the meshes that he has without it.
#[derive(Component)]
pub(crate) struct Still(Vec<(Entity, Mesh3d, SkinnedMesh)>);

/// How many are put aside in one picture. All who come into sight are back at once.
const MOST: usize = 32;

pub(super) fn plugin(app: &mut App) {
    let trial = |crowd: Option<Res<Crowd>>, still: Query<(), With<Still>>| {
        crowd.is_some_and(|crowd| *crowd == Crowd::FarStandStill) || !still.is_empty()
    };
    app.add_systems(Update, stand.run_if(trial).after(place_things).before(put).in_set(SceneSet::Draw));
    app.add_systems(Update, put.after(place_things).before(moves::choose).in_set(SceneSet::Draw));
}

/// His meshes have their own rules, see [`crate::models`].
#[allow(clippy::type_complexity)]
fn put(
    mut commands: Commands,
    (crowd, status): (Option<Res<Crowd>>, Option<Res<SceneStatus>>),
    men: Query<(Entity, &ChildOf, Has<Aside>), (With<Gaze>, Without<Still>)>,
    placed: Query<Ref<Visibility>, With<Thing>>,
    below: Query<&Children, Allow<Disabled>>,
    meshes: Query<(), (With<Mesh3d>, Allow<Disabled>)>,
) {
    let crowd = crowd.map(|crowd| *crowd).unwrap_or_default();
    let wanted = !matches!(crowd, Crowd::JointsInTheWay | Crowd::HiddenUpToDate | Crowd::AllUpToDate)
        && status.is_some_and(|status| *status == SceneStatus::Ready);
    let mut left = MOST;
    for (man, above, aside) in &men {
        // One picture later, or what hangs on him would never hear that he is hidden.
        let hidden =
            wanted && placed.get(above.parent()).is_ok_and(|v| *v == Visibility::Hidden && (aside || !v.is_changed()));
        if hidden == aside || hidden && left == 0 {
            continue;
        }
        let joints = below.iter_descendants(man).filter(|part| !meshes.contains(*part));
        if hidden {
            left -= 1;
            joints.for_each(|joint| _ = commands.entity(joint).insert(Disabled));
            commands.entity(man).insert(Aside);
        } else {
            joints.for_each(|joint| _ = commands.entity(joint).remove::<Disabled>());
            commands.entity(man).remove::<Aside>();
        }
    }
}

/// Gives far men who are seen one mesh in one pose for each part of their coarsest level, the same for all who share a
/// model, and puts their joints aside.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn stand(
    mut commands: Commands,
    crowd: Res<Crowd>,
    eye: Query<&Transform, With<SceneCamera>>,
    men: Query<(Entity, &ChildOf, &Model, Has<Aside>, Option<&Still>), With<Gaze>>,
    placed: Query<(&Transform, &Visibility), With<Thing>>,
    below: Query<&Children, Allow<Disabled>>,
    all: Query<(), (With<Mesh3d>, Allow<Disabled>)>,
    (skins, places): (Query<(&Mesh3d, &SkinnedMesh)>, Query<&GlobalTransform>),
    (mut meshes, poses): (ResMut<Assets<Mesh>>, Res<Assets<SkinnedMeshInverseBindposes>>),
    mut posed: Local<HashMap<AssetId<Mesh>, Handle<Mesh>>>,
) {
    let Ok(eye) = eye.single() else { return };
    for (man, above, model, aside, still) in &men {
        let Ok((place, shown)) = placed.get(above.parent()) else { continue };
        let wanted =
            *crowd == Crowd::FarStandStill && *shown != Visibility::Hidden && far(eye.translation, place.translation);
        // What leads to a mesh stays, or he would no longer move with the deck.
        let holds = |part: Entity| all.contains(part) || below.iter_descendants(part).any(|part| all.contains(part));
        let joints = || below.iter_descendants(man).filter(|part| !holds(*part));
        match still {
            Some(Still(own)) if !wanted => {
                for (mesh, shape, skin) in own {
                    commands.entity(*mesh).insert((shape.clone(), skin.clone()));
                }
                joints().for_each(|joint| _ = commands.entity(joint).remove::<Disabled>());
                commands.entity(man).remove::<Still>();
            }
            // One who was aside is in place a picture later, and so is a level that wasn't drawn.
            None if wanted && !aside => {
                let own = model.coarsest().map(|mesh| {
                    let (shape, skin) = skins.get(mesh).ok()?;
                    if !posed.contains_key(&shape.id()) {
                        let from = places.get(mesh).ok()?.affine().inverse();
                        let bones = skin.joints.iter().zip(poses.get(&skin.inverse_bindposes)?.iter());
                        let bones = bones
                            .map(|(joint, pose)| Some(Mat4::from(from * places.get(*joint).ok()?.affine()) * *pose));
                        let shape_now = pose(meshes.get(shape)?, &bones.collect::<Option<Vec<_>>>()?)?;
                        posed.insert(shape.id(), meshes.add(shape_now));
                    }
                    Some((mesh, shape.clone(), skin.clone()))
                });
                let Some(own) = own.collect::<Option<Vec<_>>>().filter(|own| !own.is_empty()) else { continue };
                for (mesh, shape, _) in &own {
                    commands.entity(*mesh).insert(Mesh3d(posed[&shape.id()].clone())).remove::<SkinnedMesh>();
                }
                joints().for_each(|joint| _ = commands.entity(joint).insert(Disabled));
                commands.entity(man).insert(Still(own));
            }
            _ => {}
        }
    }
}

/// The mesh as these bones hold it, without any.
fn pose(mesh: &Mesh, bones: &[Mat4]) -> Option<Mesh> {
    let mut posed = mesh.clone();
    let Values::Uint16x4(joints) = posed.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? else { return None };
    let Values::Float32x4(weights) = posed.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? else { return None };
    posed.set_skinned_mesh_bounds(None);
    let by = |(joints, weights): (&[u16; 4], &[f32; 4])| {
        joints.iter().zip(weights).fold(Mat4::ZERO, |sum, (&joint, &weight)| sum + bones[joint as usize] * weight)
    };
    let by: Vec<Mat4> = joints.iter().zip(&weights).map(by).collect();
    let Values::Float32x3(points) = posed.attribute_mut(Mesh::ATTRIBUTE_POSITION)? else { return None };
    points.iter_mut().zip(&by).for_each(|(at, by)| *at = by.transform_point3((*at).into()).into());
    let Values::Float32x3(normals) = posed.attribute_mut(Mesh::ATTRIBUTE_NORMAL)? else { return None };
    normals.iter_mut().zip(&by).for_each(|(way, by)| *way = by.transform_vector3((*way).into()).normalize().into());
    if let Some(Values::Float32x4(tangents)) = posed.attribute_mut(Mesh::ATTRIBUTE_TANGENT) {
        for ([x, y, z, _], by) in tangents.iter_mut().zip(&by) {
            [*x, *y, *z] = by.transform_vector3(Vec3::new(*x, *y, *z)).normalize().into();
        }
    }
    Some(posed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_joints_of_hidden_men_are_aside_and_they_are_back_at_once() {
        let mut world = World::new();
        world.insert_resource(SceneStatus::Ready);
        let place = world.spawn((Thing::Character("man".into()), Visibility::Hidden)).id();
        let man = world.spawn((Gaze::Idle(0), ChildOf(place))).id();
        let hip = world.spawn((Transform::default(), ChildOf(man))).id();
        let knee = world.spawn((Transform::default(), ChildOf(hip))).id();
        let mesh = world.spawn((Mesh3d::default(), ChildOf(man))).id();
        let mut schedule = Schedule::default();
        schedule.add_systems(put);
        let mut aside = |shown: Option<Visibility>, crowd: Crowd| {
            world.insert_resource(crowd);
            if let Some(shown) = shown {
                world.entity_mut(place).insert(shown);
            }
            schedule.run(&mut world);
            world.clear_trackers();
            [man, hip, knee, mesh].map(|part| world.get::<Disabled>(part).is_some())
        };
        let (none, joints) = ([false; 4], [false, true, true, false]);
        assert_eq!(aside(None, Crowd::OnlySeen), none, "just hidden");
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(Some(Visibility::Inherited), Crowd::OnlySeen), none);
        assert_eq!(aside(Some(Visibility::Hidden), Crowd::OnlySeen), none, "just hidden again");
        assert_eq!(aside(None, Crowd::OnlySeen), joints);
        assert_eq!(aside(None, Crowd::JointsInTheWay), none);
    }

    /// Only the far one, and only during the trial. His mesh stays in sight as it was in his last pose, and all is back
    /// as before when the trial ends or he comes near.
    #[test]
    fn far_men_stand_still_during_the_trial() {
        let mut world = World::new();
        world.insert_resource(SceneStatus::Ready);
        world.init_resource::<Assets<Mesh>>();
        let bones = SkinnedMeshInverseBindposes::from(vec![Mat4::from_translation(Vec3::NEG_Y)]);
        world.insert_resource(Assets::<SkinnedMeshInverseBindposes>::default());
        let poses = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(bones);
        let shape = Mesh::from(Cuboid::default());
        let corners = shape.count_vertices();
        let shape = shape
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, Values::Uint16x4(vec![[0; 4]; corners]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0]; corners]);
        let shape = Mesh3d(world.resource_mut::<Assets<Mesh>>().add(shape));
        world.spawn((SceneCamera, Transform::default()));
        let [near, distant] = [5.0, 40.0].map(|away| {
            let at = Transform::from_xyz(away, 0.0, 0.0);
            let place = world.spawn((Thing::Character("man".into()), Visibility::Inherited, at)).id();
            let man = world.spawn((Gaze::Idle(0), ChildOf(place))).id();
            // Bent by three metres to the front.
            let joint = GlobalTransform::from_xyz(away, 1.0, -3.0);
            let hip = world.spawn((joint, Transform::default(), ChildOf(man))).id();
            // Between him and his mesh.
            let node = world.spawn((Transform::default(), ChildOf(man))).id();
            let skin = SkinnedMesh { inverse_bindposes: poses.clone(), joints: vec![hip] };
            let mesh = world.spawn((shape.clone(), skin, GlobalTransform::from(at), ChildOf(node))).id();
            world.entity_mut(man).insert(Model::of_mesh(mesh));
            (place, [hip, node, mesh])
        });
        let mut schedule = Schedule::default();
        schedule.add_systems((stand, put).chain());
        let mut look = |world: &mut World, crowd: Crowd| {
            world.insert_resource(crowd);
            schedule.run(world);
            world.clear_trackers();
            [near.1, distant.1].map(|parts| {
                let skinned = world.get::<SkinnedMesh>(parts[2]).is_some();
                assert_eq!(skinned, *world.get::<Mesh3d>(parts[2]).unwrap() == shape);
                (parts.map(|part| world.get::<Disabled>(part).is_some()), skinned)
            })
        };
        let (moves, stands) = (([false; 3], true), ([true, false, false], false));
        assert_eq!(look(&mut world, Crowd::OnlySeen), [moves; 2]);
        assert_eq!(look(&mut world, Crowd::FarStandStill), [moves, stands]);
        let meshes = world.resource::<Assets<Mesh>>();
        let posed = meshes.get(world.get::<Mesh3d>(distant.1[2]).unwrap()).unwrap();
        let bounds = bevy::camera::primitives::MeshAabb::get_aabb(posed).unwrap();
        assert!(Vec3::from(bounds.center).abs_diff_eq(Vec3::new(0.0, 0.0, -3.0), 1e-5), "his last pose: {bounds:?}");
        assert_eq!(look(&mut world, Crowd::OnlySeen), [moves; 2]);
        assert_eq!(look(&mut world, Crowd::FarStandStill), [moves, stands]);
        world.get_mut::<Transform>(distant.0).unwrap().translation.x = 5.0;
        assert_eq!(look(&mut world, Crowd::FarStandStill), [moves; 2]);
    }
}
