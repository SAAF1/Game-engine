//! Ropes, drawn in the curve they hang in. Physics only knows their two ends and how long they are.

use crate::scene::{CurrentFrame, Origin, to_render};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    platform::collections::{HashMap, HashSet},
    prelude::*,
};
use eng_core::{DVec3, Pose};
use eng_physics::JointKind;
use eng_sim::{Name, curve};

/// Half as thick as a rope is drawn, metres. Scenarios don't say yet.
const RADIUS: f32 = 0.015;
const PIECES: usize = 32;
const SIDES: usize = 8;
/// A rope is drawn anew when one end moved this far as seen from the other, metres.
const MOVED: f64 = 1e-4;

/// A round rope along these points.
fn tube(points: &[DVec3]) -> Mesh {
    let points: Vec<Vec3> = points.iter().map(|p| p.as_vec3()).collect();
    let last = points.len() - 1;
    // It hangs in one upright plane, so what points out of that is square to it everywhere.
    let whole = points[last] - points[0];
    let side = Vec3::new(-whole.z, 0.0, whole.x).try_normalize().unwrap_or(Vec3::X);
    let (mut places, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for (i, point) in points.iter().enumerate() {
        let way =
            (points[(i + 1).min(last)] - points[i.saturating_sub(1)]).try_normalize().unwrap_or(side.cross(Vec3::Y));
        let over = side.cross(way);
        for k in 0..=SIDES {
            let part = k as f32 / SIDES as f32;
            let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
            let normal = side * cos + over * sin;
            places.push(*point + normal * RADIUS);
            normals.push(normal);
            uvs.push([part, i as f32 / last as f32]);
        }
    }
    let ring = SIDES as u32 + 1;
    let quads = (0..last as u32).flat_map(|i| (0..SIDES as u32).map(move |k| i * ring + k));
    let corners = quads.flat_map(|a| [a, a + 1, a + ring, a + 1, a + ring + 1, a + ring]);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_indices(Indices::U32(corners.collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
}

/// A rope that is drawn.
struct Drawn {
    entity: Entity,
    mesh: Handle<Mesh>,
    to: DVec3,
    length: f64,
}

#[derive(Resource, Default)]
pub(crate) struct Ropes {
    drawn: HashMap<Name, Drawn>,
    /// Made with the first rope.
    look: Option<Handle<StandardMaterial>>,
}

/// Every rope of the frame, from where its ends are now. One that broke or was taken off is gone.
pub(crate) fn place_ropes(
    mut commands: Commands,
    (frame, origin): (Res<CurrentFrame>, Res<Origin>),
    mut ropes: ResMut<Ropes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let frame = &frame.0;
    let ropes = &mut *ropes;
    let length = |kind: &JointKind| if let JointKind::Rope { longest, .. } = kind { Some(*longest) } else { None };
    let there: Vec<_> = frame.joints.iter().filter_map(|tied| Some((tied, length(&tied.kind)?))).collect();
    let names: HashSet<Name> = there.iter().map(|(tied, _)| tied.name).collect();
    ropes.drawn.retain(|name, rope| {
        let stays = names.contains(name);
        if !stays {
            commands.entity(rope.entity).despawn();
        }
        stays
    });
    if there.is_empty() {
        return;
    }
    let things: HashMap<Name, Pose> = frame.names.iter().copied().zip(frame.objects.iter().map(|o| o.value)).collect();
    for (tied, length) in there {
        let end = |(thing, place): &(Name, Pose)| Some(things.get(thing)?.point_to_world(place.position));
        let (Some(from), Some(to)) = (end(&tied.ends[0]), end(&tied.ends[1])) else { continue };
        let at = Transform::from_translation(to_render(from, &origin));
        let to = to - from;
        if let Some(rope) = ropes.drawn.get_mut(&tied.name) {
            commands.entity(rope.entity).insert(at);
            if rope.length != length || rope.to.distance(to) > MOVED {
                (rope.to, rope.length) = (to, length);
                // It may have been taken away on purpose.
                let _ = meshes.insert(&rope.mesh, tube(&curve(to, length, PIECES)));
            }
            continue;
        }
        let look = ropes.look.get_or_insert_with(|| {
            let base_color = Color::srgb(0.8, 0.71, 0.52);
            materials.add(StandardMaterial { base_color, perceptual_roughness: 0.95, ..default() })
        });
        let mesh = meshes.add(tube(&curve(to, length, PIECES)));
        let entity = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(look.clone()), at)).id();
        ropes.drawn.insert(tied.name, Drawn { entity, mesh, to, length });
    }
}
