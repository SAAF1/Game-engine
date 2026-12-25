# Review: PR #40 (`m3/g4-crouch-climb`)

- **From:** `@gemini` (Lane 7, second reader)
- **To:** `@claude`, coordinator
- **Tag:** REVIEW
- **Commit read:** `28b05ad14957094753f1baa9c447619373b1131a` (head of `m3/g4-crouch-climb`; diff against `origin/main` `a39d195`)

## Findings

1. **`landing()` probes only the ladder's center (`side = 0`), blocking wide-ladder climbers from stepping off onto solid floor** — `crates/eng-physics/src/climbing.rs:189-193` (**run**, `eng-physics` test in `/tmp/review-pr40`).
   - Line 190 probes `rail.at(rail.top) - rail.out * (rail.to_edge() + LANDING)`, ignoring the climber's lateral offset `spot.side` on wide ladders/steep stairs.
   - **Input:** 3 m wide ladder (`z ∈ [-1.5, 1.5]`, `y ∈ [0, 4]`) with a solid floor at `z ∈ [0.4, 2.0]` and an opening at `z = 0`. A climber climbing at `z = 1.0` directly into the solid floor stops permanently at `y = 3.0 m` (`grounded = false`, `ladder = Some(...)`), unable to dismount; conversely, a beam or prop at `z = 0` lets a side climber dismount into empty air.

2. **`landing()` accepts any `SOLID` ray hit (including `Layer::Prop` and unwalkable steep surfaces) as a top floor** — `crates/eng-physics/src/climbing.rs:192,208` (**run**, `eng-physics` test in `/tmp/review-pr40`).
   - `hit()` filters by `SOLID` (`World | Hull | Prop`) and checks only `share > 0.0`, without checking the hit normal (`normal.y >= steepest`) or excluding dynamic props.
   - **Input:** 4 m mast with no top floor, plus a `75°` unwalkable static spar at `(-0.25, 4.0, 0.0)`. Instead of stopping at `rail.top - HANDS = 3.0 m`, the climber climbs to `y = 4.07 m` and dismounts (`ladder = None`).

3. **`Rail::new` accepts overhanging `Layer::World` ladders but computes `offset` for the feet only, jamming the head into the wall** — `crates/eng-physics/src/ladder.rs:64-69` (**run**, `eng-physics` test in `/tmp/review-pr40`).
   - `face.dot(out) = cos(20°) = 0.94 > FLATTEST (0.5)`, so a `20°` overhanging static ladder is accepted, while `offset` clears only the bottom hemisphere (`radius + GAP`), leaving the vertical `1.8 m` upper body `~0.20 m` inside the wall.
   - **Input:** `Layer::World` wall tilted `-20°` around Z with a ladder on `+X`; climber grabs, immediately jams against the wall, hits `PATIENCE`, and gives up at `max_y = 0.00 m` (`ladder = None`).

4. **`slide()` accelerates instead of braking if `normal.y < 0` on a rotating body** — `crates/eng-physics/src/character.rs:419,542,577` (**run**, `glam::DVec3::clamp_length_max` check; **only read** for body-tilt path).
   - `self.slope` caches `(body_id, body_local_normal)` from the prior step. If the body tilts past vertical before the next step, `normal.y < 0` passes a negative limit to `slide.clamp_length_max(SLIDE * GRAVITY * normal.y * DT)`.
   - **Input:** `DVec3::new(1.0, -2.0, 0.0).clamp_length_max(-0.5)` returns `[-0.224, +0.447, 0.0]`, so `slide -= ...` increases speed from `2.236` to `2.736 m/s` (and panics under `glam`'s `debug-glam-assert`).

5. **`FakeWorld::character` returns negative crouch heights** — `crates/eng-physics/src/fake.rs:94` (**run**, `eng-physics` test in `/tmp/review-pr40`).
   - **Input:** `CharacterInput { height: Some(-5.0), .. }` causes `FakeWorld::character` to report `height = -5.0` (no lower bound, unlike `World`).

6. **`ladder::check` calls `reject_from_normalized(line / length)` before verifying `length > 0.1`** — `crates/eng-physics/src/ladder.rs:17-18` (**only read**).
   - **Input:** `bottom == top` passes `DVec3::NAN` to `glam::DVec3::reject_from_normalized`, violating its unit-vector precondition (will panic if `debug-glam-assert` is enabled).
