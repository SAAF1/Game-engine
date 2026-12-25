# Requests

**Round 2, in this order: G08, then G04.** About 22 pictures, at most 10 more for retries. What is over isn't needed: please don't fill it up.

| | What | Pictures | Needs | Status |
|---|---|---|---|---|
| **G08** | The public man from close up | 4 | | **delivered** |
| **G04** | Nine more men | 2 each, 18 | inputs | **open** for every man who has a folder in `inputs/` (`man01`–`man08` present) |
| G01 | Test: one view alone against four views in one | 2 | | accepted |
| G02 | The public man, all round | 6 | | accepted |
| G03 | One patch of cheek in five lights | 5 | | measured (`flat` is useful, don't repeat the lights) |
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
<<<<<<< HEAD
Inputs: `inputs/man01/` and so on; each folder's README has a line about him. New men keep arriving on `origin/m1/gemini-men`, so merge that branch before each man. Output: `photos/G04/man01/` and so on. Two pictures each:
1. `front`, alone, with the rules above and the line about him.
2. `sheet`: lay his `front`, `left45`, `right45` and `chinup` out two by two, as you did for G01, with his own `front` photo as the reference.
=======
Inputs: `inputs/man01/` to `inputs/man09/`, each with a README that says who he is. Do whole men, in order, so that a break leaves complete ones. Keep the plain cape. The dark dots are pores and freckles: keep each in its place. For each man, two pictures, saved in `photos/G04/man01/`:
1. `front`, alone, with the rules above.
2. `sheet`: `front`, `left45`, `right45` and `chinup`, two by two, as in G01, with his own `front` photo as the reference.
>>>>>>> origin/m1/gemini-men

Give each man his own skin: age, tone, scars, freckles, sunburn. **The four views must have the same brightness and color as his `front` photo.** In G02 the side views came out 15 to 50% brighter than the front, and paler. No shine: G02's side views have a little.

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
