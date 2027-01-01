# Milestone 3: Any game

- **Status:** Accepted
- **Track:** Systems. Runs **beside** [Milestone 2](./SPEC-M2-one-breathtaking-scene.md), with **at most two lanes**, neither touching the renderer. G5 and G7 wait until after Milestone 2's decision point.
- **Goal:** prove that the engine isn't a sailing engine, and give every later game its basics.

## What you can do at the end
Start a small land scene with no water in it. Walk a man over hills and into a building, crouch through a low door, climb a ladder, hear his steps change on wood and stone, open a menu, save, quit, and carry on from the same spot. Then start the ship scene with the same engine.

## Jobs
One job is about one agent-hour of focused work, plus review. That is the rate Milestone 1 ran at.

| Job | Builds | Owns | Needs | Jobs |
|---|---|---|---|---|
| **G1 Not only ships** | Sea is optional. `Fire` becomes a general "launch something". Ship gates and hulls move to `sandboxes/naval/`. A check for game words in `crates/` | `eng-sim`, `scenarios`, `sandboxes/naval` | S2 merged | 2 |
| **G2 One door for input** | Commands with step and player number, live or from a file. Recording and replay. Two players | `eng-sim` | G1 | 2 |
| **G3 Save and restore** | Full simulation state in one versioned file, physics included. Saving in memory without a file is built: `Runner::save`, `Sim::resume` | `eng-sim`, `eng-physics` | G2 | 2 |
| **G4 Moving like a person** | Crouch, stand only when there is room, climb ladders and steep stairs, slide on steep ground, step off moving floors | `eng-physics` | P4 (people and crates, #17) merged | 3 |
| **G5 Animation** | Blend walk, run, crouch, climb and idle from the simulated motion. Feet and hands placed on moving, uneven ground. **Read [LATER.md](../LATER.md#sailors-who-decide-for-themselves) first:** movements must fit later people/uses, and keep smooth blend/hesitation knobs (not just binary clips) so calibrated minds can show doubt later. **Try first:** Handcraft for hands, Neko Animator (MIT, headless MCP/CLI `check` + `picture`) for clip fitting/checking, and **Karada Pose** (CC0 biomechanical pose solver) ported to Rust for runtime reaching, gripping, joint limits, and balance ([notes](../references/characters-and-motion.md), [resources](../RESOURCES.md#karada-pose-cc0-biomechanical-pose-solver-and-1972-poses), [fast loops](../references/fast-ai-feedback-loops.md)) | `eng-bevy/src/animation/` | G4, a public man (C1), M2's decision | 4 |
| **G6 Sound** | Sounds from simulation events, placed in space, muffled by walls, by material. Checked by rendering to a file. Keep smooth mood/pacing knobs (not hardcoded binary `if in_combat` switches) so later directors/minds can steer audio ([LATER.md](../LATER.md#sailors-who-decide-for-themselves); [sound notes](../RESOURCES.md#3d-soundscapes--closed-loop-audio-qa-openai-audio-blog), runtime/occlusion: [`Firewheel`/`bevy_seedling` + `audionimbus`](../RESOURCES.md#spatial-audio-runtime--occlusion-g6-sound), CC0 starter clips/schema: [SFX Kit](../RESOURCES.md#sfx-kit-cc0-ui-starter-foley--agent-native-sound-metadata)) | `crates/eng-audio` | G2 | 3 |
| **G7 Menus and settings** | Menu, settings, key and gamepad mapping, readable text at any size (CC0 UI sounds: [SFX Kit](../RESOURCES.md#sfx-kit-cc0-ui-starter-foley--agent-native-sound-metadata); Bevy 0.20 input mapping: [`leafwing-input-manager` / `bevy_enhanced_input`](../RESOURCES.md#input-mapping-g7--perceptual-visual-diffing-xtask-compare)) | `eng-bevy/src/ui/` | G2, M2's decision | 3 |
| **G8 Land scene** | Rolling ground from a height map with collision, one building to walk into (blockouts/props: [Sculta](../RESOURCES.md#sculta-pure-rust-mit-b-rep-3d-modeling-engine-for-ai-agents) / [Bob](../RESOURCES.md#bob-125-mb-mit-parametric-3d-engine-for-blockouts-and-props); Bevy 0.20 grass/flora: [`bevy-grass` + `sylva`](../RESOURCES.md#procedural-flora-grass--octahedral-impostors-m6--g8)), no water plugin loaded | `sandboxes/land`, `eng-physics` shape, `eng-assets` | G1 | 3 |
| **G9 Wind and weather core** | One wind and weather field, a pure function of seed, place and time. No visuals | `crates/eng-env` | Nothing | 2 |
| **G10 Proof** | Both sandboxes, all gates, a short video of each | Everything here | All | 2 |

Total: about **26 jobs**.

## Gates

| # | Gate | Pass means |
|---|---|---|
| 1 | No sea needed | The land scene runs with no sea, water or hull code loaded. A check fails if `crates/` names a ship, cannon or sailor in its API |
| 2 | Replay | A recorded session replays to the same fingerprint, twice |
| 3 | Save | 60 s without a break and 30 s + save + new process + 30 s end with the same fingerprint, on the ship and on land |
| 4 | Two players | Two people with separate inputs in one scene, on the ship and on land |
| 5 | Crouch and climb | A 1.8 m man passes a 1.5 m opening crouched and never stands up into a ceiling. He climbs ladders from 50° to 90° on a deck rolling 15° |
| 6 | Feet | While a foot is down it slides ≤ 2 cm and sinks or floats ≤ 2 cm, on stairs, slopes and the rolling deck. Stored movements are checked before they go in, perhaps with [Neko Animator](../references/characters-and-motion.md) |
| 7 | Sound | Every event sounds within one step, from the right side, without clipping. Measured from the rendered file |
| 8 | Menus | Every page works with keyboard and gamepad alone, and passes a picture check at 1280 × 800 and 4K |
| 9 | Milestone 1 still holds | All its gates pass unchanged from `sandboxes/naval/` |

## Keep these open
For all that is still to be built here, from [LATER.md](../LATER.md#rules-that-keep-likely-later-games-possible):
- **Animation (G5):** what the simulation hands over is a short list of movements with shares, not one clip.
- **Sound (G6):** a thing sounds like the material it breaks as. One word for both.
- **Weather (G9):** built, as a pure function of seed, place and time. A change while one plays becomes one more input, a recorded and saved list of changes. The function stays pure.

## Open questions
- **Physics state format:** `oxijolt`'s saved state may only load in the same build. G3 tests that first. If so, a save also stores what is needed to rebuild the bodies.
- **Sound library:** compare Bevy's own audio with one alternative before writing code.
- **Text in menus:** Bevy's UI first. Replace it only if it can't meet gate 8.

## Proposed savings
**Proposed savings.** Gemini's ideas for this, to weigh when it is built. Options, not decisions, and none is measured unless it says so. What the numbers mean: [SAVINGS.md](../SAVINGS.md).
- **G5 Animation:** fewer bones far away (E304), men farther off share poses (E317), faces stop moving in detail beyond about 7 m (E330), stored movements packed smaller once there are many (E344), only the moving parts of a face (E342, E343).
- **G6 Sound:** fix footsteps before crowds make sounds (E458). Sound that finds its way through rooms and doors (E464), and an echo from each room's own size and walls, which the light already knows (E494, E495). Sounds close together count as one, 250 in 32 voices (E482, E483).
- **G3 Save:** saving builds a tiny text for each byte (E414).
- **G8 Land:** its shape for the physics in tiles, in the background (E461).

## Not in this milestone
Crew AI, ragdolls, terrain beyond one small scene, networking, a level editor.
