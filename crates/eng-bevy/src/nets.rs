//! Draws nets of points that move, such as those of `eng-cloth`. Whoever moves a net says where its points are, and
//! picture, shadow and motion follow.
//!
//! Each point is a bone of Bevy's own skinning, turned the way the net faces there. Bevy keeps the bones of the last
//! picture too, and every shader that can draw a person can draw a net.

use crate::scene::{Origin, to_render};
use bevy::{
    asset::RenderAssetUsages,
    camera::{primitives::Aabb, visibility::NoAutoAabb},
    mesh::{
        Indices, PrimitiveTopology, VertexAttributeValues,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    pbr::{SkinUniforms, prepare_skins},
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        renderer::RenderQueue,
        sync_world::{MainEntity, MainEntityHashMap},
    },
};
use eng_core::DVec3;

/// A net to draw. Spawn it with a material: nothing else is needed. Cloth is seen from both sides, so its material
/// should be `double_sided` and cull nothing.
///
/// Point `(a, d)`, across and down, is number `d * points[0] + a`, as in `eng-cloth`. The front is where
/// `(next point across - point) x (next point down - point)` points to. Every cell is cut from the corner `(a + 1, d)`
/// to `(a, d + 1)`. The texture goes from 0 to 1 across and down.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct DrawnNet {
    points: [usize; 2],
    places: Vec<DVec3>,
}

impl DrawnNet {
    /// `None` unless there are 2 or more points each way, no more than bones can be numbered, and a place for each.
    pub fn new(points: [usize; 2], places: Vec<DVec3>) -> Option<Self> {
        let [across, down] = points;
        let count = across.checked_mul(down)?;
        let good = across >= 2 && down >= 2 && count <= usize::from(u16::MAX) && places.len() == count;
        good.then_some(Self { points, places })
    }

    /// Where the points are now, in the world. Say it once for each picture, in `Update`. Where they
    /// were in the picture before is remembered. Anything but one place for each point is left out.
    pub fn show(&mut self, places: &[DVec3]) {
        if places.len() == self.places.len() {
            self.places.copy_from_slice(places);
        }
    }

    pub fn places(&self) -> &[DVec3] {
        &self.places
    }
}

/// The bones of a net. They aren't its children: nothing but [`place`] moves them.
#[derive(Component)]
struct Bones(Vec<Entity>);

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(hang)
            .add_observer(take_down)
            .add_systems(PostUpdate, place.before(TransformSystems::Propagate));
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .init_resource::<Counts>()
            .add_systems(ExtractSchedule, count)
            .add_systems(Render, start_still.in_set(RenderSystems::PrepareResources).after(prepare_skins));
    }
}

/// The flat net: every point has one vertex, which hangs on its bone alone.
/// It has no tangents: with them Bevy lights the back of a material without a normal map like its front.
fn flat(points: [usize; 2]) -> Mesh {
    let [across, down] = points;
    let count = across * down;
    let uvs: Vec<[f32; 2]> = (0..count)
        .map(|i| [(i % across) as f32 / (across - 1) as f32, (i / across) as f32 / (down - 1) as f32])
        .collect();
    let corners = (0..count)
        .filter(|i| i % across + 1 < across && i / across + 1 < down)
        .flat_map(|i| [i, i + 1, i + across, i + 1, i + across + 1, i + across])
        .map(|i| i as u32)
        .collect();
    let bones = (0..count).map(|i| [i as u16, 0, 0, 0]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 0.0, 1.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(bones))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0_f32, 0.0, 0.0, 0.0]; count])
        .with_inserted_indices(Indices::U32(corners))
}

fn hang(
    added: On<Insert<DrawnNet>>,
    nets: Query<(&DrawnNet, Option<&Bones>)>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut poses: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let Ok((net, old)) = nets.get(added.entity) else { return };
    let count = net.places.len();
    for &bone in old.iter().flat_map(|old| &old.0) {
        commands.entity(bone).despawn();
    }
    let joints: Vec<Entity> = (0..count).map(|_| commands.spawn(GlobalTransform::IDENTITY).id()).collect();
    commands.entity(added.entity).insert((
        Mesh3d(meshes.add(flat(net.points))),
        SkinnedMesh { inverse_bindposes: poses.add(vec![Mat4::IDENTITY; count]), joints: joints.clone() },
        (Aabb::default(), NoAutoAabb),
        Bones(joints),
    ));
}

fn take_down(gone: On<Remove<DrawnNet>>, bones: Query<&Bones>, mut commands: Commands) {
    for &bone in bones.get(gone.entity).iter().flat_map(|bones| &bones.0) {
        commands.entity(bone).try_despawn();
    }
    commands.entity(gone.entity).try_remove::<(Mesh3d, SkinnedMesh, Aabb, NoAutoAabb, Bones)>();
}

/// How many bones each net has, in the part of Bevy that draws.
#[derive(Resource, Default)]
struct Counts(Vec<(MainEntity, usize)>);

fn count(mut counts: ResMut<Counts>, nets: Extract<Query<(Entity, &Bones)>>) {
    counts.0.clear();
    counts.0.extend(nets.iter().map(|(net, bones)| (net.into(), bones.0.len())));
}

/// A net that comes into the picture gets a free place among Bevy's bones, and in the last picture another net may have
/// stood there. So a net that has just come gets its own bones as the last picture's too: it counts as standing still.
fn start_still(
    counts: Res<Counts>,
    skins: Res<SkinUniforms>,
    queue: Res<RenderQueue>,
    mut before: Local<MainEntityHashMap<u32>>,
) {
    let mut now = MainEntityHashMap::default();
    for &(net, count) in &counts.0 {
        let Some(first) = skins.skin_index(net) else { continue };
        now.insert(net, first);
        let start = first as usize;
        if before.get(&net) != Some(&first)
            && let Some(bones) = skins.current_staging_buffer.get(start..start + count)
        {
            let bytes: Vec<u8> = bones.iter().flat_map(Mat4::to_cols_array).flat_map(f32::to_ne_bytes).collect();
            queue.write_buffer(&skins.prev_buffer, (start * size_of::<Mat4>()) as u64, &bytes);
        }
    }
    *before = now;
}

/// The way a net faces at a point, and which way is across.
fn turn(net: &DrawnNet, i: usize) -> Quat {
    let [across, down] = net.points;
    let (a, d) = (i % across, i / across);
    let at = |a: usize, d: usize| net.places[d * across + a];
    let over = at((a + 1).min(across - 1), d) - at(a.saturating_sub(1), d);
    let below = at(a, (d + 1).min(down - 1)) - at(a, d.saturating_sub(1));
    // Of points that lie on one line nobody can say which way they face. Any way is as good.
    let front =
        over.cross(below).try_normalize().unwrap_or_else(|| over.normalize_or(DVec3::X).any_orthonormal_vector());
    let along = (over - front * over.dot(front)).try_normalize().unwrap_or_else(|| front.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(along.as_vec3(), front.cross(along).as_vec3(), front.as_vec3()))
}

fn place(
    origin: Res<Origin>,
    mut nets: Query<(Ref<DrawnNet>, Ref<Bones>, &mut Transform, &mut Aabb)>,
    mut bones: Query<&mut GlobalTransform>,
) {
    for (net, list, mut at, mut bounds) in &mut nets {
        if !(net.is_changed() || list.is_changed() || origin.is_changed()) {
            continue;
        }
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (i, &bone) in list.0.iter().enumerate() {
            let here = to_render(net.places[i], &origin);
            (low, high) = (low.min(here), high.max(here));
            if let Ok(mut bone) = bones.get_mut(bone) {
                *bone = Transform::from_translation(here).with_rotation(turn(&net, i)).into();
            }
        }
        // Skinning ignores where the net itself stands. What sorts, culls and lights things asks for it.
        let middle = (low + high) / 2.0;
        *at = Transform::from_translation(middle);
        *bounds = Aabb::from_min_max(low - middle, high - middle);
    }
}

#[cfg(test)]
mod expected;
