# eng-fire

Standalone, Bevy-free, bit-exact deterministic fire propagation and buoyant smoke/battle-smog plume solver. Built for both land (campfires, timber buildings, dry brush, chimneys) and sea (burning ship decks, tarred sails, lamp-oil fires, black-powder cannon broadsides), tightly coupled to `eng-env` wind and rain.

## Units & Axes

- Strict SI units throughout: metres (`m`), kilograms (`kg`), seconds (`s`), Kelvin (`K`), Watts (`W`), Joules (`J`), kilowatts (`kW`).
- Right-handed Y-up (`+Y` up, `-Z` north), `f64` / `eng_core::DVec3`.
- Cross-platform bit-exact determinism via `libm` transcendentals and `BTreeMap` / deterministic `Vec` ordering (no OS trig/exp calls, no `HashMap`).

## Public API

| Need | Use |
|---|---|
| Validated SI fuel material & RON round-trip | `FuelProfile` (`dry_oak_deck`, `pine_timber`, `tarred_canvas_sail`, `dry_grass_brush`, `lamp_oil`, `black_powder_charge`, `non_combustible_stone`, `from_ron`, `to_ron`, `validate`) |
| General 3D combustion graph (decks, buildings, grids) | `CombustionWorld` (`new`, `grid`, `add_node`, `link_nodes`, `ignite`, `add_heat`, `apply_water`, `step`, `step_with_smoke`, `metrics`) |
| Exact textbook radiative & flame correlations | `stefan_boltzmann_flux_w`, `heskestad_flame_height_m`, `CombustionWorld::link_radiative_flux_w` |
| Buoyant plumes & high-impulse muzzle-blast smog | `SmokeSim` (`new`, `spawn_puff`, `spawn_muzzle_blast`, `add_emitter`, `step`, `puffs`, `metrics`), `SmokeSourceKind` (`MuzzleBlast`, ...) |
| Volumetric smog density & visibility queries | `SmokeSim::sample_extinction`, `SmokeSim::sample_fog`, `SmokeSim::ray_transmittance`, `SmokeSim::ray_transmittance_exact` |

## Demo & Benchmark

```bash
cargo run --release -p eng-fire --example demo
```

Simulates a wind-driven 3D oak deck + overhead tarred sail fire extinguished by a 65 mm/h `eng-env` squall, a 10-cannon black-powder broadside smog bank drifting in crosswind, and a 200-node + 500-puff `--release` 60 Hz step benchmark.

## Textbook Checks (16 tests passing)

| Verification | Published Reference / Formula | Measured Result |
|---|---|---|
| Stefan-Boltzmann radiative flux | $Q = \varepsilon \sigma A F (T_1^4 - T_2^4)$ (CODATA 2018) | Query error `< 1e-12`; integrated `step` energy transfer error `< 1e-4`; closed-system energy conserved to `< 1e-6 J` |
| Heskestad flame height | $L_f = 0.235\,\dot{Q}_{\text{kW}}^{2/5} - 1.02\,D$ (Heskestad 1984) | `Q = 1000 kW, D = 1.0 m` -> `2.7045 m` (0.20% vs `2.71 m`) |
| Latent heat boiling plateau | $L_v = 2.26\text{ MJ/kg}$ at $373.15\text{ K}$ | 1 kg wet oak pins at `373.15 K` for `45 s` under `50 kW` (`2.26 MJ / 50 kW = 45.2 s`) before resuming climb to ignition |
| Wind-driven fire spread | Rothermel-style downwind flame tilt under `12 m/s` `eng-env` wind | Downwind oak ignites strictly faster and chars more than upwind; stone firebreak never ignites (`0.0 kW`, `0.0` char) |
| Rain & bucket extinguishment | Rasbash critical water flux + $2.26\text{ MJ/kg}$ steam flashing | `65 mm/h` storm extinguishes exposed oak while sheltered lower deck keeps burning; 5 kg bucket flashes steam and quenches immediately |
| 3D multi-deck buoyancy | Vertical hot-gas plume convection along `+Y` | Overhead deck heats `> 100 K` hotter than lower deck in calm air |
| Buoyant plume & bent-over rise | Morton-Taylor-Turner (1956) $\alpha_e = 0.12$; Briggs (1969) | Hot puff rises `> 8 m` above ambient puff with monotonic radius expansion; 400 kW chimney in `10 m/s` wind reaches `6.3 m` (Briggs `~6.8 m`) |
| Beer-Lambert & Koschmieder optical depth | $T = \exp(-\int \sigma_{\text{ext}}\,ds)$, $V = 3.912/\sigma_{\text{ext}}$ | Midpoint quadrature matches exact closed-form `erf` integral within `< 1e-3`; fresh broadside drops `T` to `0.00000` and clears as cloud drifts downwind |
| Bit-exact determinism | `to_bits()` equality across independent 120-step coupled runs | 100% identical bits on every node and every puff |

## Cost (Measured `--release`)

Measured on this Linux x86_64 host via `cargo run --release -p eng-fire --example demo` (300 steps at 60 Hz after 20-step warm-up):

| Workload | Mean | p50 | p99 | Frame Share (16.67 ms) |
|---|---:|---:|---:|---:|
| `CombustionWorld::step` (200 nodes, 370 links) | `280.3 us` | `273.9 us` | `338.0 us` | `1.68%` |
| `SmokeSim::step` (500 active puffs) | `691.3 us` | `684.4 us` | `785.3 us` | `4.15%` |
| Combined 200 nodes + 500 puffs | `971.6 us` | — | — | `5.83%` |
| `SmokeSim::ray_transmittance_exact` (500 puffs) | `20.07 us` | `20.13 us` | `44.99 us` | `0.12%` |

## Honest Limits

- **No Eulerian 3D smoke obstacle advection:** smoke puffs follow `eng-env` wind plus ground/sea floor clamping; they do not wrap around solid hull walls, doorways, or interior bulkheads without an external obstacle-flow field.
- **Lumped-node solid temperature:** each `FuelNode` carries one bulk temperature (not a 1D depth-resolved pyrolysis profile into thick beams), so thick oak planks should be parameterized with their thermally active surface mass (~3–5 kg/m²).
- **No ember/firebrand spotting transport:** fire spreads only across explicit `HeatLink`s (no long-range windborne airborne embers jumping gaps unless bridged by gameplay via `add_heat`).
- **No ship-local moving-frame transform inside `eng-fire`:** nodes store world-space `DVec3` positions; moving ships update node world positions (or run in ship-local frame with wind transformed by ship velocity/rotation).
- **Linear puff iteration on optical queries:** `sample_extinction` and `ray_transmittance_exact` scan active puffs in $O(N)$ (`~20 us` for 500 puffs); worlds with >2000 simultaneous puffs and hundreds of AI sightlines per frame should add a spatial grid or BVH.
