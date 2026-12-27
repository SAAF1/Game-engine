# Round 17 Job 2 — Open-Sea Breaking Waves: Diagnosis & Unified Design

**Core Design (TL;DR):** Replace the memoryless symmetric threshold in `water.wesl` with one wind-and-wave pipeline:
1. **Trigger:** Unclamped 2D Jacobian $\lambda_{\min}$ + local steepness + leeward front-face gate from `eng-ocean`, scaling smoothly from calm (`0%`) to storm (`25–45%`).
2. **Wake (`256 KB` toroidal + stateless far field):** Render-only `256²` `Rgba8Unorm` foam-age map (`0–140 m`, fixed `0.25 s` `sim_time` ticks + `10 s` cold pre-roll; `ADR-010`-safe) driving `f/foam-4ages-rgba.png` (`R→G→B→A`) + turquoise sub-plumes, cross-fading to stateless `(x, z, t)` past `120 m`.
3. **Crest shape:** Visual-only forward pitch, broadened aerated brow, Jacobian anti-fold clamp ($\lambda_{\min}\ge0.15$), and age-gated brow normals.
4. **Range-culled spray:** Replace upright procedural cards with wind-sheared `g/sheet-16-alpha.png` spindrift (`20–120 m`) and stacked `g/mist-16-alpha.png` veils (`50–150 m`); drop all sprites by `500 m`.

---

## 1. Diagnosis of Current Failure (`storm.jpg`, `foam.jpg`, `sea-storm.jpg`)

1. **Symmetric memoryless trigger → "woolly ridges":** `view_grid.wesl:473` (`-(stretch.x+stretch.z)`) and `chop.rs:65` (`-xx-zz`) output instantaneous symmetric divergence `[read]`. `water.wesl:2362-2370` sums them with a static streak tile (`ripples.rs:105,301-328`) and caps `breaking` at `0.72` `[read]`. Without leeward bias or wake decay, foam blinks symmetrically on every crest as repeating horizontal bars (`storm.jpg`, `sea-storm.jpg` `[seen]`).
2. **Single-age `foam()` cut → "torn paper":** `water.wesl:1596-1604` amplifies stretched `lace.png` (`mod.rs:789-793`) by `3.6*much*(1-much)*(wide.x-0.5)` and cuts with a tight `smoothstep`, stamping hard single-age paper islands (`foam.jpg` `[seen]`) instead of boiling crests eroding into webs (`04-storm-normal.jpg` `[seen]`).
3. **Unattenuated normals + no sub-plume → "fleece mats":** `water.wesl:1604,2399` adds `2.0*near.zw*cover` across all foam ages, catching grazing light like wool (`foam.jpg` `[seen]`), while `water.wesl:2411` keys turquoise scatter only to instantaneous `0.5*bubbles` `[read]`.
4. **Upright tufts & symmetric crests:** `water.wesl:2714-2766` spawns upright (`0.75×1.3`) noise cards from long waves alone (vertical spikes in `storm.jpg`/`foam.jpg` `[seen]`), while `water.wesl:389-400` and `spectrum.rs:25` (`SAFE_SQUEEZE=1/49`) keep crests symmetric `[read]`.

---

## 2. Unified Breaking Lifecycle (Breeze → Storm, Wind & Waves Only)

### Where & When a Crest Breaks
`eng-ocean` caps physical squeeze variance `≤1/49` so buoyancy never folds (`spectrum.rs:25,68-75`, `chop.rs:84-89` `[read]`). For visual breaking, evaluate an **unclamped** horizontal Jacobian across felt (`≥10 m`) + chop (`2.2–10 m`) bands and take its **minimum eigenvalue** $\lambda_{\min}=\frac{1}{2}(J_{xx}+J_{zz})-\frac{1}{2}\sqrt{(J_{xx}-J_{zz})^2+4J_{xz}^2}$ (Dupuy & Bruneton 2012, https://inria.hal.science/hal-00967078v1 `[read]`). Combine compression with steepness (Stokes limit $ka=0.443$, https://web.njit.edu/~wychoi/pub/PCT_ARFM_13.pdf `[read]`) and a **leeward front-face gate** (breakers pitch forward; https://pubs.aip.org/aip/pof/article/34/8/087126/2847968/Geometry-of-deep-and-intermediate-water-breaking `[read]`):

$$B_{\text{raw}}(\mathbf{x},t)=\big[(1-\lambda_{\min,\text{raw}})+0.45\|\nabla\eta\|\big]\cdot\text{smoothstep}(-0.15,0.35,-\nabla\eta\cdot\hat{\mathbf{w}})$$

Active breaking is $b=\text{smoothstep}(B_{\text{crit}},B_{\text{crit}}+0.35,B_{\text{raw}})$, with $B_{\text{crit}}(U_{10})=B_0-0.18\,\text{clamp}((U_{10}-3.5)/20,0,1)$ above the `~3 m/s` onset (https://journals.ametsoc.org/downloadpdf/view/journals/atot/42/7/JTECH-D-24-0057.1.pdf `[read]`), calibrated once to $W(U_{10})=3.84\times10^{-6}U_{10}^{3.41}$ (`ripples.rs:340-342` `[read]`). JONSWAP (`spectrum.rs:80-88` `[read]`) naturally raises slope variance and group peaks with $U_{10}$ (Banner et al. 2000, https://journals.ametsoc.org/view/journals/phoc/30/12/1520-0485_2000_030_3145_bpfdwo_2.0.co_2.xml `[read]`), yielding `0%` calm, `1–3%` breeze, `10–25%` strong, and `25–45%` storm foam (`INDEX.md:35-38` `[seen]`).

### Duration, Spill, `foam-4ages`, & Langmuir Windrows
Breakers split into **Stage A** active crest boil (`~0.25 T_p`, `0.5–2.5 s`) spilling down the front face, and **Stage B** trailing wake + bubble plume left behind as crests outrun parcels ($c_p\gg u_d$), decaying over $\tau_B\approx4\text{–}12\text{ s}$ (Callaghan et al. 2013, https://journals.ametsoc.org/view/journals/phoc/43/6/jpo-d-12-0148.1.xml `[read]`; https://www.mdpi.com/2072-4292/13/20/4051 `[read]`). Wind drift is $\mathbf{u}_d\approx0.03\,U_{10}\,\hat{\mathbf{w}}$ (`1–6%`, https://www.winslamm.net/assets/files/classes/EffectsAndFatesOfHazardousChemicals/Oil%20Spill%20Trajectory%20Handbook%20trajanalysis.pdf `[read]`), while Langmuir rolls sweep Stage-B foam into windrows `5–30 m` apart (Thorpe 2004, https://ftp.soest.hawaii.edu/kelvin/OCN665_old/papers/thorpe_arfm_2004.pdf `[read]`).

- **`f/foam-4ages-rgba.png` (`R≥G≥B≥A`):** Scrub age $\alpha\in[0,1]$ across nested Plateau cells (`INDEX.md:53,140`, `proof-foam-3x3.jpg` `[seen]`): `R` (Stage-A boil, cover `≤0.95`, overcast luma `215–237`, `INDEX.md:10` `[seen]`) → `G` (lacy net) → `B` (thin web) → `A` (shreds; dual-rotated UVs hide `A` repeat, `INDEX.md:53` `[read]`).
- **Normal & plume split:** Apply foam micro-normals *only* on Stage-A (`R`), fading to `0` by `B` `[guess]`. Drive a slower turquoise sub-plume ($\tau_{\text{plume}}\approx1.3\,\tau_B$ `[read]` Callaghan et al. 2013) visible inside lace holes (`04-storm-normal.jpg` `[seen]`).

### Pure `(x, z, t)` vs Toroidal `256²` Foam-Age Map — Verdict: **YES (Hybrid)**
- **Why pure `(x, z, t)` multi-lag fails close up:** A `3 m` storm breaker advances at $c_p\approx8\text{–}12\text{ m/s}$ (`16–24 m` in `2 s`), so `3–4` lagged samples (`t-Δt_k`) stamp **stroboscopic beads** `15–25 m` apart instead of continuous ribbons and cannot advect Langmuir convergence `[guess]`; single-heading spatial phase-shift fails on dispersive cross-seas `[remembered]`.
- **Hybrid (`256 KB` toroidal + stateless far field):** Keep a render-only `256²` `Rgba8Unorm` (`256 KB`, `256×256 m`, `1 m/texel`) toroidal map storing `(stageA, stageB, age, sub_plume)`, stepped every fixed `δt=0.25 s` of `sim_time` (advected by $\mathbf{u}_d$, analytic Langmuir convergence $-\sin(2\pi x_\perp/L_c)$, and downhill spill). Cold start/scrub/teleport runs `40` deterministic pre-roll ticks (`t-10 s→t`) in one burst. Cross-fade (`100–140 m`) to stateless `(x, z, t)` (`b` + upwind smear + drifting Langmuir `streaks`).
- **`ADR-010` compliance:** Strictly visual (zero buoyancy feedback), deterministic function of `(seed, sim_time)` via pre-roll, instant reproducible cold shots (`docs/decisions/ADR-010-keep-multiplayer-possible.md:18-20` `[read]`), `1` texel fetch/pixel `[guess]`.

---

## 3. Perceptual Cues From a 5 m Deck (Keep vs Drop)

| Range (`5 m` deck, angle, px) | Cues That Sell Breaking (`04-storm-normal.jpg`, `03-strong-normal.jpg` `[seen]`) | Invisible — **MUST Drop** |
|---|---|---|
| **20 m** (`14°`, `1.7 cm/px`) | 1. **Pitched crest + tumbling brow**, teal translucent lip under `R` boil.<br>2. **Nested `R→G→B→A` wake** (`f/foam-4ages-rgba.png`) over turquoise sub-plume & dark troughs (`p01=34–45`, `INDEX.md:38` `[seen]`).<br>3. **Wind-sheared spindrift** (`g/sheet-16-alpha.png`, `proof-sheet-strip.jpg` `[seen]`), sky/sun-tinted (`INDEX.md:54` `[read]`).<br>4. **Ripple damping in foam** (`1-0.85*cover`, https://pmc.ncbi.nlm.nih.gov/articles/PMC12137802/ `[read]`). | `<5 mm` drops; shore barrel mesh (`breaker.rs` `[read]`); thick mist hiding near lace. |
| **100 m** (`2.9°`, `8 cm×1.7 m`) | 1. **Asymmetric bright caps** (`luma 170–230` `[seen]`) vs dark troughs.<br>2. **Spindrift + hanging mist** (`g/sheet-16-alpha.png` + stacked `g/mist-16-alpha.png` `f0–f10`, `proof-mist-strip.jpg` `[seen]`).<br>3. **Trailing ribbons & Langmuir streaks** (`G/B` toroidal wakes).<br>4. **Forward-pitched silhouette**. | `<10 cm` lace holes; foam micro-normals (`near.zw`); upright cards (`water.wesl:2766` `[read]`); faint sub-plume. |
| **500 m** (`0.57°`, `42 cm×40 m`) | 1. **Variance-filtered whitecaps** (Dupuy & Bruneton 2012 `[read]`) on crest fronts.<br>2. **Broad Langmuir windrows** (`10–30 m` spacing `[read]`).<br>3. **Crest-vs-trough contrast** (`open` sky occlusion + `p99-p01` `[seen]`) into haze. | **ALL** spray/spindrift/mist cards; cellular lace; foam normals; vertex brow warp; toroidal map. |

---

## 4. Crest Geometry Deformation (Shape, Not Just Color)

Apply visual-only vertex + normal edits in `view_grid.wesl`/`water.wesl` (`<150 m`, `eng-ocean` stays fold-free) from intensity $b\in[0,1]$ and phase $p\in[0,1]$ (`0`=incipient, `0.4`=active brow, `1`=collapsed):

1. **Forward pitch:** Breakers lean forward (`β>1.1`, Physics of Fluids 2022 `[read]`). Shift upper crest along propagation $\hat{\mathbf{d}}$: $\Delta\mathbf{x}_{\text{pitch}}=c_p b(1-0.5p)\max(\eta,0)\hat{\mathbf{d}}$ (`c_p≈0.35–0.55` `[guess]`), steepening front face to `55–68°` while stretching back slope (`04-storm-normal.jpg` `[seen]`).
2. **Brow flattening & broadening:** For $p>0.2$, blunt Gerstner spikes via $\eta'=\eta-c_h bp\max(\eta-0.75H_c,0)$ (`c_h≈0.25–0.35` `[guess]`) and relaxed pinch (`sideways*=1-0.35*b*p`) `[guess]`.
3. **Jacobian anti-fold clamp:** Enforce $\lambda_{\min}(\mathbf{I}+\nabla\mathbf{D}_{\text{vis}})\ge0.15$ (matching `view_grid.wesl:535`'s `0.05` det floor `[read]`) via $s'=s/(1+\max(s-0.75,0))$ on $\Delta\mathbf{x}_{\text{pitch}}$ — zero self-intersection `[guess]`.
4. **Spilling brow normal & dissipation:** Recompute deformed base normal (dark-green translucent face below sunlit brow `[seen]`), add `0.3–1.0 m` lump bump (`lumps()`, `water.wesl:2343` `[read]`) + Stage-A `R` relief *only* on brow (`b*(1-p)`), damp ripples (`1-0.85*cover`), and relax into a `~10–15%` post-break sag as $p\to1$ `[guess]`.
