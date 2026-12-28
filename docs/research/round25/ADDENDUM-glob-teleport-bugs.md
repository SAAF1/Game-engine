# Round 25 Addendum: Why Water Teleports, Globs Like Jelly, and Vanishes (Code Trace & Frame Cost)

**Context:** Follow-up to [ANSWER.md](ANSWER.md) after reviewing three more live `storm_loose` deck screenshots where the owner observed: (1) two tons of water suddenly materializing on deck with no visible path from the ocean, (2) a lumpy jelly-like glob hugging the port bulwark, (3) spray feeling glued together with a mind of its own, and (4) small pitter-patter smudges vanishing on dry planks.

---

## 1. Exact Code Causes (Verified on `claude/relaxed-mccarthy-flg182` `5b0f887a`)

1. **Water literally teleports from sea to deck floor (`loose.rs` + `move.wgsl` + `level.rs`):**
   - In `crates/eng-sim/src/loose.rs` (lines 282–332), `piles_up` computes an invisible mathematical run-up above the rendered sea mesh (`here.height`) and spawns 2 L pieces already *inside* the rail (`door.inside`, line 326; `door.rs` line 84). Nothing draws water climbing the outer hull.
   - While those pieces fall through the air over the rail, `crates/eng-bevy/src/water/beads/move.wgsl` (lines 252, 300, 312) widens `room` to `0.36 m`, dropping `around.w` below `0.24` so `joins <= 0.35` sets **`out.radii = 0u`** — erasing them from the liquid skin while airborne.
   - The instant those invisible pieces hit the deck (`press.rs` line 70 sets `rests = 1.0`), `crates/eng-bevy/src/water/beads/level.rs` (line 10, `LIES = 0.2`) pops a chunky `20 cm` green mesh into existence right inside the bulwark. Result: sea below rail -> old smoke spray -> empty air -> **sudden 2-tonne green glob on deck**.
2. **The "jelly ridge" along the bulwark is `level.rs`, not loose particles (`handfuls.rs` + `level.rs`):**
   - `handfuls.rs` (line 33) strips all beads from water as `lies -> 1.0` and hands it to `level.rs`.
   - Because `LIES = 0.2` (`level.rs` line 10) is so low, violent churning water slamming down along the port bulwark is immediately converted into a coarse `20 cm` heightfield blanket (`squares()` 3x3 smoothing), reading as a spiky green jelly caterpillar hugging the red wall.
3. **Why loose beads feel "glued together" and spray vanishes after 45 cm (`move.wgsl`):**
   - **Glue + rubber-band spring (lines 245–254):** `draws_together` pulls loose beads back together while `(piece.place + home * room - at)` springs every bead back to its parent 2 L piece.
   - **Hard 45 cm leash & silent teleport-delete (lines 56, 224, 262):** `FARTHEST = 0.45` m clamps every bead within 45 cm of its parent. Even after breaking free (`alone = true`), line 224 (`alone && (distance > FARTHEST || away(at) < 0.02)`) **teleports the droplet back inside its parent piece** the moment it flies 45 cm or touches wood — killing real across-deck wind spray and deck-impact splatter.
   - **10-frame detach lock (line 258):** Beads cannot even break free (`age > 10`) for the first `0.17 s` after birth.
4. **Why lone splashes leave ghostly grey coin smudges that vanish (`level.rs` + dry wood):**
   - `level.rs:shores()` (lines 75–96) wraps every isolated 2 L piece resting on deck in a 3x3 (`60 cm × 60 cm`) thin skirt, producing pale translucent smudges on bone-dry planks (`Tank::wet()` not yet wired), which vanish without trace when beads hit `away < 0.02` or drain. Meanwhile, the rail mist wall is still the legacy `drops.wesl`/`spray.rs` curtain running alongside `beads`.

---

## 2. Four Concrete Fixes

1. **Continuous over-the-rail arc (zero teleport):** Spawn wave-entry pieces at the rising outer/top rail edge with upward-and-inward crest velocity (`loose.rs`/`door.rs`), and keep airborne core beads visible in `move.wgsl` (tightened `room = 0.14–0.20 m`, lowered `plate` gate `0.45`, per [ANSWER.md](ANSWER.md) Section 2) so one unbroken liquid arc climbs the hull, arches over the rail, and slams onto deck.
2. **Cut the 45 cm leash on detached spray (`move.wgsl` + GPU ballistic ring buffer):** Once high shear or wall impact detaches a droplet (`alone = true`), emit it into a fixed-cap (`16,000–24,000`) free GPU ballistic ring buffer with **no parent leash** — flying freely `3–15 m` under gravity and wind drag until it hits wood (stamping into the 3D `Tank::wet()` / run-film grid instead of silently vanishing) or rejoins water. Dial back `draws_together` and parent spring on fast airborne water (`> 3 m/s`) and lower the `age > 10` lock to `age > 2` so rail/mast impacts actually shatter into spray and mist.
3. **Keep violent crashes loose; reserve `level.rs` for settled deck flow:** Raise the `level.rs` handover threshold (e.g. `rests > 0.75` and low vertical speed) so crashing bulwark/mast/cannon surges stay chaotic loose beads rather than snapping into a `20 cm` jelly ridge. Suppress `level.rs:shores()` skirts on isolated 1-cell drops (`< 3` wet neighbors) so single splatters read as crisp wet beads + dark wet wood instead of `60 cm` grey smudges.
4. **Retire legacy rail spray curtain & wire 3D wetness:** Once Fixes 1–2 populate the rail arc and free spray, disable legacy `drops.wesl`/`spray.rs` rail curtains and wire `Tank::wet()` into `surface.wesl` (per [ANSWER.md](ANSWER.md) Section 4).

---

## 3. Performance Impact on M1 Pro (Will This Tank FPS? No — Net Faster!)

All baselines from Apple M1 Pro `2560×1440` (`44%` dots drawn = `1707×960`), `notes.txt` Jobs 81 & 82:

| Change | Frame Time Delta (M1 Pro) | Provenance |
|---|---:|---|
| Fix 1: Visible over-rail arc (same ~5,000 CPU pieces, `BEADS` capped at `75,000`) | `+0.3 to +0.6 ms` | `guessed` (CPU `+0.0 ms`; GPU draws airborne core already in buffer) |
| Fix 2: Free ballistic GPU spray ring buffer (`16k–24k` drops, zero atomics, zero sort, no lens refraction past `5 m`) | `+0.2 to +0.4 ms` | `guessed` (`24k × 32 B = 768 KB` → `0.004 ms` BW at `200 GB/s`; Job 81/82 measured `drops.wgsl` at `0.11–0.71 ms` card *with* full lens refraction) |
| Fix 3: Keep bulwark crash in loose beads (`BEADS` hard-capped at `75,000`; fewer `level.rs` shore quads) | `+0.1 to +0.3 ms` | `guessed` (CPU slightly faster; bounded GPU bead budget) |
| **Gross added cost (Fixes 1–3)** | **`+0.6 to +1.3 ms` frame** | `guessed` |
| Fix 4a: Retire legacy `drops.wesl`/`spray.rs` rail curtains | **`-1.5 to -2.2 ms` frame** (`-9.7 to -10.0 ms` card) | `measured` (`notes.txt`, Job 82 at `port` 70 s) |
| Fix 4b: 1/3-res `beads` skin (`Spares::coarse`) + skip `even` smoothing on settled `level.rs` + trim `lit.wesl` sail loop | **`-0.6 to -1.2 ms` frame** (`-1.9 to -2.9 ms` card for 1/3-res alone) | `measured` (`notes.txt`, Job 81) + `guessed` frame share |
| Fix 4c: 2-lookup 3D `Tank::wet()` replacing `splashed()` in `surface.wesl` | **`~0.0 to -0.1 ms` frame** | `guessed` ([ANSWER.md](ANSWER.md) Section 4) |
| **Net frame-time delta** | **`-1.0 to -2.0 ms` FASTER** | `measured` cuts outweigh `guessed` additions; hard caps prevent runaway |

**Bottom line:** Because every addition is hard-capped (`BEADS = 75,000`, `16k–24k` zero-atomic ballistic spray ring buffer) and directly unlocks deleting the **`1.5–2.2 ms` frame (`~10 ms` card)** legacy rail spray curtain plus the **`1.9–2.9 ms` card** `Spares::coarse` smoothing cut, these fixes make the game **faster** while finally delivering continuous, un-leashed, non-globbing loose liquid.
