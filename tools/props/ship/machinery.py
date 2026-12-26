"""Batch 3 Ship Machinery & Gear: capstan, pump, and boat_hook."""

from __future__ import annotations

import math
from pathlib import Path

from mathutils import Matrix

from .common import (
    PartAccumulator,
    box_solid_gltf,
    cyl_hull_gltf,
    export_prop,
    make_beveled_box,
    make_cylinder_between,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_sphere,
    make_tube,
    transform_bm,
)


def build_capstan(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Vertical oak barrel capstan with 8 whelps, 8 square bar pigeonholes, and toothed iron pawl rim."""
    name = "capstan"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        lathe_segs = 20 if lod == 0 else (10 if lod == 1 else 6)

        # 1. Circular beveled oak pawl bed resting at z = 0
        bed_prof = [(0.0, 0.52), (0.01, 0.53), (0.06, 0.53), (0.075, 0.515)] if lod == 0 else [(0.0, 0.52), (0.075, 0.515)]
        acc.add_bmesh(
            "surface:spar/dark",
            make_lathe(bed_prof, segments=lathe_segs, center=(0.0, 0.0, 0.0)),
            "pawl_bed",
            preserve_uv0=True,
        )

        # Toothed forged-iron pawl rim around perimeter (16 ratchet teeth on LOD0)
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(
                    [(0.068, 0.42), (0.068, 0.49), (0.102, 0.49), (0.102, 0.42)],
                    segments=lathe_segs,
                    center=(0.0, 0.0, 0.0),
                ),
                "pawl_rim",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(0.068, 0.49), (0.102, 0.49)], segments=6),
                "pawl_rim_l2",
                preserve_uv0=True,
            )
        if lod == 0:
            for k in range(16):
                ang = 2.0 * math.pi * k / 16.0
                rot_m = Matrix.Rotation(ang, 4, "Z")
                bm_t = make_beveled_box((0.055, 0.036, 0.032), center=(0.455, 0.0, 0.114), bevel=0.004, bevel_segs=1)
                transform_bm(bm_t, matrix=rot_m)
                acc.add_bmesh("surface:iron", bm_t, f"pawl_tooth_{k}")
            # Two pivoted iron pawl drops
            for side in (0, 1):
                ang = side * math.pi + 0.35
                rot_m = Matrix.Rotation(ang, 4, "Z")
                bm_p = make_beveled_box((0.16, 0.048, 0.038), center=(0.35, 0.0, 0.132), bevel=0.005, bevel_segs=1, rot_euler=(0.0, -0.22, 0.0))
                transform_bm(bm_p, matrix=rot_m)
                acc.add_bmesh("surface:iron", bm_p, f"pawl_dog_{side}")

        # 2. Central tapered oak barrel (z = 0.07 -> 0.88)
        barrel_prof = [
            (0.07, 0.245),
            (0.24, 0.225),
            (0.50, 0.205),
            (0.74, 0.215),
            (0.88, 0.245),
        ] if lod == 0 else [(0.07, 0.24), (0.50, 0.205), (0.88, 0.24)]
        acc.add_bmesh(
            "surface:spar",
            make_lathe(barrel_prof, segments=20 if lod == 0 else (8 if lod == 1 else 6), center=(0.0, 0.0, 0.0)),
            "central_barrel",
            preserve_uv0=True,
        )

        # 3. 8 vertical beveled oak whelps bolted around the barrel (flared base + surge waist)
        if lod <= 1:
            n_whelps = 8
            whelp_pts = [
                (0.18, 0.08),
                (0.37, 0.08),
                (0.35, 0.18),
                (0.28, 0.36),
                (0.27, 0.56),
                (0.30, 0.74),
                (0.33, 0.88),
                (0.18, 0.88),
            ]
            for k in range(n_whelps):
                ang = 2.0 * math.pi * k / n_whelps
                mat_w = Matrix.Rotation(ang, 4, "Z") @ Matrix.Rotation(math.pi / 2.0, 4, "X")
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_extruded_poly(whelp_pts, -0.042, 0.042, bevel=0.008 if lod == 0 else 0.0, bevel_segs=bev_segs, matrix=mat_w),
                    f"whelp_{k}",
                    grain_axis="Z",
                )
                if lod == 0:
                    ang_mid = ang + math.pi / n_whelps
                    mat_c = Matrix.Rotation(ang_mid, 4, "Z")
                    for cz, cr in ((0.20, 0.295), (0.76, 0.255)):
                        bm_c = make_beveled_box((0.065, 0.145, 0.060), center=(cr, 0.0, cz), bevel=0.006, bevel_segs=1)
                        transform_bm(bm_c, matrix=mat_c)
                        acc.add_bmesh("surface:spar", bm_c, f"chock_{k}_{cz:.2f}")
        else:
            for k in range(4):
                ang = k * (math.pi * 0.5)
                bm_w = make_beveled_box((0.18, 0.08, 0.80), center=(0.24, 0.0, 0.48), bevel=0.0, bevel_segs=0)
                transform_bm(bm_w, matrix=Matrix.Rotation(ang, 4, "Z"))
                acc.add_bmesh("surface:spar/dark", bm_w, f"whelp_{k}", grain_axis="Z")

        # Upper and lower iron binding bands around whelps
        if lod <= 1:
            for bz, br, bh in ((0.14, 0.365, 0.042), (0.83, 0.325, 0.042)):
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring(
                        [(bz, br - 0.014), (bz, br + 0.008), (bz + bh, br + 0.008), (bz + bh, br - 0.014)],
                        segments=lathe_segs,
                    ),
                    f"whelp_band_{bz:.2f}",
                    preserve_uv0=True,
                )

        # 4. Drumhead (z = 0.88 -> 1.12) with 8 GENUINE RECESSED SQUARE PIGEONHOLES
        if lod <= 1:
            acc.add_bmesh(
                "surface:spar",
                make_lathe([(0.88, 0.415), (0.935, 0.425)], segments=lathe_segs),
                "drumhead_lower",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:spar",
                make_lathe([(1.035, 0.425), (1.095, 0.415), (1.135, 0.340), (1.150, 0.180)], segments=lathe_segs),
                "drumhead_upper",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:spar/dark",
                make_lathe([(0.930, 0.255), (1.040, 0.255)], segments=lathe_segs),
                "drumhead_core",
                preserve_uv0=True,
            )
            for k in range(8):
                ang = (k + 0.5) * (math.pi / 4.0)
                w_pts = [(0.24, -0.056), (0.422, -0.106), (0.422, 0.106), (0.24, 0.056)]
                mat_d = Matrix.Rotation(ang, 4, "Z")
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_extruded_poly(w_pts, 0.930, 1.040, bevel=0.008 if lod == 0 else 0.0, bevel_segs=1 if lod == 0 else 0, matrix=mat_d),
                    f"drum_divider_{k}",
                    grain_axis="Z",
                )
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(
                    [(1.055, 0.415), (1.055, 0.432), (1.092, 0.432), (1.092, 0.415)],
                    segments=lathe_segs,
                ),
                "drum_iron_hoop",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:spar",
                make_lathe([(0.88, 0.422), (1.10, 0.418), (1.145, 0.22)], segments=6),
                "drumhead_l2",
                preserve_uv0=True,
            )

        acc.add_bmesh(
            "surface:copper/bronze",
            make_lathe(
                [(1.14, 0.145), (1.16, 0.150), (1.185, 0.115), (1.198, 0.045)] if lod == 0 else [(1.14, 0.145), (1.195, 0.05)],
                segments=16 if lod == 0 else 6,
            ),
            "cap_boss",
            preserve_uv0=True,
        )

        lods[lod] = acc

    solids = [
        cyl_hull_gltf((0.0, 0.0, 0.06), 0.53, 0.12, segments=10),
        cyl_hull_gltf((0.0, 0.0, 0.50), 0.36, 0.78, segments=8),
        cyl_hull_gltf((0.0, 0.0, 1.02), 0.43, 0.28, segments=10),
        cyl_hull_gltf((0.0, 0.0, 1.17), 0.15, 0.06, segments=8),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))


def build_pump(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Elm-tube ship's bilge pump with iron cistern band, hollowed spout, brake lever, and spear rod."""
    name = "pump"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        lathe_segs = 18 if lod == 0 else (10 if lod == 1 else 6)

        # 1. Beveled oak deck coaming flange (z = 0 -> 0.08)
        acc.add_bmesh(
            "surface:spar/dark",
            make_beveled_box((0.44, 0.44, 0.08), center=(0.0, 0.0, 0.04), bevel=0.012, bevel_segs=bev_segs),
            "deck_flange",
            grain_axis="X",
        )
        if lod <= 1:
            for bx in (-0.17, 0.17):
                for by in (-0.17, 0.17):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.028, 0.028, 0.018), center=(bx, by, 0.088), bevel=0.004, bevel_segs=1),
                        f"flange_bolt_{bx:.2f}_{by:.2f}",
                    )

        # 2. Hollowed thick elm-tube pump barrel (z = 0.08 -> 0.94, outer r = 0.145, inner bore r = 0.080)
        if lod <= 1:
            barrel_ring = [
                (0.08, 0.148),
                (0.94, 0.142),
                (0.94, 0.080),
                (0.55, 0.080),
                (0.55, 0.020),
                (0.08, 0.020),
            ]
            acc.add_bmesh(
                "surface:deck",
                make_hollow_ring(barrel_ring, segments=lathe_segs),
                "elm_barrel",
                preserve_uv0=True,
            )
            for hz in (0.24, 0.54, 0.82):
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring(
                        [(hz, 0.140), (hz, 0.157), (hz + 0.040, 0.157), (hz + 0.040, 0.140)],
                        segments=lathe_segs,
                    ),
                    f"barrel_hoop_{hz:.2f}",
                    preserve_uv0=True,
                )
        else:
            acc.add_bmesh(
                "surface:deck",
                make_lathe([(0.08, 0.148), (0.94, 0.142)], segments=6),
                "elm_barrel_l2",
                preserve_uv0=True,
            )

        # 3. Flared cistern head (z = 0.92 -> 1.18, hollowed rim with wide iron cistern band)
        if lod <= 1:
            cistern_prof = [
                (0.92, 0.150),
                (0.96, 0.180),
                (1.18, 0.185),
                (1.18, 0.145),
                (0.97, 0.135),
                (0.92, 0.080),
            ]
            acc.add_bmesh(
                "surface:spar",
                make_hollow_ring(cistern_prof, segments=lathe_segs),
                "cistern_head",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(
                    [(0.99, 0.178), (0.99, 0.197), (1.075, 0.197), (1.075, 0.178)],
                    segments=lathe_segs,
                ),
                "cistern_band",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:spar",
                make_lathe([(0.92, 0.152), (1.18, 0.185)], segments=6),
                "cistern_head_l2",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(0.99, 0.197), (1.075, 0.197)], segments=6),
                "cistern_band_l2",
                preserve_uv0=True,
            )
        if lod == 0:
            for k in range(8):
                ang = 2.0 * math.pi * k / 8.0
                acc.add_bmesh(
                    "surface:iron",
                    make_sphere(0.011, (math.cos(ang) * 0.199, math.sin(ang) * 0.199, 1.032), segments=8, rings=5),
                    f"cistern_rivet_{k}",
                )

        # 4. Hollowed thick tapered discharge spout projecting toward -Y (z ~ 0.97)
        spout_rot = (0.12, 0.0, 0.0)
        if lod <= 1:
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.14, 0.42, 0.026), center=(0.0, -0.34, 0.935), bevel=0.004, bevel_segs=bev_segs, rot_euler=spout_rot),
                "spout_bottom",
                grain_axis="Y",
            )
            for sx in (-0.062, 0.062):
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box((0.026, 0.40, 0.095), center=(sx, -0.34, 0.985), bevel=0.004, bevel_segs=bev_segs, rot_euler=spout_rot),
                    f"spout_side_{sx:.2f}",
                    grain_axis="Y",
                )
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.158, 0.032, 0.098), center=(0.0, -0.49, 0.968), bevel=0.005, bevel_segs=1, rot_euler=spout_rot),
                "spout_iron_strap",
            )
        else:
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.15, 0.42, 0.10), center=(0.0, -0.34, 0.96), bevel=0.0, bevel_segs=0, rot_euler=spout_rot),
                "spout_l2",
                grain_axis="Y",
            )

        # 5. Twin forged-iron fulcrum cheek standards (x = +/-0.19, z = 1.02 -> 1.40) + pivot pin
        if lod <= 1:
            for side, sx in (("l", -0.192), ("r", 0.192)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.024, 0.075, 0.39), center=(sx, 0.13, 1.215), bevel=0.005, bevel_segs=bev_segs),
                    f"fulcrum_{side}",
                    grain_axis="Z",
                )
            acc.add_bmesh(
                "surface:iron",
                make_cylinder_between((-0.225, 0.13, 1.385), (0.225, 0.13, 1.385), 0.016, 0.016, segments=10 if lod == 0 else 6, bevel_end=lod == 0),
                "pivot_pin",
                grain_axis="X",
            )
            lever_pts = [
                (0.0, -0.04, 1.405),
                (0.0, 0.13, 1.385),
                (0.0, 0.42, 1.28),
                (0.0, 0.78, 1.13),
                (0.0, 1.04, 1.08),
            ]
            acc.add_bmesh(
                "surface:iron",
                make_tube(lever_pts, 0.020, radial_segs=8 if lod == 0 else 5),
                "brake_lever",
            )
            acc.add_bmesh(
                "surface:spar",
                make_cylinder_between((-0.14, 1.04, 1.08), (0.14, 1.04, 1.08), 0.024, 0.024, segments=12 if lod == 0 else 6),
                "brake_grip",
                grain_axis="X",
            )
            acc.add_bmesh(
                "surface:iron",
                make_cylinder_between((0.0, -0.02, 0.72), (0.0, -0.02, 1.41), 0.014, 0.014, segments=10 if lod == 0 else 5),
                "spear_rod",
            )
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.048, 0.048, 0.056), center=(0.0, -0.02, 1.405), bevel=0.006, bevel_segs=1),
                "spear_clevis",
            )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.40, 0.06, 0.36), center=(0.0, 0.13, 1.20), bevel=0.0, bevel_segs=0),
                "fulcrum_l2",
            )
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.048, 1.12, 0.048), center=(0.0, 0.50, 1.24), bevel=0.0, bevel_segs=0, rot_euler=(-0.31, 0.0, 0.0)),
                "brake_lever_l2",
            )
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.28, 0.05, 0.05), center=(0.0, 1.04, 1.08), bevel=0.0, bevel_segs=0),
                "brake_grip_l2",
            )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.04), (0.44, 0.44, 0.08)),
        cyl_hull_gltf((0.0, 0.0, 0.56), 0.16, 0.94, segments=8),
        cyl_hull_gltf((0.0, 0.0, 1.08), 0.20, 0.28, segments=8),
        box_solid_gltf((0.0, -0.34, 0.97), (0.16, 0.42, 0.13)),
        box_solid_gltf((0.0, 0.56, 1.24), (0.28, 1.18, 0.36)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))


def build_boat_hook(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """10-foot ash boat hook standing upright with forged double-pronged iron hook & ball-tipped spike."""
    name = "boat_hook"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        seg_p = 18 if lod == 0 else (10 if lod == 1 else 6)
        seg_h = 12 if lod == 0 else (6 if lod == 1 else 4)

        # 1. Tapered oiled ash shaft (2.68 m tall, butt resting at z = 0)
        shaft_prof = [
            (0.000, 0.018),
            (0.012, 0.024),
            (0.85, 0.023),
            (1.90, 0.020),
            (2.68, 0.018),
        ] if lod <= 1 else [(0.0, 0.023), (2.68, 0.018)]
        acc.add_bmesh(
            "surface:spar",
            make_lathe(shaft_prof, segments=seg_p, center=(0.0, 0.0, 0.0)),
            "ash_pole",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Iron butt ferrule protecting heel
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(
                    [(0.014, 0.020), (0.014, 0.0265), (0.068, 0.0260), (0.068, 0.020)],
                    segments=seg_p,
                ),
                "butt_ferrule",
                preserve_uv0=True,
            )

        # 2. Riveted conical forged-iron socket (z = 2.54 -> 2.74)
        sock_prof = [
            (2.54, 0.022),
            (2.60, 0.023),
            (2.68, 0.021),
            (2.74, 0.015),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(sock_prof, segments=seg_p, center=(0.0, 0.0, 0.0)),
            "iron_socket",
            preserve_uv0=True,
        )
        if lod == 0:
            for rz, ry in ((2.58, 0.024), (2.65, 0.023)):
                for sign in (-1.0, 1.0):
                    acc.add_bmesh(
                        "surface:iron",
                        make_sphere(0.0055, (0.0, sign * ry, rz), segments=6, rings=4),
                        f"rivet_{rz:.2f}_{sign:.0f}",
                    )

        # 3. Straight pushing spike (z = 2.72 -> 2.96) with chamfered blunt tip
        spike_prof = [
            (2.72, 0.014),
            (2.80, 0.012),
            (2.91, 0.0075),
            (2.95, 0.009),
            (2.965, 0.0045),
        ] if lod <= 1 else [(2.72, 0.014), (2.96, 0.006)]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(spike_prof, segments=seg_h, center=(0.0, 0.0, 0.0)),
            "push_spike",
            preserve_uv0=True,
        )

        # 4. Graceful curved forged grabbing hook (smooth forged curve out to +X and back down)
        hook_pts = [
            (0.000, 0.0, 2.735),
            (0.016, 0.0, 2.768),
            (0.036, 0.0, 2.796),
            (0.059, 0.0, 2.816),
            (0.084, 0.0, 2.825),
            (0.106, 0.0, 2.819),
            (0.122, 0.0, 2.799),
            (0.128, 0.0, 2.772),
            (0.121, 0.0, 2.742),
            (0.106, 0.0, 2.712),
        ] if lod == 0 else [
            (0.000, 0.0, 2.735),
            (0.055, 0.0, 2.820),
            (0.120, 0.0, 2.795),
            (0.106, 0.0, 2.712),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_tube(
                hook_pts,
                lambda s: 0.013 * (1.0 - 0.35 * s),
                radial_segs=seg_h,
            ),
            "grab_hook",
        )
        # Historical safety ball knob at tip of hook
        acc.add_bmesh(
            "surface:iron",
            make_sphere(0.014, (0.104, 0.0, 2.708), segments=10 if lod == 0 else 6, rings=6 if lod == 0 else 4),
            "hook_ball_tip",
        )

        # Second smaller opposite curved spur / double-prong lip on -X for pushing/snagging stays
        spur_pts = [
            (0.000, 0.0, 2.730),
            (-0.016, 0.0, 2.752),
            (-0.036, 0.0, 2.767),
            (-0.058, 0.0, 2.772),
            (-0.076, 0.0, 2.762),
            (-0.088, 0.0, 2.742),
        ] if lod == 0 else [
            (0.000, 0.0, 2.730),
            (-0.028, 0.0, 2.765),
            (-0.064, 0.0, 2.772),
            (-0.088, 0.0, 2.742),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_tube(spur_pts, lambda s: 0.011 * (1.0 - 0.35 * s), radial_segs=seg_h),
            "back_prong",
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_sphere(0.011, (-0.090, 0.0, 2.738), segments=8 if lod == 0 else 5, rings=5 if lod == 0 else 4),
                "back_prong_knob",
            )

        lods[lod] = acc

    solids = [
        cyl_hull_gltf((0.0, 0.0, 1.34), 0.026, 2.68, segments=8),
        box_solid_gltf((0.02, 0.0, 2.80), (0.24, 0.05, 0.34)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.28, 0.09, 0.0))
