"""Circa-1800 harbor dockyard smithy & workshop props:
smithy_anvil, grindstone_trough.

Historical references:
- Richard Postman, Anvils in America (1998) — circa-1800 London-pattern forged wrought-iron anvil
- Joseph Moxon, Mechanick Exercises (1703) — smithing anvil & wet grindstone frame
- Denis Diderot, Encyclopedie (1765), Plates: Taillanderie / Coutellerie wet grindstone trough
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy  # noqa: F401
from mathutils import Matrix, Vector

from .common import (
    PartAccumulator,
    export_prop,
    make_beam,
    make_beveled_box,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
)


def build_smithy_anvil(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Circa-1800 London-pattern forged wrought-iron smithy anvil spiked to an iron-banded oak stump."""
    # Blender Z-up: X = horn (-X) to heel (+X), Z = 0..0.82 m, origin at bottom center of oak stump
    stump_h = 0.53
    stump_r = 0.235

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        s_segs = [16, 10, 8][lod]
        b_iron = [0.005, 0.003, 0.0][lod]
        bs_iron = [1, 1, 0][lod]

        # 1. Massive rough-sawn oak anvil stump (0.47 m dia x 0.53 m tall) (surface:spar)
        if lod == 0:
            st_prof = [
                (0.0, stump_r + 0.008),
                (0.012, stump_r + 0.012),
                (0.18, stump_r + 0.004),
                (0.38, stump_r),
                (stump_h - 0.012, stump_r),
                (stump_h, stump_r - 0.010),
            ]
        else:
            st_prof = [(0.0, stump_r + 0.008), (stump_h, stump_r - 0.004)]
        bm_stump = make_lathe(st_prof, segments=s_segs)
        acc.add_bmesh("surface:spar", bm_stump, "oak_stump", grain_axis="Z", preserve_uv0=True, wear_edge=0.86)

        # 2. Two heavy forged-iron clamping hoops around stump + hold-down dog spikes (surface:iron)
        hoop_zs = (0.12, 0.43) if lod < 2 else (0.43,)
        for hi, hz in enumerate(hoop_zs):
            bm_hp = make_hollow_ring(
                [
                    (hz - 0.018, stump_r - 0.002),
                    (hz - 0.016, stump_r + 0.010),
                    (hz + 0.016, stump_r + 0.010),
                    (hz + 0.018, stump_r - 0.002),
                ],
                segments=s_segs,
            )
            acc.add_bmesh("surface:iron", bm_hp, f"stump_hoop_{hi}", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

        # 3. London-pattern forged wrought-iron anvil seated on stump top (z = 0.53..0.82 m) (surface:iron)
        z0 = stump_h
        if lod < 2:
            # Sculpted London-pattern side profile in (x, z) extruded along Y:
            # arched feet, pinched waist, stepped cutting table, flat steel face & tapered rear heel (+X)
            anvil_pts = [
                (-0.185, z0),
                (-0.075, z0),
                (-0.055, z0 + 0.026),
                (0.055, z0 + 0.026),
                (0.075, z0),
                (0.185, z0),
                (0.175, z0 + 0.048),
                (0.115, z0 + 0.088),
                (0.110, z0 + 0.165),
                (0.180, z0 + 0.215),
                (0.325, z0 + 0.235),  # Underside of projecting heel (+X)
                (0.325, z0 + 0.285),  # Top rear corner of heel
                (-0.095, z0 + 0.285), # Front edge of steel face
                (-0.095, z0 + 0.258), # Stepped cutting table
                (-0.165, z0 + 0.258),
                (-0.155, z0 + 0.165),
                (-0.120, z0 + 0.092),
                (-0.175, z0 + 0.048),
            ]
            rot_xz = Matrix.Rotation(math.pi / 2.0, 4, "X")
            bm_body = make_extruded_poly(anvil_pts, -0.062, 0.062, bevel=b_iron, bevel_segs=bs_iron, transform=rot_xz)
            acc.add_bmesh("surface:iron", bm_body, "anvil_body", grain_axis="X", wear_edge=0.94)

            # Broad flanged anvil foot pads widening base footprint along Y
            for fi, sx in enumerate((-0.128, 0.128)):
                bm_ft = make_beveled_box(
                    (0.115, 0.195, 0.044),
                    center=(sx, 0.0, z0 + 0.022),
                    bevel=b_iron,
                    bevel_segs=bs_iron,
                )
                acc.add_bmesh("surface:iron", bm_ft, f"anvil_foot_{fi}", grain_axis="Y")

            # Tapered conical London-pattern bick / horn projecting to -X
            horn_prof = [
                (-0.355, 0.011),
                (-0.340, 0.018),
                (-0.260, 0.036),
                (-0.155, 0.056),
                (-0.120, 0.058),
            ]
            bm_horn = make_lathe(horn_prof, segments=14 if lod == 0 else 8, center=(0.0, 0.0, z0 + 0.218), axis="X")
            acc.add_bmesh("surface:iron", bm_horn, "anvil_horn", grain_axis="X", preserve_uv0=True, wear_edge=0.94)

            if lod == 0:
                # Forged iron hold-down dog staples spiking anvil feet to oak stump
                for di, (dx, dy) in enumerate(((-0.13, 0.105), (0.13, 0.105), (-0.13, -0.105), (0.13, -0.105))):
                    bm_dog = make_beveled_box((0.024, 0.036, 0.058), center=(dx, dy, z0 + 0.020), bevel=0.003, bevel_segs=1)
                    acc.add_bmesh("surface:iron", bm_dog, f"dog_spike_{di}", grain_axis="Z")

                # Blacksmith's cross-peen hammer head resting on stump beside anvil (+Y side)
                bm_hh = make_beveled_box(
                    (0.112, 0.038, 0.038),
                    center=(0.06, 0.165, z0 + 0.020),
                    bevel=0.004,
                    bevel_segs=1,
                    rot_euler=(0.0, 0.0, math.radians(24.0)),
                )
                acc.add_bmesh("surface:iron", bm_hh, "hammer_head", grain_axis="X", wear_edge=0.92)
        else:
            bm_ab = make_beveled_box((0.46, 0.14, 0.28), center=(0.05, 0.0, z0 + 0.14), bevel=0.0, bevel_segs=0)
            bm_ah = make_lathe([(-0.35, 0.014), (-0.14, 0.055)], segments=6, center=(0.0, 0.0, z0 + 0.22), axis="X")
            acc.add_bmesh("surface:iron", bm_ab, "anvil_lod2", grain_axis="X")
            acc.add_bmesh("surface:iron", bm_ah, "horn_lod2", grain_axis="X", preserve_uv0=True)

        # 4. Turned dark-oak blacksmith hammer handle resting on stump (surface:spar/dark)
        h_mat = Matrix.Translation((0.06, 0.165, z0 + 0.020)) @ Matrix.Rotation(math.radians(24.0), 4, "Z")
        bm_hdl = make_lathe(
            [(-0.02, 0.012), (0.04, 0.012), (0.16, 0.014), (0.28, 0.017), (0.31, 0.012)],
            segments=10 if lod == 0 else 6,
            axis="Y",
            transform=h_mat,
        )
        acc.add_bmesh("surface:spar/dark", bm_hdl, "hammer_handle", grain_axis="Y", preserve_uv0=True)

    solids = [
        solid_frustum_bl(0.0, stump_r + 0.01, stump_h, stump_r, sides=8),
        solid_box_bl((0.02, 0.0, stump_h + 0.145), (0.20, 0.10, 0.145)),
        solid_box_bl((-0.02, 0.0, stump_h + 0.24), (0.34, 0.07, 0.055)),
    ]

    return export_prop(
        "smithy_anvil",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_grindstone_trough(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Crank-handled sandstone sharpening wheel mounted in braced oak A-frame with wooden water trough."""
    # Blender Z-up: wheel lies in XZ plane (axis along Y, hand crank on +Y front face -> -Z glTF), origin at floor z = 0
    wheel_r = 0.285
    wheel_t = 0.108
    axle_z = 0.77
    beam_y = 0.145

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_wood = [0.005, 0.003, 0.0][lod]
        bs_wood = [1, 1, 0][lod]
        w_segs = [28, 16, 10][lod]

        # 1. Braced splayed oak A-frame stand: 4 splayed legs, upper bearing rails, stretchers, tool rest (surface:spar)
        if lod < 2:
            # Four splayed oak legs from floor footprint (x = +/-0.44, y = +/-0.28) up to upper rails (x = +/-0.34, y = +/-beam_y)
            for li, (sx, sy) in enumerate(((-1, -1), (1, -1), (-1, 1), (1, 1))):
                bm_leg = make_beam(
                    (sx * 0.44, sy * 0.28, 0.0),
                    (sx * 0.34, sy * beam_y, axle_z - 0.01),
                    width=0.064,
                    depth=0.064,
                    bevel=b_wood,
                    bevel_segs=bs_wood,
                )
                acc.add_bmesh("surface:spar", bm_leg, f"frame_leg_{li}", grain_axis="Z", board_idx=li, wear_edge=0.84)

            # Twin heavy upper horizontal bearing beams along X
            for ri, sy in enumerate((-beam_y, beam_y)):
                bm_rb = make_beveled_box(
                    (0.84, 0.068, 0.088),
                    center=(0.0, sy, axle_z - 0.045),
                    bevel=b_wood,
                    bevel_segs=bs_wood,
                )
                acc.add_bmesh("surface:spar", bm_rb, f"bearing_beam_{ri}", grain_axis="X", wear_edge=0.86)

            # End cross-stretchers (upper & lower)
            for ei, sx in enumerate((-1, 1)):
                bm_top_c = make_beveled_box((0.056, beam_y * 2.0 + 0.06, 0.068), center=(sx * 0.35, 0.0, axle_z - 0.045), bevel=b_wood, bevel_segs=bs_wood)
                bm_bot_c = make_beveled_box((0.048, 0.50, 0.062), center=(sx * 0.41, 0.0, 0.20), bevel=b_wood, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar", bm_top_c, f"end_cross_top_{ei}", grain_axis="Y")
                acc.add_bmesh("surface:spar", bm_bot_c, f"end_cross_bot_{ei}", grain_axis="Y")

            # Angled oak tool-rest shelf at -X end facing wheel rim
            bm_rest = make_beveled_box(
                (0.11, 0.24, 0.028),
                center=(-0.365, 0.0, axle_z + 0.045),
                bevel=b_wood,
                bevel_segs=bs_wood,
                rot_euler=(0.0, math.radians(-16.0), 0.0),
            )
            acc.add_bmesh("surface:spar", bm_rest, "tool_rest", grain_axis="Y", wear_edge=0.90)
        else:
            for ri, sy in enumerate((-beam_y, beam_y)):
                bm_s = make_beveled_box((0.84, 0.07, axle_z), center=(0.0, sy, axle_z * 0.5), bevel=0.0, bevel_segs=0)
                acc.add_bmesh("surface:spar", bm_s, f"frame_lod2_{ri}", grain_axis="Z")

        # 2. Planked wooden water trough suspended beneath the stone wheel (z = 0.40..0.64 m) (surface:deck)
        tw, td, th = 0.68, 0.22, 0.21
        t_z0 = 0.41
        if lod < 2:
            wt = 0.022
            bm_tb = make_beveled_box((tw, td, wt), center=(0.0, 0.0, t_z0 + wt * 0.5), bevel=b_wood * 0.7, bevel_segs=bs_wood)
            acc.add_bmesh("surface:deck", bm_tb, "trough_bottom", grain_axis="X")
            for si, sy in enumerate((-td * 0.5 + wt * 0.5, td * 0.5 - wt * 0.5)):
                bm_ts = make_beveled_box((tw, wt, th), center=(0.0, sy, t_z0 + th * 0.5), bevel=b_wood * 0.7, bevel_segs=bs_wood)
                acc.add_bmesh("surface:deck", bm_ts, f"trough_side_{si}", grain_axis="X", board_idx=si)
            for ei, sx in enumerate((-tw * 0.5 + wt * 0.5, tw * 0.5 - wt * 0.5)):
                bm_te = make_beveled_box((wt, td - 2 * wt, th), center=(sx, 0.0, t_z0 + th * 0.5), bevel=b_wood * 0.7, bevel_segs=bs_wood)
                acc.add_bmesh("surface:deck", bm_te, f"trough_end_{ei}", grain_axis="Y")
        else:
            bm_t = make_beveled_box((tw, td, th), center=(0.0, 0.0, t_z0 + th * 0.5), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:deck", bm_t, "trough_lod2", grain_axis="X")

        # 3. Dressed buff-ochre sandstone sharpening wheel (0.57 m dia x 0.108 m thick) (surface:deck/sandstone)
        ht = wheel_t * 0.5
        if lod == 0:
            wheel_prof = [
                (-ht, 0.045),
                (-ht, wheel_r - 0.008),
                (-ht + 0.007, wheel_r),
                (ht - 0.007, wheel_r),
                (ht, wheel_r - 0.008),
                (ht, 0.045),
            ]
        else:
            wheel_prof = [(-ht, wheel_r), (ht, wheel_r)]
        bm_wheel = make_lathe(wheel_prof, segments=w_segs, center=(0.0, 0.0, axle_z), axis="Y")
        acc.add_bmesh("surface:deck/sandstone", bm_wheel, "sandstone_wheel", grain_axis="X", preserve_uv0=True, wear_edge=0.86)

        # 4. Forged iron axle, clamping hub flanges, pillow blocks & S-bent hand crank (+Y front side) (surface:iron)
        r_segs = [7, 5, 4][lod]
        bm_axle = make_lathe(
            [(-beam_y - 0.06, 0.015), (beam_y + 0.08, 0.015)],
            segments=10 if lod == 0 else 6,
            center=(0.0, 0.0, axle_z),
            axis="Y",
        )
        acc.add_bmesh("surface:iron", bm_axle, "iron_axle", grain_axis="Y", preserve_uv0=True)

        if lod < 2:
            # Twin iron hub clamping plates sandwiching stone wheel
            for fi, sy in enumerate((-ht - 0.006, ht + 0.006)):
                bm_fl = make_lathe([(-0.008, 0.068), (0.008, 0.068)], segments=12 if lod == 0 else 6, center=(0.0, sy, axle_z), axis="Y")
                acc.add_bmesh("surface:iron", bm_fl, f"hub_flange_{fi}", grain_axis="Y", preserve_uv0=True)

            # Iron axle pillow bearing blocks atop bearing beams
            for bi, sy in enumerate((-beam_y, beam_y)):
                bm_pb = make_beveled_box(
                    (0.082, 0.056, 0.044),
                    center=(0.0, sy, axle_z + 0.008),
                    bevel=0.003 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_pb, f"pillow_block_{bi}", grain_axis="X", wear_edge=0.90)

        # Forged iron crank arm on front (+Y) end of axle
        cy0 = beam_y + 0.075
        crank_pts = [
            (0.0, cy0, axle_z),
            (0.08, cy0 + 0.015, axle_z + 0.085),
            (0.145, cy0 + 0.020, axle_z + 0.145),
            (0.145, cy0 + 0.135, axle_z + 0.145),
        ]
        bm_crank = make_tube(crank_pts, 0.011, radial_segs=r_segs)
        acc.add_bmesh("surface:iron", bm_crank, "hand_crank", grain_axis="Z", preserve_uv0=True, wear_edge=0.92)

        # 5. Turned dark-oak revolving grip handle on hand crank (surface:spar/dark)
        bm_grip = make_lathe(
            [(0.0, 0.014), (0.015, 0.020), (0.065, 0.022), (0.115, 0.019), (0.128, 0.014)],
            segments=10 if lod == 0 else 6,
            center=(0.145, cy0 + 0.032, axle_z + 0.145),
            axis="Y",
        )
        acc.add_bmesh("surface:spar/dark", bm_grip, "crank_grip", grain_axis="Y", preserve_uv0=True, wear_edge=0.88)

    solids = [
        solid_box_bl((0.0, 0.0, axle_z * 0.5), (0.44, 0.28, axle_z * 0.5)),
        solid_box_bl((0.0, 0.0, 0.52), (0.35, 0.12, 0.11)),
        solid_box_bl((0.0, 0.0, axle_z), (wheel_r, wheel_t * 0.65, wheel_r)),
    ]

    return export_prop(
        "grindstone_trough",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )
