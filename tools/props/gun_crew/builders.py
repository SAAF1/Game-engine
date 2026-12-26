"""Procedural headless Blender (bpy 5.3.1) builders for Item #8: What a Gun Crew Needs (9 props).

Historical references:
- Brian Lavery, *The Arming and Fitting of English Ships of War, 1600-1815* (Conway, 1987), pp. 134-144.
- Adrian B. Caruana, *The History of English Sea Ordnance, Vol. II* (Jean Boudriot, 1994).
- National Maritime Museum, Greenwich — Royal Navy c. 1800 9-pdr / 12-pdr ordnance tool collections.
- Bore & tackle scale calibrated directly to `tools/cooker/src/detail.mjs::buildGun` (106 mm bore / 53 mm shot radius).

Every prop:
- Real-world 1:1 metres, Blender Z-up -> glTF Y-up (`min_y == 0.000 m`).
- Shared `assets/surfaces/*.surface.json` materials ONLY (zero embedded textures).
- Watertight closed manifold sub-solids, beveled edges (>= 3-5 mm on LOD0), `TEXCOORD_0` (real-meter UVs),
  `TEXCOORD_1` (per-piece variation + bevel edge wear).
- 3 LODs (`<= 6,000 / <= 1,500 / <= 300` tris) with identical material sets across LOD0/1/2.
- `<= 12` convex collision solids per prop.
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy
from mathutils import Euler, Matrix, Vector

from .common import (
    PartAccumulator,
    export_prop,
    make_beam,
    make_beveled_box,
    make_cylinder,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_sphere,
    make_stave,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_minmax_bl,
)


def _oval_pts_2d(rx: float, ry: float, segs: int) -> list[tuple[float, float]]:
    return [(rx * math.cos(2.0 * math.pi * k / segs), ry * math.sin(2.0 * math.pi * k / segs)) for k in range(segs)]


# ---------------------------------------------------------------------------
# 1. RAMMER — Long ash stave with turned wooden cylindrical rammer head & copper band
#    Calibrated to 106 mm bore (96 mm head OD, 2.55 m overall length).
# ---------------------------------------------------------------------------
def build_rammer(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        stave_segs = 16 if lod == 0 else (10 if lod == 1 else 6)
        head_segs = 24 if lod == 0 else (12 if lod == 1 else 8)

        # Long ash stave (z = 0.000 .. 2.385 m, 38 mm dia, turned rounded pommel at butt)
        stave_prof = [
            (0.000, 0.011),
            (0.006, 0.018),
            (0.020, 0.022),
            (0.055, 0.022),
            (0.075, 0.019),
            (2.385, 0.019),
        ] if lod < 2 else [
            (0.000, 0.015),
            (0.015, 0.020),
            (2.385, 0.019),
        ]
        bm_stave = make_lathe(stave_prof, segments=stave_segs)
        acc.add_bmesh("surface:spar/ash", bm_stave, "stave", grain_axis="Z", preserve_uv0=True, wear_flat=0.52)

        # Turned elm/oak cylindrical rammer head (z = 2.365 .. 2.550 m, 96 mm dia, dished front face)
        if lod == 0:
            head_prof = [
                (2.365, 0.021),
                (2.375, 0.036),
                (2.390, 0.048),
                (2.435, 0.048),
                (2.442, 0.045),
                (2.450, 0.048),
                (2.536, 0.048),
                (2.548, 0.043),
                (2.550, 0.036),
                (2.534, 0.022),
                (2.526, 0.006),
            ]
        elif lod == 1:
            head_prof = [
                (2.365, 0.021),
                (2.385, 0.048),
                (2.538, 0.048),
                (2.550, 0.040),
                (2.530, 0.010),
            ]
        else:
            head_prof = [
                (2.365, 0.022),
                (2.385, 0.048),
                (2.542, 0.048),
                (2.550, 0.038),
            ]
        bm_head = make_lathe(head_prof, segments=head_segs)
        acc.add_bmesh("surface:spar", bm_head, "head", grain_axis="Z", preserve_uv0=True, wear_flat=0.55)

        # Copper reinforcing band wrapped snugly around rear of rammer head (preventing splitting)
        band_prof = [
            (2.394, 0.047),
            (2.394, 0.0505),
            (2.432, 0.0505),
            (2.432, 0.047),
        ] if lod < 2 else [
            (2.394, 0.046),
            (2.394, 0.051),
            (2.432, 0.051),
            (2.432, 0.046),
        ]
        bm_band = make_hollow_ring(band_prof, segments=head_segs)
        acc.add_bmesh("surface:copper", bm_band, "copper_band", preserve_uv0=True, wear_flat=0.60)

        # Copper clinch rivets around the band at LOD0
        if lod == 0:
            for k in range(6):
                a = 2.0 * math.pi * k / 6.0
                p0 = (0.047 * math.cos(a), 0.047 * math.sin(a), 2.413)
                p1 = (0.0535 * math.cos(a), 0.0535 * math.sin(a), 2.413)
                acc.add_bmesh(
                    "surface:copper",
                    make_cylinder(p0, p1, 0.0045, 0.0038, segments=8, cap_bevel=0.0012),
                    f"rivet_{k}",
                    preserve_uv0=True,
                )

    solids = [
        solid_frustum_bl(0.0, 0.024, 2.38, 0.024, sides=8),
        solid_frustum_bl(2.365, 0.052, 2.550, 0.052, sides=8),
    ]
    return export_prop("rammer", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 2. SPONGE — Long stave with sheepskin-wrapped cylindrical sponge head & iron ferrule
#    Calibrated to 106 mm bore (108 mm sheepskin fleece OD, 2.60 m overall length).
# ---------------------------------------------------------------------------
def build_sponge(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        stave_segs = 16 if lod == 0 else (10 if lod == 1 else 6)
        head_segs = 24 if lod == 0 else (12 if lod == 1 else 8)

        # Long ash stave (z = 0.000 .. 2.380 m)
        stave_prof = [
            (0.000, 0.011),
            (0.006, 0.018),
            (0.020, 0.021),
            (0.052, 0.021),
            (0.070, 0.019),
            (2.380, 0.019),
        ] if lod < 2 else [
            (0.000, 0.015),
            (0.015, 0.020),
            (2.380, 0.019),
        ]
        acc.add_bmesh(
            "surface:spar/ash",
            make_lathe(stave_prof, segments=stave_segs),
            "stave",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Iron-ferruled collar & socket ring at stave-to-sponge junction (z = 2.325 .. 2.398 m)
        ferrule_prof = [
            (2.325, 0.0185),
            (2.328, 0.0235),
            (2.375, 0.0255),
            (2.382, 0.0310),
            (2.394, 0.0310),
            (2.398, 0.0220),
        ] if lod < 2 else [
            (2.325, 0.019),
            (2.332, 0.026),
            (2.394, 0.028),
            (2.398, 0.022),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(ferrule_prof, segments=stave_segs),
            "iron_ferrule",
            preserve_uv0=True,
            wear_flat=0.58,
        )
        if lod == 0:
            for k in range(4):
                a = 2.0 * math.pi * k / 4.0
                p0 = (0.021 * math.cos(a), 0.021 * math.sin(a), 2.352)
                p1 = (0.028 * math.cos(a), 0.028 * math.sin(a), 2.352)
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder(p0, p1, 0.0042, 0.0036, segments=6, cap_bevel=0.001),
                    f"ferrule_rivet_{k}",
                    preserve_uv0=True,
                )

        # Sheepskin/wool-wrapped cylindrical sponge head (z = 2.386 .. 2.600 m, 108 mm OD)
        # Organic puffed fleece silhouette with subtle lashing grooves so wool texture pops clearly.
        if lod == 0:
            sponge_prof = [
                (2.386, 0.024),
                (2.394, 0.044),
                (2.410, 0.053),
                (2.438, 0.055),
                (2.452, 0.051),  # cord-bound crease
                (2.470, 0.055),
                (2.510, 0.054),
                (2.526, 0.051),  # upper crease
                (2.546, 0.055),
                (2.576, 0.052),
                (2.592, 0.040),
                (2.600, 0.018),
            ]
        elif lod == 1:
            sponge_prof = [
                (2.386, 0.024),
                (2.404, 0.054),
                (2.460, 0.052),
                (2.520, 0.054),
                (2.582, 0.051),
                (2.600, 0.020),
            ]
        else:
            sponge_prof = [
                (2.386, 0.025),
                (2.405, 0.054),
                (2.585, 0.053),
                (2.600, 0.022),
            ]
        acc.add_bmesh(
            "surface:canvas",
            make_lathe(sponge_prof, segments=head_segs),
            "sheepskin_head",
            preserve_uv0=True,
            uv_scale=1.35,
            wear_flat=0.48,
        )

    solids = [
        solid_frustum_bl(0.0, 0.024, 2.38, 0.024, sides=8),
        solid_frustum_bl(2.38, 0.056, 2.60, 0.056, sides=8),
    ]
    return export_prop("sponge", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 3. WORM — Ash stave tipped with twin-helix forged wrought-iron corkscrew extractor
#    Calibrated to 106 mm bore (90 mm helix OD, 2.50 m overall length).
# ---------------------------------------------------------------------------
def build_worm(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        stave_segs = 16 if lod == 0 else (10 if lod == 1 else 6)

        # Ash stave (z = 0.000 .. 2.180 m)
        stave_prof = [
            (0.000, 0.011),
            (0.006, 0.018),
            (0.020, 0.021),
            (0.052, 0.021),
            (0.070, 0.019),
            (2.180, 0.019),
        ] if lod < 2 else [
            (0.000, 0.015),
            (0.015, 0.020),
            (2.180, 0.019),
        ]
        acc.add_bmesh(
            "surface:spar/ash",
            make_lathe(stave_prof, segments=stave_segs),
            "stave",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Forged iron socket ferrule (z = 2.100 .. 2.235 m)
        socket_prof = [
            (2.100, 0.0185),
            (2.105, 0.0235),
            (2.185, 0.0235),
            (2.205, 0.0180),
            (2.230, 0.0145),
            (2.238, 0.0090),
        ] if lod < 2 else [
            (2.100, 0.019),
            (2.110, 0.024),
            (2.215, 0.017),
            (2.235, 0.010),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(socket_prof, segments=stave_segs),
            "iron_socket",
            preserve_uv0=True,
            wear_flat=0.58,
        )
        if lod == 0:
            for k in range(3):
                a = 2.0 * math.pi * k / 3.0
                p0 = (0.020 * math.cos(a), 0.020 * math.sin(a), 2.140)
                p1 = (0.027 * math.cos(a), 0.027 * math.sin(a), 2.140)
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder(p0, p1, 0.0040, 0.0034, segments=6, cap_bevel=0.001),
                    f"socket_rivet_{k}",
                    preserve_uv0=True,
                )

        # Twin-helix forged wrought-iron corkscrew prongs (z = 2.215 .. 2.500 m, OD ~90 mm)
        steps = 40 if lod == 0 else (20 if lod == 1 else 9)
        r_segs = 10 if lod == 0 else (6 if lod == 1 else 4)
        turns = 2.20
        z_start = 2.215
        z_end = 2.496
        for strand in (0, 1):
            phase = strand * math.pi
            pts = []
            for i in range(steps + 1):
                t = i / steps
                # Smoothly flare from socket neck to full 38 mm helix radius, then tighten slightly near tip
                if t < 0.16:
                    r_h = 0.008 + 0.030 * (t / 0.16) ** 0.75
                elif t > 0.85:
                    r_h = 0.038 * (1.0 - 0.14 * ((t - 0.85) / 0.15))
                else:
                    r_h = 0.038
                ang = phase + t * turns * 2.0 * math.pi
                z = z_start + t * (z_end - z_start)
                pts.append((r_h * math.cos(ang), r_h * math.sin(ang), z))

            def _wire_r(u: float) -> float:
                return 0.0082 * (1.0 - 0.48 * (u ** 1.3))

            bm_helix = make_tube(pts, radius=_wire_r, radial_segs=r_segs, closed=False, cap_style="round")
            acc.add_bmesh("surface:iron", bm_helix, f"worm_helix_{strand}", preserve_uv0=True, wear_flat=0.64)

    solids = [
        solid_frustum_bl(0.0, 0.024, 2.20, 0.024, sides=8),
        solid_frustum_bl(2.19, 0.048, 2.50, 0.048, sides=8),
    ]
    return export_prop("worm", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 4. POWDER_BOX — Stout copper-fastened oak cartridge passing box
#    Overhanging lid, dovetailed corners, copper straps/hinges/hasp, rope beckets.
#    Dimensions: 0.42 m W x 0.32 m D x 0.38 m H.
# ---------------------------------------------------------------------------
def build_powder_box(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev = 0.0045 if lod == 0 else (0.003 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # Twin oak deck skids underneath (z = 0.000 .. 0.024 m)
        for sx in (-0.155, 0.155):
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.048, 0.275, 0.024), center=(sx, 0.0, 0.012), bevel=bev, bevel_segs=bsegs),
                f"skid_{sx}",
                grain_axis="Y",
            )

        # Carcass panels (0.376 x 0.276 x 0.300 m, z = 0.024 .. 0.324 m)
        # Front & rear panels (oak spar, grain X) + left & right panels (weathered deck, grain Y)
        if lod < 2:
            for idx, sy in enumerate((-0.125, 0.125)):
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.368, 0.026, 0.300), center=(0.0, sy, 0.174), bevel=bev, bevel_segs=bsegs),
                    f"front_back_{idx}",
                    grain_axis="X",
                    board_idx=idx,
                )
            for idx, sx in enumerate((-0.175, 0.175)):
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box((0.026, 0.240, 0.300), center=(sx, 0.0, 0.174), bevel=bev, bevel_segs=bsegs),
                    f"side_{idx}",
                    grain_axis="Y",
                    board_idx=idx + 1,
                )
            # Solid bottom floor recessed inside carcass
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.340, 0.236, 0.024), center=(0.0, 0.0, 0.036), bevel=0.003, bevel_segs=1),
                "floor",
                grain_axis="X",
            )
            # Interlocking dovetailed corner fingers along all 4 vertical corners!
            n_tails = 5 if lod == 0 else 3
            tail_h = 0.268 / (2 * n_tails)
            for sx in (-1.0, 1.0):
                for sy in (-1.0, 1.0):
                    for t in range(n_tails):
                        zc = 0.042 + (2 * t + 0.5) * tail_h
                        # End-grain tail from side plank showing on front/back corner
                        acc.add_bmesh(
                            "surface:deck",
                            make_beveled_box(
                                (0.028, 0.030, tail_h * 0.92),
                                center=(sx * 0.176, sy * 0.126, zc),
                                bevel=0.0025 if lod == 0 else 0.0,
                                bevel_segs=1 if lod == 0 else 0,
                            ),
                            f"dovetail_a_{sx}_{sy}_{t}",
                            grain_axis="Y",
                            board_idx=t,
                        )
                        # Alternating tail from front/back plank showing on side corner
                        zc2 = zc + tail_h
                        if zc2 < 0.312:
                            acc.add_bmesh(
                                "surface:spar",
                                make_beveled_box(
                                    (0.030, 0.028, tail_h * 0.92),
                                    center=(sx * 0.176, sy * 0.126, zc2),
                                    bevel=0.0025 if lod == 0 else 0.0,
                                    bevel_segs=1 if lod == 0 else 0,
                                ),
                                f"dovetail_b_{sx}_{sy}_{t}",
                                grain_axis="X",
                                board_idx=t,
                            )
        else:
            # LOD2 compact watertight carcass
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.376, 0.276, 0.300), center=(0.0, 0.0, 0.174), bevel=0.0, bevel_segs=0),
                "body_lod2",
                grain_axis="X",
            )

        # Overhanging beveled oak lid (0.420 x 0.320 x 0.040 m, z = 0.324 .. 0.364 m) + raised crown panel (to 0.380 m)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.420, 0.320, 0.038), center=(0.0, 0.0, 0.343), bevel=0.006 if lod < 2 else 0.0, bevel_segs=bsegs),
            "lid_main",
            grain_axis="X",
            board_idx=2,
        )
        if lod < 2:
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.356, 0.256, 0.020), center=(0.0, 0.0, 0.370), bevel=0.005, bevel_segs=bsegs),
                "lid_crown",
                grain_axis="X",
                board_idx=3,
            )

        # Non-sparking copper hardware: corner straps, rear strap hinges, front hasp & staple, copper rivets
        # Keep key copper straps at all LODs for material parity
        for sx in (-1.0, 1.0):
            for bz in ((0.068, 0.280) if lod < 2 else (0.280,)):
                # Corner wrap on front & rear
                for sy in (-1.0, 1.0):
                    acc.add_bmesh(
                        "surface:copper",
                        make_beveled_box(
                            (0.068, 0.010, 0.028),
                            center=(sx * 0.160, sy * 0.141, bz),
                            bevel=0.002 if lod == 0 else 0.0,
                            bevel_segs=1 if lod == 0 else 0,
                        ),
                        f"cu_fb_{sx}_{sy}_{bz}",
                        grain_axis="X",
                    )
                    if lod < 2:
                        acc.add_bmesh(
                            "surface:copper",
                            make_beveled_box(
                                (0.010, 0.062, 0.028),
                                center=(sx * 0.191, sy * 0.114, bz),
                                bevel=0.002 if lod == 0 else 0.0,
                                bevel_segs=1 if lod == 0 else 0,
                            ),
                            f"cu_side_{sx}_{sy}_{bz}",
                            grain_axis="Y",
                        )
        # Front copper hasp & staple latch (y = -0.146)
        acc.add_bmesh(
            "surface:copper",
            make_beveled_box((0.036, 0.014, 0.088), center=(0.0, -0.146, 0.312), bevel=0.0025 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0),
            "cu_hasp",
            grain_axis="Z",
        )
        if lod < 2:
            acc.add_bmesh(
                "surface:copper",
                make_beveled_box((0.056, 0.012, 0.036), center=(0.0, -0.143, 0.264), bevel=0.002, bevel_segs=1),
                "cu_staple_plate",
                grain_axis="X",
            )
            # Rear twin copper strap hinges
            for sx in (-0.115, 0.115):
                acc.add_bmesh(
                    "surface:copper",
                    make_beveled_box((0.032, 0.012, 0.105), center=(sx, 0.144, 0.318), bevel=0.002, bevel_segs=1),
                    f"cu_hinge_{sx}",
                    grain_axis="Z",
                )
        if lod == 0:
            # Copper nail heads along front/rear corners and lid rim
            for sx in (-0.160, 0.160):
                for sy in (-0.147, 0.147):
                    for bz in (0.068, 0.280):
                        acc.add_bmesh(
                            "surface:copper",
                            make_cylinder((sx, sy, bz), (sx, sy + (0.005 if sy > 0 else -0.005), bz), 0.0055, 0.0045, segments=6, cap_bevel=0.0012),
                            f"cu_nail_{sx}_{sy}_{bz}",
                            preserve_uv0=True,
                        )

        # Left & right beveled oak handle cleats + braided hemp rope carrying beckets!
        r_segs = 8 if lod == 0 else (6 if lod == 1 else 4)
        for side_i, sx in enumerate((-1.0, 1.0)):
            if lod < 2:
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.022, 0.132, 0.036), center=(sx * 0.194, 0.0, 0.245), bevel=0.004, bevel_segs=1),
                    f"cleat_{side_i}",
                    grain_axis="Y",
                )
            # Rope handle loop hanging smoothly down from cleat ends
            pts = []
            n_arc = 14 if lod == 0 else (8 if lod == 1 else 5)
            for k in range(n_arc + 1):
                u = k / n_arc
                ang = math.pi * u  # 0 .. pi
                y = -0.052 * math.cos(ang)
                z = 0.238 - 0.072 * math.sin(ang)
                x = sx * (0.198 + 0.024 * math.sin(ang))
                pts.append((x, y, z))
            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    pts,
                    radius=0.0105,
                    radial_segs=r_segs,
                    closed=False,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.14,
                    twist_pitch=0.045,
                ),
                f"rope_handle_{side_i}",
                preserve_uv0=True,
            )

    solids = [
        solid_minmax_bl((-0.215, -0.155, 0.0), (0.215, 0.155, 0.326)),
        solid_minmax_bl((-0.215, -0.165, 0.324), (0.215, 0.165, 0.382)),
    ]
    return export_prop("powder_box", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 5. WAD_BASKET — Woven rope/wicker deck basket holding 5 coiled oakum cannon wads
#    Dimensions: 0.52 m diameter x 0.43 m high.
# ---------------------------------------------------------------------------
def build_wad_basket(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        # Circular beveled oak bottom board (z = 0.000 .. 0.028 m, r = 0.195 m)
        bot_segs = 20 if lod == 0 else (12 if lod == 1 else 8)
        acc.add_bmesh(
            "surface:deck",
            make_lathe([(0.000, 0.186), (0.005, 0.196), (0.024, 0.196), (0.028, 0.188)], segments=bot_segs),
            "bottom_disc",
            grain_axis="X",
        )

        # Vertical ash ribs/stakes flaring gently outward from base (r=0.192) to rim (r=0.244)
        n_ribs = 12 if lod == 0 else (6 if lod == 1 else 4)
        rib_segs = 6 if lod == 0 else 4
        for k in range(n_ribs):
            a = 2.0 * math.pi * k / n_ribs
            p0 = (0.190 * math.cos(a), 0.190 * math.sin(a), 0.016)
            p1 = (0.242 * math.cos(a), 0.242 * math.sin(a), 0.348)
            acc.add_bmesh(
                "surface:spar",
                make_cylinder(p0, p1, 0.0085, 0.0085, segments=rib_segs, cap_bevel=0.002 if lod == 0 else 0.0),
                f"rib_{k}",
                preserve_uv0=True,
            )

        # Woven horizontal rope/wicker courses (alternating sinusoidal in-out weave around stakes)
        if lod < 2:
            n_courses = 7 if lod == 0 else 3
            ring_pts_n = 28 if lod == 0 else 12
            tube_segs = 5 if lod == 0 else 4
            for row in range(n_courses):
                f = (row + 0.5) / n_courses
                z = 0.038 + f * 0.290
                r_mid = 0.194 + f * 0.049
                phase = math.pi * (row % 2)
                pts = []
                for j in range(ring_pts_n):
                    ang = 2.0 * math.pi * j / ring_pts_n
                    r_w = r_mid + (0.0065 if lod == 0 else 0.004) * math.cos(0.5 * n_ribs * ang + phase)
                    pts.append((r_w * math.cos(ang), r_w * math.sin(ang), z))
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(
                        pts,
                        radius=0.017 if lod == 0 else 0.028,
                        radial_segs=tube_segs,
                        closed=True,
                        twist_lobes=3 if lod == 0 else 0,
                        twist_amp=0.11,
                        twist_pitch=0.055,
                    ),
                    f"weft_{row}",
                    preserve_uv0=True,
                )
        else:
            # LOD2 compact frustum basket shell
            acc.add_bmesh(
                "surface:rope",
                make_lathe([(0.022, 0.195), (0.335, 0.246), (0.352, 0.238)], segments=10),
                "basket_shell_lod2",
                preserve_uv0=True,
            )

        # Thick braided rope rim collar + twin arched rope lifting handles
        if lod < 2:
            rim_n = 24 if lod == 0 else 12
            rim_pts = [(0.245 * math.cos(2.0 * math.pi * j / rim_n), 0.245 * math.sin(2.0 * math.pi * j / rim_n), 0.348) for j in range(rim_n)]
            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    rim_pts,
                    radius=0.0185,
                    radial_segs=6 if lod == 0 else 4,
                    closed=True,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.14,
                    twist_pitch=0.065,
                ),
                "rim_collar",
                preserve_uv0=True,
            )
            # Twin arched rope handles on +X and -X sides
            for sx in (-1.0, 1.0):
                h_pts = []
                n_h = 8 if lod == 0 else 4
                for j in range(n_h + 1):
                    u = j / n_h
                    ang = -0.34 + 0.68 * u
                    r_h = 0.250 + 0.018 * math.sin(math.pi * u)
                    z_h = 0.350 + 0.062 * math.sin(math.pi * u)
                    h_pts.append((sx * r_h * math.cos(ang), r_h * math.sin(ang), z_h))
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(h_pts, radius=0.0135, radial_segs=5 if lod == 0 else 4, closed=False),
                    f"handle_{sx}",
                    preserve_uv0=True,
                )

        # 5 coiled oakum/hemp cannon wads (104 mm OD x 105 mm tall, matching 106 mm bore!)
        # Packed visibly inside the basket and crowning above the rim.
        wad_specs = [
            # (cx, cy, cz, tilt_x, tilt_y)
            (-0.105, -0.075, 0.295, 0.14, -0.10),
            (0.108, -0.068, 0.300, 0.12, 0.12),
            (-0.088, 0.098, 0.305, -0.15, -0.08),
            (0.095, 0.092, 0.298, -0.10, 0.14),
            (0.004, 0.008, 0.365, 0.22, -0.18),  # top crowning wad
        ] if lod < 2 else [
            (0.0, 0.0, 0.345, 0.15, -0.10),
        ]
        wad_segs = 12 if lod == 0 else 6
        for idx, (wx, wy, wz, tx, ty) in enumerate(wad_specs):
            rot_m = Matrix.Translation(Vector((wx, wy, wz))) @ Euler((tx, ty, idx * 0.7), "XYZ").to_matrix().to_4x4()
            # Ribbed coiled-rope cylindrical wad body (r = 0.052 m = 104 mm dia)
            wad_prof = [
                (-0.052, 0.022),
                (-0.048, 0.046),
                (-0.032, 0.053),
                (-0.016, 0.049),
                (0.000, 0.053),
                (0.016, 0.049),
                (0.032, 0.053),
                (0.048, 0.046),
                (0.052, 0.022),
            ] if lod == 0 else [
                (-0.050, 0.026),
                (-0.040, 0.052),
                (0.040, 0.052),
                (0.050, 0.026),
            ]
            bm_wad = make_lathe(wad_prof, segments=wad_segs)
            bmesh_transform(bm_wad, rot_m)
            acc.add_bmesh("surface:rope", bm_wad, f"wad_{idx}", preserve_uv0=True, uv_scale=1.2)

            # Tarred marline binding band around each wad's waist
            bm_bind = make_hollow_ring(
                [(-0.010, 0.049), (-0.010, 0.0555), (0.010, 0.0555), (0.010, 0.049)],
                segments=wad_segs,
            )
            bmesh_transform(bm_bind, rot_m)
            acc.add_bmesh("surface:rope/tarred", bm_bind, f"wad_bind_{idx}", preserve_uv0=True)

    solids = [
        solid_frustum_bl(0.0, 0.200, 0.355, 0.260, sides=8),
        solid_frustum_bl(0.320, 0.220, 0.435, 0.140, sides=8),
    ]
    return export_prop("wad_basket", _build, solids, out_dir, lod_screen_heights=(0.32, 0.12, 0.0), recipes_dir=recipes_dir)


def bmesh_transform(bm, mat: Matrix) -> None:
    import bmesh as _bm
    _bm.ops.transform(bm, matrix=mat, verts=bm.verts)


# ---------------------------------------------------------------------------
# 6. SHOT_RACK — Oak deck garland notched with 6 cast-iron round shot in countersunk seats
#    Calibrated to 106 mm shot diameter (r = 0.053 m, matching detail.mjs buildFittings).
#    Dimensions: 0.94 m L x 0.22 m W x 0.175 m H.
# ---------------------------------------------------------------------------
def build_shot_rack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev = 0.006 if lod == 0 else (0.004 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        n_shot = 6
        pitch = 0.140
        rack_len = 0.920
        rack_w = 0.216
        base_h = 0.068

        # Solid beveled oak base timber resting flush at z = 0.0
        acc.add_bmesh(
            "surface:deck",
            make_beveled_box((rack_len, rack_w, base_h), center=(0.0, 0.0, 0.5 * base_h), bevel=bev, bevel_segs=bsegs),
            "garland_base",
            grain_axis="X",
            board_idx=0,
        )

        # Twin longitudinal oak cheek rails + 7 transverse notched seat dividers -> 6 recessed countersunk sockets!
        cheek_h = 0.052
        cheek_z = base_h + 0.5 * cheek_h - 0.006
        for idx, sy in enumerate((-0.082, 0.082)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((rack_len, 0.050, cheek_h), center=(0.0, sy, cheek_z), bevel=bev, bevel_segs=bsegs),
                f"cheek_{idx}",
                grain_axis="X",
                board_idx=idx,
            )
        if lod < 2:
            for d_i in range(n_shot + 1):
                dx = -0.5 * n_shot * pitch + d_i * pitch
                div_w = 0.044 if d_i in (0, n_shot) else 0.026
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((div_w, 0.118, cheek_h - 0.004), center=(dx, 0.0, cheek_z - 0.002), bevel=0.004 if lod == 0 else 0.002, bevel_segs=1),
                    f"divider_{d_i}",
                    grain_axis="Y",
                    board_idx=d_i,
                )

        # Forged iron end-straps & deck-bolting brackets + hex bolt heads
        for sx in (-1.0, 1.0):
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.016, rack_w + 0.012, 0.046), center=(sx * (0.5 * rack_len + 0.004), 0.0, 0.056), bevel=0.003 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0),
                f"end_strap_{sx}",
                grain_axis="Y",
            )
            if lod < 2:
                # Deck-bolting lug foot flush at z = 0.0
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.044, 0.088, 0.016), center=(sx * (0.5 * rack_len + 0.024), 0.0, 0.008), bevel=0.003, bevel_segs=1),
                    f"deck_lug_{sx}",
                    grain_axis="X",
                )
            if lod == 0:
                # Forged hex deck bolt
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder((sx * (0.5 * rack_len + 0.026), 0.0, 0.014), (sx * (0.5 * rack_len + 0.026), 0.0, 0.032), 0.012, 0.011, segments=6, cap_bevel=0.002),
                    f"deck_bolt_{sx}",
                    preserve_uv0=True,
                )

        # 6 cast-iron round shot (106 mm dia = r 0.053 m) seated snugly inside the 6 countersunk oak seats!
        u_segs = 18 if lod == 0 else (10 if lod == 1 else 6)
        v_segs = 12 if lod == 0 else (7 if lod == 1 else 4)
        shot_r = 0.053
        shot_z = base_h + shot_r - 0.001  # bottom at 0.067 m inside socket, top at 0.173 m
        for i in range(n_shot):
            sx = (-0.5 * (n_shot - 1) + i) * pitch
            acc.add_bmesh(
                "surface:iron",
                make_sphere((sx, 0.0, shot_z), shot_r, u_segs=u_segs, v_segs=v_segs),
                f"shot_{i}",
                preserve_uv0=True,
                wear_flat=0.52 + 0.04 * (i % 3),
            )

    solids = [
        solid_minmax_bl((-0.49, -0.115, 0.0), (0.49, 0.115, 0.118)),
        solid_minmax_bl((-0.42, -0.06, 0.112), (0.42, 0.06, 0.176)),
    ]
    return export_prop("shot_rack", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 7. MATCH_TUB — Hooped oak truncated-cone water tub with notched rim cutouts & slow-match cords
#    Ref: Lavery (1987) p. 141; NMM Greenwich RN c. 1800 conical match tub.
#    Dimensions: 0.46 m base dia tapering to 0.36 m rim dia, 0.44 m tall.
# ---------------------------------------------------------------------------
def build_match_tub(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        r_bot = 0.230
        r_top = 0.180
        tub_h = 0.440
        wall_t = 0.022

        # 1. Coopered conical staves (14 individual beveled staves at LOD0, 8 at LOD1, solid cone at LOD2)
        if lod < 2:
            n_staves = 14 if lod == 0 else 8
            for k in range(n_staves):
                a0 = 2.0 * math.pi * k / n_staves
                a1 = 2.0 * math.pi * (k + 1) / n_staves
                z_samples = [
                    (0.000, r_bot - wall_t, r_bot),
                    (0.220, 0.5 * (r_bot + r_top) - wall_t, 0.5 * (r_bot + r_top)),
                    (tub_h, r_top - wall_t, r_top),
                ] if lod == 0 else [
                    (0.000, r_bot - wall_t, r_bot),
                    (tub_h, r_top - wall_t, r_top),
                ]
                bm_s = make_stave(
                    z_samples,
                    a0,
                    a1,
                    gap_ang=0.009 if lod == 0 else 0.006,
                    bevel=0.0032 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                mat = "surface:deck" if k % 3 != 0 else "surface:spar"
                acc.add_bmesh(mat, bm_s, f"stave_{k}", grain_axis="Z", board_idx=k)
        else:
            acc.add_bmesh(
                "surface:deck",
                make_lathe([(0.000, r_bot), (tub_h - 0.01, r_top), (tub_h, r_top - 0.018)], segments=8),
                "tub_body_lod2",
                preserve_uv0=True,
            )

        # Recessed oak bottom head (z = 0.028 .. 0.056 m)
        if lod < 2:
            acc.add_bmesh(
                "surface:deck",
                make_lathe([(0.028, r_bot - 0.018), (0.056, r_bot - 0.022)], segments=14 if lod == 0 else 8),
                "bottom_head",
                grain_axis="X",
            )

        # 2. Recessed notched wooden match-holder collar inside rim (4 V-notched cutouts around perimeter!)
        # 4 beveled quarter-arc wooden sectors leaving 4 clear radial cutouts for hanging smoldering slow-match.
        if lod < 2:
            collar_z0, collar_z1 = 0.392, 0.418
            for q in range(4):
                a_start = q * 0.5 * math.pi + 0.22
                a_end = (q + 1) * 0.5 * math.pi - 0.22
                pts_2d = []
                arc_n = 5 if lod == 0 else 3
                r_out = r_top - 0.016
                r_in = 0.088
                for j in range(arc_n + 1):
                    a = a_start + (a_end - a_start) * (j / arc_n)
                    pts_2d.append((r_out * math.cos(a), r_out * math.sin(a)))
                for j in range(arc_n, -1, -1):
                    a = a_start + (a_end - a_start) * (j / arc_n)
                    pts_2d.append((r_in * math.cos(a), r_in * math.sin(a)))
                acc.add_bmesh(
                    "surface:spar",
                    make_extruded_poly(pts_2d, collar_z0, collar_z1, bevel=0.0035 if lod == 0 else 0.002, bevel_segs=1),
                    f"notched_collar_{q}",
                    grain_axis="X",
                    board_idx=q,
                )
        else:
            # LOD2 top collar ring (keeps surface:spar present)
            acc.add_bmesh(
                "surface:spar",
                make_hollow_ring([(0.395, 0.110), (0.395, r_top - 0.012), (0.420, r_top - 0.012), (0.420, 0.110)], segments=6),
                "collar_lod2",
                preserve_uv0=True,
            )

        # 3. Three forged iron tapered hoops wrapping the conical staves
        hoop_segs = 24 if lod == 0 else (12 if lod == 1 else 6)
        hoops = ((0.082, 0.028), (0.235, 0.026), (0.376, 0.028)) if lod < 2 else ((0.22, 0.036),)
        for hi, (hz, hh) in enumerate(hoops):
            r_lo = r_bot + (r_top - r_bot) * ((hz - 0.5 * hh) / tub_h)
            r_hi = r_bot + (r_top - r_bot) * ((hz + 0.5 * hh) / tub_h)
            t_h = 0.0075
            h_prof = [
                (hz - 0.5 * hh, r_lo - 0.002),
                (hz - 0.5 * hh, r_lo + t_h),
                (hz + 0.5 * hh, r_hi + t_h),
                (hz + 0.5 * hh, r_hi - 0.002),
            ]
            acc.add_bmesh("surface:iron", make_hollow_ring(h_prof, segments=hoop_segs), f"hoop_{hi}", preserve_uv0=True, wear_flat=0.60)
            if lod == 0:
                # Riveted hoop lap boss
                r_mid = 0.5 * (r_lo + r_hi) + t_h
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.012, 0.028, hh + 0.004), center=(r_mid, 0.0, hz), bevel=0.0025, bevel_segs=1),
                    f"hoop_lap_{hi}",
                    grain_axis="Z",
                )

        # 4. Coiled slow-match linstock cords resting inside & draped through rim cutouts + charred tips
        r_segs = 7 if lod == 0 else (5 if lod == 1 else 3)
        cap_s = "round" if lod < 2 else "flat"
        coil_pts = []
        coil_n = 36 if lod == 0 else (16 if lod == 1 else 6)
        for j in range(coil_n + 1):
            u = j / coil_n
            ang = u * (2.6 if lod < 2 else 1.2) * 2.0 * math.pi
            r_c = 0.055 + 0.072 * u
            z_c = 0.422 + 0.008 * math.sin(ang * 2.0)
            coil_pts.append((r_c * math.cos(ang), r_c * math.sin(ang), z_c))
        acc.add_bmesh(
            "surface:rope",
            make_tube(coil_pts, radius=0.0095, radial_segs=r_segs, closed=False, twist_lobes=3 if lod == 0 else 0, twist_amp=0.14, twist_pitch=0.045, cap_style=cap_s),
            "slow_match_coil",
            preserve_uv0=True,
        )
        # Draped smoldering match ends seated in the rim notches with dark charred tips (`surface:rope/tarred`)
        notch_angles = (0.0, 0.5 * math.pi, math.pi) if lod < 2 else (0.0,)
        for ni, na in enumerate(notch_angles):
            ca, sa = math.cos(na), math.sin(na)
            tail_pts = [
                (0.115 * ca, 0.115 * sa, 0.424),
                (0.155 * ca, 0.155 * sa, 0.432),
                (0.172 * ca, 0.172 * sa, 0.415),
                (0.158 * ca, 0.158 * sa, 0.370),
            ]
            if lod < 2:
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(tail_pts[:3], radius=0.009, radial_segs=r_segs, closed=False, cap_style=cap_s),
                    f"match_tail_{ni}",
                    preserve_uv0=True,
                )
            acc.add_bmesh(
                "surface:rope/tarred",
                make_tube(tail_pts[2:], radius=0.0092, radial_segs=r_segs, closed=False, cap_style=cap_s),
                f"match_char_{ni}",
                preserve_uv0=True,
            )

        # Twin braided side lifting beckets at LOD0/1
        if lod < 2:
            for side_i, sy in enumerate((-1.0, 1.0)):
                r_att = r_bot + (r_top - r_bot) * (0.29 / tub_h)
                b_pts = []
                for j in range(9):
                    u = j / 8.0
                    a = (0.5 * math.pi if sy > 0 else -0.5 * math.pi) + (-0.28 + 0.56 * u)
                    rad = r_att + 0.010 + 0.022 * math.sin(math.pi * u)
                    z = 0.305 - 0.048 * math.sin(math.pi * u)
                    b_pts.append((rad * math.cos(a), rad * math.sin(a), z))
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(b_pts, radius=0.0095, radial_segs=6 if lod == 0 else 4, closed=False),
                    f"becket_{side_i}",
                    preserve_uv0=True,
                )

    solids = [
        solid_frustum_bl(0.0, 0.236, 0.445, 0.186, sides=8),
    ]
    return export_prop("match_tub", _build, solids, out_dir, lod_screen_heights=(0.32, 0.12, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 8. HANDSPIKE — Heavy 1.80 m tapered ash gun-training lever with beveled square shoe & iron-shod toe
#    Ref: Lavery (1987) p. 136 (6-foot ash gun handspike).
#    Dimensions: 0.095 m x 0.095 m shoe, 1.80 m tall.
# ---------------------------------------------------------------------------
def build_handspike(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev = 0.008 if lod == 0 else (0.005 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # 1. Forged iron-shod toe sole plate + upturned pry-lip + twin side iron straps (z = 0.000 .. 0.24 m)
        acc.add_bmesh(
            "surface:iron",
            make_beveled_box((0.088, 0.092, 0.018), center=(0.0, 0.0, 0.009), bevel=0.0035 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0),
            "iron_sole",
            grain_axis="Y",
            wear_flat=0.68,
        )
        # Upturned front pry-shoe iron face (beveled wedge edge facing -Y)
        if lod < 2:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box(
                    (0.088, 0.014, 0.165),
                    center=(0.0, -0.044, 0.092),
                    rot_euler=(0.08, 0.0, 0.0),
                    bevel=0.003,
                    bevel_segs=1,
                ),
                "iron_toe_plate",
                grain_axis="Z",
            )
            # Twin side iron reinforcing straps wrapping up the square ash shoe
            for sx in (-0.044, 0.044):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.012, 0.046, 0.230), center=(sx, 0.0, 0.128), bevel=0.0025, bevel_segs=1),
                    f"iron_strap_{sx}",
                    grain_axis="Z",
                )
            if lod == 0:
                for bz in (0.075, 0.155, 0.215):
                    acc.add_bmesh(
                        "surface:iron",
                        make_cylinder((-0.054, 0.0, bz), (0.054, 0.0, bz), 0.0065, 0.0065, segments=6, cap_bevel=0.0018),
                        f"shoe_bolt_{bz}",
                        preserve_uv0=True,
                    )

        # 2. Heavy beveled square ash shoe (z = 0.016 .. 0.50 m, 84 x 84 mm, wedged back/front)
        acc.add_bmesh(
            "surface:spar/ash",
            make_beveled_box((0.084, 0.084, 0.484), center=(0.0, 0.0, 0.258), bevel=bev, bevel_segs=bsegs),
            "square_shoe",
            grain_axis="Z",
        )

        # 3. Chamfered octagonal-to-round transition collar + long tapered ash lever shaft (z = 0.48 .. 1.80 m)
        shaft_segs = 18 if lod == 0 else (10 if lod == 1 else 6)
        shaft_prof = [
            (0.480, 0.045),
            (0.540, 0.040),
            (0.620, 0.036),
            (1.200, 0.030),
            (1.740, 0.024),
            (1.775, 0.025),
            (1.792, 0.021),
            (1.800, 0.011),
        ] if lod < 2 else [
            (0.480, 0.044),
            (0.620, 0.036),
            (1.785, 0.024),
            (1.800, 0.014),
        ]
        acc.add_bmesh(
            "surface:spar/ash",
            make_lathe(shaft_prof, segments=shaft_segs),
            "lever_shaft",
            grain_axis="Z",
            preserve_uv0=True,
        )

    solids = [
        solid_minmax_bl((-0.052, -0.052, 0.0), (0.052, 0.052, 0.50)),
        solid_frustum_bl(0.48, 0.044, 1.80, 0.026, sides=8),
    ]
    return export_prop("handspike", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 9. GUN_TACKLES — Stropped double & single wooden gun-tackle blocks with iron hooks,
#    reeved hemp falls & neatly Flemish-coiled loose bitter end resting on deck.
#    Calibrated to `detail.mjs` lines 279-291 (6.7-8.5 in gun tackle blocks + 17 mm falls).
#    Dimensions: 1.16 m L x 0.60 m W x 0.14 m H.
# ---------------------------------------------------------------------------
def _add_tackle_block(
    acc: PartAccumulator,
    center: tuple[float, float, float],
    is_double: bool,
    hook_dir_x: float,
    tag: str,
) -> None:
    """Build a horizontal deck-resting wooden tackle block (single or double) with sheaves, strop, pin & iron hook."""
    lod = acc.lod
    cx, cy, cz = center
    rx = 0.112 if is_double else 0.102  # half-length along X
    ry = 0.072 if is_double else 0.065  # half-width along Y
    cheek_t = 0.020
    slot_w = 0.024
    total_h = (3 * cheek_t + 2 * slot_w) if is_double else (2 * cheek_t + slot_w)  # 0.108 m or 0.064 m
    oval_segs = 18 if lod == 0 else (8 if lod == 1 else 6)
    bev = 0.0055 if lod == 0 else (0.003 if lod == 1 else 0.0)
    bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

    pts_oval = _oval_pts_2d(rx, ry, oval_segs)
    if lod == 0:
        # Stacked horizontal oak cheeks lying on deck (lowest face sits above tarred strop -> min_z >= 0)
        z_cursor = cz - 0.5 * total_h
        n_cheeks = 3 if is_double else 2
        for ci in range(n_cheeks):
            bm_c = make_extruded_poly(pts_oval, z_cursor, z_cursor + cheek_t, bevel=bev, bevel_segs=bsegs)
            bmesh_transform(bm_c, Matrix.Translation(Vector((cx, cy, 0.0))))
            acc.add_bmesh("surface:spar", bm_c, f"{tag}_cheek_{ci}", grain_axis="X", board_idx=ci)
            z_cursor += cheek_t + slot_w
        # End spacer blocks uniting cheeks at both ends of mortise
        for sx in (-1.0, 1.0):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (0.036, 0.066, total_h - 0.012),
                    center=(cx + sx * (rx - 0.026), cy, cz),
                    bevel=0.004,
                    bevel_segs=1,
                ),
                f"{tag}_spacer_{sx}",
                grain_axis="X",
            )
    else:
        bm_shell = make_extruded_poly(pts_oval, cz - 0.5 * total_h, cz + 0.5 * total_h, bevel=bev, bevel_segs=bsegs)
        bmesh_transform(bm_shell, Matrix.Translation(Vector((cx, cy, 0.0))))
        acc.add_bmesh("surface:spar", bm_shell, f"{tag}_shell_lod", grain_axis="X")

    # Lignum vitae grooved sheaves (1 or 2) inside mortise slots
    sheave_segs = 18 if lod == 0 else (8 if lod == 1 else 5)
    n_sheaves = (2 if is_double else 1) if lod < 2 else (1 if is_double else 0)
    for si in range(n_sheaves):
        sz = cz + ((-0.5 * (cheek_t + slot_w)) + si * (cheek_t + slot_w) if (is_double and lod < 2) else 0.0)
        sh_r = ry - 0.008
        sh_prof = [
            (-0.0095, sh_r - 0.003),
            (-0.0075, sh_r),
            (0.0000, sh_r - 0.007),  # rope score groove
            (0.0075, sh_r),
            (0.0095, sh_r - 0.003),
        ] if lod == 0 else [
            (-0.009, sh_r),
            (0.009, sh_r),
        ]
        bm_sh = make_lathe(sh_prof, segments=sheave_segs, center=(cx, cy, sz), axis="Z")
        acc.add_bmesh("surface:spar/dark", bm_sh, f"{tag}_sheave_{si}", preserve_uv0=True)

    # Forged iron axle pin passing through cheeks & sheaves
    if lod < 2:
        pin_segs = 10 if lod == 0 else 6
        acc.add_bmesh(
            "surface:iron",
            make_cylinder((cx, cy, cz - 0.5 * total_h - 0.008), (cx, cy, cz + 0.5 * total_h + 0.008), 0.011, 0.011, segments=pin_segs, cap_bevel=0.0025),
            f"{tag}_pin",
            preserve_uv0=True,
        )

    # Tarred hemp rope strop looping cleanly around the shell perimeter (in XY plane at z = cz)
    if lod < 2 or is_double:
        strop_n = 24 if lod == 0 else (10 if lod == 1 else 6)
        strop_pts = []
        for k in range(strop_n):
            a = 2.0 * math.pi * k / strop_n
            ex = (rx + 0.012) * math.cos(a)
            if ex * hook_dir_x > 0:
                ex *= 1.24
            ey = (ry + 0.011) * math.sin(a)
            strop_pts.append((cx + ex, cy + ey, cz))
        acc.add_bmesh(
            "surface:rope/tarred",
            make_tube(
                strop_pts,
                radius=0.0105,
                radial_segs=7 if lod == 0 else (4 if lod == 1 else 3),
                closed=True,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.14,
                twist_pitch=0.050,
            ),
            f"{tag}_strop",
            preserve_uv0=True,
        )

    # Forged iron tackle hook extending outward along hook_dir_x (J-hook resting naturally in XY plane)
    hx0 = cx + hook_dir_x * (rx * 1.28)
    if lod < 2:
        hook_pts = [
            (hx0 - hook_dir_x * 0.012, cy, cz),
            (hx0 + hook_dir_x * 0.036, cy, cz),
            (hx0 + hook_dir_x * 0.088, cy + 0.018, cz),
            (hx0 + hook_dir_x * 0.118, cy - 0.006, cz),
            (hx0 + hook_dir_x * 0.106, cy - 0.044, cz),
            (hx0 + hook_dir_x * 0.068, cy - 0.050, cz),
            (hx0 + hook_dir_x * 0.048, cy - 0.028, cz),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_tube(
                hook_pts,
                radius=lambda u: 0.0095 + 0.003 * math.sin(math.pi * u) - 0.003 * (u ** 2),
                radial_segs=8 if lod == 0 else 4,
                closed=False,
                cap_style="round",
            ),
            f"{tag}_hook",
            preserve_uv0=True,
        )
    else:
        acc.add_bmesh(
            "surface:iron",
            make_beveled_box((0.110, 0.046, 0.020), center=(hx0 + hook_dir_x * 0.048, cy - 0.012, cz), bevel=0.0, bevel_segs=0),
            f"{tag}_hook_lod2",
            grain_axis="X",
        )


def build_gun_tackles(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        # Double block at (-0.32, -0.15, 0.062) and Single block at (+0.28, -0.15, 0.042), resting flush on deck!
        dbl_c = (-0.32, -0.15, 0.062)
        sgl_c = (0.28, -0.15, 0.042)
        _add_tackle_block(acc, dbl_c, is_double=True, hook_dir_x=-1.0, tag="double")
        _add_tackle_block(acc, sgl_c, is_double=False, hook_dir_x=1.0, tag="single")

        # 3 reeved parts of 17 mm hemp tackle fall running between double and single blocks
        rope_r = 0.0085
        r_segs = 7 if lod == 0 else (4 if lod == 1 else 3)
        cap_s = "round" if lod < 2 else "flat"
        fall_specs = [
            # (y_off, z_dbl, z_sgl)
            (-0.048, 0.078, 0.036),
            (0.000, 0.034, 0.036),
            (0.048, 0.078, 0.036),
        ] if lod < 2 else [
            (0.000, 0.056, 0.036),
        ]
        for fi, (yo, zd, zs) in enumerate(fall_specs):
            n_f = 12 if lod == 0 else (5 if lod == 1 else 2)
            pts = []
            for j in range(n_f + 1):
                u = j / n_f
                x = (dbl_c[0] + 0.05) + u * ((sgl_c[0] - 0.05) - (dbl_c[0] + 0.05))
                y = -0.15 + yo * (1.0 - 0.12 * math.sin(math.pi * u))
                sag = -0.014 * math.sin(math.pi * u)
                z = max(rope_r, zd + u * (zs - zd) + sag)
                pts.append((x, y, z))
            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    pts,
                    radius=rope_r if lod < 2 else 0.018,
                    radial_segs=r_segs,
                    closed=False,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.14,
                    twist_pitch=0.050,
                    cap_style=cap_s,
                ),
                f"fall_{fi}",
                preserve_uv0=True,
            )

        # Hauling part leading tangentially out of double block into a neat 5-turn flat Flemish deck coil!
        coil_cx, coil_cy = 0.05, 0.14
        if lod < 2:
            coil_z0 = rope_r * 1.15
            r_outer = 0.180
            r_inner = 0.042
            # At ang = pi, clockwise spiral starts at (coil_cx - r_outer, coil_cy) = (-0.130, 0.14) moving in +Y!
            coil_pts = [
                (dbl_c[0] + 0.04, dbl_c[1] + 0.055, 0.040),
                (-0.21, -0.03, 0.024),
                (-0.155, 0.05, coil_z0 + 0.002),
                (-0.134, 0.10, coil_z0),
            ]
            turns = 5.0 if lod == 0 else 3.2
            n_coil = 90 if lod == 0 else 28
            for j in range(n_coil + 1):
                u = j / n_coil
                ang = math.pi - u * turns * 2.0 * math.pi
                rad = r_outer - u * (r_outer - r_inner)
                x = coil_cx + rad * math.cos(ang)
                y = coil_cy + rad * math.sin(ang)
                z = coil_z0 + (0.004 * (u ** 4))
                coil_pts.append((x, y, z))

            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    coil_pts,
                    radius=rope_r,
                    radial_segs=r_segs,
                    closed=False,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.14,
                    twist_pitch=0.050,
                ),
                "flemish_coil",
                preserve_uv0=True,
            )
        else:
            # LOD2 compact flat annular rope coil disc resting on deck
            acc.add_bmesh(
                "surface:rope",
                make_hollow_ring(
                    [(0.0, 0.055), (0.0, 0.185), (0.020, 0.185), (0.020, 0.055)],
                    segments=8,
                    center=(coil_cx, coil_cy, 0.0),
                    axis="Z",
                ),
                "flemish_coil_lod2",
                preserve_uv0=True,
            )

    solids = [
        solid_minmax_bl((-0.59, -0.24, 0.0), (-0.19, -0.06, 0.12)),   # double block + hook
        solid_minmax_bl((-0.20, -0.23, 0.0), (0.54, -0.07, 0.095)),   # reeved falls + single block + hook
        solid_frustum_bl(0.0, 0.195, 0.032, 0.195, sides=8, center_xy=(0.05, 0.14)),  # Flemish coil
    ]
    return export_prop("gun_tackles", _build, solids, out_dir, lod_screen_heights=(0.35, 0.12, 0.0), recipes_dir=recipes_dir)


GUN_CREW_ORDER: tuple[str, ...] = (
    "rammer",
    "sponge",
    "worm",
    "powder_box",
    "wad_basket",
    "shot_rack",
    "match_tub",
    "handspike",
    "gun_tackles",
)

GUN_CREW_PROPS = {
    "rammer": build_rammer,
    "sponge": build_sponge,
    "worm": build_worm,
    "powder_box": build_powder_box,
    "wad_basket": build_wad_basket,
    "shot_rack": build_shot_rack,
    "match_tub": build_match_tub,
    "handspike": build_handspike,
    "gun_tackles": build_gun_tackles,
}
