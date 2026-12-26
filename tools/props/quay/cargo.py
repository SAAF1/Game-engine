"""Quay cargo & transport prop generators:
  4. chest    — circa-1800 seaman's battered sea chest with iron straps, lock escutcheon, and rope beckets
  5. sack     — filled burlap/canvas provisions sack, slumped naturally on the ground with tied hemp neck
  6. handcart — two-wheeled wooden quay cargo handcart with spoked wheels, iron tires, and shafts
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy
import bmesh
from mathutils import Matrix, Vector

from .common import (
    PartAccumulator,
    export_prop,
    make_beveled_box,
    make_hollow_ring,
    make_lathe,
    make_lofted_solid,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_wheel_bl,
)


def _rounded_band_profile(z0: float, z1: float, r_in: float, r_out: float, chamfer: float = 0.005) -> list[tuple[float, float]]:
    c = min(chamfer, (z1 - z0) * 0.28, (r_out - r_in) * 0.45)
    return [
        (z0, r_in),
        (z0, r_out - c),
        (z0 + c, r_out),
        (z1 - c, r_out),
        (z1, r_out - c),
        (z1, r_in),
    ]


# ---------------------------------------------------------------------------
# 4. CHEST (Circa-1800 Seaman's Sea Chest)
# ---------------------------------------------------------------------------

def build_chest(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Circa-1800 seaman's dovetailed pine/oak sea chest with iron straps and rope beckets (0.98 x 0.48 x 0.50 m).

    Historical ref: Royal Museums Greenwich (RMG) 18th-century seaman's sea chests & Brian Lavery, Nelson's Navy (1989).
    Battered trapezoidal sides (wider at base so it stays stable on a rolling deck/quay), raised on bottom skids.
    Origin (0, 0, 0) at bottom center of skids (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev_segs = (2, 1, 0)[lod]

        # Two transverse oak bottom skids keeping chest dry above wet quay stones (z = 0..0.032 m)
        for idx, sx in enumerate((-0.34, 0.34)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (0.068, 0.470, 0.032),
                    center=(sx, 0.0, 0.016),
                    bevel=0.005 if lod < 2 else 0.0,
                    bevel_segs=bev_segs,
                ),
                f"skid_{idx}",
                grain_axis="Y",
                board_idx=idx,
            )

        # Battered trapezoidal chest carcase (z = 0.030..0.420 m): base 0.90 x 0.48 m tapering to 0.84 x 0.42 m at top
        if lod == 0:
            # Build rounded/chamfered 8-corner battered rings so every vertical and top/bottom edge is smooth
            c = 0.010
            rings = []
            for z_l, hx, hy in (
                (0.030, 0.444, 0.234),
                (0.038, 0.450, 0.240),
                (0.412, 0.420, 0.210),
                (0.420, 0.414, 0.204),
            ):
                rings.append([
                    (-hx + c, -hy, z_l), (hx - c, -hy, z_l),
                    (hx, -hy + c, z_l), (hx, hy - c, z_l),
                    (hx - c, hy, z_l), (-hx + c, hy, z_l),
                    (-hx, hy - c, z_l), (-hx, -hy + c, z_l),
                ])
            acc.add_bmesh("surface:deck", make_lofted_solid(rings, cap_poles=False), "chest_body", grain_axis="X", board_idx=0)
        else:
            rings = [
                [(-0.450, -0.240, 0.030), (0.450, -0.240, 0.030), (0.450, 0.240, 0.030), (-0.450, 0.240, 0.030)],
                [(-0.420, -0.210, 0.420), (0.420, -0.210, 0.420), (0.420, 0.210, 0.420), (-0.420, 0.210, 0.420)],
            ]
            acc.add_bmesh(
                "surface:deck",
                make_lofted_solid(rings, bevel=0.005 if lod == 1 else 0.0, bevel_segs=bev_segs, cap_poles=False),
                "chest_body",
                grain_axis="X",
                board_idx=0,
            )

        # Overhanging beveled hinged lid (z = 0.418..0.478 m) with slight lip & top crown
        acc.add_bmesh(
            "surface:deck",
            make_beveled_box(
                (0.876, 0.456, 0.056),
                center=(0.0, 0.0, 0.448),
                bevel=0.008 if lod < 2 else 0.0,
                bevel_segs=bev_segs,
            ),
            "chest_lid",
            grain_axis="X",
            board_idx=2,
        )

        # Lid rim molding / battens on LOD0
        if lod == 0:
            for idx, sx in enumerate((-0.425, 0.425)):
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.036, 0.464, 0.060), center=(sx, 0.0, 0.449), bevel=0.006, bevel_segs=2),
                    f"lid_end_cleat_{idx}",
                    grain_axis="Y",
                    board_idx=idx,
                )

        # Forged iron reinforcement straps across lid & down front/back + corner brackets
        for idx, sx in enumerate((-0.27, 0.27)):
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box(
                    (0.038, 0.468, 0.012),
                    center=(sx, 0.0, 0.477),
                    bevel=0.003 if lod < 2 else 0.0,
                    bevel_segs=bev_segs,
                ),
                f"lid_strap_{idx}",
                grain_axis="Y",
            )
            if lod <= 1:
                # Front and rear vertical strap drops following battered wall angle (~4.4 deg)
                for f_idx, sy in enumerate((-1.0, 1.0)):
                    tilt = sy * math.radians(-4.4)
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box(
                            (0.038, 0.012, 0.375),
                            center=(sx, sy * 0.228, 0.230),
                            bevel=0.003 if lod == 0 else 0.002,
                            bevel_segs=1,
                            rot_euler=(tilt, 0.0, 0.0),
                        ),
                        f"wall_strap_{idx}_{f_idx}",
                        grain_axis="Z",
                    )

        # Corner iron guards on LOD0
        if lod == 0:
            for ix, sx in enumerate((-1.0, 1.0)):
                for iy, sy in enumerate((-1.0, 1.0)):
                    for iz, z_c in enumerate((0.068, 0.382)):
                        t_h = (z_c - 0.030) / 0.390
                        cx = sx * (0.450 - 0.030 * t_h)
                        cy = sy * (0.240 - 0.030 * t_h)
                        acc.add_bmesh(
                            "surface:iron",
                            make_beveled_box((0.056, 0.056, 0.034), center=(cx - sx * 0.020, cy - sy * 0.020, z_c), bevel=0.004, bevel_segs=1),
                            f"corner_{ix}_{iy}_{iz}",
                        )

        # Front hinged iron hasp over lock + copper keyhole escutcheon plate (-Y is front in Blender)
        acc.add_bmesh(
            "surface:iron",
            make_beveled_box(
                (0.044, 0.016, 0.125),
                center=(0.0, -0.224, 0.395),
                bevel=0.003 if lod < 2 else 0.0,
                bevel_segs=1 if lod < 2 else 0,
            ),
            "front_hasp",
            grain_axis="Z",
        )
        acc.add_bmesh(
            "surface:copper",
            make_beveled_box(
                (0.072, 0.012, 0.058),
                center=(0.0, -0.220, 0.340),
                bevel=0.003 if lod < 2 else 0.0,
                bevel_segs=1 if lod < 2 else 0,
            ),
            "lock_escutcheon",
            grain_axis="X",
        )

        # Wooden end cleats & braided natural hemp rope beckets (handles) on both ends (+/-X)
        rope_steps = (14, 8, 5)[lod]
        rope_rad_segs = (10, 6, 4)[lod]
        for side_idx, sx in enumerate((-1.0, 1.0)):
            if lod <= 1:
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box(
                        (0.034, 0.190, 0.046),
                        center=(sx * 0.434, 0.0, 0.345),
                        bevel=0.005 if lod == 0 else 0.003,
                        bevel_segs=bev_segs,
                    ),
                    f"becket_cleat_{side_idx}",
                    grain_axis="Y",
                )
            # Hanging U-loop rope becket anchored in the cleat ends and draped along the chest side
            pts = []
            for i in range(rope_steps + 1):
                t = i / rope_steps
                ang = math.pi * t
                y = -0.070 * math.cos(ang)
                z = 0.345 - 0.115 * math.sin(ang)
                x = sx * (0.440 + 0.024 * math.sin(ang))
                pts.append((x, y, z))
            acc.add_bmesh(
                "surface:rope",
                make_tube(
                    pts,
                    radius=0.014,
                    radial_segs=rope_rad_segs,
                    closed=False,
                    twist_lobes=3 if lod == 0 else 0,
                    twist_amp=0.14,
                    twist_pitch=0.065,
                    cap_style="round",
                ),
                f"rope_becket_{side_idx}",
                grain_axis="Y",
                preserve_uv0=True,
            )

    solids = [
        solid_box_bl((0.0, 0.0, 0.225), (0.460, 0.245, 0.225)),
        solid_box_bl((0.0, 0.0, 0.450), (0.445, 0.235, 0.035)),
    ]
    return export_prop("chest", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 5. SACK (Filled Burlap/Canvas Provisions Sack)
# ---------------------------------------------------------------------------

def build_sack(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Filled 1 cwt (~50 kg) burlap/canvas provisions sack slumped naturally with tied hemp neck (0.46 x 0.65 x 0.37 m).

    Historical ref: RMG Victualling Board 18th-century bread/flour/peas provisions bags.
    Origin (0, 0, 0) at bottom center on quay (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        u_segs = (32, 18, 8)[lod]
        v_segs = (22, 12, 6)[lod]

        # Build watertight sculpted slumped sack from smoothly modulated rings (zero paper-thin edges!).
        # Height z = 0.000 .. 0.648 m; cinched neck at z = 0.515 m; flared gathered mouth at z = 0.52..0.648 m.
        bm = bmesh.new()
        uv_layer = bm.loops.layers.uv.new("UVMap")
        rings: list[list[bmesh.types.BMVert]] = []

        z_levels = [i / v_segs for i in range(v_segs + 1)]
        for iv, t in enumerate(z_levels):
            z = t * 0.648
            # Base silhouette radius profile: flat-seated wide base -> plump slumped belly -> tight cinched neck -> flared top
            if t < 0.06:
                frac = t / 0.06
                rx = 0.145 + 0.072 * math.sin(frac * math.pi * 0.5)
                ry = 0.115 + 0.058 * math.sin(frac * math.pi * 0.5)
            elif t < 0.78:
                u = (t - 0.06) / 0.72
                bulge = math.sin(u * math.pi * 0.88 + 0.24)
                rx = 0.050 + 0.174 * (bulge ** 0.78) * (1.0 - 0.20 * u)
                ry = 0.044 + 0.142 * (bulge ** 0.78) * (1.0 - 0.18 * u)
            elif t < 0.94:
                # Flared gathered mouth/collar above the cinched tie
                u = (t - 0.78) / 0.16
                rx = 0.050 + 0.064 * math.sin(u * math.pi * 0.85)
                ry = 0.044 + 0.054 * math.sin(u * math.pi * 0.85)
            else:
                # Smoothly rounded thick gathered crown closure (never paper-thin!)
                u = (t - 0.94) / 0.06
                rx = 0.094 * (1.0 - 0.70 * u)
                ry = 0.080 * (1.0 - 0.70 * u)

            # Natural asymmetric slump lean toward +X and -Y as height rises
            lean_x = 0.024 * math.sin(t * math.pi) + 0.014 * (t ** 2)
            lean_y = -0.018 * math.sin(t * math.pi * 1.15)
            # Gather pleat amplitude peaks below and above the tight cinch (pinched smooth right at the rope!)
            pleat_env = math.exp(-((t - 0.70) / 0.11) ** 2) + 0.85 * math.exp(-((t - 0.86) / 0.07) ** 2)
            ear_env = math.exp(-((t - 0.10) / 0.08) ** 2)

            ring = []
            for k in range(u_segs):
                ang = 2.0 * math.pi * k / u_segs
                ear = 1.0 + 0.095 * ear_env * (math.cos(2.0 * ang) ** 3)
                pleat = 1.0 + (0.12 if lod < 2 else 0.05) * pleat_env * math.cos(6.0 * ang + 0.4)
                ripple = 1.0 + (0.028 if lod == 0 else 0.0) * math.sin(3.0 * ang + t * 5.0) * math.sin(t * math.pi)
                x = lean_x + math.cos(ang) * rx * ear * pleat * ripple
                y = lean_y + math.sin(ang) * ry * pleat * ripple
                z_mod = z + (0.009 * math.sin(3.0 * ang) * (t ** 3) if 0 < iv < v_segs else 0.0)
                ring.append(bm.verts.new((x, y, max(0.0, z_mod))))
            rings.append(ring)

        for i in range(len(rings) - 1):
            r0, r1 = rings[i], rings[i + 1]
            v0, v1 = z_levels[i] * 0.65, z_levels[i + 1] * 0.65
            for k in range(u_segs):
                kn = (k + 1) % u_segs
                f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
                f.smooth = True
                u0, u1 = (k / u_segs) * 1.25, ((k + 1) / u_segs) * 1.25
                f.loops[0][uv_layer].uv = (u0, v0)
                f.loops[1][uv_layer].uv = (u1, v0)
                f.loops[2][uv_layer].uv = (u1, v1)
                f.loops[3][uv_layer].uv = (u0, v1)

        p_bot = bm.verts.new((0.0, 0.0, 0.0))
        for k in range(u_segs):
            kn = (k + 1) % u_segs
            f = bm.faces.new([p_bot, rings[0][kn], rings[0][k]])
            f.smooth = False
        top_c = sum((v.co for v in rings[-1]), Vector((0.0, 0.0, 0.0))) / len(rings[-1])
        p_top = bm.verts.new((top_c.x, top_c.y, top_c.z + 0.006))
        for k in range(u_segs):
            kn = (k + 1) % u_segs
            f = bm.faces.new([p_top, rings[-1][k], rings[-1][kn]])
            f.smooth = True

        acc.add_bmesh(
            "surface:canvas/burlap",
            bm,
            "sack_body",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Cinched natural hemp tie cord wrapped cleanly outside the pinched neck (t = 0.78 -> z ~ 0.505 m)
        t_neck = 0.78
        neck_x = 0.024 * math.sin(t_neck * math.pi) + 0.014 * (t_neck ** 2)
        neck_y = -0.018 * math.sin(t_neck * math.pi * 1.15)
        turns = 3 if lod == 0 else (2 if lod == 1 else 1)
        steps_per_turn = (20, 12, 8)[lod]
        rad_segs = (8, 6, 4)[lod]
        cord_pts = []
        for i in range(turns * steps_per_turn + 1):
            frac = i / steps_per_turn
            ang = 2.0 * math.pi * frac - math.pi * 0.5
            r_x = 0.088
            r_y = 0.078
            z_c = 0.494 + frac * 0.011
            cord_pts.append((neck_x + math.cos(ang) * r_x, neck_y + math.sin(ang) * r_y, z_c))
        if lod <= 1:
            # Hanging knotted bitter end resting cleanly outside the front-left shoulder
            last = Vector(cord_pts[-1])
            cord_pts.extend([
                last + Vector((0.010, -0.042, -0.024)),
                last + Vector((0.022, -0.074, -0.072)),
                last + Vector((0.030, -0.088, -0.125)),
            ])
        acc.add_bmesh(
            "surface:rope",
            make_tube(
                cord_pts,
                radius=0.011,
                radial_segs=rad_segs,
                closed=False,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.14,
                twist_pitch=0.042,
                cap_style="round",
            ),
            "neck_cord",
            grain_axis="X",
            preserve_uv0=True,
        )

    solids = [
        solid_frustum_bl(0.0, 0.220, 0.42, 0.175, sides=8, center_xy=(0.02, -0.01)),
        solid_frustum_bl(0.42, 0.145, 0.65, 0.095, sides=8, center_xy=(0.03, -0.01)),
    ]
    return export_prop("sack", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 6. HANDCART (Two-Wheeled Wooden Quay Cargo Handcart)
# ---------------------------------------------------------------------------

def build_handcart(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Two-wheeled wooden quay cargo handcart with spoked wheels, iron tires, and shafts (0.94 x 0.74 x 1.66 m).

    Historical ref: Chatham Historic Dockyard & Bristol Quay 18th-century dockside sack/cargo handcart;
    George Sturt, The Wheelwright's Shop (1923).
    Origin (0, 0, 0) at ground center on quay (y = 0); shafts extend toward -Y (front +Z in glTF).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev_segs = (1, 0, 0)[lod]
        hero_bev = (1, 0, 0)[lod]
        wheel_segs = (18, 10, 8)[lod]
        wheel_r = 0.310       # 0.62 m outer diameter including iron tire
        tire_t = 0.012
        felloe_r_out = wheel_r - tire_t
        felloe_r_in = felloe_r_out - 0.044
        wheel_y = 0.18        # axle slightly aft of cart center for balanced lifting
        wheel_z = wheel_r     # rests cleanly at z = 0.000
        track_half = 0.395    # wheel centerline X

        # 1. Two spoked wooden wheels with shrunk-on forged iron tires & hub bands
        for side_idx, sx in enumerate((-1.0, 1.0)):
            wx = sx * track_half
            # Forged iron tire hoop (surface:iron)
            tire_prof = (
                _rounded_band_profile(-0.026, 0.026, felloe_r_out - 0.002, wheel_r, chamfer=0.004)
                if lod == 0
                else [(-0.025, felloe_r_out - 0.002), (-0.025, wheel_r), (0.025, wheel_r), (0.025, felloe_r_out - 0.002)]
            )
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(tire_prof, segments=wheel_segs, center=(wx, wheel_y, wheel_z), axis="X"),
                f"wheel_tire_{side_idx}",
                grain_axis="Z",
                preserve_uv0=True,
            )

            if lod <= 1:
                # Wooden felloe rim (surface:spar)
                felloe_prof = (
                    _rounded_band_profile(-0.024, 0.024, felloe_r_in, felloe_r_out + 0.001, chamfer=0.005)
                    if lod == 0
                    else [(-0.023, felloe_r_in), (-0.023, felloe_r_out), (0.023, felloe_r_out), (0.023, felloe_r_in)]
                )
                acc.add_bmesh(
                    "surface:spar",
                    make_hollow_ring(felloe_prof, segments=wheel_segs, center=(wx, wheel_y, wheel_z), axis="X"),
                    f"wheel_felloe_{side_idx}",
                    grain_axis="Z",
                    preserve_uv0=True,
                )

                # Turned wooden nave/hub (surface:spar)
                hub_prof = (
                    [(-0.072, 0.042), (-0.064, 0.052), (-0.028, 0.066), (0.028, 0.066), (0.064, 0.052), (0.072, 0.042)]
                    if lod == 0
                    else [(-0.068, 0.046), (0.0, 0.065), (0.068, 0.046)]
                )
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe(hub_prof, segments=12 if lod == 0 else 8, center=(wx, wheel_y, wheel_z), axis="X"),
                    f"wheel_hub_{side_idx}",
                    grain_axis="X",
                    preserve_uv0=True,
                )

                # Forged iron nave bands (LOD0)
                if lod == 0:
                    for b_idx, bx in enumerate((-0.054, 0.054)):
                        acc.add_bmesh(
                            "surface:iron",
                            make_hollow_ring(
                                _rounded_band_profile(-0.011, 0.011, 0.048, 0.057, chamfer=0.003),
                                segments=10,
                                center=(wx + bx, wheel_y, wheel_z),
                                axis="X",
                            ),
                            f"hub_band_{side_idx}_{b_idx}",
                        )

                # 8 tapered oak spokes (6 on LOD1)
                n_spokes = 8 if lod == 0 else 6
                for sp_i in range(n_spokes):
                    ang = 2.0 * math.pi * sp_i / n_spokes + 0.15
                    p0 = (wx, wheel_y + math.cos(ang) * 0.054, wheel_z + math.sin(ang) * 0.054)
                    p1 = (wx, wheel_y + math.cos(ang) * (felloe_r_in + 0.008), wheel_z + math.sin(ang) * (felloe_r_in + 0.008))
                    acc.add_bmesh(
                        "surface:spar",
                        make_tube([p0, p1], radius=0.014 if lod == 0 else 0.015, radial_segs=6 if lod == 0 else 5, cap_style="flat"),
                        f"spoke_{side_idx}_{sp_i}",
                        grain_axis="Z",
                    )
            else:
                # LOD2: clean solid spoked-wheel silhouette disc inside the iron tire
                acc.add_bmesh(
                    "surface:spar",
                    make_lathe([(-0.022, felloe_r_out), (0.022, felloe_r_out)], segments=wheel_segs, center=(wx, wheel_y, wheel_z), axis="X"),
                    f"wheel_disc_{side_idx}",
                    grain_axis="X",
                )

        # 2. Heavy oak axle beam + forged iron spindles (LOD0/1)
        acc.add_bmesh(
            "surface:spar",
            make_beveled_box(
                (0.72, 0.072, 0.072),
                center=(0.0, wheel_y, wheel_z),
                bevel=0.006 if lod < 2 else 0.0,
                bevel_segs=bev_segs,
            ),
            "axle_beam",
            grain_axis="X",
        )
        if lod <= 1:
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(-0.465, 0.022), (0.465, 0.022)], segments=8 if lod == 0 else 6, center=(0.0, wheel_y, wheel_z), axis="X"),
                "iron_axle",
                grain_axis="X",
            )

        # 3. Two longitudinal ash shafts extending from rear (y = +0.62) forward to handles (y = -1.04)
        bed_z = wheel_z + 0.075
        for side_idx, sx in enumerate((-0.305, 0.305)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (0.052, 1.66, 0.052),
                    center=(sx, -0.21, bed_z),
                    bevel=0.008 if lod < 2 else 0.0,
                    bevel_segs=hero_bev,
                ),
                f"shaft_{side_idx}",
                grain_axis="Y",
                board_idx=side_idx,
            )

        # Cross-bearers under the bed (LOD0/1)
        if lod <= 1:
            for idx, cy in enumerate((-0.34, 0.14, 0.56)):
                acc.add_bmesh(
                    "surface:spar",
                    make_beveled_box((0.68, 0.056, 0.044), center=(0.0, cy, bed_z - 0.004), bevel=0.005, bevel_segs=bev_segs),
                    f"cross_bearer_{idx}",
                    grain_axis="X",
                )

        # 4. Planked wooden cargo bed (y = -0.38 .. +0.62 m, width = 0.66 m)
        if lod == 0:
            n_planks = 5
            pw = 0.64 / n_planks
            for pi in range(n_planks):
                px = -0.32 + (pi + 0.5) * pw
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box(
                        (pw - 0.005, 0.99, 0.028),
                        center=(px, 0.12, bed_z + 0.036),
                        bevel=0.004,
                        bevel_segs=1,
                    ),
                    f"bed_plank_{pi}",
                    grain_axis="Y",
                    board_idx=pi,
                )
        else:
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box(
                    (0.65, 0.99, 0.028),
                    center=(0.0, 0.12, bed_z + 0.036),
                    bevel=0.004 if lod == 1 else 0.0,
                    bevel_segs=bev_segs,
                ),
                "bed_slab",
                grain_axis="Y",
                board_idx=0,
            )

        # 5. Slatted cargo side rails & front headboard (z = bed_z + 0.05 .. +0.34 -> top at 0.73 m)
        rail_top_z = bed_z + 0.34
        for side_idx, sx in enumerate((-0.315, 0.315)):
            if lod <= 1:
                for st_i, sy in enumerate((-0.34, 0.12, 0.58)):
                    acc.add_bmesh(
                        "surface:spar",
                        make_beveled_box(
                            (0.038, 0.042, 0.32),
                            center=(sx, sy, bed_z + 0.19),
                            bevel=0.005 if lod == 0 else 0.003,
                            bevel_segs=bev_segs,
                        ),
                        f"stanchion_{side_idx}_{st_i}",
                        grain_axis="Z",
                    )
                for r_i, rz in enumerate((bed_z + 0.15, rail_top_z - 0.035)):
                    acc.add_bmesh(
                        "surface:deck",
                        make_beveled_box(
                            (0.026, 0.98, 0.072),
                            center=(sx, 0.12, rz),
                            bevel=0.004 if lod == 0 else 0.002,
                            bevel_segs=bev_segs,
                        ),
                        f"side_rail_{side_idx}_{r_i}",
                        grain_axis="Y",
                        board_idx=side_idx + r_i,
                    )
            else:
                acc.add_bmesh(
                    "surface:deck",
                    make_beveled_box((0.034, 0.98, 0.28), center=(sx, 0.12, bed_z + 0.19), bevel=0.0, bevel_segs=0),
                    f"side_wall_{side_idx}",
                    grain_axis="Y",
                )

        # Front headboard across cargo bay (y = -0.355)
        acc.add_bmesh(
            "surface:deck",
            make_beveled_box(
                (0.64, 0.028, 0.28),
                center=(0.0, -0.355, bed_z + 0.19),
                bevel=0.005 if lod < 2 else 0.0,
                bevel_segs=bev_segs,
            ),
            "front_headboard",
            grain_axis="X",
            board_idx=3,
        )

        # Forged iron corner tie straps on LOD0
        if lod == 0:
            for ix, sx in enumerate((-0.326, 0.326)):
                for iz, rz in enumerate((bed_z + 0.15, rail_top_z - 0.035)):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.016, 0.088, 0.030), center=(sx, -0.34, rz), bevel=0.003, bevel_segs=1),
                        f"rail_strap_{ix}_{iz}",
                    )

        # 6. Two sturdy front oak resting legs (touching quay at z = 0.000) with iron foot shoes
        leg_h = bed_z - 0.020
        for side_idx, sx in enumerate((-0.305, 0.305)):
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (0.044, 0.048, leg_h),
                    center=(sx, -0.34, leg_h * 0.5),
                    bevel=0.005 if lod < 2 else 0.0,
                    bevel_segs=bev_segs,
                ),
                f"front_leg_{side_idx}",
                grain_axis="Z",
            )
            if lod <= 1:
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (0.050, 0.054, 0.036),
                        center=(sx, -0.34, 0.018),
                        bevel=0.004 if lod == 0 else 0.002,
                        bevel_segs=bev_segs,
                    ),
                    f"leg_shoe_{side_idx}",
                    grain_axis="Z",
                )
        if lod == 0:
            # Transverse brace connecting the two front legs
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box((0.61, 0.036, 0.038), center=(0.0, -0.34, 0.16), bevel=0.004, bevel_segs=1),
                "leg_brace",
                grain_axis="X",
            )

    solids = [
        solid_wheel_bl((-0.395, 0.18, 0.310), radius=0.310, half_width=0.045, axis="X"),
        solid_wheel_bl((0.395, 0.18, 0.310), radius=0.310, half_width=0.045, axis="X"),
        solid_box_bl((0.0, 0.12, 0.555), (0.340, 0.510, 0.185)),
        solid_box_bl((0.0, -0.71, 0.385), (0.335, 0.340, 0.045)),
        solid_box_bl((0.0, -0.34, 0.185), (0.335, 0.045, 0.185)),
    ]
    return export_prop("handcart", build_lod, solids, out_dir, recipes_dir=recipes_dir)
