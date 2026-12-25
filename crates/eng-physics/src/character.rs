//! People, on Jolt's `CharacterVirtual`. Basic until task P2.

use crate::units::*;
use crate::*;
use oxijolt::{CharacterSettings, ExtendedUpdateSettings, PhysicsWorld, Quat, QueryFilter};

/// Upward speed of a jump, m/s: about 0.45 m high.
const JUMP_SPEED: f64 = 3.0;

/// The hardest push against a loose thing, newtons. Enough to slide one crate, not a stack.
const STRENGTH: f64 = 300.0;

pub struct Character {
    jolt: oxijolt::CharacterId,
    pub input: CharacterInput,
}

fn solid() -> [oxijolt::ObjectLayer; 3] {
    layers::SOLID.map(layers::object_layer)
}

impl Character {
    pub fn new(world: &mut PhysicsWorld, desc: &CharacterDesc) -> Result<Self, PhysicsError> {
        let settings = CharacterSettings::humanoid(desc.height as f32, desc.radius as f32)
            .map_err(invalid)?
            .mass(mass_in(desc.mass))
            .max_strength(mass_in(STRENGTH));
        let jolt = world.create_character(&settings, point_in(desc.position), Quat::IDENTITY).map_err(invalid)?;
        world.refresh_character_contacts(jolt, &QueryFilter::new().object_layers(&solid())).map_err(invalid)?;
        Ok(Self { jolt, input: CharacterInput::default() })
    }

    pub fn remove(self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        world.remove_character(self.jolt).map_err(invalid)
    }

    pub fn step(&mut self, world: &mut PhysicsWorld) -> Result<(), PhysicsError> {
        let gravity = -DVec3::Y * GRAVITY;
        world.character_mut(self.jolt).map_err(invalid)?.update_ground_velocity();
        let me = world.character(self.jolt).map_err(invalid)?;
        let falling = vec_out(me.linear_velocity()).y;
        let ground = vec_out(me.ground_velocity());
        let mut velocity = if me.ground_state() == oxijolt::GroundState::OnGround {
            let jump = if self.input.jump { JUMP_SPEED } else { 0.0 };
            ground + self.input.walk + DVec3::Y * jump
        } else {
            self.input.walk + DVec3::Y * falling
        };
        velocity += gravity * DT;
        world.character_mut(self.jolt).map_err(invalid)?.set_linear_velocity(vec_in(velocity)).map_err(invalid)?;
        let filter = solid();
        let filter = QueryFilter::new().object_layers(&filter);
        world
            .update_character(self.jolt, DT as f32, vec_in(gravity), &ExtendedUpdateSettings::default(), &filter)
            .map_err(invalid)
    }

    pub fn state(&self, world: &PhysicsWorld) -> Result<CharacterState, PhysicsError> {
        let me = world.character(self.jolt).map_err(invalid)?;
        let ground = me.ground_body().and_then(|id| world.body(id).ok()).map(|b| BodyId(b.user_data()));
        Ok(CharacterState {
            position: point_out(me.position()),
            velocity: vec_out(me.linear_velocity()),
            ground,
            grounded: me.ground_state() == oxijolt::GroundState::OnGround,
        })
    }
}
