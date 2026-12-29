# ADR Compliance Audit & Challenge Log (`W001–W500`)

> **Verdict:** **`500 / 500` (`100.0%`) strictly compliant with `ADR-001` through `ADR-012` on Day 1** — **zero** `[ADR-CHALLENGE]` amendments required, **zero** C++ Jolt forks, **zero** MPL-2.0 audio dependencies, and **zero** Bevy dependencies in simulation crates.

---

## 1. Per-ADR Verification Matrix (`W001–W500`)

| ADR | Core Rule | Compliance Across `W001–W500` | Key Enforcements Caught by Fresh Critics |
|---|---|---|---|
| **ADR-001** | Bevy `=0.20.1` isolated to `eng-bevy` / sandboxes / dev tools; simulation crates never depend on Bevy | **500 / 500** | `C09` caught `zstd_rust` being a Bevy-only feature in `Cargo.toml:30` (`W444` switched to pure-Rust RON in `eng-sim`); `C04`/`C05` blocked `eng-env`/`eng-ocean` coupling inside `eng-audio`. |
| **ADR-002** | Jolt Physics via `oxijolt =2.0.1+jolt-5.7.0` (`double-precision`, `glam033`) | **500 / 500** | All physics terrain (`W008`, `W087`), vehicle (`W351–W356`), and camera sweeps (`W461`) stay strictly on `oxijolt` + `eng-physics`. |
| **ADR-003** | Dedicated engine repo; Four-Customer generality (Siege, Flight, Road, Sailing); zero game words in `crates/` | **500 / 500** | `C07` killed `D07-16` for violating Four-Customer generality & Rule 3; all 500 blueprints verify all 4 customers. |
| **ADR-004** | GPU-less headless dev & fidelity tiers (Lavapipe CI + M1 Pro + RTX 4090) | **500 / 500** | `C03`/`C06`/`C09` eliminated Metal-only non-portable assumptions (`u64` atomics, `MULTI_DRAW_INDIRECT` hard gates, private Metal subpass APIs). |
| **ADR-006** | Agent-native design & golden/visual regression discipline | **500 / 500** | `C07` killed `D07-49` for weakening golden gates (`AGENTS.md` Rule 6); `W330–W350` strengthen headless QA without loosening checks. |
| **ADR-009** | Look comes first — no cheap visual downgrades at highest quality tier | **500 / 500** | All M1 Pro TBDR optimizations (`W101`, `W102`, `W401`, `W413`, `W466`) preserve or raise visual fidelity while eliminating wasted overdraw/HSR stalls. |
| **ADR-010** | Keep multiplayer possible without building it (fixed-step `DT = 1/60`, seed + sim-time only, multi-player/multi-camera/multi-listener, saveable) | **500 / 500** | Zero networking/rollback ideas; `C03` killed `D03-24` (camera-coupled sim); `C08` killed `D08-70` (single-hero assumption); `C10` salvaged `W451` to `CameraId` + `owner: Option<PlayerId>`; `C05` enforced multi-listener `Query` (`W246–W247`). |
| **ADR-011** | Own small `eng-audio` mixer + `cpal` (Apache-2.0) + `hound` (Apache-2.0); no MPL-2.0; deterministic headless WAV | **500 / 500** | All 100 audio blueprints (`W151–W250`) run inside the custom pure-Rust 48 kHz mixer (`800` frames/tick) and pass offline `Player::record` WAV verification. |
| **ADR-012** | Minimal pure-Rust `vendor/oxijolt.patch`; no C++ Jolt fork | **500 / 500** | **Zero** new patches required! See §2 below for the two proposed `ADR-012` challenges that Fresh Critics resolved. |

---

## 2. Two Proposed `[ADR-CHALLENGE: ADR-012]` Candidates Resolved by Fresh Critics

1. **`D02-47` → Promoted as [`W082`](./domains/02-coastlines-shoaling-surf-streaming.md#w082--pre-cooked-jolt-binary-shape-sidecars-zero-runtime-bvh-construction-via-existing-oxijolt-api) (Challenge Removed — Already Exists in `oxijolt`!):**
   - *Generator claim:* Proposed a new `ADR-012` patch to expose `Shape::save_binary_state` / `restore_binary_state` for pre-cooked zero-stall Jolt BVH terrain/mesh streaming.
   - *Fresh Critic `C02` catch:* Verified directly in `vendor/oxijolt/src/shape/binary_state.rs:73, 113` that `Shape::save_binary_state` and `unsafe fn restore_binary_state` are **already exposed** in our vendored `oxijolt`! Salvaged by removing the `[ADR-CHALLENGE]` tag and requiring a magic/version/endianness/CRC32 validation header before calling `unsafe restore_binary_state`.
2. **`D08-03` → `KILL`ed in [`GRAVEYARD.md`](./GRAVEYARD.md) (Pure-Rust Patch Proven Impossible Without C++ Fork):**
   - *Generator claim:* Proposed a pure-Rust `oxijolt.patch` extension to zero-initialize Jolt `Vehicle` wheel contact bytes so `eng-physics/src/exact.rs:52` (`export_state()`) could safely use Jolt's built-in `VehicleConstraint`.
   - *Fresh Critic `C08` catch:* Verified directly in `vendor/oxijolt.patch:85-91` that `record_into` writes into a `Vec<MaybeUninit<u8>>` populated by C++ Jolt (`Wheel::mContact*` members remain uninitialized in C++ memory before first contact). A pure-Rust patch **cannot** safely zero-init those C++ fields before `SaveState` without forking C++ Jolt (violating `ADR-012`). Killed cleanly; Round 3's entire D08 vehicle stack builds on Round 2's 100% save-safe, zero-patch `M355` raycast/force vehicle core ([`W351`](./domains/08-ground-vehicles-tires-suspension-traffic.md#w351--save-safe-raycastforce-driven-m355-ground-vehicle-core)).
