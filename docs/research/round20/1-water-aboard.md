# Water Aboard: Real-World Physics vs. Engine Code (Round 20)

**Target vessel:** ~25 m LOA, ~7.5 m beam, ~200–250 t wooden brig (~120 m² clear deck, ~1.5 m freeboard, ~1.1 m bulwark, ~0.65 m gunport sill above deck; cf. *HMS Speedy* 1782 at 23.8 m × 7.8 m, 207 t `[read]` [Astramodel](https://www.astramodel.cz/manualy/K/KR-25310_manual_en.pdf), and `brig` in `scenarios/m1.scenario.ron:10` `[read]`).

## 1. Plain Verdict for `@saaf1`: What's Right vs. What's Wrong

- **Right:** Local-inertial routing (`pools.rs:5,210-277`), ~15–20 s strong-wind clearing (`water/README.md:60`), dry below-deck spaces (`aboard.wesl:79,86`), wet brown planks mirroring sails (`12-deck-after.jpg` `[seen]`), and submerged scuppers hiding external streams (`spouts.rs:105-107`) `[read]`.
- **Wrong (most visible first):**
  1. **Zero 3D thickness:** `WetFilm` draws directly on deck triangles (`depth_bias = 1.0`, `aboard.rs:335-348`), making 0.3–0.7 m of floodwater look like flat foam painted onto planks (`12-deck-after.jpg` `[seen]`).
  2. **Gunports are invisible to water:** Bulwarks act as solid walls (`blows.rs:113-116`, `drops.wesl:345-356`), while "gunport loss" (`LOSES = 0.09`, `pools.rs:39-41,270`) drains every interior square uniformly instead of pulsing through open ports.
  3. **Hatches never overtop:** `Basin::new` makes obstacles binary infinite walls (`STANDS = 0.2 m`, `pools.rs:54,217,381-383`) — coamings `< 20 cm` don't deflect slosh, while `> 20 cm` block even a 0.7 m storm bore from spilling down the stairs (`4-deck-after.jpg`, `12-deck-after.jpg` `[seen]`).
  4. **Sluggish bores & linear drain:** Pours spawn 1.2 m *inboard* (`aboard.rs:553`), speed-capped at `4.0 m/s` (`pools.rs:230,282`) with heavy drag (`DRAG = 1.3`, `pools.rs:34`), and scuppers drain linearly even when submerged (`pools.rs:269-270`).

## 2. Real-World Numbers: ~25 m Wooden Brig

| Metric | Strong Wind (Bft 6–7, 4 m) | Storm (Bft 9–10, 8 m) | Source / Scaling |
| :--- | :--- | :--- | :--- |
| **Freeboard exceedance** ($h_{\text{ex}}$) | 0.3–0.6 m (4–7 m rail, 1–2 s) | 0.8–1.6 m (8–14 m rail, 2–4 s) | `[guess]` 1.5 m freeboard + pitch/roll; 1–4 s duration (`[read]` [Fekken 1999](https://pure.rug.nl/ws/files/3176185/1999ProcNSHFekken.pdf), [Greco et al. 2002](https://asmedigitalcollection.asme.org/offshoremechanics/article/124/2/97/446733/Green-Water-Loading-on-a-FPSO)) |
| **Shipped / wave** | **2–6 m³** (2–6 t) | **12–35 m³** (12–36 t; 6–18% mass) | `[read]` Ritter flux $q \approx \frac{8}{27}\sqrt{g}h_{\text{ex}}^{3/2}$ ([Buchner 2002](https://www.researchgate.net/publication/27340519_Green_water_on_ship-type_offshore_structures), [Ryu et al. 2007](https://www.researchgate.net/publication/281959073_Green_water_velocity_due_to_breaking_wave_impingement_on_a_tension_leg_platform)) |
| **Depth** (rail / mid / lee bulwark) | 0.15–0.35 / 0.05–0.15 / **0.20–0.45 m** | 0.40–0.85 / 0.20–0.45 / **0.60–1.10 m** | `[read]` $h_d \approx 0.4\text{–}0.7\,h_{\text{ex}}$ ([Buchner 2002](https://www.scribd.com/document/699485217/7968), [MDPI 2021](https://www.mdpi.com/2073-4441/13/9/1148)) |
| **Bore speed** | **2.5–4.0 m/s** (~2–3 s across) | **4.5–6.8 m/s** (~1.1–1.7 s across) | `[read]` $(1.4\text{–}1.7)\sqrt{g h_{\text{ex}}}$ ([arXiv:1308.0115](https://arxiv.org/html/1308.0115v1), [Chuang et al. 2015](http://publications.isope.org/proceedings/ISOPE/ISOPE%202015/papers/15TPC-0309Chuang.pdf)) + crest speed ([Cox & Ortega 2002](https://www.researchgate.net/publication/237828786_Technical_Note_Laboratory_observations_of_green_water_overtopping_a_fixed_deck)) |
| **Clearance time** | **10–20 s** (scuppers + washports) | **25–45 s** (3–6 s lee rail/ports, 20–35 s scuppers) | `[read]` Torricelli $Q = C_d A \sqrt{2gh}$ ($C_d \approx 0.62$); brig $A \approx 0.15\text{–}0.40\text{ m}^2$/side `[remembered]` vs. ICLL Reg. 24 $0.07l \approx 1.2\text{ m}^2$/side ([imorules](https://www.imorules.com/GUID-A2BD73B3-A0C8-439D-BC55-62F31134F868.html), [MSIS41](https://assets.publishing.service.gov.uk/media/644633e96dda69000d11e2e6/MSIS41_International_Load_Line_R05.23.pdf)) |

**Deck acceleration vs. static heel:** Water feels $\mathbf{g}_{\text{eff}} = \mathbf{g} - \mathbf{a}_{\text{deck}} - \boldsymbol{\alpha}\times\mathbf{r} - \boldsymbol{\omega}\times(\boldsymbol{\omega}\times\mathbf{r})$. Static heel ($\phi = 10\text{–}20^\circ$) gives $g\sin\phi = \mathbf{0.17\text{–}0.34\,g}$, which hull motion matches or exceeds:
- **Pitch slope ($\pm 6\text{–}12^\circ$):** **0.10–0.21 g** fore/aft.
- **Bow-slam stopping (surge deceleration):** Losing 1.5–2.5 m/s over 0.5–0.8 s in a head sea throws water forward at **0.20–0.45 g** — equal to a 12–25° bow-down plunge (`[guess]`).
- **Vertical bow slam ($\alpha_{\text{pitch}}\times r_{\text{bow}}$):** At $r = 11\text{ m}$, $\pm 10^\circ$ pitch ($T_e = 5\text{ s}$) gives **0.31 g** harmonic vertical, spiking to **0.5–0.8 g** on bow-flare slams (`[read]` [Extrica 2016](https://www.extrica.com/article/16896); planing craft exceed 2 g `[read]` [Hrcak 2020](https://hrcak.srce.hr/file/370627)), detaching then flattening water.
- **Roll inertia ($\alpha_{\text{roll}}\times z_d$):** At $z_d = 2.5\text{ m}$, $\pm 20^\circ$ roll ($T_\phi = 6\text{ s}$) adds **0.10 g** lateral snap against heel (30–55% of static heel), causing lag and whip on roll reversals.

## 3. Gun Ports & Hatches: Real Look vs. Our Engine

- **Open gunports (sill ~0.55–0.75 m above deck, ~1.9–2.3 m above LWL `[remembered]`, `7-scupper-after.jpg` `[seen]`):** Water enters whenever exterior crest/run-up or lee roll exceeds the sill — well before topping the ~1.1 m rail — and exits when leeward depth exceeds ~0.6 m. **Look:** *never* a smooth waterfall; short violent **pulsating horizontal jets** (0.5–1.5 s) and tearing frothy tongues synced to crests and roll around gun carriages; outflow surges in broken gushes and cuts off on recovery.
- **Raised hatch coamings (15–35 cm historic `[remembered]`, ~15–25 cm in `12-deck-after.jpg` `[seen]`; ICLL Reg. 15: 450–600 mm `[read]` [imorules](https://www.imorules.com/GUID-743D1D47-A5A9-4176-89A0-DFB3A943A43F.html)):** Shallow slosh deflects around the coaming (`[read]` [JFM 2025](https://www.cambridge.org/core/journals/journal-of-fluid-mechanics/article/green-water-loads-on-prismatic-obstacles/DF5D3EB421E38AEF11D70DFD967BEC12)). Spill requires bore depth + windward run-up > coaming height (common in 8 m storms, rare in 4 m wind). **Look:** intermittent jagged **lip-spills and broken curtains** over the low/windward lip — not a uniform sheet.
- **Verdict:** Keeping the open hatch dry in 4 m wind is *mostly right*; having **zero gunport inflow/outflow** and **zero storm hatch overtopping** is wrong.

## 4. Code Audit: Most Visible Gaps We Still Missed

*(Another thread already joins air-water to deck-water and adds deck-motion push to `pools.rs:144-155,188` — excluded below.)*

1. **Flat 2D film hides bore height & bulwark pile-up** (`aboard.rs:335-348`, `aboard_film.wesl:63-71` `[read]`): `WetFilm` reuses `surface/vertex.wesl` (`depth_bias = 1.0`), never lifting `pools.depth` (up to `0.7 m`, `pools.rs:44`) off planks (`12-deck-after.jpg` `[seen]`).
   - *Fix:* Displace a `16×64` (or `32×96`) deck-water mesh vertically by `Basin.floor + pools.depth` (masked to `Basin.open`, feathered `< 0.01 m`); keep `aboard_film.wesl` for damp wood.
2. **Gunports missing from inflow, spray clamp, and outflow** (`blows.rs:113-116,128-129`, `drops.wesl:345-356`, `pools.rs:39-41,270` `[read]`): `rail()` reads only mask `max(v.y)`, `drops.wesl:350` blocks spray below `s.rail`, and `LOSES = 0.09` drains all interior cells uniformly.
   - *Fix:* Store open-port `(z_min, z_max, sill_y, side)` spans on `Basin`/`Piece`; fire inward port jets in `blows.rs` when `above > sill_y`, skip `drops.wesl:350` inside port windows, and restrict `LOSES` to port cells when `depth > sill_y` (spawning pulsing `Spout` surges).
3. **Binary obstacles block hatch coaming overflow** (`aboard.rs:215-219`, `pools.rs:54,217-220,381-383`, `aboard.wesl:79,86` `[read]`): Cells above `STANDS = 0.2 m` (or the `floor + 0.3 m` wall slice) become infinite `open = false` walls; coamings `< 0.2 m` never deflect.
   - *Fix:* Keep real crest height in `Basin.floor` with `open = true` for `0.15–0.6 m` coamings so `pools.rs:224` deflects below crest and spills above it; tag open-hatch interior cells as drains emitting lip-spill `Toss` strands.
4. **Linear scupper drain & no back-pressure** (`pools.rs:38-41,269-270`, `aboard.rs:710`, `drops.wesl:330` `[read]`): `pools.rs:270` drains `depth * TAKES * step` even when submerged, `aboard.rs:710` saturates scupper jets at `0.05 m`, and `drops.wesl:330` caps exit speed at `0.4–1.5 m/s`.
   - *Fix:* Use Torricelli outflow $\Delta h = C_d (A_{\text{scup}}/A_{\text{cell}})\sqrt{2g\max(h - h_{\text{ext}}, 0)}\,\Delta t$ in `pools.rs:270`, scale `stands` over `0..0.45 m`, and set `drops.wesl:330` speed to $\sqrt{2gh}$.
5. **Overdamped, speed-capped bores spawned 1.2 m inboard** (`aboard.rs:552-563`, `pools.rs:24,34,199-206,230,282` `[read]`): Pours spawn `1.2 m` inside the rail at hardcoded `2.5 m/s`, speed-clamped at `4.0 m/s` (`:230,:282`) with heavy `DRAG = 1.3` (`:34`).
   - *Fix:* Spawn `0.3 m` inboard at $1.6\sqrt{g\,\text{over}} + v_{\text{wave,in}}$, raise speed cap to `6.5 m/s` (`STEP = 1/30 s` for CFL), and switch drag to depth-scaled $c_f |u|/h$.
6. **Starved overtopping & missing impact foam** (`blows.rs:195-208`, `pools.rs:48-50,271-273` `[read]`): `blows.rs:195` omits +20–50% bow run-up (`[read]` [Cox & Ortega 2002](https://www.researchgate.net/publication/237828786_Technical_Note_Laboratory_observations_of_green_water_overtopping_a_fixed_deck)) and zeroes `stands`/`force` at `above >= rail` (`:201`), starving green water (`TASK-night-water.md:192` `[read]`). On deck, `CLEARS = 1.1 s` erases foam too fast with zero aeration on bulwark slams (`pools.rs:217-218`).
   - *Fix:* Add bow run-up (`1.25×` flare / `+0.25 rises/g`) to `above`, blend `slap`→`pour` over `over ∈ [0, 0.25 m]`, inject foam on wall flux stops, and stretch residual foam decay to `3–4 s`.
