//! Turns our shapes into Jolt's.

use crate::units::*;
use crate::*;

pub fn build(desc: &BodyDesc) -> Result<oxijolt::Shape, PhysicsError> {
    let shape = convert(&desc.shape, desc.kind)?;
    let Some(wanted) = desc.center_of_mass else { return Ok(shape) };
    // Jolt works the centre of mass out from the shape, so a ballasted hull needs the difference.
    let offset = wanted - vec_out(shape.center_of_mass());
    oxijolt::Shape::new_offset_center_of_mass(&shape, vec_in(offset)).map_err(invalid)
}

fn convert(shape: &Shape, kind: BodyKind) -> Result<oxijolt::Shape, PhysicsError> {
    match shape {
        Shape::Box { half } => oxijolt::Shape::new_box((*half).into()).map_err(invalid),
        Shape::Sphere { radius } => oxijolt::Shape::new_sphere(*radius).map_err(invalid),
        Shape::Capsule { half_height, radius } => oxijolt::Shape::new_capsule(*half_height, *radius).map_err(invalid),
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
        Shape::FromModel => Err(invalid("FromModel must be replaced before physics sees it")),
    }
}
