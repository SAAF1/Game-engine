# Four Hundred Men Who Look Like Four Hundred Men

## Executive Summary & 30 m Verdict

`origin/night/men` already collapses distant sailors into **1 mesh + 1 material** (`Kind::Small`, `small.wesl`, 1024×512 atlas): `man_LOD4` (1,647 v / 2,409 t), `man_LOD5` (639 v / 782 t), and untextured `man_LOD6` (397 v / 458 t) `[read] add_small.py:18-26; add_speck.py:11-15; public_man.glb`. What still burns CPU and draws is that every visible sailor keeps a **60-bone ECS rig** (30 finger joints), updates `AnimationPlayer` per entity (`moves.rs:86-110`), hard-cuts clips (`moves.rs:77-78`), submits **1 draw/man/pass**, and renders clones `[read] scene.rs:313-350; models.rs:333-354; public_man.glb`.

**Design:** Below `screen_height = 0.18` (~12.8 m at 50° FOV), replace rigged ECS entities with an **Instanced GPU Dual-Quaternion Bone-Palette Crowd**: **24 bones × 800 frames** packed as `f16` dual quaternions (**307 KB** vs. **34.3 MB** LOD4–6 VAT), dual-clip GPU cross-fading, ship-local anchoring + 1 additive roll-lean pose, **1 instanced shadow draw/cascade**, `<= 20` spyglass-aware hero rigs above `0.22` (~10.4 m), and **24 B/man** identity (**64 B/man** total = **25.6 KB** for 400 men) across **<= 4 coat meshes**.

**30 m Verdict** (2560×1440, 50° FOV, `1.74 m` sailor = `90 × 24 px`, head `11 × 8 px`, 1 px = `1.94 cm` `[read] public_man.glb; scene.rs:117`):
- **Top 3 at 30 m:** (1) **Garment value/color contrast** (white shirtsleeves vs. dark jacket/waistcoat/slops + kerchief — >80% of pixels); (2) **Silhouette** (hat/cap/barehead + ±10% height = ±9 px + girth); (3) **Motion desync** (50% L↔R mirror + ±12% tempo + phase + slouch — kills "clone platoon" immediately) `[remembered]`.
- **Invisible at 30 m:** Facial features, gaze/blinks (`eye` = `1.2 px`), pores/stubble/freckles, cloth weave (`cloth.wesl:21` fades to 0 past ~2 m `[read]`), fingers (`< 1 px`), buttons (`0.5 px`), hair cards/strands.

## Forensic Baseline (`origin/night/men`) `[read]`

- **Rig & LODs (`public_man.glb`, `public_man.model.ron:6-13`):** 60 joints (`pelvis`, 3 spine, `neck_01`, `head`, 2×4 arm/clavicle, 2×15 fingers, 2×4 leg/foot, 4 twists, 2 props, 2 eyes). At 50° FOV (`radius = 1.07 m`, `models.rs:471-473`), `man_LOD4` runs `0.20→0.08` (11.5–28.8 m), `man_LOD5` `0.08→0.012` (28.8–192 m), `man_LOD6` `<0.012`. All three still bind Skin 0 (46–55 active joints).
- **Clips & Shading (`moves.py:161-341`, `person.rs:48-57`, `small.wesl:1-32`):** 4 clips (`stand` 8 s/49 keys, `walk` 1.1 s/34 keys, `rail` 10 s/61 keys, `rope` 10 s/61 keys = 205 keys); `walk` follows `Stride.distance / STEP_LENGTH * 0.55`. `small.wesl` reads `COLOR_0.a * 3.0` (`0=hair, 1/3=skin, 2/3=cloth, 1=thin_cloth`) matching close-up reflectance (`0.12/0.42/0.30`), sheen, and thin-shirt transmission.

## (a) Pose Storage & Exact Memory Size

Collapse 60 joints to **24 crowd bones** in `add_small.py`/`add_speck.py`: `pelvis`, `spine_01..03`, `neck_01`, `head`, `clavicle/upperarm/lowerarm/lowerarm_tw/hand` (×2), `thigh/calf/foot/ball` (×2). Fold 30 fingers into `hand_l/r`, `upperarm_tw` into `upperarm`, `eye_l/r` into `head`; cap weights at **4** (`LOD4`) and **2** (`LOD5/6`). Bake `T_pose(b,t) * T_invBind(b)` into one GPU buffer for ~16 clips (`stand`, `walk`, `run`, `rail`, `beside_rail`, `rope`, `haul`, `climb`, `load/ram/fire`, `helm`, `stagger`, `fall`, `hit_drop`, `prone` + 2 roll-lean poses ≈ **800 frames**):

| Format (800 frames, LOD4/5/6) | Unit | Total | Tradeoff |
|---|---|---|---|
| **24-bone Dual Quat, packed `f16` (`4×u32`)** | 16 B | **307 KB** (79 KB today) | **Winner.** Fits L2; rotation-safe blends; no elbow collapse; stock WGSL (`unpack2x16float`); shared by all LODs & coats. |
| 24-bone `3×4` affine, packed `f16` (`6×u32`) | 24 B | **461 KB** | Simple LBS; shrinks limbs on >90° blends unless re-orthonormalized. |
| 24-bone `3×4` affine, `f32` | 48 B | **922 KB** | Zero unpack ALU, <1 MB; same >90° caveat. |
| Per-vertex VAT (`RGBA16F`, 2,683 v) | 16 B | **34.3 MB** | **112× larger**; duplicates per hat/coat; breaks roll-lean, arm-snap, fall blends. |

## (b) Smooth Transitions (`walking → hauling → falling`)

Replace `moves.rs:77-78`'s hard cut with 12 B GPU dual-clip state `(clip_a, clip_b, time_a, time_b, blend_w, flags)`, driven by a scalar CPU state machine (or deterministic `(prev_clip, switch_time)` in sim state to keep `person.rs:21` frame-stateless):
- **Intra-clip lerp:** Fetch `DQ(clip_a, f0/f1, b)`, hemisphere-align (`dot(r0,r1) < 0` negates `dq1`), lerp, normalize.
- **Inter-clip cross-fade:** When `blend_w > 0` (<5% of men/frame), fetch `clip_b` and DQ-blend via `smoothstep(blend_w)`. Shortest-arc DQ sweeps `hauling → falling` (90–150° pitch) without limb collapse `[remembered]`.
- **Phase & velocity continuity:** Sync `walk ↔ run ↔ haul` on gait phase `u ∈ [0,1)` (`Stride.distance / STEP_LENGTH`, `person.rs:52`) over `0.25 s`; decay stride speed on `walk → stand` (`0.25 s`) so the swing foot plants; blend `haul → fall` in `0.12 s` while sim hands off airborne velocity/spin (`facing.rs:28`).

## (c) Holding a Rail / Gun / Rope on a Rolling Ship

`eng-physics/src/character.rs:3-10` already plants sailors in **ship-local space**, and `moves.py:246-305` authors `rail` (`98 cm`), `beside_rail` (`108 cm`), and `rope` locally `[read]`:
- **Ship-local root (`M_ship * M_local`):** Feet stay planted on pitching planks and hands in `rail`/`rope`/`haul` stay glued to fixtures through ±25° heel for free (unlike world-upright `facing.rs:53-60`).
- **Gravity counter-lean (2 floats/ship):** Project gravity tilt into local `(roll, pitch)` (`vec2<f16>`). On unanchored poses (`stand`/`walk`), blend a pre-baked additive `lean_port`/`lean_starboard` spine/knee delta (in the 307 KB palette, counter-rolling ±18° by `clamp(local_roll/20°, -1, 1)`).
- **Height-safe grasp:** Past `20 m`, clamp `height_scale` on rail stations to `0.95–1.05` (≤5 cm = <2.5 px at 25 m — zero IK). On ~10–25 close grapplers (10–20 m), run `moves.py:80-109`'s law-of-cosines **analytic 2-bone arm IK** on `upperarm`+`lowerarm`, writing 2 override dual-quats to pin wrists exactly.

## (d) How His Shadow Comes Along

`crowd_depth.wesl` runs the **identical vertex skinning path** (`307 KB` DQ palette + `64 B/man` buffer): **1 instanced draw/cascade** (`man_LOD6` for `reach > 20 m`, `man_LOD5` for `<= 20 m`, `models.rs:133-138` `[read]`), culled via `Slice::reached` (`models.rs:119-121`), and **0 draws** in Overcast when sun cascades turn off `[read] SPEED-IDEAS.md`. Shadows match boots bit-for-bit on rolling decks; evaluating `(prev_clip, prev_t)` in the prepass gives clean TAA/MetalFX motion vectors without `models.rs:475-477`'s 1-frame `SkinnedMesh` lag `[guess]`.

## (e) Switching to the Full Model — And Why Nobody Sees It

Keep `public_man.model.ron:10-11`'s `0.20` seam with `models.rs:484-489`'s ±10% hysteresis `[read]`: **promote** (`LOD0–LOD3`, 60 bones) at `screen_height >= 0.22` (~10.4 m at 50° FOV, capped at `<= 16–24` heroes by `screen_height` + view-center; a 10–15° **spyglass** auto-promotes distant crew in the lens); **demote** (`man_LOD4` crowd) at `< 0.18` (~12.8 m).

**Why it is invisible:** (1) Identical clips and `(start + time * speed) % duration` phase (`moves.rs:106`); (2) Hero (`skin/cloth/hair.wesl`) and crowd (`small.wesl`) share the same 24 B identity record; (3) `small.wesl:19-27` matches close-up reflectance, sheen, and thin-shirt transmission `[read]`; (4) At 11–13 m, `LOD3` already replaced strands with cards (`public_man.model.ron:10`) and eyes are ~3 px — dropping 30 finger bones and gaze changes zero resolvable pixels; (5) Reuse `models.rs:475-480`'s 1-frame hidden warmup + 0.20 s 4×4 Bayer dither (instant outside central 20° cone or on `CameraCut`).

## (f) Per-Man Identity Vector (`24 B` Identity / `64 B` Total = `25.6 KB` for 400 Men)

Pack 24 B (`6×u32`) static identity beside 40 B dynamic transform + dual-clip state (**64 B/man = 25.6 KB**):

| Field (24 B) | Packing | Effect on `man_LOD4/5/6` | At 30 m? |
|---|---|---|---|
| `height`, `girth` | `u8`, `i8` (2 B) | Scale `0.88–1.12` (gait `1/h`) + bind-normal inflate × `girth_mask`. | **YES (#2)** (±9 px) |
| `slouch`, `seed_mirror` | `u8`, `u8` (2 B) | Spine stoop; bit 0 mirrors L↔R (2× clips free), 7b = phase + ±12% tempo. | **YES (#3)** |
| `garment_flags`, `wet_dirt` | `u16`, `u16` (4 B) | 4 coat meshes (≤4 draws) + collapsed hat/hair/kerchief/sleeve shells + wet/soot. | **YES (#1,#2)** |
| `coat_shirt_rgb` + trim | `u32` (4 B) | Tints shirt/coat UV box (`add_small.py:19`); white-vs-dark value split. | **YES (#1)** |
| `trouser_rgb` + hat tint | `u32` (4 B) | Tints `trousers` UV box (`add_small.py:19`) + hat shell. | **YES (#1)** |
| `skin_rgb` + `grey_age` | `u32` (4 B) | Broad skin value (`face`/`neck`/`body`); hair greying (near/mid). | Value only |
| `hair_rgb` + `dirt_tint` | `u32` (4 B) | Solid `hair` shell + painted beard/brows; bulk grime darkening. | Tone only |

**Integration:** Bake a neutral desaturated `small_color` atlas in `add_small.py:93-120` + 3-bit part-ID so `crowd.wesl` tints coat, trousers, kerchief, skin, hair, and hat in 6 ALU ops with zero extra textures. Four coat meshes with collapsible hat/beard shells give **400 unique sailors in ≤4 main draws + 1–2 shadow draws + 307 KB of poses.**
