//! Automatic delta-minimizer / shrinker that reduces any failing `SceneSpec` to the smallest
//! scene that still triggers the exact same `(FaultKind, signature)`.

use crate::checks::{Fault, evaluate};
use crate::scenes::*;
use eng_core::{DQuat, Motion};
use eng_ocean::SeaState;

/// Outcome of shrinking a failing scene.
#[derive(Clone, Debug)]
pub struct ShrinkResult {
    pub minimal: SceneSpec,
    pub fault: Fault,
    pub attempts: usize,
    pub summary: String,
}

/// Shrinks `spec` while preserving `(initial_fault.kind, initial_fault.signature)`.
pub fn shrink(spec: &SceneSpec, initial_fault: &Fault) -> ShrinkResult {
    let mut attempts = 0usize;
    let target_kind = initial_fault.kind;
    let target_sig = initial_fault.signature.clone();

    let mut test = |cand: &SceneSpec| -> Option<Fault> {
        attempts += 1;
        evaluate(cand).filter(|f| f.kind == target_kind && f.signature == target_sig)
    };

    match spec {
        SceneSpec::Physics(scene) => {
            let orig_steps = scene.steps;
            let orig_bodies = scene.bodies.len();
            let orig_chars = scene.characters.len();
            let (min_scene, last_fault) = shrink_physics(scene.clone(), initial_fault.clone(), &mut test);
            let summary = format!(
                "steps {}->{}, bodies {}->{}, chars {}->{} ({attempts} checks)",
                orig_steps,
                min_scene.steps,
                orig_bodies,
                min_scene.bodies.len(),
                orig_chars,
                min_scene.characters.len(),
            );
            ShrinkResult { minimal: SceneSpec::Physics(min_scene), fault: last_fault, attempts, summary }
        }
        SceneSpec::Ron(case) => {
            let orig_q = case.queries.len();
            let orig_steps = case.sim_steps;
            let (min_case, last_fault) = shrink_ron(case.clone(), initial_fault.clone(), &mut test);
            let summary = format!(
                "queries {}->{}, sim_steps {}->{} ({attempts} checks)",
                orig_q,
                min_case.queries.len(),
                orig_steps,
                min_case.sim_steps,
            );
            ShrinkResult { minimal: SceneSpec::Ron(min_case), fault: last_fault, attempts, summary }
        }
        SceneSpec::ApiEdge(case) => {
            let orig_ops = case.ops.len();
            let (min_case, last_fault) = shrink_api_edge(case.clone(), initial_fault.clone(), &mut test);
            let summary = format!("ops {}->{} ({attempts} checks)", orig_ops, min_case.ops.len());
            ShrinkResult { minimal: SceneSpec::ApiEdge(min_case), fault: last_fault, attempts, summary }
        }
    }
}

fn shrink_physics(
    mut cur: PhysicsScene,
    mut last_fault: Fault,
    test: &mut impl FnMut(&SceneSpec) -> Option<Fault>,
) -> (PhysicsScene, Fault) {
    // 1. Binary search step count down to the minimum needed.
    if cur.steps > 1 {
        let mut lo = 1usize;
        let mut hi = cur.steps;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let mut cand = cur.clone();
            cand.steps = mid;
            if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
                cur = cand;
                last_fault = f;
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
    }

    // 2. Drop rays if unnecessary.
    if !cur.rays.is_empty() {
        let mut cand = cur.clone();
        cand.rays.clear();
        if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
            cur = cand;
            last_fault = f;
        }
    }

    // 3. Remove characters one by one from the end.
    let mut i = cur.characters.len();
    while i > 0 {
        i -= 1;
        let mut cand = cur.clone();
        cand.characters.remove(i);
        if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
            cur = cand;
            last_fault = f;
        }
    }

    // 3b. Remove ladders one by one from the end.
    let mut i = cur.ladders.len();
    while i > 0 {
        i -= 1;
        let mut cand = cur.clone();
        cand.ladders.remove(i);
        if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
            cur = cand;
            last_fault = f;
        }
    }

    // 4. Remove bodies one by one from the end (fixing supported_by and ladder body_idx references cleanly).
    let mut i = cur.bodies.len();
    while i > 0 {
        i -= 1;
        let mut cand = cur.clone();
        cand.bodies.remove(i);
        for b in &mut cand.bodies {
            if let Some(sup) = b.supported_by {
                if sup == i {
                    b.supported_by = None;
                } else if sup > i {
                    b.supported_by = Some(sup - 1);
                }
            }
        }
        cand.ladders.retain(|l| l.body_idx != i);
        for l in &mut cand.ladders {
            if l.body_idx > i {
                l.body_idx -= 1;
            }
        }
        if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
            cur = cand;
            last_fault = f;
        }
    }

    // 5. Simplify water if Gerstner has multiple waves.
    if let WaterSpec::Gerstner(ref sea) = cur.water {
        let mut cand_none = cur.clone();
        cand_none.water = WaterSpec::None;
        if let Some(f) = test(&SceneSpec::Physics(cand_none.clone())) {
            cur = cand_none;
            last_fault = f;
        } else if sea.waves.len() > 1 {
            let mut waves = sea.waves.clone();
            let mut w = waves.len();
            while w > 0 {
                w -= 1;
                let mut next_waves = waves.clone();
                next_waves.remove(w);
                let mut cand = cur.clone();
                cand.water = WaterSpec::Gerstner(SeaState { waves: next_waves.clone() });
                if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
                    waves = next_waves;
                    cur = cand;
                    last_fault = f;
                }
            }
        }
    }

    // 6. Simplify body initial motion & rotation toward identity where possible.
    for idx in 0..cur.bodies.len() {
        if cur.bodies[idx].desc.pose.rotation != DQuat::IDENTITY {
            let mut cand = cur.clone();
            cand.bodies[idx].desc.pose.rotation = DQuat::IDENTITY;
            if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
                cur = cand;
                last_fault = f;
            }
        }
        if cur.bodies[idx].desc.motion != Motion::default() {
            let mut cand = cur.clone();
            cand.bodies[idx].desc.motion = Motion::default();
            if let Some(f) = test(&SceneSpec::Physics(cand.clone())) {
                cur = cand;
                last_fault = f;
            }
        }
    }

    (cur, last_fault)
}

fn shrink_ron(
    mut cur: RonCase,
    mut last_fault: Fault,
    test: &mut impl FnMut(&SceneSpec) -> Option<Fault>,
) -> (RonCase, Fault) {
    // Reduce queries to a single minimal query if possible.
    if cur.queries.len() > 1 {
        for q in cur.queries.clone() {
            let mut cand = cur.clone();
            cand.queries = vec![q];
            if let Some(f) = test(&SceneSpec::Ron(cand.clone())) {
                cur = cand;
                last_fault = f;
                break;
            }
        }
    }
    // Binary search sim_steps down to 0.
    if cur.sim_steps > 0 {
        let mut lo = 0usize;
        let mut hi = cur.sim_steps;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let mut cand = cur.clone();
            cand.sim_steps = mid;
            if let Some(f) = test(&SceneSpec::Ron(cand.clone())) {
                cur = cand;
                last_fault = f;
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
    }
    (cur, last_fault)
}

fn shrink_api_edge(
    mut cur: ApiEdgeCase,
    mut last_fault: Fault,
    test: &mut impl FnMut(&SceneSpec) -> Option<Fault>,
) -> (ApiEdgeCase, Fault) {
    // Shrink Step(n) counts first.
    for i in 0..cur.ops.len() {
        if let ApiOp::Step(n) = cur.ops[i]
            && n > 1
        {
            let mut lo = 0usize;
            let mut hi = n;
            while lo < hi {
                let mid = lo + (hi - lo) / 2;
                let mut cand = cur.clone();
                if mid == 0 {
                    cand.ops.remove(i);
                } else {
                    cand.ops[i] = ApiOp::Step(mid);
                }
                if let Some(f) = test(&SceneSpec::ApiEdge(cand.clone())) {
                    cur = cand;
                    last_fault = f;
                    hi = mid;
                    if mid == 0 {
                        break;
                    }
                } else {
                    lo = mid + 1;
                }
            }
        }
    }
    // Drop ops from the end if not needed.
    let mut i = cur.ops.len();
    while i > 1 {
        i -= 1;
        let mut cand = cur.clone();
        cand.ops.remove(i);
        if let Some(f) = test(&SceneSpec::ApiEdge(cand.clone())) {
            cur = cand;
            last_fault = f;
        }
    }
    (cur, last_fault)
}
