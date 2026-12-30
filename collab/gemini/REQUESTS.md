# Requests

**Round 6, from Friday 10:15 PM New York time, in this order:** G13 and G14 as soon as their inputs are there (G18 is done). At most 2 retries for each picture.

| | What | Pictures | Needs | Status |
|---|---|---|---|---|
| **G16** | Shore and hills from straight above | 8 | | accepted |
| **G17** | The newest views as photos | 3 | newer pictures in `sim/together/` on `m1/evidence` (`r3-*`) | accepted |
| **G18** | Plants on black, to cut out | 8 | | accepted, very good |
| G13 | The nine men from close up | 9 sheets | `inputs/manNN/close.png`, not there yet | waits |
| G14 | Hands and clothes of the public man | 2 sheets | `inputs/public_hands/`, `inputs/public_clothes/`, not there yet | waits |
| G04 | Nine more men | 9 sheets, 4 fronts | | delivered |
| G15 | The ship's materials from straight above | 8 | | accepted, very good |
| G11 | Our own views as photos | 4 | | accepted. The lists of differences are the best part |
| G12 | Eyebrows and stubble from very close | 4 | | accepted. `brow_side` came from the front again, not from 45 degrees; no need to repeat it |
| G09 | Irises | 2 sheets | | accepted |
| G10 | Cloth from straight above | 6 | | accepted |
| G08 | The public man from close up | 4 | | accepted, on his 3D head already |
| G01 | Test: one view alone against four views in one | 2 | | accepted. **Sheets win:** views in one sheet agree far better |
| G02 | The public man, all round | 6 | | accepted |
| G03 | One patch of cheek in five lights | 5 | | **failed its trial, don't repeat:** three lamps predict the fourth worse than the flat photo does |
| G05 | Eyes | 2 | | accepted |
| G06 | Hair to copy from | 4 | | accepted |
| G07 | Beards to copy from | 2 | | accepted |

**One view or four in one picture?** Our 1024-pixel views show about 3.3 pixels per millimeter of face. A player's 1600-line screen shows about 1.7 pixels per millimeter at 1 meter, and 3.4 at half a meter. So:

| Nearest anyone gets | Sharing |
|---|---|
| Half a meter, a talking face | One view per picture |
| 1 meter and more | Four views per picture |
| If your pictures come out at 2048 or larger | Four per picture even for talking faces |

## The rules for bald faces (paste with G04 and G08 only)

> Turn this 3D render into a real photograph of the same man. **Change the surface only.** Keep every outline exactly where it is: head, ears, eyes, nose, mouth, jaw, neck, collar, camera angle and crop. Do not turn, move, scale, slim, age or beautify him. The picture must line up with the render when laid on top of it.
> He is completely bald and clean shaven, with **no hair at all**: no scalp hair or stubble, no eyebrows, no eyelashes, no beard shadow. Hair is added later in 3D.
> Skin like an unretouched medical photograph: pores, fine lines, small veins, freckles, uneven redness on nose, cheeks and ears, a weathered outdoor life. No makeup, no smoothing.
> Light: perfectly even and soft from every side, like an overcast sky. No highlights, no shine, no shadows from a lamp. Plain light grey background, everything in sharp focus, neutral color.

---

## G01 Test: one view against four
Inputs: `inputs/public_man/`. Output: `photos/G01/`.

1. `front.png`, with the rules above. Save as `front`.
2. Lay `front.png`, `left45.png`, `right45.png` and `chinup.png` out as one square picture, two by two, in that order. Add picture 1 as a reference for his skin. Rules above, plus: *"Four views of one man. Keep each view in its own quarter, exactly in place, with the same marks on his skin in all four."* Save as `sheet`.

## G02 The public man, all round
Inputs: `inputs/public_man/`. Output: `photos/G02/`. One picture each for `left45`, `right45`, `left90`, `right90`, `chinup` and `back`, saved under the same names.
Add `photos/G01/front` as a second image each time, with the rules above, plus: *"The second image is the same man. Give him the same skin: the same tone, freckles, marks and redness in the same places."*

## G03 One patch of cheek in five lights
We measure the real bumps in skin from how light falls on them, so **nothing but the light may change**. Output: `photos/G03/`.

1. `flat`: *"Extreme close-up photograph of a 5 cm square of a man's cheek, straight on, filling the whole square frame. Weathered skin of a 35-year-old, clean shaven, no hair, stubble or shadow of a beard. Clear pores, fine lines. Even light from all sides, no shine. Everything sharp, edge to edge."* Add `photos/G01/front` so that the tone matches.
2. `from_left`, `from_right`, `from_top`, `from_bottom`: each one an edit of `flat`: *"The same photograph, with every pore and line in exactly the same place. Only the light changes: one small hard lamp from the [left], low, about 20 degrees above the skin, room otherwise dark."*

## G04 More men
Inputs: `inputs/man01/` to `man09/`; each README has a line about him. Output: `photos/G04/man01/` and so on.
1. **First the `sheet` of every man, man01 to man09:** `sheet.png` with the rules above and the line about him, plus: *"Four views of one man. Keep each view in its own quarter, exactly in place, with the same marks on his skin, the same brightness and the same color in all four. No shine."* Save as `sheet`.
2. **Then stop.** Pictures are scarce. We first put the sheets on the men, and then ask only for the views that are missing.

If you already made some fronts, keep and push them, and use them as the reference for that man's sheet. Give each man his own skin: age, tone, scars, freckles, sunburn.

## G09 Irises
Two sheets of 2 × 2 on black, no input. Each quarter: one human iris from straight ahead, filling the quarter, with the whole ring and the pupil 3 mm wide. Even soft light, **no reflection anywhere on it**, no lids, no lashes. `irises_1`: dark brown, brown, light brown, hazel. `irises_2`: green, grey, blue, grey-brown.

## G10 Cloth from straight above
One picture each, no input, for weave, wear and stitches on our clothes. A flat piece of cloth of exactly 10 × 10 cm fills the whole square, seen from straight above. Flat even light, no shadow, no folds, no edge, no print, no text. All handmade, about 1800, worn but clean: `linen_shirt` (coarse, off-white), `wool_jacket` (dark blue), `canvas_trousers` (washed out), `knit_cap` (dark wool), `cotton_scarf` (faded red), `leather_belt`.

## G11 Our own views as photos
They show what our pictures still lack. Take them from branch `m1/evidence`: `sim/together/a-ship-golden-all.png`, `b-deck-golden-all.png`, `c-shore-golden-all.png` and `a-ship-natural-all.png`, or a newer picture of the same view there. Prompt: *"Make this a real photograph. Keep the camera, the ship, every rope, the shore, the people, the sun's direction and all shapes exactly where they are. Change only how real the materials, the water, the light and the skin look. Add nothing and remove nothing."* Keep the input's shape and name. Add one line for each: the three biggest differences between ours and the photo.

## G12 Eyebrows and stubble from very close
No input. An invented man with black hair, about 30, flat even light, no shine, sharp everywhere. `brow_front`: his left eyebrow from straight ahead, 6 cm wide. `brow_side`: the same one from 45 degrees. `stubble_jaw`: three days of beard on jaw and cheek, 6 cm wide, with the soft edge where it thins out. `stubble_lip`: upper lip and chin, 6 cm wide. We copy how the hairs lie, their number, thickness and color.

## G15 The ship's materials from straight above
No input, output `photos/G15/`. Sails without seams or wear are the biggest gap between our ship and the target pictures. One picture each: a flat piece of exactly the size given fills the whole square, seen from straight above. Flat even light, no shadow, no folds, nothing lying on it, no text. A small warship about 1800, handmade, months at sea, well kept.
- `sail_seam` (1 × 1 m): heavy off-white flax canvas, two widths sewn together from top to bottom with a flat double seam in the middle.
- `sail_reef` (1 × 1 m): the same canvas with a sewn reinforcing band across it and two rows of small eyelets with short cords.
- `sail_patch` (1 × 1 m): the same canvas with one sewn patch, faint water stains and rust marks.
- `sail_weave` (10 × 10 cm): the same canvas from very close.
- `hull_black` (1 × 1 m): tarred black planks, level, about 25 cm wide, with caulked seams and a little salt.
- `hull_ochre` (1 × 1 m): the same planks in ochre paint, faded, rubbed and cracked in places.
- `deck` (1 × 1 m): scrubbed pale oak planks, about 20 cm wide, with black pitch seams and wooden plugs.
- `rope_tarred` (20 × 20 cm): thick tarred hemp ropes lying side by side, filling the picture.

## G16 Shore and hills from straight above
No input, output `photos/G16/`. Every judge named the dry, hard edge of our shore and the smooth hills. One picture each, seen from straight above, flat even light, no long shadows, no plants or things that stick out over the edge, no text. A cold northern coast.
- `shingle_dry` and `shingle_wet` (2 × 2 m): the same kind of grey-brown rounded pebbles, once dry and pale, once dark and glistening just after a wave.
- `foam_lace` (2 × 2 m): thin white sea foam in a net of holes on black, nothing else. Used as a mask.
- `weed_line` (2 × 2 m): the line of dry seaweed, small shells and driftwood at high water, on pebbles.
- `rock_lichen` (1 × 1 m): grey rock with yellow and grey lichen, cracks.
- `rock_tide` (1 × 1 m): dark wet rock with barnacles and green weed.
- `turf_wind` (2 × 2 m): short coastal grass cropped by wind and sheep, straw and green mixed, small bare spots.
- `heather_scrub` (2 × 2 m): low heather and scrub from above.

## G17 The newest views as photos
As G11, with the newest picture of each of the views A, B and C that you haven't done yet.

## G18 Plants on black, to cut out
No input, output `photos/G18/`. Flat cards with these pictures become grass, scrub and trees, so every sprig must be whole, inside the picture, and lie flat towards the camera. One picture each: several separate sprigs side by side that don't touch, seen straight on, even daylight, no shadow, **pure black background**, sharp to the edge of every leaf. A cold northern coast, wind-worn, some leaves brown or dead.
- `grass`: eight tufts and single blades of coastal grass, 20 to 40 cm, green and straw.
- `marram`: six tall tufts of dune grass, 60 to 90 cm.
- `heather`: six sprigs, two of them in flower.
- `gorse`: six branches with spines, three with yellow flowers.
- `pine`: six branches of a wind-bent pine with needles, 40 to 60 cm.
- `bracken`: six fronds, green to rust.
- `kelp`: six wet strands and clumps of brown seaweed.
- `ivy_moss`: six creepers and moss cushions for old walls.

## G13 and G14
Each opens when its inputs are on this branch. The board says so.

## G05 Eyes
Output: `photos/G05/`. No input.
1. `irises`: *"Four extreme close-up photographs of a human iris, two by two, straight on, each iris a perfect circle filling its quarter, pupil small and centered: dark brown, hazel brown, grey blue, grey green. Natural muted color, fine fibers, a dark ring at the edge. Even light with no reflection or highlight on the eye, no eyelid or lash over the iris."*
2. `eye`: *"Extreme close-up photograph of a 35-year-old man's open eye in soft daylight, straight on: wet lid edge, tear line, small veins and yellowing in the white, the upper lid's shadow on the eyeball, every eyelash."*

## G06 Hair to copy from
Output: `photos/G06/`. These are examples for growing 3D hairs, so strand size and direction matter more than style. Each picture is one man's hair in four views, two by two: front, left side, back, and a close-up of the hairline at the temple. Same man and hair in all four, soft daylight, plain grey background, sharp.
1. `short_wavy`: short, dark brown, wavy, salt-stiff, cut with scissors.
2. `tied_back`: long, light brown, tied in a low tail, loose strands around the face.
3. `coils`: short, black, tightly coiled.
4. `grey_thinning`: grey, thin on top, straight, untidy.

## G07 Beards to copy from
Output: `photos/G07/`. As G06, four quarters: front, left side, from below, and a close-up of cheek and jaw.
1. `stubble`: four days of dark stubble, uneven on the cheeks.
2. `full`: a full, untidy brown beard and moustache with some grey.

## G08 The public man from close up
Inputs: `inputs/public_man_close/`. They already show your photos laid on his 3D head, so they are soft: here one millimeter gets 8.5 pixels, and your photos had 3.3. Output: `photos/G08/`, one picture each for `forehead`, `left_cheek`, `right_cheek` and `mouth`, with the rules above, plus:
> *"This is already a photograph of him, but blurred. Keep every freckle, mark, line and patch of redness exactly where it is, and add only what a sharp camera at 30 cm would see between them: single pores of different sizes, the fine net of lines between pores, tiny veins, slight dryness on the lips. Where the head turns grey and smooth at the top or at the sides, continue the same skin."*
