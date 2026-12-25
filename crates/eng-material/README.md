# eng-material

Deterministic, Bevy-free unified material response and fracture solver (Milestone 5 trial).

General-purpose across land and sea (timbers, railings, masts, stone walls, steel plates, bronze fittings, glass panes, clay/mud/snow) — driven by real SI material constants and physical impacts rather than HP bars or pre-canned breaking animations.

## Units and axes
- SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), Newtons (`N`), Pascals (`Pa`), Joules (`J`).
- Pure-Rust `libm` math (`f64`, `glam::DVec2` / `DVec3`) for bit-exact determinism across platforms.

## Jolt compatibility note
Jolt forbids triangle-mesh colliders on moving dynamic bodies. Accordingly, `eng-material` never relies on dynamic triangle-mesh collider rebuilds:
- **Sub-fracture damage** (metal dents, wood notches, granular craters) outputs compact deformation records (`DentPocket`, `BeamNotch`, `GranularCrater`) for visual vertex/displacement shader updates and structural weakening.
- **Fracture outcomes** (`ChildBeamPiece`, `BrittleFragment`) are convex by construction so they spawn directly as Jolt convex-hull / box / cylinder / compound shapes.

## Public API
- [`MaterialProfile`], [`MaterialClass`], [`EnvironmentState`] — unified SI physical constants for all five material classes (`Ductile`, `AnisotropicFibrous`, `Brittle`, `WovenTensile`, `GranularSoft`), RON-serializable, with built-in presets (`mild_steel`, `cast_bronze`, `white_oak`, `scots_pine`, `granite`, `limestone`, `soda_lime_glass`, `earth_clay`, `packed_snow`) and continuous wetness/freezing modulation (`dry -> wet -> icy`).
- [`Impact`], [`ContactShape`] — real mass, velocity, normal, direction, and contact geometry (`SharpEdge`, `BluntSphere`, `FlatFace`).
- [`StructuralBeam`] — stateful Euler-Bernoulli beam (`Cantilever`, `SimplySupported`, `FixedFixed`; rectangular or circular) tracking cumulative sharp-edge wood/metal notches, Peterson stress concentration, ductile plastic bending, and dynamic snapping into convex child beams + grain-aligned splinters.
- [`evaluate_surface_impact`] — unified surface response: Hertzian elastic rebound, Brinell/Meyer plastic denting, de Marre / shear-plug perforation, Griffith-scaled convex radial-ring brittle shatter, and granular craters.

## Demo
```bash
cargo run --release -p eng-material --example demo
```

## Textbook checks
Verified automatically by `cargo test -p eng-material`:

| Check | Reference | Result |
|---|---|---|
| Dry white oak beam breaking load (`2 m`, `80x100 mm`) | Euler-Bernoulli `F = 4 MOR S / L = 28,000 N` | Exact (`< 1e-6`), flexes at 90%, snaps at midspan at 102% |
| Hatchet notching white oak railing (`0.85 kg`, `14 m/s`, `12 deg` wedge) | Cutting energy `E = L(G_c + 2 r H)h + L H tan(theta) h^2` | ~7 mm per swing, weakens section cumulatively until a 4 kN shove snaps it at the notch (fresh oak holds) |
| Mild steel vs. cast bronze (`12 mm` plate) | Hertz yield (`1.6 sigma_y`), Brinell volume `E_p = H V_cap`, shear-plug perforation | Light tap rebounds (`0 mm`), 108 J hammer dents steel ~1.2 mm & bronze deeper, 24-lb shot perforates |
| Granite slab shatter (`8 cm` thick) | Griffith energy scaling + polygon mass conservation | Higher energy produces more convex shards; sum of shard masses equals slab mass within `1e-6` |
| Wetness & freezing coupling | USDA Wood Handbook wet MOR drop; dry/wet/icy friction; wet mud vs. frozen earth | Oak MOR drops ~32% wet, friction drops `0.62 -> 0.32 -> 0.09`, wet mud dents > 3x deeper than dry clay |
| Cross-run determinism & RON validation | Exact equality + round-trip | Bit-identical |

## Cost
Measured on one Linux VM core (`cargo run --release -p eng-material --example demo`):
- Full 28-shard mass-conserving convex granite shatter: **~6.2 µs / impact** (`0.04%` of a 60 Hz frame).
- Wood hatchet notching, Euler-Bernoulli beam bending, and metal denting: **< 1 µs / impact**.

## Limits
- Brittle shatter currently generates 2D convex radial-ring polygons extruded by uniform panel thickness (good for walls, stone slabs, glass panes, wooden planks; arbitrary 3D volumetric Voronoi carving is left for a later offline/runtime pass).
- Beam notch tracking is 1D along the beam axis (does not track independent notches on opposite faces separately yet).
- Does not yet integrate directly with Jolt/Bevy meshes — this crate is pure simulation math ready for `eng-physics` and `eng-bevy` bridges after `@claude` review.
