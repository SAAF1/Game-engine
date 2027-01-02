//! Turns our shapes into Jolt's.

use crate::parts::Editor;
use crate::units::*;
use crate::*;
use std::collections::HashMap;

/// Compounds in compounds in compounds. More couldn't be read back from a file.
const DEEPEST: usize = 8;

fn depth(shape: &Shape) -> usize {
    match shape {
        Shape::Compound { parts } => 1 + parts.iter().map(|(_, part)| depth(part)).max().unwrap_or(0),
        _ => 0,
    }
}

pub fn build(desc: &BodyDesc) -> Result<oxijolt::Shape, PhysicsError> {
    build_from(desc, None)
}

/// With the editor of a big body, which goes if it can't be used any more.
pub fn build_from(desc: &BodyDesc, editor: Option<&mut Option<Editor>>) -> Result<oxijolt::Shape, PhysicsError> {
    if depth(&desc.shape) > DEEPEST {
        return Err(invalid("compound shapes are nested too deep"));
    }
    let quick = editor.and_then(|editor| {
        let Shape::Parts(parts) = &desc.shape else { return None };
        let shape = editor.as_mut()?.build(parts);
        if shape.is_none() {
            *editor = None;
        }
        shape
    });
    let shape = quick.map_or_else(|| convert(&desc.shape, desc.kind), Ok)?;
    let Some(wanted) = desc.center_of_mass else { return Ok(shape) };
    // Jolt works the centre of mass out from the shape, so a ballasted hull needs the difference.
    let offset = wanted - vec_out(shape.center_of_mass());
    oxijolt::Shape::new_offset_center_of_mass(&shape, vec_in(offset)).map_err(invalid)
}

/// Where a body's centre of mass will be, in its own space: what [`BodyDesc::center_of_mass`] says, or in the middle of its
/// shape.
pub fn center_of_mass(desc: &BodyDesc) -> Result<DVec3, PhysicsError> {
    match desc.center_of_mass {
        Some(center) => Ok(center),
        None => Ok(vec_out(build(desc)?.center_of_mass())),
    }
}

pub fn convert(shape: &Shape, kind: BodyKind) -> Result<oxijolt::Shape, PhysicsError> {
    match shape {
        Shape::Box { half } => oxijolt::Shape::new_box((*half).into()).map_err(invalid),
        Shape::Sphere { radius } => oxijolt::Shape::new_sphere(*radius).map_err(invalid),
        Shape::Capsule { half_height, radius } => oxijolt::Shape::new_capsule(*half_height, *radius).map_err(invalid),
        Shape::Cylinder { half_height, radius } => oxijolt::Shape::new_cylinder(*half_height, *radius).map_err(invalid),
        Shape::Hull { points } => {
            let points: Vec<_> = points.iter().map(|p| (*p).into()).collect();
            oxijolt::Shape::new_convex_hull(&points).map_err(invalid)
        }
        Shape::Compound { parts } => {
            let built = parts
                .iter()
                .map(|(pose, part)| Ok((vec_in(pose.position), rotation_in(pose.rotation)?, convert(part, kind)?)))
                .collect::<Result<Vec<_>, PhysicsError>>()?;
            let children: Vec<_> = built
                .iter()
                .map(|(position, rotation, shape)| oxijolt::CompoundChild {
                    shape,
                    position: *position,
                    rotation: *rotation,
                    user_data: 0,
                })
                .collect();
            oxijolt::Shape::new_compound(&children).map_err(|problem| {
                if !shape.has_ground() {
                    return invalid(problem);
                }
                let others = parts.len() - 1;
                invalid(format!(
                    "a height ground and {others} other parts don't fit into one shape ({problem}). Make the other \
                     parts a body of their own"
                ))
            })
        }
        Shape::Mesh { .. } if kind != BodyKind::Static => Err(invalid("a mesh shape is for static bodies only")),
        Shape::Mesh { vertices, triangles } => {
            let vertices: Vec<_> = vertices.iter().map(|v| (*v).into()).collect();
            // Slivers too thin to collide with are dropped; the rest of the mesh still works.
            oxijolt::Shape::new_mesh(&vertices, triangles).map(|(mesh, _)| mesh).map_err(invalid)
        }
        Shape::Ground(_) if kind != BodyKind::Static => Err(invalid("a height ground is for static bodies only")),
        Shape::Ground(ground) => ground.build(),
        Shape::Parts(parts) => parts.build(),
        Shape::FromModel => Err(invalid("FromModel must be replaced before physics sees it")),
    }
}

/// Whether a shape is in one piece, and how far it reaches from its origin at most, metres.
pub fn size(shape: &Shape) -> (bool, f64) {
    let furthest = |points: &[Vec3]| points.iter().map(|p| f64::from(p.length())).fold(0.0, f64::max);
    match shape {
        Shape::Box { half } => (true, half.length().into()),
        Shape::Sphere { radius } => (true, (*radius).into()),
        Shape::Capsule { half_height, radius } => (true, (half_height + radius).into()),
        Shape::Cylinder { half_height, radius } => (true, half_height.hypot(*radius).into()),
        Shape::Hull { points } => (true, furthest(points)),
        Shape::Compound { parts } => {
            let reach = parts.iter().map(|(pose, part)| pose.position.length() + size(part).1);
            (false, reach.fold(0.0, f64::max))
        }
        Shape::Mesh { vertices, .. } => (false, furthest(vertices)),
        Shape::Ground(ground) => {
            let highest = ground.heights.iter().fold(0.0f32, |most, h| most.max(h.abs()));
            (false, f64::from((ground.columns + ground.rows) as f32 / 2.0 * ground.spacing + highest))
        }
        Shape::Parts(parts) => (false, parts.reach()),
        Shape::FromModel => (false, 0.0),
    }
}

/// Corners for a cylinder, where only what has corners will do: `sides` on the rim of each end. They lie on it, so what they
/// enclose is a little smaller.
pub fn rims(half_height: f32, radius: f32, sides: u32) -> impl Iterator<Item = Vec3> {
    (0..sides * 2).map(move |i| {
        let (z, x) = ((i / 2) as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        Vec3::new(x * radius, if i % 2 == 0 { half_height } else { -half_height }, z * radius)
    })
}

/// The corners of a box around a shape, in its own space.
pub fn bounds(shape: &Shape) -> (DVec3, DVec3) {
    let around = |points: &[Vec3]| {
        let corners = |p: &Vec3| (p.as_dvec3(), p.as_dvec3());
        points.iter().map(corners).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or_default()
    };
    let half = match shape {
        Shape::Box { half } => half.as_dvec3(),
        Shape::Sphere { radius } => DVec3::splat((*radius).into()),
        Shape::Capsule { half_height, radius } => Vec3::new(*radius, half_height + radius, *radius).as_dvec3(),
        Shape::Cylinder { half_height, radius } => Vec3::new(*radius, *half_height, *radius).as_dvec3(),
        Shape::Hull { points } => return around(points),
        Shape::Mesh { vertices, .. } => return around(vertices),
        Shape::Compound { parts } => {
            let corners = parts.iter().map(|(pose, part)| placed(pose, bounds(part)));
            return corners.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or_default();
        }
        Shape::Parts(parts) => return parts.bounds().unwrap_or_default(),
        Shape::Ground(_) | Shape::FromModel => DVec3::splat(size(shape).1),
    };
    (-half, half)
}

/// The corners of a box in the world around one that is given in the space of a body.
pub fn placed(pose: &Pose, (low, high): (DVec3, DVec3)) -> (DVec3, DVec3) {
    let turned = DMat3::from_quat(pose.rotation);
    let (middle, half) = (pose.point_to_world((low + high) / 2.0), (high - low) / 2.0);
    let half = turned.x_axis.abs() * half.x + turned.y_axis.abs() * half.y + turned.z_axis.abs() * half.z;
    (middle - half, middle + half)
}

/// Boxes around every part that only one of two shapes has, in their own space.
pub fn changed(old: &Shape, new: &Shape) -> Vec<(DVec3, DVec3)> {
    if let (Shape::Parts(old), Shape::Parts(new)) = (old, new)
        && old.is_of(new)
    {
        return new.changed(old);
    }
    let (Shape::Compound { parts: old }, Shape::Compound { parts: new }) = (old, new) else {
        return if old == new { Vec::new() } else { vec![bounds(old), bounds(new)] };
    };
    let place = |pose: &Pose| (pose.position.to_array().map(f64::to_bits), pose.rotation.to_array().map(f64::to_bits));
    let mut left: HashMap<_, Vec<&Shape>> = HashMap::new();
    for (pose, part) in old {
        left.entry(place(pose)).or_default().push(part);
    }
    let around = |pose: &Pose, part| placed(pose, bounds(part));
    let mut changed = Vec::new();
    for (pose, part) in new {
        let stays = left.get_mut(&place(pose)).and_then(|parts| {
            let i = parts.iter().position(|old| *old == part)?;
            Some(parts.swap_remove(i))
        });
        if stays.is_none() {
            changed.push(around(pose, part));
        }
    }
    // Again through the list, as a map has no order.
    for (pose, part) in old {
        let gone = left.get_mut(&place(pose)).and_then(|parts| {
            let i = parts.iter().position(|old| *old == part)?;
            Some(parts.swap_remove(i))
        });
        if gone.is_some() {
            changed.push(around(pose, part));
        }
    }
    changed
}

/// A checksum of the shape, for static meshes and height maps. They can be too big to be in every save, and the game
/// has them anyway.
pub fn ground_checksum(desc: &BodyDesc) -> Option<u64> {
    if desc.kind != BodyKind::Static {
        return None;
    }
    let big = matches!(desc.shape, Shape::Mesh { .. }) || desc.shape.has_ground();
    let mut sum = Sum::default();
    big.then(|| add_shape(&desc.shape, &mut |word| sum.add(word)))?;
    Some(sum.0)
}

/// The same for what a save leaves out: that ground, and bodies of many parts, whose full list the game has too.
pub fn left_out(desc: &BodyDesc) -> Option<u64> {
    if let Shape::Parts(parts) = &desc.shape { Some(parts.sum()) } else { ground_checksum(desc) }
}

/// Of a list of parts.
pub fn checksum(parts: &[(Pose, Shape)]) -> u64 {
    let mut sum = Sum::default();
    add_parts(parts, &mut |word| sum.add(word));
    sum.0
}

/// FNV-1a, with whole numbers instead of bytes.
pub struct Sum(pub u64);

impl Default for Sum {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Sum {
    pub fn add(&mut self, word: u32) {
        self.0 = (self.0 ^ u64::from(word)).wrapping_mul(0x0100_0000_01b3);
    }
}

fn add_parts(parts: &[(Pose, Shape)], add: &mut dyn FnMut(u32)) {
    add(parts.len() as u32);
    for (Pose { position, rotation }, part) in parts {
        let numbers = position.to_array().into_iter().chain(rotation.to_array()).map(f64::to_bits);
        numbers.for_each(|bits| [bits as u32, (bits >> 32) as u32].into_iter().for_each(&mut *add));
        add_shape(part, add);
    }
}

fn add_shape(shape: &Shape, add: &mut dyn FnMut(u32)) {
    match shape {
        Shape::Mesh { vertices, triangles } => {
            add(vertices.len() as u32);
            vertices.iter().flat_map(|v| v.to_array()).for_each(|x| add(x.to_bits()));
            triangles.iter().flatten().for_each(|i| add(*i));
        }
        Shape::Ground(ground) => {
            add(ground.columns);
            add(ground.rows);
            add(ground.spacing.to_bits());
            ground.heights.iter().for_each(|h| add(h.to_bits()));
        }
        Shape::Compound { parts } => add_parts(parts, add),
        // Small ones, as text.
        other => format!("{other:?}").bytes().for_each(|byte| add(byte.into())),
    }
}
