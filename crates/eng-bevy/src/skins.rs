//! Leaves out the bones that a mesh doesn't hang on.
//!
//! A person's file has one skeleton, and names all of it for every mesh, even for an eye that hangs on one bone. Bevy
//! works out and sends a matrix for each bone of each mesh in every picture. Here each mesh gets its own short list.

use bevy::{
    ecs::entity_disabling::Disabled,
    mesh::{
        VertexAttributeValues,
        skinning::{JointIndex, SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    platform::collections::HashMap,
    prelude::*,
    world_serialization::WorldInstanceReady,
};
use std::sync::Arc;

/// Which bones the graphics card gets for each mesh. The picture is the same.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Bones {
    #[default]
    OnlyUsed,
    /// The whole skeleton for every mesh, as it was until 28 December 2026. To measure the difference.
    All,
}

/// The bones of a mesh in their new order: first those it hangs on, then the rest.
#[derive(Clone, Debug, PartialEq)]
struct Order {
    old: Arc<[u16]>,
    used: usize,
}

#[derive(Resource, Default)]
struct Orders(HashMap<AssetId<Mesh>, (Order, Handle<SkinnedMeshInverseBindposes>)>);

/// What [`choose`] needs to give a mesh all bones back.
#[derive(Component)]
struct Skeleton {
    joints: Arc<[Entity]>,
    order: Order,
}

impl Skeleton {
    fn list(&self, bones: Bones) -> Vec<Entity> {
        let count = if bones == Bones::All { self.order.old.len() } else { self.order.used };
        self.order.old[..count].iter().map(|&old| self.joints[old as usize]).collect()
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Bones>()
        .init_resource::<Orders>()
        .add_observer(|ready: On<WorldInstanceReady>, mut commands: Commands| {
            commands.run_system_cached_with(shorten, ready.entity);
        })
        .add_systems(PreUpdate, renew)
        .add_systems(Update, choose.run_if(resource_changed::<Bones>));
}

/// `None` if the mesh has no such lists or names a bone that isn't there. Then it is left as it is.
fn order(mesh: &Mesh, bones: usize) -> Option<Order> {
    let (Some(VertexAttributeValues::Uint16x4(joints)), Some(VertexAttributeValues::Float32x4(weights))) =
        (mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX), mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT))
    else {
        return None;
    };
    let mut used = vec![false; bones];
    for (&joint, &weight) in joints.as_flattened().iter().zip(weights.as_flattened()) {
        if weight != 0.0 {
            *used.get_mut(joint as usize)? = true;
        }
    }
    let count = used.iter().filter(|used| **used).count();
    let mut old: Vec<u16> = (0..bones as u16).collect();
    // Keeps the order within both halves.
    old.sort_by_key(|&i| !used[i as usize]);
    (count > 0).then(|| Order { old: old.into(), used: count })
}

/// Names the bones by their new places. What Bevy cuts off outside the view has its own list of them.
fn renumber(mesh: &mut Mesh, order: &Order) {
    let mut new = vec![0; order.old.len()];
    order.old.iter().enumerate().for_each(|(i, &old)| new[old as usize] = i as u16);
    let Some(VertexAttributeValues::Float32x4(weights)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else { return };
    let weights = weights.clone();
    if let Some(VertexAttributeValues::Uint16x4(joints)) = mesh.attribute_mut(Mesh::ATTRIBUTE_JOINT_INDEX) {
        for (joint, &weight) in joints.as_flattened_mut().iter_mut().zip(weights.as_flattened()) {
            // One that doesn't count must be a bone of this mesh as well: the card reads it all the same.
            *joint = if weight == 0.0 { 0 } else { new[*joint as usize] };
        }
    }
    if let Some(mut bounds) = mesh.skinned_mesh_bounds().cloned() {
        bounds.aabb_index_to_joint_index.iter_mut().for_each(|joint| *joint = JointIndex(new[joint.0 as usize]));
        mesh.set_skinned_mesh_bounds(Some(bounds));
    }
}

/// Runs once per model, when its entities exist and none has been drawn. Its meshes belong to every copy of it.
fn shorten(
    In(model): In<Entity>,
    children: Query<&Children>,
    mut skins: Query<(&Mesh3d, &mut SkinnedMesh)>,
    bones: Res<Bones>,
    mut orders: ResMut<Orders>,
    (mut meshes, mut poses): (ResMut<Assets<Mesh>>, ResMut<Assets<SkinnedMeshInverseBindposes>>),
    mut commands: Commands,
) {
    // The same list for all meshes of a man.
    let mut last: Option<Arc<[Entity]>> = None;
    for part in children.iter_descendants(model) {
        let Ok((mesh, mut skin)) = skins.get_mut(part) else { continue };
        let id = mesh.id();
        if !orders.0.contains_key(&id) {
            let Some(order) = meshes.get(id).and_then(|mesh| order(mesh, skin.joints.len())) else { continue };
            let Some(old) = poses.get(&skin.inverse_bindposes).filter(|old| old.len() == order.old.len()) else {
                continue;
            };
            let own = order.old.iter().map(|&i| old[i as usize]).collect::<Vec<_>>();
            if let Some(mut mesh) = meshes.get_mut(id) {
                renumber(&mut mesh, &order);
            }
            orders.0.insert(id, (order, poses.add(SkinnedMeshInverseBindposes::from(own))));
        }
        let (order, poses) = &orders.0[&id];
        if order.old.len() != skin.joints.len() {
            warn!("a mesh is used with two skeletons, and will look wrong with one of them");
            continue;
        }
        let joints = last.take().filter(|last| **last == *skin.joints).unwrap_or_else(|| skin.joints.as_slice().into());
        last = Some(joints.clone());
        let skeleton = Skeleton { joints, order: order.clone() };
        *skin = SkinnedMesh { inverse_bindposes: poses.clone(), joints: skeleton.list(*bones) };
        commands.entity(part).insert(skeleton);
    }
}

/// A file that is loaded again brings its old numbers back.
fn renew(mut events: MessageReader<AssetEvent<Mesh>>, mut orders: ResMut<Orders>, mut meshes: ResMut<Assets<Mesh>>) {
    for event in events.read() {
        match event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                let Some((known, _)) = orders.0.get(id) else { continue };
                // Once renumbered, the bones it uses are the first ones, and this has nothing to do.
                let same = |mesh: &Mesh| order(mesh, known.old.len()).is_some_and(|now| now == *known);
                if known.old.iter().enumerate().any(|(i, &old)| i != old as usize)
                    && meshes.get(*id).is_some_and(same)
                    && let Some(mut mesh) = meshes.get_mut(*id)
                {
                    renumber(&mut mesh, known);
                }
            }
            AssetEvent::Removed { id } => {
                orders.0.remove(id);
            }
            _ => {}
        }
    }
}

fn choose(bones: Res<Bones>, mut skins: Query<(&Skeleton, &mut SkinnedMesh), Allow<Disabled>>) {
    for (skeleton, mut skin) in &mut skins {
        let joints = skeleton.list(*bones);
        if skin.joints != joints {
            skin.joints = joints;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};

    /// Hangs on bones 2 and 4 of six, and names bone 5 without weight.
    fn sleeve() -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_INDEX,
                VertexAttributeValues::Uint16x4(vec![[4, 5, 5, 5], [2, 4, 5, 5], [2, 0, 0, 0]]),
            )
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_JOINT_WEIGHT,
                vec![[1., 0., 0., 0.], [0.25, 0.75, 0., 0.], [1., 0., 0., 0.]],
            )
            .with_generated_skinned_mesh_bounds()
            .unwrap()
    }

    /// Where each corner's bones are, with their weights.
    fn hangs_on(mesh: &Mesh, skin: &SkinnedMesh, poses: &[Mat4]) -> Vec<Vec<(Entity, Mat4, f32)>> {
        let Some(VertexAttributeValues::Uint16x4(joints)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) else {
            panic!()
        };
        let Some(VertexAttributeValues::Float32x4(weights)) = mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) else {
            panic!()
        };
        let corner = |(joints, weights): (&[u16; 4], &[f32; 4])| {
            // Read all four, as the card does.
            let all = joints.iter().zip(weights).map(|(&i, &w)| (skin.joints[i as usize], poses[i as usize], w));
            all.filter(|(.., weight)| *weight != 0.0).collect()
        };
        joints.iter().zip(weights).map(corner).collect()
    }

    #[test]
    fn a_mesh_keeps_its_bones_and_leaves_the_others_out() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default())).init_asset::<Mesh>();
        app.init_asset::<SkinnedMeshInverseBindposes>().add_plugins(plugin);
        let bones: Vec<Entity> = (0..6).map(|_| app.world_mut().spawn_empty().id()).collect();
        let poses: Vec<Mat4> = (0..6).map(|i| Mat4::from_translation(Vec3::X * i as f32)).collect();
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(sleeve());
        let bind = app.world_mut().resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(poses.clone());
        let skin = SkinnedMesh { inverse_bindposes: bind, joints: bones.clone() };
        let before = hangs_on(&sleeve(), &skin, &poses);
        // Two men with the same file.
        let parts: Vec<Entity> = (0..2)
            .map(|_| {
                let man = app.world_mut().spawn_empty().id();
                let part = app.world_mut().spawn((Mesh3d(mesh.clone()), skin.clone(), ChildOf(man))).id();
                app.world_mut().run_system_cached_with(shorten, man).unwrap();
                part
            })
            .collect();
        let look = |app: &App, part: Entity| {
            let skin = app.world().get::<SkinnedMesh>(part).unwrap();
            let mesh = app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap();
            let poses = app.world().resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes);
            assert_eq!(hangs_on(mesh, skin, poses.unwrap()), before);
            let bounds = mesh.skinned_mesh_bounds().unwrap();
            let boxed: Vec<_> = bounds.iter().map(|(joint, _)| skin.joints[joint.0 as usize]).collect();
            assert_eq!(boxed, [bones[2], bones[4]]);
            skin.joints.len()
        };
        app.update();
        assert_eq!([look(&app, parts[0]), look(&app, parts[1])], [2, 2]);
        // Switched off, also for one who rests.
        app.world_mut().entity_mut(parts[1]).insert(Disabled);
        *app.world_mut().resource_mut::<Bones>() = Bones::All;
        app.update();
        assert_eq!([look(&app, parts[0]), look(&app, parts[1])], [6, 6]);
        *app.world_mut().resource_mut::<Bones>() = Bones::OnlyUsed;
        // The file is loaded again.
        app.world_mut().resource_mut::<Assets<Mesh>>().insert(&mesh, sleeve()).unwrap();
        (0..3).for_each(|_| app.update());
        assert_eq!([look(&app, parts[0]), look(&app, parts[1])], [2, 2]);
    }
}
