"""Harbor & Village procedural props (3 kept assets from coastal & village sets).

1. lobster_creel    -- Circa-1800 East Coast D-arch slatted wooden lobster/crab creel
                       (Ref: E. J. March, *Inshore Craft of Britain*, 1970; Scottish Fisheries Museum).
2. pier_piling_bent -- 18th-19th c. British timber jetty & wharf piling bent
                       (Ref: Maritime Archaeology Trust, 8-ft pile bay, tarred tidal zone, iron straps).
3. village_signpost -- 18th-19th c. Turnpike & Parish timber fingerpost on dressed stone plinth
                       (Ref: Historic England parish fingerposts).
"""

from __future__ import annotations

import math
from pathlib import Path

from common import (
    PartAccumulator,
    export_prop,
    make_beam,
    make_beveled_box,
    make_cylinder_between,
    make_hollow_ring,
    make_lathe,
    make_tube,
    solid_box_bl,
    solid_hull_bl,
)


def build_lobster_creel(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Circa-1800 East Coast D-arch slatted wooden lobster/crab creel (0.76 x 0.43 x 0.48 m)."""
    L = 0.76
    W = 0.48
    H = 0.38
    base_z = 0.032

    def arch_pt(x_val: float, theta: float, r_scale: float = 1.0) -> tuple[float, float, float]:
        ry = (0.5 * W - 0.024) * r_scale
        rz = (H - base_z - 0.016) * r_scale
        return (x_val, math.cos(theta) * ry, base_z + math.sin(theta) * rz)

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev = 0.005 if lod == 0 else (0.004 if lod == 1 else 0.0)
        segs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # 1. Heavy beveled oak perimeter base rails (surface:spar)
        if lod < 2:
            for si, sy in enumerate((-0.5 * W + 0.028, 0.5 * W - 0.028)):
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((L, 0.056, base_z), center=(0.0, sy, 0.5 * base_z), bevel=bev, bevel_segs=segs),
                    f"base_rail_y_{si}",
                    grain_axis="X",
                    wear_edge=0.82,
                )
            for si, sx in enumerate((-0.5 * L + 0.028, 0.5 * L - 0.028)):
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.056, W - 0.09, base_z), center=(sx, 0.0, 0.5 * base_z), bevel=bev, bevel_segs=segs),
                    f"base_rail_x_{si}",
                    grain_axis="Y",
                    wear_edge=0.82,
                )
        else:
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((L, W, base_z), center=(0.0, 0.0, 0.5 * base_z), bevel=0.0, bevel_segs=0),
                "base_frame_lod2",
                grain_axis="X",
            )

        # 2. Slatted timber base floor (surface:deck) & real slate ballast stones (surface:slate)
        if lod < 2:
            n_floor = 5 if lod == 0 else 3
            for k in range(n_floor):
                fy = -0.15 + (0.30 * k) / max(1, n_floor - 1)
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box(
                        (L - 0.06, 0.044, 0.016),
                        center=(0.0, fy, base_z + 0.008),
                        bevel=0.003 if lod == 0 else 0.0,
                        bevel_segs=1 if lod == 0 else 0,
                    ),
                    f"floor_slat_{k}",
                    grain_axis="X",
                    wear_edge=0.85,
                    board_idx=k,
                )
            for bi, sx in enumerate((-0.18, 0.18)):
                acc.add_bmesh(
                    "surface:slate",
                    make_beveled_box(
                        (0.12, 0.24, 0.032),
                        center=(sx, 0.0, base_z + 0.026),
                        bevel=0.006 if lod == 0 else 0.004,
                        bevel_segs=2 if lod == 0 else 1,
                    ),
                    f"ballast_{bi}",
                    grain_axis="X",
                    wear_edge=0.86,
                )
        else:
            acc.add_bmesh(
                "surface:slate",
                make_beveled_box((0.40, 0.24, 0.032), center=(0.0, 0.0, base_z + 0.026), bevel=0.0, bevel_segs=0),
                "ballast_lod2",
                grain_axis="X",
            )

        # 3. Steamed-oak arched bows (surface:spar)
        bow_xs = (-0.5 * L + 0.034, 0.0, 0.5 * L - 0.034) if lod < 2 else (-0.5 * L + 0.034, 0.5 * L - 0.034)
        n_arc = 10 if lod == 0 else (6 if lod == 1 else 4)
        for bi, bx in enumerate(bow_xs):
            pts = [arch_pt(bx, math.pi * k / n_arc) for k in range(n_arc + 1)]
            acc.add_bmesh(
                "surface:spar",
                make_tube(
                    pts,
                    radius=0.014 if lod < 2 else 0.018,
                    radial_segs=6 if lod == 0 else 4,
                    closed=False,
                    cap_style="round" if lod == 0 else "flat",
                ),
                f"bow_{bi}",
                grain_axis="Y",
                preserve_uv0=True,
                wear_edge=0.72,
            )

        # 4. Longitudinal beveled wooden laths spanning across the bows (surface:deck)
        n_slats = 9 if lod == 0 else (5 if lod == 1 else 3)
        for k in range(n_slats):
            th = math.pi * (k + 0.5) / n_slats
            _, py, pz = arch_pt(0.0, th, r_scale=1.02)
            rot_x = th - 0.5 * math.pi
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box(
                    (L - 0.02, 0.034 if lod < 2 else 0.064, 0.014 if lod < 2 else 0.018),
                    center=(0.0, py, pz),
                    rot_euler=(rot_x, 0.0, 0.0),
                    bevel=0.003 if lod == 0 else 0.0,
                    bevel_segs=1 if lod == 0 else 0,
                ),
                f"lath_{k}",
                grain_axis="X",
                wear_edge=0.76,
                board_idx=k,
            )

        # 5. Woven rope end-rings, twin recessed funnel throats & top hauling bridle (surface:rope)
        if lod < 2:
            for si, sx in enumerate((-1.0, 1.0)):
                for ring_step, (dx_in, r_f) in enumerate(((0.035, 0.135), (0.145, 0.072))):
                    if lod == 1 and ring_step == 0:
                        continue
                    rx_pos = sx * (0.5 * L - dx_in)
                    n_ring = 10 if lod == 0 else 6
                    ring_pts = [
                        (
                            rx_pos,
                            math.cos(2.0 * math.pi * j / n_ring) * r_f,
                            base_z + 0.145 + math.sin(2.0 * math.pi * j / n_ring) * r_f * 0.85,
                        )
                        for j in range(n_ring)
                    ]
                    acc.add_bmesh(
                        "surface:rope",
                        make_tube(
                            ring_pts,
                            radius=0.009,
                            radial_segs=6 if lod == 0 else 4,
                            closed=True,
                            twist_lobes=3 if lod == 0 else 0,
                            twist_amp=0.10,
                            twist_pitch=0.04,
                        ),
                        f"throat_ring_{si}_{ring_step}",
                        grain_axis="Z",
                        preserve_uv0=True,
                    )
                if lod == 0:
                    for gi, ang in enumerate((0.3, 1.3, 1.9, 2.8)):
                        p_out = arch_pt(sx * (0.5 * L - 0.034), ang, r_scale=0.96)
                        p_in = (sx * (0.5 * L - 0.145), math.cos(ang) * 0.070, base_z + 0.145 + math.sin(ang) * 0.060)
                        acc.add_bmesh(
                            "surface:rope",
                            make_cylinder_between(p_out, p_in, 0.007, 0.007, segments=5, bevel_end=True),
                            f"throat_guy_{si}_{gi}",
                            grain_axis="X",
                            preserve_uv0=True,
                        )

            bridle_pts = [
                (-0.34, 0.0, H - 0.01),
                (-0.18, 0.05, H + 0.025),
                (0.0, 0.0, H + 0.042),
                (0.18, -0.05, H + 0.025),
                (0.34, 0.0, H - 0.01),
            ]
            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    bridle_pts,
                    radius=0.010,
                    radial_segs=6 if lod == 0 else 4,
                    closed=False,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.10,
                    twist_pitch=0.045,
                    cap_style="round" if lod == 0 else "flat",
                ),
                "hauling_bridle",
                grain_axis="X",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:rope",
                make_beveled_box((0.64, 0.024, 0.022), center=(0.0, 0.0, H + 0.015), bevel=0.0, bevel_segs=0),
                "hauling_bridle_lod2",
                grain_axis="X",
            )

    hull_pts = []
    for sx in (-0.5 * L, 0.5 * L):
        hull_pts.append((sx, -0.5 * W, 0.0))
        hull_pts.append((sx, 0.5 * W, 0.0))
        for th in (0.35, 1.05, math.pi * 0.5, math.pi - 1.05, math.pi - 0.35):
            hull_pts.append(arch_pt(sx, th, r_scale=1.04))
    solids = [solid_hull_bl(hull_pts)]

    return export_prop(
        "lobster_creel",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.30, 0.10, 0.0),
        recipes_dir=recipes_dir,
    )


def build_pier_piling_bent(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """18th-19th c. British timber jetty & wharf piling bent (2.64 x 2.49 x 0.56 m)."""
    pile_x = 0.96
    pile_h = 2.18
    cap_z = 2.28

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        sides = 14 if lod == 0 else (8 if lod == 1 else 6)
        bev = 0.010 if lod == 0 else (0.008 if lod == 1 else 0.0)
        segs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # 1. Twin tapered heavy oak pilings (surface:spar), tarred tidal sleeves (surface:tarred),
        #    and forged iron anti-split head hoops (surface:iron)
        for pi, sx in enumerate((-pile_x, pile_x)):
            if lod < 2:
                pile_prof = [
                    (0.0, 0.156),
                    (0.012, 0.162),
                    (pile_h - 0.012, 0.146),
                    (pile_h, 0.138),
                ]
            else:
                pile_prof = [(0.0, 0.162), (pile_h, 0.146)]
            acc.add_bmesh(
                "surface:spar",
                make_lathe(pile_prof, segments=sides, center=(sx, 0.0, 0.0), bevel_caps=(lod == 0)),
                f"pile_{pi}",
                grain_axis="Z",
                preserve_uv0=True,
                wear_edge=0.75,
            )

            # Tarred tidal marine-growth sleeve (0.0 -> 0.92 m)
            if lod < 2:
                tar_prof = [(0.0, 0.164), (0.008, 0.168), (0.912, 0.160), (0.92, 0.152)]
            else:
                tar_prof = [(0.0, 0.168), (0.92, 0.160)]
            acc.add_bmesh(
                "surface:tarred",
                make_lathe(tar_prof, segments=sides, center=(sx, 0.0, 0.0)),
                f"tidal_sleeve_{pi}",
                grain_axis="Z",
                preserve_uv0=True,
                wear_edge=0.90,
            )

            # Forged iron anti-split hoop near pile head
            if lod < 2:
                hoop_z = pile_h - 0.16
                hoop_prof = [
                    (hoop_z, 0.144),
                    (hoop_z + 0.004, 0.156),
                    (hoop_z + 0.056, 0.156),
                    (hoop_z + 0.060, 0.144),
                ]
                acc.add_bmesh(
                    "surface:iron",
                    make_hollow_ring(hoop_prof, segments=sides, center=(sx, 0.0, 0.0)),
                    f"pile_hoop_{pi}",
                    grain_axis="Z",
                    preserve_uv0=True,
                    wear_edge=0.80,
                )

        # 2. Heavy chamfered horizontal wharf cap beam (surface:spar)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box((2.64, 0.30, 0.26), center=(0.0, 0.0, cap_z), bevel=bev, bevel_segs=segs),
            "cap_beam",
            grain_axis="X",
            wear_edge=0.74,
        )

        # 3. Twin transverse deck stringer stubs atop cap beam (surface:deck)
        if lod < 2:
            for si, sx in enumerate((-pile_x, pile_x)):
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box(
                        (0.18, 0.56, 0.14),
                        center=(sx, 0.0, cap_z + 0.14),
                        bevel=0.008 if lod == 0 else 0.006,
                        bevel_segs=segs,
                    ),
                    f"stringer_stub_{si}",
                    grain_axis="Y",
                    board_idx=si,
                )

        # 4. Horizontal mid-girt ledger & crossed diagonal timber X-braces (surface:deck)
        acc.add_bmesh(
            "surface:deck",
            make_beveled_box((2.28, 0.085, 0.18), center=(0.0, -0.175, 1.16), bevel=bev, bevel_segs=segs),
            "mid_girt",
            grain_axis="X",
            wear_edge=0.78,
            board_idx=2,
        )
        acc.add_bmesh(
            "surface:deck",
            make_beam(
                (-pile_x - 0.06, 0.175, 0.42),
                (pile_x + 0.06, 0.175, 2.02),
                width=0.078,
                depth=0.175,
                bevel=bev,
                bevel_segs=segs,
                up_hint=(0.0, 1.0, 0.0),
            ),
            "x_brace_a",
            grain_axis="X",
            wear_edge=0.76,
            board_idx=3,
        )
        acc.add_bmesh(
            "surface:deck",
            make_beam(
                (pile_x + 0.06, -0.175, 0.42),
                (-pile_x - 0.06, -0.175, 2.02),
                width=0.078,
                depth=0.175,
                bevel=bev,
                bevel_segs=segs,
                up_hint=(0.0, 1.0, 0.0),
            ),
            "x_brace_b",
            grain_axis="X",
            wear_edge=0.76,
            board_idx=4,
        )

        # 5. Forged iron cap straps, square washers & through-bolts (surface:iron)
        if lod == 0:
            for pi, sx in enumerate((-pile_x, pile_x)):
                for yi, sy in enumerate((-0.156, 0.156)):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box(
                            (0.065, 0.018, 0.44),
                            center=(sx, sy, 2.08),
                            bevel=0.003,
                            bevel_segs=1,
                        ),
                        f"cap_strap_{pi}_{yi}",
                        grain_axis="Z",
                    )
                for bi, bz in enumerate((0.48, 1.16, 1.96, 2.28)):
                    for yi, sy in enumerate((-0.228, 0.228)):
                        acc.add_bmesh(
                            "surface:iron",
                            make_beveled_box(
                                (0.056, 0.016, 0.056),
                                center=(sx, sy, bz),
                                bevel=0.003,
                                bevel_segs=1,
                            ),
                            f"washer_{pi}_{bi}_{yi}",
                            grain_axis="X",
                        )
                    acc.add_bmesh(
                        "surface:iron",
                        make_cylinder_between((sx, -0.248, bz), (sx, 0.248, bz), 0.014, 0.014, segments=6),
                        f"bolt_{pi}_{bi}",
                        grain_axis="Y",
                        preserve_uv0=True,
                    )
            acc.add_bmesh(
                "surface:iron",
                make_cylinder_between((0.0, -0.23, 1.22), (0.0, 0.23, 1.22), 0.016, 0.016, segments=6),
                "center_brace_bolt",
                grain_axis="Y",
                preserve_uv0=True,
            )
        elif lod == 2:
            # Keep material parity at LOD2 with twin simplified iron cap-strap collars
            for pi, sx in enumerate((-pile_x, pile_x)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box((0.08, 0.34, 0.32), center=(sx, 0.0, 2.12), bevel=0.0, bevel_segs=0),
                    f"cap_strap_lod2_{pi}",
                    grain_axis="Z",
                )

    solids = [
        solid_box_bl((-pile_x, 0.0, pile_h * 0.5), (0.17, 0.17, pile_h * 0.5)),
        solid_box_bl((pile_x, 0.0, pile_h * 0.5), (0.17, 0.17, pile_h * 0.5)),
        solid_box_bl((0.0, 0.0, cap_z + 0.04), (1.32, 0.28, 0.17)),
        solid_box_bl((0.0, 0.0, 1.23), (pile_x + 0.06, 0.22, 0.81)),
    ]

    return export_prop(
        "pier_piling_bent",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.45, 0.16, 0.0),
        recipes_dir=recipes_dir,
    )


def build_village_signpost(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """18th-19th c. Turnpike & Parish timber fingerpost on dressed stone plinth (1.09 x 2.33 x 0.98 m)."""
    post_w = 0.135
    post_h = 2.24

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev = 0.010 if lod == 0 else (0.007 if lod == 1 else 0.0)
        segs = 2 if lod == 0 else (1 if lod == 1 else 0)

        # 1. Dressed stone plinth anchoring post at z = 0.0 (real surface:stone)
        acc.add_bmesh(
            "surface:stone",
            make_beveled_box(
                (0.38, 0.38, 0.17),
                center=(0.0, 0.0, 0.085),
                bevel=0.016 if lod < 2 else 0.0,
                bevel_segs=2 if lod == 0 else (1 if lod == 1 else 0),
            ),
            "stone_plinth",
            grain_axis="Z",
            wear_edge=0.78,
        )

        # 2. Tall square stop-chamfered oak post + cap collar + pyramid finial (surface:spar)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box(
                (post_w, post_w, post_h - 0.15),
                center=(0.0, 0.0, 0.15 + 0.5 * (post_h - 0.15)),
                bevel=bev,
                bevel_segs=segs,
            ),
            "oak_post",
            grain_axis="Z",
            wear_edge=0.70,
        )
        if lod < 2:
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (post_w + 0.036, post_w + 0.036, 0.042),
                    center=(0.0, 0.0, post_h - 0.02),
                    bevel=0.006 if lod == 0 else 0.004,
                    bevel_segs=segs,
                ),
                "post_cap",
                grain_axis="Z",
            )
            finial_prof = [(0.0, post_w * 0.72), (0.014, post_w * 0.72), (0.085, 0.016)]
            acc.add_bmesh(
                "surface:spar",
                make_lathe(
                    finial_prof,
                    segments=4,
                    center=(0.0, 0.0, post_h),
                    rot_euler=(0.0, 0.0, math.pi / 4.0),
                    bevel_caps=(lod == 0),
                ),
                "post_finial",
                grain_axis="Z",
                preserve_uv0=True,
            )

        # 3. Forged iron base anchor straps & through-bolts (surface:iron)
        if lod < 2:
            for si, sx in enumerate((-1.0, 1.0)):
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (0.016, 0.052, 0.42),
                        center=(sx * (0.5 * post_w + 0.010), 0.0, 0.32),
                        bevel=0.003 if lod == 0 else 0.0,
                        bevel_segs=1 if lod == 0 else 0,
                    ),
                    f"base_strap_{si}",
                    grain_axis="Z",
                )
            if lod == 0:
                for bi, bz in enumerate((0.24, 0.42)):
                    acc.add_bmesh(
                        "surface:iron",
                        make_cylinder_between((-0.095, 0.0, bz), (0.095, 0.0, bz), 0.010, 0.010, segments=6),
                        f"base_bolt_{bi}",
                        grain_axis="X",
                        preserve_uv0=True,
                    )
        else:
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((post_w + 0.032, post_w + 0.032, 0.14), center=(0.0, 0.0, 0.26), bevel=0.0, bevel_segs=0),
                "base_collar_lod2",
                grain_axis="Z",
            )

        # 4. Pointed directional fingerboards (surface:painted/cream) with oak moldings & iron collars
        def add_fingerboard(idx: int, z_pos: float, yaw_rad: float, board_len: float) -> None:
            cy_c = math.cos(yaw_rad)
            sy_c = math.sin(yaw_rad)
            mid_r = 0.5 * board_len + 0.04
            acc.add_bmesh(
                "surface:painted/cream",
                make_beveled_box(
                    (board_len, 0.034, 0.165),
                    center=(mid_r * cy_c, mid_r * sy_c, z_pos),
                    rot_euler=(0.0, 0.0, yaw_rad),
                    bevel=0.006 if lod < 2 else 0.0,
                    bevel_segs=segs,
                ),
                f"fingerboard_{idx}",
                grain_axis="X",
                wear_edge=0.65,
            )
            tip_r = board_len + 0.04
            acc.add_bmesh(
                "surface:painted/cream",
                make_beveled_box(
                    (0.118, 0.032, 0.118),
                    center=(tip_r * cy_c, tip_r * sy_c, z_pos),
                    rot_euler=(0.0, math.pi / 4.0, yaw_rad),
                    bevel=0.005 if lod < 2 else 0.0,
                    bevel_segs=segs,
                ),
                f"finger_tip_{idx}",
                grain_axis="X",
                wear_edge=0.65,
            )
            if lod < 2:
                for mi, oz in enumerate((-0.088, 0.088)):
                    acc.add_bmesh(
                        "surface:spar",
                        make_beveled_box(
                            (board_len + 0.02, 0.044, 0.024),
                            center=(mid_r * cy_c, mid_r * sy_c, z_pos + oz),
                            rot_euler=(0.0, 0.0, yaw_rad),
                            bevel=0.004 if lod == 0 else 0.0,
                            bevel_segs=1 if lod == 0 else 0,
                        ),
                        f"finger_trim_{idx}_{mi}",
                        grain_axis="X",
                    )
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (post_w + 0.024, post_w + 0.024, 0.046),
                        center=(0.0, 0.0, z_pos),
                        bevel=0.004 if lod == 0 else 0.0,
                        bevel_segs=1 if lod == 0 else 0,
                    ),
                    f"finger_collar_{idx}",
                    grain_axis="Z",
                )

        add_fingerboard(0, z_pos=2.00, yaw_rad=0.0, board_len=0.74)
        add_fingerboard(1, z_pos=1.78, yaw_rad=math.radians(-105.0), board_len=0.70)

    solids = [
        solid_box_bl((0.0, 0.0, 0.085), (0.19, 0.19, 0.085)),
        solid_box_bl((0.0, 0.0, 1.245), (0.08, 0.08, 1.075)),
        solid_box_bl((0.45, 0.0, 2.00), (0.41, 0.04, 0.10)),
        solid_box_bl((-0.11, -0.43, 1.78), (0.15, 0.39, 0.10)),
    ]

    return export_prop(
        "village_signpost",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.40, 0.14, 0.0),
        recipes_dir=recipes_dir,
    )
