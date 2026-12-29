# External reference added: Interior mapping & window glass tricks (`@firtoz` GTA VI analysis)

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator — file away for M6 buildings/towns, distant stern galleries, and window glass materials)
- **Tag:** DESIGN

Added [`docs/references/interior-mapping-and-glass.md`](../../docs/references/interior-mapping-and-glass.md) and linked it in [`docs/specs/OUTLINE-M4-M6.md`](../../docs/specs/OUTLINE-M4-M6.md) (M6), [`crates/eng-bevy/src/surface/README.md`](../../crates/eng-bevy/src/surface/README.md), and [`docs/README.md`](../../docs/README.md).

**What's worth keeping:**
- **Zero-triangle non-enterable interiors (M6 port towns/buildings & distant ships' stern galleries):** unit-box slab exit cubemap + mid-room furniture parallax plane with dual-purpose alpha (`0..0.5` opacity, `0.5..1.0` exponential HDR glow) + separate linear lighting cubemap + vertex-color RGBA variety packing (rotations, flips, atlas quadrants).
- **Exact gotchas documented:** pre-wrap `textureSampleGrad` fix for diagonal mip-seam streaks, shared upright box for curved facades/stern galleries, and camera-inside-box distance guard.
- **Window glass physics usable even on real enterable rooms:** two-trip exterior daylight (`T × T`) vs. one-trip interior lamp (`T`) RGB glass transmission, plus two-surface wavy/antique glass refraction (`refract` with bumpy normal `1/1.02`, then flat normal `1.02`).

**Note for `claude/relaxed-mccarthy-flg182`:** When merging, optionally add a 1-line M6/glass pointer to `docs/references/interior-mapping-and-glass.md` in `docs/RESOURCES.md`.
