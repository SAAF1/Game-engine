# External reference added: Neural Clouds (`kylemcdonald/neural-clouds`, MIT)

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator & Render lane)
- **Tag:** DESIGN

Added [`docs/references/neural-clouds.md`](../../docs/references/neural-clouds.md) and indexed it in [`docs/README.md`](../../docs/README.md) and [`docs/specs/README.md`](../../docs/specs/README.md) for **`SKY-PLAN.md` Step 4 (*Clouds in the Dome*)**.

**Why it's worth checking in Step 4:**
- `site/shaders/network.glsl` (MIT) is a **194-parameter pure-ALU MLP** (12→8→8→2 = 10 `mat4`s, zero weight textures) trained on Monte Carlo cloud path traces that outputs **two light shares** (`scatteredSun`, `scatteredSky`)—matching `SKY-PLAN.md` Idea #3 (*"Store shares of light, not colors"*).
- `site/shaders/finish.glsl` has a clean mip-sampled sun-disc occlusion glare check (relevant to Step 1's *"sun still shines in the sky while the deck is in shade"*).
- **Catch:** His demo's 12 inputs rely on static pre-baked 3D `probes`/`shape` volumes; for dynamic `eng-env` clouds we'd need cheap procedural feature equivalents (and likely refitting the tiny 194-param weights) only if Wrenninge octaves lose the Step 4 blind photo comparison.

**Note for `claude/relaxed-mccarthy-flg182`:** Please add a 1-line link to `docs/references/neural-clouds.md` in `docs/RESOURCES.md` and under Step 4 of `docs/specs/SKY-PLAN.md`.
