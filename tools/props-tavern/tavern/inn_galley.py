"""Circa-1800 harbor inn & galley props:
hanging_inn_sign, galley_cauldron, wine_cask_stand, chart_case, iron_chandelier, jug_crate.

Historical references:
- Jacob Larwood & John Camden Hotten, The History of Signboards (1866)
- Brian Lavery, The Arming and Fitting of English Ships of War, 1600-1815 (1987)
- Willem Morzer Bruyns, Navigation Instruments at the National Maritime Museum Greenwich (1994)
- Royal Museums Greenwich (RMG) & Colonial Williamsburg 18th-century ironware & cooperage records
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy  # noqa: F401
from mathutils import Euler, Matrix, Vector

from .common import (
    PartAccumulator,
    export_prop,
    make_beam,
    make_beveled_box,
    make_chain_link,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_hull_bl,
)


def build_hanging_inn_sign(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Forged wrought-iron scroll wall bracket with chained beveled timber harbor-inn signboard.
    Origin (0, 0, 0) at center of wall backplate; bracket projects along +X, board hangs below."""
    arm_len = 0.92
    arm_z = 0.14
    board_w = 0.68
    board_h = 0.46
    board_t = 0.036
    board_cx = 0.50
    board_cz = -0.34

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_wood = [0.005, 0.003, 0.0][lod]
        bs_wood = [1, 1, 0][lod]
        r_segs = [6, 5, 4][lod]

        # 1. Forged iron wall backplate, jib arm, upper scroll brace, volute & chains (surface:iron)
        bm_plate = make_beveled_box(
            (0.022, 0.064, 0.64),
            center=(0.011, 0.0, -0.02),
            bevel=0.003 if lod == 0 else 0.0,
            bevel_segs=1 if lod == 0 else 0,
        )
        acc.add_bmesh("surface:iron", bm_plate, "wall_plate", grain_axis="Z", wear_edge=0.90)

        if lod == 0:
            for bi, bz in enumerate((-0.26, -0.10, 0.10, 0.24)):
                bm_bolt = make_beveled_box((0.014, 0.020, 0.020), center=(0.026, 0.0, bz), bevel=0.002, bevel_segs=1)
                acc.add_bmesh("surface:iron", bm_bolt, f"wall_bolt_{bi}", grain_axis="X")

        # Main horizontal forged jib bar + spear finial at +X tip
        bm_arm = make_beveled_box(
            (arm_len, 0.022, 0.026),
            center=(arm_len * 0.5 + 0.01, 0.0, arm_z),
            bevel=0.003 if lod == 0 else 0.0,
            bevel_segs=1 if lod == 0 else 0,
        )
        acc.add_bmesh("surface:iron", bm_arm, "jib_arm", grain_axis="X", wear_edge=0.92)

        if lod < 2:
            # Upper arched diagonal wrought-iron brace from top of backplate to jib tip
            arch_pts = [
                (0.02, 0.0, 0.28),
                (0.24, 0.0, 0.30),
                (0.52, 0.0, 0.26),
                (0.76, 0.0, 0.19),
                (arm_len - 0.02, 0.0, arm_z + 0.01),
            ]
            bm_arch = make_tube(arch_pts, 0.010, radial_segs=r_segs)
            acc.add_bmesh("surface:iron", bm_arch, "upper_brace", grain_axis="X", preserve_uv0=True)

            # Lower corner scroll strut + decorative S-volute curl under jib arm
            scroll_pts = [
                (0.02, 0.0, -0.22),
                (0.11, 0.0, -0.11),
                (0.18, 0.0, 0.04),
                (0.26, 0.0, 0.12),
                (0.35, 0.0, 0.14),
            ]
            bm_sc = make_tube(scroll_pts, 0.009, radial_segs=r_segs)
            acc.add_bmesh("surface:iron", bm_sc, "lower_scroll", grain_axis="Z", preserve_uv0=True)

            if lod == 0:
                # Decorative wrought-iron S-scroll filigree tucked inside upper triangle
                vol_pts = []
                for k in range(13):
                    t = k / 12.0
                    ang = -0.3 + t * 2.1 * math.pi
                    r = 0.068 * (1.0 - 0.52 * t)
                    vol_pts.append((0.26 + math.cos(ang) * r, 0.0, 0.225 + math.sin(ang) * r * 0.72))
                bm_vol = make_tube(vol_pts, 0.0065, radial_segs=5)
                acc.add_bmesh("surface:iron", bm_vol, "upper_volute", grain_axis="X", preserve_uv0=True)

                # Finial spear tip at +X end of jib arm
                bm_fin = make_lathe(
                    [(0.0, 0.011), (0.025, 0.018), (0.075, 0.004)],
                    segments=8,
                    center=(arm_len + 0.008, 0.0, arm_z),
                    axis="X",
                )
                acc.add_bmesh("surface:iron", bm_fin, "jib_finial", grain_axis="X", preserve_uv0=True)

        # Two hanging chains + board strap brackets at x = board_cx +/- 0.22
        for ci, sx in enumerate((-1, 1)):
            cx = board_cx + sx * 0.22
            z_top = arm_z - 0.015
            z_bot = board_cz + board_h * 0.5 + 0.008
            if lod == 0:
                n_links = 4
                step = (z_top - z_bot) / n_links
                for li in range(n_links):
                    lz = z_top - (li + 0.5) * step
                    bm_lk = make_chain_link(
                        (cx, 0.0, lz),
                        (0.0, 0.0, 1.0),
                        length=step * 1.28,
                        width=0.028,
                        wire_r=0.0055,
                        twist_rad=(math.pi * 0.5 if li % 2 else 0.0),
                        path_segs=10,
                        rad_segs=5,
                    )
                    acc.add_bmesh("surface:iron", bm_lk, f"chain_{ci}_{li}", grain_axis="Z", preserve_uv0=True)
            else:
                bm_rod = make_tube([(cx, 0.0, z_top), (cx, 0.0, z_bot)], 0.008, radial_segs=r_segs)
                acc.add_bmesh("surface:iron", bm_rod, f"chain_lod_{ci}", grain_axis="Z", preserve_uv0=True)

            # Iron U-strap clasping top rail of signboard
            if lod < 2:
                bm_st = make_beveled_box(
                    (0.036, board_t + 0.020, 0.088),
                    center=(cx, 0.0, board_cz + board_h * 0.5 - 0.028),
                    bevel=0.002 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_st, f"sign_strap_{ci}", grain_axis="Z")

        # 2. Framed beveled harbor-inn signboard: navy painted field + oak frame + raised gold emblem
        bm_field = make_beveled_box(
            (board_w - 0.06, board_t - 0.008, board_h - 0.06),
            center=(board_cx, 0.0, board_cz),
            bevel=b_wood * 0.6,
            bevel_segs=bs_wood,
        )
        acc.add_bmesh("surface:painted/inn", bm_field, "sign_field", grain_axis="X", wear_edge=0.84)

        # Beveled oak perimeter frame (4 rails/stiles on LOD0/1; top & bottom rail on LOD2) (surface:spar)
        rail_w = 0.048
        for ri, sz in enumerate((-1, 1)):
            bm_r = make_beveled_box(
                (board_w, board_t + 0.010, rail_w),
                center=(board_cx, 0.0, board_cz + sz * (board_h * 0.5 - rail_w * 0.5)),
                bevel=b_wood,
                bevel_segs=bs_wood,
            )
            acc.add_bmesh("surface:spar", bm_r, f"frame_rail_{ri}", grain_axis="X", wear_edge=0.88)
        if lod < 2:
            for si, sx in enumerate((-1, 1)):
                bm_s = make_beveled_box(
                    (rail_w, board_t + 0.010, board_h - rail_w * 2.0 + 0.004),
                    center=(board_cx + sx * (board_w * 0.5 - rail_w * 0.5), 0.0, board_cz),
                    bevel=b_wood,
                    bevel_segs=bs_wood,
                )
                acc.add_bmesh("surface:spar", bm_s, f"frame_stile_{si}", grain_axis="Z", wear_edge=0.88)

        # Raised aged-gold compass/diamond maritime medallion + border trim on BOTH sides (surface:painted/gold)
        med_pts = [
            (0.0, -0.11),
            (0.14, 0.0),
            (0.0, 0.11),
            (-0.14, 0.0),
        ]
        rot_xz = Matrix.Rotation(math.pi / 2.0, 4, "X")
        for side_i, sy in enumerate((-1, 1)):
            ty = sy * (board_t * 0.5 - 0.001)
            trans_m = Matrix.Translation((board_cx, ty, board_cz)) @ rot_xz
            bm_med = make_extruded_poly(
                med_pts,
                -0.006,
                0.006,
                bevel=0.002 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
                transform=trans_m,
            )
            acc.add_bmesh("surface:painted/gold", bm_med, f"emblem_{side_i}", grain_axis="X", wear_edge=0.90)
            if lod == 0:
                # Raised golden inner anchor/crossbar relief
                bm_bar1 = make_beveled_box((0.022, 0.010, 0.13), center=(board_cx, sy * (board_t * 0.5 + 0.004), board_cz), bevel=0.002, bevel_segs=1)
                bm_bar2 = make_beveled_box((0.11, 0.010, 0.022), center=(board_cx, sy * (board_t * 0.5 + 0.004), board_cz + 0.025), bevel=0.002, bevel_segs=1)
                acc.add_bmesh("surface:painted/gold", bm_bar1, f"emblem_stem_{side_i}", grain_axis="Z")
                acc.add_bmesh("surface:painted/gold", bm_bar2, f"emblem_cross_{side_i}", grain_axis="X")

    solids = [
        solid_box_bl((0.02, 0.0, -0.02), (0.025, 0.036, 0.32)),
        solid_box_bl((0.46, 0.0, 0.16), (0.46, 0.025, 0.16)),
        solid_box_bl((board_cx, 0.0, board_cz), (board_w * 0.5, 0.032, board_h * 0.5)),
    ]

    return export_prop(
        "hanging_inn_sign",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_galley_cauldron(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Cast-iron 3-legged cooking cauldron suspended by forged chain from bolted iron tripod over fire logs."""
    # Origin (0, 0, 0) at floor center under tripod
    apex_z = 1.32
    foot_r = 0.52
    pot_z0 = 0.28   # bottom of pot belly
    pot_z_rim = 0.58
    pot_r = 0.215

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        r_segs = [7, 5, 4][lod]
        pot_segs = [24, 14, 8][lod]

        # 1. Bolted forged-iron tripod legs (3 legs, 120 deg apart) + apex bolt ring (surface:iron)
        for k in range(3):
            ang = math.radians(30.0 + k * 120.0)
            p_foot = Vector((math.cos(ang) * foot_r, math.sin(ang) * foot_r, 0.015))
            # Slightly offset apex so the 3 legs cross around the central apex bolt without coincident verts
            p_top = Vector((math.cos(ang) * 0.028, math.sin(ang) * 0.028, apex_z + 0.03))
            bm_leg = make_tube([p_foot, p_top], 0.015, radial_segs=r_segs, cap_style="round" if lod < 2 else "flat")
            acc.add_bmesh("surface:iron", bm_leg, f"tripod_leg_{k}", grain_axis="Z", preserve_uv0=True, wear_edge=0.88)

            if lod == 0:
                # Forged flat foot pad at ground level
                bm_pad = make_lathe(
                    [(0.0, 0.030), (0.012, 0.030), (0.018, 0.018)],
                    segments=10,
                    center=(math.cos(ang) * foot_r, math.sin(ang) * foot_r, 0.0),
                    axis="Z",
                )
                acc.add_bmesh("surface:iron", bm_pad, f"tripod_foot_{k}", grain_axis="Z", preserve_uv0=True)

        # Apex collar ring & suspension hook
        bm_apex = make_hollow_ring(
            [(apex_z - 0.022, 0.030), (apex_z - 0.022, 0.052), (apex_z + 0.018, 0.052), (apex_z + 0.018, 0.030)],
            segments=12 if lod < 2 else 6,
        )
        acc.add_bmesh("surface:iron", bm_apex, "tripod_apex_ring", grain_axis="X", preserve_uv0=True)

        # 2. Forged suspension chain from apex down to cauldron bail handle (z = 1.28 -> 0.78 m)
        z_ch_top = apex_z - 0.03
        z_ch_bot = pot_z_rim + 0.21
        if lod == 0:
            n_links = 6
            step = (z_ch_top - z_ch_bot) / n_links
            for li in range(n_links):
                lz = z_ch_top - (li + 0.5) * step
                bm_lk = make_chain_link(
                    (0.0, 0.0, lz),
                    (0.0, 0.0, 1.0),
                    length=step * 1.28,
                    width=0.034,
                    wire_r=0.0065,
                    twist_rad=(math.pi * 0.5 if li % 2 else 0.0),
                    path_segs=10,
                    rad_segs=5,
                )
                acc.add_bmesh("surface:iron", bm_lk, f"susp_chain_{li}", grain_axis="Z", preserve_uv0=True)
        else:
            bm_rod = make_tube([(0.0, 0.0, z_ch_top), (0.0, 0.0, z_ch_bot)], 0.010, radial_segs=r_segs)
            acc.add_bmesh("surface:iron", bm_rod, "susp_chain_lod", grain_axis="Z", preserve_uv0=True)

        # 3. Thick-walled cast-iron belly cauldron with rolled rim, side ears, bail & 3 pot feet
        if lod == 0:
            # Hollow thick-walled cauldron body (real 16 mm cast-iron wall thickness)
            wall_prof = [
                (pot_z0 + 0.015, 0.045),
                (pot_z0, 0.115),
                (pot_z0 + 0.055, 0.195),
                (pot_z0 + 0.135, pot_r),
                (pot_z0 + 0.210, pot_r * 0.96),
                (pot_z_rim - 0.025, 0.188),
                (pot_z_rim - 0.006, 0.208),  # Rolled pouring lip
                (pot_z_rim + 0.008, 0.205),
                (pot_z_rim + 0.008, 0.186),
                (pot_z_rim - 0.022, 0.172),
                (pot_z0 + 0.135, pot_r - 0.018),
                (pot_z0 + 0.035, 0.110),
                (pot_z0 + 0.032, 0.045),
            ]
            bm_pot = make_hollow_ring(wall_prof, segments=pot_segs)
            acc.add_bmesh("surface:iron", bm_pot, "cauldron_wall", grain_axis="Z", preserve_uv0=True, wear_edge=0.86)
            bm_bot = make_lathe([(pot_z0 + 0.006, 0.080), (pot_z0 + 0.034, 0.080)], segments=12)
            acc.add_bmesh("surface:iron", bm_bot, "cauldron_base_plug", grain_axis="X", preserve_uv0=True)
        elif lod == 1:
            pot_prof = [
                (pot_z0, 0.115),
                (pot_z0 + 0.12, pot_r),
                (pot_z_rim - 0.02, 0.186),
                (pot_z_rim + 0.006, 0.206),
            ]
            bm_pot = make_lathe(pot_prof, segments=pot_segs)
            acc.add_bmesh("surface:iron", bm_pot, "cauldron_lod1", grain_axis="Z", preserve_uv0=True)
        else:
            bm_pot = make_lathe([(pot_z0, 0.12), (pot_z0 + 0.14, pot_r), (pot_z_rim, 0.19)], segments=pot_segs)
            acc.add_bmesh("surface:iron", bm_pot, "cauldron_lod2", grain_axis="Z", preserve_uv0=True)

        # Arched forged iron bail handle over cauldron rim
        bail_steps = [12, 8, 4][lod]
        bail_pts = []
        for k in range(bail_steps + 1):
            a = math.pi * k / bail_steps
            bail_pts.append((math.cos(a) * 0.205, 0.0, pot_z_rim + 0.005 + math.sin(a) * 0.21))
        bm_bail = make_tube(bail_pts, 0.009, radial_segs=r_segs)
        acc.add_bmesh("surface:iron", bm_bail, "cauldron_bail", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

        # Three stubby cast-iron pot feet underneath cauldron belly (LOD0/1)
        if lod < 2:
            for k in range(3):
                ang = math.radians(90.0 + k * 120.0)
                p0 = Vector((math.cos(ang) * 0.14, math.sin(ang) * 0.14, pot_z0 - 0.055))
                p1 = Vector((math.cos(ang) * 0.115, math.sin(ang) * 0.115, pot_z0 + 0.055))
                bm_pf = make_tube([p0, p1], lambda t: 0.014 + 0.006 * t, radial_segs=r_segs)
                acc.add_bmesh("surface:iron", bm_pf, f"pot_foot_{k}", grain_axis="Z", preserve_uv0=True)

        # 4. Hammered copper rim band & riveted ear lugs (surface:copper) for rich metallic contrast
        bm_band = make_hollow_ring(
            [
                (pot_z0 + 0.122, pot_r - 0.004),
                (pot_z0 + 0.122, pot_r + 0.008),
                (pot_z0 + 0.152, pot_r + 0.008),
                (pot_z0 + 0.152, pot_r - 0.004),
            ],
            segments=pot_segs,
        )
        acc.add_bmesh("surface:copper", bm_band, "copper_belly_band", grain_axis="X", preserve_uv0=True, wear_edge=0.90)
        if lod == 0:
            for ei, sx in enumerate((-1, 1)):
                bm_ear = make_beveled_box(
                    (0.032, 0.042, 0.044),
                    center=(sx * 0.205, 0.0, pot_z_rim - 0.008),
                    bevel=0.004,
                    bevel_segs=1,
                )
                acc.add_bmesh("surface:copper", bm_ear, f"lug_ear_{ei}", grain_axis="Z")

        # 5. Split charred oak firewood billets laid in hearth star underneath cauldron (surface:spar/dark)
        n_logs = 3 if lod < 2 else 1
        for li in range(n_logs):
            ang = math.radians(15.0 + li * 62.0)
            p0 = (math.cos(ang) * -0.24, math.sin(ang) * -0.24, 0.036 + li * 0.012)
            p1 = (math.cos(ang) * 0.24, math.sin(ang) * 0.24, 0.036 + (2 - li) * 0.012)
            bm_log = make_tube([p0, p1], 0.034, radial_segs=8 if lod == 0 else 5)
            acc.add_bmesh("surface:spar/dark", bm_log, f"fire_log_{li}", grain_axis="X", preserve_uv0=True)

    solids = [
        solid_frustum_bl(pot_z0 - 0.05, pot_r, pot_z_rim + 0.04, pot_r, sides=8),
        solid_frustum_bl(0.0, 0.26, 0.10, 0.24, sides=8),
    ]
    for k in range(3):
        ang = math.radians(30.0 + k * 120.0)
        cx0, cy0 = math.cos(ang) * foot_r, math.sin(ang) * foot_r
        cx1, cy1 = math.cos(ang) * 0.03, math.sin(ang) * 0.03
        r = 0.028
        pts = []
        for cx, cy, z in ((cx0, cy0, 0.0), (cx1, cy1, apex_z)):
            for q in range(4):
                a = q * math.pi * 0.5
                pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r, z))
        solids.append(solid_hull_bl(pts))

    return export_prop(
        "galley_cauldron",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_wine_cask_stand(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Horizontal hooped quarter-cask on chocked oak stillage with turned wood spigot & catch tub."""
    # Blender Z-up: cask axis along Y, tap spigot & catch tub at front (+Y -> -Z in glTF), origin at floor z = 0
    cask_len = 0.68
    r_head = 0.212
    r_bilge = 0.252
    cask_z = 0.56
    cask_y = -0.06

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_wood = [0.005, 0.003, 0.0][lod]
        bs_wood = [1, 1, 0][lod]
        c_segs = [22, 14, 8][lod]

        # 1. Heavy chocked oak stillage cradle (4 legs, 2 stretchers, 2 curved saddle bearers) (surface:spar)
        st_x = 0.25
        st_y0, st_y1 = cask_y - 0.21, cask_y + 0.21
        if lod < 2:
            # Scalloped curved saddle bearers in (x, z) extruded along Y
            saddle_pts = [(-0.31, 0.24), (0.31, 0.24), (0.31, 0.43)]
            # Concave circular cradle arc matching r ~ 0.252 centered at (0, cask_z)
            n_arc = 8 if lod == 0 else 5
            for k in range(n_arc + 1):
                ang = math.radians(-38.0 - 104.0 * (k / n_arc))
                saddle_pts.append((math.cos(ang) * 0.252, cask_z + math.sin(ang) * 0.252))
            saddle_pts.append((-0.31, 0.43))
            rot_xz = Matrix.Rotation(math.pi / 2.0, 4, "X")
            for si, sy in enumerate((st_y0, st_y1)):
                trans = Matrix.Translation((0.0, sy, 0.0)) @ rot_xz
                bm_sad = make_extruded_poly(saddle_pts, -0.036, 0.036, bevel=b_wood, bevel_segs=bs_wood, transform=trans)
                acc.add_bmesh("surface:spar", bm_sad, f"saddle_{si}", grain_axis="X", wear_edge=0.86)

            for li, (sx, sy) in enumerate(((-st_x, st_y0), (st_x, st_y0), (-st_x, st_y1), (st_x, st_y1))):
                bm_leg = make_beveled_box((0.072, 0.072, 0.30), center=(sx, sy, 0.15), bevel=b_wood, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar", bm_leg, f"stillage_leg_{li}", grain_axis="Z")

            for ri, sx in enumerate((-st_x, st_x)):
                bm_rail = make_beveled_box((0.048, 0.46, 0.064), center=(sx, cask_y, 0.14), bevel=b_wood, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar", bm_rail, f"stillage_rail_{ri}", grain_axis="Y")
        else:
            bm_st = make_beveled_box((0.60, 0.48, 0.34), center=(0.0, cask_y, 0.17), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar", bm_st, "stillage_lod2", grain_axis="X")

        # 2. Horizontal coopered quarter-cask (surface:deck) with beveled chimes & recessed heads
        hl = cask_len * 0.5
        if lod == 0:
            cask_prof = [
                (-hl + 0.028, r_head - 0.022),
                (-hl, r_head - 0.018),
                (-hl, r_head),
                (-hl * 0.60, r_head + (r_bilge - r_head) * 0.65),
                (-hl * 0.22, r_bilge - 0.003),
                (0.0, r_bilge),
                (hl * 0.22, r_bilge - 0.003),
                (hl * 0.60, r_head + (r_bilge - r_head) * 0.65),
                (hl, r_head),
                (hl, r_head - 0.018),
                (hl - 0.028, r_head - 0.022),
            ]
        elif lod == 1:
            cask_prof = [(-hl, r_head), (-hl * 0.45, r_bilge * 0.96), (0.0, r_bilge), (hl * 0.45, r_bilge * 0.96), (hl, r_head)]
        else:
            cask_prof = [(-hl, r_head), (0.0, r_bilge), (hl, r_head)]

        bm_cask = make_lathe(cask_prof, segments=c_segs, center=(0.0, cask_y, cask_z), axis="Y")
        acc.add_bmesh("surface:deck", bm_cask, "quarter_cask", grain_axis="Y", preserve_uv0=True, wear_edge=0.84)

        # 3. Four beveled forged-iron cask hoops (surface:iron)
        hoop_ys = (-0.295, -0.155, 0.155, 0.295) if lod < 2 else (-0.25, 0.25)
        for hi, hy in enumerate(hoop_ys):
            frac = abs(hy) / hl
            r_at = r_bilge - (r_bilge - r_head) * (frac ** 1.7)
            ht = 0.006
            hw = 0.026
            prof_h = [
                (hy - hw * 0.5, r_at - 0.002),
                (hy - hw * 0.5 + 0.002, r_at + ht),
                (hy + hw * 0.5 - 0.002, r_at + ht),
                (hy + hw * 0.5, r_at - 0.002),
            ]
            bm_hp = make_hollow_ring(prof_h, segments=c_segs, center=(0.0, cask_y, cask_z), axis="Y")
            acc.add_bmesh("surface:iron", bm_hp, f"cask_hoop_{hi}", grain_axis="X", preserve_uv0=True, wear_edge=0.88)

        # 4. Turned dark-oak tap spigot with vertical T-key + top cask bung (surface:spar/dark)
        spig_z = cask_z - 0.115
        spig_y0 = cask_y + hl - 0.04
        bm_spig = make_lathe(
            [(0.0, 0.016), (0.04, 0.022), (0.11, 0.019), (0.145, 0.024), (0.165, 0.016), (0.185, 0.012)],
            segments=12 if lod == 0 else 6,
            center=(0.0, spig_y0, spig_z),
            axis="Y",
        )
        acc.add_bmesh("surface:spar/dark", bm_spig, "spigot_body", grain_axis="Y", preserve_uv0=True, wear_edge=0.90)

        if lod < 2:
            # Downward spout nozzle & vertical T-handle valve key
            bm_noz = make_lathe(
                [(-0.042, 0.009), (0.0, 0.013)],
                segments=10 if lod == 0 else 6,
                center=(0.0, spig_y0 + 0.155, spig_z),
                axis="Z",
            )
            acc.add_bmesh("surface:spar/dark", bm_noz, "spigot_nozzle", grain_axis="Z", preserve_uv0=True)
            bm_key = make_beveled_box(
                (0.068, 0.016, 0.020),
                center=(0.0, spig_y0 + 0.115, spig_z + 0.056),
                bevel=0.003 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            bm_stem = make_lathe([(0.012, 0.011), (0.052, 0.010)], segments=8, center=(0.0, spig_y0 + 0.115, spig_z), axis="Z")
            acc.add_bmesh("surface:spar/dark", bm_key, "spigot_tkey", grain_axis="X")
            acc.add_bmesh("surface:spar/dark", bm_stem, "spigot_stem", grain_axis="Z", preserve_uv0=True)

            if lod == 0:
                bm_bung = make_lathe(
                    [(0.0, 0.024), (0.024, 0.028), (0.028, 0.022)],
                    segments=10,
                    center=(0.0, cask_y, cask_z + r_bilge - 0.006),
                    axis="Z",
                )
                acc.add_bmesh("surface:spar/dark", bm_bung, "top_bung", grain_axis="Z", preserve_uv0=True)

        # 5. Small coopered oak catch tub directly beneath the spigot nozzle (surface:deck + iron hoop)
        tub_y = spig_y0 + 0.155
        tub_segs = [16, 10, 6][lod]
        if lod == 0:
            tub_prof = [
                (0.0, 0.095),
                (0.0, 0.108),
                (0.175, 0.128),
                (0.175, 0.114),
                (0.025, 0.096),
            ]
            bm_tub = make_hollow_ring(tub_prof, segments=tub_segs, center=(0.0, tub_y, 0.0))
            bm_tbot = make_lathe([(0.006, 0.102), (0.028, 0.102)], segments=12, center=(0.0, tub_y, 0.0))
            acc.add_bmesh("surface:deck", bm_tub, "catch_tub_wall", grain_axis="Z", preserve_uv0=True)
            acc.add_bmesh("surface:deck", bm_tbot, "catch_tub_bot", grain_axis="X", preserve_uv0=True)
            bm_th = make_hollow_ring(
                [(0.125, 0.120), (0.125, 0.127), (0.145, 0.129), (0.145, 0.122)],
                segments=tub_segs,
                center=(0.0, tub_y, 0.0),
            )
            acc.add_bmesh("surface:iron", bm_th, "catch_tub_hoop", grain_axis="X", preserve_uv0=True)
        elif lod == 1:
            bm_tub = make_lathe([(0.0, 0.108), (0.175, 0.128)], segments=tub_segs, center=(0.0, tub_y, 0.0))
            acc.add_bmesh("surface:deck", bm_tub, "catch_tub_lod1", grain_axis="Z", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, cask_y, 0.19), (0.31, 0.25, 0.19)),
        solid_box_bl((0.0, cask_y, cask_z), (r_bilge, cask_len * 0.5, r_bilge)),
        solid_frustum_bl(0.0, 0.11, 0.18, 0.13, sides=8, center_xy=(0.0, cask_y + cask_len * 0.5 + 0.115)),
    ]

    return export_prop(
        "wine_cask_stand",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_chart_case(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Hinged mahogany navigation/spyglass chest on timber chart stand with rolled charts & brass dividers."""
    # Blender Z-up: +Y = front clasp & open lid facing viewer, Z = 0 at floor
    SW = 0.94
    SD = 0.52
    SH = 0.72
    CW = 0.84
    CD = 0.44
    CH = 0.145
    lid_h = 0.042

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_wood = [0.005, 0.003, 0.0][lod]
        bs_wood = [1, 1, 0][lod]

        # 1. Oak timber chart stand (4 beveled legs, perimeter aprons, top slab, lower chart shelf) (surface:spar)
        lx = SW * 0.5 - 0.042
        ly = SD * 0.5 - 0.042
        for li, (sx, sy) in enumerate(((-lx, ly), (lx, ly), (-lx, -ly), (lx, -ly))):
            bm_l = make_beveled_box((0.056, 0.056, SH - 0.02), center=(sx, sy, (SH - 0.02) * 0.5), bevel=b_wood, bevel_segs=bs_wood)
            acc.add_bmesh("surface:spar", bm_l, f"stand_leg_{li}", grain_axis="Z", board_idx=li)

        bm_top = make_beveled_box((SW, SD, 0.032), center=(0.0, 0.0, SH - 0.016), bevel=b_wood, bevel_segs=bs_wood)
        acc.add_bmesh("surface:spar", bm_top, "stand_top", grain_axis="X", wear_edge=0.86)

        bm_sh = make_beveled_box((SW - 0.08, SD - 0.08, 0.026), center=(0.0, 0.0, 0.22), bevel=b_wood, bevel_segs=bs_wood)
        acc.add_bmesh("surface:spar", bm_sh, "stand_shelf", grain_axis="X")

        if lod < 2:
            for ai, sy in enumerate((-ly, ly)):
                bm_ap = make_beveled_box((SW - 0.09, 0.028, 0.072), center=(0.0, sy, SH - 0.068), bevel=b_wood * 0.7, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar", bm_ap, f"apron_fb_{ai}", grain_axis="X")
            for ai, sx in enumerate((-lx, lx)):
                bm_ap = make_beveled_box((0.028, SD - 0.09, 0.072), center=(sx, 0.0, SH - 0.068), bevel=b_wood * 0.7, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar", bm_ap, f"apron_lr_{ai}", grain_axis="Y")

        # 2. Hinged mahogany navigation chest resting on stand (z = 0.72..0.90) (surface:spar/dark)
        if lod < 2:
            # Open-top chest box built from 4 beveled walls + floor so interior spyglass & chart sit inside!
            wt = 0.024
            bm_cbot = make_beveled_box((CW, CD, 0.022), center=(0.0, 0.0, SH + 0.011), bevel=b_wood * 0.6, bevel_segs=bs_wood)
            acc.add_bmesh("surface:spar/dark", bm_cbot, "chest_bottom", grain_axis="X")
            for wi, sy in enumerate((-CD * 0.5 + wt * 0.5, CD * 0.5 - wt * 0.5)):
                bm_w = make_beveled_box((CW, wt, CH), center=(0.0, sy, SH + CH * 0.5), bevel=b_wood * 0.8, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar/dark", bm_w, f"chest_wall_fb_{wi}", grain_axis="X", wear_edge=0.88)
            for wi, sx in enumerate((-CW * 0.5 + wt * 0.5, CW * 0.5 - wt * 0.5)):
                bm_w = make_beveled_box((wt, CD - 2 * wt, CH), center=(sx, 0.0, SH + CH * 0.5), bevel=b_wood * 0.8, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar/dark", bm_w, f"chest_wall_lr_{wi}", grain_axis="Y", wear_edge=0.88)
        else:
            bm_cb = make_beveled_box((CW, CD, CH), center=(0.0, 0.0, SH + CH * 0.5), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar/dark", bm_cb, "chest_lod2", grain_axis="X")

        # Hinged mahogany lid propped open 32 deg along rear edge (y = -CD/2, z = SH + CH)
        hinge_piv = Vector((0.0, -CD * 0.5, SH + CH))
        lid_ang = math.radians(34.0)
        lid_mat = Matrix.Translation(hinge_piv) @ Matrix.Rotation(-lid_ang, 4, "X")
        bm_lid = make_beveled_box((CW + 0.01, CD + 0.01, lid_h), center=(0.0, CD * 0.5, lid_h * 0.5), bevel=b_wood, bevel_segs=bs_wood)
        bm_lid.transform(lid_mat)
        acc.add_bmesh("surface:spar/dark", bm_lid, "chest_lid", grain_axis="X", wear_edge=0.90)

        # 3. Rolled parchment sea charts on lower shelf & inside chest (surface:canvas)
        c_segs = [14, 8, 6][lod]
        scroll_specs = [
            ((-0.04, 0.05, 0.268), 0.72, 0.032, 0.05),
            ((0.02, -0.06, 0.264), 0.68, 0.028, -0.08),
            ((-0.10, -0.04, SH + 0.055), 0.56, 0.030, 0.10),
        ]
        for si, (pos, slen, sr, yaw) in enumerate(scroll_specs[: (3 if lod < 2 else 1)]):
            bm_sc = make_lathe(
                [(-slen * 0.5, sr * 0.82), (-slen * 0.48, sr), (slen * 0.48, sr), (slen * 0.5, sr * 0.82)],
                segments=c_segs,
                axis="X",
                transform=Matrix.Translation(pos) @ Matrix.Rotation(yaw, 4, "Z"),
            )
            acc.add_bmesh("surface:canvas", bm_sc, f"chart_scroll_{si}", grain_axis="X", preserve_uv0=True)

        # 4. Burnished brass/copper fittings: clasp lockplate, corner brackets, draw-tube spyglass & dividers (surface:copper)
        bm_clasp = make_beveled_box(
            (0.088, 0.012, 0.064),
            center=(0.0, CD * 0.5 + 0.005, SH + CH - 0.038),
            bevel=0.002 if lod == 0 else 0.0,
            bevel_segs=1 if lod == 0 else 0,
        )
        acc.add_bmesh("surface:copper", bm_clasp, "brass_clasp", grain_axis="X", wear_edge=0.92)

        if lod < 2:
            # Brass draw-tube spyglass resting inside front tray of chest
            spy_prof = [
                (-0.22, 0.014), (-0.11, 0.015), (-0.105, 0.019),
                (0.04, 0.020), (0.045, 0.025), (0.20, 0.026), (0.22, 0.028),
            ]
            bm_spy = make_lathe(
                spy_prof,
                segments=12 if lod == 0 else 6,
                axis="X",
                transform=Matrix.Translation((0.12, 0.09, SH + 0.048)) @ Matrix.Rotation(math.radians(-8.0), 4, "Z"),
            )
            acc.add_bmesh("surface:copper", bm_spy, "brass_spyglass", grain_axis="X", preserve_uv0=True, wear_edge=0.92)

            if lod == 0:
                # Brass corner protector L-brackets on front corners of chest
                for ci, sx in enumerate((-1, 1)):
                    bm_cb = make_beveled_box((0.038, 0.014, 0.038), center=(sx * (CW * 0.5 - 0.016), CD * 0.5 + 0.004, SH + 0.024), bevel=0.002, bevel_segs=1)
                    acc.add_bmesh("surface:copper", bm_cb, f"brass_corner_{ci}", grain_axis="X")
                # Brass navigation dividers resting atop front-right lip/stand corner
                div_o = Vector((-0.30, 0.11, SH + 0.034))
                bm_hinge = make_lathe([(-0.008, 0.012), (0.008, 0.012)], segments=10, center=tuple(div_o), axis="Z")
                bm_leg1 = make_tube([div_o + Vector((0.008, -0.006, 0.0)), div_o + Vector((0.145, -0.042, 0.0))], lambda t: 0.0055 * (1.0 - 0.45 * t), radial_segs=5)
                bm_leg2 = make_tube([div_o + Vector((0.008, 0.006, 0.0)), div_o + Vector((0.145, 0.038, 0.0))], lambda t: 0.0055 * (1.0 - 0.45 * t), radial_segs=5)
                acc.add_bmesh("surface:copper", bm_hinge, "divider_hinge", grain_axis="Z", preserve_uv0=True)
                acc.add_bmesh("surface:copper", bm_leg1, "divider_leg1", grain_axis="X", preserve_uv0=True)
                acc.add_bmesh("surface:copper", bm_leg2, "divider_leg2", grain_axis="X", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, 0.0, SH * 0.5), (SW * 0.5, SD * 0.5, SH * 0.5)),
        solid_box_bl((0.0, 0.0, SH + CH * 0.5), (CW * 0.5, CD * 0.5, CH * 0.5)),
        solid_box_bl((0.0, -0.04, SH + CH + 0.14), (CW * 0.5, CD * 0.45, 0.14)),
    ]

    return export_prop(
        "chart_case",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_iron_chandelier(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Forged wrought-iron hoop hanging chandelier with 4 riveted drip pans, suspension chains & tallow stubs.
    Origin (0, 0, 0) at inside crown of top hanging ring; hangs downward in -Z (Blender) / -Y (glTF)."""
    ring_r = 0.28
    hoop_z = -0.68
    hub_z = -0.14

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        r_segs = [6, 5, 4][lod]
        h_segs = [28, 16, 10][lod]

        # 1. Top forged hanging ring (inside crown at z = 0) & central finial hub (surface:iron)
        top_r = 0.038
        ring_pts = [
            (math.cos(2 * math.pi * k / (14 if lod == 0 else 8)) * top_r, 0.0, -(top_r + 0.008) + math.sin(2 * math.pi * k / (14 if lod == 0 else 8)) * top_r)
            for k in range(14 if lod == 0 else 8)
        ]
        bm_top = make_tube(ring_pts, 0.008, radial_segs=r_segs, closed=True)
        acc.add_bmesh("surface:iron", bm_top, "top_ring", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

        bm_hub = make_lathe(
            [(hub_z - 0.045, 0.010), (hub_z - 0.015, 0.034), (hub_z + 0.015, 0.034), (hub_z + 0.055, 0.014)],
            segments=12 if lod < 2 else 6,
        )
        acc.add_bmesh("surface:iron", bm_hub, "center_hub", grain_axis="Z", preserve_uv0=True)

        # 2. Main forged wrought-iron annular hoop (0.56 m dia, 42 mm tall x 10 mm thick) (surface:iron)
        hoop_prof = [
            (hoop_z - 0.021, ring_r - 0.005),
            (hoop_z - 0.018, ring_r + 0.005),
            (hoop_z + 0.018, ring_r + 0.005),
            (hoop_z + 0.021, ring_r - 0.005),
        ]
        bm_hoop = make_hollow_ring(hoop_prof, segments=h_segs)
        acc.add_bmesh("surface:iron", bm_hoop, "main_hoop", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

        # 3. Four radial suspension chains from hub (z = -0.14) down to hoop (z = -0.66) at 45, 135, 225, 315 deg
        for ci in range(4):
            ang = math.radians(45.0 + ci * 90.0)
            p0 = Vector((math.cos(ang) * 0.032, math.sin(ang) * 0.032, hub_z - 0.010))
            p1 = Vector((math.cos(ang) * ring_r, math.sin(ang) * ring_r, hoop_z + 0.022))
            vec = p1 - p0
            if lod == 0:
                n_links = 7
                for li in range(n_links):
                    t = (li + 0.5) / n_links
                    c_pt = p0.lerp(p1, t)
                    bm_lk = make_chain_link(
                        c_pt,
                        vec,
                        length=(vec.length / n_links) * 1.25,
                        width=0.026,
                        wire_r=0.0048,
                        twist_rad=(math.pi * 0.5 if li % 2 else 0.0),
                        path_segs=8,
                        rad_segs=5,
                    )
                    acc.add_bmesh("surface:iron", bm_lk, f"susp_chain_{ci}_{li}", grain_axis="Z", preserve_uv0=True)
            else:
                bm_str = make_tube([p0.lerp(p1, 0.04), p1.lerp(p0, 0.04)], 0.007, radial_segs=r_segs)
                acc.add_bmesh("surface:iron", bm_str, f"susp_rod_{ci}", grain_axis="Z", preserve_uv0=True)

        # 4. Four riveted dished drip pans, brass candle sockets (surface:copper), & tallow stubs (surface:canvas)
        candle_hs = (0.115, 0.095, 0.125, 0.102)
        pan_segs = [14, 10, 6][lod]
        for ki in range(4):
            ang = math.radians(ki * 90.0)
            px = math.cos(ang) * (ring_r + 0.022)
            py = math.sin(ang) * (ring_r + 0.022)

            if lod < 2:
                # Forged iron dished drip pan + bracket arm
                bm_pan = make_lathe(
                    [
                        (hoop_z + 0.018, 0.020),
                        (hoop_z + 0.024, 0.056),
                        (hoop_z + 0.036, 0.062),
                        (hoop_z + 0.036, 0.052),
                        (hoop_z + 0.028, 0.020),
                    ],
                    segments=pan_segs,
                    center=(px, py, 0.0),
                )
                acc.add_bmesh("surface:iron", bm_pan, f"drip_pan_{ki}", grain_axis="X", preserve_uv0=True, wear_edge=0.90)

            # Burnished copper/brass candle socket collar riveted on drip pan (surface:copper)
            bm_cup = make_lathe(
                [(hoop_z + 0.024, 0.022), (hoop_z + 0.056, 0.024), (hoop_z + 0.060, 0.018)],
                segments=pan_segs,
                center=(px, py, 0.0),
            )
            acc.add_bmesh("surface:copper", bm_cup, f"candle_cup_{ki}", grain_axis="Z", preserve_uv0=True, wear_edge=0.92)

            # Tallow candle stub (surface:canvas)
            ch = candle_hs[ki]
            z0 = hoop_z + 0.054
            bm_cnd = make_lathe(
                [(z0, 0.016), (z0 + ch - 0.008, 0.0155), (z0 + ch, 0.011), (z0 + ch - 0.004, 0.005)],
                segments=10 if lod == 0 else 6,
                center=(px, py, 0.0),
            )
            acc.add_bmesh("surface:canvas", bm_cnd, f"tallow_candle_{ki}", grain_axis="Z", preserve_uv0=True)

    solids = [
        solid_frustum_bl(hoop_z - 0.02, ring_r + 0.06, hoop_z + 0.16, ring_r + 0.06, sides=8),
        solid_frustum_bl(hoop_z + 0.15, ring_r * 0.85, 0.0, 0.06, sides=8),
    ]

    return export_prop(
        "iron_chandelier",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.32, 0.11, 0.0),
        recipes_dir=recipes_dir,
    )


def build_jug_crate(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Slatted pine provisions crate holding 4 rounded stoneware grog jugs with handles & cork stoppers."""
    # Origin (0, 0, 0) at floor center
    CW = 0.52
    CH = 0.27
    post_w = 0.036

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_wood = [0.0035, 0.002, 0.0][lod]
        bs_wood = [1, 1, 0][lod]

        # 1. Slatted pale-pine provisions crate (surface:spar/pine)
        px = CW * 0.5 - post_w * 0.5 - 0.014
        if lod < 2:
            # 4 corner posts + bottom floor + internal cross divider
            for pi, (sx, sy) in enumerate(((-px, -px), (px, -px), (-px, px), (px, px))):
                bm_p = make_beveled_box((post_w, post_w, CH), center=(sx, sy, CH * 0.5), bevel=b_wood, bevel_segs=bs_wood)
                acc.add_bmesh("surface:spar/pine", bm_p, f"crate_post_{pi}", grain_axis="Z", board_idx=pi)

            bm_bot = make_beveled_box((CW - 0.02, CW - 0.02, 0.020), center=(0.0, 0.0, 0.010), bevel=b_wood, bevel_segs=bs_wood)
            acc.add_bmesh("surface:spar/pine", bm_bot, "crate_bottom", grain_axis="X")

            # Two tiers of horizontal beveled side slats on all 4 sides with ventilation gaps
            for ti, sz in enumerate((0.068, 0.200)):
                for si, sy in enumerate((-CW * 0.5 + 0.008, CW * 0.5 - 0.008)):
                    bm_s = make_beveled_box((CW, 0.016, 0.095), center=(0.0, sy, sz), bevel=b_wood, bevel_segs=bs_wood)
                    acc.add_bmesh("surface:spar/pine", bm_s, f"slat_fb_{ti}_{si}", grain_axis="X", board_idx=ti + si, wear_edge=0.86)
                for si, sx in enumerate((-CW * 0.5 + 0.008, CW * 0.5 - 0.008)):
                    bm_s = make_beveled_box((0.016, CW - 0.032, 0.095), center=(sx, 0.0, sz), bevel=b_wood, bevel_segs=bs_wood)
                    acc.add_bmesh("surface:spar/pine", bm_s, f"slat_lr_{ti}_{si}", grain_axis="Y", board_idx=ti + si + 2, wear_edge=0.86)

            if lod == 0:
                # Internal wooden bottle dividers
                bm_d1 = make_beveled_box((CW - 0.05, 0.014, CH - 0.05), center=(0.0, 0.0, CH * 0.5), bevel=0.002, bevel_segs=1)
                bm_d2 = make_beveled_box((0.014, CW - 0.05, CH - 0.05), center=(0.0, 0.0, CH * 0.5), bevel=0.002, bevel_segs=1)
                acc.add_bmesh("surface:spar/pine", bm_d1, "divider_x", grain_axis="X")
                acc.add_bmesh("surface:spar/pine", bm_d2, "divider_y", grain_axis="Y")
        else:
            bm_cr = make_beveled_box((CW, CW, CH), center=(0.0, 0.0, CH * 0.5), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar/pine", bm_cr, "crate_lod2", grain_axis="X")

        # 2. Forged iron corner reinforcing bands on crate corners (surface:iron)
        c_zs = (0.068, 0.200) if lod < 2 else (0.200,)
        for zi, cz in enumerate(c_zs):
            for ci, (sx, sy) in enumerate(((-1, -1), (1, -1), (-1, 1), (1, 1))):
                if lod == 2 and ci > 1:
                    continue
                bm_b = make_beveled_box(
                    (0.052, 0.052, 0.024),
                    center=(sx * (CW * 0.5 - 0.020), sy * (CW * 0.5 - 0.020), cz),
                    bevel=0.002 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_b, f"iron_band_{zi}_{ci}", grain_axis="X", wear_edge=0.90)

        # 3. Four turned stoneware grog jugs (2 x 2) with finger loop handles & cork stoppers
        jug_segs = [16, 10, 6][lod]
        jug_positions = [(-0.118, -0.118, 0.4), (0.118, -0.118, 1.9), (-0.118, 0.118, -1.1), (0.118, 0.118, 2.6)]
        for ji, (jx, jy, jyaw) in enumerate(jug_positions):
            z0 = 0.021
            if lod == 0:
                jug_prof = [
                    (z0, 0.074),
                    (z0 + 0.012, 0.086),
                    (z0 + 0.090, 0.102),
                    (z0 + 0.170, 0.100),
                    (z0 + 0.220, 0.084),
                    (z0 + 0.258, 0.044),
                    (z0 + 0.285, 0.030),
                    (z0 + 0.312, 0.032),
                    (z0 + 0.324, 0.038),
                    (z0 + 0.332, 0.034),
                    (z0 + 0.332, 0.022),
                ]
            elif lod == 1:
                jug_prof = [
                    (z0, 0.076),
                    (z0 + 0.120, 0.102),
                    (z0 + 0.235, 0.075),
                    (z0 + 0.290, 0.032),
                    (z0 + 0.330, 0.036),
                ]
            else:
                jug_prof = [(z0 + 0.22, 0.080), (z0 + 0.330, 0.035)]

            bm_jug = make_lathe(jug_prof, segments=jug_segs, center=(jx, jy, 0.0))
            acc.add_bmesh("surface:deck/stoneware", bm_jug, f"grog_jug_{ji}", grain_axis="Z", preserve_uv0=True, board_idx=ji, wear_edge=0.86)

            # Curved stoneware ear handle on jug shoulder (LOD0)
            if lod == 0:
                ca, sa = math.cos(jyaw), math.sin(jyaw)
                h_pts = [
                    (jx + ca * 0.032, jy + sa * 0.032, z0 + 0.305),
                    (jx + ca * 0.068, jy + sa * 0.068, z0 + 0.295),
                    (jx + ca * 0.082, jy + sa * 0.082, z0 + 0.255),
                    (jx + ca * 0.074, jy + sa * 0.074, z0 + 0.215),
                ]
                bm_h = make_tube(h_pts, 0.009, radial_segs=5)
                acc.add_bmesh("surface:deck/stoneware", bm_h, f"jug_handle_{ji}", grain_axis="Z", preserve_uv0=True)

            # Tapered cork stopper pressed into jug mouth (surface:spar/dark)
            bm_cork = make_lathe(
                [(z0 + 0.324, 0.019), (z0 + 0.354, 0.023), (z0 + 0.358, 0.018)],
                segments=10 if lod == 0 else 6,
                center=(jx, jy, 0.0),
            )
            acc.add_bmesh("surface:spar/dark", bm_cork, f"cork_{ji}", grain_axis="Z", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, 0.0, CH * 0.5), (CW * 0.5, CW * 0.5, CH * 0.5)),
        solid_box_bl((0.0, 0.0, CH + 0.055), (0.22, 0.22, 0.055)),
    ]

    return export_prop(
        "jug_crate",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.30, 0.10, 0.0),
        recipes_dir=recipes_dir,
    )
