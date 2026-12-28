//! Hands to the shaders how far the sea has climbed up the side of each object that stops it.
//!
//! The simulation works that out for every metre of an object's edge, and lets the same water in over it, so what is drawn
//! is what comes aboard. `rise.wesl` gives it its shape. Anything with loose water has it, whatever its hull.

use super::{Prepared, Trails, beads::LooseTrail};
use crate::scene::*;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    math::Affine3A,
    mesh::Indices,
    prelude::*,
    render::render_resource::{PrimitiveTopology, ShaderType},
};
use eng_core::DVec3;
use eng_sim::Rise;

/// The same as in `rise.wesl`.
const MOST: usize = 8;
const STATIONS: usize = 32;
/// Lower than this nobody can see it, metres.
const LEAST: f32 = 0.02;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct RiseTerm {
    ship_from_render: Mat4,
    first: f32,
    apart: f32,
    highest: f32,
    widest: f32,
    sides: [Vec4; STATIONS],
    tops: [Vec4; STATIONS],
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct RiseTerms {
    count: u32,
    each: [RiseTerm; MOST],
}

impl RiseTerms {
    /// `placed` tells how to get from Bevy's space into that of an object, by its name, and how far it is from the eye.
    pub fn new(trail: &LooseTrail, time: f64, placed: impl Fn(&str) -> Option<(Mat4, f32)>) -> Self {
        let closest = trail.0.iter().min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()));
        let mut all: Vec<(f32, RiseTerm)> = (closest.iter().flat_map(|step| &step.each))
            .filter_map(|wave| {
                let (from_render, far) = placed(&wave.held.name)?;
                Some((far, RiseTerm::new(&wave.rises, from_render)?))
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut terms = Self { count: all.len().min(MOST) as u32, ..default() };
        terms.each.iter_mut().zip(all).for_each(|(slot, (_, term))| *slot = term);
        terms
    }
}

impl RiseTerm {
    fn new(rises: &[Rise], ship_from_render: Mat4) -> Option<Self> {
        let highest = rises.iter().map(|rise| rise.height).fold(0.0, f32::max);
        if highest < LEAST {
            return None;
        }
        let along = |pick: fn(f32, f32) -> f32| rises.iter().map(|rise| rise.place.z).reduce(pick);
        let (first, last) = along(f32::min).zip(along(f32::max))?;
        let apart = ((last - first) / (STATIONS - 1) as f32).max(0.01);
        // Between two places on the edge, both count.
        let reach = apart.max(1.1);
        let (mut sides, mut tops) = ([Vec4::ZERO; STATIONS], [Vec4::ZERO; STATIONS]);
        for (n, (station, top)) in sides.iter_mut().zip(&mut tops).enumerate() {
            let z = first + n as f32 * apart;
            let side = |sign: f32| {
                let (mut found, mut all) = (Vec3::ZERO, 0.0);
                let near = rises.iter().filter(|rise| rise.place.x * sign > 0.0);
                for (rise, counts) in near.map(|rise| (rise, 1.0 - (rise.place.z - z).abs() / reach)) {
                    if counts > 0.0 {
                        found += counts * Vec3::new(rise.place.x.abs(), rise.height, rise.place.y);
                        all += counts;
                    }
                }
                if all > 0.0 { found / all } else { Vec3::ZERO }
            };
            let (left, right) = (side(-1.0), side(1.0));
            *station = Vec4::new(left.x, left.y, right.x, right.y);
            *top = Vec4::new(left.z, right.z, 0.0, 0.0);
        }
        let widest = sides.iter().map(|side| side.x.max(side.z)).fold(0.0, f32::max);
        Some(Self { ship_from_render, first, apart, highest, widest, sides, tops })
    }
}

/// The water that lies against a side, which a hole in that side shows: the surface alone is as thin as paper.
#[derive(Component)]
pub(super) struct Face;

/// It reaches this far down from the edge, metres, in so many rows of points.
const FACE_DOWN: f32 = 1.5;
const ROWS: usize = 7;
/// Clear water and foam, as they look without light on them.
const CLEAR: Vec3 = Vec3::new(0.012, 0.045, 0.044);
const FOAM: Vec3 = Vec3::new(0.5, 0.56, 0.57);

/// The points of the water against one side, from the bottom up, for places along it in order. `sea` tells how high the
/// sea would stand without the object, in the object's own space.
#[derive(Default)]
struct Faces {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<Vec4>,
    corners: Vec<u32>,
}

impl Faces {
    fn add(&mut self, rises: &[Rise], time: f64, sea: impl Fn(Vec3) -> f32, placed: Affine3A) {
        for sign in [-1.0, 1.0] {
            let mut side: Vec<_> = rises.iter().filter(|rise| rise.place.x * sign > 0.0 && rise.out.x != 0.0).collect();
            side.sort_by(|a, b| a.place.z.total_cmp(&b.place.z));
            for (n, rise) in side.iter().enumerate() {
                let first = self.places.len() as u32;
                let bottom = rise.place.y - FACE_DOWN;
                // `rise.wesl` makes it uneven, and a gap would show.
                let top = (sea(rise.place) + 0.9 * rise.height).clamp(bottom, rise.place.y);
                for row in 0..ROWS {
                    let up = row as f32 / (ROWS - 1) as f32;
                    let place = (rise.place + 0.05 * rise.out).with_y(bottom + up * (top - bottom));
                    let torn = lumps(Vec2::new(place.z, place.y - 1.5 * time.rem_euclid(1000.0) as f32) / 0.6);
                    let foam = (0.25 + 0.5 * torn + 0.35 * up).clamp(0.0, 1.0);
                    self.places.push(placed.transform_point3(place));
                    self.normals.push(placed.transform_vector3(rise.out));
                    self.colors.push(CLEAR.lerp(FOAM, foam * foam).extend(1.0));
                }
                // Not across a gap, such as a bow or a stern.
                let goes_on = side.get(n + 1).is_some_and(|next| next.place.z - rise.place.z < 2.5);
                if goes_on {
                    let rows = ROWS as u32;
                    self.corners.extend((first..first + rows - 1).flat_map(|a| {
                        let b = a + rows;
                        [a, b, a + 1, a + 1, b, b + 1]
                    }));
                }
            }
        }
    }
}

/// From -1 to 1, with bumps about 1 wide.
fn lumps(place: Vec2) -> f32 {
    let node = |x: f32, y: f32| (43758.547 * (12.9898 * x + 78.233 * y).sin()).rem_euclid(1.0) * 2.0 - 1.0;
    let (low, f) = (place.floor(), place - place.floor());
    let t = f * f * (3.0 - 2.0 * f);
    let across = |y: f32| node(low.x, y).lerp(node(low.x + 1.0, y), t.x);
    across(low.y).lerp(across(low.y + 1.0), t.y)
}

pub(super) fn stand(
    mut commands: Commands,
    (prepared, frame, origin, trail): (Res<Prepared>, Res<CurrentFrame>, Res<Origin>, Res<Trails>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut face: Query<(&Mesh3d, &mut Visibility), With<Face>>,
) {
    let time = frame.0.time;
    let closest = trail.3.0.iter().min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()));
    let mut faces = Faces::default();
    for wave in closest.iter().flat_map(|step| &step.each) {
        let Some(object) = frame.0.objects.iter().find(|object| object.name == wave.held.name) else { continue };
        if wave.rises.iter().all(|rise| rise.height < LEAST) {
            continue;
        }
        let pose = object.value;
        let sea = |place: Vec3| {
            let there = pose.position + pose.rotation * place.as_dvec3();
            let height = prepared.ocean.sample(there.x, there.z, time).height;
            place.y + ((height - there.y) / (pose.rotation * DVec3::Y).y.max(0.3)) as f32
        };
        let placed = Affine3A::from_rotation_translation(pose.rotation.as_quat(), to_render(pose.position, &origin));
        faces.add(&wave.rises, time, sea, placed);
    }
    let there = !faces.corners.is_empty();
    let mesh = there.then(|| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, faces.places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, faces.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, faces.colors)
            .with_inserted_indices(Indices::U32(faces.corners))
    });
    if let Ok((old, mut shown)) = face.single_mut() {
        shown.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(mesh) = mesh {
            _ = meshes.insert(&old.0, mesh);
        }
    } else if let Some(mesh) = mesh {
        let looks = StandardMaterial {
            perceptual_roughness: 0.4,
            reflectance: 0.35,
            double_sided: true,
            cull_mode: None,
            ..default()
        };
        commands.spawn((
            Face,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(looks)),
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of 6 by 20 metres, and the sea at its one side.
    fn beside() -> Vec<Rise> {
        let edge = |n: usize| {
            let (sign, z) = (if n < 21 { -1.0 } else { 1.0 }, (n % 21) as f32 - 10.0);
            Rise { place: Vec3::new(3.0 * sign, 2.0, z), out: Vec3::X * sign, height: if n < 21 { 1.5 } else { 0.0 } }
        };
        (0..42).map(edge).collect()
    }

    #[test]
    fn each_side_has_its_own_height() {
        let term = RiseTerm::new(&beside(), Mat4::IDENTITY).unwrap();
        for side in term.sides {
            assert!((side - Vec4::new(3.0, 1.5, 3.0, 0.0)).abs().max_element() < 1e-4, "{side}");
        }
        assert!((term.first + 10.0).abs() < 1e-5 && (term.apart * 31.0 - 20.0).abs() < 1e-4);
    }

    #[test]
    fn a_calm_sea_climbs_nothing() {
        let calm: Vec<_> = beside().into_iter().map(|rise| Rise { height: 0.001, ..rise }).collect();
        assert!(RiseTerm::new(&calm, Mat4::IDENTITY).is_none());
        assert!(RiseTerm::new(&[], Mat4::IDENTITY).is_none());
    }

    #[test]
    fn water_stands_against_the_side_as_high_as_it_climbed() {
        let mut faces = Faces::default();
        faces.add(&beside(), 3.0, |_| 0.4, Affine3A::IDENTITY);
        let highest = |sign: f32| {
            faces.places.iter().filter(|place| place.x * sign > 0.0).map(|place| place.y).fold(f32::MIN, f32::max)
        };
        assert!((highest(-1.0) - 1.75).abs() < 1e-4, "{}", highest(-1.0));
        // The sea is lower than it reaches on the other side.
        assert!((highest(1.0) - 0.5).abs() < 1e-4, "{}", highest(1.0));
        assert_eq!(faces.corners.len(), 2 * 20 * (ROWS - 1) * 6);
    }
}
