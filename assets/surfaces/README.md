# Surfaces

Thirteen scanned materials that all models share, so a second ship costs no more memory.

`scans/<scan>_diff|nor|arm.webp` are the pictures (color; bumps; shade, roughness, metal). All are CC0, see
[CREDITS](../CREDITS.md). `<name>.surface.json` describes a surface:

| Key | Meaning |
|---|---|
| `scan` | Which pictures |
| `size` | Metres covered before the scan repeats |
| `boards`, `grain` | Where single boards lie in the scan (0 to 1), and which way they run. A plank shows one board |
| `textureSize` | Pixels, a multiple of 4 |
| `color`, `roughness`, `metal` | Changes made while cooking |
| `look` | `variation` between planks, `wear` and its `wearColor`, `grime`, `soak`: how much water darkens it, and `patina` with `patinaColor`: green on copper, rust on iron. `translucent` lets light through, for canvas and grass. `untile` hides that the picture repeats, for ground. All 0 to 1 |
| `variants` | Other `look` settings for a tinted use, for example `{ "side": { "variation": 0.26 } }` for `surface:spar/side`. It keeps the same pictures |

**Use one:** name the material `surface:deck`, or `surface:painted/red` for a tinted one, and give the recipe
`"surfaces": { "from": "<this folder>", "link": "<cooked surfaces, seen from the cooked model>" }`.
**Cook them:** `node tools/cooker/cook-surfaces.mjs`. Unchanged surfaces are skipped.

**Memory:** 136 MB for all of them, 544 MB if they weren't compressed. The ship alone uses 80 MB. No free scans of copper, forged iron or rope were
found: copper is made from rusty steel, iron from painted steel, rope from sacking.
