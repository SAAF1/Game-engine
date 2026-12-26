"""Batch 3 Ship Hero Prop: boat_on_chocks (16-ft Royal Navy jolly boat on curved oak deck chocks)."""

from __future__ import annotations

import math
from pathlib import Path

import bmesh
from mathutils import Matrix, Vector

from .common import (
    PartAccumulator,
    box_solid_gltf,
    export_prop,
    make_beveled_box,
    make_extruded_poly,
    make_tube,
    set_smooth,
)

# Parametric hull constants (16-ft / 4.88 m jolly boat, 1.62 m beam, bow at +Y, flat transom stern at -Y).
BOAT_LEN = 4.88
HALF_LEN = BOAT_LEN * 0.5  # 2.44 m
HALF_BEAM_MAX = 0.81
KEEL_BASE_Z = 0.28         # keel bottom above deck (sits cleanly on oak chocks)
WALL_T = 0.032             # real 32 mm carvel hull planking thickness
CHOCK_YS = (-1.18, 1.06)   # fore & aft curved oak chock stations


def _hull_station(t: float) -> tuple[float, float, float, float]:
    """Return (y, half_beam_at_gunwale, keel_z, sheer_z) for normalized station t in [0 (stern), 1 (bow)]."""
    y = -HALF_LEN + BOAT_LEN * t
    # Stern has wide wineglass transom (~0.50 m half beam); bow pinches smoothly to stempost (>= 0.045 m for solid cap).
    if t < 0.55:
        u = t / 0.55
        beam = HALF_BEAM_MAX * (0.60 + 0.40 * math.sin(u * math.pi * 0.5))
    else:
        u = (t - 0.55) / 0.45
        beam = HALF_BEAM_MAX * max(0.055, math.cos(u * math.pi * 0.5) ** 0.82)
    # Gentle rocker curve rising toward sternpost and stempost.
    rocker = 0.14 * ((t - 0.46) / 0.54) ** 2
    keel_z = KEEL_BASE_Z + rocker
    # Classic sweeping sheer line lifting at bow and stern.
    sheer_z = KEEL_BASE_Z + 0.60 + 0.18 * ((t - 0.48) / 0.52) ** 2 + (0.04 * (t ** 3))
    return (y, beam, keel_z, sheer_z)


def _hull_point(t: float, s: float, inset: float = 0.0) -> Vector:
    """Point on hull surface: s in [-1 (port gunwale), 0 (keel), +1 (starboard gunwale)]."""
    y, beam, keel_z, sheer_z = _hull_station(t)
    depth = sheer_z - keel_z
    a = abs(s)
    # Soft round-bilge cross-section (flat floor + rounded bilge + slight tumblehome flare near gunwale).
    x_mag = max(0.015, beam * (a ** 0.68) - inset * (0.35 + 0.65 * a))
    z = keel_z + depth * (a ** 1.72) + inset * (1.0 - a) * 0.90
    if s < 0:
        x_mag = -x_mag
    elif s == 0:
        x_mag = 0.0
    return Vector((x_mag, y, z))


def _make_hull_shell_bmesh(n_stations: int, n_cross: int) -> bmesh.types.BMesh:
    """Watertight double-walled hull shell with real WALL_T thickness, closed gunwales, bow stem, and transom."""
    bm = bmesh.new()
    s_vals = [-1.0 + 2.0 * j / (n_cross - 1) for j in range(n_cross)]
    outer_rings: list[list[bmesh.types.BMVert]] = []
    inner_rings: list[list[bmesh.types.BMVert]] = []

    for i in range(n_stations):
        t = i / (n_stations - 1)
        outer_rings.append([bm.verts.new(_hull_point(t, s, inset=0.0)) for s in s_vals])
        inner_rings.append([bm.verts.new(_hull_point(t, s, inset=WALL_T)) for s in s_vals])

    # Outer & inner planking surfaces
    for i in range(n_stations - 1):
        for j in range(n_cross - 1):
            # Outer face
            f_out = bm.faces.new([
                outer_rings[i][j],
                outer_rings[i][j + 1],
                outer_rings[i + 1][j + 1],
                outer_rings[i + 1][j],
            ])
            f_out.smooth = True
            # Inner face (reversed winding)
            f_in = bm.faces.new([
                inner_rings[i][j],
                inner_rings[i + 1][j],
                inner_rings[i + 1][j + 1],
                inner_rings[i][j + 1],
            ])
            f_in.smooth = True

        # Port & starboard solid gunwale top caps closing outer to inner
        f_p = bm.faces.new([outer_rings[i][0], outer_rings[i + 1][0], inner_rings[i + 1][0], inner_rings[i][0]])
        f_p.smooth = False
        f_s = bm.faces.new([outer_rings[i][-1], inner_rings[i][-1], inner_rings[i + 1][-1], outer_rings[i + 1][-1]])
        f_s.smooth = False

    # Close stern (i=0) and bow (i=-1) rims cleanly into watertight solid walls
    for end_i, flip in ((0, False), (n_stations - 1, True)):
        for j in range(n_cross - 1):
            quad = [outer_rings[end_i][j], inner_rings[end_i][j], inner_rings[end_i][j + 1], outer_rings[end_i][j + 1]]
            bm.faces.new(list(reversed(quad)) if flip else quad).smooth = False

    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return bm


def _make_solid_transom_bmesh(n_cross: int) -> bmesh.types.BMesh:
    """Watertight solid oak wineglass transom closing the stern cavity."""
    s_vals = [-1.0 + 2.0 * j / (n_cross - 1) for j in range(n_cross)]
    pts_outer = [_hull_point(0.0, s, inset=0.010) for s in s_vals]
    # Extrude backward 0.05 m in Y as a closed beveled plank
    bm = bmesh.new()
    front = [bm.verts.new((p.x, p.y + 0.055, p.z)) for p in pts_outer]
    back = [bm.verts.new((p.x, p.y - 0.005, p.z)) for p in pts_outer]
    bm.faces.new(front)
    bm.faces.new(list(reversed(back)))
    m = len(pts_outer)
    for j in range(m):
        jn = (j + 1) % m
        bm.faces.new([front[j], front[jn], back[jn], back[j]])
    bm.normal_update()
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    set_smooth(bm, True)
    return bm


def _make_chock_bmesh(y_chock: float, width_y: float = 0.14, n_curve: int = 11) -> bmesh.types.BMesh:
    """Curved oak deck chock whose saddle arc matches the exact outer hull cross-section at `y_chock`."""
    t = (y_chock + HALF_LEN) / BOAT_LEN
    _, beam, keel_z, _ = _hull_station(t)
    half_w = max(0.56, beam * 0.90)
    # Build 2D (x, z) profile CCW: flat deck base -> vertical outer cheeks -> concave hull-mating saddle
    pts_2d: list[tuple[float, float]] = [(-half_w, 0.0), (half_w, 0.0), (half_w, keel_z + 0.16)]
    for k in range(n_curve):
        s = 0.72 - 1.44 * k / (n_curve - 1)
        p = _hull_point(t, s, inset=-0.004)
        # Keep saddle top strictly below/flush with hull exterior and >= 0.10 m above deck
        pts_2d.append((max(-half_w + 0.04, min(half_w - 0.04, p.x)), max(0.14, p.z)))
    pts_2d.append((-half_w, keel_z + 0.16))
    # Rotate (x, z) extrusion along Y centered at y_chock
    mat = Matrix.Translation((0.0, y_chock, 0.0)) @ Matrix.Rotation(math.pi / 2.0, 4, "X")
    return make_extruded_poly(pts_2d, -width_y * 0.5, width_y * 0.5, bevel=0.010, bevel_segs=1, matrix=mat)


def build_boat_on_chocks(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """16-ft carvel ship's jolly boat seated flush on curved oak deck chocks with ribs, thwarts, knees, and breast hook."""
    name = "boat_on_chocks"
    lods: dict[int, PartAccumulator] = {}

    for lod in (0, 1, 2):
        acc = PartAccumulator(name, lod)
        bev_segs = 1 if lod == 0 else 0

        # 1. Double-walled watertight hull shell (painted ochre outside/planking)
        n_st = 16 if lod == 0 else (10 if lod == 1 else 4)
        n_cr = 11 if lod == 0 else (7 if lod == 1 else 3)
        acc.add_bmesh(
            "surface:painted/ochre",
            _make_hull_shell_bmesh(n_st, n_cr),
            "hull_shell",
            grain_axis="Y",
        )

        # 2. Solid oak transom stern closing the boat aft
        acc.add_bmesh(
            "surface:spar/dark",
            _make_solid_transom_bmesh(11 if lod == 0 else (7 if lod == 1 else 3)),
            "transom",
            grain_axis="X",
        )

        # 3. Proud outer keel timber + curved bow stempost (dark oak)
        if lod <= 1:
            keel_pts = [_hull_point(i / 10.0, 0.0, inset=-0.025) for i in range(11)]
            keel_pts = [(p.x, p.y, max(0.20, p.z - 0.03)) for p in keel_pts]
            stem_pts = [
                keel_pts[-1],
                (0.0, HALF_LEN + 0.02, KEEL_BASE_Z + 0.34),
                (0.0, HALF_LEN + 0.03, KEEL_BASE_Z + 0.62),
                (0.0, HALF_LEN + 0.02, KEEL_BASE_Z + 0.86),
            ]
            acc.add_bmesh(
                "surface:spar/dark",
                make_tube(keel_pts + stem_pts[1:], 0.038, radial_segs=6 if lod == 0 else 4),
                "keel_and_stem",
            )
            rail_n = 15 if lod == 0 else 9
            for side, s in (("p", -1.0), ("s", 1.0)):
                rail_pts = [_hull_point(i / (rail_n - 1), s, inset=0.008) for i in range(rail_n)]
                rail_pts = [(p.x, p.y, p.z + 0.012) for p in rail_pts]
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_tube(rail_pts, 0.032, radial_segs=6 if lod == 0 else 4),
                    f"gunwale_{side}",
                )

        # 4. Curved oak deck chocks resting squarely at z = 0, carved flush to hull contour
        for idx, cy in enumerate(CHOCK_YS):
            if lod <= 1:
                acc.add_bmesh(
                    "surface:spar/dark",
                    _make_chock_bmesh(cy, width_y=0.14, n_curve=11 if lod == 0 else 7),
                    f"chock_{idx}",
                    grain_axis="X",
                )
            else:
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_beveled_box((1.38, 0.14, 0.30), center=(0.0, cy, 0.15), bevel=0.0, bevel_segs=0),
                    f"chock_{idx}",
                    grain_axis="X",
                )
            if lod == 0:
                for sx in (-0.52, 0.52):
                    acc.add_bmesh(
                        "surface:iron",
                        make_beveled_box((0.028, 0.028, 0.022), center=(sx, cy, 0.09), bevel=0.004, bevel_segs=1),
                        f"chock_bolt_{idx}_{sx:.2f}",
                    )

        # 5. Interior curved bent-oak ribs / frames (9 frames on LOD0, 4 on LOD1)
        if lod <= 1:
            rib_ts = [0.14, 0.23, 0.32, 0.41, 0.50, 0.59, 0.68, 0.77, 0.86] if lod == 0 else [0.22, 0.40, 0.58, 0.76]
            s_rib = [-0.94 + 1.88 * j / (8 if lod == 0 else 6) for j in range(9 if lod == 0 else 7)]
            for r_idx, rt in enumerate(rib_ts):
                pts = [_hull_point(rt, sr, inset=WALL_T + 0.018) for sr in s_rib]
                acc.add_bmesh(
                    "surface:spar/dark",
                    make_tube(pts, 0.018, radial_segs=4),
                    f"rib_{r_idx}",
                )

        # 6. Slatted floorboards / keelson + 5 beveled oak thwarts (rowing benches) + stern sheets
        acc.add_bmesh(
            "surface:deck",
            make_beveled_box((0.46, 3.05, 0.030), center=(0.0, -0.10, KEEL_BASE_Z + 0.13), bevel=0.006, bevel_segs=bev_segs),
            "floorboards",
            grain_axis="Y",
        )
        thwart_ts = [0.24, 0.40, 0.56, 0.72, 0.85] if lod <= 1 else [0.45]
        for th_i, tt in enumerate(thwart_ts):
            ty, beam, keel_z, sheer_z = _hull_station(tt)
            tz = sheer_z - 0.17
            span_w = max(0.38, beam * 1.66)
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((span_w, 0.24, 0.032), center=(0.0, ty, tz), bevel=0.006, bevel_segs=bev_segs),
                f"thwart_{th_i}",
                grain_axis="X",
            )
            # Lodging knees bracing thwart ends to hull interior (LOD0)
            if lod == 0:
                for side_x in (-1.0, 1.0):
                    kx = side_x * (span_w * 0.44)
                    acc.add_bmesh(
                        "surface:spar/dark",
                        make_beveled_box((0.08, 0.11, 0.042), center=(kx, ty + 0.08, tz - 0.015), bevel=0.006, bevel_segs=1),
                        f"knee_{th_i}_{side_x:.0f}",
                    )

        # Stern-sheets bench & carved bow breast hook
        if lod <= 1:
            acc.add_bmesh(
                "surface:deck",
                make_beveled_box((0.92, 0.56, 0.034), center=(0.0, -HALF_LEN + 0.36, KEEL_BASE_Z + 0.56), bevel=0.006, bevel_segs=bev_segs),
                "stern_sheets",
                grain_axis="X",
            )
            bh_pts = [(-0.26, HALF_LEN - 0.52), (0.26, HALF_LEN - 0.52), (0.04, HALF_LEN - 0.05), (-0.04, HALF_LEN - 0.05)]
            acc.add_bmesh(
                "surface:spar/dark",
                make_extruded_poly(bh_pts, KEEL_BASE_Z + 0.72, KEEL_BASE_Z + 0.79, bevel=0.008, bevel_segs=bev_segs),
                "breast_hook",
                grain_axis="Y",
            )

        # 7. Bow & stern forged iron lifting ringbolts (and ensures iron material present on all 3 LODs)
        for end_name, ey, ez in (("bow", HALF_LEN - 0.14, KEEL_BASE_Z + 0.79), ("stern", -HALF_LEN + 0.14, KEEL_BASE_Z + 0.62)):
            acc.add_bmesh(
                "surface:iron",
                make_beveled_box((0.048, 0.048, 0.065), center=(0.0, ey, ez), bevel=0.006, bevel_segs=bev_segs),
                f"ringbolt_{end_name}",
            )

        lods[lod] = acc

    # 6 convex collision solids approximating the open hull cavity + both deck chocks
    solids = [
        box_solid_gltf((0.0, CHOCK_YS[0], 0.16), (1.42, 0.16, 0.32)),
        box_solid_gltf((0.0, CHOCK_YS[1], 0.16), (1.36, 0.16, 0.32)),
        box_solid_gltf((0.0, -0.35, 0.42), (1.28, 3.60, 0.24)),   # hull bottom bilge
        box_solid_gltf((-0.72, -0.25, 0.70), (0.14, 3.70, 0.42)), # port side wall
        box_solid_gltf((0.72, -0.25, 0.70), (0.14, 3.70, 0.42)),  # starboard side wall
        box_solid_gltf((0.0, 1.90, 0.68), (0.78, 1.15, 0.56)),    # bow section
    ]
    return export_prop(name, lods, solids, out_dir, recipes_dir=recipes_dir, lod_screen_heights=(0.35, 0.12, 0.0))
