use crate::*;

/// Jolt behind [`PhysicsApi`]. Built in task P1; until then every call reports that.
#[derive(Default)]
pub struct World {}

impl World {
    pub fn new() -> Self {
        Self::default()
    }
}

fn todo() -> PhysicsError {
    PhysicsError::Invalid("eng_physics::World is not built yet (task P1); use fake::FakeWorld".into())
}

impl PhysicsApi for World {
    fn add_body(&mut self, _desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        Err(todo())
    }
    fn remove_body(&mut self, _id: BodyId) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn body(&self, _id: BodyId) -> Result<BodyState, PhysicsError> {
        Err(todo())
    }
    fn set_pose(&mut self, _id: BodyId, _pose: Pose) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn set_motion(&mut self, _id: BodyId, _motion: Motion) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn move_kinematic(&mut self, _id: BodyId, _target: Pose) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn add_force(&mut self, _id: BodyId, _force: ForceAt) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn add_impulse(&mut self, _id: BodyId, _impulse: ForceAt) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn cast_ray(&self, _from: DVec3, _to: DVec3, _ignore: &[BodyId]) -> Option<RayHit> {
        None
    }
    fn add_character(&mut self, _desc: &CharacterDesc) -> Result<CharacterId, PhysicsError> {
        Err(todo())
    }
    fn remove_character(&mut self, _id: CharacterId) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn set_character_input(&mut self, _id: CharacterId, _input: CharacterInput) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn character(&self, _id: CharacterId) -> Result<CharacterState, PhysicsError> {
        Err(todo())
    }
    fn step(&mut self) -> Result<(), PhysicsError> {
        Err(todo())
    }
    fn contacts(&self) -> &[Contact] {
        &[]
    }
}
