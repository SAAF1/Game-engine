"""Quay fishing & boat gear generators:
  7. net_with_floats — folded/piled coastal fishing net with cork floats, rope headline, and iron sinkers
  8. oars            — pair of 2.80 m wooden boat oars with flat beveled blades, leathers, and copper tips
  9. ladder          — 2.40 m sturdy wooden timber quay/boarding ladder with mortised rungs and iron tie-rods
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
    make_lathe,
    make_lofted_solid,
    make_tube,
    solid_box_bl,
    solid_frustum_bl,
    solid_oriented_box_bl,
)


# ---------------------------------------------------------------------------
# 7. NET WITH FLOATS (Folded/Piled Coastal Fishing Net — distinct from make-shore.mjs rail net)
# ---------------------------------------------------------------------------

def _make_folded_net_cushion(
    rx: float,
    ry: float,
    h: float,
    center_xy: tuple[float, float],
    z_base: float,
    u_segs: int,
    v_segs: int,
    phase: float,
) -> bmesh.types.BMesh:
    """Watertight organically draped folded-net mound (real >= 30 mm thickness everywhere, zero thin sheets)."""
    cx, cy = center_xy
    bm = bmesh.new()
    uv_layer = bm.loops.layers.uv.new("UVMap")
    rings: list[list[bmesh.types.BMVert]] = []

    for iv in range(1, v_segs):
        t = iv / v_segs  # 0 = bottom pole, 1 = top pole
        # Smooth flattened cushion profile with rounded perimeter skirt
        phi = t * math.pi
        rad_scale = math.sin(phi) ** 0.72
        z_local = h * (0.5 - 0.5 * math.cos(phi))
        ring = []
        for k in range(u_segs):
            ang = 2.0 * math.pi * k / u_segs
            lobe = 1.0 + 0.12 * math.cos(3.0 * ang + phase) + 0.06 * math.sin(5.0 * ang - phase * 1.4)
            fold_z = 0.022 * math.sin(4.0 * ang + phase * 0.7) * (math.sin(phi) ** 1.4)
            x = cx + math.cos(ang) * rx * rad_scale * lobe
            y = cy + math.sin(ang) * ry * rad_scale * lobe
            z = max(z_base, z_base + z_local + fold_z)
            ring.append(bm.verts.new((x, y, z)))
        rings.append(ring)

    p_bot = bm.verts.new((cx, cy, z_base))
    p_top = bm.verts.new((cx, cy, z_base + h))

    # Bottom cap
    for k in range(u_segs):
        kn = (k + 1) % u_segs
        f = bm.faces.new([p_bot, rings[0][kn], rings[0][k]])
        f.smooth = False
        for lp in f.loops:
            lp[uv_layer].uv = (lp.vert.co.x, lp.vert.co.y)

    # Middle bands
    for i in range(len(rings) - 1):
        r0, r1 = rings[i], rings[i + 1]
        for k in range(u_segs):
            kn = (k + 1) % u_segs
            f = bm.faces.new([r0[k], r0[kn], r1[kn], r1[k]])
            f.smooth = True
            for lp in f.loops:
                lp[uv_layer].uv = (lp.vert.co.x, lp.vert.co.y)

    # Top cap
    for k in range(u_segs):
        kn = (k + 1) % u_segs
        f = bm.faces.new([p_top, rings[-1][k], rings[-1][kn]])
        f.smooth = True
        for lp in f.loops:
            lp[uv_layer].uv = (lp.vert.co.x, lp.vert.co.y)

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def _net_surface_z(x: float, y: float) -> float:
    """Analytical height estimate on top of the main folded net pile so headline/floats hug the net naturally."""
    r2 = (x / 0.50) ** 2 + (y / 0.36) ** 2
    main = 0.25 * max(0.0, 1.0 - r2 * 0.78) ** 0.62
    upper = 0.14 * max(0.0, 1.0 - ((x - 0.08) / 0.34) ** 2 - ((y + 0.05) / 0.24) ** 2) ** 0.65
    return max(0.025, main + upper * 0.68)


def build_net_with_floats(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Folded/piled coastal fishing net with turned cork floats, hemp headline, and sinkers (1.10 x 0.34 x 0.82 m).

    Historical ref: Edgar J. March, Inshore Craft of Britain (1970) & Scottish Fisheries Museum coastal drift/seine
    net gear. Deliberately modelled as a folded quay pile (distinct from `make-shore.mjs`'s rail-draped drying net).
    Origin (0, 0, 0) at bottom center on quay (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod

        # 1. Multi-layered folded coastal net pile (surface:rope/net)
        if lod == 0:
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.51, 0.37, 0.24, (0.0, 0.0), 0.0, u_segs=20, v_segs=7, phase=0.3),
                "net_base_fold",
                preserve_uv0=True,
                uv_scale=1.6,
            )
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.35, 0.25, 0.19, (0.08, -0.04), 0.11, u_segs=16, v_segs=6, phase=1.9),
                "net_upper_fold",
                preserve_uv0=True,
                uv_scale=1.6,
            )
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.27, 0.22, 0.15, (-0.18, 0.06), 0.09, u_segs=12, v_segs=5, phase=3.4),
                "net_side_fold",
                preserve_uv0=True,
                uv_scale=1.6,
            )
            # Crisscrossing heavy mesh cords draped across the upper pile so net texture reads crisply at 0.5 m
            for ci, offset in enumerate((-0.20, 0.0, 0.20)):
                pts_a = []
                pts_b = []
                for step in range(7):
                    u = -0.34 + 0.68 * (step / 6.0)
                    xa = u * 0.90 + offset * 0.45
                    ya = u * 0.40 - offset * 0.72
                    pts_a.append((xa, ya, _net_surface_z(xa, ya) + 0.008))
                    xb = u * 0.85 - offset * 0.45
                    yb = -u * 0.42 - offset * 0.68
                    pts_b.append((xb, yb, _net_surface_z(xb, yb) + 0.010))
                acc.add_bmesh(
                    "surface:rope/net",
                    make_tube(pts_a, radius=0.006, radial_segs=5, closed=False, cap_style="round"),
                    f"mesh_cord_a_{ci}",
                )
                acc.add_bmesh(
                    "surface:rope/net",
                    make_tube(pts_b, radius=0.006, radial_segs=5, closed=False, cap_style="round"),
                    f"mesh_cord_b_{ci}",
                )
        elif lod == 1:
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.51, 0.37, 0.25, (0.0, 0.0), 0.0, u_segs=14, v_segs=5, phase=0.3),
                "net_base_fold",
                preserve_uv0=True,
            )
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.35, 0.25, 0.19, (0.08, -0.04), 0.11, u_segs=10, v_segs=4, phase=1.9),
                "net_upper_fold",
                preserve_uv0=True,
            )
        else:
            acc.add_bmesh(
                "surface:rope/net",
                _make_folded_net_cushion(0.51, 0.37, 0.30, (0.0, 0.0), 0.0, u_segs=8, v_segs=4, phase=0.3),
                "net_base_fold",
                preserve_uv0=True,
            )

        # 2. Natural hemp headline rope resting visibly along the outer rim & draped across the net crest (surface:rope)
        head_steps = (32, 20, 12)[lod]
        head_rad = (7, 6, 4)[lod]
        headline_pts: list[Vector] = []
        for i in range(head_steps):
            ang = 2.0 * math.pi * i / head_steps
            # Meander from outer quay skirt (r ~ 0.54) up onto the sunny front-top crest of the net pile (r ~ 0.34)
            inward = 0.5 - 0.5 * math.sin(ang)  # peaks on front (-Y) side so floats sit prominently in hero view
            rx = 0.53 - 0.14 * inward + 0.04 * math.cos(2.0 * ang)
            ry = 0.38 - 0.10 * inward + 0.03 * math.sin(3.0 * ang)
            x = math.cos(ang) * rx
            y = math.sin(ang) * ry
            # Keep rope + cork floats cleanly ABOVE the net cushion surfaces (never buried!)
            surf_base = 0.255 * max(0.0, 1.0 - (x / 0.56) ** 2 - (y / 0.42) ** 2) ** 0.55
            surf_upper = 0.315 * max(0.0, 1.0 - ((x - 0.08) / 0.38) ** 2 - ((y + 0.04) / 0.28) ** 2) ** 0.55
            z = max(0.032, max(surf_base, surf_upper) + 0.026)
            headline_pts.append(Vector((x, y, z)))
        acc.add_bmesh(
            "surface:rope",
            make_tube(
                headline_pts,
                radius=0.012,
                radial_segs=head_rad,
                closed=True,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.14,
                twist_pitch=0.055,
            ),
            "headline_rope",
            grain_axis="X",
            preserve_uv0=True,
        )

        # 3. Turned barrel-shaped cork/cedar floats threaded visibly along the headline rope (surface:spar/cork)
        n_floats = (9, 6, 3)[lod]
        float_segs = (14, 8, 6)[lod]
        for fi in range(n_floats):
            idx_pt = int((fi + 0.5) * len(headline_pts) / n_floats) % len(headline_pts)
            p_cur = headline_pts[idx_pt]
            p_prev = headline_pts[(idx_pt - 1) % len(headline_pts)]
            p_next = headline_pts[(idx_pt + 1) % len(headline_pts)]
            tang = (p_next - p_prev).normalized()
            rot = Vector((0.0, 0.0, 1.0)).rotation_difference(tang).to_matrix().to_4x4()
            mat = Matrix.Translation(p_cur + Vector((0.0, 0.0, 0.004))) @ rot
            if lod == 0:
                f_prof = [(-0.046, 0.018), (-0.038, 0.028), (-0.015, 0.032), (0.015, 0.032), (0.038, 0.028), (0.046, 0.018)]
            elif lod == 1:
                f_prof = [(-0.046, 0.020), (0.0, 0.032), (0.046, 0.020)]
            else:
                f_prof = [(-0.046, 0.028), (0.046, 0.028)]
            acc.add_bmesh(
                "surface:spar/cork",
                make_lathe(f_prof, segments=float_segs, transform=mat),
                f"cork_float_{fi}",
                grain_axis="Z",
                preserve_uv0=True,
            )

        # 4. Small forged iron/lead cylindrical sinker weights tucked along the lower footrope edge (surface:iron)
        n_sinkers = (6, 4, 2)[lod]
        sink_segs = (10, 6, 4)[lod]
        for si in range(n_sinkers):
            ang = math.pi * (0.15 + 0.70 * (si / max(1, n_sinkers - 1))) + math.pi
            sx = math.cos(ang) * 0.49
            sy = math.sin(ang) * 0.35
            sz = 0.016
            tang = Vector((-math.sin(ang), math.cos(ang), 0.0)).normalized()
            rot = Vector((0.0, 0.0, 1.0)).rotation_difference(tang).to_matrix().to_4x4()
            mat = Matrix.Translation((sx, sy, sz)) @ rot
            s_prof = (
                [(-0.020, 0.008), (-0.016, 0.013), (0.016, 0.013), (0.020, 0.008)]
                if lod == 0
                else [(-0.020, 0.012), (0.020, 0.012)]
            )
            acc.add_bmesh(
                "surface:iron",
                make_lathe(s_prof, segments=sink_segs, transform=mat),
                f"sinker_{si}",
                preserve_uv0=True,
            )

    solids = [
        solid_frustum_bl(0.0, 0.52, 0.22, 0.42, sides=8),
        solid_frustum_bl(0.14, 0.36, 0.33, 0.20, sides=8, center_xy=(0.06, -0.03)),
    ]
    return export_prop("net_with_floats", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 8. OARS (Pair of 2.80 m Wooden Boat Oars)
# ---------------------------------------------------------------------------

def _build_single_oar(acc: PartAccumulator, tag: str, mat: Matrix) -> None:
    """Build one complete 2.76 m ash/spruce boat oar centered along local X (-1.38 .. +1.38), resting at z >= 0."""
    lod = acc.lod
    bev_segs = (2, 1, 0)[lod]

    # Lofted sculpted wooden oar body: grip (-1.38..-1.22) -> loom (-1.22..-0.60) -> shaft (-0.60..+0.52) -> blade (+0.52..+1.38)
    # Every station is a smooth rounded 12-gon (LOD0), 8-gon (LOD1), or 6-gon (LOD2).
    # Blade has >= 11 mm thickness along spine and >= 9 mm at edges (never paper-thin!).
    n_ring = (12, 8, 6)[lod]
    if lod == 0:
        stations = [
            # (x_m, half_width_y, half_thick_z, squircle_p)
            (-1.380, 0.011, 0.011, 2.0),  # rounded grip end
            (-1.368, 0.017, 0.017, 2.0),  # grip pommel swell
            (-1.240, 0.016, 0.016, 2.0),  # grip shaft
            (-1.205, 0.027, 0.027, 2.8),  # shoulder onto square-chamfered loom
            (-0.680, 0.026, 0.026, 2.4),  # loom end at rowlock leather
            (-0.480, 0.024, 0.024, 2.0),  # round shaft
            (0.180,  0.022, 0.022, 2.0),  # tapered shaft
            (0.520,  0.021, 0.020, 2.0),  # neck entering blade
            (0.680,  0.044, 0.015, 2.4),  # blade flare
            (0.960,  0.064, 0.012, 2.8),  # wide blade mid
            (1.260,  0.068, 0.010, 3.0),  # widest blade section
            (1.362,  0.060, 0.0085, 3.0), # rounded tip shoulder
            (1.380,  0.042, 0.0065, 2.4), # rounded tip end (>= 13 mm thick total)
        ]
    elif lod == 1:
        stations = [
            (-1.380, 0.015, 0.015, 2.0),
            (-1.210, 0.026, 0.026, 2.4),
            (-0.550, 0.024, 0.024, 2.0),
            (0.520,  0.021, 0.020, 2.0),
            (0.960,  0.064, 0.012, 2.6),
            (1.360,  0.062, 0.009, 2.6),
            (1.380,  0.045, 0.007, 2.2),
        ]
    else:
        stations = [
            (-1.380, 0.016, 0.016, 2.0),
            (-1.180, 0.026, 0.026, 2.0),
            (0.520,  0.021, 0.020, 2.0),
            (1.280,  0.066, 0.011, 2.4),
            (1.380,  0.046, 0.008, 2.0),
        ]

    # Center z at +0.039 so the leather button stop (r = 0.039) rests flush at z = 0.000
    z_lift = 0.039
    rings = []
    for xs, hy, hz, p_exp in stations:
        ring = []
        for k in range(n_ring):
            ang = 2.0 * math.pi * k / n_ring
            cy, cz = math.cos(ang), math.sin(ang)
            sy = math.copysign(abs(cy) ** (2.0 / p_exp), cy) * hy
            sz = math.copysign(abs(cz) ** (2.0 / p_exp), cz) * hz
            ring.append((xs, sy, z_lift + sz))
        rings.append(ring)

    acc.add_bmesh(
        "surface:spar",
        make_lofted_solid(rings, transform=mat),
        f"{tag}_wood",
        grain_axis="X",
    )

    # Dark stitched leather oar-leather sleeve + raised leather button collar around rowlock wear zone (-0.72..-0.48)
    l_segs = (14, 8, 6)[lod]
    if lod == 0:
        leather_prof = [
            (-0.730, 0.026),
            (-0.720, 0.030),
            (-0.680, 0.030),
            (-0.668, 0.039),  # raised leather button stop
            (-0.642, 0.039),
            (-0.630, 0.030),
            (-0.490, 0.029),
            (-0.480, 0.025),
        ]
    elif lod == 1:
        leather_prof = [(-0.725, 0.028), (-0.655, 0.038), (-0.485, 0.028)]
    else:
        leather_prof = [(-0.720, 0.032), (-0.490, 0.030)]
    acc.add_bmesh(
        "surface:spar/dark",
        make_lathe(leather_prof, segments=l_segs, center=(0.0, 0.0, z_lift), axis="X", transform=mat),
        f"{tag}_leather",
        grain_axis="X",
        preserve_uv0=True,
    )

    # Beveled copper tip-guard band protecting blade end against stone quays
    acc.add_bmesh(
        "surface:copper",
        make_beveled_box(
            (0.036, 0.118, 0.022),
            center=(1.366, 0.0, z_lift),
            bevel=0.004 if lod < 2 else 0.0,
            bevel_segs=bev_segs,
            transform=mat,
        ),
        f"{tag}_copper_tip",
        grain_axis="Y",
    )


def build_oars(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Pair of 2.76 m wooden boat oars with flat beveled blades, leathers, and copper tip guards (2.82 x 0.09 x 0.34 m).

    Historical ref: David Steel (1794) & RMG ship's jolly-boat / harbor wherry ash oars (9 ft 2 in pair).
    Origin (0, 0, 0) at bottom center on quay (y = 0).
    """
    # Place the two oars side-by-side resting naturally on the quay (slight 3.5 deg angle & staggered ends)
    mat_a = Matrix.Translation((-0.02, -0.095, 0.0)) @ Matrix.Rotation(math.radians(2.2), 4, "Z")
    mat_b = (
        Matrix.Translation((0.02, 0.095, 0.0))
        @ Matrix.Rotation(math.radians(-2.8), 4, "Z")
        @ Matrix.Rotation(math.radians(180.0), 4, "Z")  # heads-to-tails stowage for balanced visual silhouette
    )

    def build_lod(acc: PartAccumulator) -> None:
        _build_single_oar(acc, "oar_a", mat_a)
        _build_single_oar(acc, "oar_b", mat_b)

    solids = [
        solid_oriented_box_bl((0.0, 0.0, 0.040), (1.39, 0.072, 0.040), mat_a),
        solid_oriented_box_bl((0.0, 0.0, 0.040), (1.39, 0.072, 0.040), mat_b),
    ]
    return export_prop("oars", build_lod, solids, out_dir, recipes_dir=recipes_dir)


# ---------------------------------------------------------------------------
# 9. LADDER (Sturdy Timber Quay / Boarding Ladder)
# ---------------------------------------------------------------------------

def build_ladder(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """Sturdy 2.40 m wooden timber quay/boarding ladder with 8 mortised rungs and iron tie-rods (0.48 x 2.40 x 0.09 m).

    Historical ref: Brian Lavery (1987) & Historic England wooden wharf/boarding ladders.
    Stands upright with flat beveled stile feet at y = 0 so level designers can lean it cleanly at any angle.
    Origin (0, 0, 0) at bottom center between the stile feet (y = 0).
    """

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod
        bev_segs = (1, 0, 0)[lod]
        rung_segs = (10, 8, 5)[lod]
        rod_segs = (8, 6, 4)[lod]

        height = 2.40
        half_w_bot = 0.215   # 0.474 m outside width at base
        half_w_top = 0.195   # subtle 20 mm upward taper like real maritime ladders
        stile_t = 0.044      # X thickness
        stile_d = 0.086      # Y depth

        # 1. Two heavy beveled oak/ash stiles running z = 0.0 .. 2.40 m
        tilt_rad = math.atan2(half_w_bot - half_w_top, height)
        for side_idx, sx in enumerate((-1.0, 1.0)):
            cx = sx * 0.5 * (half_w_bot + half_w_top)
            rot = Matrix.Rotation(sx * tilt_rad, 4, "Y")
            mat = Matrix.Translation((cx, 0.0, height * 0.5)) @ rot
            acc.add_bmesh(
                "surface:spar",
                make_beveled_box(
                    (stile_t, stile_d, height - 0.004),
                    bevel=0.007 if lod < 2 else 0.0,
                    bevel_segs=bev_segs,
                    transform=mat,
                ),
                f"stile_{side_idx}",
                grain_axis="Z",
                board_idx=side_idx,
            )

            # Forged iron end-ferrule bands at feet (z = 0.028) & top tips (z = 2.368) to prevent splitting
            for end_idx, (ez, ex_off) in enumerate(((0.030, half_w_bot), (height - 0.032, half_w_top))):
                fmat = Matrix.Translation((sx * ex_off, 0.0, ez)) @ rot
                acc.add_bmesh(
                    "surface:iron",
                    make_beveled_box(
                        (stile_t + 0.010, stile_d + 0.010, 0.048),
                        bevel=0.003 if lod < 2 else 0.0,
                        bevel_segs=bev_segs,
                        transform=fmat,
                    ),
                    f"ferrule_{side_idx}_{end_idx}",
                    grain_axis="Z",
                )

        # 2. Eight sturdy mortised hardwood rungs (spacing 0.28 m from z = 0.22 m to 2.18 m)
        n_rungs = 8
        for ri in range(n_rungs):
            rz = 0.22 + ri * 0.28
            frac = rz / height
            hw = half_w_bot + (half_w_top - half_w_bot) * frac
            # Rung penetrates cleanly into both stiles with subtle thicker middle shoulder on LOD0
            if lod == 0:
                r_prof = [
                    (-hw - 0.012, 0.014),
                    (-hw + 0.018, 0.014),
                    (-hw + 0.034, 0.018),
                    (hw - 0.034, 0.018),
                    (hw - 0.018, 0.014),
                    (hw + 0.012, 0.014),
                ]
            else:
                r_prof = [(-hw - 0.008, 0.017), (hw + 0.008, 0.017)]
            acc.add_bmesh(
                "surface:spar",
                make_lathe(r_prof, segments=rung_segs, center=(0.0, 0.0, rz), axis="X"),
                f"rung_{ri}",
                grain_axis="X",
                preserve_uv0=True,
            )

        # 3. Two forged wrought-iron tie-rods beneath rungs 2 and 7 with exterior washers & square nuts
        for ti, tz in enumerate((0.22 + 1 * 0.28 - 0.038, 0.22 + 6 * 0.28 - 0.038)):
            frac = tz / height
            hw = half_w_bot + (half_w_top - half_w_bot) * frac + stile_t * 0.5 + 0.018
            acc.add_bmesh(
                "surface:iron",
                make_lathe([(-hw, 0.0075), (hw, 0.0075)], segments=rod_segs, center=(0.0, 0.0, tz), axis="X"),
                f"tie_rod_{ti}",
                grain_axis="X",
            )
            if lod == 0:
                for side_idx, sx in enumerate((-1.0, 1.0)):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box(
                            (0.016, 0.024, 0.024),
                            center=(sx * (hw - 0.008), 0.0, tz),
                            bevel=0.003,
                            bevel_segs=1,
                        ),
                        f"tie_nut_{ti}_{side_idx}",
                    )

    solids = [
        solid_box_bl((-0.205, 0.0, 1.20), (0.035, 0.050, 1.20)),
        solid_box_bl((0.205, 0.0, 1.20), (0.035, 0.050, 1.20)),
        solid_box_bl((0.0, 0.0, 1.20), (0.180, 0.028, 1.05)),
    ]
    return export_prop("ladder", build_lod, solids, out_dir, recipes_dir=recipes_dir)
