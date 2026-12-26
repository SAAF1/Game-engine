"""Procedural headless Blender (bpy 5.3.1) builders for the 6 Fixed Land & Coast Props.

Upgraded onto the shared `PartAccumulator` real-meter PBR surface & UV pipeline:
- Real `surface:stone` (`seaside_rock`) & `surface:stone/mortar` on `well` and `trough` (replacing flat `painted/stone`).
- Directional real-meter wood grain (`surface:spar`, `surface:deck`, `surface:tarred`, `surface:painted/*`)
  respecting `assets/surfaces/*.surface.json` `size`, `grain` (`u`/`v`), and `boards` strips.
- Helical 3-strand rope (`surface:rope`) on `well` windlass & `beach_boat` bow painter.
- Exact LOD0/LOD1/LOD2 material parity, watertight manifold geometry, beveled light-catching edges,
  `min_y == 0.000 m`, `<= 6,000 / <= 1,500 / <= 300` tris, and `<= 12` convex collision solids.

Historical references:
- J.C. Loudon, *An Encyclopaedia of Agriculture* (1825), §§2988-3005 (post-and-rail fence & five-bar gate).
- George Sturt, *The Wheelwright's Shop* (1923); Museum of English Rural Life (MERL) two-wheel handcart & stone troughs.
- Weald & Downland Living Museum timber-framed stone wellheads.
- E.J. March, *Inshore Craft of Britain* (1970); NMM Greenwich 12-ft clinker coastal dinghy.
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

from gun_crew.common import (
    PartAccumulator,
    export_prop,
    make_beam,
    make_beveled_box,
    make_cylinder,
    make_extruded_poly,
    make_hollow_basin,
    make_hollow_ring,
    make_lathe,
    make_swept_plank,
    make_tube,
    solid_hull_bl,
    solid_minmax_bl,
)


def _rot_axes(rot_euler: tuple[float, float, float]) -> tuple[Vector, Vector, Vector]:
    rm = Euler(rot_euler, "XYZ").to_matrix()
    return (rm @ Vector((1, 0, 0)), rm @ Vector((0, 1, 0)), rm @ Vector((0, 0, 1)))


# ---------------------------------------------------------------------------
# 1. FENCE — 3-rail mortised oak post-and-rail fence section
#    Dimensions: 2.55 m W x 0.18 m D x 1.12 m H.
# ---------------------------------------------------------------------------
def build_fence(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        post_x = 1.20
        post_w = 0.135
        post_h = 1.07
        bev = 0.009 if lod == 0 else (0.006 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # Twin oak posts with tarred ground-contact collars and pyramid rain-shedding caps
        for pi, sx in enumerate((-post_x, post_x)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((post_w, post_w, post_h), center=(sx, 0.0, 0.5 * post_h), bevel=bev, bevel_segs=bsegs),
                f"post_{pi}",
                grain_axis="Z",
                board_idx=pi,
            )
            # Ground-contact tarred base collar (prevents rot; kept across all LODs for material parity)
            acc.add_bmesh(
                "surface:tarred",
                make_beveled_box(
                    (post_w + 0.014, post_w + 0.014, 0.18),
                    center=(sx, 0.0, 0.09),
                    bevel=0.006 if lod < 2 else 0.0,
                    bevel_segs=1 if lod < 2 else 0,
                ),
                f"tar_collar_{pi}",
                grain_axis="Z",
                wear_flat=0.62,
            )
            if lod < 2:
                cap_h = 0.055
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe(
                        [(0.0, post_w * 0.72), (0.012, post_w * 0.72), (cap_h, 0.016)],
                        segments=4,
                        center=(sx, 0.0, post_h - 0.005),
                        axis="Z",
                        phase_rad=math.pi / 4.0,
                    ),
                    f"post_cap_{pi}",
                    grain_axis="Z",
                )

        # Three weathered horizontal split rails mortised into the posts (grain runs strictly along X!)
        rail_zs = (0.30, 0.64, 0.96)
        rail_len = 2.0 * post_x - post_w * 0.35
        for idx, rz in enumerate(rail_zs):
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box(
                    (rail_len, 0.048, 0.108),
                    center=(0.0, 0.0, rz),
                    bevel=0.008 if lod == 0 else (0.005 if lod == 1 else 0.0),
                    bevel_segs=bsegs,
                ),
                f"rail_{idx}",
                grain_axis="X",
                board_idx=idx,
                wear_flat=0.58,
            )
            # Mortise oak pegs at LOD0
            if lod == 0:
                for pi, sx in enumerate((-post_x, post_x)):
                    acc.add_bmesh(
                        "surface:spar",
                        make_cylinder((sx, -0.080, rz), (sx, 0.080, rz), 0.0095, 0.0095, segments=8, cap_bevel=0.002),
                        f"peg_{idx}_{pi}",
                        preserve_uv0=True,
                    )

        # Central vertical stiffening dropper picket + forged iron nails
        if lod < 2:
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.080, 0.036, 0.86), center=(0.0, -0.038, 0.60), bevel=0.005, bevel_segs=1),
                "dropper_picket",
                grain_axis="Z",
                board_idx=4,
            )
        # Forged iron spike/clamp bolts on dropper (compact bar at LOD2 for material parity)
        if lod == 0:
            for idx, rz in enumerate(rail_zs):
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder((0.0, -0.062, rz), (0.0, -0.042, rz), 0.010, 0.0085, segments=6, cap_bevel=0.002),
                    f"nail_{idx}",
                    preserve_uv0=True,
                )
            # Small iron mending straps on outer posts
            for pi, sx in enumerate((-post_x, post_x)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.038, 0.146, 0.028), center=(sx, 0.0, 0.96), bevel=0.003, bevel_segs=1),
                    f"post_strap_{pi}",
                    grain_axis="Y",
                )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.042, 0.068, 0.032), center=(0.0, -0.020, 0.64), bevel=0.003 if lod == 1 else 0.0, bevel_segs=1 if lod == 1 else 0),
                "center_clamp",
                grain_axis="X",
            )

    solids = [
        solid_minmax_bl((-1.275, -0.075, 0.0), (-1.125, 0.075, 1.12)),
        solid_minmax_bl((1.125, -0.075, 0.0), (1.275, 0.075, 1.12)),
        solid_minmax_bl((-1.14, -0.055, 0.22), (1.14, 0.045, 1.03)),
    ]
    return export_prop("fence", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 2. GATE — Traditional five-bar mortised timber yard gate with iron strap hinges
#    Dimensions: 1.24 m W x 0.14 m D x 1.14 m H.
# ---------------------------------------------------------------------------
def build_gate(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        half_w = 0.58
        bev = 0.008 if lod == 0 else (0.005 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # Heavy hanging stile (-X) and lighter slamming stile (+X)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.098, 0.078, 1.14), center=(-half_w, 0.0, 0.57), bevel=bev, bevel_segs=bsegs),
            "hanging_stile",
            grain_axis="Z",
            board_idx=0,
        )
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.078, 0.072, 1.09), center=(half_w, 0.0, 0.545), bevel=bev, bevel_segs=bsegs),
            "slamming_stile",
            grain_axis="Z",
            board_idx=1,
        )

        # Five graduated weathered horizontal rails (grain along X!)
        rails = [(0.18, 0.066), (0.37, 0.066), (0.56, 0.066), (0.76, 0.070), (0.99, 0.095)]
        span = 2.0 * half_w - 0.05
        for idx, (rz, rh) in enumerate(rails):
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box(
                    (span, 0.040, rh),
                    center=(0.0, 0.0, rz),
                    bevel=0.006 if lod == 0 else (0.004 if lod == 1 else 0.0),
                    bevel_segs=bsegs,
                ),
                f"rail_{idx}",
                grain_axis="X",
                board_idx=idx,
            )

        # Rising diagonal oak compression brace (grain along beam axis!)
        bm_brace, ax_brace, mid_brace = make_beam(
            (-half_w + 0.04, 0.026, 0.19),
            (half_w - 0.05, 0.026, 0.98),
            width=0.068,
            thickness=0.030,
            up_hint=(0.0, 1.0, 0.0),
            bevel=0.005 if lod < 2 else 0.0,
            bevel_segs=1 if lod < 2 else 0,
        )
        acc.add_bmesh("surface:spar", bm_brace, "diag_brace", grain_axis="Z", local_axes=ax_brace, uv_origin=mid_brace)

        if lod < 2:
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.062, 0.028, 0.84), center=(0.0, -0.024, 0.58), bevel=0.005, bevel_segs=1),
                "center_strut",
                grain_axis="Z",
            )

        # Forged iron strap hinges (top & bottom) + pintles + bolts + fall latch
        hinge_zs = (0.20, 0.96) if lod < 2 else (0.96,)
        for hi, hz in enumerate(hinge_zs):
            for si, sy in enumerate((-0.042, 0.042)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (0.48, 0.014, 0.046),
                        center=(-half_w + 0.21, sy, hz),
                        bevel=0.003 if lod < 2 else 0.0,
                        bevel_segs=1 if lod < 2 else 0,
                    ),
                    f"hinge_strap_{hi}_{si}",
                    grain_axis="X",
                )
            if lod < 2:
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder((-half_w - 0.062, 0.0, hz - 0.032), (-half_w - 0.062, 0.0, hz + 0.032), 0.018, 0.018, segments=10 if lod == 0 else 6, cap_bevel=0.003),
                    f"pintle_{hi}",
                    preserve_uv0=True,
                )
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.065, 0.036, 0.044), center=(-half_w - 0.035, 0.0, hz), bevel=0.003, bevel_segs=1),
                    f"knuckle_{hi}",
                    grain_axis="X",
                )
            if lod == 0:
                for bi, bx in enumerate((-half_w + 0.06, -half_w + 0.22, -half_w + 0.38)):
                    acc.add_bmesh(
                        "surface:iron",
                        make_cylinder((bx, -0.056, hz), (bx, 0.056, hz), 0.0095, 0.0095, segments=6, cap_bevel=0.002),
                        f"hinge_bolt_{hi}_{bi}",
                        preserve_uv0=True,
                    )

        if lod < 2:
            # Iron fall-latch bar and keeper loop on slamming stile
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.22, 0.016, 0.028), center=(half_w - 0.04, -0.046, 0.87), bevel=0.003, bevel_segs=1),
                "latch_bar",
                grain_axis="X",
            )
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.038, 0.024, 0.066), center=(half_w + 0.045, -0.046, 0.87), bevel=0.003, bevel_segs=1),
                "latch_keeper",
                grain_axis="Z",
            )
            if lod == 0:
                acc.add_bmesh(
                    "surface:iron",
                    make_cylinder((half_w - 0.13, -0.062, 0.84), (half_w - 0.13, -0.062, 0.95), 0.010, 0.010, segments=8, cap_bevel=0.002),
                    "latch_pin",
                    preserve_uv0=True,
                )

    solids = [
        solid_minmax_bl((-0.66, -0.055, 0.0), (-0.525, 0.055, 1.14)),
        solid_minmax_bl((-0.53, -0.05, 0.12), (0.54, 0.05, 1.05)),
        solid_minmax_bl((0.535, -0.055, 0.0), (0.645, 0.055, 1.09)),
    ]
    return export_prop("gate", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 3. CART — Two-wheeled wooden coastal/yard handcart with spoked wheels & shafts
#    Dimensions: 0.98 m W x 1.88 m L x 0.78 m H.
# ---------------------------------------------------------------------------
def build_cart(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        wheel_r = 0.34
        track_half = 0.44
        axle_y = 0.08
        axle_z = wheel_r
        bev = 0.006 if lod == 0 else (0.004 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # 1. Twin spoked wooden wheels with turned oak hubs, iron tires & hub bands
        for wi, sx in enumerate((-1.0, 1.0)):
            wx = sx * track_half
            if lod == 2:
                # Compact 8-sided oak wheel disc (lowest point touches z = 0.0)
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe(
                        [(-0.024, wheel_r), (0.024, wheel_r)],
                        segments=8,
                        center=(wx, axle_y, axle_z),
                        axis="X",
                    ),
                    f"wheel_disc_{wi}",
                    preserve_uv0=True,
                )
            else:
                rim_segs = 20 if lod == 0 else 8
                spoke_n = 10 if lod == 0 else 6
                hub_prof = [
                    (-0.085, 0.048),
                    (-0.072, 0.062),
                    (-0.030, 0.074),
                    (0.030, 0.074),
                    (0.072, 0.062),
                    (0.085, 0.048),
                ]
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe(hub_prof, segments=14 if lod == 0 else 6, center=(wx, axle_y, axle_z), axis="X"),
                    f"hub_{wi}",
                    preserve_uv0=True,
                )
                if lod == 0:
                    for bi, ox in enumerate((-0.072, 0.056)):
                        acc.add_bmesh(
                            "surface:iron",
                            make_hollow_ring(
                                [(0.0, 0.062), (0.0, 0.069), (0.016, 0.069), (0.016, 0.062)],
                                segments=14,
                                center=(wx + ox, axle_y, axle_z),
                                axis="X",
                            ),
                            f"hub_band_{wi}_{bi}",
                            preserve_uv0=True,
                        )
                    acc.add_bmesh(
                        "surface:iron",
                        make_cylinder((wx + sx * 0.08, axle_y, axle_z), (wx + sx * 0.115, axle_y, axle_z), 0.022, 0.018, segments=8, cap_bevel=0.003),
                        f"linchpin_{wi}",
                        preserve_uv0=True,
                    )

                # Wooden felloe rim & forged iron tire (lowest outer point touches z = 0.0 exactly!)
                felloe_r = wheel_r - 0.033
                tire_r = wheel_r - 0.011
                felloe_pts = [(wx, axle_y + math.cos(2.0 * math.pi * k / rim_segs) * felloe_r, axle_z + math.sin(2.0 * math.pi * k / rim_segs) * felloe_r) for k in range(rim_segs)]
                tire_pts = [(wx, axle_y + math.cos(2.0 * math.pi * k / rim_segs) * tire_r, axle_z + math.sin(2.0 * math.pi * k / rim_segs) * tire_r) for k in range(rim_segs)]
                acc.add_bmesh("surface:spar", make_tube(felloe_pts, radius=0.024, radial_segs=6 if lod == 0 else 4, closed=True), f"felloe_{wi}", preserve_uv0=True)
                acc.add_bmesh("surface:iron", make_tube(tire_pts, radius=0.011, radial_segs=6 if lod == 0 else 4, closed=True), f"tire_{wi}", preserve_uv0=True)

                for k in range(spoke_n):
                    a = 2.0 * math.pi * k / spoke_n + 0.15
                    ca, sa = math.cos(a), math.sin(a)
                    p0 = (wx, axle_y + ca * 0.055, axle_z + sa * 0.055)
                    p1 = (wx, axle_y + ca * (felloe_r - 0.012), axle_z + sa * (felloe_r - 0.012))
                    acc.add_bmesh("surface:spar", make_cylinder(p0, p1, 0.017, 0.013, segments=6 if lod == 0 else 4, cap_bevel=0.002 if lod == 0 else 0.0), f"spoke_{wi}_{k}", preserve_uv0=True)

        # Heavy oak axle beam + iron axle spindle (kept across all LODs for material parity)
        acc.add_bmesh("surface:spar", make_beveled_box((0.76, 0.076, 0.076), center=(0.0, axle_y, axle_z), bevel=bev, bevel_segs=bsegs), "axle_beam", grain_axis="X")
        if lod < 2:
            acc.add_bmesh("surface:iron", make_cylinder((-track_half - 0.07, axle_y, axle_z), (track_half + 0.07, axle_y, axle_z), 0.022, 0.022, segments=8, cap_bevel=0.003), "axle_spindle", preserve_uv0=True)
        else:
            acc.add_bmesh("surface:iron", make_beveled_box((2.0 * track_half + 0.10, 0.044, 0.044), center=(0.0, axle_y, axle_z), bevel=0.0, bevel_segs=0), "axle_spindle_lod2", grain_axis="X")

        # 2. Longitudinal shafts, forward handles & rear resting legs
        bed_z = 0.42
        bed_w = 0.68
        bed_y0, bed_y1 = -0.46, 0.56
        bed_cy = 0.5 * (bed_y0 + bed_y1)
        bed_len = bed_y1 - bed_y0

        for si, sx in enumerate((-0.28, 0.28)):
            acc.add_bmesh("surface:spar", make_beveled_box((0.054, 1.80, 0.054), center=(sx, -0.32, bed_z - 0.036), bevel=bev, bevel_segs=bsegs), f"shaft_{si}", grain_axis="Y", board_idx=si)
            if lod < 2:
                acc.add_bmesh("surface:spar", make_cylinder((sx, -1.18, bed_z - 0.036), (sx, -1.32, bed_z - 0.025), 0.024, 0.019, segments=8 if lod == 0 else 6, cap_bevel=0.005), f"grip_{si}", preserve_uv0=True)
            bm_leg, ax_leg, mid_leg = make_beam((sx, 0.44, bed_z - 0.04), (sx, 0.48, 0.006), width=0.052, thickness=0.048, up_hint=(1.0, 0.0, 0.0), bevel=bev, bevel_segs=bsegs)
            acc.add_bmesh("surface:spar", bm_leg, f"leg_{si}", grain_axis="Z", local_axes=ax_leg, uv_origin=mid_leg)
            # Tarred ground-contact foot pads (flush at z = 0.0 across ALL LODs!)
            acc.add_bmesh("surface:tarred", make_beveled_box((0.062, 0.072, 0.036), center=(sx, 0.48, 0.018), bevel=0.004 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0), f"foot_{si}", grain_axis="Y")

        if lod < 2:
            for bi, by in enumerate((-0.42, 0.08, 0.50)):
                acc.add_bmesh("surface:spar", make_beveled_box((bed_w - 0.02, 0.058, 0.054), center=(0.0, by, bed_z - 0.036), bevel=0.005, bevel_segs=1), f"bolster_{bi}", grain_axis="X")

        # 3. Planked weathered bed floor + splayed sideboards + headboard & tailboard
        if lod == 2:
            acc.add_bmesh("surface:deck", make_beveled_box((bed_w + 0.06, bed_len, 0.36), center=(0.0, bed_cy, bed_z + 0.17), bevel=0.0, bevel_segs=0), "bed_box_lod2", grain_axis="Y")
        else:
            if lod == 0:
                n_planks = 5
                pw = (bed_w - 0.03) / n_planks
                for k in range(n_planks):
                    px = -0.5 * (bed_w - 0.03) + (k + 0.5) * pw
                    acc.add_bmesh("surface:deck", make_beveled_box((pw - 0.006, bed_len, 0.028), center=(px, bed_cy, bed_z), bevel=0.005, bevel_segs=1), f"floor_plank_{k}", grain_axis="Y", board_idx=k)
            else:
                acc.add_bmesh("surface:deck", make_beveled_box((bed_w, bed_len, 0.032), center=(0.0, bed_cy, bed_z), bevel=bev, bevel_segs=bsegs), "floor_slab", grain_axis="Y")

            wall_h = 0.33
            wall_z = bed_z + 0.014 + 0.5 * wall_h
            splay = 0.14
            for si, sx in enumerate((-1.0, 1.0)):
                rot = (0.0, sx * splay, 0.0)
                axes = _rot_axes(rot)
                if lod == 0:
                    for k, oz in enumerate((-0.085, 0.085)):
                        ctr = (sx * (0.5 * bed_w + 0.02 + oz * math.sin(splay)), bed_cy, wall_z + oz)
                        acc.add_bmesh(
                            "surface:deck",
                            make_beveled_box((0.026, bed_len, 0.155), center=ctr, rot_euler=rot, bevel=0.005, bevel_segs=1),
                            f"side_plank_{si}_{k}",
                            grain_axis="Y",
                            board_idx=k + si * 2,
                            local_axes=axes,
                            uv_origin=Vector(ctr),
                        )
                    for ci, cy in enumerate((-0.36, 0.08, 0.46)):
                        ctr = (sx * (0.5 * bed_w + 0.038), cy, wall_z)
                        acc.add_bmesh(
                            "surface:spar",
                            make_beveled_box((0.024, 0.044, wall_h + 0.02), center=ctr, rot_euler=rot, bevel=0.004, bevel_segs=1),
                            f"side_cleat_{si}_{ci}",
                            grain_axis="Z",
                            local_axes=axes,
                            uv_origin=Vector(ctr),
                        )
                else:
                    ctr = (sx * (0.5 * bed_w + 0.02), bed_cy, wall_z)
                    acc.add_bmesh(
                        "surface:deck",
                        make_beveled_box((0.028, bed_len, wall_h), center=ctr, rot_euler=rot, bevel=bev, bevel_segs=bsegs),
                        f"side_panel_{si}",
                        grain_axis="Y",
                        board_idx=si,
                        local_axes=axes,
                        uv_origin=Vector(ctr),
                    )

            for ei, sy in enumerate((bed_y0 + 0.015, bed_y1 - 0.015)):
                acc.add_bmesh("surface:deck", make_beveled_box((bed_w + 0.03, 0.028, wall_h), center=(0.0, sy, wall_z), bevel=bev, bevel_segs=bsegs), f"end_board_{ei}", grain_axis="X", board_idx=ei + 1)

            if lod == 0:
                for sx in (-1.0, 1.0):
                    for sy in (bed_y0 + 0.015, bed_y1 - 0.015):
                        for bz in (bed_z + 0.09, bed_z + 0.27):
                            acc.add_bmesh("surface:iron", make_beveled_box((0.056, 0.056, 0.032), center=(sx * (0.5 * bed_w + 0.03), sy, bz), bevel=0.003, bevel_segs=1), f"bracket_{sx}_{sy}_{bz}", grain_axis="X")

    solids = [
        solid_minmax_bl((-0.50, axle_y := 0.08 - 0.34, 0.0), (-0.38, 0.08 + 0.34, 0.68)),
        solid_minmax_bl((0.38, 0.08 - 0.34, 0.0), (0.50, 0.08 + 0.34, 0.68)),
        solid_minmax_bl((-0.38, -0.46, 0.36), (0.38, 0.56, 0.78)),
        solid_minmax_bl((-0.32, -1.32, 0.34), (-0.24, -0.46, 0.42)),
        solid_minmax_bl((0.24, -1.32, 0.34), (0.32, -0.46, 0.42)),
        solid_minmax_bl((-0.33, 0.42, 0.0), (-0.23, 0.54, 0.40)),
        solid_minmax_bl((0.23, 0.42, 0.0), (0.33, 0.54, 0.40)),
    ]
    return export_prop("cart", _build, solids, out_dir, lod_screen_heights=(0.35, 0.12, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 4. WELL — Coursed hewn stone yard well with timber frame, windlass, rope, bucket & shingled roof
#    Uses REAL `surface:stone` (seaside_rock) & `surface:stone/mortar` — ZERO clay!
#    Dimensions: 1.56 m W x 1.44 m D x 2.38 m H.
# ---------------------------------------------------------------------------
def build_well(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        wall_r_out = 0.59
        wall_r_in = 0.42
        wall_h = 0.78
        coping_h = 0.085
        parapet_z = wall_h + coping_h

        # 1. Coursed stone cylindrical wellhead (REAL `surface:stone` + `surface:stone/mortar`!)
        if lod == 0:
            # Recessed lime mortar core (`surface:stone/mortar`, 100% closed watertight)
            acc.add_bmesh(
                "surface:stone/mortar",
                make_lathe(
                    [(0.0, wall_r_out - 0.02), (wall_h, wall_r_out - 0.02), (wall_h, wall_r_in + 0.01), (0.28, wall_r_in + 0.01)],
                    segments=16,
                ),
                "mortar_core",
                preserve_uv0=True,
            )
            # 4 staggered courses x 10 individual beveled hewn stone blocks (`surface:stone`!)
            courses = 4
            blocks_per_course = 10
            ch = wall_h / courses
            for row in range(courses):
                z0 = row * ch + 0.005
                z1 = (row + 1) * ch - 0.005
                ang_off = (math.pi / blocks_per_course) * (row % 2)
                for k in range(blocks_per_course):
                    a0 = ang_off + 2.0 * math.pi * k / blocks_per_course + 0.025
                    a1 = ang_off + 2.0 * math.pi * (k + 1) / blocks_per_course - 0.025
                    r_jitter = 0.010 * math.sin(row * 3.7 + k * 2.3)
                    ro = wall_r_out + r_jitter
                    ri = wall_r_in
                    pts_xy = [
                        (ri * math.cos(a0), ri * math.sin(a0)),
                        (ro * math.cos(a0), ro * math.sin(a0)),
                        (ro * math.cos(a1), ro * math.sin(a1)),
                        (ri * math.cos(a1), ri * math.sin(a1)),
                    ]
                    acc.add_bmesh(
                        "surface:stone",
                        make_extruded_poly(pts_xy, z0, z1, bevel=0.010, bevel_segs=1),
                        f"stone_{row}_{k}",
                        grain_axis="Z",
                        uv_scale=1.15,
                    )
            # 12 overhanging beveled circular stone coping blocks
            for k in range(12):
                a0 = 2.0 * math.pi * k / 12 + 0.012
                a1 = 2.0 * math.pi * (k + 1) / 12 - 0.012
                ri, ro = wall_r_in - 0.02, wall_r_out + 0.045
                pts_xy = [
                    (ri * math.cos(a0), ri * math.sin(a0)),
                    (ro * math.cos(a0), ro * math.sin(a0)),
                    (ro * math.cos(a1), ro * math.sin(a1)),
                    (ri * math.cos(a1), ri * math.sin(a1)),
                ]
                acc.add_bmesh(
                    "surface:stone",
                    make_extruded_poly(pts_xy, wall_h, parapet_z, bevel=0.012, bevel_segs=1),
                    f"coping_{k}",
                    grain_axis="X",
                    uv_scale=1.15,
                )
        else:
            sides = 12 if lod == 1 else 6
            prof = [
                (0.0, wall_r_out + 0.01),
                (0.03, wall_r_out),
                (wall_h - 0.01, wall_r_out),
                (wall_h, wall_r_out + 0.045),
                (parapet_z - 0.012, wall_r_out + 0.045),
                (parapet_z, wall_r_out + 0.03),
            ] if lod == 1 else [
                (0.0, wall_r_out),
                (wall_h, wall_r_out),
                (parapet_z, wall_r_out + 0.04),
            ]
            acc.add_bmesh("surface:stone", make_lathe(prof, segments=sides), "stone_drum", preserve_uv0=True, uv_scale=1.15)
            # Recessed dark interior cap (`surface:stone/mortar` kept across LOD1/2 for material parity!)
            acc.add_bmesh(
                "surface:stone/mortar",
                make_lathe([(parapet_z - 0.02, wall_r_in), (parapet_z + 0.005, wall_r_in - 0.01)], segments=8 if lod == 1 else 5),
                "well_interior",
                preserve_uv0=True,
            )

        # 2. Timber posts & gable roof frame
        post_x = 0.52
        eave_z = 1.78
        ridge_z = 2.34
        bev = 0.008 if lod == 0 else (0.005 if lod == 1 else 0.0)
        bsegs = 1 if lod < 2 else 0

        for pi, sx in enumerate((-post_x, post_x)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.115, 0.115, eave_z - parapet_z + 0.06), center=(sx, 0.0, 0.5 * (parapet_z - 0.06 + eave_z)), bevel=bev, bevel_segs=bsegs),
                f"post_{pi}",
                grain_axis="Z",
                board_idx=pi,
            )
            if lod < 2:
                bm_br, ax_br, mid_br = make_beam((sx, 0.0, eave_z - 0.36), (sx * 0.62, 0.0, eave_z - 0.03), width=0.072, thickness=0.072, up_hint=(0.0, 1.0, 0.0), bevel=0.006, bevel_segs=1)
                acc.add_bmesh("surface:spar", bm_br, f"brace_{pi}", grain_axis="Z", local_axes=ax_br, uv_origin=mid_br)
                acc.add_bmesh("surface:spar", make_beveled_box((0.095, 1.24, 0.095), center=(sx, 0.0, eave_z - 0.04), bevel=0.006, bevel_segs=1), f"plate_{pi}", grain_axis="Y")

        if lod < 2:
            acc.add_bmesh("surface:spar", make_beveled_box((2.0 * post_x + 0.16, 0.09, 0.09), center=(0.0, 0.0, eave_z - 0.04), bevel=0.006, bevel_segs=1), "tie_beam", grain_axis="X")
            acc.add_bmesh("surface:spar", make_beveled_box((1.46, 0.08, 0.09), center=(0.0, 0.0, ridge_z - 0.05), bevel=0.006, bevel_segs=1), "ridge_beam", grain_axis="X")
            for pi, sx in enumerate((-post_x, post_x)):
                for ri, sy in enumerate((-1.0, 1.0)):
                    bm_rf, ax_rf, mid_rf = make_beam((sx, 0.0, ridge_z - 0.03), (sx, sy * 0.72, eave_z - 0.08), width=0.068, thickness=0.076, up_hint=(1.0, 0.0, 0.0), bevel=0.005, bevel_segs=1)
                    acc.add_bmesh("surface:spar", bm_rf, f"rafter_{pi}_{ri}", grain_axis="Z", local_axes=ax_rf, uv_origin=mid_rf)

        # 3. Windlass drum, helical coiled hemp rope, forged iron S-crank, and wooden well bucket
        wind_z = 1.26
        acc.add_bmesh("surface:spar", make_cylinder((-post_x + 0.05, 0.0, wind_z), (post_x - 0.05, 0.0, wind_z), 0.082, 0.082, segments=14 if lod == 0 else (8 if lod == 1 else 5), cap_bevel=0.006 if lod < 2 else 0.0), "windlass_drum", preserve_uv0=True)

        # Helical wound hemp rope around windlass + vertical hanging rope descending into shaft
        if lod == 0:
            coil_pts = []
            turns = 10
            n_pts = 90
            for j in range(n_pts + 1):
                u = j / n_pts
                ang = u * turns * 2.0 * math.pi
                x = -0.22 + u * 0.44
                r_w = 0.096
                coil_pts.append((x, r_w * math.cos(ang), wind_z + r_w * math.sin(ang)))
            acc.add_bmesh("surface:rope", make_tube(coil_pts, radius=0.0155, radial_segs=6, closed=False, twist_lobes=3, twist_amp=0.12, twist_pitch=0.055), "windlass_rope", preserve_uv0=True)
            acc.add_bmesh("surface:rope", make_tube([(0.0, 0.098, wind_z), (0.0, 0.098, 0.44)], radius=0.0155, radial_segs=7, closed=False, twist_lobes=3, twist_amp=0.14, twist_pitch=0.055), "drop_rope", preserve_uv0=True)
        else:
            acc.add_bmesh(
                "surface:rope",
                make_lathe([(-0.22, 0.106), (0.22, 0.106)] if lod == 2 else [(-0.24, 0.084), (-0.22, 0.108), (0.22, 0.108), (0.24, 0.084)], segments=8 if lod == 1 else 5, center=(0.0, 0.0, wind_z), axis="X"),
                "windlass_rope_lod",
                preserve_uv0=True,
            )

        # Forged iron axle gudgeons & S-crank handle (kept compactly at LOD2 for material parity)
        acc.add_bmesh("surface:iron", make_cylinder((-post_x - 0.08, 0.0, wind_z), (post_x + 0.12, 0.0, wind_z), 0.018, 0.018, segments=8 if lod == 0 else (5 if lod == 1 else 4), cap_bevel=0.003 if lod < 2 else 0.0), "windlass_axle", preserve_uv0=True)
        if lod < 2:
            # Forged iron S-crank arm + handle pin (zero sharp tube kinks)
            bm_arm, ax_arm, mid_arm = make_beam(
                (post_x + 0.115, 0.0, wind_z),
                (post_x + 0.115, -0.22, wind_z + 0.16),
                width=0.026,
                thickness=0.018,
                up_hint=(1.0, 0.0, 0.0),
                bevel=0.004 if lod == 0 else 0.002,
                bevel_segs=1,
            )
            acc.add_bmesh("surface:iron", bm_arm, "iron_crank_arm", grain_axis="Z", local_axes=ax_arm, uv_origin=mid_arm)
            acc.add_bmesh(
                "surface:iron",
                make_cylinder((post_x + 0.105, -0.22, wind_z + 0.16), (post_x + 0.16, -0.22, wind_z + 0.16), 0.014, 0.014, segments=8 if lod == 0 else 6, cap_bevel=0.003),
                "iron_crank_pin",
                preserve_uv0=True,
            )
            acc.add_bmesh("surface:spar", make_cylinder((post_x + 0.14, -0.22, wind_z + 0.16), (post_x + 0.30, -0.22, wind_z + 0.16), 0.020, 0.018, segments=8 if lod == 0 else 6, cap_bevel=0.004), "crank_grip", preserve_uv0=True)

        # Iron-hooped wooden well bucket resting on front coping stone at LOD0
        if lod == 0:
            bx, by, bz = 0.0, -0.49, parapet_z
            acc.add_bmesh("surface:deck", make_lathe([(0.0, 0.095), (0.012, 0.102), (0.24, 0.132), (0.25, 0.122)], segments=14, center=(bx, by, bz), axis="Z"), "well_bucket", preserve_uv0=True)
            for hi, (hz, hr) in enumerate(((0.055, 0.112), (0.195, 0.130))):
                acc.add_bmesh("surface:iron", make_hollow_ring([(0.0, hr - 0.002), (0.0, hr + 0.006), (0.024, hr + 0.006), (0.024, hr - 0.002)], segments=14, center=(bx, by, bz + hz), axis="Z"), f"bucket_hoop_{hi}", preserve_uv0=True)

        # 4. Pitched gable roof with overlapping beveled wood shingle courses (`surface:deck`) & tarred ridge cap
        roof_len_x = 1.56
        slope_dy = 0.72
        slope_dz = ridge_z - (eave_z - 0.08)
        slope_len = math.hypot(slope_dy, slope_dz)
        pitch = math.atan2(slope_dz, slope_dy)

        for si, sy in enumerate((-1.0, 1.0)):
            rot_x = -sy * pitch
            rot = (rot_x, 0.0, 0.0)
            axes = _rot_axes(rot)
            mid_y = sy * 0.5 * slope_dy
            mid_z = 0.5 * (ridge_z + eave_z - 0.08)
            if lod == 0:
                acc.add_bmesh("surface:spar", make_beveled_box((roof_len_x - 0.04, slope_len, 0.028), center=(0.0, mid_y, mid_z - 0.015), rot_euler=rot, bevel=0.004, bevel_segs=1), f"sheathing_{si}", grain_axis="X", local_axes=axes, uv_origin=Vector((0.0, mid_y, mid_z)))
                courses_r = 4
                for r in range(courses_r):
                    frac = (r + 0.5) / courses_r
                    cy = sy * (0.04 + frac * (slope_dy - 0.04))
                    cz = ridge_z - 0.01 - frac * (slope_dz - 0.02) + 0.024 + 0.004 * (courses_r - r)
                    r_eul = (rot_x - sy * 0.04, 0.0, 0.0)
                    acc.add_bmesh("surface:deck", make_beveled_box((roof_len_x, slope_len / courses_r + 0.06, 0.022), center=(0.0, cy, cz), rot_euler=r_eul, bevel=0.005, bevel_segs=1), f"shingle_{si}_{r}", grain_axis="Y", board_idx=r + si, local_axes=_rot_axes(r_eul), uv_origin=Vector((0.0, cy, cz)))
            else:
                acc.add_bmesh("surface:deck", make_beveled_box((roof_len_x, slope_len, 0.045), center=(0.0, mid_y + sy * 0.014, mid_z + 0.012), rot_euler=rot, bevel=bev, bevel_segs=bsegs), f"roof_slope_{si}", grain_axis="Y", local_axes=axes, uv_origin=Vector((0.0, mid_y, mid_z)))

        acc.add_bmesh("surface:tarred", make_beveled_box((roof_len_x + 0.02, 0.13, 0.056), center=(0.0, 0.0, ridge_z + 0.032), bevel=0.008 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0), "ridge_cap", grain_axis="X")

    well_pts = []
    for z in (0.0, 0.865):
        for k in range(8):
            a = 2.0 * math.pi * k / 8
            well_pts.append((0.635 * math.cos(a), 0.635 * math.sin(a), z))
    roof_l_pts = [
        (-0.78, 0.0, 2.40), (0.78, 0.0, 2.40),
        (-0.78, 0.0, 2.28), (0.78, 0.0, 2.28),
        (-0.78, -0.74, 1.74), (0.78, -0.74, 1.74),
        (-0.78, -0.74, 1.64), (0.78, -0.74, 1.64),
    ]
    roof_r_pts = [(x, -y, z) for (x, y, z) in roof_l_pts]
    solids = [
        solid_hull_bl(well_pts),
        solid_minmax_bl((-0.585, -0.065, 0.845), (-0.455, 0.065, 1.78)),
        solid_minmax_bl((0.455, -0.065, 0.845), (0.585, 0.065, 1.78)),
        solid_minmax_bl((-0.52, -0.11, 1.15), (0.82, 0.11, 1.44)),
        solid_hull_bl(roof_l_pts),
        solid_hull_bl(roof_r_pts),
    ]
    return export_prop("well", _build, solids, out_dir, lod_screen_heights=(0.40, 0.14, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 5. TROUGH — Heavy hewn carved stone watering trough on oak sleeper bearers
#    Uses REAL `surface:stone` (`seaside_rock`!) — unmistakable stone relief, ZERO clay!
#    Dimensions: 1.54 m L x 0.65 m W x 0.56 m H.
# ---------------------------------------------------------------------------
def build_trough(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        bearer_h = 0.11
        basin_min = (-0.76, -0.31, bearer_h)
        basin_max = (0.76, 0.31, 0.56)
        wall_t = 0.095
        floor_t = 0.11
        bev = 0.015 if lod == 0 else (0.010 if lod == 1 else 0.0)
        bsegs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # Monolithic carved stone hollow basin (REAL `surface:stone`!)
        acc.add_bmesh(
            "surface:stone",
            make_hollow_basin(basin_min, basin_max, wall_t=wall_t, floor_t=floor_t, bevel=bev, bevel_segs=bsegs, inner_taper=0.032),
            "stone_basin",
            grain_axis="X",
            uv_scale=1.15,
            wear_flat=0.58,
        )

        # Twin heavy oak bearer sleepers underneath + tarred ground skids (flush at z = 0.0 across all LODs)
        for bi, sx in enumerate((-0.48, 0.48)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.16, 0.64, bearer_h - 0.022), center=(sx, 0.0, 0.022 + 0.5 * (bearer_h - 0.022)), bevel=0.008 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0),
                f"oak_bearer_{bi}",
                grain_axis="Y",
                board_idx=bi,
            )
            acc.add_bmesh(
                "surface:tarred",
                make_beveled_box((0.174, 0.654, 0.028), center=(sx, 0.0, 0.014), bevel=0.005 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0),
                f"tar_skid_{bi}",
                grain_axis="Y",
            )

        # Forged iron reinforcing perimeter tie-bands wrapping upper stone + copper drain collar + oak bung
        band_z = 0.45
        for si, sy in enumerate((-0.315, 0.315)):
            acc.add_bmesh("surface:iron", make_beveled_box((1.535, 0.018, 0.044), center=(0.0, sy, band_z), bevel=0.004 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0), f"band_fb_{si}", grain_axis="X")
        for ei, sx in enumerate((-0.765, 0.765)):
            acc.add_bmesh("surface:iron", make_beveled_box((0.018, 0.635, 0.044), center=(sx, 0.0, band_z), bevel=0.004 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0), f"band_lr_{ei}", grain_axis="Y")

        # Copper-collared oak drain bung on right (+X) end (kept across all LODs for material parity)
        acc.add_bmesh(
            "surface:copper",
            make_lathe([(0.0, 0.034), (0.012, 0.036), (0.028, 0.028), (0.032, 0.020)], segments=12 if lod == 0 else (8 if lod == 1 else 6), center=(0.75, 0.0, bearer_h + 0.075), axis="X"),
            "drain_collar",
            preserve_uv0=True,
        )
        if lod < 2:
            acc.add_bmesh(
                "surface:spar",
                make_cylinder((0.775, 0.0, bearer_h + 0.075), (0.835, 0.0, bearer_h + 0.075), 0.018, 0.014, segments=8 if lod == 0 else 6, cap_bevel=0.003),
                "oak_bung",
                preserve_uv0=True,
            )
        if lod == 0:
            for sx in (-0.774, 0.774):
                for sy in (-0.28, 0.28):
                    acc.add_bmesh("surface:iron", make_beveled_box((0.022, 0.024, 0.024), center=(sx, sy, band_z), bevel=0.003, bevel_segs=1), f"boss_{sx}_{sy}", grain_axis="X")

    solids = [
        solid_minmax_bl((-0.76, -0.32, 0.0), (0.76, 0.32, 0.22)),
        solid_minmax_bl((-0.76, -0.315, 0.22), (0.76, -0.215, 0.56)),
        solid_minmax_bl((-0.76, 0.215, 0.22), (0.76, 0.315, 0.56)),
        solid_minmax_bl((-0.765, -0.215, 0.22), (-0.665, 0.215, 0.56)),
        solid_minmax_bl((0.665, -0.215, 0.22), (0.765, 0.215, 0.56)),
    ]
    return export_prop("trough", _build, solids, out_dir, lod_screen_heights=(0.30, 0.10, 0.0), recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 6. BEACH_BOAT — 12-ft (3.64 m) clinker-built coastal wooden skiff on the beach
#    Rests naturally on keel & bilge with a 6 deg beach list, min_y == 0.000 m.
#    Dimensions: 1.38 m beam x 3.74 m LOA x 0.70 m sheer height.
# ---------------------------------------------------------------------------
def _boat_hull_params(t: float) -> tuple[float, float, float]:
    t_c = max(0.0, min(1.0, t))
    bow_taper = (min(1.0, max(0.025, t_c / 0.14))) ** 0.58
    stern_taper = 1.0 - 0.28 * (max(0.0, (t_c - 0.55) / 0.45)) ** 1.65
    mid_full = math.sin(math.pi * (0.14 + 0.72 * t_c)) ** 0.52
    half_beam = 0.67 * bow_taper * stern_taper * mid_full
    keel_z = 0.045 + 0.18 * (max(0.0, (0.18 - t_c) / 0.18)) ** 2.0 + 0.075 * (max(0.0, (t_c - 0.72) / 0.28)) ** 2.0
    sheer_z = 0.47 + 0.18 * (1.0 - t_c) ** 2.2 + 0.08 * (t_c ** 2.6)
    return half_beam, keel_z, sheer_z


def _boat_skin_pt(t: float, s: float, side: float, length: float, out_offset: float = 0.0) -> Vector:
    hb, kz, sz = _boat_hull_params(t)
    ang = s * (0.5 * math.pi)
    x = hb * (math.sin(ang) ** 0.82)
    z = kz + (sz - kz) * ((1.0 - math.cos(ang)) ** 0.90)
    y = (t - 0.5) * length
    return Vector((side * (x + out_offset), y, z))


def build_beach_boat(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    length = 3.64
    list_rad = math.radians(6.0)
    rot_m = Euler((0.0, list_rad, 0.0), "XYZ").to_matrix().to_4x4()

    # Pre-compute exact lowest z after 6-deg beach list across keel & lowest garboard strakes
    sample_zs = []
    for i in range(41):
        t = i / 40.0
        _, kz, _ = _boat_hull_params(t)
        sample_zs.append((rot_m @ Vector((0.0, (t - 0.5) * length, kz - 0.044))).z)
        for side in (-1.0, 1.0):
            for s in (0.0, 0.08, 0.16, 0.24):
                p = _boat_skin_pt(t, s, side, length, out_offset=0.012)
                sample_zs.append((rot_m @ Vector((p.x, p.y, p.z - 0.010))).z)
    ground_shift = -min(sample_zs) + 0.0033

    def _xform_bm(bm: bmesh.types.BMesh) -> bmesh.types.BMesh:
        bmesh.ops.transform(bm, matrix=Matrix.Translation(Vector((0.0, 0.0, ground_shift))) @ rot_m, verts=bm.verts)
        return bm

    def _xform_pt(pt: tuple[float, float, float]) -> list[float]:
        v = rot_m @ Vector(pt)
        return [v.x, v.y, v.z + ground_shift]

    def _build(acc: PartAccumulator) -> None:
        lod = acc.lod
        strakes = 6 if lod == 0 else (4 if lod == 1 else 3)
        n_stat = 10 if lod == 0 else (6 if lod == 1 else 2)
        plank_t = 0.018 if lod == 0 else (0.022 if lod == 1 else 0.026)
        plank_bev = 0.0035 if lod == 0 else 0.0

        # 1. Clinker (lapstrake) hull planking (garboard tarred, mid cream painted planks, sheer blue)
        for si, side in enumerate((-1.0, 1.0)):
            for k in range(strakes):
                s0 = k / strakes
                s1 = min(1.02, (k + 1.12) / strakes)
                frames = []
                for i in range(n_stat + 1):
                    t = i / n_stat
                    p_lo = _boat_skin_pt(t, s0, side, length, out_offset=0.005 * k)
                    p_hi = _boat_skin_pt(t, s1, side, length, out_offset=0.005 * k + 0.008)
                    up_vec = p_hi - p_lo
                    width = max(0.03, up_vec.length)
                    up_dir = up_vec.normalized()
                    t_a, t_b = max(0.0, t - 0.02), min(1.0, t + 0.02)
                    s_mid = 0.5 * (s0 + s1)
                    fwd = (_boat_skin_pt(t_b, s_mid, side, length) - _boat_skin_pt(t_a, s_mid, side, length)).normalized()
                    out_n = fwd.cross(up_dir).normalized()
                    if out_n.x * side < 0.0:
                        out_n = -out_n
                    frames.append((0.5 * (p_lo + p_hi), up_dir, out_n, width))

                if k == 0:
                    mat = "surface:tarred"
                elif k == strakes - 1:
                    mat = "surface:painted/hull_blue"
                else:
                    mat = "surface:painted/hull_cream"
                acc.add_bmesh(
                    mat,
                    _xform_bm(make_swept_plank(frames, thickness=plank_t, bevel=plank_bev)),
                    f"strake_{si}_{k}",
                    preserve_uv0=True,
                    board_idx=k + si,
                )

        # 2. Solid oak keel & curved stempost
        keel_pts = [(0.0, (i / n_stat - 0.5) * length, _boat_hull_params(i / n_stat)[1] - 0.012) for i in range(n_stat + 1)]
        keel_frames = [(p, (1.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.068) for p in keel_pts]
        acc.add_bmesh("surface:spar", _xform_bm(make_swept_plank(keel_frames, thickness=0.064, bevel=0.006 if lod < 2 else 0.0)), "keel", preserve_uv0=True)

        if lod < 2:
            stem_pts = [
                (0.0, -0.5 * length + 0.20, 0.12),
                (0.0, -0.5 * length + 0.04, 0.28),
                (0.0, -0.5 * length - 0.03, 0.48),
                (0.0, -0.5 * length - 0.06, 0.67),
            ]
            stem_frames = [(p, (1.0, 0.0, 0.0), (0.0, -1.0, 0.0), 0.056) for p in stem_pts]
            acc.add_bmesh("surface:spar", _xform_bm(make_swept_plank(stem_frames, thickness=0.072, bevel=0.006)), "stempost", preserve_uv0=True)

        # 3. Transom board at stern
        hb_st, kz_st, sz_st = _boat_hull_params(1.0)
        transom_y = 0.5 * length
        n_tp = 3 if lod == 0 else 1
        for k in range(n_tp):
            fm = (k + 0.5) / n_tp
            w_row = hb_st * (0.48 + 0.52 * (fm ** 0.6)) * 2.0
            z_row = kz_st + fm * (sz_st - kz_st)
            h_row = (sz_st - kz_st) / n_tp + 0.006
            acc.add_bmesh(
                "surface:painted/hull_blue",
                _xform_bm(make_beveled_box((w_row, 0.034, h_row), center=(0.0, transom_y - 0.01, z_row), bevel=0.004 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0)),
                f"transom_{k}",
                grain_axis="X",
                board_idx=k,
            )

        # 4. Continuous rounded oak gunwale rub-rails along sheerline
        if lod < 2:
            for si, side in enumerate((-1.0, 1.0)):
                gw_frames = [(_boat_skin_pt(i / n_stat, 1.0, side, length, out_offset=0.005 * strakes + 0.004), (side, 0.0, 0.0), (0.0, 0.0, 1.0), 0.052) for i in range(n_stat + 1)]
                acc.add_bmesh("surface:spar", _xform_bm(make_swept_plank(gw_frames, thickness=0.036, bevel=0.006 if lod == 0 else 0.0)), f"gunwale_{si}", preserve_uv0=True)

        # 5. Steamed oak interior ribs (LOD0)
        if lod == 0:
            for rib_i in range(7):
                t = 0.18 + rib_i * 0.105
                for si, side in enumerate((-1.0, 1.0)):
                    rib_pts = [_boat_skin_pt(t, s, side, length, out_offset=-0.024) for s in (0.12, 0.36, 0.62, 0.84, 0.96)]
                    acc.add_bmesh("surface:spar", _xform_bm(make_tube(rib_pts, radius=0.011, radial_segs=5, closed=False)), f"rib_{rib_i}_{si}", preserve_uv0=True)

        # 6. Seating thwarts & slatted floorboards (`surface:deck`)
        thwart_ts = (0.24, 0.52, 0.84) if lod < 2 else (0.50,)
        for idx, t in enumerate(thwart_ts):
            hb, _, sz = _boat_hull_params(t)
            ty = (t - 0.5) * length
            tz = sz - 0.155
            tw = max(0.32, 2.0 * hb * 0.92)
            acc.add_bmesh(
                "surface:deck",
                _xform_bm(make_beveled_box((tw, 0.22 if idx < 2 else 0.28, 0.030), center=(0.0, ty, tz), bevel=0.006 if lod == 0 else (0.004 if lod == 1 else 0.0), bevel_segs=1 if lod < 2 else 0)),
                f"thwart_{idx}",
                grain_axis="X",
                board_idx=idx,
            )

        if lod == 0:
            for k in (-1, 0, 1):
                acc.add_bmesh("surface:deck", _xform_bm(make_beveled_box((0.145, 1.92, 0.022), center=(k * 0.17, 0.08, 0.115), bevel=0.004, bevel_segs=1)), f"sole_{k}", grain_axis="Y", board_idx=k + 2)
        elif lod == 1:
            acc.add_bmesh("surface:deck", _xform_bm(make_beveled_box((0.48, 1.86, 0.024), center=(0.0, 0.08, 0.115), bevel=0.004, bevel_segs=1)), "sole_lod1", grain_axis="Y")

        # 7. Coastal iron hardware (rowlocks + bow mooring ring) & coiled hemp bow painter
        if lod < 2:
            for si, side in enumerate((-1.0, 1.0)):
                p_rl = _boat_skin_pt(0.60, 1.0, side, length, out_offset=0.028)
                acc.add_bmesh("surface:iron", _xform_bm(make_beveled_box((0.042, 0.085, 0.028), center=(p_rl.x, p_rl.y, p_rl.z + 0.022), bevel=0.003, bevel_segs=1)), f"rowlock_base_{si}", grain_axis="Y")
                if lod == 0:
                    acc.add_bmesh("surface:iron", _xform_bm(make_cylinder((p_rl.x, p_rl.y, p_rl.z + 0.030), (p_rl.x, p_rl.y, p_rl.z + 0.074), 0.011, 0.011, segments=6, cap_bevel=0.002)), f"rowlock_pin_{si}", preserve_uv0=True)

        # Bow mooring ring (`surface:iron`) & bow painter (`surface:rope`) present at ALL LODs for parity
        if lod < 2:
            ring_n = 12 if lod == 0 else 8
            ring_pts = [(0.0, -0.5 * length - 0.07 + 0.035 * math.cos(2.0 * math.pi * k / ring_n), 0.56 + 0.035 * math.sin(2.0 * math.pi * k / ring_n)) for k in range(ring_n)]
            acc.add_bmesh("surface:iron", _xform_bm(make_tube(ring_pts, radius=0.009, radial_segs=6 if lod == 0 else 4, closed=True)), "bow_ring", preserve_uv0=True)
        else:
            acc.add_bmesh("surface:iron", _xform_bm(make_beveled_box((0.035, 0.070, 0.050), center=(0.0, -0.5 * length - 0.05, 0.56), bevel=0.0, bevel_segs=0)), "bow_ring_lod2", grain_axis="Y")

        painter_pts = [
            (0.0, -0.5 * length - 0.04, 0.56),
            (0.06, -0.5 * length + 0.25, 0.52),
            (0.04, -0.5 * length + 0.65, 0.44),
            (0.10, -0.5 * length + 0.84, 0.43),
            (-0.08, -0.5 * length + 0.88, 0.43),
            (-0.06, -0.5 * length + 0.74, 0.44),
        ] if lod < 2 else [
            (0.0, -0.5 * length - 0.04, 0.56),
            (0.02, -0.5 * length + 0.82, 0.43),
        ]
        acc.add_bmesh(
            "surface:rope",
            _xform_bm(make_tube(painter_pts, radius=0.0125, radial_segs=6 if lod == 0 else (4 if lod == 1 else 3), closed=False, twist_lobes=3 if lod == 0 else 0, twist_amp=0.14, twist_pitch=0.055, cap_style="round" if lod < 2 else "flat")),
            "bow_painter",
            preserve_uv0=True,
        )

    def _hull_slice(t0: float, t1: float, side_sign: float | None) -> dict:
        pts: list[list[float]] = []
        for t in (t0, t1):
            hb, kz, sz = _boat_hull_params(t)
            y = (t - 0.5) * length
            if side_sign is None:
                pts.extend([_xform_pt((-hb, y, sz)), _xform_pt((hb, y, sz)), _xform_pt((-hb * 0.65, y, kz)), _xform_pt((hb * 0.65, y, kz))])
            else:
                s = side_sign
                pts.extend([_xform_pt((s * hb, y, sz)), _xform_pt((s * (hb - 0.14), y, sz)), _xform_pt((s * hb * 0.72, y, kz + 0.04)), _xform_pt((s * (hb * 0.72 - 0.14), y, kz + 0.04))])
        return solid_hull_bl(pts)

    sole_pts = []
    for t in (0.14, 0.86):
        hb, kz, _ = _boat_hull_params(t)
        y = (t - 0.5) * length
        for sx in (-1.0, 1.0):
            sole_pts.append(_xform_pt((sx * hb * 0.68, y, kz)))
            sole_pts.append(_xform_pt((sx * hb * 0.68, y, kz + 0.12)))

    solids = [
        _hull_slice(0.0, 0.24, None),
        _hull_slice(0.24, 0.86, -1.0),
        _hull_slice(0.24, 0.86, 1.0),
        solid_hull_bl(sole_pts),
        _hull_slice(0.86, 1.0, None),
    ]
    return export_prop("beach_boat", _build, solids, out_dir, lod_screen_heights=(0.42, 0.15, 0.0), recipes_dir=recipes_dir)


LAND_ORDER: tuple[str, ...] = (
    "fence",
    "gate",
    "cart",
    "well",
    "trough",
    "beach_boat",
)

LAND_PROPS = {
    "fence": build_fence,
    "gate": build_gate,
    "cart": build_cart,
    "well": build_well,
    "trough": build_trough,
    "beach_boat": build_beach_boat,
}
