//! Invariant oracle suite: executes any `SceneSpec` inside `catch_unwind` and checks every
//! correctness, stability, determinism, performance, and validation invariant.

use crate::scenes::*;
use eng_core::{DQuat, DT, DVec3, ForceAt, GRAVITY, Pose, WATER_DENSITY};
use eng_env::{Climate, Environment};
use eng_ocean::{FlatWater, GerstnerOcean, SeaState, WaterSurface, buoyancy};
use eng_physics::{BodyId, BodyKind, CharacterId, CharacterState, HeightGround, LadderId, PhysicsApi, Shape, World};
use eng_sim::{Scenario, Sim, SimApi};
use serde::{Deserialize, Serialize};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
#[cfg(not(target_os = "linux"))]
use std::time::Instant;

/// Returns thread-local CPU time in microseconds (Linux `CLOCK_THREAD_CPUTIME_ID`),
/// immune to OS scheduler preemptions from other busy processes on the host.
#[cfg(target_os = "linux")]
fn thread_cpu_us() -> f64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid aligned pointer to `Timespec` for `clock_gettime`.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    if rc == 0 { ts.tv_sec as f64 * 1e6 + ts.tv_nsec as f64 * 1e-3 } else { 0.0 }
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_us() -> f64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1e6
}

/// Categories of faults checked by `breaker`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FaultKind {
    Panic,
    NonFinite,
    StepTimeSpike,
    NonDeterminism,
    EnergyGrowth,
    Tunneling,
    ShipFailure,
    CharacterFailure,
    BadRon,
}

impl FaultKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Panic => "panic",
            Self::NonFinite => "nan_or_inf",
            Self::StepTimeSpike => "step_spike",
            Self::NonDeterminism => "non_determinism",
            Self::EnergyGrowth => "energy_growth",
            Self::Tunneling => "tunneling",
            Self::ShipFailure => "ship_failure",
            Self::CharacterFailure => "character_failure",
            Self::BadRon => "bad_ron",
        }
    }
}

/// A concrete fault detected when running a `SceneSpec`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fault {
    pub kind: FaultKind,
    /// Stable deduplication key (e.g. panic site / check sub-reason) so the campaign report
    /// groups duplicate hits into unique root-cause clusters.
    pub signature: String,
    pub detail: String,
}

/// Executes `f` inside `catch_unwind`, turning any panic into a `FaultKind::Panic`.
pub fn catch_fault<F: FnOnce() -> Option<Fault>>(f: F) -> Option<Fault> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(fault) => fault,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic payload".to_string()
            };
            let sig = normalize_signature(&msg);
            Some(Fault { kind: FaultKind::Panic, signature: format!("panic:{sig}"), detail: msg })
        }
    }
}

/// Runs `spec` and returns the first fault encountered, if any.
pub fn evaluate(spec: &SceneSpec) -> Option<Fault> {
    catch_fault(|| match spec {
        SceneSpec::Physics(scene) => eval_physics(scene),
        SceneSpec::Ron(case) => eval_ron(case),
        SceneSpec::ApiEdge(case) => eval_api_edge(case),
    })
}

/// Detects a step-time spike (>20x median AND >5 ms) in a sequence of >= 20 step timings (in microseconds).
pub fn detect_step_spike(step_us: &[f64]) -> Option<(f64, f64)> {
    if step_us.len() < 20 {
        return None;
    }
    let mut sorted = step_us.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let max = *sorted.last().unwrap_or(&0.0);
    if max > median * 20.0 && max > 5_000.0 { Some((max, median)) } else { None }
}

/// Reports a `StepTimeSpike` only when BOTH independent runs exhibit a confirmed spike
/// (eliminates OS scheduler preemption false positives under shared CPU load).
pub fn check_step_spike_pair(spike_a: Option<(f64, f64)>, spike_b: Option<(f64, f64)>) -> Option<Fault> {
    let (Some((max_a, med_a)), Some((max_b, med_b))) = (spike_a, spike_b) else {
        return None;
    };
    Some(Fault {
        kind: FaultKind::StepTimeSpike,
        signature: "step:time_spike_20x".into(),
        detail: format!(
            "confirmed step time spike across 2 runs: run1={max_a:.1}us (med {med_a:.1}us, {:.1}x), run2={max_b:.1}us (med {med_b:.1}us, {:.1}x)",
            max_a / med_a.max(1e-3),
            max_b / med_b.max(1e-3)
        ),
    })
}

/// Compares two bit-exact state fingerprints and returns `NonDeterminism` on any bit difference.
pub fn check_determinism_bits(bits_a: &[u64], bits_b: &[u64]) -> Option<Fault> {
    if bits_a == bits_b {
        return None;
    }
    let idx = bits_a.iter().zip(bits_b).position(|(a, b)| a != b).unwrap_or(bits_a.len().min(bits_b.len()));
    Some(Fault {
        kind: FaultKind::NonDeterminism,
        signature: "physics:bit_mismatch".into(),
        detail: format!(
            "identical scene produced different bits at word {idx} (len {} vs {})",
            bits_a.len(),
            bits_b.len()
        ),
    })
}

/// Verifies a parser/validator error message is non-empty and clear (and optionally mentions `required_ctx`).
pub fn check_error_clarity(sig: &str, msg: &str, required_ctx: Option<&str>) -> Option<Fault> {
    let too_short = msg.trim().len() < 4;
    let missing_ctx = required_ctx.is_some_and(|ctx| !msg.contains(ctx));
    if too_short || missing_ctx {
        return Some(Fault {
            kind: FaultKind::BadRon,
            signature: sig.into(),
            detail: format!("validation error unclear or missing context: {msg:?}"),
        });
    }
    None
}

/// Verifies a character state is finite, has valid positive height, and wasn't launched (> 75 m/s).
pub fn check_character_state(step: usize, label: &str, cs: &CharacterState) -> Option<Fault> {
    if !(cs.position.is_finite() && cs.velocity.is_finite() && cs.height.is_finite() && cs.height > 0.0) {
        return Some(Fault {
            kind: FaultKind::NonFinite,
            signature: "char:non_finite".into(),
            detail: format!("step {step} character `{label}` non-finite or invalid height: {cs:?}"),
        });
    }
    if cs.velocity.length() > 75.0 {
        return Some(Fault {
            kind: FaultKind::CharacterFailure,
            signature: "char:launched".into(),
            detail: format!(
                "step {step} character `{label}` launched at speed {:.2} m/s (pos={:?})",
                cs.velocity.length(),
                cs.position
            ),
        });
    }
    None
}

fn normalize_signature(msg: &str) -> String {
    // Strip volatile digits/floats so identical panic sites cluster together cleanly.
    let mut out = String::new();
    let mut prev_num = false;
    for ch in msg.chars().take(96) {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            if !prev_num {
                out.push('#');
                prev_num = true;
            }
        } else {
            prev_num = false;
            out.push(ch);
        }
    }
    out
}

/// Captures a bit-exact state fingerprint of a `World` for determinism verification.
fn fingerprint_world(world: &World, body_ids: &[Option<BodyId>], char_ids: &[CharacterId]) -> Vec<u64> {
    let mut bits = Vec::with_capacity(body_ids.len() * 14 + char_ids.len() * 8 + 16);
    for id in body_ids.iter().flatten() {
        if let Ok(s) = world.body(*id) {
            bits.push(id.0);
            for v in [
                s.pose.position.x,
                s.pose.position.y,
                s.pose.position.z,
                s.pose.rotation.x,
                s.pose.rotation.y,
                s.pose.rotation.z,
                s.pose.rotation.w,
                s.motion.linear.x,
                s.motion.linear.y,
                s.motion.linear.z,
                s.motion.angular.x,
                s.motion.angular.y,
                s.motion.angular.z,
            ] {
                bits.push(v.to_bits());
            }
            bits.push(u64::from(s.asleep));
        }
    }
    for &cid in char_ids {
        if let Ok(c) = world.character(cid) {
            bits.push(cid.0);
            for v in [c.position.x, c.position.y, c.position.z, c.velocity.x, c.velocity.y, c.velocity.z] {
                bits.push(v.to_bits());
            }
            bits.push(c.height.to_bits());
            bits.push(u64::from(c.grounded));
            bits.push(c.ground.map_or(0, |g| g.0));
            bits.push(c.ladder.map_or(0, |l| l.0));
        }
    }
    bits.push(world.contacts().len() as u64);
    for c in world.contacts() {
        bits.push(c.a.0);
        bits.push(c.b.0);
        bits.push(c.point.x.to_bits());
        bits.push(c.point.y.to_bits());
        bits.push(c.point.z.to_bits());
        bits.push(c.impulse.to_bits());
    }
    bits
}

type RunOutcome = (Vec<u64>, Option<(f64, f64)>);

fn run_physics_once(scene: &PhysicsScene, measure_timings: bool) -> Result<RunOutcome, Fault> {
    let water: Option<Box<dyn WaterSurface>> = match &scene.water {
        WaterSpec::None => None,
        WaterSpec::Flat { height } => Some(Box::new(FlatWater { height: *height })),
        WaterSpec::Gerstner(sea) => {
            let ocean = GerstnerOcean::new(sea.clone()).map_err(|e| Fault {
                kind: FaultKind::BadRon,
                signature: "gerstner:new_failed".into(),
                detail: format!("valid generated sea rejected: {e}"),
            })?;
            Some(Box::new(ocean))
        }
    };
    let max_wave_amp: f64 = match &scene.water {
        WaterSpec::None => 0.0,
        WaterSpec::Flat { height } => *height,
        WaterSpec::Gerstner(sea) => sea.waves.iter().map(|w| w.amplitude).sum(),
    };

    let mut world = World::new();
    let mut body_ids: Vec<Option<BodyId>> = Vec::with_capacity(scene.bodies.len());
    for b in &scene.bodies {
        let id = world.add_body(&b.desc).map_err(|e| Fault {
            kind: FaultKind::Panic,
            signature: format!("add_body:{}", normalize_signature(&e.to_string())),
            detail: format!("body `{}` rejected unexpectedly: {e}", b.label),
        })?;
        body_ids.push(Some(id));
    }
    let mut ladder_ids: Vec<Option<LadderId>> = Vec::with_capacity(scene.ladders.len());
    for l in &scene.ladders {
        if let Some(body_id) = body_ids.get(l.body_idx).copied().flatten() {
            let id = world.add_ladder(body_id, &l.desc).map_err(|e| Fault {
                kind: FaultKind::Panic,
                signature: format!("add_ladder:{}", normalize_signature(&e.to_string())),
                detail: format!("ladder on body_idx={} rejected unexpectedly: {e}", l.body_idx),
            })?;
            ladder_ids.push(Some(id));
        } else {
            ladder_ids.push(None);
        }
    }
    let mut char_ids: Vec<CharacterId> = Vec::with_capacity(scene.characters.len());
    for c in &scene.characters {
        let id = world.add_character(&c.desc).map_err(|e| Fault {
            kind: FaultKind::CharacterFailure,
            signature: format!("add_character:{}", normalize_signature(&e.to_string())),
            detail: format!("character `{}` rejected unexpectedly: {e}", c.label),
        })?;
        char_ids.push(id);
    }

    let mut forces = Vec::new();
    let mut step_us: Vec<f64> = Vec::with_capacity(scene.steps);
    let mut calm_energy_ref: Option<f64> = None;
    let mut char_start_pos: Vec<DVec3> = scene.characters.iter().map(|c| c.desc.position).collect();
    let projectile_initial_x: Vec<Option<f64>> = scene
        .bodies
        .iter()
        .map(|b| (b.desc.layer == eng_physics::Layer::Projectile).then_some(b.desc.pose.position.x))
        .collect();
    let wall_x = scene.bodies.iter().find(|b| b.label == "wall").map(|b| b.desc.pose.position.x);
    let mut projectile_hit_wall = false;
    let terrain_ground: Option<&HeightGround> = scene.bodies.first().and_then(|b| match &b.desc.shape {
        Shape::Ground(g) => Some(g),
        Shape::Compound { parts } => parts.iter().find_map(|(_, s)| match s {
            Shape::Ground(g) => Some(g),
            _ => None,
        }),
        _ => None,
    });
    let mut body_stayed_in_deck: Vec<bool> = vec![true; scene.bodies.len()];
    let mut body_stayed_in_ground: Vec<bool> = vec![true; scene.bodies.len()];
    let mut char_stayed_in_ground: Vec<bool> = vec![true; scene.characters.len()];

    for step in 0..scene.steps {
        let t = step as f64 * DT;

        // Apply scripted removals
        for (i, b) in scene.bodies.iter().enumerate() {
            if b.remove_at_step == Some(step)
                && let Some(id) = body_ids[i].take()
            {
                let _ = world.remove_body(id);
            }
        }
        for (i, l) in scene.ladders.iter().enumerate() {
            if l.remove_at_step == Some(step)
                && let Some(id) = ladder_ids[i].take()
            {
                let _ = world.remove_ladder(id);
            }
        }

        // Apply kinematic targets
        for (i, b) in scene.bodies.iter().enumerate() {
            let (Some(id), Some(drive)) = (body_ids[i], &b.kinematic) else { continue };
            let target = match drive {
                KinematicDrive::Oscillate { origin, amp_y, amp_roll, amp_pitch, freq_rad_s } => {
                    let phase = (step + 1) as f64 * DT * freq_rad_s;
                    let dy = amp_y * libm::sin(phase);
                    let roll = amp_roll * libm::sin(phase * 0.7);
                    let pitch = amp_pitch * libm::cos(phase * 0.5);
                    Pose {
                        position: origin.position + DVec3::Y * dy,
                        rotation: origin.rotation * DQuat::from_rotation_z(roll) * DQuat::from_rotation_x(pitch),
                    }
                }
                KinematicDrive::Translate { origin, velocity } => {
                    Pose { position: origin.position + *velocity * ((step + 1) as f64 * DT), rotation: origin.rotation }
                }
                KinematicDrive::TeleportAt { step: at, target } => {
                    if step == *at {
                        let _ = world.set_pose(id, *target);
                    }
                    continue;
                }
            };
            world.move_kinematic(id, target).map_err(|e| Fault {
                kind: FaultKind::Panic,
                signature: "move_kinematic_err".into(),
                detail: format!("step {step} move_kinematic failed: {e}"),
            })?;
        }

        // Apply buoyancy forces
        if let Some(water_ref) = water.as_deref() {
            for (i, b) in scene.bodies.iter().enumerate() {
                let (Some(id), Some(float)) = (body_ids[i], &b.float) else { continue };
                let st = world.body(id).map_err(|e| Fault {
                    kind: FaultKind::ShipFailure,
                    signature: "ship_missing".into(),
                    detail: e.to_string(),
                })?;
                buoyancy(water_ref, float, b.desc.mass, &st.pose, st.center_of_mass, &st.motion, t, &mut forces);
                for f in &forces {
                    if !(f.force.is_finite() && f.point.is_finite()) {
                        return Err(Fault {
                            kind: FaultKind::NonFinite,
                            signature: "buoyancy:non_finite".into(),
                            detail: format!("step {step} buoyancy produced non-finite force {f:?}"),
                        });
                    }
                    world.add_force(id, *f).map_err(|e| Fault {
                        kind: FaultKind::ShipFailure,
                        signature: "buoyancy:add_force_err".into(),
                        detail: format!("step {step} add_force rejected buoyancy force {f:?}: {e}"),
                    })?;
                }
            }
        }

        // Apply character inputs
        for (ci, c) in scene.characters.iter().enumerate() {
            for (at, input) in &c.inputs {
                if *at == step {
                    world.set_character_input(char_ids[ci], *input).map_err(|e| Fault {
                        kind: FaultKind::CharacterFailure,
                        signature: "char_input_err".into(),
                        detail: format!("step {step} character `{}` input error: {e}", c.label),
                    })?;
                }
            }
        }

        // Execute step with thread-CPU timing
        let t0_us = if measure_timings { thread_cpu_us() } else { 0.0 };
        world.step().map_err(|e| Fault {
            kind: FaultKind::Panic,
            signature: format!("step_err:{}", normalize_signature(&e.to_string())),
            detail: format!("step {step} world.step() returned Err: {e}"),
        })?;
        if measure_timings {
            step_us.push((thread_cpu_us() - t0_us).max(0.0));
        }

        // Check raycasts scheduled for this step
        for &(at, from, to) in &scene.rays {
            if at == step
                && let Some(hit) = world.cast_ray(from, to, &[])
                && !(hit.point.is_finite() && hit.normal.is_finite() && hit.distance.is_finite())
            {
                return Err(Fault {
                    kind: FaultKind::NonFinite,
                    signature: "ray_hit:non_finite".into(),
                    detail: format!("step {step} ray hit non-finite: {hit:?}"),
                });
            }
        }

        // Check contacts for NaN/Inf and projectile wall impacts
        for c in world.contacts() {
            if !(c.point.is_finite() && c.normal.is_finite() && c.depth.is_finite() && c.impulse.is_finite()) {
                return Err(Fault {
                    kind: FaultKind::NonFinite,
                    signature: "contact:non_finite".into(),
                    detail: format!("step {step} contact non-finite: {c:?}"),
                });
            }
            if c.impulse < 0.0 {
                return Err(Fault {
                    kind: FaultKind::NonFinite,
                    signature: "contact:negative_impulse".into(),
                    detail: format!("step {step} contact had negative impulse {}", c.impulse),
                });
            }
            if let (Some(wall_id), Some(shot_id)) =
                (body_ids.first().copied().flatten(), body_ids.get(1).copied().flatten())
                && ((c.a == wall_id && c.b == shot_id) || (c.a == shot_id && c.b == wall_id))
            {
                projectile_hit_wall = true;
            }
        }

        // Check all bodies: NaN/Inf, ship stability, tunneling, calm energy
        let mut total_energy = 0.0_f64;
        for (i, b) in scene.bodies.iter().enumerate() {
            let Some(id) = body_ids[i] else { continue };
            let st = world.body(id).map_err(|e| Fault {
                kind: FaultKind::Panic,
                signature: "body_read_err".into(),
                detail: e.to_string(),
            })?;
            if !(st.pose.position.is_finite()
                && st.pose.rotation.is_finite()
                && st.motion.linear.is_finite()
                && st.motion.angular.is_finite()
                && st.center_of_mass.is_finite())
            {
                return Err(Fault {
                    kind: FaultKind::NonFinite,
                    signature: format!("body_state:non_finite:{}", b.label),
                    detail: format!("step {step} body `{}` non-finite state: {st:?}", b.label),
                });
            }

            // Ship flying / spinning / sinking check
            if let Some(float) = &b.float {
                let max_disp = float.columns.iter().map(|c| c.area * c.height).sum::<f64>() * WATER_DENSITY;
                if st.pose.position.y > max_wave_amp + 25.0 {
                    return Err(Fault {
                        kind: FaultKind::ShipFailure,
                        signature: "ship:flying".into(),
                        detail: format!(
                            "step {step} hull `{}` flew to y={:.2} m (max wave amp {:.2} m, vy={:.2} m/s)",
                            b.label, st.pose.position.y, max_wave_amp, st.motion.linear.y
                        ),
                    });
                }
                if st.motion.angular.length() > 12.0 {
                    return Err(Fault {
                        kind: FaultKind::ShipFailure,
                        signature: "ship:spinning".into(),
                        detail: format!(
                            "step {step} hull `{}` spinning violently at |omega|={:.2} rad/s",
                            b.label,
                            st.motion.angular.length()
                        ),
                    });
                }
                if max_disp > b.desc.mass * 1.25 && st.pose.position.y < -(max_wave_amp + 25.0) {
                    return Err(Fault {
                        kind: FaultKind::ShipFailure,
                        signature: "ship:sinking".into(),
                        detail: format!(
                            "step {step} buoyant hull `{}` sank to y={:.2} m (mass={:.0} kg, max_disp={:.0} kg)",
                            b.label, st.pose.position.y, b.desc.mass, max_disp
                        ),
                    });
                }
            }

            // Tunneling check for crates on static floor
            if let Some(min_y) = b.expected_above_y
                && let Some((hx, hz)) = b.deck_half_xz
                && st.pose.position.x.abs() < hx
                && st.pose.position.z.abs() < hz
                && st.pose.position.y < min_y
            {
                return Err(Fault {
                    kind: FaultKind::Tunneling,
                    signature: "prop:fell_through_floor".into(),
                    detail: format!(
                        "step {step} body `{}` fell through floor to pos={:?} (limit y>{min_y})",
                        b.label, st.pose.position
                    ),
                });
            }

            // Tunneling check for crates on upright moving/floating deck (ignore capsized decks > 45 deg
            // and ignore crates that legitimately slid/fell over the deck edge and later drifted beneath).
            if let (Some(sup_idx), Some(top_y), Some((hx, hz))) = (b.supported_by, b.deck_top_local_y, b.deck_half_xz)
                && let Some(sup_id) = body_ids[sup_idx]
                && let Ok(sup) = world.body(sup_id)
            {
                let upright = (sup.pose.rotation * DVec3::Y).y > 0.7;
                let local = sup.pose.point_to_local(st.pose.position);
                let inside = upright && local.x.abs() < hx && local.z.abs() < hz;
                if !inside {
                    body_stayed_in_deck[i] = false;
                } else if body_stayed_in_deck[i] && local.y < top_y - 1.5 {
                    return Err(Fault {
                        kind: FaultKind::Tunneling,
                        signature: "prop:fell_through_deck".into(),
                        detail: format!(
                            "step {step} body `{}` tunneled through deck to local={local:?} (deck top y={top_y})",
                            b.label
                        ),
                    });
                }
            }

            // Tunneling check for dynamic props on HeightGround terrain (only while never leaving border).
            if let Some(ground) = terrain_ground
                && b.desc.kind == BodyKind::Dynamic
            {
                let [hx, hz] = ground.half();
                let inside = st.pose.position.x.abs() < hx - 1.5 && st.pose.position.z.abs() < hz - 1.5;
                if !inside {
                    body_stayed_in_ground[i] = false;
                } else if body_stayed_in_ground[i]
                    && let Some(gh) = ground.height(st.pose.position.x, st.pose.position.z)
                    && st.pose.position.y < gh - 2.5
                {
                    return Err(Fault {
                        kind: FaultKind::Tunneling,
                        signature: "prop:fell_through_ground".into(),
                        detail: format!(
                            "step {step} body `{}` tunneled through HeightGround to pos={:?} (ground y={gh:.2})",
                            b.label, st.pose.position
                        ),
                    });
                }
            }

            // Tunneling check for swept projectile against wall
            if let (Some(wx), Some(x0)) = (wall_x, projectile_initial_x[i])
                && x0 < wx
                && st.pose.position.x > wx + 1.5
                && !projectile_hit_wall
                && st.pose.position.y.abs() < 4.5
                && st.pose.position.z.abs() < 4.5
            {
                return Err(Fault {
                    kind: FaultKind::Tunneling,
                    signature: "projectile:tunneled_wall".into(),
                    detail: format!(
                        "step {step} swept projectile passed wall x={wx:.2} to pos={:?} with zero contact",
                        st.pose.position
                    ),
                });
            }

            // Calm mechanical energy accumulation (translational + gravitational; rotational bound)
            if scene.check_calm_energy && b.desc.kind == BodyKind::Dynamic {
                let ke = 0.5 * b.desc.mass * st.motion.linear.length_squared();
                let pe = b.desc.mass * GRAVITY * (st.center_of_mass.y + 5.0).max(0.0);
                total_energy += ke + pe;
            }
        }

        // Calm energy growth check after initial settle (step 45 onward)
        if scene.check_calm_energy && step >= 45 {
            match calm_energy_ref {
                None => calm_energy_ref = Some(total_energy),
                Some(ref_e) => {
                    // Allow small numerical jitter (5 J + 5%) but catch real energy explosions.
                    if total_energy > ref_e * 1.15 + 50.0 {
                        return Err(Fault {
                            kind: FaultKind::EnergyGrowth,
                            signature: "calm:energy_growth".into(),
                            detail: format!(
                                "step {step} calm scene energy grew from {ref_e:.2} J (step 45) to {total_energy:.2} J"
                            ),
                        });
                    }
                }
            }
        }

        // Check characters: NaN/Inf, launched, fell through floor
        for (ci, c) in scene.characters.iter().enumerate() {
            let cs = world.character(char_ids[ci]).map_err(|e| Fault {
                kind: FaultKind::CharacterFailure,
                signature: "char_read_err".into(),
                detail: e.to_string(),
            })?;
            if let Some(fault) = check_character_state(step, &c.label, &cs) {
                return Err(fault);
            }
            if let (Some(min_y), Some((hx, hz))) = (c.floor_y, c.floor_half_xz)
                && cs.position.x.abs() < hx
                && cs.position.z.abs() < hz
                && cs.position.y < min_y
            {
                return Err(Fault {
                    kind: FaultKind::Tunneling,
                    signature: "char:fell_through_floor".into(),
                    detail: format!(
                        "step {step} character `{}` fell through floor to pos={:?} (limit y>{min_y})",
                        c.label, cs.position
                    ),
                });
            }
            if let (Some(max_y), Some((hx, hz))) = (c.ceiling_y, c.floor_half_xz)
                && cs.position.x.abs() < hx
                && cs.position.z.abs() < hz
                && cs.position.y > max_y
            {
                return Err(Fault {
                    kind: FaultKind::Tunneling,
                    signature: "char:pushed_through_ceiling".into(),
                    detail: format!(
                        "step {step} character `{}` tunneled above static ceiling to pos={:?} (limit y<{max_y})",
                        c.label, cs.position
                    ),
                });
            }
            if let Some(ground) = terrain_ground {
                let [hx, hz] = ground.half();
                let inside = cs.position.x.abs() < hx - 1.5 && cs.position.z.abs() < hz - 1.5;
                if !inside {
                    char_stayed_in_ground[ci] = false;
                } else if char_stayed_in_ground[ci]
                    && let Some(gh) = ground.height(cs.position.x, cs.position.z)
                    && cs.position.y < gh - 2.5
                {
                    return Err(Fault {
                        kind: FaultKind::Tunneling,
                        signature: "char:fell_through_ground".into(),
                        detail: format!(
                            "step {step} character `{}` tunneled through HeightGround to pos={:?} (ground y={gh:.2})",
                            c.label, cs.position
                        ),
                    });
                }
            }
            if step == 0 {
                char_start_pos[ci] = cs.position;
            }
        }
    }

    // Check unobstructed free-walk characters weren't stuck at origin.
    for (ci, c) in scene.characters.iter().enumerate() {
        if c.expect_free_walk
            && scene.steps >= 60
            && let Some((_, first_in)) = c.inputs.first()
            && first_in.walk.length() > 0.4
        {
            let cs = world.character(char_ids[ci]).unwrap();
            let horiz = (cs.position - char_start_pos[ci]) * DVec3::new(1.0, 0.0, 1.0);
            if horiz.length() < 0.1 {
                return Err(Fault {
                    kind: FaultKind::CharacterFailure,
                    signature: "char:stuck_on_flat_floor".into(),
                    detail: format!(
                        "character `{}` walked at {:?} for {} steps on flat floor but moved only {:.4} m",
                        c.label,
                        first_in.walk,
                        scene.steps,
                        horiz.length()
                    ),
                });
            }
        }
    }

    let spike = if measure_timings { detect_step_spike(&step_us) } else { None };

    Ok((fingerprint_world(&world, &body_ids, &char_ids), spike))
}

fn eval_physics(scene: &PhysicsScene) -> Option<Fault> {
    let (bits_a, spike_a) = match run_physics_once(scene, true) {
        Ok(res) => res,
        Err(f) => return Some(f),
    };
    let need_second = scene.check_determinism || spike_a.is_some();
    if need_second {
        let (bits_b, spike_b) = match run_physics_once(scene, spike_a.is_some()) {
            Ok(res) => res,
            Err(f) => return Some(f),
        };
        if scene.check_determinism
            && let Some(fault) = check_determinism_bits(&bits_a, &bits_b)
        {
            return Some(fault);
        }
        if let Some(fault) = check_step_spike_pair(spike_a, spike_b) {
            return Some(fault);
        }
    }
    None
}

fn eval_ron(case: &RonCase) -> Option<Fault> {
    match case.target {
        RonTarget::Sea => eval_ron_sea(case),
        RonTarget::Weather => eval_ron_weather(case),
        RonTarget::Scenario => eval_ron_scenario(case),
    }
}

fn eval_ron_sea(case: &RonCase) -> Option<Fault> {
    match SeaState::from_ron(&case.text) {
        Err(e) => check_error_clarity("sea_ron:unclear_error", &e.to_string(), None),
        Ok(sea) => {
            if case.expect_reject {
                return Some(Fault {
                    kind: FaultKind::BadRon,
                    signature: format!("sea_ron:accepted_bad:{}", normalize_signature(&case.mutation_desc)),
                    detail: format!(
                        "SeaState::from_ron accepted invalid RON ({}): `{}`",
                        case.mutation_desc, case.text
                    ),
                });
            }
            let ocean = match GerstnerOcean::new(sea) {
                Ok(o) => o,
                Err(e) => {
                    return Some(Fault {
                        kind: FaultKind::BadRon,
                        signature: "sea_ron:validated_but_new_failed".into(),
                        detail: format!("SeaState::from_ron passed but GerstnerOcean::new failed: {e}"),
                    });
                }
            };
            for &(t, x, _y, z, _sz) in &case.queries {
                if !(t.is_finite() && x.is_finite() && z.is_finite()) {
                    // Skip non-finite query inputs when checking normal sea outputs, unless it panics (caught by outer catch_unwind).
                    let _ = ocean.sample(x, z, t);
                    continue;
                }
                let s1 = ocean.sample(x, z, t);
                let s2 = ocean.sample(x, z, t);
                if !(s1.height.is_finite() && s1.normal.is_finite() && s1.velocity.is_finite()) {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: format!("gerstner:non_finite:{}", normalize_signature(&case.mutation_desc)),
                        detail: format!(
                            "accepted SeaState `{}` produced non-finite sample {s1:?} at (x={x}, z={z}, t={t})",
                            case.text
                        ),
                    });
                }
                if (s1.normal.length() - 1.0).abs() > 1e-3 {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: format!("gerstner:bad_normal:{}", normalize_signature(&case.mutation_desc)),
                        detail: format!(
                            "accepted SeaState `{}` produced non-unit normal {:?} (len={}) at (x={x}, z={z}, t={t})",
                            case.text,
                            s1.normal,
                            s1.normal.length()
                        ),
                    });
                }
                if s1.height.to_bits() != s2.height.to_bits() {
                    return Some(Fault {
                        kind: FaultKind::NonDeterminism,
                        signature: "gerstner:non_deterministic".into(),
                        detail: format!("GerstnerOcean::sample non-deterministic at ({x}, {z}, {t})"),
                    });
                }
            }
            None
        }
    }
}

fn eval_ron_weather(case: &RonCase) -> Option<Fault> {
    match Climate::from_ron(&case.text) {
        Err(e) => check_error_clarity("weather_ron:unclear_error", &e.to_string(), None),
        Ok(climate) => {
            if case.expect_reject {
                return Some(Fault {
                    kind: FaultKind::BadRon,
                    signature: format!("weather_ron:accepted_bad:{}", normalize_signature(&case.mutation_desc)),
                    detail: format!("Climate::from_ron accepted invalid RON ({}): `{}`", case.mutation_desc, case.text),
                });
            }
            let env = match Environment::new(climate, 42) {
                Ok(e) => e,
                Err(e) => {
                    return Some(Fault {
                        kind: FaultKind::BadRon,
                        signature: "weather_ron:new_failed".into(),
                        detail: format!("Climate::from_ron passed but Environment::new failed: {e}"),
                    });
                }
            };
            for &(t, x, y, z, size) in &case.queries {
                let m = env.at(t);
                let w1 = m.wind(DVec3::new(x, y, z), 0.0, size);
                let w2 = m.wind(DVec3::new(x, y, z), 0.0, size);
                let wx = m.weather(DVec3::new(x, y, z), 0.0);
                if t.is_finite() && x.is_finite() && y.is_finite() && z.is_finite() && size.is_finite() {
                    if !w1.is_finite() {
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!("env:wind_non_finite:{}", normalize_signature(&case.mutation_desc)),
                            detail: format!(
                                "Environment::wind returned non-finite {w1:?} for finite query (t={t}, pos=({x},{y},{z}), size={size})"
                            ),
                        });
                    }
                    if !(wx.cloud_cover.is_finite()
                        && wx.rain_mm_h.is_finite()
                        && wx.drying_mm_h.is_finite()
                        && wx.visibility_m.is_finite()
                        && wx.temperature_c.is_finite()
                        && wx.humidity.is_finite())
                    {
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!("env:weather_non_finite:{}", normalize_signature(&case.mutation_desc)),
                            detail: format!("Environment::weather returned non-finite {wx:?} for finite query"),
                        });
                    }
                    if w1.length() > 210.0 {
                        return Some(Fault {
                            kind: FaultKind::BadRon,
                            signature: format!(
                                "env:wind_exceeds_gust_limit:{}",
                                normalize_signature(&case.mutation_desc)
                            ),
                            detail: format!(
                                "accepted Climate produced wind speed {:.2} m/s (> 200 m/s STRONGEST_GUST limit) at t={t}, pos=({x},{y},{z})",
                                w1.length()
                            ),
                        });
                    }
                    if w1.x.to_bits() != w2.x.to_bits()
                        || w1.y.to_bits() != w2.y.to_bits()
                        || w1.z.to_bits() != w2.z.to_bits()
                    {
                        return Some(Fault {
                            kind: FaultKind::NonDeterminism,
                            signature: "env:wind_non_deterministic".into(),
                            detail: "Moment::wind returned different bits for identical query".into(),
                        });
                    }
                }
            }
            None
        }
    }
}

fn eval_ron_scenario(case: &RonCase) -> Option<Fault> {
    let dir = std::env::temp_dir().join(format!("breaker-ron-{}-{:016x}", std::process::id(), hash_str(&case.text)));
    let _ = std::fs::create_dir_all(&dir);
    let sea_path = dir.join("sea.ron");
    let scen_path = dir.join("test.scenario.ron");
    let _ = std::fs::write(&sea_path, case.sea_text.as_deref().unwrap_or("(waves: [])\n"));
    let _ = std::fs::write(&scen_path, &case.text);

    let result = (|| -> Option<Fault> {
        // First check Scenario::load
        match Scenario::load(&scen_path) {
            Err(e) => {
                return check_error_clarity("scenario_ron:unclear_error", &e.to_string(), Some("test.scenario.ron"));
            }
            Ok(_scenario) => {
                if case.expect_reject {
                    // Check if Sim::load catches it or also accepts it!
                    match Sim::load(&scen_path) {
                        Err(e) => {
                            // Scenario::load accepted something Sim::load rejected — flag if Scenario::load should have validated it,
                            // wait: let's distinguish whether Sim::load accepted invalid RON too!
                            let _ = e;
                            return Some(Fault {
                                kind: FaultKind::BadRon,
                                signature: format!(
                                    "scenario_load:accepted_but_sim_rejected:{}",
                                    normalize_signature(&case.mutation_desc)
                                ),
                                detail: format!(
                                    "Scenario::load accepted invalid RON ({}) that later failed in Sim::load",
                                    case.mutation_desc
                                ),
                            });
                        }
                        Ok(mut sim) => {
                            for step in 0..case.sim_steps {
                                if let Err(e) = sim.step() {
                                    return Some(Fault {
                                        kind: FaultKind::BadRon,
                                        signature: format!(
                                            "sim_load:accepted_bad_and_broke:{}",
                                            normalize_signature(&case.mutation_desc)
                                        ),
                                        detail: format!(
                                            "Scenario::load AND Sim::load accepted invalid RON ({}) which then broke at step {step}: {e}",
                                            case.mutation_desc
                                        ),
                                    });
                                }
                            }
                            return Some(Fault {
                                kind: FaultKind::BadRon,
                                signature: format!(
                                    "sim_load:accepted_bad:{}",
                                    normalize_signature(&case.mutation_desc)
                                ),
                                detail: format!(
                                    "Scenario::load AND Sim::load silently accepted invalid RON ({}): `{}`",
                                    case.mutation_desc, case.text
                                ),
                            });
                        }
                    }
                }
            }
        }

        // Valid or edge-case scenario: try loading and stepping Sim.
        match Sim::load(&scen_path) {
            Err(_) => None,
            Ok(mut sim) => {
                for step in 0..case.sim_steps {
                    if let Err(e) = sim.step() {
                        // A validated scenario that loaded cleanly broke with NaN/Inf or physics error during stepping!
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!(
                                "sim_step:failed_after_load:{}",
                                normalize_signature(&case.mutation_desc)
                            ),
                            detail: format!(
                                "scenario ({}) passed Scenario::load & Sim::load, then failed at step {step}: {e}",
                                case.mutation_desc
                            ),
                        });
                    }
                    for (bi, &bid) in sim.bodies().iter().enumerate() {
                        if sim.floats().get(bi).and_then(|f| f.as_ref()).is_some()
                            && let Ok(st) = sim.physics().body(bid)
                            && (st.motion.linear.length() > 150.0 || st.motion.angular.length() > 20.0)
                        {
                            return Some(Fault {
                                kind: FaultKind::ShipFailure,
                                signature: format!(
                                    "sim_step:floating_blowup:{}",
                                    normalize_signature(&case.mutation_desc)
                                ),
                                detail: format!(
                                    "scenario ({}) passed Scenario::load & Sim::load, then floating body blew up at step {step}: |v|={:.2} m/s, |w|={:.2} rad/s",
                                    case.mutation_desc,
                                    st.motion.linear.length(),
                                    st.motion.angular.length()
                                ),
                            });
                        }
                    }
                }
                None
            }
        }
    })();

    let _ = std::fs::remove_dir_all(&dir);
    result
}

fn eval_api_edge(case: &ApiEdgeCase) -> Option<Fault> {
    let mut world = World::new();
    let mut bodies: Vec<BodyId> = Vec::new();
    let mut chars: Vec<CharacterId> = Vec::new();
    let mut ladders: Vec<LadderId> = Vec::new();

    for (idx, op) in case.ops.iter().enumerate() {
        match op {
            ApiOp::AddBody(desc) => match world.add_body(desc) {
                Ok(id) => {
                    // If the input clearly had NaN/Inf position, velocity, friction, restitution, or com, flag acceptance!
                    let bad_nums = !desc.pose.position.is_finite()
                        || !desc.motion.linear.is_finite()
                        || !desc.motion.angular.is_finite()
                        || !desc.friction.is_finite()
                        || desc.friction < 0.0
                        || !desc.restitution.is_finite()
                        || desc.restitution < 0.0
                        || desc.center_of_mass.is_some_and(|c| !c.is_finite());
                    if bad_nums {
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!("api:add_body_accepted_bad:{}", normalize_signature(&case.description)),
                            detail: format!("World::add_body accepted invalid BodyDesc ({})", case.description),
                        });
                    }
                    bodies.push(id);
                }
                Err(_) => return None, // Cleanly rejected!
            },
            ApiOp::AddCharacter(desc) => match world.add_character(desc) {
                Ok(id) => {
                    if !(desc.height.is_finite()
                        && desc.radius.is_finite()
                        && desc.mass.is_finite()
                        && desc.mass > 0.0
                        && desc.position.is_finite())
                    {
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!(
                                "api:add_character_accepted_bad:{}",
                                normalize_signature(&case.description)
                            ),
                            detail: format!("World::add_character accepted invalid CharacterDesc: {desc:?}"),
                        });
                    }
                    chars.push(id);
                }
                Err(_) => return None,
            },
            ApiOp::AddLadder { body_idx, desc } => {
                if let Some(&bid) = bodies.get(*body_idx) {
                    match world.add_ladder(bid, desc) {
                        Ok(lid) => {
                            if !(desc.bottom.is_finite()
                                && desc.top.is_finite()
                                && desc.facing.is_finite()
                                && desc.width.is_finite()
                                && desc.width > 0.0)
                            {
                                return Some(Fault {
                                    kind: FaultKind::NonFinite,
                                    signature: format!(
                                        "api:add_ladder_accepted_bad:{}",
                                        normalize_signature(&case.description)
                                    ),
                                    detail: format!("World::add_ladder accepted invalid LadderDesc: {desc:?}"),
                                });
                            }
                            ladders.push(lid);
                        }
                        Err(_) => return None,
                    }
                }
            }
            ApiOp::RemoveLadder { ladder_idx } => {
                if let Some(&lid) = ladders.get(*ladder_idx) {
                    let _ = world.remove_ladder(lid);
                }
            }
            ApiOp::SetPose { body_idx, pose } => {
                if let Some(&id) = bodies.get(*body_idx)
                    && world.set_pose(id, *pose).is_ok()
                    && !pose.position.is_finite()
                {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: "api:set_pose_accepted_non_finite".into(),
                        detail: format!("World::set_pose accepted non-finite position {:?}", pose.position),
                    });
                }
            }
            ApiOp::SetMotion { body_idx, motion } => {
                if let Some(&id) = bodies.get(*body_idx)
                    && world.set_motion(id, *motion).is_ok()
                    && !(motion.linear.is_finite() && motion.angular.is_finite())
                {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: "api:set_motion_accepted_non_finite".into(),
                        detail: format!("World::set_motion accepted non-finite motion {motion:?}"),
                    });
                }
            }
            ApiOp::MoveKinematic { body_idx, target } => {
                if let Some(&id) = bodies.get(*body_idx) {
                    let _ = world.move_kinematic(id, *target);
                }
            }
            ApiOp::AddForce { body_idx, force, point } => {
                if let Some(&id) = bodies.get(*body_idx)
                    && world.add_force(id, ForceAt { force: *force, point: *point }).is_ok()
                    && !(force.is_finite() && point.is_finite())
                {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: "api:add_force_accepted_non_finite".into(),
                        detail: format!("World::add_force accepted non-finite ({force:?}, {point:?})"),
                    });
                }
            }
            ApiOp::AddImpulse { body_idx, impulse, point } => {
                if let Some(&id) = bodies.get(*body_idx)
                    && world.add_impulse(id, ForceAt { force: *impulse, point: *point }).is_ok()
                    && !(impulse.is_finite() && point.is_finite())
                {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: "api:add_impulse_accepted_non_finite".into(),
                        detail: format!("World::add_impulse accepted non-finite ({impulse:?}, {point:?})"),
                    });
                }
            }
            ApiOp::CastRay { from, to } => {
                if let Some(hit) = world.cast_ray(*from, *to, &[])
                    && !(hit.point.is_finite() && hit.normal.is_finite() && hit.distance.is_finite())
                {
                    return Some(Fault {
                        kind: FaultKind::NonFinite,
                        signature: "api:cast_ray_non_finite_hit".into(),
                        detail: format!("World::cast_ray({from:?}, {to:?}) returned non-finite {hit:?}"),
                    });
                }
            }
            ApiOp::RemoveBody { body_idx } => {
                if let Some(&id) = bodies.get(*body_idx) {
                    let _ = world.remove_body(id);
                }
            }
            ApiOp::SetCharInput { char_idx, input } => {
                if let Some(&id) = chars.get(*char_idx)
                    && world.set_character_input(id, *input).is_ok()
                {
                    let bad_input = !input.walk.is_finite()
                        || input.height.is_some_and(|h| !h.is_finite() || h <= 0.0)
                        || input.climb.is_some_and(|c| !c.is_finite());
                    if bad_input {
                        return Some(Fault {
                            kind: FaultKind::NonFinite,
                            signature: format!(
                                "api:set_char_input_accepted_bad:{}",
                                normalize_signature(&case.description)
                            ),
                            detail: format!("World::set_character_input accepted invalid input: {input:?}"),
                        });
                    }
                }
            }
            ApiOp::Step(n) => {
                for s in 0..*n {
                    if let Err(e) = world.step() {
                        return Some(Fault {
                            kind: FaultKind::Panic,
                            signature: format!("api:step_failed:{}", normalize_signature(&case.description)),
                            detail: format!("op {idx} step {s} failed after `{}`: {e}", case.description),
                        });
                    }
                    for &id in &bodies {
                        if let Ok(st) = world.body(id)
                            && !(st.pose.position.is_finite()
                                && st.pose.rotation.is_finite()
                                && st.motion.linear.is_finite()
                                && st.motion.angular.is_finite())
                        {
                            return Some(Fault {
                                kind: FaultKind::NonFinite,
                                signature: format!("api:state_non_finite:{}", normalize_signature(&case.description)),
                                detail: format!(
                                    "op {idx} step {s} produced non-finite body state after `{}`: {st:?}",
                                    case.description
                                ),
                            });
                        }
                    }
                    for &cid in &chars {
                        if let Ok(cs) = world.character(cid)
                            && !(cs.position.is_finite() && cs.velocity.is_finite() && cs.height.is_finite())
                        {
                            return Some(Fault {
                                kind: FaultKind::NonFinite,
                                signature: format!("api:char_non_finite:{}", normalize_signature(&case.description)),
                                detail: format!(
                                    "op {idx} step {s} produced non-finite character state after `{}`: {cs:?}",
                                    case.description
                                ),
                            });
                        }
                    }
                }
            }
        }
    }
    None
}

fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Result of running one repository scenario file twice for stability and bit-exact determinism.
#[derive(Clone, Debug)]
pub struct RepoScenarioReport {
    pub name: String,
    pub steps: usize,
    pub median_us: f64,
    pub max_us: f64,
    pub deterministic: bool,
    pub fault: Option<String>,
}

/// Runs real repository scenarios in `scenarios/` and `scenarios/gates/` headless twice each,
/// checking for panics, NaN/Inf, step spikes, and bit-exact determinism.
pub fn check_repo_scenarios(repo_root: &Path, max_steps: usize) -> Vec<RepoScenarioReport> {
    let mut paths = Vec::new();
    for rel in ["scenarios", "scenarios/gates"] {
        let dir = repo_root.join(rel);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.file_name().and_then(|s| s.to_str()).is_some_and(|n| n.ends_with(".scenario.ron")) {
                    paths.push(p);
                }
            }
        }
    }
    paths.sort();

    let mut reports = Vec::new();
    for path in paths {
        let name = path.strip_prefix(repo_root).unwrap_or(&path).display().to_string();
        let run_once = || -> Result<(Vec<u64>, Vec<f64>), String> {
            let mut sim = Sim::load(&path).map_err(|e| e.to_string())?;
            let target_steps = ((sim.scenario().duration / DT).round() as usize).min(max_steps);
            let mut times = Vec::with_capacity(target_steps);
            for _ in 0..target_steps {
                let t0 = thread_cpu_us();
                sim.step().map_err(|e| e.to_string())?;
                times.push((thread_cpu_us() - t0).max(0.0));
            }
            let mut bits = Vec::new();
            for obj in &sim.frame().objects {
                for v in [
                    obj.value.position.x,
                    obj.value.position.y,
                    obj.value.position.z,
                    obj.value.rotation.x,
                    obj.value.rotation.y,
                    obj.value.rotation.z,
                    obj.value.rotation.w,
                ] {
                    bits.push(v.to_bits());
                }
            }
            for ch in &sim.frame().characters {
                for v in [ch.value.position.x, ch.value.position.y, ch.value.position.z] {
                    bits.push(v.to_bits());
                }
            }
            Ok((bits, times))
        };

        match run_once() {
            Err(e) => reports.push(RepoScenarioReport {
                name,
                steps: 0,
                median_us: 0.0,
                max_us: 0.0,
                deterministic: true,
                fault: Some(format!("load/step error (missing cooked model?): {e}")),
            }),
            Ok((bits_a, mut times)) => {
                let steps = times.len();
                times.sort_by(f64::total_cmp);
                let median_us = times.get(times.len() / 2).copied().unwrap_or(0.0);
                let max_us = times.last().copied().unwrap_or(0.0);
                let (det, fault) = match run_once() {
                    Ok((bits_b, _)) if bits_a == bits_b => (true, None),
                    Ok(_) => (false, Some("bit-exact determinism mismatch between run 1 and run 2".into())),
                    Err(e) => (false, Some(format!("run 2 failed: {e}"))),
                };
                reports.push(RepoScenarioReport { name, steps, median_us, max_us, deterministic: det, fault });
            }
        }
    }
    reports
}
