# Consider Later Roadmap (Hazy / Unscheduled)

- **Status:** Unscheduled brainstorm (`@saaf1`, 2026-12-31). **Not an approved build spec** — nothing here is started until promoted to a spec or game-repo plan. For active architectural guardrails ("Keep to this"), see [`LATER.md`](./LATER.md).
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
- **4K 120 FPS with NVIDIA DLSS** (`dlss_wgpu`, built into Bevy).
- **Hardware Ray Tracing ([`Solari`](./specs/SPEC-M2-one-breathtaking-scene.md#later-only-after-this-passes)):** Real multi-bounce sunlight through open hatches, gun ports, and fresh cannon holes + true wet-deck reflections.
- **"Whole-Hog" Ocean, Clouds & VFX:** Full-res planar reflections, higher-res FFT bands, wave self-shadowing, underwater caustic shafts ([`three-waterworks`](./RESOURCES.md#three-waterworks-mit--apache-20-webgpu-water-blueprint)), 5–10× more GPU spray/rain/splinters ([`bevy_hanabi`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)), live evolving 3D clouds ([`bevy-volumetric-clouds`](./RESOURCES.md#gpu-particles-6-way-smoke--volumetric-clouds-speed-ideas--m5)), and 2–4× farther LOD/impostor draw distances.
- **Free Offline "Asset Factory" (CUDA / OptiX):** Run [`Kimodo`](./references/characters-and-motion.md#1-motion-retargeting-grasping--automated-animation-qa-for-g5-and-m5-crew) locally for bespoke sailing/combat animations, 10–20× faster Blender `OptiX` baking (character heads, 6-way smoke flipbooks, normal/AO maps), and local AI tools (`Marigold`, `LAM_Audio2Expression`) at $0 cloud cost.

---

## 4. Deep Horizon Engine Upgrades *(Only When a Game Asks for Them)*
- **Camera Director / Cutscene Timeline:** Text-driven camera sweeps, focus pulls, slow-mo, and synced dialogue/animation/sound for story moments or trailers. *(Est. lift: Small–Medium.)*
- **Splines:** Smooth ground-hugging curves for roads, rivers, harbor piers, stone walls, fences, ropes, and camera/patrol paths. *(Est. lift: Small.)*
- **Open World (Milestone 6):** Streaming terrain/islands ([`bevy-clipmap`](./RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010)), floating origin, forests & grass ([`sylva` + `bevy-grass` + `boimp`](./RESOURCES.md#procedural-flora-grass--octahedral-impostors-m6--g8)), and modular harbor towns ([`ghx_proc_gen`](./RESOURCES.md#large-world-terrain-clipmaps-wfc-towns--lanrollback-networking-m6--adr-010) + [multi-view interior mapping](./RESOURCES.md#multi-view-depth-interior-mapping-shopfront-parallax-in-4-mib)).
- **Next-Level Simulation:** Disturbed-ocean ripple grid (ships/krakens/jumpers rocking other boats), Water/Smoke v2, deep anatomical injuries, mix-and-match human library, and **AI decision-model crew/captain minds** ([`gemini-decision-2` & `Jev-Style-0.8B`](./RESOURCES.md#jev-and-its-open-copies-models-that-only-choose) — `gemini-decision-2` runs in ~120–170 ms at ~$0.015–$0.04/hr with 0% M1 Pro GPU/RAM overhead using batched interrupts, while local `Jev-Style-0.8B` works offline for 1 Captain/First Mate on Mac or larger crews on a 32 GB RTX PC).
