"""Circa-1800 cottage/workshop furniture props:
workbench, plank_table, timber_bench, stool, shelving_rack.

Historical references:
- Andre-Jacob Roubo, L'Art du Menuisier (1769)
- Joseph Moxon, Mechanick Exercises (1703)
- Victor Chinnery, Oak Furniture: The British Tradition (1979)
- Wallace Nutting, Furniture Treasury (1928)
- Roy Underhill, The Woodwright's Shop (1981)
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
    make_lathe,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_hull_bl,
)


def build_workbench(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Heavy 18th-century joiner's oak workbench (1.80 x 0.85 x 0.62 m) with front leg-vise & tool well."""
    # Blender Z-up: X = length (1.80 m), Y = depth (+Y front vise, -Y rear tool well), Z = height (0..0.85 m)
    L = 1.80
    H = 0.85
    slab_t = 0.084
    slab_z = H - slab_t * 0.5
    leg_w = 0.092
    leg_h = H - slab_t + 0.004
    leg_x = 0.68
    leg_y_front = 0.215
    leg_y_back = -0.185

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.006, 0.004, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.004, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Heavy oak slab top (3 laminated beveled planks on LOD0/1; single slab on LOD2)
        if lod < 2:
            plank_d = 0.168
            for i in range(3):
                py = 0.258 - (i + 0.5) * plank_d - i * 0.002
                bm_p = make_beveled_box(
                    (L, plank_d, slab_t),
                    center=(0.0, py, slab_z),
                    bevel=b_hero,
                    bevel_segs=bs_hero,
                )
                acc.add_bmesh("surface:spar", bm_p, f"top_plank_{i}", grain_axis="X", board_idx=i, wear_edge=0.86)

            # Rear recessed tool well floor & back lip (-Y side)
            bm_well = make_beveled_box(
                (L - 0.02, 0.105, 0.024),
                center=(0.0, -0.255, H - slab_t + 0.012),
                bevel=b_sub,
                bevel_segs=bs_sub,
            )
            acc.add_bmesh("surface:deck", bm_well, "tool_well_floor", grain_axis="X", wear_crevice=0.30)
            bm_lip = make_beveled_box(
                (L, 0.026, slab_t + 0.018),
                center=(0.0, -0.302, slab_z + 0.009),
                bevel=b_sub,
                bevel_segs=bs_sub,
            )
            acc.add_bmesh("surface:spar", bm_lip, "tool_well_lip", grain_axis="X", wear_edge=0.85)
        else:
            bm_top = make_beveled_box((L, 0.62, slab_t), center=(0.0, -0.02, slab_z), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar", bm_top, "top_lod2", grain_axis="X")

        # 2. Four sturdy mortised square oak legs + through-tenon caps on LOD0
        leg_h = H - slab_t + 0.004
        for li, (sx, sy) in enumerate(((-1, leg_y_front), (1, leg_y_front), (-1, leg_y_back), (1, leg_y_back))):
            bm_leg = make_beveled_box(
                (leg_w, leg_w, leg_h),
                center=(sx * leg_x, sy, leg_h * 0.5),
                bevel=b_hero,
                bevel_segs=bs_hero,
            )
            acc.add_bmesh("surface:spar", bm_leg, f"leg_{li}", grain_axis="Z", board_idx=li, wear_edge=0.82)

            if lod == 0:
                # Drawbore oak mortise pegs at lower stretcher joint
                bm_peg = make_beveled_box(
                    (0.018, leg_w + 0.014, 0.018),
                    center=(sx * leg_x, sy, 0.215),
                    bevel=0.002,
                    bevel_segs=1,
                )
                acc.add_bmesh("surface:spar/dark", bm_peg, f"peg_{li}", grain_axis="Y")

        # 3. End stretchers + twin long lower stretchers + bottom shelf planks
        str_z = 0.215
        for si, sx in enumerate((-1, 1)):
            bm_es = make_beveled_box(
                (0.056, (leg_y_front - leg_y_back) + 0.02, 0.082),
                center=(sx * leg_x, 0.5 * (leg_y_front + leg_y_back), str_z),
                bevel=b_sub,
                bevel_segs=bs_sub,
            )
            acc.add_bmesh("surface:spar", bm_es, f"end_stretcher_{si}", grain_axis="Y")

        if lod < 2:
            for ri, sy in enumerate((leg_y_front - 0.015, leg_y_back + 0.015)):
                bm_ls = make_beveled_box(
                    (2.0 * leg_x - leg_w + 0.02, 0.048, 0.078),
                    center=(0.0, sy, str_z),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:spar", bm_ls, f"long_stretcher_{ri}", grain_axis="X")

            # Lower tool shelf planks (surface:deck)
            n_sh = 2 if lod == 0 else 1
            sh_d = 0.165 if n_sh == 2 else 0.335
            for si in range(n_sh):
                sy = (0.095 - si * 0.172) if n_sh == 2 else 0.015
                bm_sh = make_beveled_box(
                    (2.0 * leg_x - leg_w - 0.01, sh_d, 0.026),
                    center=(0.0, sy, str_z + 0.052),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:deck", bm_sh, f"shelf_{si}", grain_axis="X", board_idx=si)
        else:
            bm_sh = make_beveled_box(
                (2.0 * leg_x - leg_w, 0.36, 0.045),
                center=(0.0, 0.015, str_z + 0.025),
                bevel=0.0,
                bevel_segs=0,
            )
            acc.add_bmesh("surface:deck", bm_sh, "shelf_lod2", grain_axis="X")

        # 4. Roubo front leg-vise on front-left leg (+Y face): dark oak chop, guide bar, iron screw & handle
        vx = -leg_x
        vy = leg_y_front + leg_w * 0.5 + 0.044
        if lod < 2:
            # Tapered octagonal/chamfered chop profile in (x, z) extruded in Y
            chop_pts = [
                (-0.072, 0.24),
                (0.072, 0.24),
                (0.092, 0.66),
                (0.092, H - 0.002),
                (-0.092, H - 0.002),
                (-0.092, 0.66),
            ]
            rot_xz = Matrix.Rotation(math.pi / 2.0, 4, "X")
            trans_v = Matrix.Translation((vx, vy, 0.0)) @ rot_xz
            bm_chop = make_extruded_poly(
                chop_pts, -0.028, 0.028, bevel=b_hero, bevel_segs=bs_hero, transform=trans_v
            )
            acc.add_bmesh("surface:spar/dark", bm_chop, "vise_chop", grain_axis="Z", wear_edge=0.90)

            # Lower sliding parallel guide bar passing through leg
            bm_guide = make_beveled_box(
                (0.052, 0.24, 0.036),
                center=(vx, leg_y_front - 0.01, 0.295),
                bevel=b_sub,
                bevel_segs=bs_sub,
            )
            acc.add_bmesh("surface:spar/dark", bm_guide, "vise_guide", grain_axis="Y")

            # Wooden planing stop / bench dog proud on top left (LOD0)
            if lod == 0:
                bm_dog = make_beveled_box(
                    (0.036, 0.036, 0.055),
                    center=(-0.74, 0.175, H + 0.016),
                    bevel=0.004,
                    bevel_segs=1,
                )
                acc.add_bmesh("surface:spar/dark", bm_dog, "bench_dog", grain_axis="Z")
        else:
            bm_chop = make_beveled_box((0.18, 0.056, 0.60), center=(vx, vy, 0.54), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar/dark", bm_chop, "vise_chop_lod2", grain_axis="Z")

        # Forged iron vise screw hub, threaded shaft, and sliding handle bar (surface:iron)
        screw_z = 0.655
        s_segs = [14, 10, 6][lod]
        bm_hub = make_lathe(
            [
                (vy - 0.055, 0.022),
                (vy + 0.028, 0.022),
                (vy + 0.032, 0.044),
                (vy + 0.068, 0.044),
                (vy + 0.078, 0.036),
                (vy + 0.088, 0.018),
            ],
            segments=s_segs,
            center=(vx, 0.0, screw_z),
            axis="Y",
        )
        acc.add_bmesh("surface:iron", bm_hub, "vise_screw_hub", grain_axis="Y", preserve_uv0=True, wear_edge=0.90)

        if lod < 2:
            # Sliding iron tommy bar angled slightly so it looks used
            tilt = math.radians(22.0)
            bar_hl = 0.175
            p0 = (vx - math.cos(tilt) * bar_hl, vy + 0.056, screw_z - math.sin(tilt) * bar_hl)
            p1 = (vx + math.cos(tilt) * bar_hl, vy + 0.056, screw_z + math.sin(tilt) * bar_hl)
            bm_bar = make_tube([p0, p1], 0.010, radial_segs=8 if lod == 0 else 5, closed=False, cap_style="round")
            acc.add_bmesh("surface:iron", bm_bar, "vise_handle", grain_axis="X", preserve_uv0=True)
            if lod == 0:
                for ki, kp in enumerate((p0, p1)):
                    bm_knob = make_lathe(
                        [(-0.016, 0.008), (-0.008, 0.018), (0.008, 0.018), (0.016, 0.008)],
                        segments=10,
                        center=kp,
                        axis="X",
                    )
                    acc.add_bmesh("surface:iron", bm_knob, f"vise_knob_{ki}", grain_axis="X", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, -0.02, slab_z), (L * 0.5, 0.31, slab_t * 0.5)),
        solid_box_bl((-leg_x, 0.015, leg_h * 0.5), (leg_w * 0.55, 0.25, leg_h * 0.5)),
        solid_box_bl((leg_x, 0.015, leg_h * 0.5), (leg_w * 0.55, 0.25, leg_h * 0.5)),
        solid_box_bl((0.0, 0.015, 0.24), (leg_x, 0.20, 0.055)),
        solid_box_bl((-leg_x, leg_y_front + 0.095, 0.54), (0.095, 0.055, 0.30)),
    ]

    return export_prop(
        "workbench",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_plank_table(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Sturdy pegged 18th-century oak trestle table (1.65 x 0.76 x 0.78 m) with tusk-wedged stretcher."""
    L = 1.65
    H = 0.76
    W = 0.78
    top_t = 0.044
    top_z = H - top_t * 0.5
    trestle_x = 0.55

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.006, 0.004, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.004, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Three wide beveled oak tabletop planks + underside cleats (surface:spar)
        if lod < 2:
            n_planks = 3
            pw = (W - 0.008) / n_planks
            for i in range(n_planks):
                py = -W * 0.5 + pw * (i + 0.5) + i * 0.004
                bm_p = make_beveled_box(
                    (L, pw, top_t),
                    center=(0.0, py, top_z),
                    bevel=b_hero,
                    bevel_segs=bs_hero,
                )
                acc.add_bmesh("surface:spar", bm_p, f"table_plank_{i}", grain_axis="X", board_idx=i, wear_edge=0.86)
        else:
            bm_top = make_beveled_box((L, W, top_t), center=(0.0, 0.0, top_z), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar", bm_top, "table_top_lod2", grain_axis="X")

        # 2. Twin heavy trestle standards at x = +/- trestle_x (arched foot, post, bolster, knee braces)
        post_h = H - top_t - 0.055
        for ti, sx in enumerate((-1, 1)):
            tx = sx * trestle_x
            if lod < 2:
                # Arched trestle foot (profile in YZ extruded along X)
                foot_pts = [
                    (-0.35, 0.0),
                    (-0.22, 0.0),
                    (-0.18, 0.022),
                    (0.18, 0.022),
                    (0.22, 0.0),
                    (0.35, 0.0),
                    (0.34, 0.042),
                    (0.16, 0.082),
                    (-0.16, 0.082),
                    (-0.34, 0.042),
                ]
                rot_yz = Matrix.Rotation(math.pi / 2.0, 4, "Z") @ Matrix.Rotation(math.pi / 2.0, 4, "X")
                trans_f = Matrix.Translation((tx, 0.0, 0.0)) @ rot_yz
                bm_foot = make_extruded_poly(
                    foot_pts, -0.044, 0.044, bevel=b_hero, bevel_segs=bs_hero, transform=trans_f
                )
                acc.add_bmesh("surface:spar", bm_foot, f"foot_{ti}", grain_axis="Y", wear_edge=0.84)

                # Vertical trestle upright post
                bm_post = make_beveled_box(
                    (0.084, 0.118, post_h),
                    center=(tx, 0.0, 0.068 + post_h * 0.5),
                    bevel=b_hero,
                    bevel_segs=bs_hero,
                )
                acc.add_bmesh("surface:spar", bm_post, f"post_{ti}", grain_axis="Z")

                # Upper cross bolster supporting all 3 tabletop planks
                bm_bol = make_beveled_box(
                    (0.084, W - 0.08, 0.064),
                    center=(tx, 0.0, H - top_t - 0.030),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:spar", bm_bol, f"bolster_{ti}", grain_axis="Y")

                # Diagonal knee braces under bolster (LOD0)
                if lod == 0:
                    for bi, sy in enumerate((-1, 1)):
                        bm_br = make_beam(
                            (tx, sy * 0.045, 0.48),
                            (tx, sy * 0.275, H - top_t - 0.048),
                            width=0.046,
                            depth=0.046,
                            bevel=0.003,
                            bevel_segs=1,
                            up_hint=(1.0, 0.0, 0.0),
                        )
                        acc.add_bmesh("surface:spar", bm_br, f"brace_{ti}_{bi}", grain_axis="Z")
            else:
                bm_tr = make_beveled_box(
                    (0.086, W - 0.10, H - top_t),
                    center=(tx, 0.0, (H - top_t) * 0.5),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:spar", bm_tr, f"trestle_lod2_{ti}", grain_axis="Z")

        # 3. Heavy central through-stretcher & tapered dark-oak tusk wedges (surface:spar/dark)
        str_z = 0.22
        bm_str = make_beveled_box(
            (2.0 * trestle_x + 0.28, 0.052, 0.084),
            center=(0.0, 0.0, str_z),
            bevel=b_hero,
            bevel_segs=bs_hero,
        )
        acc.add_bmesh("surface:spar/dark", bm_str, "through_stretcher", grain_axis="X", wear_edge=0.86)

        if lod < 2:
            for wi, sx in enumerate((-1, 1)):
                wx = sx * (trestle_x + 0.072)
                bm_w = make_beveled_box(
                    (0.028, 0.026, 0.145),
                    center=(wx, 0.0, str_z + 0.008),
                    bevel=0.003 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                    rot_euler=(0.0, sx * math.radians(10.0), 0.0),
                )
                acc.add_bmesh("surface:spar/dark", bm_w, f"tusk_wedge_{wi}", grain_axis="Z", wear_edge=0.90)

    solids = [
        solid_box_bl((0.0, 0.0, top_z), (L * 0.5, W * 0.5, top_t * 0.5)),
        solid_box_bl((-trestle_x, 0.0, (H - top_t) * 0.5), (0.055, 0.35, (H - top_t) * 0.5)),
        solid_box_bl((trestle_x, 0.0, (H - top_t) * 0.5), (0.055, 0.35, (H - top_t) * 0.5)),
        solid_box_bl((0.0, 0.0, 0.22), (trestle_x + 0.14, 0.032, 0.048)),
    ]

    return export_prop(
        "plank_table",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_timber_bench(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Matching rough-hewn oak cottage bench/form (1.45 x 0.46 x 0.32 m) with splayed notched legs."""
    L = 1.45
    H = 0.46
    W = 0.32
    seat_t = 0.042
    seat_z = H - seat_t * 0.5
    leg_x = 0.52

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.006, 0.004, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.004, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Thick chamfered oak bench seat (2 close-fitted planks on LOD0, 1 on LOD1/2)
        if lod == 0:
            pw = (W - 0.004) * 0.5
            for i in range(2):
                py = (-0.5 + i) * (pw + 0.004)
                bm_s = make_beveled_box((L, pw, seat_t), center=(0.0, py, seat_z), bevel=b_hero, bevel_segs=bs_hero)
                acc.add_bmesh("surface:spar", bm_s, f"seat_plank_{i}", grain_axis="X", board_idx=i, wear_edge=0.88)
        else:
            bm_s = make_beveled_box((L, W, seat_t), center=(0.0, 0.0, seat_z), bevel=b_hero, bevel_segs=bs_hero)
            acc.add_bmesh("surface:spar", bm_s, "seat_slab", grain_axis="X", wear_edge=0.88)

        # 2. Twin splayed Gothic-notched oak slab legs at x = +/- leg_x
        leg_h = H - seat_t + 0.005
        for li, sx in enumerate((-1, 1)):
            lx = sx * leg_x
            if lod < 2:
                # Vernacular notched slab foot in (y, z) extruded along X, splayed 7 deg outward
                slab_pts = [
                    (-0.145, 0.0),
                    (-0.075, 0.0),
                    (-0.040, 0.085),
                    (0.0, 0.115),
                    (0.040, 0.085),
                    (0.075, 0.0),
                    (0.145, 0.0),
                    (0.132, leg_h),
                    (-0.132, leg_h),
                ]
                splay = Matrix.Rotation(sx * math.radians(-7.0), 4, "Y")
                rot_yz = Matrix.Rotation(math.pi / 2.0, 4, "Z") @ Matrix.Rotation(math.pi / 2.0, 4, "X")
                trans = Matrix.Translation((lx, 0.0, 0.0)) @ splay @ rot_yz
                bm_leg = make_extruded_poly(
                    slab_pts, -0.024, 0.024, bevel=b_hero, bevel_segs=bs_hero, transform=trans
                )
                acc.add_bmesh("surface:spar", bm_leg, f"leg_{li}", grain_axis="Z", board_idx=li, wear_edge=0.84)
            else:
                bm_leg = make_beveled_box(
                    (0.048, 0.28, leg_h),
                    center=(lx, 0.0, leg_h * 0.5),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:spar", bm_leg, f"leg_lod2_{li}", grain_axis="Z")

        # 3. Front & back apron rails under seat (LOD0/1)
        if lod < 2:
            for ai, sy in enumerate((-0.102, 0.102)):
                bm_ap = make_beveled_box(
                    (2.0 * leg_x + 0.08, 0.026, 0.068),
                    center=(0.0, sy, H - seat_t - 0.032),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:spar", bm_ap, f"apron_{ai}", grain_axis="X")

        # 4. Lower through-stretcher & pegged wedges (surface:spar/dark)
        str_z = 0.165
        bm_str = make_beveled_box(
            (2.0 * leg_x + 0.18, 0.034, 0.056),
            center=(0.0, 0.0, str_z),
            bevel=b_hero,
            bevel_segs=bs_hero,
        )
        acc.add_bmesh("surface:spar/dark", bm_str, "bench_stretcher", grain_axis="X", wear_edge=0.86)
        if lod == 0:
            for wi, sx in enumerate((-1, 1)):
                bm_w = make_beveled_box(
                    (0.018, 0.018, 0.095),
                    center=(sx * (leg_x + 0.058), 0.0, str_z + 0.005),
                    bevel=0.002,
                    bevel_segs=1,
                    rot_euler=(0.0, sx * math.radians(9.0), 0.0),
                )
                acc.add_bmesh("surface:spar/dark", bm_w, f"bench_wedge_{wi}", grain_axis="Z")

    solids = [
        solid_box_bl((0.0, 0.0, seat_z), (L * 0.5, W * 0.5, seat_t * 0.5)),
        solid_box_bl((-leg_x, 0.0, (H - seat_t) * 0.5), (0.045, 0.145, (H - seat_t) * 0.5)),
        solid_box_bl((leg_x, 0.0, (H - seat_t) * 0.5), (0.045, 0.145, (H - seat_t) * 0.5)),
        solid_box_bl((0.0, 0.0, 0.165), (leg_x + 0.09, 0.022, 0.032)),
    ]

    return export_prop(
        "timber_bench",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.30, 0.10, 0.0),
        recipes_dir=recipes_dir,
    )


def build_stool(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Three-legged turned-leg workshop/milking stool (0.34 m seat dia, 0.48 m tall)."""
    H = 0.48
    seat_r = 0.172
    seat_t = 0.044
    z_seat_bot = H - seat_t
    r_top_mount = 0.112
    r_foot_ring = 0.192

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        seat_segs = [28, 16, 10][lod]
        leg_segs = [14, 10, 6][lod]

        # 1. Turned circular oak seat with generous bullnose edge & subtle saddle dish (surface:spar)
        if lod == 0:
            seat_prof = [
                (z_seat_bot, seat_r * 0.86),
                (z_seat_bot + 0.005, seat_r * 0.96),
                (z_seat_bot + 0.015, seat_r),
                (H - 0.012, seat_r),
                (H - 0.004, seat_r * 0.96),
                (H, seat_r * 0.88),
                (H - 0.004, seat_r * 0.45),
                (H - 0.006, 0.012),
            ]
        elif lod == 1:
            seat_prof = [
                (z_seat_bot, seat_r * 0.90),
                (z_seat_bot + 0.008, seat_r),
                (H - 0.008, seat_r),
                (H, seat_r * 0.90),
            ]
        else:
            seat_prof = [
                (z_seat_bot, seat_r),
                (H, seat_r),
            ]
        bm_seat = make_lathe(seat_prof, segments=seat_segs, center=(0.0, 0.0, 0.0), axis="Z")
        acc.add_bmesh("surface:spar", bm_seat, "stool_seat", grain_axis="X", preserve_uv0=True, wear_edge=0.88)

        # 2. Three splayed turned oak legs (120 deg apart) + wedged through-tenons on seat top
        leg_pts_mid: list[Vector] = []
        for k in range(3):
            ang = math.radians(30.0 + k * 120.0)
            p_foot = Vector((math.cos(ang) * r_foot_ring, math.sin(ang) * r_foot_ring, 0.0))
            p_top = Vector((math.cos(ang) * r_top_mount, math.sin(ang) * r_top_mount, z_seat_bot + 0.012))
            vec = p_top - p_foot
            leg_len = vec.length
            leg_pts_mid.append(p_foot.lerp(p_top, 0.34))

            if lod == 0:
                leg_prof = [
                    (0.0, 0.013),
                    (0.008, 0.0165),
                    (leg_len * 0.28, 0.0195),
                    (leg_len * 0.33, 0.0235),  # Turned stretcher boss swell
                    (leg_len * 0.38, 0.0235),
                    (leg_len * 0.43, 0.0190),
                    (leg_len * 0.78, 0.0215),
                    (leg_len * 0.92, 0.0225),
                    (leg_len, 0.0175),
                ]
            elif lod == 1:
                leg_prof = [
                    (0.0, 0.014),
                    (leg_len * 0.35, 0.023),
                    (leg_len * 0.85, 0.021),
                    (leg_len, 0.017),
                ]
            else:
                leg_prof = [(0.0, 0.015), (leg_len, 0.021)]

            rot_q = Vector((0.0, 0.0, 1.0)).rotation_difference(vec.normalized())
            mat = Matrix.Translation(p_foot) @ rot_q.to_matrix().to_4x4()
            bm_leg = make_lathe(leg_prof, segments=leg_segs, transform=mat)
            acc.add_bmesh("surface:spar", bm_leg, f"leg_{k}", grain_axis="Z", preserve_uv0=True, wear_edge=0.84)

            # Dark-oak wedged through-tenon visible flush/slightly proud on seat top (LOD0)
            if lod == 0:
                bm_ten = make_lathe(
                    [(H - 0.006, 0.0145), (H + 0.001, 0.0145), (H + 0.002, 0.012)],
                    segments=10,
                    center=(math.cos(ang) * (r_top_mount - 0.005), math.sin(ang) * (r_top_mount - 0.005), 0.0),
                    axis="Z",
                )
                acc.add_bmesh("surface:spar/dark", bm_ten, f"tenon_{k}", grain_axis="Z", preserve_uv0=True)

        # 3. Triangular ring of 3 turned hardwood stretchers bracing the legs at z ~ 0.16 m (surface:spar/dark)
        str_segs = [10, 6, 4][lod]
        for k in range(3):
            p0_raw = leg_pts_mid[k]
            p1_raw = leg_pts_mid[(k + 1) % 3]
            if lod < 2:
                # Trim 5 mm inward at each end (still deeply embedded inside the 23 mm leg) so stretcher caps never coincide
                p0 = p0_raw.lerp(p1_raw, 0.03)
                p1 = p1_raw.lerp(p0_raw, 0.03)
                d = p1 - p0
                slen = d.length
                prof_s = (
                    [(0.0, 0.010), (slen * 0.25, 0.012), (slen * 0.50, 0.0145), (slen * 0.75, 0.012), (slen, 0.010)]
                    if lod == 0
                    else [(0.0, 0.010), (slen * 0.5, 0.0135), (slen, 0.010)]
                )
                rot_q = Vector((0.0, 0.0, 1.0)).rotation_difference(d.normalized())
                bm_st = make_lathe(prof_s, segments=str_segs, transform=Matrix.Translation(p0) @ rot_q.to_matrix().to_4x4())
                acc.add_bmesh("surface:spar/dark", bm_st, f"stretcher_{k}", grain_axis="X", preserve_uv0=True)
            elif k == 0:
                # Single compact triangle hub prism for LOD2 to keep surface:spar/dark material matched under 250 tris
                bm_hub = make_beveled_box((0.22, 0.22, 0.022), center=(0.0, 0.0, 0.16), bevel=0.0, bevel_segs=0)
                acc.add_bmesh("surface:spar/dark", bm_hub, "stretcher_lod2", grain_axis="X")

    solids = [solid_frustum_bl(z_seat_bot, seat_r, H, seat_r, sides=8)]
    for k in range(3):
        ang = math.radians(30.0 + k * 120.0)
        cx0, cy0 = math.cos(ang) * r_foot_ring, math.sin(ang) * r_foot_ring
        cx1, cy1 = math.cos(ang) * r_top_mount, math.sin(ang) * r_top_mount
        r = 0.024
        pts = []
        for cx, cy, z in ((cx0, cy0, 0.0), (cx1, cy1, z_seat_bot)):
            for q in range(4):
                a = q * math.pi * 0.5
                pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r, z))
        solids.append(solid_hull_bl(pts))

    return export_prop(
        "stool",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.25, 0.09, 0.0),
        recipes_dir=recipes_dir,
    )


def build_shelving_rack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Heavy timber workshop plank shelf rack (1.20 x 1.72 x 0.40 m) with rear X-braces & iron bolts."""
    W = 1.20
    H = 1.72
    D = 0.40
    post_w = 0.056
    px = W * 0.5 - post_w * 0.5
    py = D * 0.5 - post_w * 0.5
    shelf_zs = (0.16, 0.64, 1.12, 1.60)

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.005, 0.003, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.0035, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Four vertical chamfered oak corner posts (surface:spar)
        for pi, (sx, sy) in enumerate(((-1, 1), (1, 1), (-1, -1), (1, -1))):
            bm_p = make_beveled_box(
                (post_w, post_w, H),
                center=(sx * px, sy * py, H * 0.5),
                bevel=b_hero,
                bevel_segs=bs_hero,
            )
            acc.add_bmesh("surface:spar", bm_p, f"post_{pi}", grain_axis="Z", board_idx=pi, wear_edge=0.84)

        # 2. Four shelf tiers: side support cleats (surface:spar) + 2 scrubbed deck planks (surface:deck)
        for ti, sz in enumerate(shelf_zs):
            if lod < 2:
                for si, sx in enumerate((-1, 1)):
                    bm_cl = make_beveled_box(
                        (0.036, D - 0.02, 0.048),
                        center=(sx * (px - 0.012), 0.0, sz - 0.024),
                        bevel=b_sub,
                        bevel_segs=bs_sub,
                    )
                    acc.add_bmesh("surface:spar", bm_cl, f"cleat_{ti}_{si}", grain_axis="Y")

            if lod == 0:
                plank_d = (D - 0.028) * 0.5
                for bi in range(2):
                    by = (-0.5 + bi) * (plank_d + 0.005)
                    bm_sh = make_beveled_box(
                        (W - 0.016, plank_d, 0.026),
                        center=(0.0, by, sz + 0.013),
                        bevel=b_sub,
                        bevel_segs=bs_sub,
                    )
                    acc.add_bmesh("surface:deck", bm_sh, f"shelf_{ti}_{bi}", grain_axis="X", board_idx=ti * 2 + bi, wear_edge=0.86)
                # Low rear retaining lip strip along back edge (-Y)
                bm_lip = make_beveled_box(
                    (W - post_w * 2.0 + 0.01, 0.020, 0.048),
                    center=(0.0, -py - 0.006, sz + 0.034),
                    bevel=0.003,
                    bevel_segs=1,
                )
                acc.add_bmesh("surface:spar", bm_lip, f"rear_lip_{ti}", grain_axis="X")
            else:
                bm_sh = make_beveled_box(
                    (W - 0.016, D - 0.024, 0.028),
                    center=(0.0, 0.0, sz + 0.014),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:deck", bm_sh, f"shelf_lod_{ti}", grain_axis="X", board_idx=ti)

        # 3. Rear diagonal timber X-braces flat against back (-Y) (surface:spar/dark)
        if lod < 2:
            bm_x1 = make_beam(
                (-px, -py - 0.038, 0.14),
                (px, -py - 0.038, 1.62),
                width=0.056,
                depth=0.022,
                bevel=b_sub,
                bevel_segs=bs_sub,
                up_hint=(0.0, 1.0, 0.0),
            )
            bm_x2 = make_beam(
                (px, -py - 0.060, 0.14),
                (-px, -py - 0.060, 1.62),
                width=0.056,
                depth=0.022,
                bevel=b_sub,
                bevel_segs=bs_sub,
                up_hint=(0.0, 1.0, 0.0),
            )
            acc.add_bmesh("surface:spar/dark", bm_x1, "xbrace_a", grain_axis="Z", wear_edge=0.84)
            acc.add_bmesh("surface:spar/dark", bm_x2, "xbrace_b", grain_axis="Z", wear_edge=0.84)
        else:
            bm_x = make_beam(
                (-px, -py - 0.038, 0.14),
                (px, -py - 0.038, 1.62),
                width=0.060,
                depth=0.024,
                bevel=0.0,
                bevel_segs=0,
                up_hint=(0.0, 1.0, 0.0),
            )
            acc.add_bmesh("surface:spar/dark", bm_x, "xbrace_lod2", grain_axis="Z")

        # 4. Forged iron corner tie-bolts/brackets at top & bottom front/back joints (surface:iron)
        bolt_zs = (0.16, 0.64, 1.12, 1.60) if lod == 0 else ((0.16, 1.60) if lod == 1 else (1.60,))
        for zi, bz in enumerate(bolt_zs):
            for si, sx in enumerate((-1, 1)):
                bm_b = make_beveled_box(
                    (0.018, 0.024, 0.024),
                    center=(sx * (px + post_w * 0.5 + 0.005), py, bz - 0.020),
                    bevel=0.0025 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_b, f"bolt_{zi}_{si}", grain_axis="X", wear_edge=0.90)

    solids = [
        solid_box_bl((-px, 0.0, H * 0.5), (post_w * 0.6, D * 0.5, H * 0.5)),
        solid_box_bl((px, 0.0, H * 0.5), (post_w * 0.6, D * 0.5, H * 0.5)),
    ]
    for sz in shelf_zs:
        solids.append(solid_box_bl((0.0, 0.0, sz), (W * 0.5, D * 0.5, 0.025)))

    return export_prop(
        "shelving_rack",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )
