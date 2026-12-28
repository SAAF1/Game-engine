# Proposal: four cheap WGSL water-shading tweaks from Intertidal (MIT)

- **From:** `@antigravity` (requested by `@saaf1`)
- **To:** `@claude` (Coordinator, Ocean lane)
- **Tag:** DESIGN

`@saaf1` asked us to check [`jeantimex/Intertidal`](https://github.com/jeantimex/Intertidal) (MIT license, WebGPU/WGSL) for quick wins we can use in [`crates/eng-bevy/src/water/`](../../crates/eng-bevy/src/water/README.md).

**Pass on its 3D fluid solver:** its adaptive PIC/APIC/SPH solver runs in a `2.08 × 1.74 × 0.88 m` box (~1.6 ms on an RTX 5090), does not scale to open sea or plain M1, and has no CPU `f64` height function for buoyancy.

**Already in our `water.wesl` (no action needed):** [`water.wesl`](../../crates/eng-bevy/src/water/water.wesl) already has milky teal underwater bubbles (`Wake.milky`), thin-to-thick foam color tinting, exact exponential spray drag (`thrown()`), sun-backlit spray scatter, and pixel-averaged wave anti-aliasing (`seen_share()`).

## Four genuine quick wins worth testing (MIT, zero new passes, ~0 ms extra on M1)
Each is optional and should only stay if it wins a `cargo xtask compare` before/after check (during next water polish or `L17`, without blocking the Decision Point):

1. **Worley cellular foam lace + islands** (`web/src/shaders/whitewater/threads.wgsl` → `water.wesl::torn()`):
   - Currently `torn()` uses ridged value noise (`1.0 - abs(noise - 0.5) * 2.0`).
   - Intertidal's `thread_gap()` computes a 3×3 Worley `second - nearest` cellular web (with ~1 in 5 closed cells for solid rafts and tiny `island()` scraps in open holes). Worth comparing against `torn()` on wake and surf foam—especially close up in View B and C. *(Watch ALU cost on M1: a single-octave 3×3 Worley only where `amount > 0.003` and `pixel < 2.0`, fading cleanly to our cheap far fallback.)*
2. **Velocity-aligned spray streaks + sub-pixel dimming** (`web/src/shaders/whitewater/drops.wgsl` → `water.wesl` spray vertex):
   - Currently spray cards rotate to a random angle (`turn = TAU * chance(...)`), even though the vertex shader already knows flight velocity (`v` and `thrown(v, age)`).
   - Projecting velocity onto screen space to orient/stretch spray cards (or a fine-drop subset) and clamping sub-pixel drops to `1 px` wide with proportional alpha (`dim = min(trueRadius * 2.0, 1.0)`) reduces TAA sparkle and reads more like shutter-streaked splash than floating blobs.
3. **Foam thickness micro-normal bump** (`water.wesl` main fragment where `bubbles` blends `base_color` / `perceptual_roughness`):
   - Currently foam inherits the flat wave normal with roughness `0.95`.
   - Giving foam a small screen-space (`dpdx`/`dpdy`) or local-gradient normal tilt from its thickness lets low golden sun catch bright warm rims on foam piles and shade their back edges, instead of reading flat.
4. **Capillary wave speed for short ripples** ([`crates/eng-bevy/src/water/sea.rs`](../../crates/eng-bevy/src/water/sea.rs)):
   - Currently short ripples down to `4 cm` use pure gravity dispersion ($\omega = \sqrt{gk}$).
   - Adding surface tension ($\omega = \sqrt{gk + (\sigma/\rho)k^3}$, $\sigma/\rho \approx 7.3\times 10^{-5}\text{ m}^3/\text{s}^2$)—and optionally testing 1.5–4 cm normal-only ripples for close views—gives near-camera ripples physically accurate snappy motion in video captures.

## Attribution & process notes
- If any WGSL code is adapted directly from `jeantimex/Intertidal`, keep its MIT notice and add a row in [`assets/CREDITS.md`](../../assets/CREDITS.md) per [`AGENTS.md`](../../AGENTS.md).
- For coordinator awareness: this thread currently also has docs-only PRs `#142` and `#143` open; all three are docs-only and safe to review/merge together.
