"""Circa-1800 cottage/workshop architectural props:
door_plank, window_shutter, hearth_surround.

Historical references:
- Charles Innocent, The Development of English Building Construction (1916)
- R.J. Brown, English Farmhouses / Cottage Hearths (1982)
- Brian Lavery, The Arming and Fitting of English Ships of War, 1600-1815 (1987)
- Weald & Downland Living Museum vernacular timber framing records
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
    make_extruded_poly,
    make_lathe,
    make_tube,
    solid_box_bl,
)


def build_door_plank(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Ledged-and-braced oak plank cottage door (0.92 x 1.96 x 0.095 m) with forged iron strap hinges & latch."""
    # Blender Z-up: +Y = front face (becomes -Z forward in glTF), -Y = rear ledges & braces, Z = 0..1.96 m
    W = 0.92
    H = 1.96
    plank_t = 0.036

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.005, 0.003, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.003, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Five vertical V-jointed chamfered oak planks (LOD0/1; 1 slab on LOD2) (surface:spar)
        if lod < 2:
            n_planks = 5
            pw = (W - 0.012) / n_planks
            for i in range(n_planks):
                px = -W * 0.5 + pw * (i + 0.5) + i * 0.003
                bm_p = make_beveled_box(
                    (pw, plank_t, H),
                    center=(px, 0.0, H * 0.5),
                    bevel=b_hero,
                    bevel_segs=bs_hero,
                )
                acc.add_bmesh("surface:spar", bm_p, f"door_plank_{i}", grain_axis="Z", board_idx=i, wear_edge=0.86)
        else:
            bm_leaf = make_beveled_box((W, plank_t, H), center=(0.0, 0.0, H * 0.5), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar", bm_leaf, "door_leaf_lod2", grain_axis="Z")

        # 2. Rear horizontal ledges + diagonal compression braces on -Y side (surface:spar/dark)
        ledge_y = -(plank_t * 0.5 + 0.016)
        ledge_zs = (0.24, 0.98, 1.72)
        if lod < 2:
            for li, lz in enumerate(ledge_zs):
                bm_l = make_beveled_box(
                    (W - 0.05, 0.032, 0.138),
                    center=(0.0, ledge_y, lz),
                    bevel=b_hero,
                    bevel_segs=bs_hero,
                )
                acc.add_bmesh("surface:spar/dark", bm_l, f"ledge_{li}", grain_axis="X", wear_edge=0.84)

            # Diagonal braces rising from hinge side (-X) to latch side (+X) on rear (-Y) face
            for bi, (z0, z1) in enumerate(((0.31, 0.91), (1.05, 1.65))):
                bm_br = make_beam(
                    (-W * 0.38, ledge_y, z0),
                    (W * 0.38, ledge_y, z1),
                    width=0.105,
                    depth=0.030,
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                    up_hint=(0.0, 1.0, 0.0),
                )
                acc.add_bmesh("surface:spar/dark", bm_br, f"brace_{bi}", grain_axis="Z", wear_edge=0.84)
        else:
            for li, lz in enumerate((0.24, 1.72)):
                bm_l = make_beveled_box(
                    (W - 0.06, 0.032, 0.14),
                    center=(0.0, ledge_y, lz),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:spar/dark", bm_l, f"ledge_lod2_{li}", grain_axis="X")

        # 3. Front forged iron strap hinges with knuckle eyes & spear tips on +Y side (surface:iron)
        strap_y = plank_t * 0.5 + 0.0055
        hinge_zs = (0.28, 1.68)
        for hi, hz in enumerate(hinge_zs):
            if lod < 2:
                # Tapered spear-tip strap outline in (x, z) extruded in Y
                strap_pts = [
                    (-W * 0.50, hz - 0.028),
                    (0.10, hz - 0.017),
                    (0.18, hz - 0.026),
                    (0.24, hz),
                    (0.18, hz + 0.026),
                    (0.10, hz + 0.017),
                    (-W * 0.50, hz + 0.028),
                ]
                rot_xz = Matrix.Rotation(math.pi / 2.0, 4, "X")
                trans = Matrix.Translation((0.0, strap_y, 0.0)) @ rot_xz
                bm_st = make_extruded_poly(
                    strap_pts, -0.0055, 0.0055, bevel=0.002 if lod == 0 else 0.0, bevel_segs=1 if lod == 0 else 0, transform=trans
                )
                acc.add_bmesh("surface:iron", bm_st, f"strap_hinge_{hi}", grain_axis="X", wear_edge=0.92)

                # Cylindrical forged hinge knuckle barrel & pintle pin at x = -W/2
                bm_kn = make_lathe(
                    [(hz - 0.036, 0.012), (hz - 0.032, 0.016), (hz + 0.032, 0.016), (hz + 0.036, 0.012)],
                    segments=10 if lod == 0 else 6,
                    center=(-W * 0.50 - 0.008, strap_y + 0.004, 0.0),
                    axis="Z",
                )
                acc.add_bmesh("surface:iron", bm_kn, f"knuckle_{hi}", grain_axis="Z", preserve_uv0=True)

                if lod == 0:
                    # Wrought nail/bolt heads along strap
                    for ri, rx in enumerate((-0.34, -0.18, -0.02, 0.14)):
                        bm_rv = make_beveled_box(
                            (0.014, 0.008, 0.014),
                            center=(rx, strap_y + 0.007, hz),
                            bevel=0.002,
                            bevel_segs=1,
                        )
                        acc.add_bmesh("surface:iron", bm_rv, f"rivet_{hi}_{ri}", grain_axis="Y")
            else:
                bm_st = make_beveled_box(
                    (0.70, 0.012, 0.052),
                    center=(-0.11, strap_y, hz),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:iron", bm_st, f"strap_lod2_{hi}", grain_axis="X")

        # 4. Forged iron Suffolk thumb-latch & curved D-grip handle at x = +0.34, z = 0.98 (surface:iron)
        lx, lz = 0.34, 0.98
        if lod < 2:
            bm_bp = make_beveled_box(
                (0.048, 0.009, 0.23),
                center=(lx, strap_y, lz),
                bevel=0.002 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            acc.add_bmesh("surface:iron", bm_bp, "latch_plate", grain_axis="Z")

            handle_pts = [
                (lx, strap_y + 0.003, lz - 0.085),
                (lx, strap_y + 0.036, lz - 0.068),
                (lx, strap_y + 0.048, lz - 0.025),
                (lx, strap_y + 0.048, lz + 0.025),
                (lx, strap_y + 0.036, lz + 0.068),
                (lx, strap_y + 0.003, lz + 0.085),
            ]
            bm_hdl = make_tube(handle_pts, 0.0085, radial_segs=7 if lod == 0 else 5, closed=False, cap_style="round")
            acc.add_bmesh("surface:iron", bm_hdl, "latch_handle", grain_axis="Z", preserve_uv0=True, wear_edge=0.92)

            if lod == 0:
                # Thumb press lever + rear iron fall-bar
                bm_th = make_beveled_box(
                    (0.024, 0.052, 0.012),
                    center=(lx, strap_y + 0.024, lz + 0.058),
                    bevel=0.002,
                    bevel_segs=1,
                    rot_euler=(math.radians(-18.0), 0.0, 0.0),
                )
                acc.add_bmesh("surface:iron", bm_th, "thumb_lever", grain_axis="Y")

                bm_bar = make_beveled_box(
                    (0.24, 0.012, 0.022),
                    center=(lx - 0.04, ledge_y - 0.020, lz + 0.015),
                    bevel=0.002,
                    bevel_segs=1,
                )
                acc.add_bmesh("surface:iron", bm_bar, "rear_latch_bar", grain_axis="X")

    solids = [
        solid_box_bl((0.0, 0.0, H * 0.5), (W * 0.5, plank_t * 0.55, H * 0.5)),
        solid_box_bl((0.0, -(plank_t * 0.5 + 0.016), H * 0.5), (W * 0.47, 0.018, H * 0.44)),
    ]

    return export_prop(
        "door_plank",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_window_shutter(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Framed mullioned 6-light cottage window (1.16 x 1.24 m frame) with hinged coastal sage shutters & sill."""
    # Blender Z-up: +Y = exterior front (shutters & projecting sill), Z = 0 at underside of sill
    FW = 1.16
    FH = 1.24
    sill_h = 0.068
    head_h = 0.072
    jamb_w = 0.074
    frame_d = 0.145
    open_w = FW - 2.0 * jamb_w
    open_h = FH - sill_h - head_h
    open_zc = sill_h + open_h * 0.5
    sh_h = open_h + 0.01

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_hero = [0.005, 0.003, 0.0][lod]
        bs_hero = [1, 1, 0][lod]
        b_sub = [0.003, 0.0, 0.0][lod]
        bs_sub = [1, 0, 0][lod]

        # 1. Heavy oak window frame: projecting sill, head lintel, left & right jambs (surface:spar)
        bm_sill = make_beveled_box(
            (FW + 0.10, frame_d + 0.065, sill_h),
            center=(0.0, 0.025, sill_h * 0.5),
            bevel=b_hero,
            bevel_segs=bs_hero,
        )
        acc.add_bmesh("surface:spar", bm_sill, "window_sill", grain_axis="X", wear_edge=0.88)

        bm_head = make_beveled_box(
            (FW + 0.08, frame_d + 0.025, head_h),
            center=(0.0, 0.008, FH - head_h * 0.5),
            bevel=b_hero,
            bevel_segs=bs_hero,
        )
        acc.add_bmesh("surface:spar", bm_head, "window_head", grain_axis="X", wear_edge=0.84)

        for ji, sx in enumerate((-1, 1)):
            bm_j = make_beveled_box(
                (jamb_w, frame_d, open_h + 0.008),
                center=(sx * (FW * 0.5 - jamb_w * 0.5), 0.0, open_zc),
                bevel=b_hero,
                bevel_segs=bs_hero,
            )
            acc.add_bmesh("surface:spar", bm_j, f"jamb_{ji}", grain_axis="Z", board_idx=ji, wear_edge=0.84)

        # 2. Inner casement sash rails, central vertical mullion & 2 horizontal glazing transoms (surface:spar/dark)
        sash_y = -0.010
        bm_mull = make_beveled_box(
            (0.044, 0.054, open_h),
            center=(0.0, sash_y, open_zc),
            bevel=b_sub,
            bevel_segs=bs_sub,
        )
        acc.add_bmesh("surface:spar/dark", bm_mull, "center_mullion", grain_axis="Z", wear_edge=0.86)

        if lod < 2:
            # Two horizontal transoms creating 6 crisp cottage panes (2 x 3)
            for ti, frac in enumerate((1.0 / 3.0, 2.0 / 3.0)):
                tz = sill_h + open_h * frac
                bm_tr = make_beveled_box(
                    (open_w, 0.040, 0.032),
                    center=(0.0, sash_y, tz),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:spar/dark", bm_tr, f"transom_{ti}", grain_axis="X")
            # Inner casement stile border frame
            for si, sx in enumerate((-1, 1)):
                bm_st = make_beveled_box(
                    (0.034, 0.046, open_h),
                    center=(sx * (open_w * 0.5 - 0.017), sash_y, open_zc),
                    bevel=b_sub,
                    bevel_segs=bs_sub,
                )
                acc.add_bmesh("surface:spar/dark", bm_st, f"sash_stile_{si}", grain_axis="Z")
        else:
            bm_tr = make_beveled_box((open_w, 0.040, 0.036), center=(0.0, sash_y, open_zc), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:spar/dark", bm_tr, "transom_lod2", grain_axis="X")

        # 3. Solid 10 mm thick crown-glass glazing panes (surface:iron/glass) — zero paper-thin faces!
        if lod == 0:
            pane_w = (open_w - 0.105) * 0.5
            pane_h = (open_h - 0.068) / 3.0
            for ci, sx in enumerate((-1, 1)):
                px = sx * (0.022 + pane_w * 0.5 + 0.002)
                for ri in range(3):
                    pz = sill_h + (ri + 0.5) * (open_h / 3.0)
                    bm_g = make_beveled_box(
                        (pane_w, 0.010, pane_h),
                        center=(px, sash_y - 0.002, pz),
                        bevel=0.002,
                        bevel_segs=1,
                    )
                    acc.add_bmesh("surface:iron/glass", bm_g, f"pane_{ci}_{ri}", grain_axis="Z", wear_flat=0.50, wear_edge=0.58)
        else:
            bm_g = make_beveled_box(
                (open_w - 0.02, 0.012, open_h - 0.02),
                center=(0.0, sash_y - 0.002, open_zc),
                bevel=0.0,
                bevel_segs=0,
            )
            acc.add_bmesh("surface:iron/glass", bm_g, "glazing_slab", grain_axis="Z")

        # 4. Twin hinged wooden exterior shutters swung open at inviting asymmetric angles (surface:painted/shutter)
        sh_w = open_w * 0.50 + 0.02
        sh_h = open_h + 0.01
        sh_t = 0.030
        hinge_y = frame_d * 0.5 + 0.010

        # Left shutter hinged at (-FW/2 + jamb_w*0.45), swings forward (+Y) and outward (-X) +142 deg;
        # Right shutter swings forward (+Y) and outward (+X) -134 deg, exposing front iron strap hinges.
        shutter_specs = [
            (-1, -(FW * 0.5 - jamb_w * 0.45), math.radians(142.0)),
            (1, (FW * 0.5 - jamb_w * 0.45), math.radians(-134.0)),
        ]
        for side_i, (sx, hx, open_ang) in enumerate(shutter_specs):
            # Build shutter in local coordinates with hinge at x = 0, extending toward -sx * sh_w (closed = inward)
            pivot = Matrix.Translation((hx, hinge_y, open_zc)) @ Matrix.Rotation(open_ang, 4, "Z")

            if lod < 2:
                n_pl = 3
                pw = (sh_w - 0.006) / n_pl
                for pi in range(n_pl):
                    local_x = -sx * ((pi + 0.5) * pw + pi * 0.003 + 0.006)
                    bm_sp = make_beveled_box((pw, sh_t, sh_h), center=(local_x, 0.0, 0.0), bevel=b_sub, bevel_segs=bs_sub)
                    bm_sp.transform(pivot)
                    acc.add_bmesh(
                        "surface:painted/shutter",
                        bm_sp,
                        f"shutter_{side_i}_plank_{pi}",
                        grain_axis="Z",
                        board_idx=side_i * 3 + pi,
                        wear_edge=0.86,
                    )
                # Horizontal top & bottom shutter battens on inner face
                for bi, bz in enumerate((-sh_h * 0.34, sh_h * 0.34)):
                    bm_bt = make_beveled_box(
                        (sh_w - 0.03, 0.022, 0.088),
                        center=(-sx * (sh_w * 0.5 + 0.005), -sh_t * 0.5 - 0.010, bz),
                        bevel=b_sub,
                        bevel_segs=bs_sub,
                    )
                    bm_bt.transform(pivot)
                    acc.add_bmesh("surface:painted/shutter", bm_bt, f"shutter_{side_i}_batten_{bi}", grain_axis="X")
            else:
                bm_sh = make_beveled_box((sh_w, sh_t, sh_h), center=(-sx * (sh_w * 0.5 + 0.005), 0.0, 0.0), bevel=0.0, bevel_segs=0)
                bm_sh.transform(pivot)
                acc.add_bmesh("surface:painted/shutter", bm_sh, f"shutter_lod2_{side_i}", grain_axis="Z")

            # 5. Forged iron strap hinges on each shutter (surface:iron)
            h_zs = (-sh_h * 0.34, sh_h * 0.34) if lod < 2 else (sh_h * 0.34,)
            for hi, hz in enumerate(h_zs):
                bm_hs = make_beveled_box(
                    (sh_w * 0.62, 0.010, 0.036),
                    center=(-sx * (sh_w * 0.31 + 0.008), sh_t * 0.5 + 0.004, hz),
                    bevel=0.002 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                bm_hs.transform(pivot)
                acc.add_bmesh("surface:iron", bm_hs, f"sh_hinge_{side_i}_{hi}", grain_axis="X", wear_edge=0.92)
                if lod == 0:
                    bm_pin = make_lathe(
                        [(hz - 0.024, 0.009), (hz + 0.024, 0.009)],
                        segments=8,
                        center=(hx, hinge_y, open_zc),
                        axis="Z",
                    )
                    acc.add_bmesh("surface:iron", bm_pin, f"sh_pin_{side_i}_{hi}", grain_axis="Z", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, 0.01, FH * 0.5), (FW * 0.52, frame_d * 0.65, FH * 0.5)),
        solid_box_bl((-0.78, 0.24, open_zc), (0.22, 0.18, sh_h * 0.5)),
        solid_box_bl((0.76, 0.26, open_zc), (0.20, 0.20, sh_h * 0.5)),
    ]

    return export_prop(
        "window_shutter",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )


def build_hearth_surround(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Dressed stone cottage fireplace surround (1.76 x 1.48 x 0.62 m) with oak lintel beam & iron pot-crane."""
    # Blender Z-up: +Y = open firebox front, -Y = solid stone fireback, Z = 0..1.48 m
    W = 1.68
    H = 1.48
    D = 0.56
    hearth_h = 0.072
    jamb_w = 0.34
    jamb_h = 1.04
    jamb_cx = W * 0.5 - jamb_w * 0.5
    open_w = W - 2.0 * jamb_w
    lintel_z0 = hearth_h + jamb_h  # 1.112 m
    lintel_h = 0.210               # 1.112 .. 1.322 m
    mantel_h = 0.054               # 1.322 .. 1.376 m

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        b_stone = [0.008, 0.005, 0.0][lod]
        bs_stone = [1, 1, 0][lod]
        b_wood = [0.007, 0.004, 0.0][lod]
        bs_wood = [1, 1, 0][lod]

        # 1. Dressed stone hearth slab (3 individual flagstones on LOD0, 1 on LOD1/2) (surface:deck/stone)
        if lod == 0:
            fw = 1.74 / 3.0 - 0.004
            for i in range(3):
                fx = -1.74 * 0.5 + (i + 0.5) * (1.74 / 3.0)
                bm_fl = make_beveled_box(
                    (fw, D + 0.08, hearth_h),
                    center=(fx, 0.03, hearth_h * 0.5),
                    bevel=b_stone,
                    bevel_segs=bs_stone,
                )
                acc.add_bmesh("surface:deck/stone", bm_fl, f"hearth_slab_{i}", grain_axis="X", board_idx=i, wear_edge=0.84)
        else:
            bm_fl = make_beveled_box(
                (1.74, D + 0.08, hearth_h),
                center=(0.0, 0.03, hearth_h * 0.5),
                bevel=b_stone,
                bevel_segs=bs_stone,
            )
            acc.add_bmesh("surface:deck/stone", bm_fl, "hearth_slab", grain_axis="X")

        # 2. Left & right coursed dressed-stone ashlar jamb piers (5 alternating quoin courses on LOD0) (surface:deck/stone)
        jamb_cx = W * 0.5 - jamb_w * 0.5
        if lod == 0:
            n_courses = 5
            ch = jamb_h / n_courses
            for side_i, sx in enumerate((-1, 1)):
                for ci in range(n_courses):
                    cz = hearth_h + (ci + 0.5) * ch
                    # Alternate two blocks per course (front quoin + rear stretcher) with mortar reveal
                    split_y = 0.04 if (ci + side_i) % 2 == 0 else -0.05
                    d_front = (D * 0.5 - 0.02) - split_y
                    d_back = split_y - (-D * 0.5)
                    bm_bf = make_beveled_box(
                        (jamb_w - 0.004, d_front - 0.005, ch - 0.005),
                        center=(sx * jamb_cx, split_y + d_front * 0.5, cz),
                        bevel=b_stone,
                        bevel_segs=bs_stone,
                    )
                    bm_bb = make_beveled_box(
                        (jamb_w - 0.004, d_back - 0.005, ch - 0.005),
                        center=(sx * jamb_cx, -D * 0.5 + d_back * 0.5, cz),
                        bevel=b_stone,
                        bevel_segs=bs_stone,
                    )
                    acc.add_bmesh("surface:deck/stone", bm_bf, f"jamb_{side_i}_c{ci}_f", grain_axis="X", board_idx=ci)
                    acc.add_bmesh("surface:deck/stone", bm_bb, f"jamb_{side_i}_c{ci}_b", grain_axis="Y", board_idx=ci + 2)
        else:
            for side_i, sx in enumerate((-1, 1)):
                bm_jp = make_beveled_box(
                    (jamb_w, D - 0.02, jamb_h),
                    center=(sx * jamb_cx, -0.01, hearth_h + jamb_h * 0.5),
                    bevel=b_stone,
                    bevel_segs=bs_stone,
                )
                acc.add_bmesh("surface:deck/stone", bm_jp, f"jamb_pier_{side_i}", grain_axis="Z", board_idx=side_i)

        # Upper dressed stone chimney breast frieze course above mantel (z = 1.376..1.48 m)
        frieze_h = H - (lintel_z0 + lintel_h + mantel_h)
        if lod == 0:
            n_f = 4
            fw = W / n_f - 0.005
            for fi in range(n_f):
                fx = -W * 0.5 + (fi + 0.5) * (W / n_f)
                bm_fr = make_beveled_box(
                    (fw, D - 0.04, frieze_h),
                    center=(fx, -0.02, H - frieze_h * 0.5),
                    bevel=b_stone,
                    bevel_segs=bs_stone,
                )
                acc.add_bmesh("surface:deck/stone", bm_fr, f"frieze_{fi}", grain_axis="X", board_idx=fi)
        elif lod == 1:
            bm_fr = make_beveled_box(
                (W, D - 0.04, frieze_h),
                center=(0.0, -0.02, H - frieze_h * 0.5),
                bevel=b_stone,
                bevel_segs=bs_stone,
            )
            acc.add_bmesh("surface:deck/stone", bm_fr, "frieze_lod1", grain_axis="X")

        # 3. Soot-darkened recessed stone fireback & splayed inner cheeks + hearth firebed (surface:deck/soot)
        open_w = W - 2.0 * jamb_w
        bm_back = make_beveled_box(
            (open_w + 0.14, 0.095, jamb_h + lintel_h * 0.4),
            center=(0.0, -D * 0.5 + 0.048, hearth_h + (jamb_h + lintel_h * 0.4) * 0.5),
            bevel=b_stone * 0.6,
            bevel_segs=bs_stone,
        )
        acc.add_bmesh("surface:deck/soot", bm_back, "fireback_wall", grain_axis="X", wear_flat=0.40, wear_crevice=0.25)

        if lod < 2:
            # Soot-darkened firebed flagstones inside firebox
            bm_bed = make_beveled_box(
                (open_w + 0.02, D - 0.16, 0.024),
                center=(0.0, -0.02, hearth_h + 0.010),
                bevel=0.004 if lod == 0 else 0.0,
                bevel_segs=1 if lod == 0 else 0,
            )
            acc.add_bmesh("surface:deck/soot", bm_bed, "firebed", grain_axis="X", wear_flat=0.35)

            # Splayed inner stone fire-cheek liners angling firebox heat into room
            for ci, sx in enumerate((-1, 1)):
                bm_chk = make_beveled_box(
                    (0.068, D - 0.14, jamb_h - 0.01),
                    center=(sx * (open_w * 0.5 - 0.055), -0.02, hearth_h + jamb_h * 0.5),
                    bevel=0.005 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                    rot_euler=(0.0, 0.0, sx * math.radians(11.0)),
                )
                acc.add_bmesh("surface:deck/soot", bm_chk, f"splayed_cheek_{ci}", grain_axis="Z")

        # 4. Massive rough-hewn dark oak bressummer lintel beam (surface:spar/dark) + oak mantel shelf (surface:spar)
        bm_lin = make_beveled_box(
            (W + 0.06, 0.24, lintel_h),
            center=(0.0, D * 0.5 - 0.12, lintel_z0 + lintel_h * 0.5),
            bevel=b_wood,
            bevel_segs=bs_wood,
        )
        acc.add_bmesh("surface:spar/dark", bm_lin, "oak_lintel", grain_axis="X", wear_edge=0.88)

        # Stone lintel backing slab behind oak beam (LOD0/1)
        if lod < 2:
            bm_lb = make_beveled_box(
                (W, D - 0.24, lintel_h),
                center=(0.0, -0.12, lintel_z0 + lintel_h * 0.5),
                bevel=b_stone * 0.5,
                bevel_segs=bs_stone,
            )
            acc.add_bmesh("surface:deck/stone", bm_lb, "lintel_backing", grain_axis="X")

        bm_man = make_beveled_box(
            (W + 0.14, 0.30, mantel_h),
            center=(0.0, D * 0.5 - 0.11, lintel_z0 + lintel_h + mantel_h * 0.5),
            bevel=b_wood,
            bevel_segs=bs_wood,
        )
        acc.add_bmesh("surface:spar", bm_man, "oak_mantel", grain_axis="X", wear_edge=0.90)

        # 5. Swinging forged iron hearth pot-crane + hanging trammel S-hook inside firebox (surface:iron)
        # Pivot mounted to left firebox cheek at x = -0.43, y = -0.06, swinging slightly outward toward +Y
        piv_x, piv_y = -0.41, -0.08
        crane_yaw = math.radians(16.0)
        dx, dy = math.cos(crane_yaw), math.sin(crane_yaw)
        jib_len = 0.52
        z_bot, z_top = hearth_h + 0.36, hearth_h + 0.86

        r_bar = 0.011
        r_segs = [7, 5, 4][lod]
        # Vertical pivot post + horizontal jib arm
        bm_piv = make_tube([(piv_x, piv_y, z_bot), (piv_x, piv_y, z_top + 0.02)], r_bar, radial_segs=r_segs)
        acc.add_bmesh("surface:iron", bm_piv, "crane_post", grain_axis="Z", preserve_uv0=True)

        p_jib0 = (piv_x, piv_y, z_top)
        p_jib1 = (piv_x + dx * jib_len, piv_y + dy * jib_len, z_top)
        bm_jib = make_tube([p_jib0, p_jib1], r_bar * 0.95, radial_segs=r_segs)
        acc.add_bmesh("surface:iron", bm_jib, "crane_jib", grain_axis="X", preserve_uv0=True, wear_edge=0.92)

        if lod < 2:
            # Curved diagonal forged brace strut supporting jib arm
            p_br0 = (piv_x, piv_y, z_bot + 0.06)
            p_br_mid = (piv_x + dx * jib_len * 0.42, piv_y + dy * jib_len * 0.42, z_bot + 0.30)
            p_br1 = (piv_x + dx * jib_len * 0.72, piv_y + dy * jib_len * 0.72, z_top)
            bm_cb = make_tube([p_br0, p_br_mid, p_br1], r_bar * 0.80, radial_segs=r_segs)
            acc.add_bmesh("surface:iron", bm_cb, "crane_brace", grain_axis="Z", preserve_uv0=True)

            # Wall pintle brackets anchoring pivot post to left stone jamb
            for pti, pz in enumerate((z_bot + 0.03, z_top - 0.03)):
                bm_pt = make_beveled_box(
                    (0.085, 0.026, 0.024),
                    center=(piv_x - 0.035, piv_y, pz),
                    bevel=0.002 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                )
                acc.add_bmesh("surface:iron", bm_pt, f"crane_pintle_{pti}", grain_axis="X")

            # Hanging iron kettle trammel hook suspended at 65% along jib arm
            hx = piv_x + dx * jib_len * 0.65
            hy = piv_y + dy * jib_len * 0.65
            hook_pts = [
                (hx - dx * 0.015, hy - dy * 0.015, z_top + 0.016),
                (hx + dx * 0.015, hy + dy * 0.015, z_top + 0.012),
                (hx, hy, z_top - 0.03),
                (hx, hy, z_top - 0.25),
                (hx - dx * 0.028, hy - dy * 0.028, z_top - 0.30),
                (hx + dx * 0.026, hy + dy * 0.026, z_top - 0.31),
                (hx + dx * 0.040, hy + dy * 0.040, z_top - 0.26),
            ]
            bm_hk = make_tube(hook_pts, 0.007, radial_segs=6 if lod == 0 else 4, closed=False, cap_style="round")
            acc.add_bmesh("surface:iron", bm_hk, "trammel_hook", grain_axis="Z", preserve_uv0=True, wear_edge=0.92)

    # 5 convex boxes leaving the firebox opening hollow/recessed in physics
    solids = [
        solid_box_bl((0.0, 0.03, hearth_h * 0.5), (0.87, (D + 0.08) * 0.5, hearth_h * 0.5)),
        solid_box_bl((-jamb_cx, -0.01, hearth_h + jamb_h * 0.5), (jamb_w * 0.5, (D - 0.02) * 0.5, jamb_h * 0.5)),
        solid_box_bl((jamb_cx, -0.01, hearth_h + jamb_h * 0.5), (jamb_w * 0.5, (D - 0.02) * 0.5, jamb_h * 0.5)),
        solid_box_bl((0.0, -D * 0.5 + 0.048, hearth_h + jamb_h * 0.5), (open_w * 0.5, 0.048, jamb_h * 0.5)),
        solid_box_bl((0.0, 0.01, lintel_z0 + (H - lintel_z0) * 0.5), (W * 0.53, D * 0.5, (H - lintel_z0) * 0.5)),
    ]

    return export_prop(
        "hearth_surround",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.38, 0.14, 0.0),
        recipes_dir=recipes_dir,
    )
