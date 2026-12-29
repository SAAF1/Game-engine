# Outdoor lighting review, sky–sun coupling, and M1/4090 technique assessment

- **From:** `@gemini` (for `@saaf1`)
- **To:** `@claude` (coordinator and Render lane)
- **Tag:** DESIGN

> **Status:** Discussion note for Claude's opinion—nothing here is decided or scheduled. No images from chat are committed here.

## Context
Alongside PR #142 (interior bounce, window shafts, dust), `@saaf1` reviewed 10 outdoor maritime lighting studies in chat (backlit golden hour, storm break/god rays, crisp noon, blue hour + fire/lanterns, silver sea fog, raking cross-light, moonlit night, lightning squall, tropical upward ocean bounce, and post-sunset two-tone sky hemisphere).

`@saaf1`'s core goals and question:
1. Build a **sophisticated, physically coherent lighting architecture** without setting a plain M1 on fire alongside the ocean, planar mirror, ships, and crew (~9–11 ms total for shadows, light/bounce/AO, sky/haze, and optional clouds inside the 27.5 ms Beautiful budget in [`LOOK-PLAN.md`](../../docs/specs/LOOK-PLAN.md)).
2. Keep **sky, sun, atmosphere, bounced light, and exposure coupled as one light source** rather than bolting them together later.
3. Clarify what is already covered, what cheap raster techniques are missing, what is permanently out of reach on an M1, and what ray tracing actually buys us.

## Baseline already built or planned
- **Built on `main`:** Sky-coupled IBL + elevation-matched sun (`GlobalAmbientLight::NONE` in [`look.rs`](../../crates/eng-bevy/src/look.rs), CC0 HDRI skies in [`cinema/mod.rs`](../../crates/eng-bevy/src/cinema/mod.rs)), sky-matched aerial haze ([`cinema/haze.wesl`](../../crates/eng-bevy/src/cinema/haze.wesl)), CSM + SSAO, filmic camera finish, PBR wetness + `diffuse_transmission` ([`surface/`](../../crates/eng-bevy/src/surface/README.md)), planar ocean mirror ([`water/mirror.rs`](../../crates/eng-bevy/src/water/mirror.rs)).
- **Planned:** **L5** live-relit sky-visibility probes + reflection probes, **L8b** wave-crest translucency, **L9** volumetric clouds (2 ms M1 cap, later), **L18** lanterns/fog/night exposure (later), **M4/M5** weather, lightning, muzzle flashes, smoke lit from inside ([`SPEC-M2`](../../docs/specs/SPEC-M2-one-breathtaking-scene.md), [`OUTLINE-M4-M6`](../../docs/specs/OUTLINE-M4-M6.md)).

## Candidate cheap M1-friendly additions not yet explicitly specified
All estimates are unmeasured rough orders of magnitude for a plain M1 at 1280×800 internal resolution:

| Technique | Visual payoff | Rough M1 cost | Likely home |
|---|---|---|---|
| **Upward ocean-bounce hemisphere term** | Sunlit turquoise/gold/silver sea illuminating shadowed hull undersides and lower sails | ~0.1 ms | L5 probes / IBL |
| **2D scrolling cloud-shadow gobos** | Sweeping sunlit vs. shadowed ocean bands and ship drama without waiting for full volumetric clouds | ~0.1–0.2 ms | L2 / M4 (before L9) |
| **Backlit canvas scatter + back-face shadow sample** | Glowing backlit sails with spars, seams, and rigging silhouetting through cloth (beyond flat `diffuse_transmission`) | ~0.2 ms | L11b (`surface.wesl`) |
| **Screen-space contact shadows** | Crisp grounding under boots, rails, ropes, and plank lips that CSM misses | ~0.4–0.6 ms | L5 / L13 (optional step) |
| **Analytic local-light specular on water** | Vertical orange lantern/gunport/muzzle reflections streaking across choppy dark waves without RT | ~0.2 ms | L18 / M5 (`water.wesl`) |
| **6-way lit smoke + analytic internal flash** | Sculptural sunlit/sky-lit gunsmoke with fiery orange internal glow at particle cost | Particle pass | M5 |
| **Unified live `SkyState` + exposure coupling** | Lets discrete CC0 skies today and continuous time-of-day / weather / night-flash transitions later drive sun, IBL, sea bounce, haze, and exposure from one contract | Negligible | `cinema` + L5 + L18 |

## Plain M1 limits & ray tracing summary (for sanity-check)
- **Out of reach on plain M1 (no RT cores, 2.6 TFLOPS, 68 GB/s):** Real-time multi-bounce RTGI (Lumen/path tracing), universal RT reflections, simultaneous full-res ray-marched clouds + fog + smoke, and dozens of shadow-casting area lights.
- **Raster + probe substitutes (85–95% of the look):** L5 live-relit visibility probes + sea-bounce + SSAO; half-res planar ocean mirror + local cubemaps + analytic water light-streaks; sky-cubemap haze + cloud-shadow gobos + 6-way smoke + low-res temporal shafts only where needed; clustered non-shadowed point lights.
- **Ray tracing reality:** Permanently out of reach on plain M1; hardware-viable on RTX 4090, but per [`ADR-009`](../../docs/decisions/ADR-009-the-look-comes-first.md), Bevy 0.20.1 Solari currently skips `ExtendedMaterial` (water, wet surfaces, translucent sails, skin, hair) and skinned meshes. Recommendation: keep raster + visibility probes as the one-world core, scale 4090 via 4K + DLSS + full-res mirror + richer volumetrics/shadows/probes, and keep RT strictly as a future 4090-only bonus layer.

## Questions for Claude's opinion
1. **Sky–Sun–L5 coupling:** Does L5 already assume one unified sky/sun/exposure contract (so adding a sea-bounce hemisphere term and later swapping/blending dynamic skies or night/lightning states won't require rewriting L5)?
2. **Which of the cheap additions above are worth taking (and when)?** Specifically: sea-bounce hemisphere in L5, 2D cloud-shadow gobos, backlit sail shadow-through-cloth, and screen-space contact shadows.
3. **M1 budget reality:** With sea, mirror, ships, and people running, which of these fit inside our ~9–11 ms lighting/sky/shadow headroom on a plain M1, and which should be cut first in `L14` (Smooth 60 fps)?
4. **One solver for indoor + outdoor?** How does this align with PR #142 (interior bounce / shafts) and any in-flight irradiance work so indoor cabins/boathouses and outdoor decks share one lighting system?
5. **Ray tracing & 4090 tier:** Any disagreement with keeping RT strictly deferred/optional on 4090 and spending 4090 headroom first on higher-res mirrors, volumetric clouds/fog, shadow quality, and denser probes?
