//! A dark hole wherever something was hit, fixed to what was hit.

use crate::{
    models::Model,
    scene::{Hit, Hits, SceneSet, Thing},
};
use bevy::prelude::*;

/// How far the drawn surface is searched before and behind the contact point, in metres. A collision shape may
/// be 15 cm off what is drawn, and more along a slanting path.
const REACH: f32 = 0.5;

pub struct MarkPlugin;

impl Plugin for MarkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare)
            .add_systems(Update, mark_hits.in_set(SceneSet::Draw).run_if(resource_exists::<Hits>));
    }
}

#[derive(Resource)]
struct Hole(Handle<Mesh>, Handle<StandardMaterial>);

fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let dark = StandardMaterial { base_color: Color::srgb(0.03, 0.025, 0.02), perceptual_roughness: 0.85, ..default() };
    commands.insert_resource(Hole(meshes.add(Circle::new(1.0)), materials.add(dark)));
}

#[derive(Component)]
struct HitMark;

#[allow(clippy::too_many_arguments)]
fn mark_hits(
    mut commands: Commands,
    hits: Res<Hits>,
    hole: Res<Hole>,
    things: Query<(Entity, &Thing, Option<&Children>)>,
    models: Query<&Model>,
    drawn: Query<&Mesh3d>,
    meshes: Res<Assets<Mesh>>,
    places: TransformHelper,
    old: Query<Entity, With<HitMark>>,
    mut marked: Local<usize>,
) {
    if hits.0.len() < *marked {
        // The simulation started again.
        old.iter().for_each(|mark| commands.entity(mark).despawn());
        *marked = 0;
    }
    while let Some(hit) = hits.0.get(*marked) {
        let target = things.iter().find(|(_, thing, _)| matches!(thing, Thing::Object(name) if *name == hit.object));
        let Some((target, _, children)) = target else {
            *marked += 1;
            continue;
        };
        let (mut point, mut normal) = (hit.point.as_vec3(), hit.normal.as_vec3().normalize_or(Vec3::Y));
        if let Some(model) = children.into_iter().flatten().find_map(|&child| models.get(child).ok()) {
            // Its meshes aren't there yet. Try again in the next frame.
            let Some(parts) = model.finest() else { return };
            let triangles = parts.filter_map(|part| {
                let mesh = meshes.get(&drawn.get(part).ok()?.0)?;
                let place = places.compute_global_transform(part).ok()?;
                let place = place.reparented_to(&places.compute_global_transform(target).ok()?);
                Some(mesh.triangles().ok()?.map(move |t| t.vertices.map(|corner| place.transform_point(corner))))
            });
            // What is drawn can have no surface there, such as at a gun port. Then the contact point has to do.
            if let Some(found) = surface(hit, triangles.flatten()) {
                (point, normal) = found;
            }
        }
        let at = Transform::from_translation(point + normal * 0.005)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, normal))
            .with_scale(Vec3::splat(hit.radius as f32 * 1.3));
        commands.spawn((HitMark, Mesh3d(hole.0.clone()), MeshMaterial3d(hole.1.clone()), at, ChildOf(target)));
        *marked += 1;
    }
}

/// Where the projectile first met one of `triangles` on its way in, and the way that surface faces: always
/// against the projectile.
fn surface(hit: &Hit, triangles: impl Iterator<Item = [Vec3; 3]>) -> Option<(Vec3, Vec3)> {
    let along = hit.path.as_vec3();
    let from = hit.point.as_vec3() - along * REACH;
    let first = triangles
        .filter_map(|[a, b, c]| {
            let (ab, ac) = (b - a, c - a);
            let across = along.cross(ac);
            let size = ab.dot(across);
            if size.abs() < 1e-9 {
                return None;
            }
            let u = (from - a).dot(across) / size;
            let up = (from - a).cross(ab);
            let v = along.dot(up) / size;
            let distance = ac.dot(up) / size;
            let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=2.0 * REACH).contains(&distance);
            inside.then(|| (distance, ab.cross(ac)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let normal = first.1.try_normalize()?;
    Some((from + along * first.0, if normal.dot(along) > 0.0 { -normal } else { normal }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DVec3;

    fn wall(x: f32) -> [Vec3; 3] {
        [Vec3::new(x, -1.0, -1.0), Vec3::new(x, 3.0, -1.0), Vec3::new(x, -1.0, 3.0)]
    }

    #[test]
    fn a_mark_lies_on_the_outer_planks() {
        let hit = Hit {
            time: 0.0,
            object: "ship".into(),
            point: DVec3::new(-3.7, 0.0, 0.0),
            normal: DVec3::NEG_X,
            path: DVec3::X,
            radius: 0.08,
        };
        // Something far in front, the outer planks, the inner planks.
        let ship = [wall(-5.0), wall(-3.85), wall(-3.6)];
        let (point, normal) = surface(&hit, ship.into_iter()).unwrap();
        assert!((point - Vec3::new(-3.85, 0.0, 0.0)).length() < 1e-5, "{point}");
        assert_eq!(normal, Vec3::NEG_X);
        assert_eq!(surface(&hit, [wall(-5.0)].into_iter()), None);
        assert_eq!(surface(&hit, [wall(-3.85).map(|p| p + Vec3::Y * 9.0)].into_iter()), None);
    }
}
