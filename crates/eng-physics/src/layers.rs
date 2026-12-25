//! Which kinds of body touch each other.

use crate::*;
use oxijolt::{BroadPhaseLayer, CollisionLayers, ObjectLayer};

const STILL: BroadPhaseLayer = BroadPhaseLayer::NON_MOVING;
const MOVING: BroadPhaseLayer = BroadPhaseLayer::MOVING;

const ALL: [Layer; 6] = [Layer::World, Layer::Hull, Layer::Prop, Layer::Projectile, Layer::Debris, Layer::Sensor];

/// Solid things that people stand on and rays hit.
pub const SOLID: [Layer; 3] = [Layer::World, Layer::Hull, Layer::Prop];

/// Balls and splinters pass through each other, and splinters through other splinters: nobody
/// would see the difference, and a broadside makes hundreds. Sensors notice what moves about.
fn collide(a: Layer, b: Layer) -> bool {
    use Layer::*;
    match (a, b) {
        (World, World) | (Sensor, Sensor) => false,
        (Sensor, other) | (other, Sensor) => matches!(other, Hull | Prop | Projectile),
        (Projectile | Debris, Projectile | Debris) => false,
        _ => true,
    }
}

pub fn object_layer(layer: Layer) -> ObjectLayer {
    ObjectLayer::new(layer as u32)
}

pub fn table() -> CollisionLayers {
    let mut table = CollisionLayers::new(2);
    for layer in ALL {
        let added = table.add_object_layer(if layer == Layer::World { STILL } else { MOVING });
        debug_assert_eq!(added, object_layer(layer));
    }
    for (i, a) in ALL.into_iter().enumerate() {
        for b in ALL.into_iter().skip(i).filter(|b| collide(a, *b)) {
            table.enable_collision(object_layer(a), object_layer(b));
        }
    }
    table
}
