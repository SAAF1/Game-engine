"""Quay mooring hardware & anchor generators:
  1. mooring_post — weathered tarred oak timber bollard post with iron cap band & cross-pin
  2. iron_ring    — heavy forged mooring ring on bolted wrought-iron mounting plate
  3. anchor       — circa-1800 Admiralty-pattern long-shank iron anchor with wooden stock, flukes, and ring
"""

from __future__ import annotations

import math
from pathlib import Path

import bpy
from mathutils import Euler, Matrix, Vector

from .common import (
    PartAccumulator,
    export_prop,
    make_beveled_box,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_lofted_solid,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_oriented_box_bl,
)


def _rounded_band_profile(z0: float, z1: float, r_in: float, r_out: float, chamfer: float = 0.005) -> list[tuple[float, float]]:
    """Closed 6-point rounded/chamfered annular profile for iron bands/hoops (avoids 90-deg sharp edges)."""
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
# 1. MOORING POST
# ---------------------------------------------------------------------------

def build_mooring_post(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Weathered oak/tarred timber quay bollard post (0.38 x 0.96 x 0.38 m) with heavy iron cap band & cross-pin.

    Historical ref: John Smeaton, Reports (1812) harbour timber bollards & Chatham Historic Dockyard quay posts.
    Origin (0, 0, 0) at bottom center on quay coping (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        post_segs = (16, 12, 8)[lod]
        band_segs = (24, 14, 8)[lod]
        pin_segs = (14, 8, 6)[lod]

        # Heavy chamfered oak plinth collar + waisted bollard shaft + mushroom crown (surface:tarred).
        # Rounded transition steps keep every light-catching bevel smooth on LOD0.
        if lod == 0:
            profile = [
                (0.000, 0.184),
                (0.012, 0.190),
                (0.115, 0.186),
                (0.132, 0.172),
                (0.148, 0.152),
                (0.350, 0.144),
                (0.560, 0.134),
                (0.660, 0.128),  # hawser waist
                (0.745, 0.138),
                (0.790, 0.156),  # flared mushroom head
                (0.840, 0.160),
                (0.905, 0.156),
                (0.922, 0.142),
                (0.932, 0.118),
            ]
        elif lod == 1:
            profile = [
                (0.000, 0.188),
                (0.125, 0.184),
                (0.148, 0.150),
                (0.650, 0.128),
                (0.810, 0.160),
                (0.910, 0.154),
                (0.930, 0.120),
            ]
        else:
            profile = [
                (0.000, 0.186),
                (0.140, 0.150),
                (0.660, 0.130),
                (0.840, 0.158),
                (0.928, 0.125),
            ]
        acc.add_bmesh(
            "surface:tarred",
            make_lathe(profile, segments=post_segs, axis="Z"),
            "post_body",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Heavy forged iron cap band + domed iron cap plate protecting timber end-grain (surface:iron).
        if lod == 0:
            cap_prof = [
                (0.842, 0.162),
                (0.848, 0.170),
                (0.906, 0.170),
                (0.916, 0.164),
                (0.932, 0.146),
                (0.948, 0.108),
                (0.958, 0.055),
                (0.962, 0.018),
            ]
        elif lod == 1:
            cap_prof = [
                (0.845, 0.166),
                (0.910, 0.168),
                (0.942, 0.130),
                (0.960, 0.030),
            ]
        else:
            cap_prof = [
                (0.845, 0.166),
                (0.915, 0.166),
                (0.958, 0.045),
            ]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(cap_prof, segments=band_segs, axis="Z"),
            "iron_cap",
            grain_axis="Z",
            preserve_uv0=True,
        )

        # Lower iron binding band around plinth collar (LOD0/1)
        if lod <= 1:
            ring_prof = (
                _rounded_band_profile(0.045, 0.095, 0.182, 0.197, chamfer=0.006)
                if lod == 0
                else [(0.045, 0.183), (0.045, 0.196), (0.095, 0.196), (0.095, 0.183)]
            )
            acc.add_bmesh(
                "surface:iron",
                make_hollow_ring(ring_prof, segments=band_segs, axis="Z"),
                "base_band",
                grain_axis="Z",
                preserve_uv0=True,
            )

        # Forged horizontal wrought-iron cross-pin (prevents mooring eye from riding off the bollard)
        pin_r = 0.022
        pin_half = 0.215
        if lod == 0:
            pin_prof = [
                (-pin_half, 0.014),
                (-pin_half + 0.010, 0.029),
                (-pin_half + 0.028, 0.031),
                (-pin_half + 0.038, 0.022),
                (pin_half - 0.038, 0.022),
                (pin_half - 0.028, 0.031),
                (pin_half - 0.010, 0.029),
                (pin_half, 0.014),
            ]
        else:
            pin_prof = [
                (-pin_half, 0.018),
                (-pin_half + 0.020, 0.028),
                (pin_half - 0.020, 0.028),
                (pin_half, 0.018),
            ]
        acc.add_bmesh(
            "surface:iron",
            make_lathe(pin_prof, segments=pin_segs, center=(0.0, 0.0, 0.725), axis="X"),
            "cross_pin",
            grain_axis="X",
            preserve_uv0=True,
        )

        # Forged rivet heads around iron cap band and base band on LOD0
        if lod == 0:
            for k in range(6):
                ang = 2.0 * math.pi * k / 6.0 + math.pi / 6.0
                for z_riv, r_riv in ((0.876, 0.170), (0.070, 0.197)):
                    rx = math.cos(ang) * r_riv
                    ry = math.sin(ang) * r_riv
                    mat = Matrix.Translation((rx, ry, z_riv)) @ Matrix.Rotation(ang, 4, "Z") @ Matrix.Rotation(math.pi / 2.0, 4, "Y")
                    acc.add_bmesh(
                        "surface:iron",
                        make_lathe([(0.0, 0.011), (0.005, 0.010), (0.009, 0.004)], segments=8, transform=mat),
                        f"rivet_{k}_{int(z_riv*100)}",
                    )

    solids = [
        solid_frustum_bl(0.0, 0.195, 0.68, 0.145, sides=8),
        solid_frustum_bl(0.68, 0.175, 0.962, 0.165, sides=8),
    ]
    return export_prop("mooring_post", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 2. IRON RING
# ---------------------------------------------------------------------------

def build_iron_ring(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Heavy forged iron mooring ring on bolted mounting plate (0.30 x 0.14 x 0.35 m).

    Historical ref: Chatham & Portsmouth Royal Dockyard 18th-century quay coping ring-bolts; Lavery (1987).
    Origin (0, 0, 0) at bottom center of the iron mounting plate (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        ring_segs = (24, 16, 10)[lod]
        ring_rad_segs = (12, 8, 5)[lod]
        staple_segs = (14, 10, 6)[lod]
        staple_rad = (8, 6, 4)[lod]
        bev_segs = (1, 1, 0)[lod]

        # Chamfered octagonal/square forged iron mounting plate seated flat on quay coping (z = 0..0.026 m)
        s = 0.140
        c = 0.036
        plate_pts = [
            (-s + c, -s), (s - c, -s),
            (s, -s + c), (s, s - c),
            (s - c, s), (-s + c, s),
            (-s, s - c), (-s, -s + c),
        ]
        acc.add_bmesh(
            "surface:iron",
            make_extruded_poly(plate_pts, 0.0, 0.026, bevel=0.006 if lod < 2 else 0.0, bevel_segs=bev_segs),
            "base_plate",
            grain_axis="X",
        )

        # Central raised forged boss collar around the staple shanks
        if lod <= 1:
            boss_prof = (
                [(0.022, 0.068), (0.032, 0.064), (0.042, 0.052), (0.044, 0.020)]
                if lod == 0
                else [(0.022, 0.066), (0.042, 0.052)]
            )
            acc.add_bmesh(
                "surface:iron",
                make_lathe(boss_prof, segments=16 if lod == 0 else 10, center=(0.0, -0.020, 0.0), axis="Z"),
                "central_boss",
            )

        # Four corner forged square-headed anchor bolts with chamfered washers (LOD0/1)
        if lod <= 1:
            for ix, sx in enumerate((-0.092, 0.092)):
                for iy, sy in enumerate((-0.092, 0.092)):
                    if lod == 0:
                        acc.add_bmesh(
                            "surface:iron",
                            make_lathe([(0.024, 0.024), (0.030, 0.023), (0.032, 0.018)], segments=10, center=(sx, sy, 0.0)),
                            f"washer_{ix}_{iy}",
                        )
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box(
                            (0.026, 0.026, 0.018),
                            center=(sx, sy, 0.039),
                            bevel=0.004 if lod == 0 else 0.002,
                            bevel_segs=bev_segs,
                            rot_euler=(0.0, 0.0, math.radians(12.0 * (ix - iy))),
                        ),
                        f"bolt_{ix}_{iy}",
                    )

        # Heavy forged iron eyebolt U-staple arched along X at y = -0.020
        staple_pts = []
        for i in range(staple_segs + 1):
            t = i / staple_segs
            ang = math.pi * t
            x = -0.044 * math.cos(ang)
            z = 0.022 + 0.072 * math.sin(ang)
            staple_pts.append((x, -0.020, z))
        acc.add_bmesh(
            "surface:iron",
            make_tube(staple_pts, radius=0.016, radial_segs=staple_rad, closed=False, cap_style="round"),
            "eye_staple",
            grain_axis="X",
            preserve_uv0=True,
        )

        # Heavy forged mooring ring (0.24 m OD, 34 mm bar stock) threaded through the staple eye
        # and resting naturally tilted forward onto the quay coping (+Y in Blender -> -Z front in glTF).
        ring_r_major = 0.104
        ring_r_bar = 0.017
        # Ring sits inside staple arch at (0, -0.020, 0.064) and tilts down to touch quay at z = ring_r_bar
        tilt = math.asin((0.064 - ring_r_bar - 0.002) / (2.0 * ring_r_major))
        ring_center = Vector((0.0, -0.020 + ring_r_major * math.cos(tilt), 0.064 - ring_r_major * math.sin(tilt)))
        ring_rot = Matrix.Rotation(-tilt, 4, "X")
        ring_pts = []
        for i in range(ring_segs):
            ang = 2.0 * math.pi * i / ring_segs
            local = Vector((math.cos(ang) * ring_r_major, math.sin(ang) * ring_r_major, 0.0))
            ring_pts.append(ring_center + (ring_rot @ local))

        def bar_radius(t: float) -> float:
            # Subtle forge-weld thickening at bottom crown opposite staple
            return ring_r_bar * (1.0 + 0.08 * math.exp(-((t - 0.25) / 0.08) ** 2))

        acc.add_bmesh(
            "surface:iron",
            make_tube(
                ring_pts,
                radius=bar_radius if lod == 0 else ring_r_bar,
                radial_segs=ring_rad_segs,
                closed=True,
            ),
            "mooring_ring",
            grain_axis="X",
            preserve_uv0=True,
        )

    solids = [
        solid_box_bl((0.0, 0.0, 0.024), (0.145, 0.145, 0.024)),
        solid_box_bl((0.0, 0.075, 0.058), (0.125, 0.125, 0.054)),
    ]
    return export_prop("iron_ring", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 3. ANCHOR (Circa-1800 Admiralty Old Pattern Long-Shank Anchor)
# ---------------------------------------------------------------------------

def _anchor_rest_transform() -> Matrix:
    """Deterministic static 3-point resting pose on the stone quay (z_bl >= 0.0).

    Anchor local coords (Blender Z-up):
      - Shank runs along +Y from crown (y = -0.82) to head/ring (y = +0.83)
      - Curved arms & flukes lie in the X-Y plane (span x = +/-0.56)
      - Two-piece wooden stock lies perpendicular along Z (span z = +/-0.82 at y = +0.62)
    Rolling around shank Y by 42 deg and pitching slightly seats the lower stock tip,
    lower fluke palm, and crown flush on the quay at z_bl = 0.0!
    """
    roll = Matrix.Rotation(math.radians(44.0), 4, "Y")
    pitch = Matrix.Rotation(math.radians(6.5), 4, "X")
    # Pre-evaluated exact contact drop so lowest vertex sits cleanly on z = 0.000
    base = pitch @ roll
    # Check extreme contact points of stock tip (0, 0.62, -0.82) & lower fluke (-0.56, -0.44, 0) & crown (0, -0.86, 0)
    probe = [
        Vector((0.0, 0.62, -0.82)) + Vector((0.0, 0.0, -0.06)),
        Vector((-0.57, -0.44, -0.02)),
        Vector((-0.57, -0.44, 0.02)),
        Vector((0.0, -0.87, -0.05)),
        Vector((0.0, 0.88, -0.15)),
    ]
    min_z = min((base @ p).z for p in probe)
    return Matrix.Translation((0.05, 0.0, -min_z)) @ base


def build_anchor(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Circa-1800 Admiralty-pattern wrought-iron anchor with banded wooden oak stock, flukes, and ring.

    Historical ref: David Steel, Elements and Practice of Rigging and Seamanship (1794) & Brian Lavery (1987),
    kedge/stream anchor for a 14-gun brig-sloop (~1.72 m shank, 1.64 m oak stock, 1.12 m arm span).
    Origin (0, 0, 0) at center of ground footprint on quay (y = 0).
    """
    rest_mat = _anchor_rest_transform()

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev_segs = (2, 1, 0)[lod]
        ring_segs = (24, 14, 8)[lod]
        ring_rad = (10, 6, 4)[lod]
        arm_steps = (10, 6, 3)[lod]

        # 1. Forged wrought-iron tapered octagonal shank along local Y (-0.82 .. +0.80)
        shank_rings = []
        n_sides = 8 if lod < 2 else 6
        shank_profile = [
            (-0.85, 0.030),
            (-0.81, 0.056),  # crown throat swell
            (-0.62, 0.050),
            (0.00, 0.044),
            (0.50, 0.040),
            (0.75, 0.046),   # square head boss for stock & ring
            (0.81, 0.036),
            (0.83, 0.020),
        ]
        if lod == 2:
            shank_profile = [(-0.84, 0.050), (0.0, 0.043), (0.81, 0.042)]
        for y_s, r_s in shank_profile:
            ring = []
            for k in range(n_sides):
                ang = 2.0 * math.pi * k / n_sides + math.pi / n_sides
                ring.append((math.cos(ang) * r_s, y_s, math.sin(ang) * r_s))
            shank_rings.append(ring)
        acc.add_bmesh(
            "surface:iron",
            make_lofted_solid(shank_rings, transform=rest_mat),
            "anchor_shank",
            grain_axis="Y",
        )

        # 2. Twin curved forged iron arms sweeping forward from crown into beveled triangular flukes/palms
        for side_idx, sx in enumerate((-1.0, 1.0)):
            arm_rings = []
            a_sides = 8 if lod < 2 else 5
            for i in range(arm_steps + 1):
                t = i / arm_steps
                # Smooth Admiralty arc from crown (0, -0.80) out to bill (sx*0.56, -0.44)
                x = sx * (0.04 + 0.51 * math.sin(t * math.pi * 0.52))
                y = -0.80 + 0.36 * (1.0 - math.cos(t * math.pi * 0.52))
                rx = 0.046 * (1.0 - 0.35 * t)
                rz = 0.034 * (1.0 - 0.30 * t)
                # Local tangent in X-Y plane
                tx = sx * 0.51 * math.cos(t * math.pi * 0.52)
                ty = 0.36 * math.sin(t * math.pi * 0.52)
                tlen = max(math.hypot(tx, ty), 1e-6)
                nx, ny = -ty / tlen, tx / tlen
                ring = []
                for k in range(a_sides):
                    ang = 2.0 * math.pi * k / a_sides
                    ca, sa = math.cos(ang) * rx, math.sin(ang) * rz
                    ring.append((x + nx * ca, y + ny * ca, sa))
                arm_rings.append(ring)
            acc.add_bmesh(
                "surface:iron",
                make_lofted_solid(arm_rings, transform=rest_mat),
                f"arm_{side_idx}",
                grain_axis="X",
            )

            # Triangular spade palm/fluke welded to the arm tip (real 32 mm beveled thickness)
            # Local fluke aligned along the outer arm angle (~35 deg from +Y)
            fluke_pts = [
                (0.0, 0.145),     # sharp forged bill tip
                (0.112, -0.085),  # outer ear
                (0.030, -0.105),  # inner heel
                (-0.030, -0.105),
                (-0.112, -0.085),
            ]
            fluke_angle = sx * math.radians(-38.0)
            fluke_mat = (
                rest_mat
                @ Matrix.Translation((sx * 0.49, -0.50, 0.0))
                @ Matrix.Rotation(fluke_angle, 4, "Z")
            )
            acc.add_bmesh(
                "surface:iron",
                make_extruded_poly(
                    fluke_pts,
                    -0.017,
                    0.017,
                    bevel=0.006 if lod < 2 else 0.0,
                    bevel_segs=bev_segs,
                    transform=fluke_mat,
                ),
                f"fluke_{side_idx}",
                grain_axis="Y",
            )

        # 3. Two-piece tapered oak Admiralty stock perpendicular to arms (along local Z, y = +0.62)
        # Tapered from 0.17 m square at center to 0.105 m at tips, built as 2 bolted oak halves on LOD0/1.
        stock_half_len = 0.82
        if lod <= 1:
            for half_idx, sy in enumerate((-1.0, 1.0)):
                rings = []
                for z_s, hx, hy in (
                    (-stock_half_len, 0.052, 0.025),
                    (-stock_half_len + 0.015, 0.056, 0.027),
                    (-0.12, 0.082, 0.041),
                    (0.12, 0.082, 0.041),
                    (stock_half_len - 0.015, 0.056, 0.027),
                    (stock_half_len, 0.052, 0.025),
                ):
                    cy = 0.62 + sy * (hy + 0.002)
                    c = 0.012 if lod == 0 else 0.008
                    # Chamfered rectangular section (8 verts -> rounded light-catching edges!)
                    pts = [
                        (-hx + c, cy - hy, z_s), (hx - c, cy - hy, z_s),
                        (hx, cy - hy + c, z_s), (hx, cy + hy - c, z_s),
                        (hx - c, cy + hy, z_s), (-hx + c, cy + hy, z_s),
                        (-hx, cy + hy - c, z_s), (-hx, cy - hy + c, z_s),
                    ]
                    rings.append(pts)
                acc.add_bmesh(
                    "surface:spar",
                    make_lofted_solid(rings, transform=rest_mat),
                    f"wooden_stock_half_{half_idx}",
                    grain_axis="Z",
                    board_idx=half_idx,
                )
        else:
            # LOD2: single clean tapered oak stock beam
            rings = []
            for z_s, hx, hy in (
                (-stock_half_len, 0.052, 0.052),
                (0.0, 0.084, 0.084),
                (stock_half_len, 0.052, 0.052),
            ):
                cy = 0.62
                rings.append([(-hx, cy - hy, z_s), (hx, cy - hy, z_s), (hx, cy + hy, z_s), (-hx, cy + hy, z_s)])
            acc.add_bmesh(
                "surface:spar",
                make_lofted_solid(rings, transform=rest_mat),
                "wooden_stock",
                grain_axis="Z",
            )

        # 4. Four forged iron hoops clamping the two wooden stock halves together (LOD0/1)
        if lod <= 1:
            for h_idx, z_hoop in enumerate((-0.62, -0.22, 0.22, 0.62)):
                t_tap = abs(z_hoop) / stock_half_len
                hx = 0.086 * (1.0 - 0.32 * t_tap)
                hy = 0.088 * (1.0 - 0.32 * t_tap)
                # Closed rectangular iron band with rounded outer corners
                hoop_mat = rest_mat @ Matrix.Translation((0.0, 0.62, z_hoop))
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (hx * 2.0 + 0.016, hy * 2.0 + 0.016, 0.036),
                        bevel=0.005 if lod == 0 else 0.003,
                        bevel_segs=bev_segs,
                        transform=hoop_mat,
                    ),
                    f"stock_hoop_{h_idx}",
                    grain_axis="X",
                )

        # 5. Heavy forged iron anchor ring (0.30 m OD, 34 mm bar stock) at shank head
        ring_r = 0.132
        ring_pts = []
        for i in range(ring_segs):
            ang = 2.0 * math.pi * i / ring_segs
            # Ring passes through eye at (0, 0.80, 0) in the X-Y plane
            ring_pts.append((math.cos(ang) * ring_r, 0.80 + ring_r + math.sin(ang) * ring_r, 0.0))
        acc.add_bmesh(
            "surface:iron",
            make_tube(ring_pts, radius=0.017, radial_segs=ring_rad, closed=True, transform=rest_mat),
            "anchor_ring",
            grain_axis="Y",
            preserve_uv0=True,
        )

    solids = [
        solid_oriented_box_bl((0.0, 0.0, 0.0), (0.065, 0.84, 0.065), rest_mat),
        solid_oriented_box_bl((-0.32, -0.60, 0.0), (0.28, 0.22, 0.055), rest_mat),
        solid_oriented_box_bl((0.32, -0.60, 0.0), (0.28, 0.22, 0.055), rest_mat),
        solid_oriented_box_bl((0.0, 0.62, 0.0), (0.095, 0.095, 0.83), rest_mat),
        solid_oriented_box_bl((0.0, 0.93, 0.0), (0.15, 0.15, 0.030), rest_mat),
    ]
    return export_prop("anchor", build_lod, solids, out_dir, recipes_dir=recipes_dir)
