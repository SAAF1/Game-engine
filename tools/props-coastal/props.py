"""Procedural builders for the 7 Coastal Strata & Harbor Kit props (tools/props-coastal).

All 7 props are built in headless Blender (`bpy==5.3.1`, CPU only) with real-world dimensions in metres,
beveled/fractured watertight closed manifold solids, shared `assets/surfaces/*.surface.json` materials,
3 LODs (`<= 6,000`, `<= 1,500`, `<= 300` tris), and `1..=12` non-degenerate convex collision pieces each.

Authoring convention (Blender Z-up): +Z up, ground at z = 0.0, -Y forward, +X right.
"""

from __future__ import annotations

import math
from typing import Callable, Sequence

from geom import (
    SolidCollector,
    box_collider_blender,
    hull_collider_blender,
)

PROP_NAMES: tuple[str, ...] = (
    "strata_outcrop_a",
    "strata_outcrop_b",
    "shore_boulder_cluster",
    "pier_piling_bent",
    "lobster_creel",
    "driftwood_log",
    "stone_cairn_marker",
)


def _sample_hull_pts(coords: Sequence[tuple[float, float, float]], max_pts: int = 16) -> list[tuple[float, float, float]]:
    """Deterministically subsample extreme/representative 3D points for a compact convex hull collider."""
    if len(coords) <= max_pts:
        return list(coords)
    # Pick extremal vertices along 14 canonical directions (axes + cube diagonals) for tight convex hull.
    dirs = [
        (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1),
        (1, 1, 1), (-1, 1, 1), (1, -1, 1), (-1, -1, 1),
        (1, 1, -1), (-1, 1, -1), (1, -1, -1), (-1, -1, -1),
    ]
    chosen: list[tuple[float, float, float]] = []
    seen: set[tuple[float, float, float]] = set()
    for dx, dy, dz in dirs:
        best = max(coords, key=lambda p: p[0] * dx + p[1] * dy + p[2] * dz)
        if best not in seen:
            seen.add(best)
            chosen.append(best)
    return chosen


# ---------------------------------------------------------------------------
# 1. STRATA_OUTCROP_A — Layered angular northern coastal granite/slate rock outcrop
#    Ref: British Geological Survey (BGS), "Coastal Geomorphology of Great Britain"
#    (May & Hansom, 2003) — dipping Palaeozoic foreshore ledges (18 deg dip).
#    Dimensions: ~3.2 m wide x 1.4 m high x 2.1 m deep.
# ---------------------------------------------------------------------------
def build_strata_outcrop_a(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"strata_outcrop_a_LOD{lod}", seed=1101)
    dip = (0.08, 0.31, 0.05)  # shared ~18 deg geological strata dip
    n_cl = 12 if lod == 0 else (8 if lod == 1 else 6)
    bev = 0.022 if lod == 0 else (0.018 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # Stepped interlocked strata slabs (broad slate bench -> fractured granite mid -> pale lichen crest + talus skirt).
    slabs = [
        # (center, extents, mat, seed, dip_offset, include_lods)
        ((-0.30, 0.05, 0.34), (2.75, 1.85, 0.88), "surface:painted/slate", 111, (0.0, 0.0, 0.0), (0, 1, 2)),
        ((0.45, -0.10, 0.68), (2.05, 1.45, 0.92), "surface:painted/granite", 112, (0.02, -0.02, 0.04), (0, 1, 2)),
        ((0.78, 0.14, 1.06), (1.42, 1.08, 0.72), "surface:painted/lichen_rock", 113, (-0.02, 0.03, -0.03), (0, 1, 2)),
        ((-1.12, -0.22, 0.24), (1.18, 0.96, 0.56), "surface:painted/granite", 114, (0.04, 0.02, 0.12), (0, 1)),
        ((0.12, 0.68, 0.26), (1.28, 0.82, 0.58), "surface:painted/slate", 115, (-0.04, 0.04, -0.08), (0, 1)),
        ((1.22, -0.44, 0.30), (0.92, 0.78, 0.64), "surface:painted/slate", 116, (0.03, -0.05, 0.10), (0,)),
        ((-0.42, -0.62, 0.20), (1.06, 0.74, 0.44), "surface:painted/lichen_rock", 117, (0.02, 0.04, -0.14), (0,)),
        ((0.26, -0.42, 0.52), (0.94, 0.66, 0.52), "surface:painted/granite", 118, (-0.03, 0.01, 0.08), (0,)),
    ]

    colliders: list[dict[str, object]] = []
    for idx, (ctr, ext, mat, sd, doff, lods) in enumerate(slabs):
        if lod not in lods:
            continue
        d = (dip[0] + doff[0], dip[1] + doff[1], dip[2] + doff[2])
        pts = c.add_fractured_rock(ctr, ext, mat, seed=sd, dip_euler=d, n_cleave=n_cl, flat_base_z=0.0, bevel=bev, bevel_segs=segs, wear=0.75)
        if lod == 0 and idx < 4:
            colliders.append(hull_collider_blender(_sample_hull_pts(pts)))

    c.ground_all(0.0)
    return c, colliders


# ---------------------------------------------------------------------------
# 2. STRATA_OUTCROP_B — Tall jagged coastal cliff boulder with weathered stratification planes
#    Ref: BGS "North Atlantic Rocky Shorelines" — steeply jointed coastal headland buttress.
#    Dimensions: ~2.4 m wide x 1.9 m high x 1.85 m deep.
# ---------------------------------------------------------------------------
def build_strata_outcrop_b(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"strata_outcrop_b_LOD{lod}", seed=1202)
    dip = (-0.10, -0.40, 0.08)  # steeper ~23 deg fractured cliff dip
    n_cl = 12 if lod == 0 else (8 if lod == 1 else 6)
    bev = 0.024 if lod == 0 else (0.018 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    blocks = [
        # Broad base plinth, tall central granite spire, sheared shoulder shelf, side buttresses.
        ((0.0, 0.0, 0.42), (2.25, 1.78, 1.05), "surface:painted/slate", 211, (0.0, 0.0, 0.0), (0, 1, 2)),
        ((-0.22, 0.06, 1.08), (1.58, 1.32, 1.62), "surface:painted/granite", 212, (0.03, 0.04, -0.05), (0, 1, 2)),
        ((-0.34, -0.04, 1.56), (0.98, 0.88, 0.86), "surface:painted/lichen_rock", 213, (-0.02, -0.03, 0.06), (0, 1, 2)),
        ((0.68, -0.28, 0.68), (1.16, 0.98, 1.24), "surface:painted/granite", 214, (0.05, 0.06, 0.14), (0, 1)),
        ((0.76, 0.42, 0.34), (0.96, 0.82, 0.72), "surface:painted/slate", 215, (-0.04, -0.02, -0.10), (0,)),
        ((-0.78, -0.48, 0.36), (0.92, 0.76, 0.78), "surface:painted/slate", 216, (0.04, -0.05, 0.12), (0,)),
    ]

    colliders: list[dict[str, object]] = []
    for idx, (ctr, ext, mat, sd, doff, lods) in enumerate(blocks):
        if lod not in lods:
            continue
        d = (dip[0] + doff[0], dip[1] + doff[1], dip[2] + doff[2])
        pts = c.add_fractured_rock(ctr, ext, mat, seed=sd, dip_euler=d, n_cleave=n_cl, flat_base_z=0.0, bevel=bev, bevel_segs=segs, wear=0.78)
        if lod == 0 and idx < 4:
            colliders.append(hull_collider_blender(_sample_hull_pts(pts)))

    c.ground_all(0.0)
    return c, colliders


# ---------------------------------------------------------------------------
# 3. SHORE_BOULDER_CLUSTER — Three interlocked sea-worn tidal boulders bedded in shingle
#    Ref: BGS "Shingle & Rocky Foreshores" — sub-angular wave-abraded littoral boulders.
#    Dimensions: ~2.8 m wide x 0.94 m high x 1.75 m deep.
# ---------------------------------------------------------------------------
def build_shore_boulder_cluster(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"shore_boulder_cluster_LOD{lod}", seed=1303)
    n_cl = 11 if lod == 0 else (8 if lod == 1 else 6)
    bev = 0.028 if lod == 0 else (0.020 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    boulders = [
        # Three primary interlocked boulders (flat-bedded into shingle at z = 0.0).
        ((-0.52, 0.08, 0.36), (1.58, 1.38, 1.12), "surface:painted/granite", 311, (0.14, 0.20, 0.18), (0, 1, 2)),
        ((0.66, -0.16, 0.28), (1.28, 1.06, 0.88), "surface:painted/slate", 312, (-0.16, 0.24, -0.35), (0, 1, 2)),
        ((0.12, 0.46, 0.19), (1.02, 0.84, 0.62), "surface:painted/lichen_rock", 313, (0.10, -0.18, 0.42), (0, 1, 2)),
        # Smaller wedged beach cobbles tucked into crevices at LOD0/1.
        ((-1.18, -0.34, 0.14), (0.64, 0.56, 0.42), "surface:painted/slate", 314, (0.22, -0.12, 0.60), (0, 1)),
        ((1.24, 0.26, 0.12), (0.58, 0.48, 0.38), "surface:painted/granite", 315, (-0.14, 0.28, -0.50), (0, 1)),
        ((-0.08, -0.58, 0.11), (0.62, 0.46, 0.34), "surface:painted/slate", 316, (0.08, 0.16, 0.25), (0,)),
    ]

    colliders: list[dict[str, object]] = []
    for idx, (ctr, ext, mat, sd, dip, lods) in enumerate(boulders):
        if lod not in lods:
            continue
        pts = c.add_fractured_rock(ctr, ext, mat, seed=sd, dip_euler=dip, n_cleave=n_cl, flat_base_z=0.0, bevel=bev, bevel_segs=segs, wear=0.80)
        if lod == 0 and idx < 3:
            colliders.append(hull_collider_blender(_sample_hull_pts(pts)))

    c.ground_all(0.0)
    return c, colliders


# ---------------------------------------------------------------------------
# 4. PIER_PILING_BENT — Heavy weathered oak wharf piling pair, cross-braces & bolted cap beam
#    Ref: Maritime Archaeology Trust / 18th-19th c. British timber jetty & wharf bents.
#    Dimensions: 2.64 m wide x 2.42 m high x 0.58 m deep.
# ---------------------------------------------------------------------------
def build_pier_piling_bent(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"pier_piling_bent_LOD{lod}", seed=1404)
    pile_x = 0.96
    pile_h = 2.18
    cap_z = 2.28
    sides = 12 if lod == 0 else (8 if lod == 1 else 6)
    bev = 0.010 if lod == 0 else (0.008 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # Twin tapered heavy oak pilings with tarred intertidal lower zones and iron anti-split bands.
    for sx in (-pile_x, pile_x):
        c.add_cylinder((sx, 0.0, 0.0), (sx, 0.0, pile_h), 0.162, 0.146, sides=sides, mat="surface:spar", cap_bevel=0.010 if lod < 2 else 0.0, wear=0.75)
        if lod < 2:
            # Tarred marine-growth intertidal sleeve (0.0 -> 0.92 m).
            c.add_cylinder((sx, 0.0, 0.0), (sx, 0.0, 0.92), 0.168, 0.160, sides=sides, mat="surface:tarred", cap_bevel=0.006, wear=0.92)
            # Forged iron anti-split hoop near pile head.
            c.add_lathe(
                (sx, 0.0, pile_h - 0.16),
                (0.0, 0.0, 1.0),
                [(0.0, 0.148), (0.004, 0.155), (0.056, 0.155), (0.060, 0.148)],
                sides=sides,
                mat="surface:iron",
                wear=0.75,
            )

    # Heavy chamfered horizontal wharf cap beam spanning both pilings.
    c.add_box((0.0, 0.0, cap_z), (2.64, 0.30, 0.26), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.72)

    # Twin transverse deck stringer stubs resting atop the cap beam (LOD0/1) — total height 2.42 m.
    if lod < 2:
        for sx in (-pile_x, pile_x):
            c.add_box((sx, 0.0, cap_z + 0.14), (0.18, 0.56, 0.14), "surface:deck", bevel=0.008, bevel_segs=1, wear=0.70)

    # Heavy horizontal mid-girt ledger & crossed diagonal timber X-braces.
    c.add_box((0.0, -0.175, 1.16), (2.28, 0.085, 0.18), "surface:deck", bevel=bev, bevel_segs=segs, wear=0.78)
    c.add_beam(
        (-pile_x - 0.06, 0.175, 0.42),
        (pile_x + 0.06, 0.175, 2.02),
        width=0.175,
        thickness=0.078,
        mat="surface:deck",
        up_hint=(0.0, 1.0, 0.0),
        bevel=bev,
        bevel_segs=segs,
        wear=0.76,
    )
    c.add_beam(
        (pile_x + 0.06, -0.175, 0.42),
        (-pile_x - 0.06, -0.175, 2.02),
        width=0.175,
        thickness=0.078,
        mat="surface:deck",
        up_hint=(0.0, 1.0, 0.0),
        bevel=bev,
        bevel_segs=segs,
        wear=0.76,
    )

    # Forged iron cap straps, through-bolts, and square washers at LOD0.
    if lod == 0:
        for sx in (-pile_x, pile_x):
            for sy in (-0.156, 0.156):
                c.add_box((sx, sy, 2.08), (0.065, 0.018, 0.44), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.78)
            for bz in (0.48, 1.16, 1.96, 2.28):
                c.add_box((sx, -0.228, bz), (0.056, 0.016, 0.056), "surface:iron", bevel=0.003, bevel_segs=1)
                c.add_box((sx, 0.228, bz), (0.056, 0.016, 0.056), "surface:iron", bevel=0.003, bevel_segs=1)
                c.add_cylinder((sx, -0.248, bz), (sx, 0.248, bz), 0.014, 0.014, sides=6, mat="surface:iron", cap_bevel=0.002)
        # Center X-brace intersection bolt.
        c.add_cylinder((0.0, -0.23, 1.22), (0.0, 0.23, 1.22), 0.016, 0.016, sides=6, mat="surface:iron", cap_bevel=0.002)

    colliders = [
        box_collider_blender((-pile_x - 0.17, -0.17, 0.0), (-pile_x + 0.17, 0.17, pile_h)),
        box_collider_blender((pile_x - 0.17, -0.17, 0.0), (pile_x + 0.17, 0.17, pile_h)),
        box_collider_blender((-1.32, -0.28, cap_z - 0.13), (1.32, 0.28, cap_z + 0.21)),
        box_collider_blender((-pile_x - 0.06, -0.22, 0.42), (pile_x + 0.06, 0.22, 2.04)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 5. LOBSTER_CREEL — Circa-1800 East Coast arched slatted wooden lobster/crab creel trap
#    Ref: E.J. March, "Inshore Craft of Britain" (1970); Scottish Fisheries Museum (Anstruther).
#    Dimensions: 0.76 m long x 0.48 m wide x 0.38 m high.
# ---------------------------------------------------------------------------
def build_lobster_creel(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"lobster_creel_LOD{lod}", seed=1505)
    L = 0.76
    W = 0.48
    H = 0.38
    base_z = 0.032
    bev = 0.005 if lod == 0 else (0.004 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # 1. Heavy beveled oak perimeter base rails + slatted floor boards + stone/iron ballast.
    for sy in (-0.5 * W + 0.028, 0.5 * W - 0.028):
        c.add_box((0.0, sy, 0.5 * base_z), (L, 0.056, base_z), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.82)
    for sx in (-0.5 * L + 0.028, 0.5 * L - 0.028):
        c.add_box((sx, 0.0, 0.5 * base_z), (0.056, W - 0.09, base_z), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.82)

    if lod < 2:
        # Slatted timber base floor + two dark slate ballast stones wedged inside the floor.
        n_floor = 5 if lod == 0 else 3
        for k in range(n_floor):
            fy = -0.15 + (0.30 * k) / max(1, n_floor - 1)
            c.add_box((0.0, fy, base_z + 0.008), (L - 0.06, 0.044, 0.016), "surface:deck", bevel=0.003, bevel_segs=1, wear=0.85, board_id=0.15 * k)
        for sx in (-0.18, 0.18):
            c.add_box((sx, 0.0, base_z + 0.026), (0.12, 0.24, 0.032), "surface:painted/slate", bevel=0.006, bevel_segs=1, wear=0.88)
    else:
        c.add_box((0.0, 0.0, base_z + 0.009), (L - 0.04, W - 0.06, 0.018), "surface:deck", bevel=0.0, bevel_segs=0, wear=0.85)

    # Arch profile helper: y in [-W/2, +W/2], z rises from base_z to H in a classic D-arch.
    def arch_pt(x_val: float, theta: float, r_scale: float = 1.0) -> tuple[float, float, float]:
        # theta in [0, pi]: 0 = +Y side, pi/2 = top crown, pi = -Y side.
        ry = (0.5 * W - 0.024) * r_scale
        rz = (H - base_z - 0.016) * r_scale
        return (x_val, math.cos(theta) * ry, base_z + math.sin(theta) * rz)

    # 2. Three steamed-oak arched bows (ends + center).
    bow_xs = (-0.5 * L + 0.034, 0.0, 0.5 * L - 0.034)
    n_arc = 10 if lod == 0 else (6 if lod == 1 else 4)
    for bx in bow_xs:
        pts = [arch_pt(bx, math.pi * k / n_arc) for k in range(n_arc + 1)]
        c.add_tube(pts, radii=0.014 if lod < 2 else 0.016, sides=6 if lod == 0 else 4, mat="surface:spar", closed_loop=False, cap_bevel=0.003, wear=0.72)

    # 3. Longitudinal beveled wooden laths spanning across the three bows.
    n_slats = 9 if lod == 0 else (5 if lod == 1 else 3)
    for k in range(n_slats):
        th = math.pi * (k + 0.5) / n_slats
        _, py, pz = arch_pt(0.0, th, r_scale=1.02)
        rot_x = th - 0.5 * math.pi  # tangent alignment along arch
        c.add_box(
            (0.0, py, pz),
            (L - 0.02, 0.034 if lod < 2 else 0.055, 0.014 if lod < 2 else 0.016),
            "surface:deck",
            rot_euler=(rot_x, 0.0, 0.0),
            bevel=0.003 if lod == 0 else 0.0,
            bevel_segs=1 if lod == 0 else 0,
            wear=0.76,
            board_id=0.09 * k,
        )

    # 4. Woven rope end-rings, twin recessed conical funnel throats, and top hauling bridle rope (LOD0/1).
    if lod < 2:
        for sx in (-1.0, 1.0):
            # Inward-tapering funnel entrance ring at both ends of the creel.
            for ring_step, (dx_in, r_f) in enumerate(((0.035, 0.135), (0.145, 0.072))):
                if lod == 1 and ring_step == 0:
                    continue
                rx_pos = sx * (0.5 * L - dx_in)
                ring_pts = [
                    (rx_pos, math.cos(2.0 * math.pi * j / 10) * r_f, base_z + 0.145 + math.sin(2.0 * math.pi * j / 10) * r_f * 0.85)
                    for j in range(10 if lod == 0 else 6)
                ]
                c.add_tube(ring_pts, radii=0.009, sides=6 if lod == 0 else 4, mat="surface:rope", closed_loop=True, wear=0.80)
            # Four rope guy-strands anchoring the funnel throat to the outer bow at LOD0.
            if lod == 0:
                for ang in (0.3, 1.3, 1.9, 2.8):
                    p_out = arch_pt(sx * (0.5 * L - 0.034), ang, r_scale=0.96)
                    p_in = (sx * (0.5 * L - 0.145), math.cos(ang) * 0.070, base_z + 0.145 + math.sin(ang) * 0.060)
                    c.add_cylinder(p_out, p_in, 0.007, 0.007, sides=5, mat="surface:rope", cap_bevel=0.002, wear=0.8)

        # Hauling bridle rope draped across the top crown with a forged iron hauling ring.
        bridle_pts = [
            (-0.34, 0.0, H - 0.01),
            (-0.18, 0.05, H + 0.025),
            (0.0, 0.0, H + 0.042),
            (0.18, -0.05, H + 0.025),
            (0.34, 0.0, H - 0.01),
        ]
        c.add_tube(bridle_pts, radii=0.010, sides=6 if lod == 0 else 4, mat="surface:rope", closed_loop=False, cap_bevel=0.002, wear=0.75)

    # Compact convex D-arch hull collider (1 piece!).
    hull_pts = []
    for sx in (-0.5 * L, 0.5 * L):
        hull_pts.append((sx, -0.5 * W, 0.0))
        hull_pts.append((sx, 0.5 * W, 0.0))
        for th in (0.35, 1.05, math.pi * 0.5, math.pi - 1.05, math.pi - 0.35):
            hull_pts.append(arch_pt(sx, th, r_scale=1.04))
    colliders = [hull_collider_blender(hull_pts)]
    return c, colliders


# ---------------------------------------------------------------------------
# 6. DRIFTWOOD_LOG — Bleached gnarled sea-worn trunk with root buttress & broken limb stubs
#    Ref: North Atlantic storm-cast littoral driftwood (BGS coastal shore ecology).
#    Dimensions: ~3.4 m long x 0.86 m root spread x 0.58 m high.
# ---------------------------------------------------------------------------
def build_driftwood_log(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"driftwood_log_LOD{lod}", seed=1606)
    sides = 14 if lod == 0 else (7 if lod == 1 else 5)
    flute = 0.11 if lod == 0 else (0.06 if lod == 1 else 0.0)

    # Gently S-curved, fluted, tapered bleached coastal trunk along X (-1.45 -> +1.70 m).
    trunk_pts = [
        (-1.42, 0.04, 0.25),
        (-1.14, 0.07, 0.24),
        (-0.82, 0.06, 0.22),
        (-0.46, 0.01, 0.21),
        (-0.08, -0.05, 0.20),
        (0.32, -0.09, 0.19),
        (0.72, -0.09, 0.17),
        (1.12, -0.04, 0.15),
        (1.42, 0.02, 0.14),
        (1.68, 0.06, 0.13),
    ]
    trunk_r = [0.23, 0.22, 0.205, 0.19, 0.18, 0.17, 0.155, 0.14, 0.125, 0.105]
    if lod == 1:
        trunk_pts = trunk_pts[::2] + [trunk_pts[-1]]
        trunk_r = trunk_r[::2] + [trunk_r[-1]]
    elif lod == 2:
        trunk_pts = [trunk_pts[0], trunk_pts[3], trunk_pts[6], trunk_pts[-1]]
        trunk_r = [trunk_r[0], trunk_r[3], trunk_r[6], trunk_r[-1]]
    p_trunk = c.add_tube(trunk_pts, trunk_r, sides=sides, mat="surface:deck", closed_loop=False, cap_bevel=0.015, flute_amp=flute, flute_freq=6, wear=0.88, smooth=False)

    # Three gnarled splayed root-buttress spurs at -X end grounding the log organically.
    roots = [
        ([(-1.26, 0.06, 0.24), (-1.54, 0.26, 0.15), (-1.74, 0.44, 0.09)], [0.14, 0.10, 0.055]),
        ([(-1.26, 0.02, 0.23), (-1.58, -0.22, 0.14), (-1.76, -0.40, 0.08)], [0.13, 0.09, 0.050]),
        ([(-1.30, 0.04, 0.30), (-1.56, 0.02, 0.46), (-1.72, -0.06, 0.56)], [0.11, 0.075, 0.040]),
    ]
    root_pts_all: list[tuple[float, float, float]] = []
    for idx, (r_pts, r_rad) in enumerate(roots):
        if lod == 2 and idx == 2:
            continue
        pts = c.add_tube(r_pts, r_rad, sides=max(5, sides - 2), mat="surface:spar", closed_loop=False, cap_bevel=0.008, flute_amp=flute * 0.8, flute_freq=4, wear=0.85, smooth=False)
        root_pts_all.extend(pts)

    # Broken limb stubs branching mid-trunk + splintered crown tip (LOD0/1).
    stub_pts_all: list[tuple[float, float, float]] = []
    if lod < 2:
        stubs = [
            ([(-0.18, -0.02, 0.24), (0.04, 0.22, 0.42), (0.18, 0.34, 0.52)], [0.095, 0.068, 0.042]),
            ([(0.72, -0.09, 0.20), (0.94, -0.28, 0.34), (1.08, -0.36, 0.40)], [0.078, 0.054, 0.034]),
        ]
        for s_pts, s_rad in stubs:
            pts = c.add_tube(s_pts, s_rad, sides=max(5, sides - 2), mat="surface:deck", closed_loop=False, cap_bevel=0.006, flute_amp=flute * 0.6, flute_freq=4, wear=0.85, smooth=False)
            stub_pts_all.extend(pts)

    dz = c.ground_all(0.0)
    shift = lambda pts: [(x, y, z + dz) for (x, y, z) in pts]

    # 3 convex hull colliders (root flare, main trunk, main limb stub).
    colliders: list[dict[str, object]] = []
    if lod == 0:
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(root_pts_all))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift([p for p in p_trunk if p[0] <= 0.15]))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift([p for p in p_trunk if p[0] >= -0.05]))))
        if stub_pts_all:
            colliders.append(hull_collider_blender(_sample_hull_pts(shift(stub_pts_all))))
    return c, colliders


# ---------------------------------------------------------------------------
# 7. STONE_CAIRN_MARKER — Stacked dry-stone coastal navigation cairn / harbor daymark
#    Ref: Northern Lighthouse Board / Admiralty Sailing Directions coastal dry-stone daymarks.
#    Dimensions: ~1.04 m wide x 1.44 m high x 1.00 m deep.
# ---------------------------------------------------------------------------
def build_stone_cairn_marker(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"stone_cairn_marker_LOD{lod}", seed=1707)
    n_cl = 10 if lod == 0 else (7 if lod == 1 else 6)
    bev = 0.016 if lod == 0 else (0.012 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    # Stacked flat fractured coastal slabs tapering upward into a weather-resistant dry-stone beacon.
    courses = [
        # (center, extents, mat, seed, dip, include_lods)
        ((0.0, 0.0, 0.13), (1.06, 0.98, 0.28), "surface:painted/slate", 701, (0.04, -0.03, 0.10), (0, 1, 2)),
        ((-0.03, 0.02, 0.36), (0.90, 0.84, 0.24), "surface:painted/granite", 702, (-0.03, 0.05, 0.55), (0, 1, 2)),
        ((0.02, -0.02, 0.58), (0.78, 0.72, 0.23), "surface:painted/lichen_rock", 703, (0.05, 0.04, -0.30), (0, 1, 2)),
        ((-0.02, 0.01, 0.78), (0.64, 0.60, 0.21), "surface:painted/slate", 704, (-0.04, -0.05, 0.85), (0, 1, 2)),
        ((0.01, -0.01, 0.97), (0.52, 0.48, 0.19), "surface:painted/granite", 705, (0.03, -0.04, -0.60), (0, 1, 2)),
        ((0.0, 0.0, 1.13), (0.44, 0.40, 0.15), "surface:painted/lichen_rock", 706, (-0.02, 0.02, 0.22), (0, 1)),
        # Upright weathered granite capstone marker at the apex (peak ~1.44 m).
        ((0.0, 0.0, 1.30), (0.26, 0.20, 0.34), "surface:painted/granite", 707, (0.06, -0.08, 0.35), (0, 1, 2)),
    ]

    all_pts_lower: list[tuple[float, float, float]] = []
    all_pts_upper: list[tuple[float, float, float]] = []
    for idx, (ctr, ext, mat, sd, dip, lods) in enumerate(courses):
        if lod not in lods:
            continue
        base_cut = 0.0 if idx == 0 else None
        pts = c.add_fractured_rock(ctr, ext, mat, seed=sd, dip_euler=dip, n_cleave=n_cl, flat_base_z=base_cut, bevel=bev, bevel_segs=segs, wear=0.76)
        if lod == 0:
            if idx < 3:
                all_pts_lower.extend(pts)
            else:
                all_pts_upper.extend(pts)

    # Wedged coastal oak daymark pole stub + iron sighting collar beside crown at LOD0/1.
    if lod < 2:
        c.add_cylinder((0.18, -0.06, 0.82), (0.22, -0.08, 1.54), 0.028, 0.024, sides=8 if lod == 0 else 6, mat="surface:spar", cap_bevel=0.004, wear=0.80)
        c.add_box((0.21, -0.08, 1.44), (0.14, 0.024, 0.065), "surface:iron", rot_euler=(0.0, 0.0, 0.25), bevel=0.003, bevel_segs=1, wear=0.75)

    dz = c.ground_all(0.0)
    shift = lambda pts: [(x, y, z + dz) for (x, y, z) in pts]
    colliders: list[dict[str, object]] = []
    if lod == 0:
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(all_pts_lower))))
        colliders.append(hull_collider_blender(_sample_hull_pts(shift(all_pts_upper))))
    return c, colliders


PROP_BUILDERS: dict[str, Callable[[int], tuple[SolidCollector, list[dict[str, object]]]]] = {
    "strata_outcrop_a": build_strata_outcrop_a,
    "strata_outcrop_b": build_strata_outcrop_b,
    "shore_boulder_cluster": build_shore_boulder_cluster,
    "pier_piling_bent": build_pier_piling_bent,
    "lobster_creel": build_lobster_creel,
    "driftwood_log": build_driftwood_log,
    "stone_cairn_marker": build_stone_cairn_marker,
}
