"""Batch-1 deck fitting props: cleat, belaying_pin, rope_coil (Lees 1979, Mondfeld 1989, Steel 1794)."""

from __future__ import annotations

import math
from pathlib import Path

import bpy
import bmesh
from mathutils import Matrix, Vector

from .common import (
    PartAccumulator,
    bevel_sharp_edges,
    export_prop,
    make_beveled_box,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_tube,
    set_smooth_by_angle,
    solid_box_bl,
    solid_frustum_bl,
)


def build_cleat(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """16-inch timber horned belaying/sheet cleat with forged iron mounting bolts (Mondfeld 1989)."""
    # Dimensions: 0.42 m long (X), 0.118 m tall (Z), 0.096 m base width (Y). Origin at bottom center z = 0.
    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bevel_w = [0.007, 0.004, 0.0][lod]
        bevel_s = [2, 1, 0][lod]

        # 1. Broad beveled mounting base pad resting at z = 0 (surface:spar)
        bm_base = make_beveled_box(
            (0.245, 0.096, 0.028),
            center=(0.0, 0.0, 0.014),
            bevel=bevel_w * 0.75,
            bevel_segs=bevel_s,
        )
        acc.add_bmesh("surface:spar", bm_base, "cleat_base", grain_axis="X", wear_edge=0.82)

        # 2. Sculpted cleat body (neck/waist + sweeping upturned horns) extruded along Y in XZ plane
        # Clean symmetric 2D outline in (x, z), CCW, with smooth concave transition under horns
        if lod < 2:
            outline = [
                (-0.088, 0.024),
                (0.088, 0.024),
                (0.078, 0.044),
                (0.082, 0.058),
                (0.098, 0.068),
                (0.140, 0.076),
                (0.185, 0.086),
                (0.207, 0.098),
                (0.208, 0.110),
                (0.194, 0.118),
                (0.135, 0.114),
                (0.055, 0.108),
                (-0.055, 0.108),
                (-0.135, 0.114),
                (-0.194, 0.118),
                (-0.208, 0.110),
                (-0.207, 0.098),
                (-0.185, 0.086),
                (-0.140, 0.076),
                (-0.098, 0.068),
                (-0.082, 0.058),
                (-0.078, 0.044),
            ]
        else:
            outline = [
                (-0.085, 0.024),
                (0.085, 0.024),
                (0.085, 0.068),
                (0.208, 0.092),
                (0.202, 0.116),
                (-0.202, 0.116),
                (-0.208, 0.092),
                (-0.085, 0.068),
            ]

        # Build in XY then rotate +90 deg about X so outline lies in XZ and thickness is along Y
        rot = Matrix.Rotation(math.pi / 2.0, 4, "X")
        bm_horn = make_extruded_poly(
            outline,
            -0.032,
            0.032,
            bevel=bevel_w * 0.85,
            bevel_segs=bevel_s,
            transform=rot,
        )
        for v in bm_horn.verts:
            ax = abs(v.co.x)
            if ax > 0.09:
                taper = max(0.56, 1.0 - 0.44 * ((ax - 0.09) / 0.12))
                v.co.y *= taper
        bm_horn.normal_update()
        # Keep broad planar front/back cheek faces crisp (flat-shaded) while beveled rims stay smooth
        for f in bm_horn.faces:
            f.smooth = abs(f.normal.y) < 0.85
        acc.add_bmesh("surface:spar", bm_horn, "cleat_horns", grain_axis="X", wear_edge=0.90)

        # 3. Two forged iron square-headed deck bolts & round washers through base pad (surface:iron)
        w_segs = [12, 8, 6][lod]
        for idx, bx in enumerate((-0.098, 0.098)):
            if lod < 2:
                bm_w = make_lathe(
                    [(0.026, 0.017), (0.030, 0.017), (0.031, 0.014)],
                    segments=w_segs,
                    center=(bx, 0.0, 0.0),
                    axis="Z",
                )
                acc.add_bmesh("surface:iron", bm_w, f"washer_{idx}", grain_axis="Z", preserve_uv0=True)
            bm_head = make_beveled_box(
                (0.020, 0.020, 0.014),
                center=(bx, 0.0, 0.036),
                bevel=0.0025 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            acc.add_bmesh("surface:iron", bm_head, f"bolt_{idx}", grain_axis="Z", wear_edge=0.88)

    solids = [
        solid_box_bl((0.0, 0.0, 0.015), (0.123, 0.048, 0.015)),
        solid_box_bl((0.0, 0.0, 0.048), (0.088, 0.034, 0.022)),
        solid_box_bl((0.0, 0.0, 0.094), (0.210, 0.032, 0.024)),
    ]

    return export_prop(
        "cleat",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.24, 0.08, 0.0),
        recipes_dir=recipes_dir,
    )


def build_belaying_pin(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """16-inch (0.406 m) turned hardwood belaying pin. Origin z = 0 at underside of pinrail collar."""
    # Shaft below pinrail: z = -0.215 to 0.0; collar + turned handle above rail: z = 0.0 to +0.191.
    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        segs = [24, 14, 8][lod]
        if lod == 0:
            profile = [
                (-0.215, 0.004),
                (-0.213, 0.009),
                (-0.206, 0.0115),
                (-0.140, 0.0128),
                (-0.045, 0.0138),
                (-0.003, 0.0142),
                # Collar shoulder that rests on pinrail top (z = 0)
                (0.000, 0.0220),
                (0.004, 0.0235),
                (0.014, 0.0235),
                (0.020, 0.0200),
                (0.030, 0.0148),
                # Concave hand grip waist
                (0.055, 0.0136),
                (0.082, 0.0152),
                # Swelled baluster upper handle
                (0.115, 0.0195),
                (0.142, 0.0218),
                (0.162, 0.0205),
                (0.175, 0.0165),
                (0.184, 0.0115),
                (0.189, 0.0065),
                (0.191, 0.0025),
            ]
        elif lod == 1:
            profile = [
                (-0.215, 0.006),
                (-0.205, 0.0115),
                (-0.002, 0.0140),
                (0.002, 0.0232),
                (0.016, 0.0225),
                (0.042, 0.0138),
                (0.105, 0.0185),
                (0.146, 0.0218),
                (0.176, 0.0160),
                (0.191, 0.004),
            ]
        else:
            profile = [
                (-0.215, 0.010),
                (-0.002, 0.014),
                (0.005, 0.023),
                (0.035, 0.014),
                (0.148, 0.022),
                (0.191, 0.006),
            ]

        bm_pin = make_lathe(profile, segments=segs, center=(0.0, 0.0, 0.0), axis="Z")
        acc.add_bmesh(
            "surface:spar",
            bm_pin,
            "belaying_pin_body",
            grain_axis="Z",
            preserve_uv0=True,
            wear_flat=0.58,
            wear_edge=0.88,
        )

    solids = [
        solid_frustum_bl(-0.215, 0.012, 0.000, 0.0145, sides=8),
        solid_frustum_bl(0.000, 0.0235, 0.191, 0.0218, sides=8),
    ]

    return export_prop(
        "belaying_pin",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.20, 0.07, 0.0),
        recipes_dir=recipes_dir,
    )


def build_rope_coil(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """2-layer neatly flemished/laid hemp deck rope coil (0.58 m dia, 24 mm line). Origin at z = 0."""
    rope_r = 0.0125  # 25 mm diameter running rigging line (~3" circ)
    r_inner = 0.078
    r_outer = 0.278  # outer rope edge at 0.278 + 0.0125 = 0.2905 m -> ~0.58 m diameter

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        if lod == 2:
            # LOD2: clean solid stepped spiral disc profile (<= 240 tris) so silhouette reads unmistakably
            profile = [
                (0.000, r_inner * 0.85),
                (0.006, r_outer + rope_r * 0.9),
                (0.022, r_outer + rope_r),
                (0.030, r_outer - rope_r * 0.4),
                (0.042, r_outer - rope_r * 1.4),
                (0.056, r_outer - rope_r * 2.2),
                (0.062, r_inner + rope_r),
                (0.046, r_inner * 0.80),
                (0.018, r_inner * 0.85),
            ]
            # Use closed hollow ring so center hole of coil stays open!
            bm_ring = make_hollow_ring(profile, segments=14, center=(0.0, 0.0, 0.0), axis="Z")
            acc.add_bmesh("surface:rope", bm_ring, "coil_lod2", grain_axis="X", preserve_uv0=True)
            return

        # LOD0 / LOD1: continuous watertight spiral rope coil (2 layers + crossing bitter end)
        turns_l1 = 5.0
        turns_l2 = 3.6
        pts_per_turn = 19 if lod == 0 else 10
        rad_segs = 8 if lod == 0 else 5

        pts: list[tuple[float, float, float]] = []

        # Layer 1: flat spiral on deck from outer edge inward (z = rope_r)
        n1 = int(turns_l1 * pts_per_turn)
        for i in range(n1 + 1):
            t = i / n1
            ang = t * turns_l1 * 2.0 * math.pi
            # Slight organic rope-lay waviness (deterministic)
            r = r_outer * (1.0 - t) + r_inner * t + 0.0022 * math.sin(ang * 2.7 + 0.4)
            z = rope_r * 1.02 + 0.0012 * math.sin(ang * 3.1)
            pts.append((math.cos(ang) * r, math.sin(ang) * r, z))

        # Smooth transition step up onto Layer 2
        n_trans = 10 if lod == 0 else 5
        ang_l1_end = turns_l1 * 2.0 * math.pi
        for i in range(1, n_trans + 1):
            u = i / n_trans
            ang = ang_l1_end + u * 0.65 * math.pi
            r = r_inner + rope_r * 1.2 * u
            z = rope_r * (1.02 + 1.72 * (0.5 - 0.5 * math.cos(u * math.pi)))
            pts.append((math.cos(ang) * r, math.sin(ang) * r, z))

        # Layer 2: spiral outward resting in the troughs of Layer 1
        n2 = int(turns_l2 * pts_per_turn)
        ang_l2_start = ang_l1_end + 0.65 * math.pi
        r2_start = r_inner + rope_r * 1.2
        r2_end = r_outer - rope_r * 2.2
        for i in range(1, n2 + 1):
            t = i / n2
            ang = ang_l2_start + t * turns_l2 * 2.0 * math.pi
            r = r2_start * (1.0 - t) + r2_end * t + 0.0020 * math.cos(ang * 2.3)
            z = rope_r * 2.74 + 0.0015 * math.sin(ang * 2.9 + 1.0)
            pts.append((math.cos(ang) * r, math.sin(ang) * r, z))

        # Bitter end: sweeps gracefully inward & over the top edge, resting cleanly on layer 2
        last_p = pts[-1]
        last_ang = math.atan2(last_p[1], last_p[0])
        tail_steps = 10 if lod == 0 else 5
        for i in range(1, tail_steps + 1):
            u = i / tail_steps
            ang = last_ang + u * 0.85
            r = r2_end * (1.0 - 0.62 * u)
            z = rope_r * (2.74 + 1.35 * math.sin(u * math.pi * 0.75) + 0.30 * u)
            pts.append((math.cos(ang) * r, math.sin(ang) * r, z))

        bm_coil = make_tube(
            pts,
            rope_r,
            radial_segs=rad_segs,
            closed=False,
            twist_lobes=3 if lod == 0 else 0,
            twist_amp=0.13,
            twist_pitch=rope_r * 6.5,
            cap_style="round",
        )
        acc.add_bmesh(
            "surface:rope",
            bm_coil,
            "rope_coil_body",
            grain_axis="X",
            preserve_uv0=True,
            wear_flat=0.48,
            wear_edge=0.68,
        )

    solids = [
        solid_frustum_bl(0.0, r_outer + rope_r, rope_r * 4.4, r_outer - rope_r * 1.5, sides=10),
    ]

    return export_prop(
        "rope_coil",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.30, 0.10, 0.0),
        recipes_dir=recipes_dir,
    )
