"""Batch-1 deckware props: bucket, lantern, barrel, grating (Lavery 1987, Mondfeld 1989, RMG)."""

from __future__ import annotations

import math
from pathlib import Path

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

from .common import (
    PartAccumulator,
    bevel_sharp_edges,
    export_prop,
    make_beveled_box,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_stave,
    make_tube,
    set_smooth_by_angle,
    solid_box_bl,
    solid_frustum_bl,
    solid_hull_bl,
)


def build_bucket(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Royal Navy tapered oak stave deck bucket (0.30 m tall, 0.30 m rim dia, iron hoops & bail)."""
    h_body = 0.300
    r_bot = 0.116   # 0.232 m base dia
    r_top = 0.152   # 0.304 m rim dia
    wall_t = 0.017  # 17 mm oak stave thickness

    def r_out(z: float) -> float:
        return r_bot + (r_top - r_bot) * (z / h_body)

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod

        # 1. Tapered oak staves with real thickness & beveled seams (surface:deck)
        if lod == 0:
            n_staves = 12
            for i in range(n_staves):
                a0 = 2.0 * math.pi * i / n_staves
                a1 = 2.0 * math.pi * (i + 1) / n_staves
                z_pts = [
                    (0.0, r_out(0.0) - wall_t, r_out(0.0)),
                    (0.05, r_out(0.05) - wall_t, r_out(0.05)),
                    (h_body, r_out(h_body) - wall_t, r_out(h_body)),
                ]
                bm_st = make_stave(z_pts, a0, a1, gap_ang=0.007, bevel=0.0024, bevel_segs=1)
                acc.add_bmesh("surface:deck", bm_st, f"stave_{i}", grain_axis="Z", board_idx=i, wear_edge=0.84)
        else:
            # LOD1: watertight hollow wall; LOD2: clean 8-sided solid tapered body + rim
            segs = 14 if lod == 1 else 8
            ro0, ro1 = r_out(0.0), r_out(h_body)
            if lod == 1:
                ri0, ri1 = ro0 - wall_t, ro1 - wall_t
                wall_prof = [(0.0, ri0), (0.0, ro0), (h_body, ro1), (h_body, ri1)]
                bm_wall = make_hollow_ring(wall_prof, segments=segs)
            else:
                bm_wall = make_lathe([(0.0, ro0), (h_body, ro1)], segments=segs)
            acc.add_bmesh("surface:deck", bm_wall, "bucket_wall", grain_axis="Z", preserve_uv0=True)

        # 2. Recessed wooden bottom head (LOD0/1; LOD2 is already closed solid)
        if lod < 2:
            z_floor_bot = 0.020
            z_floor_top = 0.040
            r_floor = r_out(z_floor_top) - wall_t + 0.005
            bm_bot = make_lathe(
                [(z_floor_bot, r_floor), (z_floor_top, r_floor)],
                segments=16 if lod == 0 else 12,
            )
            acc.add_bmesh("surface:deck", bm_bot, "bucket_bottom", grain_axis="X", wear_flat=0.42, wear_crevice=0.30)

        # 3. Two forged iron hoops with beveled edges & riveted overlap tabs (surface:iron)
        hoop_segs = [20, 12, 8][lod]
        hoop_t = 0.0055
        hoop_h = 0.025
        for idx, z_h in enumerate((0.068, 0.242)):
            r0 = r_out(z_h - hoop_h * 0.5) - 0.001
            r1 = r_out(z_h + hoop_h * 0.5) - 0.001
            if lod == 0:
                prof = [
                    (z_h - hoop_h * 0.5, r0),
                    (z_h - hoop_h * 0.5 + 0.002, r0 + hoop_t),
                    (z_h + hoop_h * 0.5 - 0.002, r1 + hoop_t),
                    (z_h + hoop_h * 0.5, r1),
                ]
            else:
                prof = [
                    (z_h - hoop_h * 0.5, r0),
                    (z_h - hoop_h * 0.5, r0 + hoop_t),
                    (z_h + hoop_h * 0.5, r1 + hoop_t),
                    (z_h + hoop_h * 0.5, r1),
                ]
            bm_hp = make_hollow_ring(prof, segments=hoop_segs)
            acc.add_bmesh("surface:iron", bm_hp, f"hoop_{idx}", grain_axis="X", preserve_uv0=True, wear_edge=0.86)

            if lod == 0:
                ang_lap = 0.35 + idx * 1.1
                rm = 0.5 * (r0 + r1) + hoop_t + 0.0015
                bm_lap = make_beveled_box(
                    (0.006, 0.028, hoop_h * 0.92),
                    center=(math.cos(ang_lap) * rm, math.sin(ang_lap) * rm, z_h),
                    bevel=0.0015,
                    bevel_segs=1,
                    rot_euler=(0.0, 0.0, ang_lap),
                )
                acc.add_bmesh("surface:iron", bm_lap, f"hoop_lap_{idx}", grain_axis="Z")

        # 4. Opposing forged iron lug ears bolted at rim + arched forged iron bail handle (surface:iron)
        lug_z = h_body + 0.012
        if lod < 2:
            for side_i, sx in enumerate((-1.0, 1.0)):
                rx = r_top - wall_t * 0.35
                bm_lug = make_beveled_box(
                    (0.014, 0.026, 0.068),
                    center=(sx * rx, 0.0, h_body - 0.012),
                    bevel=0.0025 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_lug, f"lug_{side_i}", grain_axis="Z")
                if lod == 0:
                    eye_pts = [
                        (sx * (rx + 0.003), math.cos(2 * math.pi * k / 10) * 0.011, lug_z + math.sin(2 * math.pi * k / 10) * 0.011)
                        for k in range(10)
                    ]
                    bm_eye = make_tube(eye_pts, 0.0045, radial_segs=5, closed=True)
                    acc.add_bmesh("surface:iron", bm_eye, f"lug_eye_{side_i}", grain_axis="Z", preserve_uv0=True)

        bail_tilt = math.radians(24.0)
        bail_r = r_top + 0.004
        bail_steps = [16, 10, 5][lod]
        bail_pts = []
        for k in range(bail_steps + 1):
            ang = math.pi * k / bail_steps
            x = math.cos(ang) * bail_r
            arch_z = math.sin(ang) * (bail_r * 0.92)
            y = math.sin(bail_tilt) * arch_z
            z = lug_z + math.cos(bail_tilt) * arch_z
            bail_pts.append((x, y, z))
        bm_bail = make_tube(
            bail_pts,
            lambda t: 0.0055 * (1.0 + 0.32 * math.sin(t * math.pi)),
            radial_segs=[6, 5, 4][lod],
            closed=False,
            cap_style="round" if lod < 2 else "flat",
        )
        acc.add_bmesh("surface:iron", bm_bail, "bail_handle", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

    # 5 convex collision pieces: solid bottom + 4 curved wall quadrants so the bucket is hollow in physics!
    solids = [solid_frustum_bl(0.0, r_bot, 0.045, r_out(0.045), sides=8)]
    for q in range(4):
        a0 = q * (math.pi * 0.5)
        a1 = (q + 1) * (math.pi * 0.5)
        am = 0.5 * (a0 + a1)
        pts = []
        for z, ro in ((0.035, r_out(0.035)), (h_body, r_top)):
            ri = ro - wall_t * 1.1
            for a in (a0, am, a1):
                pts.append((math.cos(a) * ro, math.sin(a) * ro, z))
                pts.append((math.cos(a) * ri, math.sin(a) * ri, z))
        solids.append(solid_hull_bl(pts))

    return export_prop(
        "bucket",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.30, 0.10, 0.0),
        recipes_dir=recipes_dir,
    )


def _hex_pts(radius: float, angle_off: float = 0.0) -> list[tuple[float, float]]:
    return [
        (math.cos(angle_off + k * math.pi / 3.0) * radius, math.sin(angle_off + k * math.pi / 3.0) * radius)
        for k in range(6)
    ]


def build_lantern(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """18th-century hexagonal Royal Navy deck/poop lantern (iron frame, copper crown, horn/glass panes)."""
    r_base = 0.116
    r_body = 0.098
    z_plinth_top = 0.044
    z_glass_top = 0.242
    z_cornice_top = 0.272
    z_hood_top = 0.352

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bevel_w = [0.0035, 0.002, 0.0][lod]
        bevel_s = [1, 1, 0][lod]

        # 1. Stepped beveled hexagonal iron plinth base resting at z = 0 (surface:iron)
        if lod < 2:
            bm_p1 = make_extruded_poly(_hex_pts(r_base), 0.000, 0.020, bevel=bevel_w, bevel_segs=bevel_s)
            acc.add_bmesh("surface:iron", bm_p1, "plinth_lower", grain_axis="X", wear_edge=0.84)
            bm_p2 = make_extruded_poly(_hex_pts(r_body + 0.008), 0.018, z_plinth_top, bevel=bevel_w, bevel_segs=bevel_s)
            acc.add_bmesh("surface:iron", bm_p2, "plinth_upper", grain_axis="X", wear_edge=0.84)
        else:
            bm_p = make_extruded_poly(_hex_pts(r_base), 0.000, z_plinth_top, bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:iron", bm_p, "plinth_lod2", grain_axis="X")

        # 2. Six sturdy beveled corner stanchions (LOD0/1; LOD2 uses clean hex core + cornice + hood)
        if lod < 2:
            for k in range(6):
                ang = k * math.pi / 3.0
                cx = math.cos(ang) * r_body
                cy = math.sin(ang) * r_body
                bm_post = make_beveled_box(
                    (0.014, 0.014, z_glass_top - z_plinth_top + 0.012),
                    center=(cx, cy, 0.5 * (z_plinth_top + z_glass_top)),
                    bevel=0.0022 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                    rot_euler=(0.0, 0.0, ang),
                )
                acc.add_bmesh("surface:iron", bm_post, f"stanchion_{k}", grain_axis="Z", wear_edge=0.88)

            guard_r = r_body + 0.007
            g_pts = [(math.cos(k * math.pi / 3.0) * guard_r, math.sin(k * math.pi / 3.0) * guard_r, 0.143) for k in range(6)]
            bm_guard = make_tube(g_pts, 0.0042, radial_segs=5 if lod == 0 else 4, closed=True)
            acc.add_bmesh("surface:iron", bm_guard, "guard_ring", grain_axis="X", preserve_uv0=True)

        # 3. Six real-thickness beveled glazing panes (surface:iron/glass)
        if lod < 2:
            pane_in_r = r_body * math.cos(math.pi / 6.0) - 0.005
            pane_w = r_body - 0.010
            pane_h = (z_glass_top - z_plinth_top) + 0.004
            for k in range(6):
                ang = (k + 0.5) * math.pi / 3.0
                cx = math.cos(ang) * pane_in_r
                cy = math.sin(ang) * pane_in_r
                bm_gl = make_beveled_box(
                    (0.006, pane_w, pane_h),
                    center=(cx, cy, 0.5 * (z_plinth_top + z_glass_top)),
                    bevel=0.0012 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                    rot_euler=(0.0, 0.0, ang),
                )
                acc.add_bmesh("surface:iron/glass", bm_gl, f"pane_{k}", grain_axis="Z", wear_flat=0.50, wear_edge=0.60)
        else:
            bm_core = make_extruded_poly(_hex_pts(r_body), z_plinth_top, z_glass_top, bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:iron/glass", bm_core, "glazing_core", grain_axis="Z")

        # 4. Interior turned brass/copper candle dish & tallow candle stub
        if lod < 2:
            c_segs = 10 if lod == 0 else 8
            dish_prof = [
                (z_plinth_top - 0.002, 0.044),
                (z_plinth_top + 0.010, 0.048),
                (z_plinth_top + 0.014, 0.036),
                (z_plinth_top + 0.018, 0.022),
                (z_plinth_top + 0.038, 0.020),
                (z_plinth_top + 0.040, 0.025),
            ]
            bm_dish = make_lathe(dish_prof, segments=c_segs)
            acc.add_bmesh("surface:copper", bm_dish, "candle_holder", grain_axis="Z", preserve_uv0=True)

            wax_prof = [
                (z_plinth_top + 0.036, 0.016),
                (z_plinth_top + 0.120, 0.015),
                (z_plinth_top + 0.125, 0.012),
                (z_plinth_top + 0.127, 0.004),
            ]
            bm_wax = make_lathe(wax_prof, segments=c_segs)
            acc.add_bmesh("surface:canvas", bm_wax, "tallow_candle", grain_axis="Z", preserve_uv0=True)
        else:
            bm_wax2 = make_lathe([(z_plinth_top + 0.030, 0.016), (z_plinth_top + 0.122, 0.014)], segments=6)
            acc.add_bmesh("surface:canvas", bm_wax2, "tallow_candle_lod2", grain_axis="Z", preserve_uv0=True)

        # 5. Stepped hexagonal upper cornice + vented pyramidal/conical chimney hood
        bm_c1 = make_extruded_poly(_hex_pts(r_body + 0.015), z_glass_top - 0.004, z_cornice_top, bevel=bevel_w, bevel_segs=bevel_s)
        acc.add_bmesh("surface:iron", bm_c1, "cornice", grain_axis="X", wear_edge=0.86)

        hood_prof = (
            [(z_cornice_top - 0.002, r_body + 0.008), (z_cornice_top + 0.042, 0.060), (z_hood_top - 0.016, 0.046), (z_hood_top, 0.036)]
            if lod < 2
            else [(z_cornice_top - 0.002, r_body + 0.008), (z_hood_top, 0.036)]
        )
        bm_hood = make_lathe(hood_prof, segments=6)
        acc.add_bmesh("surface:iron", bm_hood, "chimney_hood", grain_axis="Z", preserve_uv0=True)

        if lod == 0:
            for k in range(6):
                ang = k * math.pi / 3.0
                p0 = Vector((math.cos(ang) * (r_body + 0.006), math.sin(ang) * (r_body + 0.006), z_cornice_top))
                p1 = Vector((math.cos(ang) * 0.048, math.sin(ang) * 0.048, z_hood_top - 0.012))
                bm_rib = make_tube([p0, p1], 0.0048, radial_segs=5, closed=False, cap_style="flat")
                acc.add_bmesh("surface:iron", bm_rib, f"hood_rib_{k}", grain_axis="Z", preserve_uv0=True)

        cap_segs = [14, 8, 6][lod]
        cap_prof = (
            [(z_hood_top - 0.004, 0.038), (z_hood_top + 0.004, 0.044), (z_hood_top + 0.012, 0.042), (z_hood_top + 0.022, 0.028), (z_hood_top + 0.028, 0.012)]
            if lod < 2
            else [(z_hood_top - 0.002, 0.042), (z_hood_top + 0.026, 0.016)]
        )
        bm_cap = make_lathe(cap_prof, segments=cap_segs)
        acc.add_bmesh("surface:copper", bm_cap, "vent_crown", grain_axis="Z", preserve_uv0=True, wear_edge=0.86)

        # 6. Top carrying lug & forged iron hanging ring (surface:iron)
        if lod < 2:
            bm_top_lug = make_beveled_box(
                (0.014, 0.014, 0.020),
                center=(0.0, 0.0, z_hood_top + 0.032),
                bevel=0.002 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            acc.add_bmesh("surface:iron", bm_top_lug, "top_lug", grain_axis="Z")

        ring_r = 0.027
        ring_z = z_hood_top + 0.042 + ring_r * 0.85
        r_segs = [14, 8, 6][lod]
        r_pts = [
            (math.cos(2 * math.pi * i / r_segs) * ring_r, 0.0, ring_z + math.sin(2 * math.pi * i / r_segs) * ring_r)
            for i in range(r_segs)
        ]
        bm_ring = make_tube(r_pts, 0.0052, radial_segs=[6, 4, 4][lod], closed=True)
        acc.add_bmesh("surface:iron", bm_ring, "carry_ring", grain_axis="Z", preserve_uv0=True, wear_edge=0.90)

    solids = [
        solid_frustum_bl(0.0, r_base, z_cornice_top, r_body + 0.014, sides=6),
        solid_frustum_bl(z_cornice_top, r_body + 0.012, z_hood_top + 0.028, 0.042, sides=6),
        solid_box_bl((0.0, 0.0, z_hood_top + 0.062), (0.033, 0.012, 0.034)),
    ]

    return export_prop(
        "lantern",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.28, 0.09, 0.0),
        recipes_dir=recipes_dir,
    )


def build_barrel(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Royal Navy 32-gallon coopered oak barrel (0.78 m tall, 0.56 m bilge dia, 16 staves, 6 iron hoops)."""
    h = 0.780
    r_head = 0.230   # 0.46 m head diameter
    r_bilge = 0.282  # 0.564 m bilge diameter
    wall_t = 0.024   # 24 mm oak stave thickness

    def r_out(z: float) -> float:
        u = (z / h) * 2.0 - 1.0
        return r_bilge - (r_bilge - r_head) * (u * u)

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod

        # 1. Coopered oak staves with real thickness, chime bevels & stave joints (surface:deck)
        if lod == 0:
            n_staves = 16
            z_levels = [0.0, 0.14, 0.39, 0.64, h]
            for i in range(n_staves):
                a0 = 2.0 * math.pi * i / n_staves
                a1 = 2.0 * math.pi * (i + 1) / n_staves
                z_pts = [(z, r_out(z) - wall_t, r_out(z)) for z in z_levels]
                bm_st = make_stave(z_pts, a0, a1, gap_ang=0.006, bevel=0.0028, bevel_segs=1)
                acc.add_bmesh("surface:deck", bm_st, f"stave_{i}", grain_axis="Z", board_idx=i, wear_edge=0.84)
        elif lod == 1:
            z_samples = [0.0, 0.14, 0.39, 0.64, h]
            prof_out = [(z, r_out(z)) for z in z_samples]
            prof_in = [(z, r_out(z) - wall_t) for z in reversed(z_samples)]
            bm_shell = make_hollow_ring(prof_out + prof_in, segments=14)
            acc.add_bmesh("surface:deck", bm_shell, "barrel_shell", grain_axis="Z", preserve_uv0=True)
        else:
            # LOD2: clean 10-sided solid bilged barrel lathe (80 tris)
            bm_shell = make_lathe([(0.0, r_head), (0.20, r_out(0.20)), (0.58, r_out(0.58)), (h, r_head)], segments=10)
            acc.add_bmesh("surface:deck", bm_shell, "barrel_shell", grain_axis="Z", preserve_uv0=True)

        # 2. Recessed oak heads (LOD0/1; LOD2 is closed solid)
        if lod < 2:
            r_disk = r_out(0.038) - wall_t + 0.006
            for tag, z0, z1 in (("head_bottom", 0.032, 0.054), ("head_top", h - 0.054, h - 0.032)):
                bm_hd = make_lathe([(z0, r_disk), (z1, r_disk)], segments=18 if lod == 0 else 12)
                acc.add_bmesh("surface:deck", bm_hd, tag, grain_axis="X", wear_flat=0.46, wear_crevice=0.32)

        # 3. Oak bung boss & tapered wooden bung stopper on the bilge (+X face)
        if lod < 2:
            bung_segs = 10 if lod == 0 else 8
            bung_prof = [
                (r_bilge - 0.012, 0.026),
                (r_bilge + 0.004, 0.025),
                (r_bilge + 0.014, 0.021),
                (r_bilge + 0.016, 0.016),
            ]
        else:
            bung_segs = 6
            bung_prof = [(r_bilge - 0.008, 0.024), (r_bilge + 0.014, 0.018)]
        bm_bung = make_lathe(bung_prof, segments=bung_segs, center=(0.0, 0.0, h * 0.5), axis="X")
        acc.add_bmesh("surface:spar", bm_bung, "bung_stopper", grain_axis="X", preserve_uv0=True, wear_edge=0.82)

        # 4. Six forged iron hoops (LOD2 uses 2 chime 10-sided rings -> 160 tris iron, total 264 <= 300)
        hoop_specs = [
            (0.038, 0.038),
            (0.165, 0.032),
            (0.295, 0.030),
            (h - 0.295, 0.030),
            (h - 0.165, 0.032),
            (h - 0.038, 0.038),
        ]
        active_hoops = hoop_specs if lod < 2 else [hoop_specs[0], hoop_specs[5]]
        hoop_segs = [18, 12, 8][lod]
        hoop_t = 0.007

        for idx, (zh, hw) in enumerate(active_hoops):
            r0 = r_out(zh - hw * 0.5) - 0.0015
            r1 = r_out(zh + hw * 0.5) - 0.0015
            if lod == 0:
                prof = [
                    (zh - hw * 0.5, r0),
                    (zh - hw * 0.5 + 0.0025, r0 + hoop_t),
                    (zh + hw * 0.5 - 0.0025, r1 + hoop_t),
                    (zh + hw * 0.5, r1),
                ]
            else:
                prof = [
                    (zh - hw * 0.5, r0),
                    (zh - hw * 0.5, r0 + hoop_t),
                    (zh + hw * 0.5, r1 + hoop_t),
                    (zh + hw * 0.5, r1),
                ]
            bm_h = make_hollow_ring(prof, segments=hoop_segs)
            acc.add_bmesh("surface:iron", bm_h, f"hoop_{idx}", grain_axis="X", preserve_uv0=True, wear_edge=0.88)

            if lod == 0:
                ang_lap = 0.5 + idx * 0.95
                rm = 0.5 * (r0 + r1) + hoop_t + 0.0018
                bm_lap = make_beveled_box(
                    (0.006, 0.042, hw * 0.92),
                    center=(math.cos(ang_lap) * rm, math.sin(ang_lap) * rm, zh),
                    bevel=0.0015,
                    bevel_segs=1,
                    rot_euler=(0.0, 0.0, ang_lap),
                )
                acc.add_bmesh("surface:iron", bm_lap, f"hoop_lap_{idx}", grain_axis="Z")

    # 3 stacked octagonal frusta closely matching the barrel's curved coopered bilge profile
    solids = [
        solid_frustum_bl(0.000, r_head + 0.007, 0.240, r_out(0.240) + 0.007, sides=10),
        solid_frustum_bl(0.240, r_out(0.240) + 0.007, 0.540, r_out(0.540) + 0.007, sides=10),
        solid_frustum_bl(0.540, r_out(0.540) + 0.007, h, r_head + 0.007, sides=10),
    ]

    return export_prop(
        "barrel",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_grating(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """18th-century oak main-hatch grating section (1.20 m x 0.90 m x 0.078 m) with flush lifting rings."""
    length_x = 1.200
    width_y = 0.900
    height_z = 0.078
    frame_w = 0.076  # sturdy perimeter oak border rails

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bevel_w = [0.0045, 0.0025, 0.0][lod]
        bevel_s = [1, 1, 0][lod]

        # 1. Perimeter oak frame: 2 full-length X rails + 2 inner Y end rails resting flush at z = 0 (surface:deck)
        inner_x = length_x - 2.0 * frame_w
        inner_y = width_y - 2.0 * frame_w

        for idx, sy in enumerate((-1.0, 1.0)):
            bm_rx = make_beveled_box(
                (length_x, frame_w, height_z),
                center=(0.0, sy * (width_y * 0.5 - frame_w * 0.5), height_z * 0.5),
                bevel=bevel_w,
                bevel_segs=bevel_s,
            )
            acc.add_bmesh("surface:deck", bm_rx, f"frame_x_{idx}", grain_axis="X", board_idx=idx, wear_edge=0.86)

        for idx, sx in enumerate((-1.0, 1.0)):
            bm_ry = make_beveled_box(
                (frame_w, inner_y + 0.004, height_z),
                center=(sx * (length_x * 0.5 - frame_w * 0.5), 0.0, height_z * 0.5),
                bevel=bevel_w,
                bevel_segs=bevel_s,
            )
            acc.add_bmesh("surface:deck", bm_ry, f"frame_y_{idx}", grain_axis="Y", board_idx=idx + 2, wear_edge=0.86)

        # 2. Interlocking oak ledges (along Y) and battens (along X) forming crisp square ventilation openings
        n_ledges_y = [8, 6, 3][lod]
        n_battens_x = [6, 4, 2][lod]
        bar_w = [0.040, 0.044, 0.055][lod]
        bar_h = 0.050
        bar_z = height_z - bar_h * 0.5

        for i in range(n_battens_x):
            y = -inner_y * 0.5 + inner_y * (i + 1) / (n_battens_x + 1)
            bm_bx = make_beveled_box(
                (inner_x + 0.012, bar_w, bar_h),
                center=(0.0, y, bar_z - (0.001 if lod == 0 else 0.0)),
                bevel=bevel_w * 0.7,
                bevel_segs=1 if lod < 2 else 0,
            )
            acc.add_bmesh("surface:deck", bm_bx, f"batten_{i}", grain_axis="X", board_idx=i, wear_edge=0.88)

        for j in range(n_ledges_y):
            x = -inner_x * 0.5 + inner_x * (j + 1) / (n_ledges_y + 1)
            bm_ly = make_beveled_box(
                (bar_w, inner_y + 0.012, bar_h + 0.006),
                center=(x, 0.0, bar_z - 0.003),
                bevel=bevel_w * 0.7,
                bevel_segs=1 if lod < 2 else 0,
            )
            acc.add_bmesh("surface:deck", bm_ly, f"ledge_{j}", grain_axis="Y", board_idx=j + 1, wear_edge=0.88)

        # 3. Two forged iron flush lifting rings + mounting plates on opposite end rails (surface:iron)
        ring_segs = 14 if lod == 0 else 8
        for idx, sx in enumerate((-1.0, 1.0)):
            rx = sx * (length_x * 0.5 - frame_w * 0.5)
            bm_plate = make_beveled_box(
                (0.052, 0.064, 0.007),
                center=(rx, 0.0, height_z + 0.002),
                bevel=0.0015 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            acc.add_bmesh("surface:iron", bm_plate, f"lift_plate_{idx}", grain_axis="Y")

            if lod < 2:
                r_ring = 0.022
                ring_pts = [
                    (rx + math.cos(2 * math.pi * k / ring_segs) * r_ring, math.sin(2 * math.pi * k / ring_segs) * r_ring, height_z + 0.009)
                    for k in range(ring_segs)
                ]
                bm_lr = make_tube(ring_pts, 0.0048, radial_segs=6 if lod == 0 else 4, closed=True)
                acc.add_bmesh("surface:iron", bm_lr, f"lift_ring_{idx}", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

    # Single flat walkable top collision box so crew & crates move smoothly across the hatch grating
    solids = [
        solid_box_bl((0.0, 0.0, height_z * 0.5), (length_x * 0.5, width_y * 0.5, height_z * 0.5)),
    ]

    return export_prop(
        "grating",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.40, 0.14, 0.0),
        recipes_dir=recipes_dir,
    )
