//! A stand-in with gravity and nothing else, so other crates can be built before `World` exists.

use crate::*;
use std::collections::BTreeMap;

/// Bodies fall, take forces and impulses, and pass through each other. Characters walk on air
/// and can't climb. Joints hold nothing.
/// Torques, collisions and ray casts are left out on purpose.
#[derive(Default)]
pub struct FakeWorld {
    next: u64,
    bodies: BTreeMap<BodyId, (BodyDesc, DVec3)>,
    characters: BTreeMap<CharacterId, (DVec3, f64, CharacterInput)>,
    ladders: BTreeMap<LadderId, BodyId>,
    joints: BTreeMap<JointId, JointDesc>,
}

impl FakeWorld {
    fn get(&mut self, id: BodyId) -> Result<&mut (BodyDesc, DVec3), PhysicsError> {
        self.bodies.get_mut(&id).ok_or(PhysicsError::NotFound)
    }
    fn check_joint(&mut self, desc: &JointDesc) -> Result<(), PhysicsError> {
        let [a, b] = desc.ends.map(|end| Ok(self.get(end.body)?.0.kind == BodyKind::Dynamic));
        joints::check(desc, [a?, b?])
    }
    fn next(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

impl PhysicsApi for FakeWorld {
    fn add_body(&mut self, desc: &BodyDesc) -> Result<BodyId, PhysicsError> {
        if matches!(desc.shape, Shape::FromModel) {
            return Err(PhysicsError::Invalid("FromModel must be replaced before physics sees it".into()));
        }
        let id = BodyId(self.next());
        self.bodies.insert(id, (desc.clone(), DVec3::ZERO));
        Ok(id)
    }
    fn remove_body(&mut self, id: BodyId) -> Result<Vec<JointId>, PhysicsError> {
        self.bodies.remove(&id).ok_or(PhysicsError::NotFound)?;
        self.ladders.retain(|_, body| *body != id);
        Ok(self
            .joints
            .extract_if(.., |_, joint| joint.ends.iter().any(|end| end.body == id))
            .map(|(id, _)| id)
            .collect())
    }
    fn change_body(&mut self, id: BodyId, new: &NewShape, _pieces: &[BodyId]) -> Result<Changed, PhysicsError> {
        let NewShape { shape, mass, center_of_mass } = new.clone();
        let (desc, _) = self.get(id)?;
        *desc = BodyDesc { shape, mass, center_of_mass, ..desc.clone() };
        Ok(Changed { center_of_mass: center_of_mass.unwrap_or_default(), lost_joints: Vec::new() })
    }
    fn body(&self, id: BodyId) -> Result<BodyState, PhysicsError> {
        let (desc, _) = self.bodies.get(&id).ok_or(PhysicsError::NotFound)?;
        let center = desc.pose.point_to_world(desc.center_of_mass.unwrap_or_default());
        let mass = (desc.kind == BodyKind::Dynamic).then_some(desc.mass);
        Ok(BodyState { pose: desc.pose, motion: desc.motion, center_of_mass: center, mass, asleep: false })
    }
    /// Nothing turns here.
    fn inverse_inertia(&self, id: BodyId) -> Result<DMat3, PhysicsError> {
        self.bodies.get(&id).map(|_| DMat3::ZERO).ok_or(PhysicsError::NotFound)
    }
    fn set_pose(&mut self, id: BodyId, pose: Pose) -> Result<(), PhysicsError> {
        self.get(id)?.0.pose = pose;
        Ok(())
    }
    fn set_motion(&mut self, id: BodyId, motion: Motion) -> Result<(), PhysicsError> {
        self.get(id)?.0.motion = motion;
        Ok(())
    }
    fn move_kinematic(&mut self, id: BodyId, target: Pose) -> Result<(), PhysicsError> {
        self.set_pose(id, target)
    }
    fn add_force(&mut self, id: BodyId, force: ForceAt) -> Result<(), PhysicsError> {
        self.get(id)?.1 += force.force;
        Ok(())
    }
    fn add_impulse(&mut self, id: BodyId, impulse: ForceAt) -> Result<(), PhysicsError> {
        let (desc, _) = self.get(id)?;
        if desc.kind == BodyKind::Dynamic {
            desc.motion.linear += impulse.force / desc.mass;
        }
        Ok(())
    }
    fn cast_ray(&self, _from: DVec3, _to: DVec3, _ignore: &[BodyId]) -> Option<RayHit> {
        None
    }
    fn add_ladder(&mut self, body: BodyId, desc: &LadderDesc) -> Result<LadderId, PhysicsError> {
        ladder::check(desc)?;
        self.get(body)?;
        let id = LadderId(self.next());
        self.ladders.insert(id, body);
        Ok(id)
    }
    fn remove_ladder(&mut self, id: LadderId) -> Result<(), PhysicsError> {
        self.ladders.remove(&id).map(|_| ()).ok_or(PhysicsError::NotFound)
    }
    fn move_ladder(&mut self, id: LadderId, to: BodyId) -> Result<(), PhysicsError> {
        self.get(to)?;
        *self.ladders.get_mut(&id).ok_or(PhysicsError::NotFound)? = to;
        Ok(())
    }
    fn add_joint(&mut self, desc: &JointDesc) -> Result<JointId, PhysicsError> {
        self.check_joint(desc)?;
        let id = JointId(self.next());
        self.joints.insert(id, *desc);
        Ok(id)
    }
    fn remove_joint(&mut self, id: JointId) -> Result<(), PhysicsError> {
        self.joints.remove(&id).map(|_| ()).ok_or(PhysicsError::NotFound)
    }
    fn move_joint(&mut self, id: JointId, from: BodyId, to: BodyId) -> Result<(), PhysicsError> {
        let mut desc = *self.joints.get(&id).ok_or(PhysicsError::NotFound)?;
        let end = desc.ends.iter_mut().find(|end| end.body == from).ok_or(PhysicsError::NotFound)?;
        let place = joints::seen_from(&self.body(to)?.pose, &self.body(from)?.pose, &end.place);
        *end = JointEnd { body: to, place };
        self.check_joint(&desc)?;
        self.joints.insert(id, desc);
        Ok(())
    }
    fn work_joint(&mut self, id: JointId, work: &JointWork) -> Result<(), PhysicsError> {
        let desc = self.joints.get_mut(&id).ok_or(PhysicsError::NotFound)?;
        desc.kind = joints::worked(&desc.kind, work)?;
        Ok(())
    }
    fn joint(&self, id: JointId) -> Result<JointState, PhysicsError> {
        self.joints
            .get(&id)
            .map(|desc| JointState { desc: *desc, open: 0.0, held: Held::default(), settling: false })
            .ok_or(PhysicsError::NotFound)
    }
    fn joints_moved(&self) -> &[JointId] {
        &[]
    }
    fn add_character(&mut self, desc: &CharacterDesc) -> Result<CharacterId, PhysicsError> {
        let id = CharacterId(self.next());
        self.characters.insert(id, (desc.position, desc.height, CharacterInput::default()));
        Ok(id)
    }
    fn add_character_where_free(
        &mut self,
        desc: &CharacterDesc,
        _velocity: DVec3,
    ) -> Result<CharacterId, PhysicsError> {
        self.add_character(desc)
    }
    fn remove_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.characters.remove(&id).map(|_| ()).ok_or(PhysicsError::NotFound)
    }
    fn set_character_input(&mut self, id: CharacterId, input: CharacterInput) -> Result<(), PhysicsError> {
        self.characters.get_mut(&id).ok_or(PhysicsError::NotFound)?.2 = input;
        Ok(())
    }
    fn wake_character(&mut self, id: CharacterId) -> Result<(), PhysicsError> {
        self.characters.get(&id).map(|_| ()).ok_or(PhysicsError::NotFound)
    }
    fn character(&self, id: CharacterId) -> Result<CharacterState, PhysicsError> {
        let (position, height, input) = self.characters.get(&id).ok_or(PhysicsError::NotFound)?;
        let height =
            input.height.filter(|h| h.is_finite()).map_or(*height, |wanted| wanted.clamp(height / 3.0, *height));
        Ok(CharacterState {
            position: *position,
            velocity: input.walk,
            ground: None,
            grounded: true,
            ladder: None,
            height,
            stride: Stride::default(),
            resting: false,
        })
    }
    fn step(&mut self) -> Result<(), PhysicsError> {
        for (desc, force) in self.bodies.values_mut() {
            if desc.kind == BodyKind::Dynamic {
                desc.motion.linear += (*force / desc.mass - DVec3::Y * GRAVITY) * DT;
                desc.pose.position += desc.motion.linear * DT;
            }
            *force = DVec3::ZERO;
        }
        for (position, _, input) in self.characters.values_mut() {
            *position += input.walk * DT;
        }
        Ok(())
    }
    fn contacts(&self) -> &[Contact] {
        &[]
    }
}
