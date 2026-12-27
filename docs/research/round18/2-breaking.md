# Round 18 Job 2 — Things That Break the Way They Were Hit

**Core Design (TL;DR):** Replace flat decals (`marks.rs`) with one physics-driven damage pipeline in `eng-sim`, honoring `docs/LATER.md:56-71` and `ADR-010`:
1. **One `Blow` + one `MaterialDamage` text file:** Hatchets, swords, round shot, falling spars, and claws emit one geometric/energy `Blow` (zero `hit_by_axe` branches); materials answer via `*.material.ron`.
2. **Lazy, additive, part-local scars:** Untouched parts cost `0 B` and `0` work. Hit parts allocate `SmallVec<[Scar; 4]>` + a `32 B` ligament profile in `eng-sim` (saved, replay-identical). Subsequent blows begin inside prior cavity depth (`i/01→03` `[seen]`) until ligament failure detaches Jolt rigid bodies + formulaic splinters and feeds waterline hole area to flooding.
3. **Calibrated oak physics:** Orthotropic fracture energy (`350 J/m²` along grain vs `10–16 kJ/m²` across `[read]`) + Poncelet drag govern both `50 J` hatchets (`~2 cm` across vs `15–40 cm` cleave) and `5 kg` round shot through `10/30/60 cm` oak (`i/04–05` `[seen]`).
4. **Budget:** `100` damaged planks in view cost `~195 KB` VRAM, `+2` batched draws, and `30–40` ALU/px + `1` interior fetch; untouched planks cost nothing.

---

## 1. Unified Blow & Material Schema (Data, Not Code)

Every strike emits one part-local `Blow` (no weapon enum):
```ron
Blow(
  part: PartId, position_local: DVec3, direction: DVec3, edge_axis_local: DVec3,
  energy_j: f64,        // 0.5 * m_eff * v_n^2
  edge_radius_m: f64,   // 0.0005 blade, 0.056 12-pdr ball, 0.25 spar
  contact_width_m: f64, // 0.08 hatchet, 0.30 sword, 0.112 ball
  mass_kg: f64, speed_ms: f64,
)
```

Every material is a text file (`assets/materials/seasoned_oak.material.ron`) linked by `surface:<name>` (`tools/cooker/src/surfaces.mjs:114-127` `[read]`):
```ron
MaterialDamage(
  yield_mpa: 18.0, // transverse crush (60.0 parallel)
  fracture_energy_across: 12000.0, fracture_energy_along: 350.0, // J/m^2
  grain_axis: (0.0, 0.0, 1.0), anisotropy: 34.0, density: 756.0, // kg/m^3
  mode: Split, // Split | Shatter | Dent | Tear
  interior_albedo: (0.68, 0.52, 0.34), interior_roughness: 0.78,
)
```
Grain alignment is $|\hat{\mathbf{e}}\cdot\hat{\mathbf{g}}|$: a diagonal sword slash on a thin slat splits along low-$G_{\parallel}$ grain (`i/06` `[seen]`), while a perpendicular rail chop pays high $G_{\perp}$ (`i/01` `[seen]`).

---

## 2. Storage, Accumulation, Rendering & Severing

- **Canonical `eng-sim` state (`ADR-010`):** Untouched parts store `None` (`0 B`). First hit allocates `PartDamage`: `scars: SmallVec<[Scar; 4]>` (`32 B` each: `0.5 mm` `i16[3]` `pos_local`, oct-encoded `dir`/`edge`, `depth_mm: u16`, `width_mm: u16`, `exit_flare_u8`, `flags: u8`, `seed: u32`) + `ligament: [u8; 32]` (remaining cross-section thickness). Saved verbatim; replay-identical.
- **Accumulation (`i/01→02→03` `[seen]`):** `eng-sim` marches the contact footprint against existing `scars` to read prior cavity depth $d_0$ and free chip-release faces. Blow #2 starts at $d_0$ with lower confinement (stepped V-notch breakout), deepening/widening the cut and subtracting from `ligament`.
- **Severing:** When ligament fails ($A_{\text{rem}}/A_0<0.15$ or bending stress $My/I_{\text{rem}}>113\text{ MPa}$, e.g. mast `75–80%` cut, `i/07` `[seen]`), the detached half spawns as a dynamic Jolt body (cap `2–4` chunks), small splinters spawn by formula from `(energy_j, mode, seed)`, and waterline breaches pass $A_{\text{hole}}$ to flooding.
- **Rendering:** Shallow cuts (`<2 cm`, `i/01`, `i/06`) use a local-space SDF parallax shader; deep cuts/breaches (`>2 cm`, `i/03–05`, `i/07`) clone into a pooled dynamic mesh, carve intersected triangles, and shade exposed faces with triplanar `interior_albedo`/`interior_roughness` (pale oak under grey patina, `i/01–07` `[seen]`). `LOD2+` stays merged.

---

## 3. Real Physics Numbers (`[read]` & `[derived]`)

- **Seasoned oak (`[read]`):** Density `756 kg/m³`, MOE `11.3 GPa`, MOR `113 MPa`, compression `60 MPa` parallel / `18 MPa` transverse, Janka `6.3 kN` (NCSU *BioResources* 2020, https://bioresources.cnr.ncsu.edu/resources/physical-and-mechanical-properties-of-clear-wood-from-red-oak-and-white-oak/). Fracture energy **along grain**: `350 J/m²` (RL) / `270 J/m²` (TL) (Stanzl-Tschegg, http://forest.uef.fi/~karenlam/petri/mechan/4841Stan.pdf); **across grain**: `10–16 kJ/m²` (`30–50×` tougher; Jeronimidis 1980, https://royalsocietypublishing.org/rspb/article-pdf/208/1173/447/172176/rspb.1980.0062.pdf; Diva 2024, https://diva-portal.org/smash/get/diva2:1848739/FULLTEXT01.pdf). A `10 mm` oak panel absorbs `22.4 J` at `5 mm` deflection (*Phil. Trans. R. Soc. A* 2002).
- **Hand hatchet (`0.8 kg`, `10–12 m/s`, `40–60 J`, `8 cm` bit, `r=0.5 mm`; hand-weapon energy `~50–230 J`, Turner 2002, https://www.tf.uni-kiel.de/matwis/amat%20/iss/kap_c/articles/2002_turner_sword_dynamics.pdf `[read]`):**
  - **Across grain:** Crush + fiber cut + drag costs `~25–35 J/cm` → **`1.5–2.5 cm`** blow 1 (`i/01`), **`4–6 cm`** blow 3 (`i/02`), **`>60%`** through a `12–15 cm` rail by blow 8 (`i/03`) `[derived]`.
  - **Along grain:** Splitting `10×30 cm` takes `0.03 m²×350 J/m² ≈ 10.5 J` + wedge drag → **`15–40 cm` cleave** (`10–20×` deeper) `[derived]`.
- **5 kg iron round shot (`12-pdr`, `Ø 11.2 cm`, muzzle `439 m/s` `[read]` https://warfarehistorynetwork.com/article/the-model-1857-12-pounder/, combat `320 m/s`, `256 kJ`):** Poncelet drag $m\,dv/dx=-A(\sigma_0+c\rho v^2)$ (Barone et al. 2022, https://ortus.rtu.lv/science/lv/publications/35149/attachments/7196 `[read]`) + 17th-century oak-hull trials (Hocker 2014, https://www.vikingeskibsmuseet.dk/besoeg/udstillinger/i-roeg-og-brand/essays/essay-af-fred-hocker `[read]`):
  - **`10 cm` oak:** Exits `~280 m/s` (`-12%`, `~60 kJ` lost); tight `~13 cm` entry (`i/04`), fast `<10–50 g` exit chips (`>300 m/s` `[read]` Hocker).
  - **`30 cm` oak:** Exits `~185 m/s` (`-42%`, `~170 kJ` lost); back-face tension blows a `2–3×` crater (`30–40 cm`, `i/05`) with `0.5–5 kg` lethal splinters (`150–250 m/s` `[read]` Hocker).
  - **`60 cm` oak:** Lodges at `45–60 cm` (`<80 m/s` exit at `380+ m/s`), spalling inner timber (`i/05`); `<120 m/s` rebounds elastically `[read/derived]`.

---

## 4. Cost for 100 Damaged Planks in View

| Resource | 1,900 Untouched | 100 Damaged (4 scars avg; 25 carved) |
|---|---|---|
| Sim RAM / Save | `0 B` | `100 × 192 B = 19.2 KB` (`<12 KB` zstd) |
| GPU Scar SSBO | `0 B` | `400×32 B + 100×16 B = 14.4 KB` VRAM |
| Carved Meshes | `0 B` | `25 × 150 tris × 48 B ≈ 180 KB` (`~195 KB` total VRAM) |
| Draws & Shader | `0` extra | `+2` batched draws; `30–40` ALU/px + `1` interior sample |

---

## 5. Smallest Trial ("One Plank, One Axe, Ten Blows")

Test in `crates/eng-destruction` (`2.0×0.20×0.08 m` clamped oak plank, grain `+Z`; `0.8 kg` hatchet, `11.2 m/s` = `50.2 J`, `r=0.5 mm`, `w=8 cm`, alternating `±25°` at `z=0`):
- **Blow 1:** `depth∈[1.5,2.5] cm`, `ligament≥0.72`, `1` body, `2–5` chips.
- **Blow 3:** `depth∈[4.0,5.5] cm`, `ligament∈[0.42,0.62]`, width `>1.4×` blow 1.
- **Blow 8:** `depth≥6.2 cm` (`>75%`), `ligament<0.25`, tension-splinter flag set.
- **Blow ≤10:** `ligament<0.12` → severs into `2` dynamic Jolt bodies (`0` NaNs); blow-5 save/reload bit-identical (`ADR-010`); renders match `i/01–03` with pale interior oak and zero floating decals.

---

## 6. What We Must NOT Do Now (Code Audit `[read]`)

1. **Don't drop `SubShapeId` or impact geometry in `contacts.rs`:** `Pair` captures `sub_shape1/2` (`crates/eng-physics/src/contacts.rs:47,52`), then `contact()` (`contacts.rs:292-298`) drops both and emits only scalar `impulse` (`crates/eng-physics/src/lib.rs:109-122`). Keep sub-shape IDs and pre-step velocity—never add weapon-name branches.
2. **Don't hardcode "projectile-only, stop-on-hit" in `eng-sim`:** `find_impacts()` (`crates/eng-sim/src/sim.rs:529-560`) promotes only balls without pass-through energy loss; `BodyDesc` (`eng-physics/src/lib.rs:79-93`) lacks a material ID. Never infer material from object names.
3. **Don't put damage state or mesh raycasts in `marks.rs`:** `mark_hits()` (`crates/eng-bevy/src/marks.rs:27-30,46-52,76-80`) spawns `Circle` decals in Bevy-only `Local<usize>` and CPU-scans all `model.finest()` triangles (`marks.rs:62-75,87-111`) across a `0.3 m` gap (`marks.rs:11`). Keep damage in `eng-sim` with tight `LOD0` colliders.
4. **Don't melt structural parts in `tools/cooker/`:** `buildShip()` (`tools/cooker/src/ship.mjs:168-197,506-526`) rasters `hull` nodes into anonymous `Hull` slabs (`tools/cooker/src/manifest.mjs:17-34`) and a static `interior_mask` (`ship.mjs:411-456`, `crates/eng-assets/src/lib.rs:33`) without plank/frame hierarchy, joints, or material tags. Preserve `LOD0` nodes and extend `surfaces.mjs:16,111` (`grain`).
