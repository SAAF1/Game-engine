# Pre-PR Review: `m3/g2-commands` @ `a9148b4997084d15134302ca8e89a2b18a933992`

Pre-PR second-reader pass of `origin/m3/g2-commands` (over `origin/m2/train-1`) before opening a PR.

## Faults

1. **`Runner::scenario_hash` hashes visual-only model fields, invalidating replays on render-only edits** — `crates/eng-sim/src/players.rs:65-73` and `crates/eng-assets/src/lib.rs:15-36` **(only read)**
   - Docstring (`players.rs:65`) promises the hash "Changes with anything in the scenario that changes how it plays, but not with cameras or light."
   - `players.rs:68` serializes `(&self.models)` (`AssetManifest`), which includes purely visual fields (`gltf_path`, `gltf_path_astc`, `lods`, `interior_mask`), plus raw `model` paths inside `objects`/`characters`. Failing input: adding an ASTC texture variant, adjusting LOD `min_screen_height`, or updating a water `interior_mask` changes `scenario_hash()` and causes `replay()` (`players.rs:121-123`) to reject valid recordings even though physics (`colliders`, `center_of_mass`, `float`) is bit-identical. Hash only the simulation-relevant manifest fields.

2. **`CommandQueue::try_from` accepts deserialized save queues that violate `MAX_NOTICES` and `last`-step invariants** — `crates/eng-input/src/queue.rs:47-62,117-121` **(only read)**
   - `try_from` never checks `anomalies.len() <= MAX_NOTICES`, allowing a saved/crafted queue to bypass the `MAX_NOTICES = 1024` memory bound.
   - Line 54 passes `true` for every `last` entry and line 57 only checks `c.0.step.saturating_sub(current_step) > max_ahead`, accepting a `last` entry whose `step > current_step` (in the future!) and accepting a queue missing `last` entries for members of `players` (which `take_step` silently turns into `Command::idle` instead of rejecting the corrupt save).

3. **`Runner::command` uses silent last-wins on duplicate player commands, contradicting `CommandQueue`'s first-wins rule** — `crates/eng-sim/src/players.rs:45-58` and `crates/eng-input/src/mapping.rs:265-270` **(only read)**
   - Passing `&[cmd_a, cmd_b]` both for `(step: 0, player: PlayerId(0))` to `Runner::command` returns `Ok(())` and silently overwrites `cmd_a` with `cmd_b`, opposite to `CommandQueue::push` (`queue.rs:15`, first kept, duplicate dropped) and without surfacing an error.
   - Minor: in `mapping.rs:269`, an inverted binding (`invert: true`) at zero input returns `-dz(0.0, d) == -0.0`, which differs bit-wise from `Command::idle`'s `+0.0` (`recording.rs:115`) and emits a spurious `Op::W(-0.0, 0.0)` delta on idle step 0.

## Solid
- `Recording::record` / `validate_ops` (`recording.rs:124-134,284-308`) action bitmask cleanly allows `[R, P]` while rejecting duplicate or conflicting ops; `AssetManifest::load` expands `GroundFile` into `colliders`, so heightmap pixel changes are covered by `scenario_hash`; `eval_b` left-to-right float summation was checked in Python and cannot synthesize `NaN` from finite axes (`+inf + finite = +inf`, clamped to `1.0` by `dz`).
