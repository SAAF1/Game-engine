//! What constraints held over a whole step: their impulses added up over its collision steps.
//!
//! Jolt keeps only those of the last collision step. So this lets joltc's step listener call back
//! before each one. At that moment Jolt still has the impulses of the collision step before, so
//! nothing is read in the first call, and the last collision step is read after the update.

use std::os::raw::c_void;
use std::ptr::NonNull;
use std::sync::Once;

use oxijolt_sys::*;

use super::{AnyConstraintId, ConstraintType};
use crate::world::{hold_joltc_globals, joltc_globals_have_room, JoltcGlobals};
use crate::{PhysicsWorld, StepError, StepReport};

/// Not in the published crate. How hard a constraint held during one step: the lengths of its impulses, added up over the
/// collision steps in which Jolt solved it. Divide by the whole step's time for a mean force or
/// torque. Pushes in opposite directions don't cancel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldImpulse {
    /// N·s, of what keeps the two points together.
    pub position: f32,
    /// N·m·s, of what keeps the two bodies turned alike and of a hinge's limits. Motors and
    /// friction don't count. 0 for points and distances.
    pub rotation: f32,
    /// N·s, the same as `position` but added up as arrows in the world: what pushed the second body.
    /// Here opposite directions do cancel. 0 for distances, whose direction is that of their line.
    pub on_second: [f32; 3],
}

/// One constraint that is added up. It lives as long as the step.
struct Watched {
    constraint: *mut JPH_Constraint,
    kind: ConstraintType,
    /// Whether Jolt solves it in the collision step that runs now. If not, it still has old
    /// impulses.
    active: bool,
    held: Option<HeldImpulse>,
}

/// All that are added up in one step.
struct Watch {
    list: Vec<Watched>,
    /// Jolt's list of awake bodies when each was asked last whether Jolt solves it. While that
    /// stays the same, so do the answers.
    awake: Vec<JPH_BodyID>,
}

impl Watch {
    /// # Safety
    /// Only in a step listener of the world that the constraints belong to.
    unsafe fn before_collision_step(&mut self, system: *mut JPH_PhysicsSystem, first: bool) {
        // SAFETY: the world is borrowed mutably, so its constraints stay. Listeners run before Jolt
        // looks for active constraints and after the collision step before is over. They may wake
        // bodies, and all locks are held for them. Nobody else changes the list of awake bodies
        // meanwhile, and it isn't kept.
        unsafe {
            if !first {
                self.list.iter_mut().for_each(|one| one.add());
            }
            let bodies = JPH_PhysicsSystem_GetBodyInterfaceNoLock(system);
            loop {
                let count = JPH_PhysicsSystem_GetNumActiveBodies(system, JPH_BodyType_Rigid);
                let awake = JPH_PhysicsSystem_GetActiveBodiesUnsafe(system, JPH_BodyType_Rigid);
                let awake = match count {
                    0 => &[],
                    _ => std::slice::from_raw_parts(awake, count as usize),
                };
                if self.awake == awake {
                    break;
                }
                self.awake = awake.to_vec();
                self.list.iter_mut().for_each(|one| one.begin());
                self.list.iter().for_each(|one| one.wake(bodies));
            }
        }
    }
}

impl Watched {
    /// Wakes the one body if the other is awake. Call it after `begin`.
    ///
    /// # Safety
    /// Only in a step listener of the world that both the constraint and `bodies` belong to.
    unsafe fn wake(&self, bodies: *mut JPH_BodyInterface) {
        // SAFETY: all kinds that are watched hold two bodies, which live as long as the constraint.
        unsafe {
            if !self.active {
                return;
            }
            let both = [
                JPH_TwoBodyConstraint_GetBody1(self.constraint.cast()),
                JPH_TwoBodyConstraint_GetBody2(self.constraint.cast()),
            ];
            let asleep = |body: &*mut JPH_Body| JPH_Body_IsDynamic(*body) && !JPH_Body_IsActive(*body);
            if let Some(body) = both.into_iter().find(asleep) {
                JPH_BodyInterface_ActivateBody(bodies, JPH_Body_GetID(body));
            }
        }
    }

    /// # Safety
    /// The constraint is live, and Jolt neither solves constraints nor changes bodies meanwhile.
    unsafe fn begin(&mut self) {
        // SAFETY: see above.
        self.active = unsafe { JPH_Constraint_IsActive(self.constraint) };
    }

    /// # Safety
    /// As [`begin`](Self::begin).
    unsafe fn add(&mut self) {
        if !self.active {
            return;
        }
        let long = |v: JPH_Vec3| (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        let mut a = JPH_Vec3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let mut b = a;
        // SAFETY: see above. The handle has the type of its kind (joltc casts the most derived
        // object), and the results are live locals with room for what joltc writes.
        let (position, rotation) = unsafe {
            match self.kind {
                ConstraintType::Hinge => {
                    let hinge = self.constraint.cast();
                    let mut across = [0.0; 2];
                    JPH_HingeConstraint_GetTotalLambdaPosition(hinge, &mut a);
                    JPH_HingeConstraint_GetTotalLambdaRotation(hinge, across.as_mut_ptr());
                    let limits = JPH_HingeConstraint_GetTotalLambdaRotationLimits(hinge);
                    b = JPH_Vec3 {
                        x: across[0],
                        y: across[1],
                        z: limits,
                    };
                    (long(a), long(b))
                }
                ConstraintType::Fixed => {
                    JPH_FixedConstraint_GetTotalLambdaPosition(self.constraint.cast(), &mut a);
                    JPH_FixedConstraint_GetTotalLambdaRotation(self.constraint.cast(), &mut b);
                    (long(a), long(b))
                }
                ConstraintType::Point => {
                    JPH_PointConstraint_GetTotalLambdaPosition(self.constraint.cast(), &mut a);
                    (long(a), 0.0)
                }
                ConstraintType::Distance => {
                    let pull =
                        JPH_DistanceConstraint_GetTotalLambdaPosition(self.constraint.cast());
                    (pull.abs(), 0.0)
                }
                // `step_adding_up` refuses all others.
                _ => (0.0, 0.0),
            }
        };
        let held = self.held.get_or_insert_default();
        held.position += position;
        held.rotation += rotation;
        for (sum, more) in held.on_second.iter_mut().zip([a.x, a.y, a.z]) {
            *sum += more;
        }
    }
}

/// Runs on one of the job system's threads, once before each collision step, never twice at the
/// same time: Jolt begins a collision step only when the one before is over.
unsafe extern "C" fn before_collision_step(
    watched: *mut c_void,
    context: *const JPH_PhysicsStepListenerContext,
) {
    // joltc has just looked up the system for `context`.
    joltc_globals_have_room();
    // SAFETY: `step_adding_up` hands over its watch and doesn't touch it until the update returned.
    // This is the listener of its world.
    unsafe {
        let (system, first) = ((*context).physicsSystem, (*context).isFirstStep != 0);
        (*watched.cast::<Watch>()).before_collision_step(system, first);
    }
}

/// joltc's step listener while it is registered. It finds the system in joltc's global map, so the
/// map must not change meanwhile.
struct Listening {
    listener: NonNull<JPH_PhysicsStepListener>,
    system: *mut JPH_PhysicsSystem,
    _globals: JoltcGlobals,
}

impl Listening {
    /// # Safety
    /// The system must outlive this, and the watch must stay where it is.
    unsafe fn new(system: *mut JPH_PhysicsSystem, watched: *mut Watch) -> Option<Self> {
        static PROCS: JPH_PhysicsStepListener_Procs = JPH_PhysicsStepListener_Procs {
            OnStep: Some(before_collision_step),
        };
        static SET: Once = Once::new();
        // SAFETY: joltc keeps the pointer for good, and `PROCS` is static. `Once` keeps other
        // threads from reading it before it is there.
        SET.call_once(|| unsafe { JPH_PhysicsStepListener_SetProcs(&PROCS) });
        let globals = hold_joltc_globals();
        // SAFETY: it only keeps the pointer.
        let listener = NonNull::new(unsafe { JPH_PhysicsStepListener_Create(watched.cast()) })?;
        // SAFETY: both are live and no step runs.
        unsafe { JPH_PhysicsSystem_AddStepListener(system, listener.as_ptr()) };
        Some(Self {
            listener,
            system,
            _globals: globals,
        })
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        // SAFETY: added in `new`, and the step is over.
        unsafe {
            JPH_PhysicsSystem_RemoveStepListener(self.system, self.listener.as_ptr());
            JPH_PhysicsStepListener_Destroy(self.listener.as_ptr());
        }
    }
}

impl PhysicsWorld {
    /// Not in the published crate:
    /// [`step_with_collision_steps`](Self::step_with_collision_steps) that also says how hard these
    /// fixed, point, hinge and distance constraints held, added up over all collision steps.
    /// `None` for one that Jolt didn't solve, because both its bodies slept or it is disabled.
    ///
    /// The bodies move exactly as without it, but for one thing: whatever such constraints hold
    /// together wakes together, before the next collision step. By itself Jolt wakes only one
    /// constraint further in each, and the rest of a row hangs on nothing meanwhile. If there is
    /// nothing to add up, it is the same call.
    ///
    /// Until it returns, no world can be made or dropped in any thread. Those that try wait. The
    /// first such step after a world was made also waits for all others like it, and they for it. So
    /// **never make or drop a world inside a function that such a step calls** (event and vehicle
    /// callbacks, a caller's job system), nor wait there for a thread that does, nor step another
    /// world like this there: it would wait for ever.
    ///
    /// # Errors
    /// As `step_with_collision_steps`, and [`StepError::InvalidValue`] for a constraint that isn't
    /// in this world or is of another kind. On `Err` nothing happens.
    pub fn step_adding_up(
        &mut self,
        delta_time: f32,
        collision_steps: u32,
        constraints: &[AnyConstraintId],
    ) -> Result<(StepReport, Vec<Option<HeldImpulse>>), StepError> {
        let mut watched = Vec::with_capacity(constraints.len());
        // Mostly the ids come in the order in which the world keeps them. Then this walks along
        // instead of searching for each.
        let mut along = self.constraints.range(0..);
        for id in constraints {
            let entry = match along.next() {
                Some((raw, entry)) if *raw == id.raw && id.world == self.tag => entry,
                _ => {
                    along = self.constraints.range(id.raw.saturating_add(1)..);
                    self.constraint_entry(*id).map_err(|_| {
                        StepError::InvalidValue("a constraint to add up isn't in this world")
                    })?
                }
            };
            if !matches!(
                entry.kind,
                ConstraintType::Fixed
                    | ConstraintType::Point
                    | ConstraintType::Hinge
                    | ConstraintType::Distance
            ) {
                return Err(StepError::InvalidValue(
                    "this kind of constraint can't be added up",
                ));
            }
            watched.push(Watched {
                constraint: entry.constraint.as_ptr(),
                kind: entry.kind,
                active: false,
                held: None,
            });
        }
        // With a listener Jolt simulates even if everything sleeps, so it gets none then.
        if watched.is_empty() || !self.simulates() {
            let report = self.step_with_collision_steps(delta_time, collision_steps)?;
            return Ok((report, vec![None; constraints.len()]));
        }
        let mut watch = Watch {
            list: watched,
            awake: Vec::new(),
        };
        // SAFETY: the world outlives the step, and nobody else uses the watch until it is over.
        let listening = unsafe { Listening::new(self.system.as_ptr(), &raw mut watch) }.ok_or(
            StepError::InvalidValue("joltc has no memory for a step listener"),
        )?;
        let report = self.step_with_collision_steps(delta_time, collision_steps)?;
        drop(listening);
        for one in &mut watch.list {
            // SAFETY: the step is over and the world is still borrowed mutably.
            unsafe { one.add() };
        }
        Ok((report, watch.list.into_iter().map(|one| one.held).collect()))
    }
}
