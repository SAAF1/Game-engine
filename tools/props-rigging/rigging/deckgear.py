"""Deck seamanship gear: fire_bucket, boarding_pike_rack, and flemish_hawser."""

from __future__ import annotations

import math
from pathlib import Path

from .common import (
    PartAccumulator,
    box_solid_gltf,
    cyl_hull_gltf,
    export_prop,
    make_beveled_box,
    make_cylinder_between,
    make_hollow_ring,
    make_lathe,
    make_sphere,
    make_tube,
    transform_bm,
)


def build_fire_bucket(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Iron-hooped riveted leather/oak shipboard fire bucket with tarred interior & knotted hemp lanyard."""
    name = "fire_bucket"
    lods: dict[int, PartAccumulator] = {}

    r_bot = 0.120
    r_top = 0.148
    h = 0.340
    wall = 0.016

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        segs = 20 if lod == 0 else (12 if lod == 1 else 6)
        rope_segs = 7 if lod == 0 else (5 if lod == 1 else 4)
        bev_segs = 1 if lod == 0 else 0

        # 1. Outer painted red shell (solid bottom rim + tapered outer/lip wall)
        if lod <= 1:
            shell_prof = [
                (0.0, r_bot - 0.008),
                (0.012, r_bot),
                (h - 0.010, r_top),
                (h, r_top - 0.004),
                (h, r_top - wall),
                (h - 0.025, r_top - wall - 0.002),
                (0.032, r_bot - wall),
                (0.012, r_bot - wall - 0.006),
            ]
            acc.add_bmesh(
                "surface:painted/red",
                make_hollow_ring(shell_prof, segments=segs),
                "bucket_shell",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:painted/red",
                make_lathe([(0.0, r_bot - 0.006), (0.028, r_bot - 0.008)], segments=segs),
                "bucket_base",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:painted/red",
                make_lathe([(0.0, r_bot), (h, r_top)], segments=segs),
                "bucket_shell",
                preserve_uv0=True,
            )

        # 2. Waterproof pitched/tarred interior liner bowl (clean dark recessed cavity from above)
        if lod <= 1:
            liner_prof = [
                (0.026, r_bot - wall - 0.002),
                (h - 0.028, r_top - wall - 0.001),
                (h - 0.024, r_top - wall - 0.006),
                (0.032, r_bot - wall - 0.007),
            ]
            acc.add_bmesh(
                "surface:tarred",
                make_hollow_ring(liner_prof, segments=segs),
                "tarred_liner",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:tarred",
                make_lathe([(0.026, r_bot - wall - 0.002), (0.042, r_bot - wall - 0.003)], segments=segs),
                "tarred_floor",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:tarred",
                make_lathe([(h - 0.015, r_top - wall - 0.002), (h + 0.002, r_top - wall - 0.002)], segments=segs),
                "tarred_cap",
                preserve_uv0=True,
            )

        # 3. Three beveled riveted iron hoops + opposing lug ears + bail arch
        if lod <= 1:
            for hi, (hz, hh) in enumerate(((0.052, 0.026), (0.175, 0.024), (0.295, 0.028))):
                t = hz / h
                rr = r_bot + (r_top - r_bot) * t
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring(
                        [(hz - hh * 0.5, rr - 0.002), (hz - hh * 0.5, rr + 0.006), (hz + hh * 0.5, rr + 0.006), (hz + hh * 0.5, rr - 0.002)],
                        segments=segs,
                    ),
                    f"hoop_{hi}",
                    preserve_uv0=True,
                )
        else:
            rr = r_bot + (r_top - r_bot) * 0.5
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(0.16, rr + 0.006), (0.19, rr + 0.006)], segments=segs),
                "hoop_0",
                preserve_uv0=True,
            )

        for side, sx in (("l", -r_top), ("r", r_top)):
            sign = -1.0 if side == "l" else 1.0
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.020, 0.038, 0.072), center=(sx + sign * 0.004, 0.0, h + 0.012), bevel=0.004, bevel_segs=bev_segs),
                f"lug_{side}",
            )

        n_bail = 13 if lod == 0 else (7 if lod == 1 else 4)
        bail_pts = []
        tilt = math.radians(24.0)
        for i in range(n_bail):
            a = math.pi * (i / (n_bail - 1))
            bx = -math.cos(a) * (r_top + 0.012)
            rz = math.sin(a) * (r_top + 0.038)
            by = -math.sin(tilt) * rz
            bz = (h + 0.036) + math.cos(tilt) * rz
            bail_pts.append((bx, by, bz))
        acc.add_bmesh(
            "surface:iron",
            make_tube(bail_pts, 0.0085, radial_segs=rope_segs),
            "iron_bail",
        )

        # 4. Knotted natural hemp rope lanyard trailing neatly down front-side onto deck z = 0.012
        lanyard_pts = (
            [
                (0.0, -0.082, h + 0.165),
                (0.035, -0.145, h + 0.085),
                (0.075, -0.185, 0.250),
                (0.112, -0.175, 0.105),
                (0.145, -0.145, 0.020),
                (0.205, -0.095, 0.012),
                (0.245, -0.025, 0.012),
            ]
            if lod <= 1
            else [
                (0.0, -0.082, h + 0.165),
                (0.115, -0.168, 0.120),
                (0.235, -0.045, 0.014),
            ]
        )
        acc.add_bmesh(
            "surface:rope",
            make_tube(lanyard_pts, 0.0095, radial_segs=rope_segs, twist_lobes=3 if lod == 0 else 0, twist_amp=0.11, twist_pitch=0.045),
            "hemp_lanyard",
            preserve_uv0=True,
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:rope",
                make_sphere(0.017, (0.245, -0.025, 0.017), segments=8 if lod == 0 else 5, rings=5 if lod == 0 else 4),
                "lanyard_knot",
                preserve_uv0=True,
            )

        lods[lod] = acc

    solids = [
        cyl_hull_gltf((0.0, 0.0, h * 0.5), r_top + 0.008, h, segments=8),
        box_solid_gltf((0.0, -0.03, h + 0.09), (0.32, 0.12, 0.18)),
        box_solid_gltf((0.16, -0.12, 0.03), (0.18, 0.16, 0.06)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.30, 0.10, 0.0))


def _make_pike_head(cx: float, cy: float, z_base: float, lod: int):
    """Forged wrought-iron leaf-shaped boarding pike spearhead (>= 8 mm thick, watertight beveled)."""
    bm = make_beveled_box((0.046, 0.014, 0.18), center=(0.0, 0.0, 0.09), bevel=0.004 if lod == 0 else 0.0, bevel_segs=1 if lod == 0 else 0)
    for v in bm.verts:
        t = max(0.0, min(1.0, v.co.z / 0.18))
        if t < 0.25:
            sx = 0.50 + (t / 0.25) * 0.50
            sy = 0.90
        else:
            u = (t - 0.25) / 0.75
            sx = max(0.18, 1.0 - 0.82 * (u ** 1.15))
            sy = max(0.55, 1.0 - 0.45 * u)
        v.co.x = v.co.x * sx + cx
        v.co.y = v.co.y * sy + cy
        v.co.z += z_base
    bm.normal_update()
    return bm


def build_boarding_pike_rack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Curved 120-deg oak mast-collar rack holding 4 full-height (2.33 m) boarding pikes (Lavery 1987)."""
    name = "boarding_pike_rack"
    lods: dict[int, PartAccumulator] = {}

    r_in = 0.29
    r_out = 0.41
    r_pike = 0.35
    arc_deg = 120.0
    upper_z = 1.05
    pike_angles_deg = [-42.0, -14.0, 14.0, 42.0]
    stanchion_angles_deg = [-54.0, 0.0, 54.0]

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        arc_steps = 8 if lod == 0 else (5 if lod == 1 else 2)
        shaft_segs = 8 if lod == 0 else (6 if lod == 1 else 4)

        # 1. Curved lower base ring segments + upper notched mast-collar rail segments
        for ring_tag, z0, h_r in (("base_ring", 0.0, 0.068), ("upper_rail", upper_z - 0.036, 0.072)):
            for i in range(arc_steps):
                a0 = math.radians(-arc_deg * 0.5 + arc_deg * (i / arc_steps))
                a1 = math.radians(-arc_deg * 0.5 + arc_deg * ((i + 1) / arc_steps))
                am = 0.5 * (a0 + a1)
                chord = 2.0 * r_pike * math.sin((a1 - a0) * 0.5) + 0.016
                cx = math.sin(am) * r_pike
                cy = -math.cos(am) * r_pike
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_beveled_box(
                        (chord, r_out - r_in, h_r),
                        center=(cx, cy, z0 + h_r * 0.5),
                        bevel=0.006 if lod == 0 else 0.0,
                        bevel_segs=bev_segs,
                        rot_euler=(0.0, 0.0, am),
                    ),
                    f"{ring_tag}_{i}",
                    grain_axis="X",
                )

        # 2. Vertical oak stanchions joining base ring to upper collar
        st_degs = stanchion_angles_deg if lod <= 1 else (-54.0, 54.0)
        for si, ad in enumerate(st_degs):
            a = math.radians(ad)
            sx = math.sin(a) * r_pike
            sy = -math.cos(a) * r_pike
            acc.add_bmesh(
                "surface:spar/dark",
                make_beveled_box(
                    (0.056, 0.072, upper_z - 0.068),
                    center=(sx, sy, 0.068 + (upper_z - 0.068) * 0.5),
                    bevel=0.005 if lod == 0 else 0.0,
                    bevel_segs=bev_segs,
                    rot_euler=(0.0, 0.0, a),
                ),
                f"stanchion_{si}",
                grain_axis="Z",
            )

        # Iron mast-clasp mounting brackets protruding inward at both ends of upper collar
        for side_i, ad in enumerate((-arc_deg * 0.5, arc_deg * 0.5)):
            a = math.radians(ad)
            bx = math.sin(a) * (r_in - 0.014)
            by = -math.cos(a) * (r_in - 0.014)
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box(
                    (0.040, 0.058, 0.056),
                    center=(bx, by, upper_z),
                    bevel=0.004 if lod == 0 else 0.0,
                    bevel_segs=bev_segs,
                    rot_euler=(0.0, 0.0, a),
                ),
                f"mast_strap_{side_i}",
            )

        # 3. Four full-height (2.33 m) boarding pikes: iron butt shoe, ash shaft, socket/langet, leaf spearhead
        for pi, ad in enumerate(pike_angles_deg):
            a = math.radians(ad)
            px = math.sin(a) * r_pike
            py = -math.cos(a) * r_pike
            if lod <= 1:
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring([(0.062, 0.020), (0.062, 0.029), (0.105, 0.029), (0.105, 0.020)], segments=8 if lod == 0 else 5, center=(px, py, 0.0)),
                    f"cup_{pi}",
                    preserve_uv0=True,
                )
            acc.add_bmesh(
                "surface:spar",
                make_cylinder_between((px, py, 0.068), (px, py, 1.98), 0.019, 0.0165, segments=shaft_segs, bevel_end=(lod <= 1)),
                f"shaft_{pi}",
                grain_axis="Z",
            )
            acc.add_bmesh(
                "surface:iron",
                make_cylinder_between((px, py, 1.96), (px, py, 2.16), 0.021, 0.013, segments=shaft_segs, bevel_end=(lod <= 1)),
                f"socket_{pi}",
                grain_axis="Z",
            )
            acc.add_bmesh(
                "surface:iron",
                _make_pike_head(px, py, 2.15, lod),
                f"spearhead_{pi}",
            )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, -0.35, 0.035), (0.72, 0.14, 0.07)),
        box_solid_gltf((0.0, -0.35, upper_z), (0.72, 0.14, 0.08)),
        box_solid_gltf((-0.24, -0.26, 1.18), (0.16, 0.16, 2.34)),
        box_solid_gltf((0.0, -0.35, 1.18), (0.20, 0.14, 2.34)),
        box_solid_gltf((0.24, -0.26, 1.18), (0.16, 0.16, 2.34)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.32, 0.11, 0.0))


def build_flemish_hawser(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Flat Flemish-coiled 38 mm deck hawser with weighted monkey's-fist heaving line & oak marlinespike/fid."""
    name = "flemish_hawser"
    lods: dict[int, PartAccumulator] = {}

    r_hawser = 0.019
    pitch = 0.041
    r_inner = 0.068

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        rope_segs = 6 if lod == 0 else (5 if lod == 1 else 4)
        fid_segs = 10 if lod == 0 else (6 if lod == 1 else 5)

        # 1. Flat Flemish spiral coil (resting flat on deck, bottom tangent at z = 0)
        turns = 4.10 if lod == 0 else (3.60 if lod == 1 else 2.25)
        n_pts = 72 if lod == 0 else (32 if lod == 1 else 13)
        spiral_pts = []
        for i in range(n_pts):
            t = i / (n_pts - 1)
            ang = 2.0 * math.pi * turns * t
            rad = r_inner + pitch * turns * t * (4.10 / turns if lod == 2 else 1.0)
            z = r_hawser + (0.003 * math.sin(ang * 2.0) if lod == 0 else 0.0)
            if t > 0.96:
                rad += (t - 0.96) * 0.55
            spiral_pts.append((math.cos(ang) * rad, math.sin(ang) * rad, max(r_hawser, z)))

        acc.add_bmesh(
            "surface:rope",
            make_tube(
                spiral_pts,
                r_hawser * (1.35 if lod == 2 else 1.0),
                radial_segs=rope_segs,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.11,
                twist_pitch=0.072,
            ),
            "flemish_coil",
            preserve_uv0=True,
        )

        # 2. Tarred heaving line small coil beside front-right rim -> weighted monkey's-fist knot
        hx_c, hy_c = 0.255, -0.225
        r_heave = 0.009
        n_h = 28 if lod == 0 else (16 if lod == 1 else 6)
        heave_pts = []
        for i in range(n_h):
            t = i / (n_h - 1)
            ang = 2.0 * math.pi * 2.10 * t
            rad = 0.032 + 0.022 * 2.10 * t
            dz = 0.024 if t < 0.25 else (0.024 * (1.0 - (t - 0.25) / 0.75) if t < 0.55 else 0.0)
            heave_pts.append((hx_c + math.cos(ang) * rad, hy_c + math.sin(ang) * rad, r_heave + dz))
        acc.add_bmesh(
            "surface:rope/tarred",
            make_tube(heave_pts, r_heave, radial_segs=5 if lod == 0 else 4),
            "heaving_line",
            preserve_uv0=True,
        )

        mf_center = (0.315, -0.075, 0.036)
        acc.add_bmesh(
            "surface:rope/tarred",
            make_sphere(0.036, mf_center, segments=8 if lod == 0 else 5, rings=5 if lod == 0 else 4),
            "monkeys_fist_core",
            preserve_uv0=True,
        )
        if lod <= 1:
            mx, my, mz = mf_center
            for ri, axis in enumerate(("X", "Y", "Z")):
                ring_pts = []
                nr = 12 if lod == 0 else 8
                rr = 0.037
                for k in range(nr):
                    a = 2.0 * math.pi * k / nr
                    if axis == "X":
                        ring_pts.append((mx, my + math.cos(a) * rr, mz + math.sin(a) * rr))
                    elif axis == "Y":
                        ring_pts.append((mx + math.cos(a) * rr, my, mz + math.sin(a) * rr))
                    else:
                        ring_pts.append((mx + math.cos(a) * rr, my + math.sin(a) * rr, mz))
                acc.add_bmesh(
                    "surface:rope/tarred",
                    make_tube(ring_pts, 0.0085, radial_segs=4, closed=True),
                    f"monkeys_fist_band_{ri}",
                    preserve_uv0=True,
                )

        # 3. Turned dark-oak fid / marlinespike resting diagonally across the Flemish coil rim
        if lod <= 1:
            fid_prof = [
                (0.0, 0.0045),
                (0.18, 0.017),
                (0.28, 0.024),
                (0.32, 0.022),
                (0.34, 0.015),
                (0.365, 0.024),
                (0.385, 0.018),
            ]
        else:
            fid_prof = [(0.0, 0.006), (0.385, 0.024)]
        bm_fid = make_lathe(fid_prof, segments=fid_segs, axis="X")
        acc.add_bmesh(
            "surface:spar/dark",
            transform_bm(bm_fid, translate=(-0.18, 0.14, 0.056), rot_euler=(0.0, 0.07, -0.58)),
            "oak_fid",
            preserve_uv0=True,
        )

        lods[lod] = acc

    solids = [
        cyl_hull_gltf((0.0, 0.0, 0.022), 0.255, 0.044, segments=8),
        box_solid_gltf((0.28, -0.15, 0.036), (0.19, 0.26, 0.072)),
        box_solid_gltf((-0.02, 0.03, 0.056), (0.34, 0.12, 0.052)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.30, 0.10, 0.0))
