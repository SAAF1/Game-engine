//! A dark hole wherever something was hit, fixed to what was hit.

use crate::{
    models::Model,
    scene::{Hit, Hits, SceneSet, Thing},
};
use bevy::prelude::*;

/// How far from the contact point the drawn surface may be, in metres, straight out from it. A collision shape may be
/// 15 cm off what is drawn.
const DEEP: f32 = 0.3;
/// The longest search along the path, before and behind the contact point. Only very flat hits need it.
const LONGEST: f32 = 6.0;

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
            // An open gun port may be closed for the collision. A mark would hang in the air there.
            let Some(found) = surface(hit, triangles.flatten()) else {
                *marked += 1;
                continue;
            };
            (point, normal) = found;
        }
        let at = Transform::from_translation(point + normal * 0.005)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, normal))
            .with_scale(Vec3::splat(hit.radius as f32 * 1.3));
        commands.spawn((HitMark, Mesh3d(hole.0.clone()), MeshMaterial3d(hole.1.clone()), at, ChildOf(target)));
        *marked += 1;
    }
}

/// Where the projectile first met one of `triangles` on its way in, and the way that surface faces: always
/// against the projectile. Only surfaces that face about the same way as what was hit count, not a gun or a rail that
/// the path happens to cross further out.
fn surface(hit: &Hit, triangles: impl Iterator<Item = [Vec3; 3]>) -> Option<(Vec3, Vec3)> {
    let along = hit.path.as_vec3();
    let facing = hit.normal.as_vec3().normalize_or(-along);
    let reach = (DEEP / along.dot(facing).abs().max(1e-3)).min(LONGEST);
    let from = hit.point.as_vec3() - along * reach;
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
            let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=2.0 * reach).contains(&distance);
            let normal = ab.cross(ac).normalize_or_zero();
            let normal = if normal.dot(along) > 0.0 { -normal } else { normal };
            (inside && normal.dot(facing) > 0.5).then_some((distance, normal))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((from + along * first.0, first.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eng_core::DVec3;

    fn wall(x: f32) -> [Vec3; 3] {
        [Vec3::new(x, -1.0, -1.0), Vec3::new(x, 3.0, -1.0), Vec3::new(x, -1.0, 3.0)]
    }

    /// A hit on a ship's side at x = -3.7, by something that flew along `path`.
    fn hit(path: DVec3) -> Hit {
        Hit {
            time: 0.0,
            object: "ship".into(),
            point: DVec3::new(-3.7, 0.0, 0.0),
            normal: DVec3::NEG_X,
            path: path.normalize(),
            radius: 0.08,
        }
    }

    #[test]
    fn a_mark_lies_on_the_outer_planks() {
        // Something far in front, the outer planks, the inner planks.
        let ship = [wall(-5.0), wall(-3.85), wall(-3.6)];
        let (point, normal) = surface(&hit(DVec3::X), ship.into_iter()).unwrap();
        assert!((point - Vec3::new(-3.85, 0.0, 0.0)).length() < 1e-5, "{point}");
        assert_eq!(normal, Vec3::NEG_X);
    }

    #[test]
    fn a_flat_hit_is_searched_further() {
        // Three degrees off the planks. They are 15 cm away, but almost 3 m along the path.
        let flat = DVec3::new(3f64.to_radians().sin(), 0.0, 3f64.to_radians().cos());
        let planks = wall(-3.85).map(|p| p * Vec3::new(1.0, 5.0, 5.0));
        let (point, _) = surface(&hit(flat), [planks].into_iter()).unwrap();
        assert!((point.x + 3.85).abs() < 1e-3 && (-3.0..-2.7).contains(&point.z), "{point}");
    }

    #[test]
    fn an_open_gun_port_gets_no_mark() {
        assert_eq!(surface(&hit(DVec3::X), [wall(-5.0), wall(-3.0)].into_iter()), None, "too far in front and behind");
        let beside = wall(-3.85).map(|p| p + Vec3::Y * 9.0);
        // The side of a gun, which faces along the ship.
        let gun = [Vec3::new(-4.0, -1.0, 0.1), Vec3::new(-3.0, -1.0, -0.1), Vec3::new(-3.5, 2.0, 0.0)];
        assert_eq!(surface(&hit(DVec3::X), [beside, gun].into_iter()), None);
    }
}
