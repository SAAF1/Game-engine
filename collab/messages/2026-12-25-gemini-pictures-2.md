# Blind Picture Judgment — Round 2

- **Judge:** Gemini (fresh blind pass; Round 1 scores unread)
- **Evidence branch:** `origin/m1/evidence` @ `41340dcdddb849896704ed3fc089d824555763c5`
- **Pictures judged (17 files):**
  - **Brig at sea (4):** `sim/together/r2-a-golden.png` (`a8b0ce8`, 1920×1080), `sim/together/r2-a-golden-beside-target.jpg` (`a8b0ce8`, 1344×1512), `assets/l11d/beside-plate-01.jpg` (`c0da75e`, 2560×720), `assets/l11d/beside-plate-09.jpg` (`c0da75e`, 2560×720)
  - **Brig deck & hatch (2):** `sim/together/r2-b-golden.png` (`c95c6e5`, 1920×1080), `assets/l11d/hatch.jpg` (`c0da75e`, 1280×720)
  - **Shore, boathouse & island (10):** `sim/together/r2-c-golden.png` (`b51eedc`, 1920×1080), `assets/l11d/low-c.jpg` (`46b67e9`, 1280×720), `assets/l11d/noon-c.jpg` (`46b67e9`, 1280×720), `assets/l11d/overcast-c.jpg` (`c0da75e`, 1280×720), `assets/l11d/low-above.jpg` (`46b67e9`, 1280×720), `assets/l11d/low-100m.jpg` (`c0da75e`, 1280×720), `assets/l11d/noon-100m.jpg` (`46b67e9`, 1280×720), `assets/l11d/noon-500m.jpg` (`46b67e9`, 1280×720), `assets/l11d/noon-from-deck.jpg` (`c0da75e`, 1280×720), `assets/l11d/before-after-sea.jpg` (`46b67e9`, 2560×720)
  - **Character close-up & 3/4 portrait (1):** `characters/bakeoff/bevy/public_man_evening_and_close.png` (`207477d`, 2000×2000)

---

## 1. Brig at Sea (`r2-a-golden.png`, `r2-a-golden-beside-target.jpg`, `l11d/beside-plate-01.jpg`, `l11d/beside-plate-09.jpg`)

**Real photo references (same subject & light):**
1. Wikimedia Commons — `File:Lady_Washington_Commencement_Bay.jpg`
2. Wikimedia Commons — `File:Lady_Washington_sailed_out_of_Bodega_Bay_harbour_-_California.jpg`
3. Wikimedia Commons — `File:US_Navy_080828-N-1531D-007_The_Lady_Washington_prepares_to_set_sail.jpg`

| Metric | `r2-a-golden.png` (`a8b0ce8`) | `l11d/beside-plate-01` & `09` (`c0da75e`) |
| --- | :---: | :---: |
| Light | 3/5 | 2/5 |
| Materials | 2/5 | 2/5 |
| Water | 3/5 | 1/5 |
| Scale | 2/5 | 2/5 |
| Detail | 2/5 | 2/5 |

**Notes:** `r2-a-golden.png` carries readable golden-hour warmth on the starboard sails and adds dark blue wind-rippled water with a pale reflection below the hull, whereas the left panels of `beside-plate-01.jpg` and `beside-plate-09.jpg` (`x=0–1280, y=545–720`) sit on a flat, blurry slate-grey sheet with zero bow wave or hull wake. Even in `r2-a-golden.png`, the bow wave (`x=900–1355, y=865–915`) is a soft airbrushed smear with one isolated white puff at the stem, the ochre hull planks look evenly sanded and unweathered, and the warm sky behind the stern lacks the sunlit cloud haze and bright horizon scatter seen in real late-day maritime photos.

- **One worst fault:** Smooth plastic-sheeting sails set against miniature-scale velvety green hills.
- **Where:** Sails across `x=675–1510, y=155–755` and island hillside behind the brig across `x=165–1920, y=690–845` (especially smooth olive slopes dotted with rounded dark blobs at `x=1500–1920, y=735–810`) in `r2-a-golden.png` (and the same sails/hills in `beside-plate-01.jpg` and `beside-plate-09.jpg`, left panels `x=160–1280, y=85–560`).
- **What a real photo has instead:** Heavy woven canvas panels with darkened vertical seam lines, reef-point rows, wind-tension creases, bolt-ropes, and warm sunlit translucency across the bellies, backed by wind-roughened coastal turf broken by ragged grass tufts, fractured rock strata, and pale seaside haze.

---

## 2. Brig Deck & Hatch (`r2-b-golden.png`, `l11d/hatch.jpg`)

**Real photo references (same subject & light):**
1. Wikimedia Commons — `File:050_Deck_der_USS_Constitution.jpg`
2. Wikimedia Commons — `File:HMS_Victory,_On_Deck_(30495875275).jpg`
3. Wikimedia Commons — `File:Top_deck_of_HMS_Victory_-_geograph.org.uk_-_1285356.jpg`

| Metric | `r2-b-golden.png` (`c95c6e5`) | `l11d/hatch.jpg` (`c0da75e`) |
| --- | :---: | :---: |
| Light | 4/5 | 3/5 |
| Materials | 2/5 | 2/5 |
| Water | 3/5 | 2/5 |
| Scale | 2/5 | 2/5 |
| Detail | 2/5 | 2/5 |

**Notes:** `r2-b-golden.png` achieves convincing warm shafts of low sun slicing through the starboard gunports across weathered grey deck boards (`x=920–1510, y=630–980`) and bright sun-glitter on the sea (`x=1250–1700, y=420–560`), while `hatch.jpg` has a flatter, cloud-free horizon and dimmer deck sheen. Both frames lose realism in the mid-deck furniture: the pale clay-like mast collar (`x=775–845, y=615–645` in `r2-b-golden.png`) sits abruptly on dark caulked planks, the grating (`x=405–720, y=775–895`) sits flat on top of unbroken deck planks instead of over an open hatchway, and in `r2-b-golden.png` the sailor (`x=1115–1205, y=470–715`) stands like a rigid figurine in smooth, uncreased blue tube trousers and an evenly lit cream shirt with weak foot contact shadows.

- **One worst fault:** Disconnected floating wooden bars hanging inside a featureless pitch-black hatch pit, next to a waffle grating laid flat on solid planks.
- **Where:** Center-bottom hatch (`x=765–1340, y=705–1045`, floating steps at `x=820–1040, y=735–985`) and deck grating (`x=405–720, y=775–895`) in `r2-b-golden.png`; same hatch (`x=445–885, y=355–695`) and grating (`x=165–410, y=420–560`) in `l11d/hatch.jpg`.
- **What a real photo has instead:** A steep timber companionway ladder with sturdy cheek stringers, handrail stanchions, worn treads joined to side rails, and dimly visible lower-deck planking inside the opening, alongside a recessed dark hatch beneath the grating slats.

---

## 3. Shore, Boathouse & Island (`r2-c-golden.png` and 9 `assets/l11d/` shore/island shots)

**Real photo references (same subject & light):**
1. Unsplash — `Stone cottage on grassy coastal beach` (Isle of Rum, Scotland, `unsplash.com/photos/a-view-of-a-beach-with-a-grassy-hill-in-the-background-qyPxYZ9fEyE`)
2. Wikimedia Commons — `File:Shingle_Beach_-_geograph.org.uk_-_868220.jpg` (Portgordon–Lossiemouth cobble beach)
3. Wikimedia Commons — `File:The_Boathouse_Llanbedrog_Beach_-_geograph.org.uk_-_3662440.jpg`

| Metric | `r2-c-golden.png` (`b51eedc`) | `l11d/low-c`, `noon-c`, `overcast-c` | `l11d/low-above`, `low-100m`, `noon-100m`, `500m`, `from-deck`, `before-after-sea` |
| --- | :---: | :---: | :---: |
| Light | 3/5 | 2/5 | 2/5 |
| Materials | 3/5 | 2/5 | 1/5 |
| Water | 2/5 | 1/5 | 1/5 |
| Scale | 3/5 | 2/5 | 1/5 |
| Detail | 3/5 | 2/5 | 1/5 |

**Notes:** `r2-c-golden.png` gives the boathouse masonry and slate roof believable warm raking light and shadow depth (`x=1010–1550, y=325–595`), and adds a breaking blue-green wave (`x=0–480, y=580–780`) absent from every `l11d` shot. Across `l11d/low-c.jpg`, `noon-c.jpg`, and `overcast-c.jpg`, the stone house wall goes muddy and flat under noon/overcast light, the drying net (`x=915–1055, y=310–395` in `noon-c.jpg`) dissolves into grey speckle, and the beach mixes flat printed cobbles with sparse oval stones dropped on top. In `before-after-sea.jpg`, the right panel replaces the left panel's bare dome and giant grey ovals with gentler undulations, yet all six offshore/aerial `l11d` frames (`low-above`, `low-100m`, `noon-100m`, `noon-500m`, `noon-from-deck`, `before-after-sea`) still show smeared, waxy sea (`y=415–720`) and smooth painted-clay hillsides dotted with rounded olive-brown blobs.

- **One worst fault:** Razor-sharp dry-beach shoreline contact with no wet-shingle margin, paired with airbrushed cotton-like surf (`r2-c-golden.png`) or completely foamless, waxy water (`l11d/*`).
- **Where:** Diagonal foam-to-pebble border (`x=435–755, y=575–1080`), soft smeared foam (`x=0–720, y=720–1080`), and cutout shoreline boulder (`x=555–650, y=640–690`) in `r2-c-golden.png`; unbroken straight waterline in `l11d/low-above.jpg` (`x=85–935, y=145–720`), `l11d/low-c.jpg` / `noon-c.jpg` / `overcast-c.jpg` (`x=0–580, y=365–720`), and `l11d/noon-100m.jpg` / `low-100m.jpg` / `noon-500m.jpg` / `noon-from-deck.jpg` (`x=0–1280, y=395–430`).
- **What a real photo has instead:** A wide band of dark, glistening wet cobbles and damp boulder bases where receding swash drains between stones, crisp lacy white foam edges over shallow translucent water, and wind-chopped offshore sea surface broken by bright wave facets rather than soft horizontal smears.

---

## 4. Character Portrait & Close-Up (`characters/bakeoff/bevy/public_man_evening_and_close.png`)

**Real photo references (same subject & light):**
1. Pexels — `Close-Up Photograph of a Man's Face` (`pexels.com/photo/close-up-photograph-of-a-man-s-face-7705909/`)
2. Pexels — `A Man with Short Hair with a Green Background` (`pexels.com/photo/a-man-with-short-hair-with-a-green-background-7705908/`)
3. Pexels — `Close-up Photo of Man's Face` (`pexels.com/photo/close-up-photo-of-man-s-face-2144296/`)

| Metric | `public_man_evening_and_close.png` (`207477d`) |
| --- | :---: |
| Light | 2/5 |
| Materials | 3/5 |
| Skin | 4/5 |
| Scale | 4/5 |
| Detail | 3/5 |

**Notes:** Skin pores, subtle pigment mottling, crow's-feet wrinkles, nose-wing creases, and chin stubble read remarkably close to a real close-up photograph (`x=0–2000, y=1000–2000`), earning the 4/5 skin score. However, lighting is flat, shadowless neutral studio grey rather than directional evening light; the skin looks uniformly dry and powdery with almost no natural oily sheen on the nose tip, brow ridge, or cheekbones, and zero warm reddish translucency in the ear rim (`x=1250–1360, y=460–630`). Behind the left jaw in the top-left panel (`x=655–685, y=605–645`) float detached dark hair specks, the eyebrows read like ink lines drawn flush on skin, and the top-right shirt collar (`x=1250–1450, y=755–950`) has square/diamond grey faceted lumps poking straight through the cream cloth plus paper-thin sharp corners beside a smooth, unweaved crimson neckerchief.

- **One worst fault:** Dry, lifeless matte-grey eyes lacking wet tear rims and bright catchlights, compounded by blocky faceted lumps interrupting the shirt collar.
- **Where:** Eyes in bottom-left (`x=215–450, y=1355–1470`) and bottom-right (`x=1150–1860, y=1445–1575`) quadrants; blocky collar defects in top-right quadrant (`x=1250–1450, y=755–950`, collar points at `x=1350, y=760` and `x=1765, y=880`).
- **What a real photo has instead:** Glossy, curved corneas reflecting crisp bright sky/light catchlights, a thin glistening tear meniscus hugging the lower lid, faintly pink-veined warm-white sclera, tapered irregular lashes, and soft-edged woven linen fabric curving smoothly around a creased neckerchief with no hard grey blocks protruding through the cloth.

---

## Five Worst Faults Across All Pictures (Worst First)

1. **Floating companionway steps over a black void + flat grating on solid planks** — `sim/together/r2-b-golden.png` (`x=765–1340, y=705–1045`; grating `x=405–720, y=775–895`) and `assets/l11d/hatch.jpg` (`x=445–885, y=355–695`; grating `x=165–410, y=420–560`). Six unsupported horizontal bars hang over a featureless black rectangle right in the foreground, while the adjacent grating covers unbroken boards.
2. **Hard dry-pebble shoreline cutoff & waxy, foamless coastal sea** — `sim/together/r2-c-golden.png` (dry-to-foam boundary `x=435–755, y=575–1080`; cutout boulder `x=555–650, y=640–690`) and `assets/l11d/low-above.jpg` (`x=85–935, y=145–720`), `low-c.jpg`/`noon-c.jpg`/`overcast-c.jpg` (`x=0–580, y=365–720`), and offshore shots `low-100m.jpg`/`noon-100m.jpg`/`noon-500m.jpg`/`noon-from-deck.jpg` (`y=395–720`). Every coast shot lacks darkened wet shingle, crisp foam lace, and wind-chopped water detail.
3. **Miniature-scale smooth hills with blob-lumps & unweathered plastic-sheeting sails** — `sim/together/r2-a-golden.png` (sails `x=675–1510, y=155–755`; island slopes/blobs `x=165–1920, y=690–845`), `assets/l11d/beside-plate-01.jpg` & `beside-plate-09.jpg` (`x=160–1280, y=85–560`), and `assets/l11d/low-above.jpg` (`x=180–1280, y=30–490`). Smooth uniform sails without stitched seams/wrinkles against velvety toy-scale hills collapse real-world scale.
4. **Mannequin-stiff sailor in flat, uncreased clothing on the sunlit deck** — `sim/together/r2-b-golden.png` (`x=1115–1205, y=470–715`). Smooth royal-blue tube trousers, an evenly lit unwrinkled shirt, rigid posture, and weak foot contact shadows stand out immediately beside crisp sunset light on the planking.
5. **Dry, catchlight-free grey eyes & blocky faceted collar defects on the portrait** — `characters/bakeoff/bevy/public_man_evening_and_close.png` (eyes `x=215–450, y=1355–1470` and `x=1150–1860, y=1445–1575`; collar lumps `x=1250–1450, y=755–950`). Flat grey sclera without wet tear rims or bright reflections and hard grey squares poking through the cream collar break an otherwise close-to-photographic face under flat, non-evening light.
