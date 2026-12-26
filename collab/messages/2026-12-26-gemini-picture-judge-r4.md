# Blind Picture Judgment — Round 4

- **Judge:** `@gemini` (blind photographic pass against real photography & target lookdev plates)
- **Evidence branch:** `origin/m1/evidence` @ `d3bc1b9` (`5b25644` through `d3bc1b9`, 9 new evidence commits, 15 renders inspected)
- **Scale:** 1 (unconvincing) to 5 (indistinguishable from a real photograph)

---

## 1. L8b Ocean — Bow Wave, Reflections & Far Wake (`5b25644`, `7a4abbc`, `92b5bbd`, `d3bc1b9`)

- **Pictures:**
  - `ocean/l8b-pr-bow-main-left.png` (`d3bc1b9`, 1920×1080)
  - `ocean/l8b-pr-view-a-main-left.png` (`d3bc1b9`, 1920×1080)
  - `ocean/l8b-far-wake-before-after.png` (`7a4abbc`, 1000×400)
  - `ocean/l8b-bow-below-plates-9-and-1.png` (`5b25644`, 1920×674)
  - `ocean/l8b-overcast-reflection-below-plate-9.png` (`5b25644`, 1280×690)
- **Reference photos (plus Plates 1 & 9 lookdev targets):**
  1. https://unsplash.com/photos/a-lone-ship-sails-on-a-choppy-overcast-sea-YJvvLNnp4Bk
  2. https://unsplash.com/photos/sailing-ship-on-golden-ocean-rCs46Wq5Aio
  3. https://unsplash.com/photos/silhouette-of-a-boat-sailing-on-choppy-water-AiteIRj9i4k
- **Scores:** Light **3** | Materials **3** | Water **2** | Scale **3** | Detail **2**

### What genuinely improved
- **Bow-wave height & grounding:** Compared to the earlier spike artifact in `l8b-bow-below-plates-9-and-1.png` (bottom-left `x=545..615, y=375..465`), the final L8b bow panels in `l8b-pr-bow-main-left.png` (`x=960..1815, y=235..296` golden, `y=775..838` overcast) eliminate the unnatural vertical peak and bring the wave envelope down to a plausible height along the forward hull, giving the moving brig visible waterline motion over the dead-calm `main` panels on the left (`x=0..960`).
- **Far-wake crease attenuation:** In `l8b-far-wake-before-after.png` (`7a4abbc`, bottom `y=200..400` vs top `y=0..200`), fading the wake along the line of sight suppresses the dark ruler-straight furrow that previously stretched across the right ocean half (`x=420..920, y=88..94` vs `y=288..294`).
- **Overcast near-hull darkening:** In `l8b-overcast-reflection-below-plate-9.png` (`5b25644`, bottom strip `y=460..690` vs middle `y=230..460`), a darker reflection band sits directly under the hull waterline (`x=465..895, y=575..605`), anchoring the lower hull slightly better than before.

### Top 3 worst visual faults still breaking photorealism (+ concrete fixes)
1. **Comb-streaked bow-wave foam curtain with a razor-straight waterline cutoff** (`ocean/l8b-pr-bow-main-left.png`, top-right `x=960..1815, y=235..296` & bottom-right `x=960..1815, y=775..838`; also `l8b-bow-below-plates-9-and-1.png`, bottom row `y=337..674`). Against Plate 9 (`l8b-bow-below-plates-9-and-1.png`, top-left `x=0..960, y=240..335`), which shows frothy aerated water churning outward into surface turbulence, the L8b bow wave reads as a stiff sheet striped with repeating diagonal comb-lines, sliced off cleanly along a flat horizontal seam (`y=292` / `y=834`) above smooth, foam-free water. In the golden top-right panel (`x=1565..1710, y=195..290`), an overly heavy charcoal-black smudge sits on the lower bow planking right above the foam like soot rather than subtle glossy wetting.
   - **Concrete fix:** Break up the bow wave silhouette with multi-scale frothy cellular spray puffs, feather its base into a trailing surface foam apron (lacy broken bubbles and wake aeration spreading back along the water surface), and soften the hull wetting band from a hard black albedo blotch to a subtle darkened low-roughness sheen.
2. **Waxy, under-chopped overcast sea missing crisp wind facets and a broken hull reflection** (`ocean/l8b-overcast-reflection-below-plate-9.png`, bottom strip `x=0..1280, y=495..690`; `ocean/l8b-pr-view-a-main-left.png`, bottom-right `x=960..1920, y=945..1080`). Directly under Plate 9 (`y=0..230`, dense dark wind-chop facets and a deep vertical broken hull reflection), the rendered ocean reads as smooth grey-teal putty punctuated by isolated bright white floating foam pads (`x=18..155, y=598..620` and `x=490..625, y=645..680`), misty white patches creeping straight up the black hull side (`x=690..870, y=535..575`), and a hull reflection that dies out almost immediately below the waterline (`y=575..605`).
   - **Concrete fix:** Add stronger high-frequency capillary/wind-chop normal facets across the mid-field ocean spectrum so grazing reflections shatter realistically, deepen the vertical dark hull reflection down into the foreground water, and replace isolated oval foam pads with wind-aligned broken whitecap streaks.
3. **Single-pixel bright stern wake needle and flat featureless overcast backdrop** (`ocean/l8b-far-wake-before-after.png`, bottom `x=280..390, y=287..292`; `ocean/l8b-pr-view-a-main-left.png`, bottom-right `x=960..1920, y=540..945`). Even after fading the far dark furrow, a razor-thin 1-pixel white specular glint (`x=285..385, y=289`) still shoots horizontally from the stern across flat water at 1 km; meanwhile the overcast View A sky (`y=540..945`) is a uniform solid grey wall with zero cloud structure, leaving the dark-mottled sails looking soot-stained against a studio backdrop.
   - **Concrete fix:** Widen and soften the stern wake with distance-filtered foam roughness and turbulent V-spread attenuation so no 1-pixel white needle forms at telephoto range, and pair overcast ocean renders with a textured multi-layer cloud deck rather than a flat solid grey sky.

---

## 2. PR #96 Real Faces — Portraits, Eyes, LODs & Deck Lighting (`7499f24`, `479b5c6`)

- **Pictures:**
  - `characters/real-faces/now.png` (`479b5c6`, 2000×2000)
  - `characters/real-faces/older_man.png` (`479b5c6`, 2000×1000)
  - `characters/real-faces/eyes.png` (`7499f24`, 1600×800)
  - `characters/real-faces/on_deck_sunset.png` (`7499f24`, 1920×1080)
  - `characters/real-faces/on_deck_view_b.png` (`7499f24`, 1280×720)
- **Reference photos:**
  1. https://unsplash.com/photos/a-young-man-looking-sideways-with-golden-hour-sunlight-y9Tz7I1EHzM
  2. https://unsplash.com/photos/closeup-photo-of-man-face-mxwcEIqJ63Y
  3. https://unsplash.com/photos/young-man-with-curly-hair-outdoors-in-warm-golden-light-LHmOXzgRC0o
- **Scores:** Light **3** | Materials **2** | Skin **4** | Scale **3** | Detail **3**

### What genuinely improved
- **Finer translucent hair strands at hero LOD:** In `now.png` (`479b5c6`, top-right `x=1000..2000, y=0..1000` vs top-left `x=0..1000, y=0..1000`), replacing the thick opaque dark clumps (`x=200..800, y=100..540`) with finer translucent strands removes the hard plastic spikes along the bangs and temples while preserving believable pore texture, subtle rosacea mottling, and fine jaw stubble across both `now.png` and `eyes.png` (`x=0..800, y=0..800`).
- **Directed gaze and eye vitality:** In `eyes.png` (`7499f24`), glancing eyes with crisp corneal catchlights and pinkish tear-duct caruncles eliminate the vacant straight-ahead doll stare; `older_man.png` (`479b5c6`, right panel `x=1000..2000`) gains slightly richer iris depth and pupil contrast over `main` (left panel).
- **Backlit outdoor integration:** In `on_deck_sunset.png` (`7499f24`), harsh low-angle ocean glare produces convincing warm subsurface glow through the backlit ear (`x=996..1030, y=670..750`) and natural shadow-side face falloff against the weathered deck and cannon.

### Top 3 worst visual faults still breaking photorealism (+ concrete fixes)
1. **Torn cloth interpenetration slicing straight through stiff vinyl collars and mannequin deck clothing** (`characters/real-faces/on_deck_sunset.png`, left lapel `x=978..1020, y=820..885` & right lapel `x=1242..1262, y=812..855`, shoulder fold `x=1400..1455, y=975..1080`; `characters/real-faces/eyes.png`, right portrait collar `x=985..1445, y=650..800`; `characters/real-faces/on_deck_view_b.png`, sailor `x=740..796, y=468..605` & floating deck stairs `x=530..855, y=485..695`). Dark black/red jagged wedges rip straight through BOTH white shirt collar lapels in `on_deck_sunset.png`, and dark slate blades slice through the terracotta collar of the right portrait in `eyes.png`. The cream shirt (`on_deck_sunset.png`, `x=790..1455, y=800..1080`) reads like inflated matte clay with faceted polygon kinks at the shoulder, while in `on_deck_view_b.png` the crewman stands rigidly in wide skirt-like navy stovepipe trousers beside six floating stair treads with zero stringers or coaming.
   - **Concrete fix:** Re-drape and offset the neckerchief cleanly inside the shirt collar in Blender with guaranteed clearance so zero triangles intersect; add hemmed collar thickness, stitched seams, and crisp linen-weave normal/roughness maps to the shirt, and tailor separated pant legs with natural knee/ankle folds on the trousers.
2. **Severe hair & eyebrow LOD disintegration into dark scratches over a smoky grey dome** (`characters/real-faces/now.png`, top-right crown `x=1320..1690, y=110..240`, bottom-left LOD1 `x=105..795, y=1090..1420`, bottom-right LOD2 `x=1105..1810, y=1090..1420`). Even at the finest 96k level (`now.png` top-right), the mid-crown looks like blurry grey felt behind thin wispy bangs and overly faint eyebrows (`x=1460..1780, y=355..410`). At LOD1 (58k) and LOD2 (34k), the hair fractures into sparse black needle scratches sticking out of a dull painted grey scalp, the eyebrows shatter into disconnected dashed strokes (`x=1460..1785, y=1350..1405`), and stray black hair-root specks dot the chin (`x=1590..1730, y=1745..1795`).
   - **Concrete fix:** Pair the fine outer strands with a directional anisotropic hair-card volume base cap so LOD thinning never exposes a flat smoky scalp, bake a soft density-matched brow base strip beneath the eyebrow strands so brows hold a continuous shape at LOD1/LOD2, and purge isolated stubble/beard stray vertices from coarser LODs.
3. **Hairless vinyl-mannequin appearance on `older_man.png`** (`characters/real-faces/older_man.png`, right panel `x=1040..2000, y=65..1000`; brow ridges `x=1140..1860, y=500..595`, forehead specular `x=1380..1580, y=220..360`, eyes `x=1190..1370, y=655..735` & `x=1600..1810, y=660..735`). Aside from the subtle iris adjustment, the face reads as a smooth bald rubber doll: completely devoid of eyebrows and eyelashes, wrapped in uniform plastic orange-peel pore bump with a bright glossy hotspot on the center forehead, dead flat grey sclera lacking moist specular wrap or fine corner capillaries, and razor-sharp dry eyelid edges cutting across the eyeballs.
   - **Concrete fix:** Add groomed eyebrows and upper/lower eyelash cards to the older-man head, add wet-meniscus tear-line strips along the lower lids, brighten and warm the sclera with subtle red corner vascularity, and break up the uniform forehead shine with age creases and spatially varied skin roughness.

---

## 3. PR #115 L11f Lighter Ship — LOD Switch, Hull Side & View C (`eb1bb0d`, `31be543`)

- **Pictures:**
  - `assets/l11f/switch.jpg` (`31be543`, 1930×1080)
  - `assets/l11f/side.jpg` (`eb1bb0d`, 1280×720)
  - `assets/l11f/view-c.jpg` (`eb1bb0d`, 1280×720)
- **Reference photos:**
  1. https://unsplash.com/photos/tall-ship-hull-with-cannons-W2ZNIdKvgXc
  2. https://unsplash.com/photos/vasa-warship-hull-in-stockholm-PJbob-mFxOU
  3. https://unsplash.com/photos/golden-sunset-over-ocean-waves-and-pebble-beach-qP1vuxi4OcI
- **Scores:** Light **4** | Materials **2** | Water **2** *(1 on `view-c.jpg`)* | Scale **3** | Detail **2**

### What genuinely improved
- **Stable macro silhouette across the LOD switch:** In `assets/l11f/switch.jpg` (`31be543`, left `x=0..960` vs right `x=970..1930`), the hull curve, masts, sails, ratlines, anchor, and red pennant keep clean overall shape and lighting continuity across the switch boundary without dramatic silhouette collapse or sudden brightness jumps.
- **Golden-hour raking light and tarred lower hull relief:** Low sun across `side.jpg` and `view-c.jpg` produces convincing warm highlights and crisp shadow projection from the gunport lids, deadeyes, and boathouse barrels, while the tarred dark lower wales in `side.jpg` (`x=250..1280, y=385..650`) show plausible pitch wear and caulked plank seams.

### Top 3 worst visual faults still breaking photorealism (+ concrete fixes)
1. **Chainplate physically slicing straight through an open gunport lid and dangling across the cannon aperture (plus lanyard LOD pop)** (`assets/l11f/side.jpg`, `x=850..885, y=275..378`, plus saw-tooth aliased flat chainplates `x=790..1130, y=275..375`; `assets/l11f/switch.jpg`, left `x=370..480, y=855..925` vs right `x=1340..1450, y=855..925`). The second iron chainplate plunges directly through the open red gunport lid and hangs across the cannon window right beside the muzzle — a glaring physical impossibility — while all five chainplates read as flat razor-edged sheet-metal strips with stair-stepped shadow aliasing. At the LOD switch in `switch.jpg`, the bright pale deadeye lanyards completely disappear on the right panel (`x=1340..1450, y=855..925`) and the sail vertical seam lines shift noticeably.
   - **Concrete fix:** Re-space the channel deadeyes and chainplates in Blender so every chainplate anchors onto solid planking strictly between gunports, model beveled forged-iron strap thickness with bolt heads, and preserve a thin lanyard card strip on the coarser LOD so deadeye rigging does not pop out at switch distance.
2. **Stark checkerboard patchwork plank colours across the upper hull** (`assets/l11f/side.jpg`, `x=180..1280, y=245..435`; `assets/l11f/switch.jpg`, `x=0..960, y=835..985` & `x=970..1930, y=835..985`). The upper strakes alternate sharply between pale sand, cool grey, warm orange-ochre, and dark chocolate rectangles like laminated flooring samples rather than sun- and salt-weathered ship oak unified by continuous environmental grime.
   - **Concrete fix:** Tighten per-plank hue/value contrast by ~60% in the hull albedo map, add a unified world-space weathering layer (salt bleaching, vertical rust/grime drips below scuppers, gunports, and chainplates, plus treenail fasteners), and soften harsh rectangular butt-joint transitions.
3. **Foamless corrugated-plastic shoreline, pepper-dot alpha net, and clay driftwood in `view-c.jpg`** (`assets/l11f/view-c.jpg`, shoreline `x=0..560, y=365..720`, fishing net `x=915..1055, y=322..405`, driftwood `x=725..890, y=455..505`, boathouse roof/wall `x=670..1035, y=218..395`). Smooth horizontal sine-ridge water slices straight into bone-dry orange shingle with zero surf, zero foam, and zero darkened wet-stone swash band; the drying fishing net breaks into floating black pepper-dots against the beach; the foreground driftwood still resembles a smooth pale clay banana with three upright pegs; and the boathouse slate roof stops at a paper-thin knife-edge ridge over uniformly pillowy stone wall blocks.
   - **Concrete fix:** Add a dark low-roughness wet-shingle swash zone and broken lacy surf foam along the View C waterline, rebuild the fishing net with thicker alpha-to-coverage/modeled rope twine so it does not dissolve into dots, sculpt organic splintered branches onto the driftwood, and add stone ridge tiles plus overhanging timber eaves to the boathouse roof.

---

## 4. PR #98 Hull in Waves — Dynamic Multi-Ship & Deck Motion (`81c58a3`)

- **Pictures:**
  - `physics/hull-in-waves/both_15.50s.png` (`81c58a3`, 1280×720)
  - `physics/hull-in-waves/deck_11.00s.png` (`81c58a3`, 1280×720)
- **Reference photos:**
  1. https://unsplash.com/photos/a-tall-ship-sails-on-the-ocean-at-sunset-AYVdh4hYfOg
  2. https://unsplash.com/photos/a-boats-mast-overlooking-choppy-blue-water-EH1IDHcopf8
  3. https://unsplash.com/photos/a-view-of-the-ocean-from-inside-a-boat-ViIYaJzwmM8
- **Scores:** Light **2** | Materials **1** | Water **2** | Scale **2** | Detail **1**

### What genuinely improved
- **Coherent dynamic wave-response attitudes:** In `both_15.50s.png`, the two vessels heel and pitch independently along the passing swell geometry, and in `deck_11.00s.png` the camera-locked deck tilts convincingly against the canted sea horizon with consistent sun-shadow direction across the deck boxes and standing crew.

### Top 3 worst visual faults still breaking photorealism (+ concrete fixes)
1. **Untextured flat-shaded block-out proxy hulls, broomstick masts, and bare cardboard deck boxes** (`physics/hull-in-waves/deck_11.00s.png`, deck `x=0..975, y=300..720`, untextured boxes `x=412..750, y=325..625`, bare masts `x=592..665, y=0..425`; `physics/hull-in-waves/both_15.50s.png`, left ship `x=130..355, y=90..505` & right ship `x=850..1158, y=110..420`). Every hull, bulwark, deck slab, mast, and crate renders as flat untextured solid-colour geometry with zero wood grain, zero plank seams, zero yards/sails/rigging, and a raw bare-step slot (`deck_11.00s.png`, `x=615..668, y=365..388`), immediately breaking any photographic illusion.
   - **Concrete fix:** Replace the untextured block-out ship and cube props in the wave-physics scene with the production textured brig mesh (planked deck, weathered bulwarks, rigged masts/sails) and textured timber-slatted wooden crates/barrels.
2. **Detached cutout hull-to-water contact with zero bow wave, wake, or hull reflection** (`physics/hull-in-waves/both_15.50s.png`, right hull waterline `x=850..1158, y=315..420`, left transom `x=130..355, y=420..505`, stray thin dark shadow needle `x=48..140, y=462..478`, isolated floating foam ring `x=675..925, y=460..565`). Both vessels meet the water along a razor-sharp polygonal edge with no bow spray, no stern wake, and no dark hull reflection on the sea surface (making the right hull look pasted on top of the ocean), while an orphan ring of faint wispy foam floats in open water unconnected to either hull or any breaking wave crest.
   - **Concrete fix:** Couple the hull-displacement bow foam, trailing wake, and dark waterline hull reflection to the physics hulls, remove the stray transom shadow artifact, and tie open-ocean foam strictly to steep breaking crests rather than isolated flat mid-trough rings.
3. **Sterile cloudless CAD lighting and stiff bell-skirt crew trousers on bare deck** (`physics/hull-in-waves/deck_11.00s.png`, sky `x=0..1280, y=0..300`, hard shadow edges `x=340..570, y=550..640`, foreground sailor `x=368..475, y=445..695`, distant sailor `x=662..690, y=318..395`). A featureless blue gradient sky, harsh un-softened shadow edges, and an uncreased bell-skirt trouser silhouette on the foreground crewman over a grainless beige slab make the deck shot read like a diagnostic physics viewport rather than a maritime photograph.
   - **Concrete fix:** Enable the cloud-textured sky dome with soft atmospheric horizon haze and contact AO under crew feet and cargo, and update the sailor model to use separated, naturally creased trouser legs.

---

## Five Worst Visual Faults Overall (Worst First)

1. **Untextured block-out proxy ships, broomstick masts, cardboard crates, and cutout foamless waterlines in the wave-physics scene** — `physics/hull-in-waves/deck_11.00s.png` & `both_15.50s.png` (`81c58a3`, hulls/deck `x=0..975, y=300..720` & right ship `x=850..1158, y=110..420`). Solid-colour untextured geometry with zero planking, rigging, bow spray, or hull reflection reads immediately as a greybox test rather than a real vessel at sea.
2. **Torn cloth interpenetration slicing straight through hero portrait collars, hair/eyebrow LOD shattering, and hairless vinyl `older_man`** — `characters/real-faces/on_deck_sunset.png` (`7499f24`, lapels `x=978..1020, y=820..885` & `x=1242..1262, y=812..855`), `eyes.png` (`7499f24`, `x=985..1445, y=650..800`), `now.png` (`479b5c6`, LOD1/LOD2 `y=1090..1420`), and `older_man.png` (`479b5c6`, `x=1040..2000, y=65..1000`). Jagged cloth wedges tearing through sunlit shirt lapels, brows breaking into dashes at LOD1/LOD2, and a completely browless/lashless rubber head undermine the genuinely strong skin detail.
3. **Comb-streaked bow-wave foam curtain with a flat horizontal waterline cutoff, waxy overcast sea, and foamless corrugated shore** — `ocean/l8b-pr-bow-main-left.png` (`d3bc1b9`, `x=960..1815, y=235..296` & `y=775..838`), `ocean/l8b-overcast-reflection-below-plate-9.png` (`5b25644`, `y=460..690`), and `assets/l11f/view-c.jpg` (`eb1bb0d`, `x=0..560, y=365..720`). A striped white bow-foam ribbon chopped dead at the waterline above smooth putty water — plus dry surf-free corrugated water cutting into pebbles in `view-c.jpg` — breaks maritime realism across both open-sea and coastal shots.
4. **Chainplate piercing straight through an open gunport lid and stark checkerboard patchwork upper hull planks** — `assets/l11f/side.jpg` (`eb1bb0d`, chainplate `x=850..885, y=275..378`, patchwork planks `x=180..1280, y=245..435`) and deadeye lanyard pop-out in `assets/l11f/switch.jpg` (`31be543`, `x=1340..1450, y=855..925`). A rigging strap cutting through a cannon port lid right across the gun muzzle beside high-contrast laminate-like hull planks breaks close-up ship authenticity on sight.
5. **Floating unsupported deck hatch steps and stiff tube-skirt crew clothing in live deck views** — `characters/real-faces/on_deck_view_b.png` (`7499f24`, floating steps `x=530..855, y=485..695`, sailor `x=740..796, y=468..605`) and `physics/hull-in-waves/deck_11.00s.png` (`81c58a3`, `x=368..475, y=445..695`). Six bare wooden steps still hover mid-air inside an unframed rectangular deck hole beside a plain mast pole and stiffly posed skirt-trousered sailors.
