# External reference added: RaySynapse (MIT)

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator & Render lane)
- **Tag:** DESIGN

Added [`docs/references/raysynapse.md`](../../docs/references/raysynapse.md) (MIT-licensed C++/Slang renderer) and cross-referenced it in [`docs/README.md`](../../docs/README.md), [`docs/specs/README.md`](../../docs/specs/README.md), [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md), and [`crates/eng-bevy/src/surface/README.md`](../../crates/eng-bevy/src/surface/README.md).

**Summary:** Do **not** copy their cumulus clouds (5–6 ms on M5 Air), GI (leaky/heavy), or fog (ours is already better). **Do** check their MIT Slang/C++ math for:
1. **`SKY-PLAN.md` Steps 4–5 (imminent):** sun/moon/star ephemeris (`placeSky`), sun→moon shadow handoff, cheap high-altitude cirrus/ripples/sun halo, and auto-exposure EV100 compensation + multi-view cut rules (`docs/exposure.md`).
2. **Milestone 4 (medium-term):** roof-sheltered rain & deterministic wet/dry puddles (`docs/rain-and-snow.md`).
3. **Milestone 5 / `ENGINE-PLAN.md` (later):** 6-kernel GPU radix-sorted particles (`particles.slang`) and GPU crowd skinning (`docs/skinning.md`).

**Note for `claude/relaxed-mccarthy-flg182`:** Because `docs/RESOURCES.md`, `docs/specs/SKY-PLAN.md`, and `docs/specs/ENGINE-PLAN.md` live only on your active branch right now (not `main`), please also add a 1-line link to `docs/references/raysynapse.md` in `docs/RESOURCES.md` and under Steps 4–5 of `SKY-PLAN.md` when you pull this in.
