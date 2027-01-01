# Consider Later Roadmap (Hazy / Unscheduled)

- **Status:** Unscheduled brainstorm (`@saaf1`, 2026-12-31). **Not an approved build spec** — nothing here is started until promoted to a spec or game-repo plan. For active architectural guardrails ("Keep to this"), see [`LATER.md`](./LATER.md). For AI-native engine & agent-workflow brainstorms, see [`AI-NATIVE-ENGINE-BRAINSTORMS.md`](./AI-NATIVE-ENGINE-BRAINSTORMS.md).
- **Context:** Tailored around `@saaf1`'s **16" M1 Pro MacBook Pro** (60 FPS baseline) paired with a high-end **Windows PC (RTX 3070 Ti–4080, 32 GB DDR5)** for local play, Ultra visuals, and offline asset generation.

---

## 1. Playing Together at Home (M1 Pro + High-End PC on LAN)
- **2-Player Home LAN ([`lightyear`](./RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010)):** High-end PC runs as the authoritative Host simulation (per [`ADR-010`](./decisions/ADR-010-keep-multiplayer-possible.md)); M1 Pro connects over local Wi-Fi/Ethernet and only renders its own view. *(Est. lift: Medium, ~10–15 jobs.)*
- **Easy Shipping to Another PC:** Single double-clickable `.exe` / `.app` bundle, loading-screen shader pre-warming (avoids first-shot shader compile stutters on Windows DX12/Vulkan), and automatic crash logs. *(Est. lift: Small–Medium.)*
- **Comfort, Feel & Live Debugging:** Motion-sickness comfort toggles for rolling ships (horizon lock / reduced sway), gamepad rumble/haptics, and a toggleable in-game dev overlay (free-cam, slow-mo, live FPS/ms breakdown, collision/navmesh/wind/AI debug views). *(Est. lift: Small.)*

---

## 2. Game-Layer Ideas *(Belong in the Game Repo, Not `crates/`)*
- **Manual Sailing vs. First Mate AI:** Full manual wind/sail-trimming for players who want authentic naval seamanship, or delegate the helm/sails to an AI First Mate issuing the same realistic crew commands. *(Builds on M4 `eng-aero` + `eng-env`.)*
- **Captain’s Cabin Tactical Map Table:** Interactive 3D map table with wooden ship minis whose positions update only as lookout/messenger reports arrive, plus written/messenger orders that subordinate captains interpret with natural "friendly fog of war."
- **Reusable Game-Loop Glue:** Interaction prompts (*"Press E to haul rope"*), HUD widgets (compass, wind gauge, ship diagram), subtitles/localization tables, stamina, and status effects (wet, cold, bleeding, exhausted).

---

## 3. Unlocking a High-End RTX PC *(Zero Engine Rewrites)*
Uses the same continuous quality knobs and deterministic world (`ADR-009`), unlocking an automatic **Ultra PC** tier:
- **4K 120 FPS with NVIDIA DLSS** (`dlss_wgpu`, built into Bevy; see also [`ThreeRT` `gpu/crates/reconstruction`](./RESOURCES.md#bevy-020-upscaling--dynamic-resolution-m1-pro--desktop) for per-view DLSS/MetalFX/FSR wiring in Rust/`wgpu`).
- **Hardware Ray Tracing ([`Solari`](./specs/SPEC-M2-one-breathtaking-scene.md#later-only-after-this-passes) + [`ThreeRT` `gpu/crates/rt-scene` & `shaders/`](./RESOURCES.md#bevy-020-upscaling--dynamic-resolution-m1-pro--desktop)):** Real multi-bounce sunlight through open hatches, gun ports, and fresh cannon holes + true wet-deck reflections.
- **"Whole-Hog" Ocean, Clouds & VFX:** Full-res planar reflections, higher-res FFT bands, wave self-shadowing, underwater caustic shafts ([`three-waterworks`](./RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)), 5–10× more GPU spray/rain/splinters ([`bevy_hanabi`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)), live evolving 3D clouds ([`bevy-volumetric-clouds`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)), and 2–4× farther LOD/impostor draw distances.
- **Free Offline "Asset Factory" (CUDA / OptiX):** Run [`Kimodo`](./references/characters-and-motion.md#1-motion-retargeting-grasping--automated-animation-qa-for-g5-and-m5-crew) locally for bespoke sailing/combat animations, 10–20× faster Blender `OptiX` baking (character heads, 6-way smoke flipbooks, normal/AO maps), and local AI tools (`Marigold`, `LAM_Audio2Expression`) at $0 cloud cost.

---

## 4. Deep Horizon Engine Upgrades *(Only When a Game Asks for Them)*
- **Camera Director / Cutscene Timeline:** Text-driven camera sweeps, focus pulls, slow-mo, and synced dialogue/animation/sound for story moments or trailers. *(Est. lift: Small–Medium.)*
- **Splines:** Smooth ground-hugging curves for roads, rivers, harbor piers, stone walls, fences, ropes, and camera/patrol paths. *(Est. lift: Small.)*
- **High-Impact Scene Dressing & Surface Detail:** **Procedural clutter placement** (rule-based scattering of small props—ropes, buckets, debris, pebbles, leaves—so decks and towns feel lived-in without hand-placing every item), **multi-channel material decals** (stamping scorch marks, mud, puddles, blood, or splinter scars that modify color + roughness + normal together without cutting the mesh; pairs with [`bevy_carnage`'s `wetmap`](./RESOURCES.md#plane-cut-fracture-persistent-damage-maps--csg-m5--latermd)), and **shadow-preserving roof/wall cutaways** ([`raysynapse` `cutaways.md`](./references/raysynapse.md)) for angled/tactical views into cabins and buildings. *(Est. lift: Small–Medium.)*
- **Open World (Milestone 6):** Streaming terrain/islands ([`bevy-clipmap`](./RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010)), floating origin, forests & grass ([`sylva` + `bevy-grass` + `boimp`](./RESOURCES.md#procedural-flora-grass--octahedral-impostors-m6--g8)), and modular harbor towns ([`ghx_proc_gen`](./RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010) + [multi-view interior mapping](./RESOURCES.md#multi-view-depth-interior-mapping-shopfront-parallax-in-4-mib)).
- **Next-Level Simulation:** Disturbed-ocean ripple grid (ships/krakens/jumpers rocking other boats), Water/Smoke v2, deep anatomical injuries, mix-and-match human library, and **AI decision-model crew/captain minds** ([`gemini-decision-2` & `Jev-Style-0.8B`](./RESOURCES.md#jev-and-its-open-copies-models-that-only-choose) — `gemini-decision-2` runs in ~120–170 ms at ~$0.015–$0.04/hr with 0% M1 Pro GPU/RAM overhead using batched interrupts, while local `Jev-Style-0.8B` works offline for 1 Captain/First Mate on Mac or larger crews on a 32 GB RTX PC).

---

## 5. Semantic Physics & Decision-Model Brainstorms *(Move 37)*
> **Not build orders:** Everything in this section is an unscheduled creative brainstorm to think on when designing future games or engine hooks. **Do not implement any of these** unless `@saaf1` explicitly promotes one into a milestone spec or game-repo plan.

**Core premise:** Treat a fast, calibrated-probability, multimodal decision model (`gemini-decision-2`: ~120–170 ms, $0 output, up to 1,000 parallel questions on one shared context) as a **second physics engine** alongside Jolt — **Physical Physics** (forces, collisions, wood breaking) + **Semantic Physics** (what an action *means* to thinking minds). Built as **one tiny engine primitive (`eng-mind` Decision Bus)** that sends a compact scene card + typed questions asynchronously, samples calibrated probabilities with seeded RNG, and feeds actions through the recorded input door ([`ADR-010`](./decisions/ADR-010-keep-multiplayer-possible.md)).

- **Player-Invented Tactics & Living Referee:** Instead of pre-coding every trick, a Semantic Referee turns raw physical stunts (barricading a hatch with crates, shooting a cliff to trigger a rockslide, tossing rum overboard to distract starving enemies) into game meaning on the fly.
- **Calibrated Probabilities → Human Hesitation & Body Language:** A 52%/48% split doesn't just flip a coin — animation/pose blends show genuine hesitation, glancing at exits, or reluctant obedience.
- **Crowd Social Contagion (No Fake Morale Bar):** Evaluate 100+ NPCs in one batched call on a shared shock event so panic, heroism, grudges, and mutiny emerge naturally from neighbors reacting to neighbors.
- **True Theory of Mind & Anti-Cheese:** Use 1,000 parallel questions per shared scene to model what an opponent thinks *you* are thinking, learn your signature habits across battles, and spot/counter cheesy exploits (e.g., rolling a powder keg or blasting through a wall instead of funneling through a camped doorway).
- **Real Bluffing, Information Asymmetry & Broken-Telephone Orders:** NPCs only see what they actually observe — enabling painted fake gunports, disguises, social stealth, and subordinate captains interpreting rushed/ambiguous orders through their own personality and stress.
- **Multimodal Voice & Sight:** Players speak naturally into a mic (model judges both *words and vocal tone* — calm vs. panicked — without rigid voice menus) or NPCs judge low-res snapshots for untagged visual cues (*"does this look like a trap?"*).
- **Unreliable Narrator / Perception Warping:** Wire the decision model into the *player character's* psychology (exhaustion, fog-of-war fear, adrenaline) so renderer/audio subtly hallucinate contextually plausible threats (e.g., mistaking driftwood in fog for a boarding boat until closer).
- **Non-Human & Alien Minds:** Prompt decision brains with predator/animal instincts (a pain-averse, curious kraken or wolf pack that learns from fire and adapts) instead of scripted Phase 1/2/3 boss loops.
- **Living Folklore & Mutating Rumors:** Background ticks turn actual battles into oral history that mutates across ports, so distant towns react to *myths* about your playthrough.
- **Invisible Film Director:** Score dramatic qualities (tragic, triumphant, tense, ironic) in real time to drive silence-before-impact music cuts, camera lingers, and emotional pacing.
- **Zero-UI Intention Prediction:** Infer obvious human intent from physical context (+ optional voice) so deep sims don't require 45 keybinds and nested radial menus.
- **Multiplayer "Trojan Horse" Crews:** In 2-player LAN, Host-run AI officers have private loyalties and ambitions — letting a rival player secretly bribe or turn your quartermaster mid-match.
- **Death of Quest Logs & Dialogue Trees:** Give factions, towns, and a background Pacing Director lightweight decision brains so world politics and story pressure emerge without authored branching trees.
- **Visual Camouflage, Decoys & Physical Acting:** Feed an enemy lookout a low-res snapshot from his own telescope/view so fake gunports, broomstick-and-coat decoys, and real physical disguises fool (or fail to fool) what the AI actually *sees*.
- **Playing Inside Probability Space ("Read the Room"):** Surface calibrated probabilities as a live playable mechanic (e.g., sensing a bosun at 53% loyal / 47% mutinous) where physical posture, actions, and voice shift the tipping point in real time.
- **"Reverse Games" (Living Machine Without You):** A 100-man ship sails, argues, fights, wins, or sinks autonomously — letting the player play a stowaway, spy, doctor, or powder monkey subtly nudging a living organism instead of triggering scripted cutscenes.
- **The 12-Person Jury / Emergent Politics:** Run a 12-person jury, war council, or mutiny vote in a single 120 ms call where every member votes independently from their own biases, grudges, and past history with the player.
- **50 Parallel "What-If" Futures (War-Gaming Advisors):** Use 1,000-question single-pass calls so a First Mate or advisor tests 15 tactical options against enemy psychology and crew stress in 120 ms and gives real tactical intuition.
- **Zero-Softlock Continuity Guardian:** A lightweight background watcher spots broken physics states (key lost overboard, jammed door) and improvises an in-world recovery instead of soft-locking or popping `MISSION FAILED`.
- **Engine Self-Critic (`cargo xtask shot` + Multimodal Rubric):** Use `gemini-decision-2` calibrated rubric scoring (`score` 2–255) on headless screenshots during overnight builds to flag visual, animation, or physics defects automatically for pennies.
- **No-HP-Bar Surrender & Turning Points:** Battles end when a crew/captain realizes they've lost (striking colors, parleys, desperate sabotage) rather than grinding every entity to 0 HP.
- **Living Doctrine & Mentorship:** An AI protégé/First Mate builds a short doctrine card by observing *your* playstyle and applies it when commanding another ship or taking the helm.
- **First-Contact & Broken-Language Physical Acting:** Communicate with factions who don't share your language purely via physical actions, props, gestures, and vocal tone judged multimodally.
- **Post-Battle Court-Martial (Recorded Physics Morality):** An admiral panel judges your actual recorded physical actions (`ADR-010`) after a battle rather than `[Good]/[Evil]` dialogue buttons.
- **Living Architecture:** Give a haunted house, dungeon, or cursed ship a decision brain whose actions are doors, lights, creaks, and fog reacting to player gaze and hesitation.
- **Rumor-Driven Economies & Bank Runs:** Port merchants and smugglers react to news/blockades/rumors so gameplay moves markets organically.
- **Overnight Synthetic Playtest Swarm:** Run dozens of distinct AI player personalities headless at 10× speed overnight to catch exploits, balance issues, and dead-ends before humans play.
- **Semantic Hardware LOD (Story-Importance GPU/CPU Budget):** Allocate drawn detail (cloth, faces, crowds) by *semantic importance* (`0.0–1.0`) rather than raw meters from camera (e.g., high detail on the sailor holding a lit match near powder 40 m away, cheap VATs on idle clutter 5 m behind you). Physics may only follow it if the importance is itself recorded and saved, or replays and saved games come apart ([`ADR-010`](./decisions/ADR-010-keep-multiplayer-possible.md)).
- **Universal "Improv Physics" (Uncoded Object Properties):** When a player combines any Object A + Object B + Action, score continuous physical properties (*smothers fire, reflects sunlight, floats, muffles sound, jams a door*) in 120 ms and feed them straight into existing engine systems — no 10,000 hardcoded item recipes.
- **Subjective Dual-Reality Co-op:** In 2-player LAN (`ADR-010`), one objective physics world renders two different subjective realities per player's character expertise or mental state (e.g., shipwright sees hairline hull cracks; paranoid smuggler hears whispers and sees hidden panels), forcing real-life player communication.
- **The "Schrödinger World" (On-Observation Collapse):** Leave unobserved rooms/outcomes in superposition until the millisecond you open the door, collapsing into the tightest dramatic/logical fit consistent with every clue already observed.
- **Zero-Dialogue "Pixar Empathy":** Ban AI-generated chat text completely and use zero-output decision probabilities exclusively to drive silent, physical body language (gaze, spacing, hesitation, sharing props) — zero chatbot slop.
- **Controls That Fight Back:** Place a calibrated obedience-vs-terror layer between controller inputs and a mount/crewman/panicked body so steering becomes a living relationship of trust rather than a robotic forklift.
- **Split-Second "Bullet-Time of Thought":** On a sudden shock (cannonball through the wall), 30 people show 30 distinct, deeply human involuntary micro-reflexes simultaneously. A model's answer takes 120–170 ms and more on a bad line, too late for a flinch: **simple rules make the reflex at once,** from traits the model may have set before, and one batched call decides what each does next.
- **Live Acoustic Lie Detector:** Feed live voice-chat audio directly to the multimodal decision model so listening NPCs detect pauses, rushing, pitch shifts, and factual contradictions in real time.
- **Playable Metaphor & Dream Logic:** Evaluate poetic/metaphorical rules you cannot write in Rust `if` statements (*"anything you refuse to look at grows larger"*, *"gravity gets heavier when you act selfishly"*) and drive real physics/shaders from the probabilities.

**Keeping the door open:** [the rules in `LATER.md`](./LATER.md#rules-that-keep-likely-later-games-possible) say what today's work must respect. In short: decisions enter through the recorded input door, a mind gets only what that person could notice, reports can say who did it, and poses, sound and camera take shares rather than an on/off switch.

