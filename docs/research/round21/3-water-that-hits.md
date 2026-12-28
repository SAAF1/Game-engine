# When the Water Hits: People, Ship, and Loose Gear

## Game-Ready Thresholds (`ρ=1025 kg/m³`, 25 m / 225 t Brig)

|Subject|State / Load|Trigger Threshold|Result|
|:---|:---|:---|:---|
|**Sailor (standing)**|Wet oak `μ≈0.4`, heel `≤15°`|`h·v≥0.45–0.6 m²/s` stagger; `≥0.7–0.9` or `v≥2.5 m/s` fall; `h≥1.0 m` float `[read]`/`[guess]`|Braces low; topples or slides off feet|
|**Sailor (holding)**|Shroud/rail/breeching|Drag `>700–1100 N` (`h·v≥1.2–1.8 m²/s`) `[guess]`|`+400–800 N` grip holds until torn free|
|**Sailor (fallen)**|Supine `75–85 kg`, `ρ≈1.0`|Lifts `h≥0.25–0.35 m`; washed `h·v≥0.3–0.4 m²/s` `[read]`/`[guess]`|Rolls leeward; up in `1.5–3 s` (`h<0.15 m, v<1.5 m/s`)|
|**Brig (5 t)**|`~2% Δ`, `~4 cm` mean|Sinkage `~4 cm`; `ΔGM≈−0.10 m` `[read]`|`~3°` lee heel; roll `×1.06`; clears fast|
|**Brig (15 t)**|`~7% Δ`, `~12 cm` mean|Sinkage `~11 cm`; `ΔGM≈−0.57 m` `[read]`|`~9–10°` lee heel; roll `×1.5` (heavy); scuppers roar|
|**Brig (35 t)**|`~16% Δ`, `~28 cm` mean|Sinkage `~25 cm`; `GM_eff≤0` `[read]`|`≥18–25°` loll; lee rail/ports buried; capsize risk|
|**Empty barrel**|`35–45 kg`, `Ø0.58×0.86 m`|Slides `h≥0.15 m, v≥0.6 m/s`; floats `h≥0.17 m` `[read]`|Lifts and tumbles in any green water|
|**Full barrel**|`180–225 kg` (`200 L`)|Slides `h≥0.25–0.35 m, v≥2.0–2.6 m/s`; floats `h≥0.78–0.85 m` `[read]`|Grounded in shallow wash; rolls on heel|
|**Wooden crate**|`30–60 kg`, `0.8×0.5×0.5 m`|Sealed floats `h≥0.08–0.15 m`; slatted slides `h≥0.25 m, v≥1.0–1.4 m/s` `[guess]`|Buoyant box skims; shot box holds past `20°` heel|
|**Wet hemp coil**|`~25–30 kg`, SG `1.38`|**Never floats**; slides `h≥0.15 m, v≥1.2–2.0 m/s` `[read]`|Sinks waterlogged (`μ≈0.4–0.7`); shifts in heavy bore|

## 1. People in Running Deck Water

- **Failure modes:** **Toppling** (flow moment exceeds body-weight moment, Abt et al. 1989) and **sliding** (drag exceeds sole friction, Karvonen et al. 2000) `[read]`.
- **Adult limits:** Cox, Shand & Blacka (2010, ARR Project 10) set level-bed `D·V` regimes: low `<0.6 m²/s`, trained `0.6–0.8`, high `0.8–1.2`, extreme `>1.2 m²/s`; caps `h≤1.2 m`, `v≤3.0 m/s` `[read]`.
- **Wet, heeled oak:** Milanesi et al. (2015) show slope and lower friction (`μ≈0.46`; wet oak/leather `~0.4` `[read]`/`[guess]`) reduce critical velocity ~15–25% vs dry concrete `[guess]`.
- **Sailor behavior:** Drops into a wide low stance facing flow, or turns back/shoulder to a breaking wall `[remembered]`.
- **Handholds & recovery:** Grabbing shrouds, lifelines, fife rail, or gun breeching adds `~400–800 N` retention `[guess]`. Gets up in `1.5–3 s` once `h<0.15 m, v<1.5 m/s`, crawling to a handhold if heel `>25–30°` `[guess]`.

## 2. The Ship (25 m, 225 t Wooden Brig, 7.5 m Beam, 120 m² Deck, `GM₀≈1.0 m`)

- **Sinkage & GM loss (`USNA EN400`, `IMO 2008 IS Code`, `46 CFR 170/171` `[read]`):** `TPC≈1.38 t/cm` (`12–16 t` per `10 cm`). CG rise `ΔGM_KG=−w(z_d−z_G)/(Δ+w)` plus free-surface loss `ΔGM_FS=−ρ·I_fs/(Δ+w)` (`I_fs=L·b³/12`) lets a `5–7 m` slack pool slash `GM` far faster than weight alone `[read]`.
- **Heel & roll period:** Leeward pool tilts `tan φ≈w·y_pool/((Δ+w)·GM_eff)`; roll period stretches as `T_φ∝1/√GM_eff` `[read]`.
- **Danger & external look:** At `20–35 t` (`10–17% Δ`), free surface pushes `GM_eff` below the IMO `0.15 m` floor toward `≤0` `[read]`.
- **Observer silhouette:** Sluggish heavy rolls, pausing hung at the leeward extreme, lee rail/gunports buried past downflooding angle (`46 CFR §170.055` `[read]`), white scupper jets, and bow failing to lift cleanly to the next crest (`Buchner 2002` `[read]`/`[remembered]`).

## 3. Loose Deck Objects (Float vs. Slide)

- **Physics:** Slides when `½ρ·C_d·A_p·v² > μ(mg−ρg·V_sub)` `[remembered]`; floats when `ρ·V_sub=m` (`ρ=1025 kg/m³` `[read]`).
- **Barrels & crates:** Empty `200 L` oak casks (`~45 kg`, `Ø0.53–0.65×0.86 m`) float shallow; full casks (`~225 kg`) stay grounded or sink if dense brine `[read]`. Sealed crates float, slatted ones flood/slide, and heavy shot boxes resist low surges `[guess]`.
- **Rope & fallen man:** Wet manila/hemp rope (`SG 1.38`, absorbs `~100%` weight, `μ=0.4–0.7`) never floats `[read]`. A fallen sailor (`0.98–1.01 g/cm³` in `1.025 g/cm³` seawater `[read]`) lifts at `0.25–0.35 m` and washes away at `h·v≥0.3–0.4 m²/s` `[guess]`.

## Sources `[read]`

- **People:** Cox, Shand & Blacka 2010 ([ARR Ch. 7](https://www.arr-software.org/arr-web/content/bk06ch07.xhtml), [Stage 1 PDF](https://arr.ga.gov.au/__data/assets/pdf_file/0005/40487/ARR_Project_10_Stage1_report_Final.pdf)); Abt 1989 & Karvonen 2000 ([SciELO](https://www.scielo.br/j/rbrh/a/5PsTTyg3PbQkH4vSyfDbDnR/?lang=en)); Milanesi 2015 ([PMC7825550](https://pmc.ncbi.nlm.nih.gov/articles/PMC7825550/)).
- **Ship:** USNA EN400 ([Ch. 4 PDF](https://www.usna.edu/NAOE/_files/documents/Courses/EN400/02.04%20Chapter%204.pdf)); IMO IS Code ([MSC.267(85)](https://wwwcdn.imo.org/localresources/en/KnowledgeCentre/IndexofIMOResolutions/MSCResolutions/MSC.267(85).pdf)); [46 CFR Part 170](https://www.ecfr.gov/current/title-46/chapter-I/subchapter-S/part-170); Buchner 2002 ([ResearchGate](https://www.researchgate.net/publication/27340519_Green_water_on_ship-type_offshore_structures)).
- **Gear & buoyancy:** Oak cask ([Red Head](https://redheadoakbarrels.com/how-heavy-is-a-whiskey-barrel/)); Hemp/manila ([Classic Boat Supplies](https://www.classicboatsupplies.com/rope/twisted-ropes/manila-rope-per-coil/), [Engineers Edge](https://www.engineersedge.com/coeffients_of_friction.htm)); Human & seawater density ([PubMed 617991](https://pubmed.ncbi.nlm.nih.gov/617991/), [Hypertextbook](https://hypertextbook.com/facts/2002/EdwardLaValley.shtml)).
