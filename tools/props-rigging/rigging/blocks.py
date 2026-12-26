"""Rigging blocks and deadeyes: deadeye_lanyard and double_block."""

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
    transform_bm,
)


def _hole_centers(center_z: float, point_up: bool) -> list[tuple[float, float]]:
    """Return 3 (x, z) lanyard hole centers: point-up on lower deadeye, point-down on upper."""
    r_c = 0.056
    base_deg = 90.0 if point_up else 270.0
    return [
        (math.cos(math.radians(base_deg + 120.0 * k)) * r_c, center_z + math.sin(math.radians(base_deg + 120.0 * k)) * r_c)
        for k in range(3)
    ]


def _make_deadeye_body(center_z: float, point_up: bool, lod: int) -> bmesh.types.BMesh:
    """Oblate 10-inch (0.254 m dia x 0.122 m thick) deadeye scored around equator with 3 genuine through-holes."""
    r_out = 0.127
    r_score = 0.112
    half_y = 0.061
    r_c = 0.056
    r_hole = 0.017

    if lod == 2:
        prof = [(-half_y, r_out * 0.96), (half_y, r_out * 0.96)]
        return make_lathe(prof, segments=6, center=(0.0, 0.0, center_z), axis="Y")

    # Robust zero-twist construction: scored oblate solid + 3 protruding flared bushing rings
    # (cleanly shows the triangular hole orientation on both faces with real depth and zero sliver risk).
    return make_lathe(
        [
            (-half_y, 0.088),
            (-half_y + 0.012, 0.114),
            (-0.026, r_out),
            (0.0, r_score),
            (0.026, r_out),
            (half_y - 0.012, 0.114),
            (half_y, 0.088),
        ] if lod == 0 else [
            (-half_y, 0.090),
            (-0.028, r_out),
            (0.0, r_score),
            (0.028, r_out),
            (half_y, 0.090),
        ],
        segments=20 if lod == 0 else 10,
        center=(0.0, 0.0, center_z),
        axis="Y",
    )


def _add_deadeye_flared_collars(acc: PartAccumulator, center_z: float, point_up: bool, tag: str, lod: int) -> None:
    """Add 3 flared dark lanyard bushing rings on both front and back faces marking the triangular bores."""
    if lod >= 2:
        return
    segs = 10 if lod == 0 else 6
    half_y = 0.061
    for hi, (hx, hz) in enumerate(_hole_centers(center_z, point_up)):
        for side_s, y_face in (("f", -half_y), ("b", half_y)):
            s = -1.0 if side_s == "f" else 1.0
            prof = [
                (y_face - s * 0.002, 0.015),
                (y_face + s * 0.009, 0.015),
                (y_face + s * 0.009, 0.025),
                (y_face - s * 0.002, 0.027),
            ]
            acc.add_bmesh(
                "surface:rope/tarred",
                make_hollow_ring(prof, segments=segs, center=(hx, 0.0, hz), axis="Y"),
                f"{tag}_hole_{hi}_{side_s}",
                preserve_uv0=True,
            )


def build_deadeye_lanyard(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Pair of 10-inch 3-hole lignum-vitae deadeyes with forged iron chainplate strop & 3-part hemp lanyard."""
    name = "deadeye_lanyard"
    lods: dict[int, PartAccumulator] = {}

    lower_z = 0.275
    upper_z = 0.805  # ~0.53 m drift between centers (Steel 1794 / Lees 1979)

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        ring_segs = 16 if lod == 0 else (10 if lod == 1 else 6)
        rope_segs = 7 if lod == 0 else (5 if lod == 1 else 4)

        # 1. Lower & upper oblate lignum-vitae deadeyes (point-up lower, point-down upper)
        acc.add_bmesh("surface:spar/dark", _make_deadeye_body(lower_z, True, lod), "deadeye_lower", preserve_uv0=True)
        acc.add_bmesh("surface:spar/dark", _make_deadeye_body(upper_z, False, lod), "deadeye_upper", preserve_uv0=True)
        _add_deadeye_flared_collars(acc, lower_z, True, "lower", lod)
        _add_deadeye_flared_collars(acc, upper_z, False, "upper", lod)

        # 2. Forged iron strop binding lower deadeye (CCW from bottom-right -75° to bottom-left 255°)
        #    + chainplate eye descending from bottom-left to z=0.016 (outer bottom tangent at z=0.000) and back up right.
        strop_step = 22 if lod == 0 else (42 if lod == 1 else 82)
        strop_pts = [
            (math.cos(math.radians(a)) * 0.122, 0.0, lower_z + math.sin(math.radians(a)) * 0.122)
            for a in range(-75, 256, strop_step)
        ]
        eye_loop = (
            [
                (-0.036, 0.0, 0.072),
                (-0.028, 0.0, 0.028),
                (0.0, 0.0, 0.016),
                (0.028, 0.0, 0.028),
                (0.036, 0.0, 0.072),
            ]
            if lod <= 1
            else [(-0.028, 0.0, 0.042), (0.0, 0.0, 0.016), (0.028, 0.0, 0.042)]
        )
        acc.add_bmesh(
            "surface:iron",
            make_tube(strop_pts + eye_loop, 0.016, radial_segs=rope_segs, closed=True),
            "iron_strop_chainplate",
        )
        if lod <= 1:
            # Chainplate bolt & collar neck
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.088, 0.048, 0.030), center=(0.0, 0.0, 0.132), bevel=0.005, bevel_segs=1 if lod == 0 else 0),
                "chainplate_collar",
            )

        # 3. Tarred hemp shroud wrapping upper deadeye + vertical standing shroud tail + seizings
        shroud_step = 25 if lod == 0 else (50 if lod == 1 else 90)
        shroud_pts = [
            (math.cos(math.radians(a)) * 0.124, 0.0, upper_z + math.sin(math.radians(a)) * 0.124)
            for a in range(135, 406, shroud_step)
        ]
        acc.add_bmesh(
            "surface:rope/tarred",
            make_tube(shroud_pts, 0.020, radial_segs=rope_segs, closed=False),
            "upper_shroud_loop",
            preserve_uv0=True,
        )
        acc.add_bmesh(
            "surface:rope/tarred",
            make_cylinder_between(
                (0.0, 0.0, upper_z + 0.115),
                (0.0, 0.0, upper_z + 0.285),
                0.022,
                0.022,
                segments=rope_segs,
                bevel_end=(lod <= 1),
            ),
            "shroud_stem",
            preserve_uv0=True,
        )
        if lod <= 1:
            for sz in (upper_z + 0.145, upper_z + 0.225):
                acc.add_bmesh(
                    "surface:rope/tarred",
                    make_hollow_ring(
                        [(sz, 0.020), (sz, 0.031), (sz + 0.026, 0.031), (sz + 0.026, 0.020)],
                        segments=ring_segs if lod == 1 else 12,
                    ),
                    f"seizing_{sz:.2f}",
                    preserve_uv0=True,
                )

        # 4. Continuous 3-part hemp lanyard rove between opposing triangle holes
        low_holes = _hole_centers(lower_z, True)
        up_holes = _hole_centers(upper_z, False)
        # Order: up[1] -> low[0] -> up[0] -> low[1] -> up[2] -> low[2] (with slight Y weave for realism!)
        pairs = [
            (up_holes[1], low_holes[0], -0.028),
            (low_holes[0], up_holes[0], 0.028),
            (up_holes[0], low_holes[1], -0.028),
            (low_holes[1], up_holes[2], 0.028),
            (up_holes[2], low_holes[2], -0.028),
        ]
        if lod == 2:
            pairs = [pairs[0], pairs[4]]
        for pi, ((x0, z0), (x1, z1), y_off) in enumerate(pairs):
            pts = (
                [
                    (x0, y_off * 0.9, z0),
                    (x0 * 0.7 + x1 * 0.3, y_off, z0 * 0.7 + z1 * 0.3),
                    (x0 * 0.3 + x1 * 0.7, y_off, z0 * 0.3 + z1 * 0.7),
                    (x1, y_off * 0.9, z1),
                ]
                if lod <= 1
                else [(x0, y_off * 0.9, z0), (x1, y_off * 0.9, z1)]
            )
            acc.add_bmesh(
                "surface:rope",
                make_tube(pts, 0.0125, radial_segs=rope_segs, twist_lobes=3 if lod == 0 else 0, twist_amp=0.12, twist_pitch=0.05),
                f"lanyard_part_{pi}",
                preserve_uv0=True,
            )
        # Stopper knot tucked just above lower-left hole on LOD0/1
        if lod <= 1:
            sx, sz = low_holes[2]
            acc.add_bmesh(
                "surface:rope",
                make_sphere(0.020, (sx, -0.072, sz), segments=8 if lod == 0 else 5, rings=5 if lod == 0 else 4),
                "lanyard_stopper",
                preserve_uv0=True,
            )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.0, 0.07), (0.09, 0.05, 0.14)),
        cyl_hull_gltf((0.0, 0.0, lower_z), 0.135, 0.14, segments=8),
        box_solid_gltf((0.0, 0.0, 0.54), (0.17, 0.09, 0.42)),
        cyl_hull_gltf((0.0, 0.0, upper_z), 0.135, 0.14, segments=8),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.30, 0.10, 0.0))


def build_double_block(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Heavy stropped 10-inch double-sheave wooden rigging block with forged hook, brass sheaves & rope fall."""
    name = "double_block"
    lods: dict[int, PartAccumulator] = {}

    # Origin (0, 0, 0) inside the crown of the top hook; hangs downward along -Z (glTF -Y).
    shell_z = -0.255

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0
        seg_r = 16 if lod == 0 else (8 if lod == 1 else 6)
        rope_segs = 8 if lod == 0 else (5 if lod == 1 else 4)

        # 1. Oval elm shell cheeks (left outer, center partition, right outer)
        cheek_pts = []
        n_ov = 14 if lod == 0 else (10 if lod == 1 else 6)
        for i in range(n_ov):
            ang = 2.0 * math.pi * i / n_ov
            cheek_pts.append((math.cos(ang) * 0.096, shell_z + math.sin(ang) * 0.128))
        # Map 2D (y, z) + extrusion thickness X -> world (X, Y, Z) with determinant +1
        mat_c = Matrix((
            (0.0, 0.0, 1.0, 0.0),
            (1.0, 0.0, 0.0, 0.0),
            (0.0, 1.0, 0.0, 0.0),
            (0.0, 0.0, 0.0, 1.0),
        ))

        cheeks = [(-0.068, 0.024, "cheek_l"), (0.0, 0.022, "cheek_mid"), (0.068, 0.024, "cheek_r")]
        if lod == 2:
            cheeks = [(-0.056, 0.044, "cheek_l"), (0.056, 0.044, "cheek_r")]
        for cx, thick, tag in cheeks:
            bm_c = make_extruded_poly(cheek_pts, -thick * 0.5, thick * 0.5, bevel=0.005 if lod == 0 else 0.0, bevel_segs=bev_segs, matrix=mat_c)
            transform_bm(bm_c, translate=(cx, 0.0, 0.0))
            acc.add_bmesh("surface:spar", bm_c, tag, grain_axis="Z")

        # Solid end filler blocks joining cheeks top & bottom
        for end_tag, ez in (("crown_fill", shell_z + 0.106), ("becket_fill", shell_z - 0.106)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.145, 0.062, 0.036), center=(0.0, 0.0, ez), bevel=0.004 if lod == 0 else 0.0, bevel_segs=bev_segs),
                end_tag,
                grain_axis="X",
            )

        # 2. Twin grooved turned brass sheaves (x = +/-0.034)
        sheave_xs = (-0.034, 0.034) if lod <= 1 else (0.0,)
        for si, sx in enumerate(sheave_xs):
            prof = [
                (-0.015, 0.014),
                (-0.015, 0.086),
                (-0.008, 0.086),
                (0.0, 0.072),
                (0.008, 0.086),
                (0.015, 0.086),
                (0.015, 0.014),
            ] if lod == 0 else [
                (-0.015, 0.084),
                (0.015, 0.084),
            ]
            fn = make_hollow_ring if lod == 0 else make_lathe
            acc.add_bmesh(
                "surface:copper/brass",
                fn(prof, segments=seg_r, center=(sx, 0.0, shell_z), axis="X"),
                f"sheave_{si}",
                preserve_uv0=True,
            )

        # 3. Iron central cheek pin + end caps
        acc.add_bmesh(
            "surface:iron",
            make_cylinder_between((-0.090, 0.0, shell_z), (0.090, 0.0, shell_z), 0.014, 0.014, segments=8 if lod == 0 else 5),
            "cheek_pin",
            grain_axis="X",
        )

        # 4. Tarred hemp strop wrapping shell perimeter + iron thimble + throat seizing
        strop_pts = [
            (0.0, math.cos(math.radians(a)) * 0.106, shell_z + math.sin(math.radians(a)) * 0.140)
            for a in range(0, 360, 24 if lod == 0 else (40 if lod == 1 else 60))
        ]
        acc.add_bmesh(
            "surface:rope/tarred",
            make_tube(strop_pts, 0.015, radial_segs=rope_segs, closed=True),
            "tarred_strop",
            preserve_uv0=True,
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:rope/tarred",
                make_hollow_ring(
                    [(shell_z + 0.148, 0.018), (shell_z + 0.148, 0.032), (shell_z + 0.174, 0.032), (shell_z + 0.174, 0.018)],
                    segments=10 if lod == 0 else 6,
                ),
                "throat_seizing",
                preserve_uv0=True,
            )

        # 5. Forged iron hook (inner crown at z = 0.0!)
        hook_pts = [
            (0.0, 0.0, shell_z + 0.155),
            (0.0, 0.0, -0.055),
            (0.0, -0.022, -0.012),
            (0.0, 0.008, 0.014),
            (0.0, 0.045, 0.002),
            (0.0, 0.058, -0.040),
            (0.0, 0.042, -0.075),
        ] if lod == 0 else [
            (0.0, 0.0, shell_z + 0.155),
            (0.0, -0.010, -0.008),
            (0.0, 0.042, 0.002),
            (0.0, 0.052, -0.068),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_tube(hook_pts, lambda s: 0.013 * (1.0 - 0.25 * s), radial_segs=rope_segs),
            "iron_hook",
        )

        # 6. Short natural hemp rope fall exiting cleanly from starboard sheave
        fall_pts = [
            (0.034, -0.078, shell_z + 0.02),
            (0.036, -0.095, shell_z - 0.14),
            (0.044, -0.105, shell_z - 0.30),
            (0.038, -0.090, shell_z - 0.44),
        ]
        acc.add_bmesh(
            "surface:rope",
            make_tube(fall_pts, 0.012, radial_segs=rope_segs, twist_lobes=3 if lod == 0 else 0, twist_amp=0.12, twist_pitch=0.05),
            "rope_fall",
            preserve_uv0=True,
        )

        lods[lod] = acc

    solids = [
        box_solid_gltf((0.0, 0.01, -0.04), (0.06, 0.11, 0.12)),
        box_solid_gltf((0.0, 0.0, shell_z), (0.19, 0.23, 0.30)),
        cyl_hull_gltf((0.038, -0.095, shell_z - 0.22), 0.025, 0.44, segments=6),
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.28, 0.09, 0.0))
