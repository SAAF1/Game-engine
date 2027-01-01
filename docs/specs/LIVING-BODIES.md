# Living bodies: reflexes, a clean mind plug, and tool use

- **Status:** Proposed 2026-12-31 for review by Claude and approval by `@saaf1`. **Not approved to build yet.** Intended as the first weekend overflow wave after [`NEXT-ROUND.md`](./NEXT-ROUND.md) Rows 2–7 (or as builder lanes open up).
- **Rests on:** [`PEOPLE.md`](./PEOPLE.md) Part A (`A1`–`A7`), [`GAME-RULES.md`](./GAME-RULES.md) (`crates/eng-rules`), and [`BREAKING.md`](./BREAKING.md) (`a`–`b` blow).
- **Honors:** [`LATER.md`](../LATER.md#sailors-who-decide-for-themselves), [`ADR-010`](../decisions/ADR-010-keep-multiplayer-possible.md), and the foundation restrictions agreed in [`2026-12-31-gemini-reply-foundations.md`](../../collab/messages/2026-12-31-gemini-reply-foundations.md) (permanent `Name`s, `StepIn`, `cause: Option<Name>`, filtered `LocalView` instead of `&Sim`).

## The idea
`PEOPLE.md` Part A gives people working physical bodies (feet, pushes, ragdolls, gripping, carrying, swimming), but only when directly commanded. This slice turns those capabilities into **visibly alive, general-purpose behavior** in ~11 jobs — **with zero throwaway code**, because every piece becomes:
- **Tier 1 (permanent local reflexes):** instant physical reactions that never wait for an AI model (brace on tilt, get up, swim to safety, local steering).
- **The `Mind` plug (`LocalView + LegalOptions -> Choice`):** the exact boundary where `gemini-decision-2` or `OneJev-0.8B` will snap in later without rewriting any movement, gripping, or replay code.
- **Tier 3 (permanent offline/crowd fallback):** a ~30–50 line `RuleMind` for station-keeping, affordance tool pickup, self-defense, and resuming work.

## Is it general? (Zero game words in `crates/`)
| Game | Uses the exact same code with only new text/tags |
|---|---|
| **Sailing** | Deck tilts > 25° → grab nearest `hold` rail; boarder attacks → drop station, grab nearby `weapon` (hatchet/pin), strike, return to station |
| **Castle siege** | Wall shakes → grab parapet; attacker climbs ladder → grab nearby club/axe, defend gate, resume crank |
| **Town / heist** | Loud crash → turn head (`look_at`); brawl starts → grab chair/crowbar, yield when hurt, sidestep crowds |
| **Survival** | Knocked into river → swim to nearest `climbable` bank/ladder; drop heavy sack when fleeing |

## Rules
1. **No game words in `crates/`.** No "sailor", "cannon", "hatchet", or "health" in `crates/eng-*`. Objects declare plain string tags (e.g. `weapon`, `hold`, `station`, `climbable`, `heavy`). Health/yield thresholds live in the sandbox's `Rules` (`eng-rules`).
2. **Minds never see `&Sim`.** A mind only receives a compact, filtered `LocalView` (own state, nearby visible/audible entities within range/FOV, recent local events, and Rust-filtered legal options).
3. **One recorded input door (`ADR-010`).** Every reflex and mind choice enters through `eng-rules` / `Runner` commands and is recorded. Replays never re-run minds; saves at any step end bit-for-bit identical.
4. **Permanent `Name`s everywhere.** Targets, tools, stations, and `cause: Option<Name>` on strikes/blows use `Name`, never startup array slots or raw strings.
5. **No navmesh or deep injury bloat.** Open-deck / single-courtyard local steering only; simple hit/yield counter in sandbox rules.
6. **Plain test pieces only** (`AGENTS.md` Rule 3). No new dressed-up art assets.

## Steps (~11 jobs total)

| Step | What it builds | Owns | Needs | Jobs | Done when (objective) |
|---|---|---|---|---|---|
| **L1. Object tags & `look_at` gaze** | Optional `tags: Vec<String>` on object data (`weapon`, `hold`, `station`, `climbable`). Optional `look_at: Option<DVec3>` per person in `eng-sim` → `Frame` → `eng-bevy` `Gaze` (defaults to idle glances when `None`). | `eng-sim` (`load.rs`, `lib.rs`, `save.rs`), `eng-bevy` (`character/gaze`) | Nothing (**can start in parallel during `NEXT-ROUND`**) | 2 | Tags load, validate, and save; `look_at` turns a person's head toward a target point within 5° in a headless clip; old scenes unchanged. |
| **L2. Melee `Strike` action** | General `Strike { who: Name, target: Name }` command: if within reach (holding a `weapon`-tagged item or bare-handed), delivers one `Breaking` blow + `PEOPLE` `A2` push with `cause: Some(who)` (scaled by held mass/tag). Refuses out-of-reach or limp/incapacitated actors with a clear reason. | `eng-sim` (pen needed), `eng-physics` | `Breaking` a–b, `People` A2, A6 | 2 | A person holding a 1.5 kg `weapon` strikes a wooden plank (splits/breaks it) and strikes a standing person (pushes/knocks down per `A2` table); out-of-reach is refused; save/replay differs by 0 bits. |
| **L3. `LocalView` & `Mind` trait** | New small crate `crates/eng-mind` (zero Bevy, zero network, zero game words): `LocalView` builder (range + simple line-of-sight filter over nearby entities, hazards, tags, and recent events), `OptionId` list (≤ 8 legal options), `Mind` trait (`choose(&LocalView, &[LegalOption]) -> Option<Choice>`), and `Job` state (current station/task + pause/resume stack). | New `crates/eng-mind`, root `Cargo.toml` | `GAME-RULES` step 2 (**can start in parallel**) | 2 | Unit tests prove an object behind an opaque wall is absent from `LocalView`, `LegalOptions` never exceeds 8, and `Job` pauses/resumes cleanly across save/restore. |
| **L4. Tier 1 instant reflexes + local steering** | Pure-Rust, 0 ms local reflex layer (runs before `Mind`): (a) floor tilt > 25° or jolt → grab nearest `hold` grip within reach (`A5`); (b) knocked down → stand up (`A4`) when clear; (c) in water → swim toward nearest `climbable` / floating object (`A7`); (d) open-deck 2D obstacle & neighbor separation steering (`A1`). | `crates/eng-mind` | `People` A1, A4, A5, A7, L3 | 2 | On a floor tilting to 35°, 10/10 people near a rail grab it and stay aboard while 10 without rails slide; knocked overboard, a swimmer reaches a ladder and climbs out; 20 walkers cross a crate-strewn deck without walking through each other or into crates. |
| **L5. Tier 3 `RuleMind` + affordance tool use** | Clean ~40-line `RuleMind` implementing `Mind`: station-keeping, drop heavy load on threat, scan `LocalView` for nearest `weapon` tag when threatened while unarmed, walk to it, grab (`A5`/`A6`), `Strike` (`L2`), yield/retreat when hurt (sandbox counter), and resume paused `Job` once threat is down. Plus simple neighbor help (step in to help push a heavy `A6` cart) and `look_at` on loud impacts/threats. | `crates/eng-mind` | L1, L2, L3, L4 | 2 | 100% deterministic across 2 replays and mid-fight save/load; passes all unit scenarios (unarmed threat → tool grab → fight → resume; hurt → yield; loud impact → head turns). |
| **L6. "Living Deck" showcase sandbox & clips** | Small sandbox (`sandboxes/living-deck`, plain test pieces only) driving `eng-rules` + `eng-mind` (`RuleMind`): (1) tilting deck with rails & crates; (2) station worker + nearby `weapon` tool + incoming attacker + stairs/ladder + loud impact. Generates headless video clips + JSON receipt. | New `sandboxes/living-deck` | L1–L5 | 1 | Automated clip proves: (a) tilt → rail grab, (b) loud hit → heads turn, (c) attack → worker abandons station, grabs tool, strikes attacker limp down stairs, returns to station, (d) save halfway → 0-bit diff. |

## Explicitly out of scope (keeps this at ~11 jobs, not 50+)
- **No multi-deck navmesh** (`rerecast` + `landmass`, 12–15 jobs) — stays in Milestone 5. Open deck / single courtyard only here.
- **No deep anatomical injury / bleeding** (10+ jobs) — stays in Milestone 5. Simple hit/yield counter in `sandboxes/living-deck` rules only.
- **No `Part B` smooth animation / look-dev** — stiff crash-test-dummy motion is expected until `@saaf1` reviews `Part B` and `G5`.
- **No live cloud API calls yet** — `gemini-decision-2` / `OneJev-0.8B` drop into L3's `Mind` trait later via `GAME-RULES`'s recorded outside-answer slot.

## When to stop
- Same rule as [`NEXT-ROUND.md`](./NEXT-ROUND.md#rules-for-a-round-alone): **two honest tries per step, then park it** with a clip and what failed.
- If `L2` (`Strike`) conflicts with `eng-sim` pen work still finishing in `NEXT-ROUND.md`, build `L1` (tags/gaze) and `L3` (`crates/eng-mind` standalone) first — neither needs the `eng-sim` pen.
- **Optional follow-on after L6 (if weekend capacity remains):** [`EXPLOSIONS.md`](./EXPLOSIONS.md) (`X1–X4`) and [`FIRE.md`](./FIRE.md) (`Part A: A1–A3`), which plug directly into L4's hazard reflexes.
