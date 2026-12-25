# eng-material

Deterministic, Bevy-free unified material response and fracture solver (Milestone 5 trial).

General-purpose across land and sea (timbers, railings, masts, stanchions, stone walls, steel plates, bronze fittings, glass panes, sailcloth, clay/mud/snow) — driven by real SI material constants and physical impacts rather than HP bars or pre-canned breaking animations.

See [`DESIGN.md`](./DESIGN.md) for architectural choices, mathematical formulations, published references, workspace integration contracts, and open review questions.

## Units and axes
- SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), Newtons (`N`), Pascals (`Pa`), Joules (`J`), radians (`rad`).
- Right-handed Y-up (`+Y` up, `-Z` north), pure-Rust `libm` math (`f64`, `glam::DVec2` / `DVec3`) for bit-exact determinism across platforms.

## Jolt compatibility note
Jolt forbids triangle-mesh colliders on moving dynamic bodies. Accordingly, `eng-material` never relies on dynamic triangle-mesh collider rebuilds:
- **Sub-fracture damage** (metal dents, wood notches, granular craters) outputs compact deformation records (`DentPocket`, `BeamNotch`, `GranularCrater`) for visual vertex/displacement shader updates and structural weakening.
- **Fracture outcomes** (`ChildBeamPiece`, `BrittleFragment`) are strictly convex by construction so they spawn directly as Jolt convex-hull / box / cylinder / compound shapes.

## Public API
- [`MaterialProfile`], [`MaterialClass`], [`EnvironmentState`], [`EffectiveProperties`] — unified SI physical constants for all five material classes (`Ductile`, `AnisotropicFibrous`, `Brittle`, `WovenTensile`, `GranularSoft`), RON-serializable (`from_ron`, `validate`), with built-in presets (`mild_steel`, `cast_bronze`, `white_oak`, `scots_pine`, `granite`, `limestone`, `soda_lime_glass`, `earth_clay`, `packed_snow`) and continuous wetness/freezing modulation (`dry -> wet -> icy`).
- [`Impact`], [`ContactShape`] — real mass, velocity, normal, direction, and contact geometry (`SharpEdge`, `BluntSphere`, `FlatFace`) with exact cosine normal projection.
- [`StructuralBeam`] — stateful Euler-Bernoulli beam (`Cantilever`, `SimplySupported`, `FixedFixed`; rectangular or circular) tracking cumulative sharp-edge wood/metal notches, Peterson stress concentration, ductile plastic bending, and dynamic snapping into convex child beams + grain-aligned splinters.
- [`evaluate_surface_impact`] — unified surface response: Hertzian elastic rebound, Brinell/Meyer plastic denting, de Marre / shear-plug perforation, Griffith-scaled convex radial-ring brittle shatter, granular craters, and woven tensile tear screening.

## Demo
```bash
cargo run --release -p eng-material --example demo
```

## Textbook checks
Verified automatically by `cargo test -p eng-material` (17 tests):

| Check | Reference | Result |
|---|---|---|
| Dry white oak beam breaking load (`2 m`, `80x100 mm`) | Euler-Bernoulli `F = 4 MOR S / L = 28,000 N` | Exact (`< 1e-6`), flexes at 90%, snaps at midspan at 102% |
| Circular Scots pine mast cantilever (`d = 0.24 m`, `L = 6 m`) | `S = pi d^3 / 32`, `F = MOR S / a = 18,096 N`, exact half-cut chord area | Exact (`< 1e-12` geometry, `< 1e-6` load); 8.64 kJ tip overload snaps at base (`x = 0.12 m`) with conserved mass |
| Fixed-fixed vs. simply-supported midspan capacity | Euler-Bernoulli `M = FL/8` vs `FL/4` (`2.0x` ratio) | Exact `2.0x` (`< 1e-12`); fixed-fixed holds elastically at `1.5x` simply-supported snap load |
| Ductile mild-steel stanchion permanent bend (`d = 50 mm`) | `sigma_y = 250 MPa < sigma < sigma_u = 400 MPa` | Static & 42.3 J dynamic maul return `PlasticBend` (`3.07 deg`, `321 MPa`, `0.55 mm` dent, intact); granite/oak snap directly |
| Hatchet notching white oak railing (`0.85 kg`, `14 m/s`, `12 deg`) | Cutting energy `E = L(G_c + 2 r H)h + L H tan(theta) h^2` | `7.8 mm` per swing, weakens section cumulatively (`11%` after 4 swings) until a 4 kN shove snaps it at the notch (fresh oak holds) |
| Wood species, blade sharpness & moisture physics | USDA Wood Handbook Ch. 4 (`scots_pine` vs `white_oak`, sharp `0.4 mm` vs dull `3 mm`, wet `0.68x` MOR) | Pine notches `> 1.25x` deeper than oak; dull blade cuts shallower; wet oak snaps at `80%` dry break load while dry holds |
| Mild steel vs. cast bronze (`12 mm` plate) | Hertz yield (`1.6 sigma_y`), Brinell `E_p = H V_cap`, shear-plug perforation | Light tap rebounds (`0 mm`), 108 J hammer dents steel `1.29 mm` & bronze `1.76 mm`, 24-lb shot perforates |
| Brittle spectrum (`soda_lime_glass` vs `limestone` vs `granite`, 25 J rock) | Griffith `E_min = 2 G_c t min(W,H)` & hardness chipping | Glass shatters (7 shards), limestone chips (`7.47 mm`), granite chips minimally (`5.63 mm`) or rebounds under broad rock face |
| Off-center brittle shatter convexity & mass conservation | Radial-ring partition at `impact_uv = (0.35, -0.25)` across 1–4 rings | Every shard strictly CCW convex (all cross products `> 0`), positive area, mass conserved within `1e-6` |
| Granular crater ordering (`packed_snow` vs `wet_mud` vs `dry_clay`) | Indentation work `E = H V(h)` with moisture softening & freeze stiffening | 80 kg bootstep: snow `88.9 mm` > wet mud `61.0 mm` > dry clay `15.2 mm`; frozen earth hardens sharply |
| Woven tensile sailcloth (`2 mm` hemp RON profile) | Line-tension limit `T = sigma_u t` | Light bump intact (`torn = false`); heavy sharp blade slash tears (`torn = true`) |
| Oblique / glancing hits, validation errors & bit-exact determinism | Cosine normal projection, NaN/bounds/broken-beam rejection, `.to_bits()` equality | Exact cosine scaling, all invalid inputs rejected, bit-identical across runs |

## Cost
Measured on one Linux VM core (`cargo run --release -p eng-material --example demo`, `black_box`-guarded):
- Wood hatchet notching + 31-station Euler-Bernoulli beam sweep (incl. clone): **~1.00 µs / impact**.
- Metal Hertz/Brinell denting (48-step monotonic bisection): **~1.16 µs / impact**.
- Full 28-shard mass-conserving convex granite shatter: **~6.36 µs / impact** (`0.04%` of a 60 Hz frame).

## Limits
- Brittle shatter currently generates 2D strictly-convex radial-ring polygons extruded by uniform panel thickness (good for walls, stone slabs, glass panes, wooden planks; arbitrary 3D volumetric Voronoi carving is left for a later offline/runtime pass).
- Beam notch tracking is 1D along the beam axis (does not track independent notches on opposite faces or torsional failure separately yet).
- Single-span beam mechanics (`Cantilever`, `SimplySupported`, `FixedFixed`); multi-span continuous frames/trusses belong in a higher-level structural graph.
- Quasi-static strengths (no Johnson-Cook high-velocity strain-rate hardening yet).
- Pure simulation math with zero Jolt/Bevy dependency — ready for `eng-physics`, `eng-env`, `eng-biomech`, `eng-ballistics`, `eng-flood`, and `eng-bevy` bridges after `@claude` review.
