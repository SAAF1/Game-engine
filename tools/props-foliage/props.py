"""Procedural builders for the 7 Northern Coastal Foliage & Stone-Wall Village props (tools/props-foliage).

All 7 props are built in headless Blender (`bpy==5.3.1`, CPU only) with real-world dimensions in metres,
beveled/cleaved watertight closed manifold solids (NO smooth lollipop spheres), shared
`assets/surfaces/*.surface.json` materials, 3 LODs (`<= 6,000`, `<= 1,500`, `<= 300` tris), and
`1..=12` non-degenerate convex collision pieces each.

Authoring convention (Blender Z-up): +Z up, ground at z = 0.0, -Y forward, +X right.
"""

from __future__ import annotations

import math
import random
from typing import Callable, Sequence

from geom import (
    SolidCollector,
    box_collider_blender,
    hull_collider_blender,
)

PROP_NAMES: tuple[str, ...] = (
    "dry_stone_wall_straight",
    "dry_stone_wall_corner",
    "windswept_pine",
    "coastal_gorse_clump",
    "woodpile_shelter",
    "village_signpost",
    "timber_footbridge",
)

STONE_MATS = ("surface:painted/granite", "surface:painted/slate", "surface:painted/lichen_rock")


def _sample_hull_pts(coords: Sequence[tuple[float, float, float]], max_pts: int = 16) -> list[tuple[float, float, float]]:
    if len(coords) <= max_pts:
        return list(coords)
    dirs = [
        (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1),
        (1, 1, 1), (-1, 1, 1), (1, -1, 1), (-1, -1, 1),
        (1, 1, -1), (-1, 1, -1), (1, -1, -1), (-1, -1, -1),
    ]
    chosen, seen = [], set()
    for dx, dy, dz in dirs:
        best = max(coords, key=lambda p: p[0] * dx + p[1] * dy + p[2] * dz)
        if best not in seen:
            seen.add(best)
            chosen.append(best)
    return chosen


# ---------------------------------------------------------------------------
# 1. DRY_STONE_WALL_STRAIGHT — Northern battered dry-stone field wall with canted coping
#    Ref: Dry Stone Walling Association (DSWA), "Dry Stone Walling: A Practical Handbook".
#    Dimensions: 2.50 m wide x 1.15 m high x 0.56 m base (battering to 0.42 m under coping).
# ---------------------------------------------------------------------------
def build_dry_stone_wall_straight(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"dry_stone_wall_straight_LOD{lod}", seed=2101)
    L = 2.50
    w_bot, w_top = 0.54, 0.40
    body_h = 0.90
    cope_h = 0.25  # total 1.15 m

    # Battered inner rubble core (light-tight across all LODs).
    bot_xy = [(-0.5 * L, -0.5 * w_bot), (0.5 * L, -0.5 * w_bot), (0.5 * L, 0.5 * w_bot), (-0.5 * L, 0.5 * w_bot)]
    top_xy = [(-0.5 * L, -0.5 * w_top), (0.5 * L, -0.5 * w_top), (0.5 * L, 0.5 * w_top), (-0.5 * L, 0.5 * w_top)]
    c.add_tapered_prism(bot_xy, top_xy, 0.0, body_h, "surface:painted/slate", bevel=0.015 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.82)

    if lod == 2:
        # Clean battered coping ridge prism for LOD2 (compact & watertight).
        c.add_box((0.0, 0.0, body_h + 0.5 * cope_h - 0.01), (L, 0.36, cope_h), "surface:painted/lichen_rock", bevel=0.0, bevel_segs=0, wear=0.75)
    else:
        rng = random.Random(2101)
        # Staggered rubble courses on front & back faces (LOD0: 4x6 stones, LOD1: 3x3 stones).
        n_rows = 4 if lod == 0 else 3
        n_cols = 6 if lod == 0 else 3
        row_h = body_h / n_rows
        for r in range(n_rows):
            z_mid = (r + 0.5) * row_h
            half_w_at_z = 0.5 * (w_bot + (w_top - w_bot) * (z_mid / body_h))
            col_w = L / n_cols
            x_shift = (0.35 * col_w) if (r % 2 == 1) else 0.0
            for sy in (-1.0, 1.0):
                for k in range(n_cols):
                    cx = -0.5 * L + (k + 0.5) * col_w + x_shift * (0.6 if k < n_cols - 1 else -0.4)
                    cx = max(-0.5 * L + 0.14, min(0.5 * L - 0.14, cx))
                    sx = col_w * rng.uniform(0.84, 0.96)
                    sz = row_h * rng.uniform(0.84, 0.96)
                    # Course 2 has slightly projecting through-stones for authentic DSWA construction.
                    sy_t = 0.24 if r == 2 and (k % 2 == 0) else rng.uniform(0.18, 0.22)
                    cy = sy * (half_w_at_z - 0.5 * sy_t + (0.045 if r == 2 and (k % 2 == 0) else 0.02))
                    mat = STONE_MATS[(r * 3 + k + (0 if sy < 0 else 1)) % len(STONE_MATS)]
                    c.add_box(
                        (cx, cy, z_mid),
                        (sx, sy_t, sz),
                        mat,
                        rot_euler=(sy * rng.uniform(-0.04, 0.04), rng.uniform(-0.04, 0.04), rng.uniform(-0.03, 0.03)),
                        bevel=0.014 if lod == 0 else 0.010,
                        bevel_segs=1,
                        wear=0.78,
                    )

        # Row of canted upright "cock-and-hen" coping stones crowning the wall (11 at LOD0, 7 at LOD1).
        n_cope = 11 if lod == 0 else 7
        dx = (L - 0.16) / n_cope
        for k in range(n_cope):
            cx = -0.5 * L + 0.08 + (k + 0.5) * dx
            ch = cope_h * rng.uniform(0.92, 1.04)
            c.add_box(
                (cx, rng.uniform(-0.012, 0.012), body_h + 0.5 * ch - 0.02),
                (dx * 0.86, rng.uniform(0.34, 0.39), ch),
                STONE_MATS[(k + 2) % len(STONE_MATS)],
                rot_euler=(rng.uniform(-0.04, 0.04), math.radians(16.0) + rng.uniform(-0.05, 0.05), rng.uniform(-0.04, 0.04)),
                bevel=0.014 if lod == 0 else 0.010,
                bevel_segs=1,
                wear=0.72,
            )

    c.ground_all(0.0)
    wall_hull = [(x, y, 0.0) for x, y in bot_xy] + [(x, y, body_h + cope_h) for x, y in top_xy]
    return c, [hull_collider_blender(wall_hull)]


# ---------------------------------------------------------------------------
# 2. DRY_STONE_WALL_CORNER — Matching 90 deg L-shaped dry-stone corner with massive quoins
#    Ref: DSWA Handbook — alternating long-and-short dressed corner quoins & corner capstone.
#    Dimensions: 1.50 m x 1.15 m x 1.50 m (matches straight wall cross-section & height).
# ---------------------------------------------------------------------------
def build_dry_stone_wall_corner(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"dry_stone_wall_corner_LOD{lod}", seed=2202)
    arm = 1.50
    w_bot, w_top = 0.54, 0.40
    body_h = 0.90
    cope_h = 0.25
    # Corner outer vertex near (-0.75, -0.75); arm A runs along +X [-0.75..+0.75] at y = -0.48,
    # arm B runs along +Y [-0.75..+0.75] at x = -0.48.
    cy_a = -0.75 + 0.5 * w_bot
    cx_b = -0.75 + 0.5 * w_bot

    # Two battered rubble core wings forming a tight 90 deg L.
    bot_a = [(-0.75, cy_a - 0.5 * w_bot), (0.75, cy_a - 0.5 * w_bot), (0.75, cy_a + 0.5 * w_bot), (-0.75, cy_a + 0.5 * w_bot)]
    top_a = [(-0.75 + 0.07, cy_a - 0.5 * w_top), (0.75, cy_a - 0.5 * w_top), (0.75, cy_a + 0.5 * w_top), (-0.75 + 0.07, cy_a + 0.5 * w_top)]
    bot_b = [(cx_b - 0.5 * w_bot, -0.75), (cx_b + 0.5 * w_bot, -0.75), (cx_b + 0.5 * w_bot, 0.75), (cx_b - 0.5 * w_bot, 0.75)]
    top_b = [(cx_b - 0.5 * w_top, -0.75 + 0.07), (cx_b + 0.5 * w_top, -0.75 + 0.07), (cx_b + 0.5 * w_top, 0.75), (cx_b - 0.5 * w_top, 0.75)]

    c.add_tapered_prism(bot_a, top_a, 0.0, body_h, "surface:painted/slate", bevel=0.014 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.82)
    c.add_tapered_prism(bot_b, top_b, 0.0, body_h, "surface:painted/slate", bevel=0.014 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.82)

    if lod == 2:
        c.add_box((0.0, cy_a, body_h + 0.5 * cope_h - 0.01), (arm - 0.06, 0.36, cope_h), "surface:painted/lichen_rock", bevel=0.0, bevel_segs=0)
        c.add_box((cx_b, 0.0, body_h + 0.5 * cope_h - 0.01), (0.36, arm - 0.06, cope_h), "surface:painted/lichen_rock", bevel=0.0, bevel_segs=0)
    else:
        rng = random.Random(2202)
        # Massive alternating long-and-short corner quoin stones across courses (4 at LOD0, 3 at LOD1).
        n_rows = 4 if lod == 0 else 3
        row_h = body_h / n_rows
        for r in range(n_rows):
            z_mid = (r + 0.5) * row_h
            batter = 0.07 * (z_mid / body_h)
            long_x = 0.58 if (r % 2 == 0) else 0.40
            long_y = 0.40 if (r % 2 == 0) else 0.58
            c.add_box(
                (-0.75 + batter + 0.5 * long_x - 0.015, -0.75 + batter + 0.5 * long_y - 0.015, z_mid),
                (long_x, long_y, row_h * 0.92),
                "surface:painted/granite" if r % 2 == 0 else "surface:painted/lichen_rock",
                bevel=0.016 if lod == 0 else 0.012,
                bevel_segs=1,
                wear=0.72,
            )

        # Coursed rubble stones along both arms (beyond the quoin zone).
        n_seg = 3 if lod == 0 else 2
        for r in range(n_rows):
            z_mid = (r + 0.5) * row_h
            hw = 0.5 * (w_bot + (w_top - w_bot) * (z_mid / body_h))
            for k in range(n_seg):
                t = -0.10 + (k + 0.5) * (0.85 / n_seg)
                mat = STONE_MATS[(r + k) % len(STONE_MATS)]
                # Arm A (+X)
                for sy in (-1.0, 1.0):
                    c.add_box((t, cy_a + sy * (hw - 0.08), z_mid), (0.82 / n_seg, 0.19, row_h * 0.88), mat, bevel=0.012, bevel_segs=1, wear=0.78)
                # Arm B (+Y)
                for sx in (-1.0, 1.0):
                    c.add_box((cx_b + sx * (hw - 0.08), t, z_mid), (0.19, 0.82 / n_seg, row_h * 0.88), mat, bevel=0.012, bevel_segs=1, wear=0.78)

        # Heavy corner capstone + canted coping stones on both wings.
        c.add_box((cx_b + 0.02, cy_a + 0.02, body_h + 0.11), (0.48, 0.48, 0.22), "surface:painted/lichen_rock", bevel=0.018, bevel_segs=1, wear=0.68)
        n_cope = 4 if lod == 0 else 2
        for k in range(n_cope):
            pos = -0.14 + (k + 0.5) * (0.88 / n_cope)
            mat = STONE_MATS[(k + 1) % len(STONE_MATS)]
            c.add_box((pos, cy_a, body_h + 0.11), (0.76 / n_cope, 0.36, 0.23), mat, rot_euler=(0.0, math.radians(15.0), 0.0), bevel=0.012, bevel_segs=1, wear=0.74)
            c.add_box((cx_b, pos, body_h + 0.11), (0.36, 0.76 / n_cope, 0.23), mat, rot_euler=(math.radians(-15.0), 0.0, 0.0), bevel=0.012, bevel_segs=1, wear=0.74)

    c.ground_all(0.0)
    hull_a = [(x, y, 0.0) for x, y in bot_a] + [(x, y, body_h + cope_h) for x, y in top_a]
    hull_b = [(x, y, 0.0) for x, y in bot_b] + [(x, y, body_h + cope_h) for x, y in top_b]
    return c, [hull_collider_blender(hull_a), hull_collider_blender(hull_b)]


# ---------------------------------------------------------------------------
# 3. WINDSWEPT_PINE — Salt-pruned coastal Scots pine bent ~18 deg inland
#    Ref: A. Mitchell, "Trees of Britain & Northern Europe" (Collins, 1974) — coastal Pinus sylvestris.
#    Dimensions: ~3.85 m high x 3.10 m windswept leeward spread x 2.35 m deep.
# ---------------------------------------------------------------------------
def build_windswept_pine(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"windswept_pine_LOD{lod}", seed=2303)
    trunk_sides = 10 if lod == 0 else (7 if lod == 1 else 5)
    flute = 0.09 if lod == 0 else (0.05 if lod == 1 else 0.0)

    # Curved trunk leaning ~18 deg inland (+X) from sturdy grounded root flare.
    trunk_pts = [
        (-0.22, 0.0, 0.02),
        (-0.14, 0.04, 0.58),
        (0.04, 0.08, 1.24),
        (0.28, 0.04, 1.92),
        (0.56, -0.04, 2.58),
        (0.84, -0.06, 3.16),
    ]
    trunk_r = [0.22, 0.175, 0.145, 0.118, 0.090, 0.055]
    if lod == 2:
        trunk_pts = [trunk_pts[0], trunk_pts[2], trunk_pts[4], trunk_pts[5]]
        trunk_r = [trunk_r[0], trunk_r[2], trunk_r[4], trunk_r[5]]
    p_trunk = c.add_tube(trunk_pts, trunk_r, sides=trunk_sides, mat="surface:spar", cap_bevel=0.010, flute_amp=flute, flute_freq=5, wear=0.82, smooth=False)

    # Flared anchoring surface root buttresses (LOD0/1).
    if lod < 2:
        roots = [
            ([(-0.18, 0.02, 0.28), (-0.48, 0.18, 0.10), (-0.74, 0.30, 0.04)], [0.11, 0.075, 0.038]),
            ([(-0.18, -0.02, 0.26), (-0.52, -0.22, 0.09), (-0.78, -0.34, 0.04)], [0.10, 0.070, 0.035]),
            ([(-0.14, 0.06, 0.24), (0.14, 0.34, 0.09), (0.36, 0.52, 0.04)], [0.095, 0.065, 0.032]),
            ([(-0.16, -0.06, 0.22), (0.12, -0.32, 0.08), (0.32, -0.48, 0.04)], [0.090, 0.060, 0.030]),
        ]
        for idx, (rp, rr) in enumerate(roots):
            if lod == 1 and idx >= 2:
                break
            c.add_tube(rp, rr, sides=max(5, trunk_sides - 3), mat="surface:spar", cap_bevel=0.006, wear=0.88, smooth=False)

    # Gnarled wind-flagged horizontal/swept boughs reaching leeward (+X).
    boughs = [
        ([(0.24, 0.04, 1.85), (0.86, 0.42, 2.08), (1.38, 0.62, 2.22)], [0.078, 0.052, 0.028]),
        ([(0.34, 0.01, 2.08), (0.98, -0.46, 2.28), (1.52, -0.68, 2.38)], [0.075, 0.050, 0.026]),
        ([(0.48, -0.02, 2.42), (0.12, 0.48, 2.66), (-0.18, 0.72, 2.74)], [0.065, 0.044, 0.024]),
        ([(0.60, -0.05, 2.66), (1.28, 0.14, 2.86), (1.76, 0.22, 2.94)], [0.068, 0.044, 0.024]),
        ([(0.72, -0.05, 2.94), (0.52, -0.44, 3.16), (0.44, -0.62, 3.24)], [0.055, 0.036, 0.020]),
    ]
    for idx, (bp, br) in enumerate(boughs):
        if lod == 2 and idx >= 2:
            break
        c.add_tube(bp, br, sides=max(4, trunk_sides - 4), mat="surface:spar", cap_bevel=0.005, wear=0.78, smooth=False)

    # Layered wind-sheared angular pine needle canopy pads (flat-bottomed cleaved slabs — ZERO lollipop spheres!).
    n_cl = 10 if lod == 0 else (7 if lod == 1 else 6)
    bev = 0.024 if lod == 0 else (0.018 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0
    wind_tilt = (0.04, 0.16, 0.0)  # wind-flagged upward/leeward shear

    pads = [
        # (center, extents, mat, seed, include_lods)
        ((1.24, 0.56, 2.34), (1.38, 1.05, 0.46), "surface:painted/pine_needle", 311, (0, 1, 2)),
        ((1.42, -0.58, 2.48), (1.46, 1.08, 0.48), "surface:painted/pine_needle", 312, (0, 1, 2)),
        ((0.04, 0.62, 2.84), (1.16, 0.92, 0.44), "surface:painted/pine_needle", 313, (0, 1)),
        ((1.56, 0.18, 3.06), (1.54, 1.18, 0.52), "surface:painted/pine_crown", 314, (0, 1, 2)),
        ((0.76, -0.18, 3.38), (1.48, 1.24, 0.56), "surface:painted/pine_crown", 315, (0, 1, 2)),
        ((0.46, -0.54, 3.22), (1.02, 0.88, 0.42), "surface:painted/pine_needle", 316, (0, 1)),
        ((1.06, 0.06, 3.64), (1.12, 0.96, 0.44), "surface:painted/pine_crown", 317, (0,)),
        ((1.78, -0.12, 2.84), (0.92, 0.78, 0.36), "surface:painted/pine_needle", 318, (0,)),
    ]
    canopy_pts: list[tuple[float, float, float]] = []
    for ctr, ext, mat, sd, lods in pads:
        if lod not in lods:
            continue
        pts = c.add_cleaved_volume(ctr, ext, mat, seed=sd, rot_euler=wind_tilt, n_cleave=n_cl, flat_base_z=None, bevel=bev, bevel_segs=segs, wear=0.72)
        if lod == 0:
            canopy_pts.extend(pts)

    dz = c.ground_all(0.0)
    shift = lambda pts: [(x, y, z + dz) for (x, y, z) in pts]

    colliders: list[dict[str, object]] = []
    if lod == 0:
        colliders.append(hull_collider_blender(_sample_hull_pts(shift([p for p in p_trunk if p[2] <= 1.6]))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift([p for p in p_trunk if p[2] >= 1.3]))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(canopy_pts))))
    return c, colliders


# ---------------------------------------------------------------------------
# 4. COASTAL_GORSE_CLUMP — Low gnarled multi-stemmed maritime gorse/heather scrub clump
#    Ref: Kew Royal Botanic Gardens — wind-pruned maritime Ulex europaeus hummocks.
#    Dimensions: ~1.55 m wide x 0.76 m high x 1.36 m deep.
# ---------------------------------------------------------------------------
def build_coastal_gorse_clump(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"coastal_gorse_clump_LOD{lod}", seed=2404)
    n_cl = 9 if lod == 0 else (7 if lod == 1 else 6)
    bev = 0.018 if lod == 0 else (0.014 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # Gnarled twisted woody basal stems radiating outward beneath the scrub cushions.
    if lod < 2:
        stems = [
            ([(0.0, 0.0, 0.04), (0.28, 0.16, 0.24), (0.52, 0.24, 0.42)], [0.034, 0.024, 0.014]),
            ([(0.0, 0.0, 0.04), (-0.30, 0.18, 0.22), (-0.54, 0.28, 0.36)], [0.032, 0.022, 0.014]),
            ([(0.0, 0.0, 0.04), (0.22, -0.26, 0.20), (0.44, -0.44, 0.34)], [0.030, 0.022, 0.014]),
            ([(0.0, 0.0, 0.04), (-0.26, -0.22, 0.24), (-0.48, -0.36, 0.38)], [0.032, 0.022, 0.014]),
            ([(0.0, 0.0, 0.04), (0.04, 0.06, 0.34), (0.12, 0.02, 0.56)], [0.036, 0.026, 0.016]),
        ]
        for idx, (sp, sr) in enumerate(stems):
            if lod == 1 and idx >= 3:
                break
            c.add_tube(sp, sr, sides=6 if lod == 0 else 4, mat="surface:spar", cap_bevel=0.004, wear=0.86, smooth=False)

    # Low wind-pruned angular gorse foliage cushions + sunlit ochre-yellow gorse blossom tufts.
    tufts = [
        ((0.04, 0.02, 0.36), (1.02, 0.88, 0.68), "surface:painted/gorse_green", 411, (0.06, 0.14, 0.10), (0, 1, 2)),
        ((0.46, 0.18, 0.28), (0.76, 0.66, 0.52), "surface:painted/gorse_green", 412, (-0.08, 0.18, 0.45), (0, 1, 2)),
        ((-0.44, 0.14, 0.26), (0.78, 0.64, 0.48), "surface:painted/gorse_green", 413, (0.05, -0.10, -0.35), (0, 1, 2)),
        ((0.28, -0.34, 0.22), (0.68, 0.58, 0.44), "surface:painted/gorse_green", 414, (-0.04, 0.12, 0.80), (0, 1)),
        ((-0.34, -0.28, 0.24), (0.66, 0.56, 0.46), "surface:painted/gorse_green", 415, (0.08, 0.08, -0.60), (0, 1)),
        # Golden coastal gorse blossom clusters on upper ridges (classic Atlantic headland detail).
        ((0.14, 0.08, 0.64), (0.42, 0.36, 0.24), "surface:painted/gorse_bloom", 416, (0.04, 0.16, 0.20), (0, 1)),
        ((0.52, 0.22, 0.48), (0.34, 0.28, 0.20), "surface:painted/gorse_bloom", 417, (-0.06, 0.14, 0.60), (0,)),
        ((-0.38, 0.16, 0.46), (0.36, 0.30, 0.20), "surface:painted/gorse_bloom", 418, (0.06, -0.08, -0.40), (0,)),
    ]
    pts_left, pts_right = [], []
    for ctr, ext, mat, sd, rot, lods in tufts:
        if lod not in lods:
            continue
        pts = c.add_cleaved_volume(ctr, ext, mat, seed=sd, rot_euler=rot, n_cleave=n_cl, flat_base_z=0.02, bevel=bev, bevel_segs=segs, wear=0.76)
        if lod == 0:
            (pts_left if ctr[0] <= 0.0 else pts_right).extend(pts)

    dz = c.ground_all(0.0)
    shift = lambda pts: [(x, y, z + dz) for (x, y, z) in pts]
    colliders = []
    if lod == 0:
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(pts_left))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(pts_right))))
    return c, colliders


# ---------------------------------------------------------------------------
# 5. WOODPILE_SHELTER — Stacked split oak firewood logs under a pitched rough-timber lean-to
#    Ref: MERL / Weald & Downland vernacular farmyard firewood lean-to.
#    Dimensions: 1.82 m wide x 1.46 m high x 0.86 m deep.
# ---------------------------------------------------------------------------
def build_woodpile_shelter(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"woodpile_shelter_LOD{lod}", seed=2505)
    bay_w = 1.62
    depth = 0.68
    front_h = 1.38
    rear_h = 1.12
    bev = 0.007 if lod == 0 else (0.005 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # Ground-contact tarred skids lifting firewood off damp earth.
    for sy in (-0.22, 0.22):
        c.add_box((0.0, sy, 0.045), (bay_w + 0.08, 0.085, 0.090), "surface:tarred", bevel=bev, bevel_segs=segs, wear=0.90)

    # Four oak corner posts (taller at front -Y, shorter at rear +Y for rearward rain runoff).
    for sx in (-0.5 * bay_w, 0.5 * bay_w):
        c.add_box((sx, -0.5 * depth, 0.5 * front_h), (0.095, 0.095, front_h), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.72)
        c.add_box((sx, 0.5 * depth, 0.5 * rear_h), (0.095, 0.095, rear_h), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.72)
        if lod < 2:
            # Side retaining horizontal rails & diagonal brace holding the stacked logs.
            for rz in (0.36, 0.72):
                c.add_box((sx, 0.0, rz), (0.036, depth, 0.095), "surface:deck", bevel=0.004, bevel_segs=1, wear=0.78)
            c.add_beam((sx, -0.5 * depth, front_h - 0.04), (sx, 0.5 * depth, rear_h - 0.04), 0.072, 0.082, "surface:spar", up_hint=(1.0, 0.0, 0.0), bevel=0.005, bevel_segs=1)

    # Top horizontal purlins supporting pitched roof boards.
    if lod < 2:
        c.add_box((0.0, -0.5 * depth, front_h - 0.04), (bay_w + 0.14, 0.078, 0.078), "surface:spar", bevel=0.005, bevel_segs=1)
        c.add_box((0.0, 0.5 * depth, rear_h - 0.04), (bay_w + 0.14, 0.078, 0.078), "surface:spar", bevel=0.005, bevel_segs=1)

    # Pitched lean-to roof sloping downward from front (-Y, z=1.42) to rear (+Y, z=1.14).
    pitch = math.atan2(front_h - rear_h, depth)  # ~21 deg; rotate -pitch around +X so +Y slopes DOWN!
    roof_len = math.hypot(depth + 0.24, (front_h - rear_h) * 1.25)
    roof_z = 0.5 * (front_h + rear_h) + 0.04
    if lod == 0:
        n_boards = 5
        bw = (bay_w + 0.26) / n_boards
        for k in range(n_boards):
            bx = -0.5 * (bay_w + 0.26) + (k + 0.5) * bw
            c.add_box((bx, 0.0, roof_z), (bw - 0.008, roof_len, 0.028), "surface:deck", rot_euler=(-pitch, 0.0, 0.0), bevel=0.005, bevel_segs=1, wear=0.78, board_id=0.14 * k)
        # Tarred front eave fascia strip.
        c.add_box((0.0, -0.5 * depth - 0.11, front_h + 0.06), (bay_w + 0.28, 0.032, 0.068), "surface:tarred", bevel=0.004, bevel_segs=1, wear=0.85)
    else:
        c.add_box((0.0, 0.0, roof_z), (bay_w + 0.24, roof_len, 0.036), "surface:deck", rot_euler=(-pitch, 0.0, 0.0), bevel=bev, bevel_segs=segs, wear=0.78)

    # Tiered split & round oak firewood logs stacked neatly off the ground on the skids.
    rng = random.Random(2505)
    if lod == 0:
        rows = 5
        cols = 8
        log_r = 0.088
        for r in range(rows):
            lz = 0.165 + r * 0.162
            n_c = cols if (r % 2 == 0) else (cols - 1)
            for k in range(n_c):
                lx = -0.66 + (k + (0.0 if r % 2 == 0 else 0.5)) * (1.32 / (cols - 1))
                ly0 = -0.26 + rng.uniform(-0.04, 0.03)
                ly1 = 0.26 + rng.uniform(-0.03, 0.04)
                rad = log_r * rng.uniform(0.84, 1.04)
                mat = "surface:deck" if (r + k) % 3 == 0 else "surface:spar"
                c.add_cylinder((lx, ly0, lz), (lx, ly1, lz), rad, rad * rng.uniform(0.92, 1.04), sides=6, mat=mat, cap_bevel=0.008, wear=0.82)
    elif lod == 1:
        # 5 horizontal tiered log-stack slabs for clean LOD1 silhouette.
        for r in range(5):
            lz = 0.17 + r * 0.162
            c.add_box((0.0, 0.0, lz), (bay_w - 0.14, 0.54, 0.145), "surface:spar" if r % 2 else "surface:deck", bevel=0.012, bevel_segs=1, wear=0.82)
    else:
        c.add_box((0.0, 0.0, 0.50), (bay_w - 0.12, 0.54, 0.80), "surface:spar", bevel=0.0, bevel_segs=0, wear=0.82)

    c.ground_all(0.0)
    roof_pts = [
        (-0.92, -0.46, front_h + 0.09), (0.92, -0.46, front_h + 0.09),
        (-0.92, -0.46, front_h - 0.02), (0.92, -0.46, front_h - 0.02),
        (-0.92, 0.46, rear_h + 0.05), (0.92, 0.46, rear_h + 0.05),
        (-0.92, 0.46, rear_h - 0.05), (0.92, 0.46, rear_h - 0.05),
    ]
    colliders = [
        box_collider_blender((-0.86, -0.38, 0.0), (0.86, 0.38, 0.96)),
        box_collider_blender((-0.86, -0.39, 0.96), (-0.75, 0.39, front_h)),
        box_collider_blender((0.75, -0.39, 0.96), (0.86, 0.39, front_h)),
        hull_collider_blender(roof_pts),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 6. VILLAGE_SIGNPOST — Weathered square oak crossroads post with iron base & 2 fingerboards
#    Ref: Historic England 18th-19th c. Turnpike & Parish timber fingerposts.
#    Dimensions: ~0.96 m wide x 2.32 m high x 0.86 m deep.
# ---------------------------------------------------------------------------
def build_village_signpost(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"village_signpost_LOD{lod}", seed=2606)
    post_w = 0.135
    post_h = 2.24
    bev = 0.010 if lod == 0 else (0.007 if lod == 1 else 0.0)
    segs = 2 if lod == 0 else (1 if lod == 1 else 0)

    # Dressed granite plinth stone anchoring the post at z = 0.0.
    c.add_box((0.0, 0.0, 0.085), (0.38, 0.38, 0.17), "surface:painted/granite", bevel=0.016 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.78)

    # Tall square stop-chamfered oak post + pyramid finial cap (total 2.32 m).
    c.add_box((0.0, 0.0, 0.15 + 0.5 * (post_h - 0.15)), (post_w, post_w, post_h - 0.15), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.68)
    if lod < 2:
        c.add_box((0.0, 0.0, post_h - 0.02), (post_w + 0.036, post_w + 0.036, 0.042), "surface:spar", bevel=0.006, bevel_segs=1, wear=0.65)
        c.add_lathe((0.0, 0.0, post_h), (0.0, 0.0, 1.0), [(0.0, post_w * 0.72), (0.014, post_w * 0.72), (0.085, 0.016)], sides=4, mat="surface:spar", wear=0.62, phase_rad=math.pi / 4.0)
        # Forged iron vertical base anchor straps & through-bolts securing post to stone plinth.
        for sx in (-1.0, 1.0):
            c.add_box((sx * (0.5 * post_w + 0.010), 0.0, 0.32), (0.016, 0.052, 0.42), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.75)
        if lod == 0:
            for bz in (0.24, 0.42):
                c.add_cylinder((-0.095, 0.0, bz), (0.095, 0.0, bz), 0.010, 0.010, sides=6, mat="surface:iron", cap_bevel=0.002)

    # Helper for a traditional pointed directional fingerboard with framed painted face & iron collar.
    def add_fingerboard(z_pos: float, yaw_rad: float, board_len: float) -> None:
        cy_c = math.cos(yaw_rad)
        sy_c = math.sin(yaw_rad)
        # Main oak board body + pointed arrow tip (built as two overlapping beveled boxes / rotated prism).
        mid_r = 0.5 * board_len + 0.04
        c.add_box(
            (mid_r * cy_c, mid_r * sy_c, z_pos),
            (board_len, 0.034, 0.165),
            "surface:painted/sign_cream",
            rot_euler=(0.0, 0.0, yaw_rad),
            bevel=0.006 if lod < 2 else 0.0,
            bevel_segs=1 if lod < 2 else 0,
            wear=0.62,
        )
        # Pointed chevron arrow head at outer tip.
        tip_r = board_len + 0.04
        c.add_box(
            (tip_r * cy_c, tip_r * sy_c, z_pos),
            (0.118, 0.032, 0.118),
            "surface:painted/sign_cream",
            rot_euler=(0.0, math.pi / 4.0, yaw_rad),
            bevel=0.005 if lod < 2 else 0.0,
            bevel_segs=1 if lod < 2 else 0,
            wear=0.62,
        )
        if lod < 2:
            # Top & bottom weathered oak trim moldings + forged iron post collar strap.
            for oz in (-0.088, 0.088):
                c.add_box(
                    (mid_r * cy_c, mid_r * sy_c, z_pos + oz),
                    (board_len + 0.02, 0.044, 0.024),
                    "surface:spar",
                    rot_euler=(0.0, 0.0, yaw_rad),
                    bevel=0.004,
                    bevel_segs=1,
                    wear=0.70,
                )
            c.add_box((0.0, 0.0, z_pos), (post_w + 0.024, post_w + 0.024, 0.046), "surface:iron", bevel=0.004, bevel_segs=1, wear=0.72)

    add_fingerboard(z_pos=2.00, yaw_rad=0.0, board_len=0.74)
    add_fingerboard(z_pos=1.78, yaw_rad=math.radians(-105.0), board_len=0.70)

    c.ground_all(0.0)
    colliders = [
        box_collider_blender((-0.19, -0.19, 0.0), (0.19, 0.19, 0.17)),
        box_collider_blender((-0.08, -0.08, 0.17), (0.08, 0.08, 2.32)),
        box_collider_blender((0.04, -0.04, 1.90), (0.86, 0.04, 2.10)),
        box_collider_blender((-0.26, -0.82, 1.68), (0.04, -0.04, 1.88)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 7. TIMBER_FOOTBRIDGE — Rough-hewn arched twin-stringer wooden plank footbridge with handrail
#    Ref: Countryside Commission / Historic England rural stream wooden footbridges.
#    Dimensions: 3.24 m span x 1.22 m wide x 1.06 m high.
# ---------------------------------------------------------------------------
def build_timber_footbridge(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"timber_footbridge_LOD{lod}", seed=2707)
    span = 3.20
    deck_w = 1.12
    arch_rise = 0.22
    base_deck_z = 0.10
    bev = 0.008 if lod == 0 else (0.006 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    def arch_z(x: float) -> float:
        u = max(-1.0, min(1.0, x / (0.5 * span)))
        return base_deck_z + arch_rise * (1.0 - u * u)

    def arch_pitch(x: float) -> float:
        # Derivative dz/dx = -2 * arch_rise * x / (0.5 * span)^2; rot_y = -atan(dz/dx).
        dz_dx = -2.0 * arch_rise * x / ((0.5 * span) ** 2)
        return -math.atan(dz_dx)

    # Twin dressed granite abutment sills grounding both ends of the bridge at z = 0.0.
    for sx in (-0.5 * span + 0.08, 0.5 * span - 0.08):
        c.add_box((sx, 0.0, 0.055), (0.28, deck_w + 0.14, 0.11), "surface:painted/granite", bevel=0.014 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.82)

    # Twin heavy cambered arched oak bearer stringers.
    n_arc = 10 if lod == 0 else (6 if lod == 1 else 4)
    for sy in (-0.42, 0.42):
        pts = [(-0.5 * span + span * i / n_arc, sy, arch_z(-0.5 * span + span * i / n_arc) - 0.045) for i in range(n_arc + 1)]
        c.add_swept_beam(pts, width=0.14, height=0.16, mat="surface:spar", bevel=0.008 if lod < 2 else 0.0, wear=0.78)

    # Transverse beveled oak deck planks following the arch curve.
    n_planks = 13 if lod == 0 else (7 if lod == 1 else 3)
    step = (span - 0.14) / n_planks
    for k in range(n_planks):
        px = -0.5 * (span - 0.14) + (k + 0.5) * step
        c.add_box(
            (px, 0.0, arch_z(px) + 0.055),
            (step - (0.012 if lod < 2 else 0.0), deck_w, 0.044),
            "surface:deck",
            rot_euler=(0.0, arch_pitch(px), 0.0),
            bevel=0.006 if lod == 0 else (0.004 if lod == 1 else 0.0),
            bevel_segs=segs,
            wear=0.80,
            board_id=0.07 * k,
        )

    # Low rustic oak handrail posts (3 pairs: ends + center), knee braces, top & mid rails.
    post_xs = (-1.34, 0.0, 1.34) if lod < 2 else (-1.34, 1.34)
    rail_h = 0.72  # 0.72 m above deck crown -> ~1.06 m total height
    for sy in (-1.0, 1.0):
        ry = sy * (0.5 * deck_w + 0.01)
        for px in post_xs:
            pz0 = arch_z(px) - 0.02
            c.add_box((px, ry, pz0 + 0.5 * rail_h), (0.095, 0.095, rail_h), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.72)
            if lod == 0:
                # Iron bolt bosses securing post to stringer.
                c.add_cylinder((px, ry - sy * 0.09, pz0 + 0.02), (px, ry + sy * 0.07, pz0 + 0.02), 0.012, 0.012, sides=6, mat="surface:iron", cap_bevel=0.002)
        # Cambered top handrail & mid guard rail following the arch curve.
        top_pts = [(x, ry, arch_z(x) + rail_h) for x in (-1.42, -0.71, 0.0, 0.71, 1.42)]
        if lod == 2:
            top_pts = [top_pts[0], top_pts[2], top_pts[4]]
        c.add_swept_beam(top_pts, width=0.088, height=0.062, mat="surface:spar", bevel=0.008 if lod < 2 else 0.0, wear=0.60)
        if lod < 2:
            mid_pts = [(x, ry, arch_z(x) + 0.42 * rail_h) for x in (-1.34, 0.0, 1.34)]
            c.add_swept_beam(mid_pts, width=0.048, height=0.064, mat="surface:deck", bevel=0.005, wear=0.72)

    c.ground_all(0.0)
    # 7 walkable/solid convex colliders: 3 arched deck slabs + 2 handrails + 2 granite sills.
    def deck_hull(x0: float, x1: float) -> dict[str, object]:
        pts = []
        for x in (x0, x1):
            z_top = arch_z(x) + 0.08
            z_bot = max(0.0, arch_z(x) - 0.12)
            for y in (-0.5 * deck_w, 0.5 * deck_w):
                pts.append((x, y, z_bot))
                pts.append((x, y, z_top))
        return hull_collider_blender(pts)

    colliders = [
        deck_hull(-1.60, -0.53),
        deck_hull(-0.53, 0.53),
        deck_hull(0.53, 1.60),
        box_collider_blender((-1.42, -0.62, 0.16), (1.42, -0.50, 1.06)),
        box_collider_blender((-1.42, 0.50, 0.16), (1.42, 0.62, 1.06)),
        box_collider_blender((-1.66, -0.63, 0.0), (-1.38, 0.63, 0.12)),
        box_collider_blender((1.38, -0.63, 0.0), (1.66, 0.63, 0.12)),
    ]
    return c, colliders


PROP_BUILDERS: dict[str, Callable[[int], tuple[SolidCollector, list[dict[str, object]]]]] = {
    "dry_stone_wall_straight": build_dry_stone_wall_straight,
    "dry_stone_wall_corner": build_dry_stone_wall_corner,
    "windswept_pine": build_windswept_pine,
    "coastal_gorse_clump": build_coastal_gorse_clump,
    "woodpile_shelter": build_woodpile_shelter,
    "village_signpost": build_village_signpost,
    "timber_footbridge": build_timber_footbridge,
}
