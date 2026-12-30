//! What hangs together: gates, wheels, things on ropes.
//!
//! A joint is described on each of its two bodies, never by where they happen to be, so it can be made again at any time
//! without moving. Bodies that are joined without touching form a group, with one table that says which pairs pass through
//! each other. See `docs/specs/JOINTS.md`.

use crate::contacts::COLLISION_STEPS;
use crate::units::*;
use crate::world::World;
use crate::*;
use oxijolt::{
    AnyConstraintId, CollideShape, CollisionGroup, ConstraintError, ConstraintSpace, DistanceConstraintSettings,
    DistanceRange, FixedConstraintSettings, GroupFilterTable, GroupFilterTableBuilder, HeldImpulse, HingeConstraint,
    HingeConstraintSettings, MotorSettings, MotorState, PointConstraintSettings, QueryFilter, SpringSettings,
    StepReport,
};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

/// So many bodies fit in a group, because its table takes no more.
const MOST_IN_GROUP: usize = GroupFilterTable::MAX_SUB_GROUPS as usize;
/// Jolt refuses a joint far outside a body, where the least pull would whirl it round. This is that limit less a
/// thousandth, or rounding could make a loaded world refuse what the saved one took.
const FARTHEST_OUT: f64 = oxijolt::limits::MAX_LEVER_ARM_RATIO as f64 * 0.999;
/// Seconds. The stiffness of a rope times this is its damping.
const ROPE_DAMPING: f64 = 0.02;
/// A drive that holds a place gets there like a spring that would swing twice a second without its damping, 1/s.
const PLACE_PACE: f64 = 2.0 * std::f64::consts::TAU;
/// And however far out they hang, both things' own weights together pull it no more than this far aside, radians.
const PLACE_GIVES: f64 = 0.005;

/// The joints of a world, and Jolt's name for each.
#[derive(Default)]
pub struct Joints {
    list: BTreeMap<JointId, Joint>,
    /// How many have a strength.
    strong: usize,
    /// Those of each body that has any.
    of: BTreeMap<BodyId, BTreeSet<JointId>>,
    /// Bodies whose group has to be made again before the next step.
    stale: BTreeSet<BodyId>,
    /// Those that were made since the last step.
    fresh: BTreeSet<JointId>,
    /// Those that could move in it.
    moved: Vec<JointId>,
    /// How many joints keep their two bodies from touching.
    apart: usize,
}

/// What a save has of how joints settle.
pub(crate) struct Settling {
    /// For how many more steps.
    pub settling: BTreeMap<JointId, u8>,
    /// How many more steps they read too much than not.
    pub over: BTreeMap<JointId, u8>,
    /// Those made since the last step.
    pub fresh: BTreeSet<JointId>,
}

struct Joint {
    jolt: AnyConstraintId,
    desc: JointDesc,
    held: Held,
    /// For so many more steps with it, what it reads may be far too much.
    settling: u8,
    /// So many more steps it read too much for its strength than not. Making joints anew never takes any off, or something
    /// that is remade over and over would never break.
    over: u8,
}

/// For so many steps after a joint was made, and it may be over its strength for no more than this many. A row of six needs about 80 until its joints read their load within a tenth.
const SETTLING: u8 = 90;

/// What is joined anew can't break a joint that bears so many times its weight, and its weight times how far it is away.
const SMALL: f64 = 10.0;

/// What lies on something is no farther from the box around it, metres. What people bump with hovers 20 mm over their feet.
const NEAR: f64 = 0.05;

/// What still hangs together without the joints that were just made.
#[derive(Default)]
struct Part {
    mass: f64,
    /// Whether it hangs on something that nothing can push.
    held: bool,
    joints: BTreeSet<JointId>,
}

/// The first of all that hang together with this one.
fn first_of(before: &mut [usize], mut at: usize) -> usize {
    while before[at] != at {
        before[at] = before[before[at]];
        at = before[at];
    }
    at
}

impl JointKind {
    /// What it is after this order.
    pub fn worked(&self, work: &JointWork) -> Result<Self, PhysicsError> {
        worked(self, work)
    }
}

impl JointDesc {
    /// Whether it could be made, as far as that doesn't depend on its two bodies. `loose` says which of them can be pushed.
    pub fn check(&self, loose: [bool; 2]) -> Result<(), PhysicsError> {
        check(self, loose)
    }

    fn bodies(&self) -> [BodyId; 2] {
        self.ends.map(|end| end.body)
    }

    fn other(&self, body: BodyId) -> BodyId {
        let [a, b] = self.bodies();
        if a == body { b } else { a }
    }
}

impl JointEnd {
    /// The two ends of a joint at a place given in the space of the first body, for two bodies that stand like this.
    /// `axis`, in the same space, is the line a hinge turns about.
    pub fn both(a: (BodyId, Pose), b: (BodyId, Pose), at: DVec3, axis: DVec3) -> [Self; 2] {
        let turned = DQuat::from_rotation_arc(DVec3::X, axis.try_normalize().unwrap_or(DVec3::X));
        let place = Pose { position: at, rotation: turned };
        [Self { body: a.0, place }, Self { body: b.0, place: seen_from(&b.1, &a.1, &place) }]
    }
}

/// A place on a body that stands at `from`, in the space of one that stands at `to`.
pub fn seen_from(to: &Pose, from: &Pose, place: &Pose) -> Pose {
    Pose {
        position: to.point_to_local(from.point_to_world(place.position)),
        rotation: (to.rotation.inverse() * from.rotation * place.rotation).normalize(),
    }
}

/// Everything that can be wrong with a joint, except that it sits too far from a body. `loose` tells which ends can be
/// pushed.
pub fn check(desc: &JointDesc, loose: [bool; 2]) -> Result<(), PhysicsError> {
    let wrong = |why: &str| Err(invalid(format!("not a joint: {why}")));
    if desc.ends[0].body == desc.ends[1].body {
        return wrong("both ends are the same body");
    }
    if loose == [false, false] {
        return wrong("neither end can be pushed");
    }
    for JointEnd { place, .. } in &desc.ends {
        // Also catches what isn't a number.
        if place.position.abs().max_element() > oxijolt::limits::MAX_SHAPE_EXTENT.into() || !place.position.is_finite()
        {
            return wrong("it is too far from its body");
        }
        rotation_in(place.rotation)?;
    }
    check_kind(&desc.kind)?;
    let Some(Strength { pull, bend }) = desc.strength else { return Ok(()) };
    let strong = |most: f64| most > 0.0 && most.is_finite();
    if !(strong(pull) && bend.is_none_or(strong)) {
        return wrong("it breaks at once");
    }
    if bend.is_some() && matches!(desc.kind, JointKind::Rope { .. }) {
        return wrong("a rope can't be bent");
    }
    Ok(())
}

fn check_kind(kind: &JointKind) -> Result<(), PhysicsError> {
    let wrong = |why: String| Err(invalid(format!("not a joint: {why}")));
    let some = |x: f64| (0.0..1e30).contains(&x);
    match *kind {
        JointKind::Hinge { limits, grip, drive, effort } => {
            if let Some((least, most)) = limits
                && !((-PI..=0.0).contains(&least) && (0.0..=PI).contains(&most) && least < most)
            {
                return wrong(format!(
                    "it can't turn from {:.1} to {:.1} degrees: 0 has to be between, and 180 is most",
                    least.to_degrees(),
                    most.to_degrees()
                ));
            }
            if !some(grip) || !some(effort) {
                return wrong(format!("a grip of {grip} N m, an effort of {effort} N m"));
            }
            let fits = match drive {
                Drive::Off => true,
                Drive::Speed(speed) => speed.abs() <= oxijolt::limits::MAX_ANGULAR_VELOCITY.into(),
                Drive::Place(angle) => angle.abs() <= PI,
            };
            if fits { Ok(()) } else { wrong(format!("nothing turns like {drive:?}")) }
        }
        JointKind::Rope { longest, gives } => {
            let long = longest > 0.0 && longest <= oxijolt::limits::MAX_SHAPE_EXTENT.into();
            if long && some(gives) {
                Ok(())
            } else {
                wrong(format!("a rope of {longest} m that gives {gives} of its length"))
            }
        }
        JointKind::Ball | JointKind::Fixed => Ok(()),
    }
}

/// What a joint is after this order.
pub fn worked(kind: &JointKind, work: &JointWork) -> Result<JointKind, PhysicsError> {
    let JointKind::Hinge { limits, grip, drive, effort } = *kind else {
        return Err(invalid("only a hinge can be worked"));
    };
    let kind = JointKind::Hinge {
        limits,
        grip: work.grip.unwrap_or(grip),
        drive: work.drive.unwrap_or(drive),
        effort: work.effort.unwrap_or(effort),
    };
    check_kind(&kind)?;
    Ok(kind)
}

/// Newtons or newton metres.
fn force(amount: f64) -> f32 {
    (amount / KG_PER_UNIT) as f32
}

fn drive_it(hinge: &mut oxijolt::ConstraintMut<'_, HingeConstraint>, drive: Drive) -> Result<(), ConstraintError> {
    let state = match drive {
        Drive::Off => MotorState::Off,
        Drive::Speed(speed) => {
            hinge.set_target_angular_velocity(speed as f32)?;
            MotorState::Velocity
        }
        Drive::Place(angle) => {
            // Half a turn is a hair more than that in single precision.
            hinge.set_target_angle((angle as f32).clamp(-std::f32::consts::PI, std::f32::consts::PI))?;
            MotorState::Position
        }
    };
    hinge.set_motor_state(state);
    Ok(())
}

impl World {
    /// The drive of a hinge between these two. Jolt's own springs only know how hard a body is to turn about its middle,
    /// and a lid that hangs far out would droop.
    fn motor(&self, ends: &[JointEnd; 2], drive: Drive, effort: f64) -> Result<MotorSettings, PhysicsError> {
        let most = force(effort);
        let motor = MotorSettings::default().torque_limits(-most, most);
        if !matches!(drive, Drive::Place(_)) {
            return Ok(motor);
        }
        let (mut gives, mut weight) = (0.0, 0.0);
        for JointEnd { body, place } in ends {
            let body = self.bodies.get(body).ok_or(PhysicsError::NotFound)?;
            if body.desc.kind != BodyKind::Dynamic {
                continue;
            }
            let axis = (place.rotation * DVec3::X).normalize();
            let aside = (place.position - body.center).reject_from_normalized(axis).length();
            let mass = body.desc.mass;
            gives += 1.0 / (mass * (axis.dot(body.inertia * axis) + aside * aside));
            weight += mass * GRAVITY * aside;
        }
        let stiffness = PLACE_PACE * PLACE_PACE / gives + weight / PLACE_GIVES;
        // However stiff it is, it takes the same time to get there.
        let damping = stiffness * 2.0 / PLACE_PACE;
        Ok(motor.spring(SpringSettings::StiffnessAndDamping { stiffness: force(stiffness), damping: force(damping) }))
    }

    /// Makes it in Jolt, which wakes both bodies. If it is refused, nothing has changed.
    fn tie(&mut self, desc: &JointDesc) -> Result<AnyConstraintId, PhysicsError> {
        let mut bodies = Vec::with_capacity(2);
        let mut frames = Vec::with_capacity(2);
        for JointEnd { body, place } in &desc.ends {
            let body = self.bodies.get(body).ok_or(PhysicsError::NotFound)?;
            bodies.push(body.jolt);
            // Jolt counts from the centre of mass.
            frames.push((
                point_in(place.position - body.center),
                vec_in((place.rotation * DVec3::X).normalize()),
                vec_in((place.rotation * DVec3::Y).normalize()),
            ));
        }
        let ([a, b], [(p, x, y), (q, u, v)]) = ([bodies[0], bodies[1]], [frames[0], frames[1]]);
        let own = ConstraintSpace::LocalToBodyCom;
        let made = match desc.kind {
            JointKind::Hinge { limits, grip, drive, effort } => {
                let mut settings = HingeConstraintSettings::new(p, x, y)
                    .space(own)
                    .frame1(p, x, y)
                    .frame2(q, u, v)
                    .max_friction_torque(force(grip))
                    .motor(self.motor(&desc.ends, drive, effort)?);
                if let Some((least, most)) = limits {
                    let half = std::f32::consts::PI;
                    settings = settings.limits((least as f32).max(-half), (most as f32).min(half));
                }
                let id = self.jolt.create_constraint(a, b, &settings).map_err(invalid)?;
                if drive != Drive::Off {
                    drive_it(&mut self.jolt.constraint_mut(id).map_err(invalid)?, drive).map_err(invalid)?;
                }
                id.into()
            }
            JointKind::Ball => {
                let settings = PointConstraintSettings::new(p).space(own).point1(p).point2(q);
                self.jolt.create_constraint(a, b, &settings).map_err(invalid)?.into()
            }
            JointKind::Fixed => {
                let settings = FixedConstraintSettings::new(p, x, y).space(own).frame1(p, x, y).frame2(q, u, v);
                self.jolt.create_constraint(a, b, &settings).map_err(invalid)?.into()
            }
            JointKind::Rope { longest, gives } => {
                let range = DistanceRange::Range { min: 0.0, max: longest as f32 };
                let mut settings = DistanceConstraintSettings::new(p, q).space(own).range(range);
                if let Some(Strength { pull, .. }) = desc.strength.filter(|_| gives > 0.0) {
                    let stiffness = pull / (gives * longest);
                    settings = settings.limits_spring(SpringSettings::StiffnessAndDamping {
                        stiffness: force(stiffness),
                        damping: force(stiffness * ROPE_DAMPING),
                    });
                }
                self.jolt.create_constraint(a, b, &settings).map_err(invalid)?.into()
            }
        };
        Ok(made)
    }

    fn untie(&mut self, jolt: AnyConstraintId) -> Result<(), PhysicsError> {
        self.jolt.remove_constraint(jolt).map_err(invalid)
    }

    /// Whether it sits too far from the middle of a body for its size. Loading only asks Jolt.
    fn check_reach(&self, desc: &JointDesc) -> Result<(), PhysicsError> {
        for JointEnd { body: id, place } in &desc.ends {
            let body = self.bodies.get(id).ok_or(PhysicsError::NotFound)?;
            if body.desc.kind == BodyKind::Dynamic {
                let out = self.body(*id)?.pose.rotation * (place.position - body.center);
                let gives = self.inverse_inertia(*id)?;
                let trace = gives.x_axis.x + gives.y_axis.y + gives.z_axis.z;
                let ratio = (out.length_squared() * trace - out.dot(gives * out)) * body.desc.mass;
                if ratio.is_nan() || ratio > FARTHEST_OUT {
                    return Err(PhysicsError::NotNow("it would be too far from its body".into()));
                }
            }
        }
        Ok(())
    }

    fn can_be_pushed(&self, id: BodyId) -> Result<bool, PhysicsError> {
        Ok(self.bodies.get(&id).ok_or(PhysicsError::NotFound)?.desc.kind == BodyKind::Dynamic)
    }

    /// Takes note of a joint that Jolt has now.
    fn list_joint(&mut self, id: JointId, joint: Joint) {
        for body in joint.desc.bodies() {
            self.joints.of.entry(body).or_default().insert(id);
        }
        if !joint.desc.touch {
            self.joints.apart += 1;
            self.joints.stale.extend(joint.desc.bodies());
        }
        self.joints.strong += usize::from(joint.desc.strength.is_some());
        self.joints.list.insert(id, joint);
    }

    fn unlist_joint(&mut self, id: JointId) -> Option<Joint> {
        let joint = self.joints.list.remove(&id)?;
        self.joints.strong -= usize::from(joint.desc.strength.is_some());
        self.joints.fresh.remove(&id);
        for body in joint.desc.bodies() {
            if let Some(ids) = self.joints.of.get_mut(&body) {
                ids.remove(&id);
                if ids.is_empty() {
                    self.joints.of.remove(&body);
                }
            }
        }
        if !joint.desc.touch {
            self.joints.apart -= 1;
            self.joints.stale.extend(joint.desc.bodies());
        }
        Some(joint)
    }

    fn joints_on(&self, body: BodyId) -> Vec<JointId> {
        self.joints.of.get(&body).into_iter().flatten().copied().collect()
    }

    /// Wakes whoever hangs on a body that was put somewhere else.
    pub(crate) fn wake_joined(&mut self, body: BodyId) -> Result<(), PhysicsError> {
        for id in self.joined_to(body).collect::<Vec<_>>() {
            if self.can_be_pushed(id)? {
                self.get_mut(id)?.activate();
            }
        }
        Ok(())
    }

    /// Who hangs on this body.
    pub(crate) fn joined_to(&self, body: BodyId) -> impl Iterator<Item = BodyId> {
        self.joints.of.get(&body).into_iter().flatten().map(move |id| self.joints.list[id].desc.other(body))
    }

    /// Everybody in the same group as one of these, themselves included. One joint may be left out.
    fn group(&self, of: &[BodyId], without: Option<JointId>) -> BTreeSet<BodyId> {
        let mut group: BTreeSet<BodyId> = of.iter().copied().collect();
        let mut open: Vec<_> = group.iter().copied().collect();
        while let Some(body) = open.pop() {
            for id in self.joints.of.get(&body).into_iter().flatten().filter(|id| Some(**id) != without) {
                let desc = &self.joints.list[id].desc;
                let other = desc.other(body);
                if !desc.touch && group.insert(other) {
                    open.push(other);
                }
            }
        }
        group
    }

    fn check_group(&self, desc: &JointDesc, without: Option<JointId>) -> Result<(), PhysicsError> {
        // It takes at least so many joints to hold so many bodies together.
        if desc.touch || self.joints.apart + 1 < MOST_IN_GROUP {
            return Ok(());
        }
        if self.group(&desc.bodies(), without).len() > MOST_IN_GROUP {
            return Err(PhysicsError::NoRoom);
        }
        Ok(())
    }

    /// Tells Jolt who passes through whom, where that has changed. It wakes nobody: whoever's joint came or went is awake
    /// already, and nobody else begins or stops to push.
    pub(crate) fn renew_groups(&mut self) -> Result<(), PhysicsError> {
        let mut stale = std::mem::take(&mut self.joints.stale);
        while let Some(first) = stale.pop_first() {
            if !self.bodies.contains_key(&first) {
                continue;
            }
            let group = self.group(&[first], None);
            stale.retain(|id| !group.contains(id));
            if group.len() == 1 {
                self.get_mut(first)?.set_collision_group_quietly(None).map_err(invalid)?;
                continue;
            }
            let places: BTreeMap<BodyId, u32> = group.iter().copied().zip(0..).collect();
            let mut table = GroupFilterTableBuilder::new(places.len() as u32).map_err(invalid)?;
            for (body, place) in &places {
                for id in &self.joints.of[body] {
                    let desc = &self.joints.list[id].desc;
                    // Each joint once.
                    if !desc.touch && desc.bodies()[0] == *body {
                        table.disable_collision(*place, places[&desc.bodies()[1]]).map_err(invalid)?;
                    }
                }
            }
            let table = table.build();
            // No two groups have the same body in them.
            let number = group.iter().map(|id| self.bodies[id].jolt.index()).min().unwrap_or_default();
            for (body, place) in places {
                let group = CollisionGroup::new(&table, number, place).map_err(invalid)?;
                self.get_mut(body)?.set_collision_group_quietly(Some(&group)).map_err(invalid)?;
            }
        }
        Ok(())
    }

    /// Takes off all joints of bodies that go, which wakes whatever hung on them.
    pub(crate) fn let_go(&mut self, going: &[BodyId]) -> Result<Vec<JointId>, PhysicsError> {
        let lost: BTreeSet<JointId> = going.iter().flat_map(|body| self.joints_on(*body)).collect();
        for id in &lost {
            self.drop_joint(*id)?;
        }
        Ok(lost.into_iter().collect())
    }

    pub(crate) fn drop_joint(&mut self, id: JointId) -> Result<(), PhysicsError> {
        let jolt = self.joints.list.get(&id).ok_or(PhysicsError::NotFound)?.jolt;
        self.untie(jolt)?;
        self.unlist_joint(id);
        Ok(())
    }

    fn sleepers(&self, of: &BTreeSet<BodyId>) -> Vec<BodyId> {
        let asleep = |id: &BodyId| {
            let body = self.bodies.get(id)?;
            (body.desc.kind != BodyKind::Static && !self.jolt.body(body.jolt).ok()?.is_active()).then_some(*id)
        };
        of.iter().filter_map(asleep).collect()
    }

    fn put_to_sleep(&mut self, ids: impl IntoIterator<Item = BodyId>) -> Result<(), PhysicsError> {
        ids.into_iter().try_for_each(|id| self.get_mut(id)?.deactivate().map_err(invalid))
    }

    /// Changes a body in a way that Jolt refuses while something hangs on it: takes the joints off and makes them again.
    /// Whoever slept sleeps on, unless `change` wakes them. Returns the joints that can't be made again.
    pub(crate) fn without_joints(
        &mut self,
        body: BodyId,
        change: impl FnOnce(&mut Self) -> Result<(), PhysicsError>,
    ) -> Result<Vec<JointId>, PhysicsError> {
        let ids = self.joints_on(body);
        if ids.is_empty() {
            return change(self).map(|()| Vec::new());
        }
        let ends: BTreeSet<BodyId> = self.joined_to(body).chain([body]).collect();
        let asleep = self.sleepers(&ends);
        for id in &ids {
            self.untie(self.joints.list[id].jolt)?;
        }
        self.put_to_sleep(asleep)?;
        let changed = change(self);
        let asleep = self.sleepers(&ends);
        let mut lost = Vec::new();
        for id in ids {
            let desc = self.joints.list[&id].desc;
            match self.check_reach(&desc).and_then(|()| self.tie(&desc)) {
                Ok(jolt) => {
                    let joint = self.joints.list.get_mut(&id).expect("it was there just now");
                    joint.jolt = jolt;
                    self.joints.fresh.insert(id);
                }
                Err(_) => {
                    self.unlist_joint(id);
                    lost.push((id, desc.bodies()));
                }
            }
        }
        // Whoever lost a joint may fall now.
        let awake: BTreeSet<BodyId> = lost.iter().flat_map(|(_, bodies)| *bodies).collect();
        self.put_to_sleep(asleep.into_iter().filter(|id| !awake.contains(id)))?;
        for id in awake {
            self.get_mut(id)?.activate();
        }
        changed.map(|()| lost.into_iter().map(|(id, _)| id).collect())
    }

    /// All joints in the order in which Jolt has them, which its results depend on. An error if it has others than we do.
    pub(crate) fn joints_in_order(&self) -> Result<Vec<(JointId, JointDesc)>, PhysicsError> {
        let ours: BTreeMap<AnyConstraintId, JointId> = self.joints.list.iter().map(|(id, j)| (j.jolt, *id)).collect();
        let order = self.jolt.constraint_ids_in_jolt_order().unwrap_or_default();
        let found: Vec<_> = order.iter().filter_map(|jolt| ours.get(jolt)).collect();
        if found.len() != self.jolt.constraint_count() as usize
            || found.len() != ours.len()
            || order.len() != ours.len()
        {
            return Err(invalid("physics has lost count of its joints, so this world can't be saved or loaded"));
        }
        Ok(found.into_iter().map(|id| (*id, self.joints.list[id].desc)).collect())
    }

    /// How hard they held, for a save. Those that didn't are left out, and so are numbers that no
    /// text can hold, or there would be no save at all.
    pub(crate) fn held(&self) -> BTreeMap<JointId, Held> {
        let held = self.joints.list.iter().map(|(id, joint)| (*id, joint.held));
        let finite = |held: &Held| held.pull.is_finite() && held.bend.is_finite() && held.on_second.is_finite();
        held.filter(|(_, held)| *held != Held::default() && finite(held)).collect()
    }

    /// Wakes whatever hangs together with those awake, and returns them all. Jolt would do so too, but only one joint further
    /// in each collision step. Meanwhile the rest of a row would hang on nothing and swing, and its joints would read
    /// twice their load.
    pub(crate) fn wake_together(&mut self, mut awake: Vec<BodyId>) -> Result<Vec<BodyId>, PhysicsError> {
        if self.joints.list.is_empty() {
            return Ok(awake);
        }
        let mut open: Vec<_> = awake.iter().copied().filter(|id| self.joints.of.contains_key(id)).collect();
        while let Some(body) = open.pop() {
            for other in self.joined_to(body).collect::<Vec<_>>() {
                if self.can_be_pushed(other)? && !self.jolt.body(self.bodies[&other].jolt).map_err(invalid)?.is_active()
                {
                    self.get_mut(other)?.activate();
                    open.push(other);
                    awake.push(other);
                }
            }
        }
        awake.sort_unstable();
        Ok(awake)
    }

    /// Where a joint was made, what hangs together with it settles anew: Jolt has to find out again how the load is
    /// shared, and until then the joints of a long row read up to twice theirs.
    ///
    /// But all that can shift is the weight of what hangs loose there. The biggest part, or the one that is held from
    /// outside, stays as it is. Its joints for which that weight is [`SMALL`] get no patience, unless they share a load with
    /// others: two close together turn a little weight far out into a strong pull.
    pub(crate) fn settle_together(&mut self) -> Result<(), PhysicsError> {
        let fresh = std::mem::take(&mut self.joints.fresh);
        let mut part_of = BTreeMap::new();
        let mut parts: Vec<Part> = vec![];
        for id in &fresh {
            for end in self.joints.list[id].desc.bodies() {
                if !part_of.contains_key(&end) && self.can_be_pushed(end)? {
                    parts.push(self.part(end, parts.len(), &fresh, &mut part_of)?);
                }
            }
        }
        // Which parts the new joints bring together. Each points at one before it, or at itself.
        let mut before: Vec<usize> = (0..parts.len()).collect();
        // Those that a new joint holds from outside, or joins to themselves. There nobody can say what is loose.
        let mut unclear = BTreeSet::new();
        for id in &fresh {
            match self.joints.list[id].desc.bodies().map(|end| part_of.get(&end).copied()) {
                [Some(a), Some(b)] if a == b => _ = unclear.insert(a),
                [Some(a), Some(b)] => {
                    let [a, b] = [a, b].map(|part| first_of(&mut before, part));
                    before[a.max(b)] = a.min(b);
                }
                [Some(a), None] | [None, Some(a)] => _ = unclear.insert(a),
                [None, None] => {}
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for part in 0..parts.len() {
            groups.entry(first_of(&mut before, part)).or_default().push(part);
        }
        for here in groups.into_values() {
            let held: Vec<usize> = here.iter().copied().filter(|part| parts[*part].held).collect();
            // The one that stays as it is, if anybody can say.
            let stays = match held[..] {
                _ if here.iter().any(|part| unclear.contains(part)) => None,
                [] => here.iter().copied().reduce(|a, b| if parts[b].mass > parts[a].mass { b } else { a }),
                [one] => Some(one),
                _ => None,
            };
            let alone = stays.map_or_else(Default::default, |part| self.alone(&parts[part], &fresh));
            let asked = alone.iter().any(|id| self.joints.list[id].desc.strength.is_some());
            let load = match stays {
                Some(stays) if asked => {
                    let loose = |part: &usize| *part != stays && here.binary_search(part).is_ok();
                    let loose = part_of.iter().filter(|(_, part)| loose(part)).map(|(body, _)| *body);
                    Some(self.weight_on(loose.collect(), |body| part_of.get(&body) == Some(&stays))?)
                }
                _ => None,
            };
            for part in here {
                for id in &parts[part].joints {
                    let desc = self.joints.list[id].desc;
                    let Some(Strength { pull, bend }) = desc.strength else { continue };
                    if Some(part) == stays
                        && alone.contains(id)
                        && let Some((weight, (least, most))) = load
                    {
                        let end = desc.ends[0];
                        let place = self.body(end.body)?.pose.point_to_world(end.place.position);
                        let far = (place - least).abs().max((most - place).abs()).length();
                        if weight * SMALL <= pull && bend.is_none_or(|bend| weight * far * SMALL <= bend) {
                            continue;
                        }
                    }
                    self.joints.list.get_mut(id).expect("it is listed").settling = SETTLING;
                }
            }
        }
        Ok(())
    }

    /// The weight of these things and of whatever lies on them, hangs on that or is near enough to, and the box around the
    /// places of it all. What `stays` bears itself.
    fn weight_on(
        &self,
        mut open: Vec<BodyId>,
        stays: impl Fn(BodyId) -> bool,
    ) -> Result<(f64, (DVec3, DVec3)), PhysicsError> {
        let mut seen: BTreeSet<BodyId> = open.iter().copied().collect();
        let mut people = BTreeSet::new();
        let mut around = (DVec3::INFINITY, DVec3::NEG_INFINITY);
        while let Some(id) = open.pop() {
            let at = self.body(id)?.center_of_mass;
            around = (around.0.min(at), around.1.max(at));
            let joined =
                self.joints.of.get(&id).into_iter().flatten().map(|joint| self.joints.list[joint].desc.other(id));
            let mut near: Vec<BodyId> = joined.collect();
            for other in self.near(id)? {
                match self.jolt.body(other).map_err(invalid)?.user_data() {
                    0 => _ = people.insert(other),
                    other => near.push(BodyId(other)),
                }
            }
            for other in near {
                if !stays(other) && self.can_be_pushed(other)? && seen.insert(other) {
                    open.push(other);
                }
            }
        }
        let people = self.characters.values().filter(|someone| people.contains(&someone.solid)).map(|one| one.mass);
        let mass = seen.iter().map(|id| self.bodies[id].desc.mass).chain(people).sum::<f64>();
        Ok((GRAVITY * mass, around))
    }

    /// Whatever solid touches the box around this body, or almost.
    fn near(&self, id: BodyId) -> Result<Vec<oxijolt::BodyId>, PhysicsError> {
        let (body, pose) = (&self.bodies[&id], self.body(id)?.pose);
        let (low, high) = body.bounds;
        let around = shape::convert(&Shape::Box { half: ((high - low) / 2.0 + NEAR).as_vec3() }, BodyKind::Dynamic)?;
        let place = point_in(pose.point_to_world((low + high) / 2.0));
        let there = CollideShape::new(&around, place, rotation_in(pose.rotation)?);
        let solid = |other: oxijolt::BodyId| other != body.jolt && self.jolt.body(other).is_ok_and(|b| !b.is_sensor());
        let hits = self.jolt.collide_shape(&there, &QueryFilter::new().body_filter(&solid)).map_err(invalid)?;
        Ok(hits.into_iter().map(|hit| hit.body).collect())
    }

    /// The older joints of a part that are all that holds something, so that they don't share its load with others.
    fn alone(&self, part: &Part, fresh: &BTreeSet<JointId>) -> BTreeSet<JointId> {
        let mut of: BTreeMap<BodyId, BTreeSet<JointId>> = BTreeMap::new();
        for id in part.joints.difference(fresh) {
            for body in self.joints.list[id].desc.bodies() {
                of.entry(body).or_default().insert(*id);
            }
        }
        // Whatever hangs on one joint is taken off, until only rings are left.
        let mut open: Vec<_> = of.keys().copied().collect();
        let mut alone = BTreeSet::new();
        while let Some(body) = open.pop() {
            if of[&body].len() == 1 && self.can_be_pushed(body).unwrap_or(false) {
                let id = *of[&body].first().expect("it has one");
                let other = self.joints.list[&id].desc.other(body);
                for end in [body, other] {
                    of.get_mut(&end).expect("both ends are there").remove(&id);
                }
                alone.insert(id);
                open.push(other);
            }
        }
        alone
    }

    /// What hangs together with this body without the joints that were just made. Those are listed, but not followed.
    fn part(
        &self,
        body: BodyId,
        index: usize,
        fresh: &BTreeSet<JointId>,
        part_of: &mut BTreeMap<BodyId, usize>,
    ) -> Result<Part, PhysicsError> {
        let mut part = Part::default();
        let mut open = vec![body];
        part_of.insert(body, index);
        while let Some(body) = open.pop() {
            part.mass += self.bodies[&body].desc.mass;
            for id in self.joints.of.get(&body).into_iter().flatten() {
                part.joints.insert(*id);
                let other = self.joints.list[id].desc.other(body);
                if fresh.contains(id) || part_of.contains_key(&other) {
                    continue;
                }
                if self.can_be_pushed(other)? {
                    part_of.insert(other, index);
                    open.push(other);
                } else {
                    part.held = true;
                }
            }
        }
        Ok(part)
    }

    /// Takes note of the joints of those who could move in the last step.
    pub(crate) fn note_moved(&mut self, bodies: impl Iterator<Item = BodyId>) {
        let of = &self.joints.of;
        let moved: BTreeSet<_> =
            bodies.filter(|_| !of.is_empty()).filter_map(|id| of.get(&id)).flatten().copied().collect();
        self.joints.moved = moved.into_iter().collect();
    }

    pub(crate) fn moved(&self) -> &[JointId] {
        &self.joints.moved
    }

    pub(crate) fn settling(&self) -> Settling {
        let some = |steps: fn(&Joint) -> u8| {
            self.joints.list.iter().map(|(id, joint)| (*id, steps(joint))).filter(|(_, steps)| *steps > 0).collect()
        };
        Settling {
            settling: some(|joint| joint.settling),
            over: some(|joint| joint.over),
            fresh: self.joints.fresh.clone(),
        }
    }

    /// Lets Jolt take its step, and takes note of how hard the joints with a strength held.
    pub(crate) fn step_jolt(&mut self) -> Result<StepReport, PhysicsError> {
        // Where all sleep, nobody can wake. Otherwise anybody can in the middle of the step, and whatever hangs together has
        // to wake together, or those with a strength would feel it. So all are looked at, those without one too.
        let still = self.known.awake.is_empty() && self.characters.is_empty();
        let ids: Vec<_> = match still || self.joints.strong == 0 {
            true => vec![],
            false => self.joints.list.values().map(|joint| joint.jolt).collect(),
        };
        let (report, held) = self.jolt.step_adding_up(DT as f32, COLLISION_STEPS, &ids).map_err(invalid)?;
        for (joint, held) in self.joints.list.values_mut().zip(held) {
            if let (Some(HeldImpulse { position, rotation, on_second }), Some(most)) = (held, joint.desc.strength) {
                let mean = |impulse: f32| f64::from(impulse) * KG_PER_UNIT / DT;
                joint.held =
                    Held { pull: mean(position), bend: mean(rotation), on_second: DVec3::from(on_second.map(mean)) };
                joint.settling = joint.settling.saturating_sub(1);
                let bears = most.bears(&joint.held, 1.0);
                joint.over = if bears { joint.over.saturating_sub(1) } else { (joint.over + 1).min(SETTLING) };
            }
        }
        Ok(report)
    }

    /// Makes the joints of a save again.
    pub(crate) fn load_joints(
        &mut self,
        joints: &[(JointId, JointDesc)],
        held: &BTreeMap<JointId, Held>,
        Settling { settling, over, fresh }: Settling,
    ) -> Result<(), PhysicsError> {
        let ids: BTreeSet<_> = joints.iter().map(|(id, _)| id).collect();
        if !settling.keys().chain(over.keys()).chain(&fresh).all(|id| ids.contains(id)) {
            return Err(invalid("a joint is new that isn't there"));
        }
        for (id, desc) in joints {
            check(desc, [self.can_be_pushed(desc.ends[0].body)?, self.can_be_pushed(desc.ends[1].body)?])?;
            self.check_group(desc, None)?;
            let jolt = self.tie(desc)?;
            let [settling, over] = [&settling, &over].map(|steps| steps.get(id).copied().unwrap_or_default());
            let most = if desc.strength.is_some() { SETTLING } else { 0 };
            if settling.max(over) > most {
                return Err(invalid("a joint settles that doesn't"));
            }
            self.list_joint(
                *id,
                Joint { jolt, desc: *desc, held: held.get(id).copied().unwrap_or_default(), settling, over },
            );
        }
        self.joints.fresh = fresh;
        self.renew_groups()?;
        if self.joints_in_order()?.iter().map(|(id, _)| id).ne(joints.iter().map(|(id, _)| id)) {
            return Err(invalid("its joints are out of order"));
        }
        Ok(())
    }

    pub(crate) fn join(&mut self, desc: &JointDesc) -> Result<JointId, PhysicsError> {
        check(desc, [self.can_be_pushed(desc.ends[0].body)?, self.can_be_pushed(desc.ends[1].body)?])?;
        self.check_group(desc, None)?;
        self.check_reach(desc)?;
        let jolt = self.tie(desc)?;
        let id = JointId(self.next_id());
        self.list_joint(id, Joint { jolt, desc: *desc, held: Held::default(), settling: 0, over: 0 });
        self.joints.fresh.insert(id);
        Ok(id)
    }

    pub(crate) fn hang_on(&mut self, id: JointId, from: BodyId, to: BodyId) -> Result<(), PhysicsError> {
        let Joint { jolt, mut desc, held, settling, over } =
            *self.joints.list.get(&id).ok_or(PhysicsError::NotFound)?;
        let end = desc.ends.iter_mut().find(|end| end.body == from).ok_or(PhysicsError::NotFound)?;
        let place = seen_from(&self.body(to)?.pose, &self.body(from)?.pose, &end.place);
        *end = JointEnd { body: to, place };
        check(&desc, [self.can_be_pushed(desc.ends[0].body)?, self.can_be_pushed(desc.ends[1].body)?])?;
        self.check_group(&desc, Some(id))?;
        self.check_reach(&desc)?;
        let new = self.tie(&desc)?;
        self.untie(jolt)?;
        self.unlist_joint(id);
        self.list_joint(id, Joint { jolt: new, desc, held, settling, over });
        self.joints.fresh.insert(id);
        Ok(())
    }

    pub(crate) fn work(&mut self, id: JointId, work: &JointWork) -> Result<(), PhysicsError> {
        let desc = self.joints.list.get(&id).ok_or(PhysicsError::NotFound)?.desc;
        let kind = worked(&desc.kind, work)?;
        let JointKind::Hinge { drive, effort, .. } = kind else { return Err(invalid("only a hinge can be worked")) };
        let motor = self.motor(&desc.ends, drive, effort)?;
        let joint = self.joints.list.get_mut(&id).ok_or(PhysicsError::NotFound)?;
        let hinge = joint.jolt.downcast::<HingeConstraint>().ok_or_else(|| invalid("Jolt has no such hinge"))?;
        let mut hinge = self.jolt.constraint_mut(hinge).map_err(invalid)?;
        if work.effort.is_some() || work.drive.is_some() {
            hinge.set_motor_settings(motor).map_err(invalid)?;
        }
        if let Some(grip) = work.grip {
            hinge.set_max_friction_torque(force(grip)).map_err(invalid)?;
        }
        if let Some(drive) = work.drive {
            drive_it(&mut hinge, drive).map_err(invalid)?;
        }
        joint.desc.kind = kind;
        Ok(())
    }

    pub(crate) fn joint_now(&self, id: JointId) -> Result<JointState, PhysicsError> {
        let Joint { jolt, desc, held, settling, over } = self.joints.list.get(&id).ok_or(PhysicsError::NotFound)?;
        let open = match jolt.downcast::<HingeConstraint>() {
            Some(hinge) => self.jolt.constraint(hinge).map_err(invalid)?.current_angle().into(),
            None => 0.0,
        };
        let settling = *over < SETTLING && (*settling > 0 || self.joints.fresh.contains(&id));
        Ok(JointState { desc: *desc, open, held: *held, settling })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No text can hold such numbers, and a world without them is better than no save at all.
    #[test]
    fn a_save_leaves_out_what_is_not_a_number() {
        let mut world = World::new();
        let mut thing = |kind, x| {
            let desc = BodyDesc {
                kind,
                layer: Layer::Prop,
                shape: Shape::Sphere { radius: 0.2 },
                pose: Pose { position: DVec3::new(x, 0.0, 0.0), rotation: DQuat::IDENTITY },
                motion: Motion::default(),
                mass: 1.0,
                center_of_mass: None,
                friction: 0.5,
                restitution: 0.0,
                continuous: false,
            };
            (world.add_body(&desc).unwrap(), desc.pose)
        };
        let ends = JointEnd::both(thing(BodyKind::Static, 0.0), thing(BodyKind::Dynamic, 1.0), DVec3::X, DVec3::X);
        let strength = Some(Strength { pull: 1.0, bend: None });
        let id = world.add_joint(&JointDesc { ends, kind: JointKind::Ball, strength, touch: false }).unwrap();
        for wild in [f64::INFINITY, f64::NAN] {
            world.joints.list.get_mut(&id).unwrap().held.pull = wild;
            let loaded = World::load(&world.save().unwrap(), &|_| None).unwrap().world;
            assert_eq!(loaded.joint(id).unwrap().held, Held::default());
        }
    }
}
