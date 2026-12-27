# Round 19 — Capsize Physics, Code Audit (`ca8de8e3`) & Concrete Tests

> **Verdict (best first):** All **5 items** in `REQ-capsize-holds-and-falling-decks.md` are **STILL TRUE** at `ca8de8e3` (`git diff 46b0c284..ca8de8e3 -- crates/` changed only `eng-bevy` and READMEs). Auditing `30° → 70° → 90° → 180° → plunge` also exposes **three unlogged capsize-stage bugs**: **(A)** `Push::force`, `Sails`, and `Helm` (`sim.rs:323-358`) keep driving and applying dry-air drag to submerged sails at `90°–180°`; **(B)** `buoyancy.rs` has only sealed columns (no downflooding, free-surface loss, or air venting, so a capsized ship cannot sink); **(C)** `character.rs:418` uses Jolt's `50°` slope limit (`DEFAULT_MAX_SLOPE_ANGLE`), keeping crew planted past `30°–45°` wet-oak slip. Reference photos: `docs/research/pictures/k/01`–`08`.

## 1. Physics of a ~25 m, ~200 t Two-Masted Brig Rolling Over (`[read]`)

| Parameter / Stage | Typical Value | Physics & Sources (`[read]`) |
|---|---|---|
| **AVS (fixed ballast)** | `95°–120°` | Sailing standards target `90°–120°` positive stability (`46 CFR 171.055`, USCG `PRG H1-01`, *Tall Ships' Stability*). High-CG/low-freeboard states drop near `70°` (MAIB 2025). |
| **AVS (shifted ballast)** | `55°–80°` (`-20°` to `-45°`) | Lateral shift of mass $w$ by $d$ moves $G$ by $GG_H = wd/\Delta$, reducing righting arm by $\Delta GZ = -GG_H\cos\phi$ (vertical rise $-GG_V\sin\phi$), leaving permanent list (USNA `EN400` Ch. 4). |
| **Downflooding $\phi_f$** | `35°–50°` gunports/vents; `55°–70°` main hatch | Any unsealed opening submerged under heel admits progressive ingress (`46 CFR 170/171.055`, USCG `PRG H1-01`; TSB `M10F0003` deckhouse doors immersed at `58°`). |
| **Free-surface loss** | $\Delta GM = -\rho_w I_{fs}/\Delta$ | Slack floodwater shifts leeward; $I_{fs}=LB^3/12$ scales with **beam cubed** (`EN400`; MetaCAD). Open holds lose $GM$ and reserve buoyancy fast (NTSB `MAR-87/01`, 27 m wooden schooner). |
| **1. Knockdown (`0°→90°`)** | `5–15 s` | Steep ~8 m beam wave or squall pins rig on beam ends (`<15 s` MAIB 2025; seconds past `23°` in TSB `M10F0003`). |
| **2. Flood → `180°`** | `20–90 s` | Past $\phi_f$, open hatches/gunports flood leeward hull, collapsing $GZ$ past AVS (`k/03→k/05`). |
| **3. Bottom-up (trapped air)** | `1–15+ min` | Inverted hull floats on trapped air until seams/vents bleed it (`~18–20 min` afloat in TSB `M10F0003`). |
| **4. Final plunge** | `10–45 s` | Asymmetric air venting trims bow/stern down into a steep vortex plunge (`k/06`). |

**What shifts at which heel ($\theta = \arctan\mu$, `[read]`):**
- **Unlashed wheeled iron guns (`5°–10°`):** Wood carriage trucks + axle rolling resistance $\mu_r \approx 0.08\text{–}0.18$ (Roy Mech); breechings load hard before `15°`.
- **Wet wooden crates/barrels (`18°–27°`, slick `11°–18°`):** Wood-on-wood static $\mu_s \approx 0.25\text{–}0.55$ dry, `0.20–0.40` wet (PhysLink; Ferro-Tic).
- **Boots on wet oak (`22°–32°` slip; `>40°–45°` slide):** Wet leather/rubber on wood $\mu_s \approx 0.40\text{–}0.62$ (NIST `JRES` walkway tribology; Nanovea `0.40`). Crew crawl/hold lines past `30°–35°` (`k/07`) and slide overboard past `40°–45°` (`k/08`).

## 2. Stage-by-Stage Code Audit (`ca8de8e3`) & Ticket Items 1–5

1. **Ticket #1 (Plunging-deck glue) — STILL TRUE.** `character.rs:45-47, 473-498, 531, 579, 857-882`: `slip()` (`:875`) folds `slip.y.min(0.0)` into `SLIP = 1.5 m/s` and `GRIP = 10.0 > GRAVITY = 9.81`, so `follow()` pulls `carried.y` down faster than gravity; `keep_footing()` never detaches at `-10 m/s²` (holds 18 ticks at `-15 m/s²`).
2. **Ticket #2 (90° buoyancy snap) — STILL TRUE.** `buoyancy.rs:28-35, 54-62`: each `FloatColumn` is a zero-width 1D line `[bottom, top]`. At `90°` roll (`bottom.y == top.y`), crossing `±1 mm` flips `wet_part()` `None` (`0%`) ↔ `Some((0.0, 1.0))` (`100%`), toggling entire column rows and drag in one `1/60 s` step.
3. **Ticket #3 (Overboard lean, 180° whip, 90° yaw flip) — STILL TRUE (nuanced).** `character.rs:284-305`: `board()` clears `self.hull` only on `Layer::World`, leaving overboard crew tilted `MAX_LEAN = 0.6 rad` (`34.4°`); at `180°` roll, `Y × mast = 0` snaps `up` via `.normalize_or(DVec3::X)` (`:301`) by `68.8°` in 2 ticks. `facing.rs:29-46`, `players.rs:88, 102-107`: `Facing::step` projects `turned * local` onto XZ (`:43`) and `turn_along` passes `ground.or(last)`. **Nuance:** pure `Z`-roll flips yaw `180°` at `90°` when `local.x != 0` (abeam); pure fore/aft (`local = ±Z`) flips only on pitch past `90°`.
4. **Ticket #4 (Dry hold float & splash) — STILL TRUE.** `sim.rs:362-396` (`float_objects`) ignores `self.holds` (`interior_mask`), floating buoyant hold cargo into the deckhead. `splash.rs:89` queries `(water.dry)(center.with_y(sea.height))` instead of `center`/`lowest`, firing phantom splashes whenever a wave crest exceeds `interior_mask`.
5. **Ticket #5 (High-drag blow-up) — STILL TRUE (nuanced).** `buoyancy.rs:47` uses unclamped explicit drag `-slip * drag * mass_share`, uncapped in `load.rs:246` and `eng-assets/src/check.rs:172` (`>= 0.0`). At `DT = 1/60`, `drag ≥ 120 s⁻¹` flips linear speed unstably (`|1 - c·DT| ≥ 1`; `≥ 60 s⁻¹` angularly when `m·r²/I = 2`). **Nuance:** `Sails` (`sim.rs:350-355`, `load.rs:217-223`) shares the same unbounded explicit form; current ships use `0.8/0.15` (`test_ship.model.ron:259`).
6. **New Capsize-Stage Bugs (`30° → 180° → sink`):**
   - **Underwater `Push`/`Sails`/`Helm` (`sim.rs:323-358`, `storm.scenario.ron:9`):** `Push::force` (`:329`) stays in **body frame** (`pose.rotation * push.force`) with no heel roll-off or submergence cutoff—driving `140 kN` forward at `180°`. `Sails` (`:350-355`) never samples `self.ocean`, applying dry `AIR_DENSITY = 1.225` damping `6.7–18.1 m` underwater instead of `~837×` denser water drag. `Helm` (`:331-348`) still applies `±90 kN` inverted with the rudder in air.
   - **No downflooding (`buoyancy.rs:27-50`):** Sealed columns cannot flood or vent air; an inverted hull floats forever.
   - **50° standing limit (`character.rs:418`, `oxijolt/src/character/settings.rs:80`):** `DEFAULT_MAX_SLOPE_ANGLE = 50°` holds crew upright past physical wet-oak slip (`22°–32°`).

## 3. Concrete Tests in Words (One per Issue — All Fail at `ca8de8e3`)

1. **Ticket #1 (Falling deck):** **Start:** Character on level dynamic deck (`y = 0, v_y = 0`). **Action:** Accelerate deck downward `-12.0 m/s²` for `0.25 s`. **Assert:** `grounded == false` by tick 2; `position.y - deck_y >= 0.05 m` (`|v_y + g·t| <= 0.1 m/s`).
2. **Ticket #2 (90° snap):** **Start:** `10×4×2 m` box hull (`5×1` `box_columns`) rolled `90°` on `FlatWater(0.0)`. **Action:** Call `buoyancy()` at centerline `y = +0.001 m` and `-0.001 m`. **Assert:** `|ΔF_y| <= 0.02 * m·g` (currently snaps `> 0.30 * m·g`).
3. **Ticket #3 (Lean/whip/yaw):** **Start:** Player facing starboard (`+X`) on hull, moved `5 m` overboard into air. **Action:** Roll hull `85° → 95° → 180.1°` in `0.5°` steps. **Assert:** Capsule `up` within `1°` of `DVec3::Y`, jump `<= 5°/tick` across `180°`, `ahead()` yaw delta `< 2°` across `89° → 91°`.
4. **Ticket #4 (Dry hold):** **Start:** Closed `interior_mask` (`y ∈ [-3, 0]`) under crest `sea.height = +1.5 m`; buoyant `20 kg` crate (`y = -2.0 m`) and falling `10 kg` ball (`y = -1.5 m, v_y = -2.0 m/s`) inside hold. **Action:** Step `0.5 s`. **Assert:** Crate `F_buoy == 0 N` and `frame.splashes.is_empty()`.
5. **Ticket #5 (High drag):** **Start:** `HullFloat` with `drag_vertical = 150.0` in a manifest, plus a `1,000 kg` body at `v_y = -1.0 m/s` in `FlatWater`. **Action:** Validate manifest and step `10` ticks. **Assert:** Loader rejects `drag >= 120` (or runtime keeps `v_y <= 0` with `|v_y|` strictly decreasing).
6. **Bug A (Submerged sails/push/helm):** **Start:** `storm.scenario.ron` ship (`push.force = (0,0,-140_000)`, sails `y = +6.7..+18.1 m`) at `180°` roll on `FlatWater(0.0)`, `ω_z = 0.2 rad/s`. **Action:** Run one `push_objects()` step. **Assert:** Wind thrust and air damping on submerged sails (`point.y < sea.height`) are `0 N` (water drag only).
7. **Bug B (Downflooding):** **Start:** Hull with open hatch (`ϕ_f = 55°`) held at `90°` heel on `FlatWater(0.0)`. **Action:** Step `60 s`. **Assert:** Floodwater mass grows monotonically; hull sinks below `y = -5 m`.
8. **Bug C (Wet-deck slip):** **Start:** Idle character on wet deck heeled statically to `40°`. **Action:** Step `1.0 s`. **Assert:** `grounded == false`; downhill slide `>= 0.5 m`.
