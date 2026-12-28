# Night at Sea: Brightness, Color & Playable Cheats (Round 21)

**Pictures (`docs/research/pictures/m/`):** 11 relit night photographs locked to `12-deck-after.jpg` (`m/01, 03, 05, 07, 09`) and `15-ship-after.jpg` (`m/02, 04, 06, 08, 10`), plus a 2.5 m deck lantern close-up (`m/11`). Values below are `[seen]` Rec.709 sRGB luma `Y` (`0–255`), linear stops (`EV = log2(Y_lin_a / Y_lin_b)`), and HSV `(H°, S%)` on matched crops.

## 1. Playable Night Verdict: Good vs. False Cheats

Moonless sea (`0.0001–0.002 lx` `[remembered]`) is unplayably black, so games must cheat. Night looks **terrible** when you lift diffuse ambient light or tint daylight cyan; it stays **photographic and playable** via exposure, horizon silhouettes, speculars, and tight warm pools:

| Cheat | Verdict | Concrete Rule |
| :--- | :--- | :--- |
| **Faint horizon sky-band** | **MUST DO** | Hold a dim glow above the horizon (`Y 18–35`, `m/08, 10` `[seen]`) even in moonless storms so waves, masts, and ships read as silhouettes. |
| **Dark-adapted exposure + Purkinje desaturation** | **MUST DO** | Expose moonless/storm scenes `+3 to +5 EV` over camera reality, keeping midtones (`Y > 35`) **desaturated silver-slate (`S ≤ 12–18%`, `H 205–218°`)**, never cyan. |
| **Wet speculars & rim glints** | **MUST DO** | Let wet oak (`p95 110–196`), wave facets (`Y 115–238`), and sail rims carry shape while diffuse shadows crush (`p01 ≤ 3`, `p10 6–14` `[seen]`). |
| **`2000–2400 K` lantern pools + spray scatter** | **MUST DO** | Use steep $1/r^2$ falloff (`0–3 m` crisp, black past `6 m`); let spray/rain (`m/07, 09`) and hull-side shimmer (`m/08, 10`) carry spatial cues. |
| **Lifted diffuse ambient fill** | **FALSE** | Raising shaded hull/deck/trough ambient (`p01 > 12`, `p10 > 25`) creates milky grey-blue soup and kills depth. |
| **Hollywood cyan/teal moonlight** | **FALSE** | Pushing midtone sky/sails/foam past `S > 25–30%` (`Y > 50`) screams day-for-night filter. Moonlight (`~4100 K` off grey regolith) reads cool-neutral grey `[remembered]`. |
| **Glowing unlit foam** | **FALSE** | Unlit whitecaps/bow foam above `Y > 100` in moonless dark look emissive (`m/08` bow foam averages `Y 41`; `m/10` `Y 33` `[seen]`). |
| **Giant flat-falloff lantern spheres** | **FALSE** | `15–30 m` radii or linear falloff turn a 15 lm oil wick into a deck floodlight and wash out topsails. |

## 2. Relative Brightness & Color Across All 5 Modes (`m/01..10`)

Measured mean Rec.709 `Y` (`[p95]`) `[seen]` with real-world illuminance `[remembered]`:

| Mode (`m/`) | Real Lux `[remembered]` | Sky (Top / Horiz) | Sea (Body / Glint) | Sail (Lit / Shade) | Planks (Wet / Shade or Lantern) | Color `(H°, S%)` |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **1. Full moon, high** (`01, 02`) | `0.15–0.27 lx` (`0 EV`) | `25–38` / `61–85` | `29–38` / `73–95` `[154]` | `75–86` / `41–75` (`+1.7 EV`) | `54` wet / `15–21` shade | Silver-slate (`205–215°`, `7–18%` lit); pale grey sail (`S 7–11%`) |
| **2. Full moon, low** (`03, 04`) | `0.03–0.08 lx` (`-2 EV`) | `16–28` / `38` | `20–22` / `115–150` `[238]` | `30–57` / `25–28` (`+2.1 EV`) | `48` glare / `10–19` shade | Neutral silver glitter (`S 1–14%`); dark silhouettes |
| **3. Half moon + cloud** (`05, 06`) | `0.01–0.03 lx` (`-4 EV`) | `36–58` / `53–56` | `26–30` / `36–45` `[109]` | `40–80` / `35–38` (`+2.1 EV`) | `36` wet / `9–14` shade | Muted slate-grey (`212–215°`, `8–17%` lit); soft cloud breaks |
| **4. No moon + 2 lanterns** (`07, 08`) | `0.001–0.002 lx` (`-7.5 EV`); `1–2 lx` @ 1 m | `8–15` / `16–30` | `10–12` / `23–25` `[84]` | `32–43`* / `26–27` (`+1.3 EV`) | `72–75` `[197]` lantern / `14` port | Pitch sky (`215–227°`) vs. `2200 K` amber (`24–28°`, `50–78%`) |
| **5. Night storm + 2 lanterns** (`09, 10`) | `0.0001–0.0003 lx` (`-10 EV`); `1–2 lx` @ 1 m | `17–18` / `13–33` | `11–16` / `22–23` `[75]` | `25–34`* / `20–22` (`+1.3 EV`) | `61–65` `[180]` lantern / `14` port | Charcoal overcast (`205–217°`) vs. amber mist (`25–28°`, `42–76%`) |

*\*Caveat (`m/08, 10`):* Relighting bright daytime sails leaves upper canvas at `Y 34–43` (`[seen]`) — a **playable dark-adapted ceiling** rather than zero-lux blackness (where unlit sails drop darker than the `Y 18–30` horizon). Shadows at `Y < 20` also show inflated HSV `S` from small integer RGB spreads like `(10, 14, 19)` while reading visually charcoal-black.

**Key cross-surface ratios (`[seen]`):**
- **Moonlit sail vs. sea body:** `+1.1 to +1.4 log2Y` (`+2.0 to +2.9 EV`); flax canvas (`~0.6` albedo) always outshines ocean diffuse (`~0.05` `[remembered]`).
- **Low-moon glitter vs. sea body (`m/03, 04`):** `+2.5 to +2.8 log2Y` (`+4.5 to +5.4 EV`; `p95 232–238` vs. `20–22`).
- **Lantern deck vs. port shade (`m/07, 09`):** `+2.1 to +2.4 log2Y` (`+4.1 to +4.5 EV`; `p95 176–197` vs. `14`); lantern-lit spray (`Y 87–88`, `p95 146–150`) outshines wet wood.
- **Half vs. full moon (`[remembered]`):** Quarter moon yields only **~8–12% of full-moon lux** (`-3.1 to -3.6 EV`, not 50%) due to the opposition surge; clouds (`m/05, 06`) flatten wet-plank sheen (`Y 36` vs. `54` in `m/01`).

## 3. Lantern Reach on Deck (`m/11-close-lantern-deck.jpg`)

A period oil/tallow ship lantern gives **~10–20 lm (~1–1.5 cd)** `[remembered]` — beating full moonlight inside `~2.5 m` before $1/r^2$ falloff and dark wet oak (`~0.1` albedo) kill it:

| Distance (`m/11`) | `Y` `[p95]` `[seen]` | vs. 1.5 m | Color `(H°, S%)` | Readable Detail `[seen]` |
| :--- | :--- | :--- | :--- | :--- |
| **Flame (`0 m`)** | `226` `[254]` | `+4.0 EV` | Warm ivory (`41°`, `23%`) | Hot wick + thin salt-mist halo inside glass. |
| **Bulwark (`0.5–0.7 m`)** | `87–103` `[179]` | `+1.8 to +2.1 EV` | Amber (`30°`, `66–68%`) | Grain fissures, red stain, iron bolts, belaying pins. |
| **Wet planks (`1–1.5 m`)** | `50–57` `[93]` | `0 EV` ref | Deep amber (`24–25°`, `61–64%`) | Caulk seams, coiled hemp, gun carriage, puddles. *(Brass base casts a dark cone right underneath.)* |
| **Mid-deck (`3 m`)** | `43` `[60]` | `-1.0 EV` | Neutral sheen (`239°`, `8%`) | Warm diffuse gone; sky sheen on wet planks shows shape. |
| **Far deck / rail (`5–6 m`)** | `15` / `8` `[34 / 12]` | `-3.1 to -4.4 EV` | Near-black (`206°`, `7%`) | Vanishes to black; past `6 m` only puddles or spray catch light. |

## 4. Readable vs. Lost in Black

- **Full moon high (`m/01, 02`):** *Readable:* Sails, rigging, deck layout, wave slopes, bow foam, ships `2–5 km` out `[guess]`. *Lost:* Under-bulwark shadow (`Y 15`), hatch pit, lower hull (`Y 12`).
- **Full moon low (`m/03, 04`):** *Readable:* Ship/rigging silhouettes, silver sail/spray rims, narrow blazing glitter corridor on sea and deck (`p95 232–238`). *Lost:* Camera-facing hull (`Y 9–20`), unlit deck (`Y 10`), water outside glitter path.
- **Half moon + cloud (`m/05, 06`):** *Readable:* Soft grey sails, cloud breaks, muted foam, patchy sea glints. *Lost:* Crisp shadows, guns/hatch (`Y 9–14`), unlit troughs.
- **No moon + 2 lanterns (`m/07, 08`):** *Readable:* Stars/horizon, `3–5 m` amber work pools, amber lower sail & spray (`Y 88`), distant ships only as horizon cutouts (`Y 16–30`) or lantern dots. *Lost:* Upper rigging, port rail/hatch (`Y 14`), dark hull (`Y 9`), unlit swells.
- **Night storm + 2 lanterns (`m/09, 10`):** *Readable:* `2–5 m` lantern pools, glowing orange rain/spray (`Y 87`), misty halos, hull-side foam; ship barely separates against storm mist (`Y 33`). *Lost:* Distant horizon/swells, bow/jib detail, unlit hazards beyond lantern reach.
