# Picture judge (R4b): real-faces eye glint & hair LOD switching

- **Evidence commit:** `f40c29bf1d92f65ae846c911b0a589217be078d8` (`origin/m1/evidence`)
- **Images inspected:** `characters/real-faces/eye_glint.png`, `characters/real-faces/hair_levels.png`

## `eye_glint.png` — three ways to mirror the sky in an eye
- **Winner: Row 1 (`35% of the sky mirrored (kept)`) — most photographic in both dim (left) and bright warm (right) lighting.**
- **Why:** Real corneas mirror the darker eye-level horizon/surroundings ahead rather than the full overhead hemisphere Bevy's sky IBL projects. Row 2 (`100%`) floods the cornea and sclera with a bluish-grey diffuse sky veil, washing out iris depth into a glassy/frosted look. Row 3 (`tied to the shade of the lid`) cleans up the upper rim under the lid, but leaves the unoccluded lower iris and sclera admitting near-100% sky IBL, producing a milky grey sheen across the lower iris stroma in both lighting setups. Row 1 (`35%`) preserves deep dark pupils, rich amber-brown iris texture, and crisp direct corneal catchlights without haze.

## `hair_levels.png` — cooked vs uncooked & hair LOD switches
- **Cooked vs uncooked (`as built, level 0` vs `cooked, level 0`):** Visually indistinguishable — skin pores, eye glint, and `LineList` single-strand hair, brows, lashes, and stubble survive cooking with zero perceptible degradation.
- **Head hair LOD switches (`2.6 m, level 0 -> 1` and `3.6 m, level 1 -> 2`):** Seamless at switching distance! `HEAD_WIDER` preserves silhouette and density across both switches (`level 2, close` looks coarser/spikier only at close-up inspection, not at `3.6 m`).
- **One visible pop to fix at `2.6 m`:** Eyebrows visibly jump from smooth individual hairs (`2.6 m, level 0`) to patchy, broken dark horizontal dashes (`2.6 m, level 1`, `brows_LOD1` cards). Keeping `brows_strands` one level further (or softening `brows_LOD1` card alpha/density) will make the `2.6 m` transition invisible.
