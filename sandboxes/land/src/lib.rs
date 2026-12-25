//! Rolling ground, a house to walk into and a few crates. Everything here is physics; `main.rs` draws it.

use eng_core::*;
use eng_physics::*;

/// Top of the floor. The ground around the house is at 0, so the doorway is one step up.
pub const FLOOR: f64 = 0.2;
/// Half the outside of the house, metres. The door is in the middle of the +Z side.
pub const HOUSE: DVec3 = DVec3::new(4.0, 1.6, 3.0);
/// Half the width of the doorway, and its height above the floor.
pub const DOOR: (f64, f64) = (0.55, 2.1);
const WALL: f64 = 0.125;

/// 200 m x 200 m of hills in cells of 1 m, level around the house.
pub fn ground() -> HeightGround {
    HeightGround::from_fn(201, 1.0, |x, z| {
        let hills = 3.0 * (x / 17.0 + 0.6).sin() * (z / 21.0).cos() + 0.5 * (x / 5.0 - z / 7.0).sin() + 1.0;
        let out = ((x.hypot(z) - 8.0) / 14.0).clamp(0.0, 1.0);
        hills * out * out * (3.0 - 2.0 * out)
    })
}

/// Floor, walls with a doorway, and a flat roof, as one body.
pub fn house() -> Shape {
    let DVec3 { x, y, z } = HOUSE;
    let (door, door_height) = DOOR;
    let top = FLOOR + 2.0 * y;
    let part = |low: [f64; 3], high: [f64; 3]| {
        let (low, high) = (DVec3::from(low), DVec3::from(high));
        let pose = Pose { position: (low + high) / 2.0, ..Pose::IDENTITY };
        (pose, Shape::Box { half: ((high - low) / 2.0).as_vec3() })
    };
    let wall = 2.0 * WALL;
    Shape::Compound {
        parts: vec![
            part([-x, -0.5, -z], [x, FLOOR, z]),
            part([-x, FLOOR, -z], [-x + wall, top, z]),
            part([x - wall, FLOOR, -z], [x, top, z]),
            part([-x, FLOOR, -z], [x, top, -z + wall]),
            part([-x, FLOOR, z - wall], [-door, top, z]),
            part([door, FLOOR, z - wall], [x, top, z]),
            part([-door, FLOOR + door_height, z - wall], [door, top, z]),
            part([-x - 0.3, top, -z - 0.3], [x + 0.3, top + 0.2, z + 0.3]),
        ],
    }
}

fn body(kind: BodyKind, layer: Layer, shape: Shape, position: DVec3, mass: f64) -> BodyDesc {
    BodyDesc {
        kind,
        layer,
        shape,
        pose: Pose { position, ..Pose::IDENTITY },
        motion: Motion::default(),
        mass,
        center_of_mass: None,
        friction: 0.8,
        restitution: 0.0,
        continuous: false,
    }
}

/// The scene in motion: one person who follows a path, and where everything is.
pub struct Land {
    pub world: World,
    pub ground: HeightGround,
    /// Bodies in the order of [`Land::shapes`].
    pub bodies: Vec<BodyId>,
    pub shapes: Vec<Shape>,
    pub person: CharacterId,
    path: Vec<DVec3>,
}

impl Land {
    /// `start` and `path` are places on the map; their heights don't matter.
    pub fn new(start: DVec3, path: &[DVec3]) -> Result<Self, PhysicsError> {
        let ground = ground();
        let on = |x: f64, z: f64| DVec3::new(x, ground.height(x, z).unwrap_or(0.0), z);
        let crate_shape = || Shape::Box { half: Vec3::splat(0.4) };
        let mut descs = vec![
            body(BodyKind::Static, Layer::World, Shape::Ground(ground.clone()), DVec3::ZERO, 0.0),
            body(BodyKind::Static, Layer::World, house(), DVec3::ZERO, 0.0),
        ];
        for (x, z, up) in [(2.4, 5.2, 0.4), (3.3, 5.3, 0.4), (2.8, 5.2, 1.25), (-9.0, 14.0, 0.8)] {
            let place = on(x, z) + DVec3::Y * up;
            descs.push(body(BodyKind::Dynamic, Layer::Prop, crate_shape(), place, 20.0));
        }
        let mut world = World::new();
        let bodies = descs.iter().map(|d| world.add_body(d)).collect::<Result<_, _>>()?;
        let position = on(start.x, start.z) + DVec3::Y * 0.05;
        let person = world.add_character(&CharacterDesc { height: 1.8, radius: 0.3, mass: 80.0, position })?;
        let shapes = descs.into_iter().map(|d| d.shape).collect();
        let mut path = path.to_vec();
        path.reverse();
        Ok(Self { world, ground, bodies, shapes, person, path })
    }

    /// One step: walks at 1.5 m/s towards the next place on the path, and stops after the last.
    pub fn step(&mut self) -> Result<(), PhysicsError> {
        let flat = |v: DVec3| DVec3::new(v.x, 0.0, v.z);
        let here = flat(self.world.character(self.person)?.position);
        while self.path.last().is_some_and(|next| here.distance(flat(*next)) < 0.1) {
            self.path.pop();
        }
        let walk = self.path.last().map_or(DVec3::ZERO, |next| (flat(*next) - here).normalize_or_zero() * 1.5);
        self.world.set_character_input(self.person, CharacterInput { walk, ..Default::default() })?;
        self.world.step()
    }

    pub fn arrived(&self) -> bool {
        self.path.is_empty()
    }
}
