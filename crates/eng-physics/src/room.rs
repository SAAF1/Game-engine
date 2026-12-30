//! Whether there is room for something that appears.

use crate::character::{self, Character};
use crate::units::*;
use crate::world::World;
use crate::*;
use oxijolt::{CollideShape, QueryFilter};

/// Things may be this deep in each other when one appears, metres. Whatever lies on something is a little.
const LENIENT: f64 = 0.03;
/// How often the nearest place of a box to a line is looked for. Each time gets closer.
const TRIES: usize = 8;

type Corners = (DVec3, DVec3);

/// Every part of a shape that is in one piece, with its place in the world. Meshes and maps are ground: they are left out.
fn each_piece<'a>(shape: &'a Shape, pose: Pose, found: &mut Vec<(Pose, &'a Shape)>) {
    match shape {
        Shape::Compound { parts } => {
            for (part, shape) in parts {
                let place = Pose {
                    position: pose.point_to_world(part.position),
                    rotation: (pose.rotation * part.rotation).normalize(),
                };
                each_piece(shape, place, found);
            }
        }
        Shape::Mesh { .. } | Shape::Ground(_) | Shape::FromModel => {}
        _ => found.push((pose, shape)),
    }
}

fn overlap(a: &Corners, b: &Corners) -> bool {
    a.0.cmplt(b.1).all() && b.0.cmplt(a.1).all()
}

struct Someone {
    feet: DVec3,
    height: f64,
    radius: f64,
}

impl Someone {
    fn corners(&self) -> Corners {
        let side = DVec3::new(self.radius, 0.0, self.radius);
        (self.feet - side, self.feet + side + DVec3::Y * self.height)
    }

    /// Whether a thing in one piece is in them, going by a box around it.
    fn holds(&self, pose: &Pose, (low, high): Corners) -> bool {
        let along = |height: f64| pose.point_to_local(self.feet + DVec3::Y * height);
        let (from, to) = (along(self.radius), along(self.height - self.radius));
        let line = to - from;
        let mut near = (from + to) / 2.0;
        for _ in 0..TRIES {
            let part = (near.clamp(low, high) - from).dot(line) / line.length_squared().max(1e-9);
            near = from + line * part.clamp(0.0, 1.0);
        }
        near.distance(near.clamp(low, high)) < self.radius - LENIENT
    }
}

impl World {
    fn everybody(&self) -> impl Iterator<Item = Someone> {
        self.characters.values().filter_map(|who| {
            let feet = match &who.rest {
                Some(rest) => rest.position,
                None => point_out(self.jolt.character(who.jolt).ok()?.position()),
            };
            Some(Someone { feet, height: who.height, radius: who.radius })
        })
    }

    pub(crate) fn add_free(&mut self, descs: &[BodyDesc]) -> Vec<Result<BodyId, PhysicsError>> {
        // A little smaller than they are.
        let corners = |desc: &BodyDesc| {
            let (low, high) = shape::placed(&desc.pose, shape::bounds(&desc.shape));
            (low + LENIENT / 2.0, high - LENIENT / 2.0)
        };
        let boxes: Vec<_> = descs.iter().map(corners).collect();
        let mut order: Vec<usize> = (0..descs.len()).collect();
        order.sort_by(|a, b| boxes[*a].0.x.total_cmp(&boxes[*b].0.x));
        let widest = boxes.iter().map(|(low, high)| high.x - low.x).fold(0.0, f64::max);

        // Those that may be in another one that comes before them.
        let mut close = vec![false; descs.len()];
        for (place, &a) in order.iter().enumerate() {
            let near = order[place + 1..].iter().take_while(|b| boxes[**b].0.x < boxes[a].1.x);
            for &b in near.filter(|b| overlap(&boxes[a], &boxes[**b])) {
                close[a.max(b)] |= layers::collide(descs[a].layer, descs[b].layer);
            }
        }
        let mut taken = vec![false; descs.len()];
        if descs.iter().any(|desc| layers::SOLID.contains(&desc.layer)) {
            for who in self.everybody() {
                let around = who.corners();
                let first = order.partition_point(|i| boxes[*i].0.x < around.0.x - widest);
                let near = order[first..].iter().take_while(|i| boxes[**i].0.x < around.1.x);
                for &i in near.filter(|i| overlap(&around, &boxes[**i])) {
                    let mut pieces = Vec::new();
                    each_piece(&descs[i].shape, descs[i].pose, &mut pieces);
                    taken[i] |= layers::SOLID.contains(&descs[i].layer)
                        && pieces.iter().any(|(pose, piece)| who.holds(pose, shape::bounds(piece)));
                }
            }
        }

        let mut answers = Vec::with_capacity(descs.len());
        let mut waiting = Vec::new();
        for (i, desc) in descs.iter().enumerate() {
            if close[i] {
                self.add_waiting(&mut waiting, &mut answers);
            }
            if taken[i] || self.is_blocked(desc) {
                self.add_waiting(&mut waiting, &mut answers);
                answers.push(Err(PhysicsError::NoRoom));
            } else {
                waiting.push(desc);
            }
        }
        self.add_waiting(&mut waiting, &mut answers);
        answers
    }

    fn add_waiting(&mut self, waiting: &mut Vec<&BodyDesc>, answers: &mut Vec<Result<BodyId, PhysicsError>>) {
        if !waiting.is_empty() {
            answers.extend(self.add_all(waiting));
            waiting.clear();
        }
    }

    /// Whether a body would stick in another one. What makes no sense isn't blocked, so that adding it says why.
    fn is_blocked(&self, desc: &BodyDesc) -> bool {
        // Sensors notice things, and are never in their way.
        let solid = |layer: &Layer| *layer != Layer::Sensor && layers::collide(desc.layer, *layer);
        let others: Vec<_> = layers::ALL.into_iter().filter(solid).map(layers::object_layer).collect();
        if desc.layer == Layer::Sensor {
            return false;
        }
        let mut pieces = Vec::new();
        each_piece(&desc.shape, desc.pose, &mut pieces);
        pieces.into_iter().any(|(pose, piece)| {
            let (Ok(shape), Ok(rotation)) = (shape::convert(piece, desc.kind), rotation_in(pose.rotation)) else {
                return false;
            };
            self.is_in_something(&shape, pose.position, rotation, &others)
        })
    }

    fn is_in_something(
        &self,
        shape: &oxijolt::Shape,
        position: DVec3,
        rotation: oxijolt::Quat,
        layers: &[oxijolt::ObjectLayer],
    ) -> bool {
        let query = CollideShape::new(shape, point_in(position), rotation);
        let hits = self.jolt.collide_shape(&query, &QueryFilter::new().object_layers(layers));
        hits.is_ok_and(|hits| hits.iter().any(|hit| f64::from(hit.penetration_depth) > LENIENT))
    }

    pub(crate) fn is_free_for(&self, desc: &CharacterDesc) -> Result<bool, PhysicsError> {
        Character::check(desc, desc.height)?;
        let CharacterDesc { height, radius, position: feet, .. } = *desc;
        let shape = character::capsule(height, radius)?;
        let middle = feet + DVec3::Y * height / 2.0;
        if self.is_in_something(&shape, middle, oxijolt::Quat::IDENTITY, &character::solid()) {
            return Ok(false);
        }
        let blocks = |who: Someone| {
            let aside = (who.feet - feet) * DVec3::new(1.0, 0.0, 1.0);
            aside.length() < who.radius + radius - LENIENT
                && who.feet.y < feet.y + height - LENIENT
                && feet.y < who.feet.y + who.height - LENIENT
        };
        Ok(!self.everybody().any(blocks))
    }
}
