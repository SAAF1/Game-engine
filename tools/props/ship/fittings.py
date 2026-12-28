"""Batch 3 Ship Hero Fittings: ships_bell, wheel, and binnacle."""

from __future__ import annotations

import math
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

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
    set_smooth,
    transform_bm,
)


def _bell_hollow_profile(outer_scale: float = 1.0, detail: int = 2) -> list[tuple[float, float]]:
    """Closed CCW profile (z_from_mouth, radius) for a hollowed cast-bronze ship's bell (~0.38 m mouth, ~0.33 m tall)."""
    s = outer_scale
    if detail >= 2:
        outer = [
            (0.000, 0.192),
            (0.008, 0.196),
            (0.024, 0.186),  # thick soundbow bulge
            (0.048, 0.162),
            (0.056, 0.164),  # lower decorative bead ring
            (0.066, 0.153),
            (0.115, 0.130),  # graceful waist flare
            (0.178, 0.114),
            (0.232, 0.105),
            (0.242, 0.108),  # upper shoulder bead
            (0.254, 0.101),
            (0.292, 0.082),
            (0.318, 0.056),
            (0.330, 0.032),  # crown top
        ]
        inner = [
            (0.298, 0.026),  # inner ceiling (32 mm crown wall)
            (0.284, 0.058),
            (0.246, 0.078),
            (0.175, 0.090),
            (0.108, 0.104),
            (0.044, 0.128),
            (0.012, 0.154),
            (0.000, 0.174),  # soundbow wall thickness ~22 mm
        ]
    elif detail == 1:
        outer = [
            (0.000, 0.192),
            (0.024, 0.186),
            (0.066, 0.153),
            (0.150, 0.121),
            (0.242, 0.106),
            (0.295, 0.078),
            (0.330, 0.032),
        ]
        inner = [
            (0.298, 0.026),
            (0.246, 0.078),
            (0.140, 0.096),
            (0.036, 0.134),
            (0.000, 0.174),
        ]
    else:
        outer = [
            (0.000, 0.192),
            (0.045, 0.165),
            (0.185, 0.115),
            (0.330, 0.036),
        ]
        inner = [
            (0.295, 0.028),
            (0.155, 0.094),
            (0.000, 0.170),
        ]
    return [(z * s, r * s) for z, r in (outer + inner)]


def build_ships_bell(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Cast bronze ship's bell hung in a turned-oak belfry frame with clapper and lanyard."""
    name = "ships_bell"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod <= 1 else 0
        lathe_segs = 20 if lod == 0 else (10 if lod == 1 else 8)
        rope_segs = 8 if lod == 0 else (5 if lod == 1 else 4)
        tube_segs = 8 if lod == 0 else (5 if lod == 1 else 4)

        # 1. Oak base plinth resting squarely at z = 0
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.78, 0.46, 0.08), center=(0.0, 0.0, 0.04), bevel=0.010, bevel_segs=bev_segs),
            "plinth",
            grain_axis="X",
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:spar/dark",
                make_beveled_box((0.72, 0.40, 0.03), center=(0.0, 0.0, 0.095), bevel=0.006, bevel_segs=bev_segs),
                "plinth_step",
                grain_axis="X",
            )
        if lod == 0:
            for bx in (-0.33, 0.33):
                for by in (-0.17, 0.17):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.028, 0.028, 0.016), center=(bx, by, 0.088), bevel=0.0, bevel_segs=0),
                        f"bolt_{bx:.2f}_{by:.2f}",
                    )

        # 2. Turned oak belfry stanchions (left & right at x = +/-0.275)
        for side, sx in (("l", -0.275), ("r", 0.275)):
            if lod <= 1:
                prof = [
                    (0.11, 0.058),
                    (0.24, 0.054),
                    (0.27, 0.064),
                    (0.32, 0.046),
                    (0.56, 0.058),
                    (0.76, 0.042),
                    (0.84, 0.060),
                    (0.89, 0.046),
                    (1.06, 0.056),
                ] if lod == 0 else [
                    (0.11, 0.058),
                    (0.30, 0.046),
                    (0.58, 0.058),
                    (0.86, 0.048),
                    (1.06, 0.056),
                ]
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe(prof, segments=lathe_segs if lod == 0 else 10, center=(sx, 0.0, 0.0)),
                    f"post_{side}",
                    grain_axis="Z",
                    preserve_uv0=True,
                )
            else:
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.10, 0.10, 0.98), center=(sx, 0.0, 0.57), bevel=0.0, bevel_segs=0),
                    f"post_{side}",
                    grain_axis="Z",
                )

            # Capital pad and scroll brace knee under header beam
            if lod <= 1:
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_beveled_box((0.14, 0.18, 0.045), center=(sx, 0.0, 1.075), bevel=0.008, bevel_segs=bev_segs),
                    f"cap_{side}",
                    grain_axis="X",
                )
                sign = -1.0 if sx < 0 else 1.0
                knee_pts = [
                    (0.0, 0.0),
                    (sign * -0.11, 0.0),
                    (sign * -0.11, -0.025),
                    (sign * -0.03, -0.065),
                    (0.0, -0.14),
                ]
                if sign < 0:
                    knee_pts = list(reversed(knee_pts))
                mat_k = Matrix.Translation((sx - sign * 0.04, 0.0, 1.055)) @ Matrix.Rotation(math.pi / 2.0, 4, "X")
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_extruded_poly(knee_pts, -0.032, 0.032, bevel=0.005, bevel_segs=1 if lod == 0 else 0, matrix=mat_k),
                    f"knee_{side}",
                    grain_axis="X",
                )

        # 3. Cambered arch header beam & pitched rain cornice cap
        if lod <= 1:
            arch_pts = [
                (-0.37, 1.09),
                (0.37, 1.09),
                (0.37, 1.18),
                (0.24, 1.24),
                (0.0, 1.27),
                (-0.24, 1.24),
                (-0.37, 1.18),
            ]
            mat_a = Matrix.Rotation(math.pi / 2.0, 4, "X")
            acc.add_bmesh(
                "surface:spar",
                make_extruded_poly(arch_pts, -0.14, 0.14, bevel=0.008, bevel_segs=bev_segs, matrix=mat_a),
                "arch_beam",
                grain_axis="X",
            )
            roof_pts = [
                (-0.42, 1.19),
                (0.42, 1.19),
                (0.42, 1.23),
                (0.0, 1.36),
                (-0.42, 1.23),
            ]
            acc.add_bmesh(
                "surface:spar/dark",
                make_extruded_poly(roof_pts, -0.19, 0.19, bevel=0.008, bevel_segs=bev_segs, matrix=mat_a),
                "roof_cap",
                grain_axis="X",
            )
        else:
            acc.add_bmesh(
                "surface:spar/dark",
                make_beveled_box((0.80, 0.34, 0.20), center=(0.0, 0.0, 1.18), bevel=0.0, bevel_segs=0),
                "roof_cap",
                grain_axis="X",
            )

        # Finial acorn atop roof ridge
        if lod <= 1:
            fin_prof = [(1.34, 0.044), (1.36, 0.052), (1.39, 0.028), (1.42, 0.036), (1.46, 0.026), (1.49, 0.008)]
            acc.add_bmesh(
                "surface:copper/bronze",
                make_lathe(fin_prof, segments=lathe_segs if lod == 0 else 8, center=(0.0, 0.0, 0.0)),
                "roof_finial",
                preserve_uv0=True,
            )

        # 4. Iron axle, bearing straps & dark-oak swinging yoke
        acc.add_bmesh(
            "surface:iron",
            make_cylinder_between((-0.34, 0.0, 0.96), (0.34, 0.0, 0.96), 0.020, 0.020, segments=tube_segs, bevel_end=lod == 0),
            "bell_axle",
            grain_axis="X",
        )
        if lod <= 1:
            for side, sx in (("l", -0.275), ("r", 0.275)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.068, 0.135, 0.060), center=(sx, 0.0, 0.96), bevel=0.005, bevel_segs=1),
                    f"bearing_{side}",
                )
        acc.add_bmesh(
            "surface:spar/dark",
            make_beveled_box((0.36, 0.11, 0.09), center=(0.0, 0.0, 0.975), bevel=0.010, bevel_segs=bev_segs),
            "yoke_stock",
            grain_axis="X",
        )
        if lod <= 1:
            for sx in (-0.11, 0.11):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.024, 0.126, 0.112), center=(sx, 0.0, 0.975), bevel=0.004, bevel_segs=1),
                    f"yoke_strap_{sx:.2f}",
                )

        # 5. Cast bronze hollowed bell (mouth at z = 0.56 m, crown meets yoke at z = 0.89 m)
        bell_z = 0.56
        prof_bell = _bell_hollow_profile(1.0, detail=2 - lod)
        acc.add_bmesh(
            "surface:copper/bronze",
            make_hollow_ring(prof_bell, segments=lathe_segs, center=(0.0, 0.0, bell_z)),
            "bronze_bell",
            grain_axis="Z",
            preserve_uv0=True,
            wear_edge=0.92,
        )
        # Crown argent loop attaching bell to yoke
        if lod <= 1:
            loop_pts = [
                (-0.042, 0.0, bell_z + 0.305),
                (-0.036, 0.0, bell_z + 0.365),
                (0.0, 0.0, bell_z + 0.382),
                (0.036, 0.0, bell_z + 0.365),
                (0.042, 0.0, bell_z + 0.305),
            ]
            acc.add_bmesh(
                "surface:copper/bronze",
                make_tube(loop_pts, 0.014, radial_segs=8 if lod == 0 else 5),
                "bell_crown_loop",
                preserve_uv0=True,
            )

        # 6. Forged iron clapper shaft + ball
        acc.add_bmesh(
            "surface:iron",
            make_cylinder_between((0.0, 0.0, bell_z + 0.01), (0.0, 0.0, bell_z + 0.28), 0.012, 0.010, segments=tube_segs, bevel_end=False),
            "clapper_rod",
        )
        acc.add_bmesh(
            "surface:iron",
            make_sphere(0.034, (0.0, 0.0, bell_z + 0.006), segments=12 if lod == 0 else 6, rings=8 if lod == 0 else 4),
            "clapper_ball",
        )

        # 7. Knotted laid hemp bell lanyard hanging down from clapper eye
        lanyard_pts = [
            (0.0, 0.0, bell_z - 0.02),
            (0.004, -0.006, bell_z - 0.11),
            (0.010, -0.010, bell_z - 0.21),
            (0.006, -0.006, bell_z - 0.32),
        ]
        acc.add_bmesh(
            "surface:rope",
            make_tube(
                lanyard_pts,
                0.012 if lod == 0 else 0.014,
                radial_segs=rope_segs,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.14,
                twist_pitch=0.045,
            ),
            "bell_lanyard",
            preserve_uv0=True,
        )
        # Stopper knot grip near bottom of lanyard
        if lod <= 1:
            acc.add_bmesh(
                "surface:rope",
                make_lathe(
                    [(0.0, 0.014), (0.016, 0.028), (0.042, 0.030), (0.060, 0.014)],
                    segments=12 if lod == 0 else 6,
                    center=(0.006, -0.006, bell_z - 0.31),
                    bevel_caps=True,
                ),
                "lanyard_knot",
                preserve_uv0=True,
            )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.055), (0.78, 0.46, 0.11)),
        box_solid_gltf((-0.275, 0.0, 0.60), (0.12, 0.14, 0.98)),
        box_solid_gltf((0.275, 0.0, 0.60), (0.12, 0.14, 0.98)),
        box_solid_gltf((0.0, 0.0, 1.22), (0.84, 0.38, 0.28)),
        cyl_hull_gltf((0.0, 0.0, 0.72), 0.195, 0.34, segments=8),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))


def _build_single_helm_wheel(
    acc: PartAccumulator,
    y_pos: float,
    tag_prefix: str,
    lod: int,
) -> None:
    """One 8-spoked wooden ship's wheel (1.04 m rim OD, 1.40 m handle tip-to-tip) centered at (0, y_pos, 0.92)."""
    axle_z = 0.92
    rim_r_in = 0.455
    rim_r_out = 0.525
    rim_half_y = 0.030
    rim_segs = 20 if lod == 0 else (12 if lod == 1 else 6)
    spoke_segs = 6 if lod == 0 else 4

    # Outer double-beveled felloe rim
    if lod == 0:
        rim_prof = [
            (-rim_half_y, rim_r_in + 0.008),
            (-rim_half_y, rim_r_out - 0.008),
            (-rim_half_y + 0.008, rim_r_out),
            (rim_half_y - 0.008, rim_r_out),
            (rim_half_y, rim_r_out - 0.008),
            (rim_half_y, rim_r_in + 0.008),
            (rim_half_y - 0.008, rim_r_in),
            (-rim_half_y + 0.008, rim_r_in),
        ]
    elif lod == 1:
        rim_prof = [
            (-rim_half_y, rim_r_in),
            (-rim_half_y, rim_r_out),
            (rim_half_y, rim_r_out),
            (rim_half_y, rim_r_in),
        ]
    else:
        rim_prof = [
            (-rim_half_y, rim_r_in),
            (0.0, rim_r_out),
            (rim_half_y, rim_r_in),
        ]
    acc.add_bmesh(
        "surface:spar",
        make_hollow_ring(rim_prof, segments=rim_segs, center=(0.0, y_pos, axle_z), axis="Y"),
        f"{tag_prefix}_rim",
        preserve_uv0=True,
    )

    # Inner reinforcing brass/copper ring on front face
    if lod == 0:
        b_half = 0.006
        brass_prof = [
            (-rim_half_y - b_half, rim_r_in + 0.015),
            (-rim_half_y - b_half, rim_r_out - 0.015),
            (-rim_half_y + 0.002, rim_r_out - 0.015),
            (-rim_half_y + 0.002, rim_r_in + 0.015),
        ]
        acc.add_bmesh(
            "surface:copper/brass",
            make_hollow_ring(brass_prof, segments=rim_segs, center=(0.0, y_pos, axle_z), axis="Y"),
            f"{tag_prefix}_brass_rim_f",
            preserve_uv0=True,
        )

    # Hub nave & iron nave band
    hub_prof = [(-0.075, 0.088), (-0.065, 0.108), (0.065, 0.108), (0.075, 0.088)] if lod == 0 else [(-0.065, 0.102), (0.065, 0.102)]
    acc.add_bmesh(
        "surface:spar/dark",
        make_lathe(hub_prof, segments=12 if lod == 0 else (8 if lod == 1 else 6), center=(0.0, y_pos, axle_z), axis="Y"),
        f"{tag_prefix}_hub",
        preserve_uv0=True,
    )
    if lod == 0:
        acc.add_bmesh(
            "surface:iron",
            make_hollow_ring(
                [(-0.076, 0.032), (-0.076, 0.068), (-0.056, 0.068), (-0.056, 0.032)],
                segments=12,
                center=(0.0, y_pos, axle_z),
                axis="Y",
            ),
            f"{tag_prefix}_hub_band",
            preserve_uv0=True,
        )

    # 8 turned spokes and outward handles (top spoke is the king spoke with brass cap!)
    if lod <= 1:
        for i in range(8):
            ang = i * (math.pi / 4.0)
            dx = math.sin(ang)
            dz = math.cos(ang)
            if lod == 0:
                spoke_prof = [
                    (0.092, 0.024),
                    (0.145, 0.028),
                    (0.200, 0.019),
                    (0.320, 0.026),
                    (0.415, 0.019),
                    (0.460, 0.025),
                    (0.525, 0.025),
                    (0.560, 0.018),
                    (0.630, 0.024),
                    (0.690, 0.020),
                    (0.710, 0.010),
                ]
                bm_s = make_lathe(spoke_prof, segments=spoke_segs)
                rot_m = Matrix.Rotation(ang, 4, "Y")
                transform_bm(bm_s, translate=(0.0, y_pos, axle_z), matrix=rot_m)
                acc.add_bmesh("surface:spar/dark", bm_s, f"{tag_prefix}_spoke_{i}", preserve_uv0=True)
                if i == 0:
                    bm_k = make_lathe([(0.640, 0.025), (0.695, 0.022), (0.716, 0.010)], segments=spoke_segs)
                    transform_bm(bm_k, translate=(0.0, y_pos, axle_z), matrix=rot_m)
                    acc.add_bmesh("surface:copper/brass", bm_k, f"{tag_prefix}_king_cap", preserve_uv0=True)
            else:
                p0 = (dx * 0.092, y_pos, axle_z + dz * 0.092)
                p1 = (dx * 0.705, y_pos, axle_z + dz * 0.705)
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_cylinder_between(p0, p1, 0.022, 0.020, segments=4, bevel_end=False),
                    f"{tag_prefix}_spoke_{i}",
                    preserve_uv0=True,
                )
                if i == 0:
                    acc.add_bmesh(
                        "surface:copper/brass",
                        make_beveled_box((0.044, 0.044, 0.085), center=(0.0, y_pos, axle_z + 0.67), bevel=0.0, bevel_segs=0),
                        f"{tag_prefix}_king_cap",
                    )
    else:
        # Two continuous crossed spoke bars per wheel on LOD2 (only 24 tris/wheel)
        for ang in (0.0, math.pi * 0.5):
            bm_bar = make_beveled_box((0.044, 0.040, 1.38), center=(0.0, y_pos, axle_z), bevel=0.0, bevel_segs=0, rot_euler=(0.0, ang, 0.0))
            acc.add_bmesh("surface:spar/dark", bm_bar, f"{tag_prefix}_cross_{ang:.2f}")


def build_wheel(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Double-rimmed 8-spoked wooden helm wheel with turned handles, drum barrel, and timber stanchions."""
    name = "wheel"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        axle_z = 0.92

        # 1. Oak bed/sole frame on deck (z = 0)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.52, 0.90, 0.075), center=(0.0, 0.0, 0.0375), bevel=0.010, bevel_segs=bev_segs),
            "bed_plate",
            grain_axis="Y",
        )
        if lod == 0:
            for by in (-0.36, 0.36):
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_beveled_box((0.56, 0.14, 0.045), center=(0.0, by, 0.097), bevel=0.006, bevel_segs=bev_segs),
                    f"cross_sill_{by:.2f}",
                    grain_axis="X",
                )
            for bx in (-0.21, 0.21):
                for by in (-0.36, 0.36):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.028, 0.028, 0.016), center=(bx, by, 0.125), bevel=0.0, bevel_segs=0),
                        f"bed_bolt_{bx:.2f}_{by:.2f}",
                    )

        # 2. Fore & aft curved timber stanchions supporting the axle (at y = +/-0.36)
        for side, sy in (("f", -0.36), ("a", 0.36)):
            if lod <= 1:
                st_pts = [
                    (-0.18, 0.115),
                    (0.18, 0.115),
                    (0.15, 0.24),
                    (0.095, 0.48),
                    (0.115, 0.72),
                    (0.095, 0.88),
                    (0.085, 0.97),
                    (-0.085, 0.97),
                    (-0.095, 0.88),
                    (-0.115, 0.72),
                    (-0.095, 0.48),
                    (-0.15, 0.24),
                ]
                mat_s = Matrix.Translation((0.0, sy, 0.0)) @ Matrix.Rotation(math.pi / 2.0, 4, "X")
                acc.add_bmesh(
                    "surface:spar",
                    make_extruded_poly(st_pts, -0.055, 0.055, bevel=0.010, bevel_segs=bev_segs, matrix=mat_s),
                    f"stanchion_{side}",
                    grain_axis="Z",
                )
                acc.add_bmesh(
                    "surface:copper/brass",
                    make_beveled_box((0.18, 0.125, 0.055), center=(0.0, sy, 0.96), bevel=0.008, bevel_segs=bev_segs),
                    f"bearing_cap_{side}",
                )
            else:
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.20, 0.11, 0.88), center=(0.0, sy, 0.52), bevel=0.0, bevel_segs=0),
                    f"stanchion_{side}",
                    grain_axis="Z",
                )

        # 3. Central turned oak tiller-rope drum barrel + iron axle spindle
        drum_prof = [
            (-0.24, 0.135),
            (-0.20, 0.148),
            (-0.10, 0.128),
            (0.00, 0.124),
            (0.10, 0.128),
            (0.20, 0.148),
            (0.24, 0.135),
        ] if lod == 0 else [(-0.24, 0.138), (0.0, 0.124), (0.24, 0.138)]
        acc.add_bmesh(
            "surface:spar/dark",
            make_lathe(drum_prof, segments=12 if lod == 0 else (8 if lod == 1 else 6), center=(0.0, 0.0, axle_z), axis="Y"),
            "drum_barrel",
            preserve_uv0=True,
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_cylinder_between((0.0, -0.45, axle_z), (0.0, 0.45, axle_z), 0.028, 0.028, segments=10 if lod == 0 else 5, bevel_end=False),
                "axle_spindle",
                grain_axis="Y",
            )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.056, 0.88, 0.056), center=(0.0, 0.0, axle_z), bevel=0.0, bevel_segs=0),
                "axle_spindle",
                grain_axis="Y",
            )

        # Coiled hemp tiller rope wrapped around drum barrel
        if lod <= 1:
            rope_pts = []
            turns = 3 if lod == 0 else 2
            steps = turns * (8 if lod == 0 else 6)
            for k in range(steps + 1):
                t = k / steps
                ang = 2.0 * math.pi * turns * t
                ry = -0.14 + 0.28 * t
                rr = 0.140 + 0.004 * (abs(t - 0.5) * 2.0)
                rope_pts.append((math.cos(ang) * rr, ry, axle_z + math.sin(ang) * rr))
            acc.add_bmesh(
                "surface:rope",
                make_tube(rope_pts, 0.016 if lod == 0 else 0.020, radial_segs=4, twist_lobes=0),
                "tiller_rope",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:rope",
                make_lathe([(-0.14, 0.152), (0.14, 0.152)], segments=6, center=(0.0, 0.0, axle_z), axis="Y"),
                "tiller_rope_l2",
                preserve_uv0=True,
            )

        # 4. Twin 8-spoked helm wheels (double wheel, spaced y = -0.275 and +0.275)
        _build_single_helm_wheel(acc, -0.275, "wheel_f", lod)
        if lod <= 1:
            _build_single_helm_wheel(acc, 0.275, "wheel_a", lod)
        else:
            acc.add_bmesh(
                "surface:copper/brass",
                make_beveled_box((0.18, 0.12, 0.05), center=(0.0, 0.36, 0.96), bevel=0.0, bevel_segs=0),
                "bearing_cap_l2",
            )
            _build_single_helm_wheel(acc, 0.275, "wheel_a", lod)

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.06), (0.56, 0.90, 0.12)),
        box_solid_gltf((0.0, -0.36, 0.54), (0.28, 0.13, 0.86)),
        box_solid_gltf((0.0, 0.36, 0.54), (0.28, 0.13, 0.86)),
        cyl_hull_gltf((0.0, 0.0, 0.92), 0.16, 0.50, segments=8),
        box_solid_gltf((0.0, -0.275, 0.92), (1.36, 0.12, 1.36)),
        box_solid_gltf((0.0, 0.275, 0.92), (1.36, 0.12, 1.36)),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))


def build_binnacle(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Circa-1800 timber compass binnacle cabinet with twin glazed viewing hoods and brass lamp vents."""
    name = "binnacle"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        lathe_segs = 14 if lod == 0 else (8 if lod == 1 else 6)

        # 1. Stepped beveled oak plinth resting at z = 0
        acc.add_bmesh(
            "surface:spar/dark",
            make_beveled_box((0.92, 0.56, 0.08), center=(0.0, 0.0, 0.04), bevel=0.010, bevel_segs=bev_segs),
            "plinth",
            grain_axis="X",
        )
        # Main recessed timber cabinet body (z = 0.08 -> 0.86)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.80, 0.44, 0.78), center=(0.0, 0.0, 0.47), bevel=0.012, bevel_segs=bev_segs),
            "cabinet_body",
            grain_axis="Z",
        )
        # Raised paneled front/back locker framing on LOD0/1
        if lod <= 1:
            for side_y in (-0.224, 0.224):
                for px in (-0.19, 0.19):
                    acc.add_bmesh(
                        "surface:spar/dark",
                        make_beveled_box((0.30, 0.018, 0.58), center=(px, side_y, 0.47), bevel=0.006, bevel_segs=bev_segs),
                        f"door_panel_{side_y:.2f}_{px:.2f}",
                        grain_axis="Z",
                    )
        if lod == 0:
            for hx in (-0.34, 0.34):
                for hz in (0.30, 0.64):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.055, 0.022, 0.022), center=(hx, -0.232, hz), bevel=0.004, bevel_segs=1),
                        f"hinge_{hx:.2f}_{hz:.2f}",
                    )
            for lx in (-0.06, 0.06):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.022, 0.028, 0.058), center=(lx, -0.238, 0.47), bevel=0.004, bevel_segs=1),
                    f"latch_{lx:.2f}",
                )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.09, 0.026, 0.06), center=(0.0, -0.23, 0.47), bevel=0.0, bevel_segs=0),
                "latch_l12",
            )

        # Waist cornice shelf (z = 0.86 -> 0.93)
        acc.add_bmesh(
            "surface:spar/dark",
            make_beveled_box((0.88, 0.52, 0.07), center=(0.0, 0.0, 0.895), bevel=0.010, bevel_segs=bev_segs),
            "cornice",
            grain_axis="X",
        )

        # 2. Central lamp housing + twin side compass hoods (z = 0.93 -> 1.18)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((0.20, 0.42, 0.25), center=(0.0, 0.0, 1.055), bevel=0.008, bevel_segs=bev_segs),
            "lamp_house",
            grain_axis="Z",
        )
        for side, sx in (("l", -0.255), ("r", 0.255)):
            # Solid back wall and side cheeks forming a slanted viewing hood facing -Y (toward helmsman)
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.28, 0.14, 0.24), center=(sx, 0.13, 1.05), bevel=0.008, bevel_segs=bev_segs),
                f"hood_back_{side}",
                grain_axis="Z",
            )
            acc.add_bmesh(
                "surface:spar/dark",
                make_beveled_box((0.29, 0.24, 0.04), center=(sx, 0.01, 1.16), bevel=0.008, bevel_segs=bev_segs, rot_euler=(0.30, 0.0, 0.0)),
                f"hood_roof_{side}",
                grain_axis="X",
            )
            if lod <= 1:
                for cheek_dx in (-0.128, 0.128):
                    cheek_pts = [(-0.18, 0.93), (0.10, 0.93), (0.10, 1.18), (-0.08, 1.14)]
                    mat_c = Matrix.Translation((sx + cheek_dx, 0.0, 0.0)) @ Matrix.Rotation(math.pi / 2.0, 4, "Y") @ Matrix.Rotation(math.pi / 2.0, 4, "Z")
                    # Simpler clean beveled cheek aligned along Y-Z plane
                    acc.add_bmesh(
                        "surface:spar/dark",
                        make_beveled_box((0.032, 0.28, 0.21), center=(sx + cheek_dx, -0.02, 1.035), bevel=0.005, bevel_segs=1),
                        f"hood_cheek_{side}_{cheek_dx:.2f}",
                        grain_axis="Z",
                    )
                    del cheek_pts, mat_c
                # Front sill bar beneath glass pane
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_beveled_box((0.28, 0.045, 0.04), center=(sx, -0.17, 0.95), bevel=0.005, bevel_segs=1),
                    f"hood_sill_{side}",
                    grain_axis="X",
                )
                # Interior brass compass bowl + pale compass card behind glazing!
                acc.add_bmesh(
                    "surface:copper/brass",
                    make_lathe(
                        [(0.93, 0.072), (0.985, 0.095), (1.01, 0.096)],
                        segments=lathe_segs,
                        center=(sx, -0.03, 0.0),
                    ),
                    f"compass_bowl_{side}",
                    preserve_uv0=True,
                )
                acc.add_bmesh(
                    "surface:canvas",
                    make_lathe([(1.005, 0.082), (1.015, 0.082)], segments=lathe_segs, center=(sx, -0.03, 0.0)),
                    f"compass_card_{side}",
                    preserve_uv0=True,
                )

            # Solid 8 mm thick slanted glazing pane facing helmsman (-Y)
            acc.add_bmesh(
                "surface:iron/glass",
                make_beveled_box(
                    (0.225, 0.010, 0.20),
                    center=(sx, -0.135, 1.055),
                    bevel=0.002,
                    bevel_segs=1 if lod == 0 else 0,
                    rot_euler=(0.40, 0.0, 0.0),
                ),
                f"hood_glass_{side}",
                wear_flat=0.2,
                wear_edge=0.5,
            )

        if lod == 2:
            acc.add_bmesh(
                "surface:canvas",
                make_beveled_box((0.12, 0.12, 0.02), center=(-0.255, -0.02, 1.00), bevel=0.0, bevel_segs=0),
                "compass_card_l2",
            )

        # 3. Brass chimney flue & twin side lamp ventilator cowls (signature silhouette)
        if lod <= 1:
            flue_prof = [
                (1.175, 0.072),
                (1.195, 0.076),
                (1.205, 0.050),
                (1.260, 0.050),
                (1.275, 0.086),
                (1.292, 0.086),
                (1.320, 0.038),
                (1.335, 0.018),
            ]
        else:
            flue_prof = [(1.175, 0.068), (1.275, 0.082), (1.325, 0.024)]
        acc.add_bmesh(
            "surface:copper/brass",
            make_lathe(flue_prof, segments=lathe_segs, center=(0.0, 0.0, 0.0)),
            "lamp_chimney",
            preserve_uv0=True,
        )
        if lod <= 1:
            for side, sx in (("l", -0.255), ("r", 0.255)):
                vent_prof = [(1.16, 0.028), (1.20, 0.028), (1.215, 0.044), (1.235, 0.018)]
                acc.add_bmesh(
                    "surface:copper/brass",
                    make_lathe(vent_prof, segments=12 if lod == 0 else 6, center=(sx, 0.09, 0.0)),
                    f"lamp_vent_{side}",
                    preserve_uv0=True,
                )
            # Side forged-iron carry handles
            for side, sx in (("l", -0.41), ("r", 0.41)):
                pts = [(sx, -0.08, 0.72), (sx + math.copysign(0.045, sx), -0.07, 0.68), (sx + math.copysign(0.045, sx), 0.07, 0.68), (sx, 0.08, 0.72)]
                acc.add_bmesh(
                    "surface:iron",
                    make_tube(pts, 0.009, radial_segs=8 if lod == 0 else 4),
                    f"handle_{side}",
                )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.04), (0.92, 0.56, 0.08)),
        box_solid_gltf((0.0, 0.0, 0.50), (0.86, 0.50, 0.86)),
        box_solid_gltf((0.0, 0.0, 1.06), (0.82, 0.44, 0.28)),
        cyl_hull_gltf((0.0, 0.0, 1.26), 0.09, 0.16, segments=8),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))
