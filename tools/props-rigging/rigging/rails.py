"""Pin rails, deck cleats, and spare spar racks: belaying_pin_rack, cleat_staghorn, spare_spar_rack."""

from __future__ import annotations

import math
from pathlib import Path

from mathutils import Matrix

from .common import (
    PartAccumulator,
    box_solid_gltf,
    export_prop,
    make_beveled_box,
    make_cylinder_between,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_tube,
    transform_bm,
)

# Maps 2D (y, z) polygon + extrusion thickness along X -> world (X, Y, Z) with determinant +1.
MAT_2D_YZ_EXTRUDE_X = Matrix((
    (0.0, 0.0, 1.0, 0.0),
    (1.0, 0.0, 0.0, 0.0),
    (0.0, 1.0, 0.0, 0.0),
    (0.0, 0.0, 0.0, 1.0),
))


def build_belaying_pin_rack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Oak fife/pin rail section (1.12 m wide) with 6 turned hardwood pins and 3 coiled halyard falls."""
    name = "belaying_pin_rack"
    lods: dict[int, PartAccumulator] = {}

    rail_z = 0.88
    rail_w = 1.12
    rail_d = 0.145
    rail_h = 0.085
    pin_xs = [-0.45, -0.27, -0.09, 0.09, 0.27, 0.45]

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        pin_segs = 10 if lod == 0 else (6 if lod == 1 else 4)
        rope_segs = 6 if lod == 0 else (5 if lod == 1 else 4)

        # 1. Main oak pin rail (beveled plank)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((rail_w, rail_d, rail_h), center=(0.0, 0.0, rail_z), bevel=0.008, bevel_segs=bev_segs),
            "pin_rail",
            grain_axis="X",
        )

        # 2. Twin oak stanchions + foot plinths + side knee brackets + iron end straps
        for side, sx in (("l", -0.52), ("r", 0.52)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.16, 0.24, 0.06), center=(sx, 0.0, 0.03), bevel=0.006, bevel_segs=bev_segs),
                f"plinth_{side}",
                grain_axis="Y",
            )
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (0.095, 0.105, rail_z - 0.06),
                    center=(sx, 0.0, 0.06 + (rail_z - 0.06) * 0.5),
                    bevel=0.006,
                    bevel_segs=bev_segs,
                ),
                f"stanchion_{side}",
                grain_axis="Z",
            )
            if lod <= 1:
                knee_pts = [
                    (0.0, 0.06),
                    (0.14, 0.06),
                    (0.14, 0.11),
                    (0.06, 0.28),
                    (0.0, 0.28),
                ]
                bm_k = make_extruded_poly(knee_pts, -0.025, 0.025, bevel=0.004, bevel_segs=bev_segs, matrix=MAT_2D_YZ_EXTRUDE_X)
                transform_bm(bm_k, translate=(sx, 0.04, 0.0))
                acc.add_bmesh("surface:spar", bm_k, f"knee_{side}", grain_axis="Z")

                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (0.022, rail_d + 0.016, rail_h + 0.020),
                        center=(sx + (0.048 if side == "r" else -0.048), 0.0, rail_z),
                        bevel=0.003,
                        bevel_segs=bev_segs,
                    ),
                    f"end_strap_{side}",
                )
            else:
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.026, rail_d + 0.018, rail_h + 0.020), center=(sx, 0.0, rail_z), bevel=0.0, bevel_segs=0),
                    f"end_strap_{side}",
                )

        # Lower stretcher tie beam
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((rail_w - 0.10, 0.085, 0.070), center=(0.0, 0.0, 0.18), bevel=0.006, bevel_segs=bev_segs),
            "lower_tie",
            grain_axis="X",
        )

        # 3. Six turned lignum-vitae / locust belaying pins (0.41 m tall)
        if lod == 0:
            pin_profile = [
                (-0.185, 0.009),
                (-0.165, 0.013),
                (-0.045, 0.0145),
                (-0.032, 0.021),
                (0.050, 0.022),
                (0.070, 0.014),
                (0.115, 0.013),
                (0.175, 0.019),
                (0.205, 0.021),
                (0.225, 0.013),
            ]
        elif lod == 1:
            pin_profile = [
                (-0.180, 0.012),
                (-0.035, 0.019),
                (0.055, 0.020),
                (0.120, 0.013),
                (0.205, 0.020),
                (0.225, 0.012),
            ]
        else:
            pin_profile = [(-0.180, 0.015), (0.225, 0.020)]
        for pi, px in enumerate(pin_xs):
            acc.add_bmesh(
                "surface:spar/dark",
                make_lathe(pin_profile, segments=pin_segs, center=(px, 0.0, rail_z)),
                f"pin_{pi}",
                preserve_uv0=True,
            )

        # 4. Coiled natural hemp halyard falls hanging on alternating pins
        coil_pins = (0, 2, 4) if lod <= 1 else (2,)
        for ci, pi in enumerate(coil_pins):
            px = pin_xs[pi]
            hang_len = 0.48 if ci == 1 else (0.42 if ci == 0 else 0.45)
            turns = 3 if lod == 0 else (2 if lod == 1 else 1)
            for ti in range(turns):
                y_off = -0.028 - ti * 0.021 if lod <= 1 else -0.032
                r_x = 0.068 + (ti % 2) * 0.010
                n_pts = 16 if lod == 0 else (10 if lod == 1 else 6)
                pts = []
                for k in range(n_pts):
                    a = 2.0 * math.pi * k / n_pts
                    cx = px + math.sin(a) * r_x
                    cz = (rail_z + 0.08 - hang_len * 0.5) + math.cos(a) * (hang_len * 0.5)
                    cy = y_off + math.sin(2.0 * a) * 0.008
                    pts.append((cx, cy, cz))
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(pts, 0.011, radial_segs=rope_segs, closed=True),
                    f"coil_{pi}_{ti}",
                    preserve_uv0=True,
                )
            if lod <= 1:
                turn_pts = [
                    (px - 0.026, -0.005, rail_z + 0.095),
                    (px + 0.026, 0.026, rail_z + 0.085),
                    (px + 0.026, -0.028, rail_z - 0.075),
                    (px - 0.026, 0.026, rail_z - 0.085),
                    (px - 0.026, -0.025, rail_z + 0.090),
                ]
                acc.add_bmesh(
                    "surface:rope",
                    make_tube(turn_pts, 0.0105, radial_segs=rope_segs, closed=False),
                    f"belay_turn_{pi}",
                    preserve_uv0=True,
                )

        lods[lod] = acc

    solids = [
        box_solid_gltf((-0.52, 0.0, 0.44), (0.16, 0.24, 0.88)),
        box_solid_gltf((0.52, 0.0, 0.44), (0.16, 0.24, 0.88)),
        box_solid_gltf((0.0, 0.0, rail_z + 0.04), (rail_w, rail_d + 0.04, 0.36)),
        box_solid_gltf((0.0, -0.05, 0.56), (0.98, 0.14, 0.52)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))


def build_cleat_staghorn(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Bolted oak bolster & forged-iron staghorn deck cleat (0.54 m horns) with figure-eight hawser turns."""
    name = "cleat_staghorn"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        rope_segs = 8 if lod == 0 else (5 if lod == 1 else 4)

        # 1. Beveled oak bolster pad seated at z = 0
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.46, 0.18, 0.046), center=(0.0, 0.0, 0.023), bevel=0.007, bevel_segs=bev_segs),
            "oak_bolster",
            grain_axis="X",
        )

        # 2. Forged iron base plate + 4 square bolt heads
        acc.add_bmesh(
            "surface:iron",
            make_beveled_box((0.36, 0.12, 0.020), center=(0.0, 0.0, 0.056), bevel=0.004, bevel_segs=bev_segs),
            "iron_base",
            grain_axis="X",
        )
        if lod <= 1:
            for bi, (bx, by) in enumerate(((-0.145, -0.036), (0.145, -0.036), (-0.145, 0.036), (0.145, 0.036))):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.022, 0.022, 0.016), center=(bx, by, 0.072), bevel=0.003, bevel_segs=bev_segs),
                    f"bolt_{bi}",
                )

        # 3. Twin splayed forged uprights supporting curved staghorn arms
        for side, sx in (("l", -0.092), ("r", 0.092)):
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.052, 0.056, 0.125), center=(sx, 0.0, 0.122), bevel=0.006, bevel_segs=bev_segs),
                f"upright_{side}",
                grain_axis="Z",
            )

        horn_pts = (
            [
                (-0.270, 0.0, 0.215),
                (-0.220, 0.0, 0.194),
                (-0.155, 0.0, 0.184),
                (-0.080, 0.0, 0.181),
                (0.0, 0.0, 0.180),
                (0.080, 0.0, 0.181),
                (0.155, 0.0, 0.184),
                (0.220, 0.0, 0.194),
                (0.270, 0.0, 0.215),
            ]
            if lod == 0
            else [
                (-0.268, 0.0, 0.214),
                (-0.145, 0.0, 0.186),
                (0.0, 0.0, 0.180),
                (0.145, 0.0, 0.186),
                (0.268, 0.0, 0.214),
            ]
        )
        acc.add_bmesh(
            "surface:iron",
            make_tube(horn_pts, lambda s: 0.017 + 0.013 * (1.0 - abs(2.0 * s - 1.0)), radial_segs=rope_segs),
            "staghorn_arms",
        )

        # 4. Belayed 28 mm hemp hawser: full round turn + figure-eight crossing + bitter ends resting on deck
        base_wrap = [
            (-0.140, -0.050, 0.105),
            (-0.070, -0.060, 0.100),
            (0.0, -0.062, 0.100),
            (0.070, -0.060, 0.100),
            (0.140, -0.050, 0.105),
            (0.155, 0.0, 0.125),
            (0.140, 0.050, 0.105),
            (0.070, 0.060, 0.100),
            (0.0, 0.062, 0.100),
            (-0.070, 0.060, 0.100),
            (-0.140, 0.050, 0.105),
            (-0.155, 0.0, 0.125),
        ] if lod == 0 else [
            (-0.140, -0.050, 0.105),
            (0.0, -0.062, 0.100),
            (0.140, -0.050, 0.105),
            (0.155, 0.0, 0.125),
            (0.140, 0.050, 0.105),
            (0.0, 0.062, 0.100),
            (-0.140, 0.050, 0.105),
            (-0.155, 0.0, 0.125),
        ]
        acc.add_bmesh(
            "surface:rope",
            make_tube(
                base_wrap,
                0.015,
                radial_segs=rope_segs,
                closed=True,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.10,
                twist_pitch=0.055,
            ),
            "hawser_base_turn",
            preserve_uv0=True,
        )

        fig8_pts = (
            [
                (-0.205, 0.135, 0.015),
                (-0.185, 0.070, 0.088),
                (-0.185, -0.036, 0.155),
                (-0.145, -0.050, 0.200),
                (0.0, 0.0, 0.222),
                (0.145, 0.050, 0.200),
                (0.185, 0.025, 0.145),
                (0.145, -0.050, 0.195),
                (0.0, 0.0, 0.238),
                (-0.145, 0.050, 0.200),
                (-0.165, 0.055, 0.115),
                (0.195, -0.145, 0.015),
            ]
            if lod <= 1
            else [
                (-0.190, 0.060, 0.016),
                (-0.165, -0.045, 0.195),
                (0.0, 0.0, 0.226),
                (0.165, 0.045, 0.195),
                (0.185, -0.085, 0.016),
            ]
        )
        acc.add_bmesh(
            "surface:rope",
            make_tube(fig8_pts, 0.0145, radial_segs=rope_segs, twist_lobes=3 if lod == 0 else 0, twist_amp=0.11, twist_pitch=0.055),
            "hawser_fig8",
            preserve_uv0=True,
        )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.03), (0.46, 0.18, 0.06)),
        box_solid_gltf((0.0, 0.0, 0.15), (0.54, 0.14, 0.19)),
        box_solid_gltf((0.0, 0.0, 0.02), (0.44, 0.30, 0.04)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.28, 0.09, 0.0))


def build_spare_spar_rack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Lashed bundle of 3 tapered spare spars (1 topmast + 2 stunsail booms) on twin notched oak crutches."""
    name = "spare_spar_rack"
    lods: dict[int, PartAccumulator] = {}

    crutch_xs = (-1.12, 1.12)
    spar_y_low = 0.115
    crutch_h = 0.32
    seat_z = 0.23
    top_z = seat_z + 0.118

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        spar_segs = 14 if lod == 0 else (8 if lod == 1 else 5)
        rope_segs = 6 if lod == 0 else 4

        # 1. Twin notched oak deck crutches (sole at z=0) + corner iron bolt caps
        notch_pts = (
            [
                (-0.34, 0.0),
                (0.34, 0.0),
                (0.31, crutch_h),
                (0.21, crutch_h),
                (0.16, seat_z - 0.04),
                (0.05, seat_z - 0.04),
                (0.0, seat_z + 0.015),
                (-0.05, seat_z - 0.04),
                (-0.16, seat_z - 0.04),
                (-0.21, crutch_h),
                (-0.31, crutch_h),
            ]
            if lod <= 1
            else [
                (-0.34, 0.0),
                (0.34, 0.0),
                (0.31, crutch_h),
                (0.19, seat_z - 0.04),
                (-0.19, seat_z - 0.04),
                (-0.31, crutch_h),
            ]
        )
        for ci, cx in enumerate(crutch_xs):
            bm_cr = make_extruded_poly(notch_pts, -0.052, 0.052, bevel=0.007 if lod == 0 else 0.0, bevel_segs=bev_segs, matrix=MAT_2D_YZ_EXTRUDE_X)
            transform_bm(bm_cr, translate=(cx, 0.0, 0.0))
            acc.add_bmesh("surface:spar/dark", bm_cr, f"crutch_{ci}", grain_axis="Y")

            if lod <= 1:
                for side_y in (-0.27, 0.27):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.118, 0.022, 0.09), center=(cx, side_y, crutch_h - 0.055), bevel=0.003, bevel_segs=bev_segs),
                        f"crutch_strap_{ci}_{'p' if side_y < 0 else 's'}",
                    )
            else:
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.118, 0.030, 0.09), center=(cx, 0.27, crutch_h - 0.055), bevel=0.0, bevel_segs=0),
                    f"crutch_strap_{ci}",
                )

        # 2. Lower pair of tapered stunsail booms (3.30 m long, r=0.052 -> 0.039 m)
        for bi, by in enumerate((-spar_y_low, spar_y_low)):
            acc.add_bmesh(
                "surface:spar",
                make_cylinder_between((-1.65, by, seat_z + 0.012), (1.65, by, seat_z + 0.008), 0.052, 0.039, segments=spar_segs, bevel_end=(lod <= 1)),
                f"stunsail_boom_{bi}",
                grain_axis="X",
            )
            if lod <= 1:
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring(
                        [(0.0, 0.039), (0.0, 0.047), (0.036, 0.047), (0.036, 0.039)],
                        segments=10 if lod == 0 else 6,
                        center=(1.58, by, seat_z + 0.008),
                        axis="X",
                    ),
                    f"boom_ferrule_{bi}",
                    preserve_uv0=True,
                )

        # 3. Upper central tapered spare topmast (3.60 m long, r=0.072 -> 0.054 m) resting in saddle
        acc.add_bmesh(
            "surface:spar",
            make_cylinder_between((-1.80, 0.0, top_z + 0.005), (1.80, 0.0, top_z - 0.005), 0.072, 0.054, segments=spar_segs, bevel_end=(lod <= 1)),
            "spare_topmast",
            grain_axis="X",
        )
        # Squared chamfered fid/heel block at butt end (-X)
        acc.add_bmesh(
            "surface:spar/dark",
            make_beveled_box((0.20, 0.112, 0.112), center=(-1.72, 0.0, top_z + 0.005), bevel=0.008, bevel_segs=bev_segs),
            "topmast_heel",
            grain_axis="X",
        )
        # Iron ferrule band near topmast head
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(
                    [(0.0, 0.055), (0.0, 0.064), (0.044, 0.064), (0.044, 0.055)],
                    segments=12 if lod == 0 else 6,
                    center=(1.68, 0.0, top_z - 0.004),
                    axis="X",
                ),
                "topmast_ferrule",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(0.0, 0.064), (0.044, 0.064)], segments=5, center=(1.68, 0.0, top_z - 0.004), axis="X"),
                "topmast_ferrule",
                preserve_uv0=True,
            )

        # 4. Tarred rope lashings binding the spar pyramid tight across the crutches + center
        lash_xs = (-1.12, 0.0, 1.12) if lod <= 1 else (0.0,)
        for li, lx in enumerate(lash_xs):
            pts = (
                [
                    (lx, -0.175, seat_z - 0.01),
                    (lx, -0.125, seat_z + 0.08),
                    (lx, -0.078, top_z + 0.065),
                    (lx, 0.0, top_z + 0.082),
                    (lx, 0.078, top_z + 0.065),
                    (lx, 0.125, seat_z + 0.08),
                    (lx, 0.175, seat_z - 0.01),
                    (lx, 0.135, seat_z - 0.055),
                    (lx, 0.0, seat_z - 0.060),
                    (lx, -0.135, seat_z - 0.055),
                ]
                if lod <= 1
                else [
                    (lx, -0.175, seat_z - 0.01),
                    (lx, -0.082, top_z + 0.065),
                    (lx, 0.082, top_z + 0.065),
                    (lx, 0.175, seat_z - 0.01),
                    (lx, 0.0, seat_z - 0.060),
                ]
            )
            turns = 2 if lod == 0 else 1
            for ti in range(turns):
                dx = (ti - 0.5) * 0.026 if turns == 2 else 0.0
                shifted = [(p[0] + dx, p[1], p[2]) for p in pts]
                acc.add_bmesh(
                    "surface:rope/tarred",
                    make_tube(shifted, 0.012, radial_segs=rope_segs, closed=True),
                    f"lashing_{li}_{ti}",
                    preserve_uv0=True,
                )

        lods[lod] = acc

    solids = [
        box_solid_gltf((crutch_xs[0], 0.0, crutch_h * 0.5), (0.12, 0.68, crutch_h)),
        box_solid_gltf((crutch_xs[1], 0.0, crutch_h * 0.5), (0.12, 0.68, crutch_h)),
        box_solid_gltf((0.0, -spar_y_low, seat_z + 0.01), (3.32, 0.11, 0.11)),
        box_solid_gltf((0.0, spar_y_low, seat_z + 0.01), (3.32, 0.11, 0.11)),
        box_solid_gltf((0.0, 0.0, top_z), (3.62, 0.15, 0.15)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))
