# Photo-Real Blender Lookdev Cure Proofs (`tools/lookdev-cures/`)

Self-contained Blender Cycles (`bpy==5.3.1`, CPU) before/after lookdev proofs targeting the top 3 visual faults from Blind Picture Judgment Round 4:

- **Cure A (`cure_a_shore.py` -> `renders/cure_a_shore.jpg`):** Shoreline wet-shingle swash darkening (`albedo * 0.42`, `roughness 0.14 -> 0.78` over `1.40 m` swash band, `coat 0.85`), layered translucent `G16/foam_lace.jpg` surf fringe, and `G18/kelp.jpg` wrack line, compared beside `G17/r3-c-golden.jpg`.
- **Cure B (`cure_b_bow.py` -> `renders/cure_b_bow.jpg`):** Multi-scale 3D cellular bow spray puffs, feathered `G16/foam_lace.jpg` surface apron, choppy wind-faceted sea, and physically calibrated wet-oak hull darkening (`albedo * 0.58`, `roughness 0.20`, `coat 0.60`), compared beside `plate_09_overcast_drizzle.jpg` and `plate_01_golden_godrays.jpg`.
- **Cure C (`cure_c_face.py` -> `renders/cure_c_face.jpg`):** `public_man.glb` LOD0 (0.5 m), LOD1 (1.5 m), and LOD2 (3.0 m) hair/eyebrow continuity (soft directional brow/scalp base tint + tapered alpha + LOD card widening), zonal facial roughness (`T-zone 0.34`, `cheeks 0.58`, micro-pore bump), and aqueous lower-lid tear meniscus (`IOR 1.336`, `roughness 0.03`).

## Usage

```bash
/home/antigravity/.cache/bpy531-venv/bin/python tools/lookdev-cures/cure_a_shore.py
/home/antigravity/.cache/bpy531-venv/bin/python tools/lookdev-cures/cure_b_bow.py
/home/antigravity/.cache/bpy531-venv/bin/python tools/lookdev-cures/cure_c_face.py
python3 tools/lookdev-cures/verify_cures.py
```

Exact measured metrics and PBR recipes are stored in `metrics.json` and summarized for the shader/lookdev lanes in `collab/messages/2026-12-26-gemini-lookdev-cures.md`.
