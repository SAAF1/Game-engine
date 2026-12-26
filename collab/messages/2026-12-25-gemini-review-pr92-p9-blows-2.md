# Second reader: PR #92 (`m3/P9-blows-2`)

- **Commit read:** `d3e3f5e150afa1fa10707694603234a6aaad65a9` (against `origin/main` `a1780f1`)
- **What was run:** Python reproductions of `blow()`'s momentum cap (`contacts.rs:240-242, 274-276`) on a crate-vs-dynamic-ship impact and of `Contacts::update`'s mid-step `known` mutation (`contacts.rs:92-135`).

## Faults

1. **`blow()` caps impulse using the *heavier* body (`max`), disabling the cap whenever a prop hits a dynamic ship hull** — `crates/eng-physics/src/contacts.rs:226, 240-242, 274-276` **(run)**.
   - By Newton's third law, the contact impulse acts equally on both bodies, so the tighter upper bound comes from the *lighter* body (`min`), not the *heavier* (`max`). In `tests/bodies.rs:383`, the floor is `Static` (`mass: None`), so this bug is invisible there.
   - **Input:** `10 kg` crate hitting a `300,000 kg` dynamic ship hull at `3 m/s` (`true blow ≈ 30 N·s`) with `1 mm` gap (`rest = 0.24 m/s`, `bounce = 0.5`): `most = max(10 * 3.17, 300_000 * 0.1718) = 51,532.5 N·s` and `heaviest * rest * 1.5 = 108,000 N·s`, yielding a useless cap of **`159,532.5 N·s`** (`> 5,000×` the real blow).

2. **`known` reads mutated `self.touching` instead of `touched_before`, defeating "nearest gap wins" on soft new contacts** — `crates/eng-physics/src/contacts.rs:75, 92, 107, 109, 114` **(run)**.
   - When substep 1 accepts a pre-touch manifold (`gap > 0`), line 107 inserts `pair` into `self.touching`. In substep 2 of the *same* step, line 92 reads `self.touching.contains(&pair)` (`true`) instead of `touched_before.contains(&pair)`.
   - **Input:** A new contact closing at `0.3 m/s` (`<= HIT = 0.5`) with substep 1 at `gap = 0.001 m` (`known = false`, `started = true`) and substep 2 at `gap = -0.0005 m` (`known = true` → `started = false` → `better = false`). Substep 2 never replaces substep 1, keeping the pre-touch `gap = 0.001 m` contact despite `last > 0.0 && gap < last`.

3. **A hard second-corner hit in the same step is dropped if an earlier substep already penetrated softly** — `crates/eng-physics/src/contacts.rs:113-119` **(only read)**.
   - `better` requires `!found[i].started || (!swept && last > 0.0 && gap < last)`.
   - **Input:** A tumbling crate not previously touching lands softly on corner 1 in substep 1 (`gap = -0.0001 <= 0.0`, `started = true`, `blow = 1 N·s`) and slams corner 2 in substep 3 (`closing = 4 m/s`, `blow = 40 N·s`). Because `last <= 0.0`, `better` is `false` and corner 2's blow is discarded.

4. **`is_pushed` triggers on any non-touching prop near a heaving/slamming dynamic hull** — `crates/eng-physics/src/contacts.rs:99-100, 193-198` **(only read)**.
   - `is_pushed` returns `true` if *either* body's velocity changed by `> NO_HIT` (`0.172 m/s` per step, `10.3 m/s²`).
   - **Input:** A crate skimming `10 mm` above a dynamic ship deck during a wave slam (`hull Δv > 0.172 m/s`) satisfies `is_pushed == true` via the hull's acceleration, re-enabling phantom non-touching hits when `closing * ROUND >= gap`.

## Checked and found solid
- `goes_on` (`contacts.rs:166-179`) binary-searches `self.list` by sorted `[a.0, b.0]` (matching the sort at line 161) and restricts suppression strictly to the same body pair, fixing the two-cannonball suppression tested in `tests/cannon.rs:67-90` **(only read)**.
