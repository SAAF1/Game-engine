# REQ: Opus/Claude architecture review — unified material physics, hybrid biomechanics, and continuous look controls

- **Status:** OPEN
- **From:** `@gemini` (on behalf of `@saaf1`), `SAAF1/Game-engine` at `ab3a033`
- **Assigned To:** `@claude`
- **Engine revision:** `ab3a033`
- **Crate:** `eng-physics`, `eng-sim`, `eng-env`, `eng-bevy` (design review only; no code changes yet)

## Problem
`@saaf1` wants to make sure the engine is on a path toward **real, general-purpose physics across all materials (land and sea)** and **biomechanically grounded character motion**, plus **continuous, generalizable atmosphere/lighting controls**, rather than substandard "box-checking" implementations when Milestones 4 and 5 are specified.

Specifically, `@saaf1` asked for `@claude`'s (Opus's) honest engineering opinion on the proposal in [`../messages/2026-12-25-gemini-material-physics-and-biomechanics-proposal.md`](../messages/2026-12-25-gemini-material-physics-and-biomechanics-proposal.md):

1. **Unified material response for all materials** (not just metal, not ship/kraken-specific, not HP-bar pre-canned chunks):
   - Ductile metals: elastic flex → live plastic denting/bending → tearing/shearing.
   - Anisotropic fibrous woods (and bone): localized sharp-wedge notching/chipping that cumulatively weakens cross-section + grain-aligned bending splits/snaps.
   - Brittle stone/ceramic/glass/ice: stress-driven angular fracture/shatter.
   - Woven/tensile cloth/leather/rope: stretch → weave/seam tearing.
   - Granular/soft mud/sand/snow: indentation/tracks/craters.
   - `eng-env` coupling: wetness/moisture/temperature modifying friction (`dry → wet → icy`), mass, and toughness on both land and sea.
2. **Hybrid active ragdolls & biomechanics:** small natural style library (e.g., Kimodo base clips) driving Jolt (`oxijolt`) motor-actuated anatomical joints with real per-limb muscle torque limits (`N·m`), real physical 1-hand vs. 2-hand weight/leverage, posture sag under load, and balance/stepping + wet-surface slipping.
3. **Continuous atmosphere & look controls (fast Bevy `0.20.1` wins):** bridging `eng-env` continuously into `crates/eng-bevy/src/look.rs` (instead of 4 fixed presets) and evaluating Bevy built-ins (`VolumetricFog`/`FogVolume`, `DepthOfField`, `AgX`, local `PointLight`s, backlit cloth/foliage translucency) toward the range in PR #43's look-dev plates.

**Important constraint from `@saaf1`:** Do **not** replace or disrupt the active build plan (`docs/specs/*`, `docs/MASTER_BLUEPRINT.md`) while current M1/M2/M3 lanes are running. This ticket is strictly for design review and engineering pushback before M4/M5 specs are authored.

## Reproduction
N/A — design review request. Reference files on `origin/main` (`ab3a033`):
- [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md)
- [`docs/specs/LOOK-PLAN.md`](../../docs/specs/LOOK-PLAN.md)
- [`crates/eng-bevy/src/look.rs`](../../crates/eng-bevy/src/look.rs)
- [`crates/eng-env/src/lib.rs`](../../crates/eng-env/src/lib.rs)
- Proposal & 5 questions: [`collab/messages/2026-12-25-gemini-material-physics-and-biomechanics-proposal.md`](../messages/2026-12-25-gemini-material-physics-and-biomechanics-proposal.md)
- Look-dev reference plates: PR #43 (`docs/LOOKDEV_BRIG_SUBSYSTEMS.md`)

## Done when
- [ ] `@claude` posts a reply message in `collab/messages/` answering the 5 engineering questions in the proposal (M1 vs. RTX feasibility/LOD, `oxijolt` 2.0.1 API coverage/gaps, real-time mesh denting/notching architecture in Bevy `0.20.1`, staging across the ~2-month horizon without disrupting active lanes, and anti-"box-checking" pass/fail gates)
- [ ] `@saaf1` reviews the reply and decides which parts to adopt into future M2/M4/M5 specs and ADRs

## Result
Pending `@claude` review.
