"""Batch-1 rigging props: single_block, double_block, deadeye_pair (Steel 1794, Lees 1979)."""

from __future__ import annotations

import math
from pathlib import Path

import bpy
import bmesh
from mathutils import Euler, Matrix, Vector

from .common import (
    PartAccumulator,
    bevel_sharp_edges,
    export_prop,
    make_beveled_box,
    make_extruded_poly,
    make_hollow_ring,
    make_lathe,
    make_tube,
    set_smooth_by_angle,
    solid_box_bl,
    solid_frustum_bl,
    solid_hull_bl,
)


def _oval_outline(rx: float, rz: float, n: int) -> list[tuple[float, float]]:
    """Oval shell outline in (x, z) plane, slightly fuller at crown (top +z) than arse (-z)."""
    pts = []
    for k in range(n):
        ang = 2.0 * math.pi * k / n
        c, s = math.cos(ang), math.sin(ang)
        # Subtle pear/egg fullness toward the crown (+z) per Steel's block patterns
        widen = 1.0 + 0.05 * s
        pts.append((c * rx * widen, s * rz))
    return pts


def _make_block_cheek(
    rx: float,
    rz: float,
    y_center: float,
    thick: float,
    z_center: float,
    n_seg: int,
    bevel: float,
    bevel_segs: int,
    strop_groove: float = 0.0,
) -> bmesh.types.BMesh:
    """Watertight oval block cheek (lies in XZ plane, thickness along Y)."""
    pts = _oval_outline(rx, rz, n_seg)
    # Build in XY then rotate to XZ (+Y thickness)
    rot = Matrix.Rotation(math.pi / 2.0, 4, "X")
    trans = Matrix.Translation((0.0, y_center, z_center)) @ rot
    bm = make_extruded_poly(pts, -thick * 0.5, thick * 0.5, bevel=bevel, bevel_segs=bevel_segs, transform=trans)
    if strop_groove > 0.0:
        # Subtle longitudinal strop-score indentation along outer x edges of cheek
        for v in bm.verts:
            if abs(v.co.y - y_center) < thick * 0.25 and abs(v.co.x) > rx * 0.88:
                v.co.x *= 1.0 - strop_groove
    bm.normal_update()
    return bm


def _make_sheave(
    radius: float,
    thick: float,
    y_center: float,
    z_center: float,
    segments: int,
    lod: int,
) -> bmesh.types.BMesh:
    """Lignum-vitae grooved pulley sheave (axis along Y) with hub coak and rope score."""
    ht = thick * 0.5
    r_groove = radius - (0.011 if lod == 0 else 0.008)
    r_hub = radius * 0.28
    if lod == 0:
        profile = [
            (-ht, r_hub * 0.55),
            (-ht - 0.002, r_hub),
            (-ht, r_hub * 1.15),
            (-ht, radius * 0.90),
            (-ht + 0.003, radius),
            (-ht * 0.55, radius),
            (-ht * 0.25, r_groove),
            (ht * 0.25, r_groove),
            (ht * 0.55, radius),
            (ht - 0.003, radius),
            (ht, radius * 0.90),
            (ht, r_hub * 1.15),
            (ht + 0.002, r_hub),
            (ht, r_hub * 0.55),
        ]
    elif lod == 1:
        profile = [
            (-ht, r_hub * 0.6),
            (-ht, radius),
            (-ht * 0.3, r_groove),
            (ht * 0.3, r_groove),
            (ht, radius),
            (ht, r_hub * 0.6),
        ]
    else:
        profile = [
            (-ht, r_hub * 0.6),
            (-ht, radius),
            (ht, radius),
            (ht, r_hub * 0.6),
        ]
    return make_lathe(profile, segments=segments, center=(0.0, y_center, z_center), axis="Y")


def _make_forged_hook(
    top_eye_z: float,
    hook_radius: float,
    bar_r: float,
    lod: int,
) -> bmesh.types.BMesh:
    """Forged iron hanging hook whose inside crown sits cleanly at z = 0 (origin)."""
    # Hook curves from stem at (0, 0, top_eye_z) up to inside crown at (0, 0, 0) and around into bill
    steps = [16, 10, 6][lod]
    r_segs = [7, 5, 4][lod]
    pts = []
    # Stem rises from thimble eye up to bend
    z_stem0 = top_eye_z
    z_center = -hook_radius - bar_r
    # Stem vertical then into C-curve whose top inner surface touches z = 0
    # Center of hook arc is at (x = hook_radius * 0.15, z = -hook_radius - bar_r)
    cx = 0.0
    cz = -(hook_radius + bar_r)
    # Start at stem base below center, sweep up left side, over top (+z = -bar_r), down right side to bill
    pts.append((0.0, 0.0, z_stem0))
    pts.append((-hook_radius * 0.32, 0.0, z_stem0 + (cz - z_stem0) * 0.45))
    # Arc from angle 210 deg up through +90 deg (top) to -25 deg (bill)
    a_start = math.radians(210.0)
    a_end = math.radians(-25.0)
    for i in range(steps + 1):
        t = i / steps
        ang = a_start + (a_end - a_start) * t
        rx = hook_radius * (1.0 + 0.12 * math.sin(t * math.pi))
        rz = hook_radius
        x = cx + math.cos(ang) * rx
        z = cz + math.sin(ang) * rz
        pts.append((x, 0.0, z))
    # Gentle outward bill flare following the curve tangent so bend radius stays > bar_r
    p_end = Vector(pts[-1])
    p_prev = Vector(pts[-2])
    tang = (p_end - p_prev).normalized()
    bill_dir = (tang + Vector((0.35, 0.0, 0.10))).normalized()
    pts.append(tuple(p_end + bill_dir * (hook_radius * 0.36)))

    def rad_fn(t: float) -> float:
        # Thicker in the load-bearing back/crown, tapered at the bill tip
        if t > 0.85:
            return bar_r * (1.0 - 0.35 * ((t - 0.85) / 0.15))
        return bar_r * (0.95 + 0.25 * math.sin(t * math.pi))

    return make_tube(pts, rad_fn, radial_segs=r_segs, closed=False, cap_style="round")


def _make_strop_loop(
    rx: float,
    rz: float,
    z_center: float,
    z_thimble: float,
    rope_r: float,
    lod: int,
) -> list[tuple[float, float, float]]:
    """Closed rope strop path: circular arc around top thimble smoothly joined to block shell perimeter."""
    n_top = [10, 6, 4][lod]
    n_bot = [16, 10, 6][lod]
    top_r = max(rope_r * 2.4, rx * 0.42)
    shell_rx = rx + rope_r * 0.55
    shell_rz = rz + rope_r * 0.65
    pts: list[tuple[float, float, float]] = []

    # Top semicircular arc around thimble (+20 deg -> +160 deg) with guaranteed radius top_r > 2 * rope_r
    for i in range(n_top + 1):
        ang = math.radians(15.0) + math.radians(150.0) * (i / n_top)
        pts.append((math.cos(ang) * top_r, 0.0, z_thimble + math.sin(ang) * top_r))

    # Bottom elliptical arc around shell (+155 deg -> +385 deg, wrapping through -90 deg arse)
    for i in range(n_bot + 1):
        ang = math.radians(155.0) + math.radians(230.0) * (i / n_bot)
        pts.append((math.cos(ang) * shell_rx, 0.0, z_center + math.sin(ang) * shell_rz))

    return pts


def _build_block_common(
    acc: PartAccumulator,
    shell_len: float,
    shell_w: float,
    sheave_count: int,
    sheave_thick: float,
    cheek_thick: float,
    rope_r: float,
    hook_r: float,
    hook_bar_r: float,
) -> None:
    """Build either a single-sheave or double-sheave naval pulley block hanging from z = 0."""
    lod = acc.lod
    rx = shell_w * 0.5
    rz = shell_len * 0.5
    sheave_r = shell_len * 0.335
    mid_thick = cheek_thick * 0.78 if sheave_count == 2 else 0.0
    mortise_w = sheave_thick + 0.008

    # Position vertically so hook inside crown is at z = 0
    # Hook stem meets thimble at z_thimble
    z_thimble = -(2.0 * hook_r + 2.4 * hook_bar_r + 0.022)
    z_shell = z_thimble - rz - 0.052

    n_oval = [18, 10, 8][lod]
    bevel_w = [0.006, 0.003, 0.0][lod]
    bevel_s = [1, 1, 0][lod]

    # Compute Y positions of cheeks and sheaves
    if sheave_count == 1:
        total_y = 2.0 * cheek_thick + mortise_w
        cheek_ys = [-(mortise_w * 0.5 + cheek_thick * 0.5), (mortise_w * 0.5 + cheek_thick * 0.5)]
        sheave_ys = [0.0]
        cheek_thicks = [cheek_thick, cheek_thick]
    else:
        total_y = 2.0 * cheek_thick + mid_thick + 2.0 * mortise_w
        sheave_off = mid_thick * 0.5 + mortise_w * 0.5
        outer_y = mid_thick * 0.5 + mortise_w + cheek_thick * 0.5
        cheek_ys = [-outer_y, 0.0, outer_y]
        cheek_thicks = [cheek_thick, mid_thick, cheek_thick]
        sheave_ys = [-sheave_off, sheave_off]

    if lod == 2:
        # LOD2: clean single solid oval shell + lean sheave disc + strop + hook (<= 270 tris)
        bm_shell = _make_block_cheek(rx, rz, 0.0, total_y, z_shell, 8, 0.0, 0)
        acc.add_bmesh("surface:spar", bm_shell, "shell_lod2", grain_axis="Z")

        bm_sh2 = make_lathe([(-sheave_thick * 0.5, sheave_r), (sheave_thick * 0.5, sheave_r)], segments=6, center=(0.0, 0.0, z_shell), axis="Y")
        acc.add_bmesh("surface:spar/dark", bm_sh2, "sheave_lod2", grain_axis="X", preserve_uv0=True)

        strop_pts = _make_strop_loop(rx, rz, z_shell, z_thimble, rope_r, 2)
        bm_strop = make_tube(strop_pts, rope_r, radial_segs=4, closed=True)
        acc.add_bmesh("surface:rope/tarred", bm_strop, "strop", grain_axis="Z", preserve_uv0=True)

        bm_hook = _make_forged_hook(z_thimble, hook_r, hook_bar_r, 2)
        acc.add_bmesh("surface:iron", bm_hook, "hook", grain_axis="Z", preserve_uv0=True)
        return

    # 1. Outer & middle wooden cheeks (surface:spar)
    for idx, (cy, ct) in enumerate(zip(cheek_ys, cheek_thicks)):
        bm_c = _make_block_cheek(rx, rz, cy, ct, z_shell, n_oval, bevel_w, bevel_s, strop_groove=0.025 if lod == 0 else 0.0)
        acc.add_bmesh("surface:spar", bm_c, f"cheek_{idx}", grain_axis="Z", wear_edge=0.84)

    # 2. Crown (top) and arse (bottom) mortise bridge spacers joining cheeks solidly inside oval silhouette
    spacer_y = total_y - cheek_thick * 1.15
    spacer_x = shell_w * 0.46
    spacer_z = (rz - sheave_r - 0.008)
    for tag, zs in (("crown_bridge", z_shell + rz - spacer_z * 0.72), ("arse_bridge", z_shell - rz + spacer_z * 0.72)):
        bm_b = make_beveled_box(
            (spacer_x, spacer_y, spacer_z * 0.92),
            center=(0.0, 0.0, zs),
            bevel=bevel_w * 0.65 if lod == 0 else 0.0,
            bevel_segs=bevel_s if lod == 0 else 0,
        )
        acc.add_bmesh("surface:spar", bm_b, tag, grain_axis="X", wear_edge=0.78)

    # 3. Grooved lignum-vitae sheaves (surface:spar/dark)
    sh_segs = [18, 10, 8][lod]
    for idx, sy in enumerate(sheave_ys):
        bm_s = _make_sheave(sheave_r, sheave_thick, sy, z_shell, sh_segs, lod)
        acc.add_bmesh("surface:spar/dark", bm_s, f"sheave_{idx}", grain_axis="X", preserve_uv0=True, wear_edge=0.72)

    # 4. Iron axle pin protruding cleanly through cheeks with beveled heads (surface:iron)
    pin_r = 0.011 if sheave_count == 1 else 0.014
    pin_hy = total_y * 0.5 + 0.008
    pin_segs = [12, 6, 6][lod]
    if lod == 0:
        pin_prof = [
            (-pin_hy, pin_r * 0.8),
            (-pin_hy + 0.003, pin_r * 1.25),
            (-pin_hy + 0.010, pin_r * 1.25),
            (-pin_hy + 0.012, pin_r),
            (pin_hy - 0.012, pin_r),
            (pin_hy - 0.010, pin_r * 1.25),
            (pin_hy - 0.003, pin_r * 1.25),
            (pin_hy, pin_r * 0.8),
        ]
    else:
        pin_prof = [(-pin_hy, pin_r * 1.1), (pin_hy, pin_r * 1.1)]
    bm_pin = make_lathe(pin_prof, segments=pin_segs, center=(0.0, 0.0, z_shell), axis="Y")
    acc.add_bmesh("surface:iron", bm_pin, "axle_pin", grain_axis="Y", preserve_uv0=True, wear_edge=0.85)

    # 5. Tarred hemp strop wrapping shell & gathering to top thimble (surface:rope/tarred)
    strop_pts = _make_strop_loop(rx, rz, z_shell, z_thimble, rope_r, lod)
    r_segs = [7, 5, 4][lod]
    bm_strop = make_tube(
        strop_pts,
        rope_r,
        radial_segs=r_segs,
        closed=True,
        twist_lobes=3 if lod == 0 else 0,
        twist_amp=0.12,
        twist_pitch=rope_r * 7.0,
    )
    acc.add_bmesh("surface:rope/tarred", bm_strop, "strop", grain_axis="Z", preserve_uv0=True, wear_edge=0.65)

    # Seizing turns binding the neck between crown and thimble
    z_seize = z_shell + rz + 0.022
    if lod == 0:
        for k in range(3):
            zk = z_seize - 0.009 + k * 0.009
            seize_pts = [
                (math.cos(2 * math.pi * i / 10) * (rope_r * 2.15), math.sin(2 * math.pi * i / 10) * (rope_r * 1.25), zk)
                for i in range(10)
            ]
            bm_sz = make_tube(seize_pts, rope_r * 0.42, radial_segs=5, closed=True)
            acc.add_bmesh("surface:rope/tarred", bm_sz, f"seizing_{k}", grain_axis="X", preserve_uv0=True)
    elif lod == 1:
        seize_pts = [
            (math.cos(2 * math.pi * i / 8) * (rope_r * 2.15), math.sin(2 * math.pi * i / 8) * (rope_r * 1.25), z_seize)
            for i in range(8)
        ]
        bm_sz = make_tube(seize_pts, rope_r * 0.65, radial_segs=4, closed=True)
        acc.add_bmesh("surface:rope/tarred", bm_sz, "seizing_0", grain_axis="X", preserve_uv0=True)

    # Lower becket rope eye at the arse (bottom) for standing part of tackle
    z_becket = z_shell - rz - rope_r * 1.65
    beck_r = rope_r * 1.7
    b_n = 12 if lod == 0 else 8
    b_pts = [
        (math.cos(2 * math.pi * i / b_n) * beck_r, 0.0, z_becket + math.sin(2 * math.pi * i / b_n) * beck_r)
        for i in range(b_n)
    ]
    bm_bk = make_tube(b_pts, rope_r * 0.65, radial_segs=5 if lod == 0 else 4, closed=True)
    acc.add_bmesh("surface:rope/tarred", bm_bk, "becket", grain_axis="Z", preserve_uv0=True)

    # 6. Iron thimble ring seated inside top strop eye (surface:iron)
    thimble_r = 0.022 if sheave_count == 1 else 0.026
    th_segs = 12 if lod == 0 else 8
    th_pts = [
        (math.cos(2 * math.pi * i / th_segs) * thimble_r, 0.0, z_thimble + math.sin(2 * math.pi * i / th_segs) * thimble_r)
        for i in range(th_segs)
    ]
    bm_th = make_tube(th_pts, rope_r * 0.52, radial_segs=5 if lod == 0 else 4, closed=True)
    acc.add_bmesh("surface:iron", bm_th, "thimble", grain_axis="Z", preserve_uv0=True)

    # 7. Forged iron hanging hook attached cleanly to top thimble, inside crown at z = 0 (surface:iron)
    bm_hook = _make_forged_hook(z_thimble + thimble_r * 0.75, hook_r, hook_bar_r, lod)
    acc.add_bmesh("surface:iron", bm_hook, "hook", grain_axis="Z", preserve_uv0=True, wear_edge=0.88)


def build_single_block(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """8-inch Royal Navy single-sheave rigging pulley block (Steel 1794)."""
    shell_len, shell_w = 0.205, 0.140
    sheave_t, cheek_t = 0.032, 0.024
    rope_r, hook_r, hook_bar_r = 0.0115, 0.028, 0.0085
    z_thimble = -(2.0 * hook_r + 2.4 * hook_bar_r + 0.022)
    z_shell = z_thimble - shell_len * 0.5 - 0.052
    total_y = 2.0 * cheek_t + sheave_t + 0.008

    solids = [
        solid_box_bl((0.0, 0.0, z_shell), (shell_w * 0.5 + rope_r, total_y * 0.5 + 0.006, shell_len * 0.5 + rope_r * 1.8)),
        solid_box_bl((0.005, 0.0, z_thimble * 0.5), (hook_r * 1.25, hook_bar_r * 1.8, abs(z_thimble) * 0.55)),
    ]

    return export_prop(
        "single_block",
        lambda acc: _build_block_common(acc, shell_len, shell_w, 1, sheave_t, cheek_t, rope_r, hook_r, hook_bar_r),
        solids,
        out_dir,
        lod_screen_heights=(0.24, 0.08, 0.0),
        recipes_dir=recipes_dir,
    )


def build_double_block(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """10-inch Royal Navy double-sheave rigging pulley block (Steel 1794, Lees 1979)."""
    shell_len, shell_w = 0.255, 0.178
    sheave_t, cheek_t = 0.034, 0.026
    rope_r, hook_r, hook_bar_r = 0.014, 0.034, 0.0105
    z_thimble = -(2.0 * hook_r + 2.4 * hook_bar_r + 0.022)
    z_shell = z_thimble - shell_len * 0.5 - 0.052
    total_y = 2.0 * cheek_t + cheek_t * 0.78 + 2.0 * (sheave_t + 0.008)

    solids = [
        solid_box_bl((0.0, 0.0, z_shell), (shell_w * 0.5 + rope_r, total_y * 0.5 + 0.006, shell_len * 0.5 + rope_r * 1.8)),
        solid_box_bl((0.006, 0.0, z_thimble * 0.5), (hook_r * 1.25, hook_bar_r * 1.8, abs(z_thimble) * 0.55)),
    ]

    return export_prop(
        "double_block",
        lambda acc: _build_block_common(acc, shell_len, shell_w, 2, sheave_t, cheek_t, rope_r, hook_r, hook_bar_r),
        solids,
        out_dir,
        lod_screen_heights=(0.28, 0.09, 0.0),
        recipes_dir=recipes_dir,
    )


def _make_pierced_deadeye(
    radius: float,
    thick: float,
    hole_ring_r: float,
    hole_r: float,
    z_center: float,
    point_up: bool,
    lod: int,
) -> bmesh.types.BMesh:
    """Watertight lenticular grooved deadeye with 3 flared beveled through-holes (Boolean EXACT on LOD0/1)."""
    ht = thick * 0.5
    r_gr = radius - 0.015
    segs = [18, 10, 8][lod]
    if lod == 0:
        profile = [
            (-ht, radius * 0.45),
            (-ht * 0.96, radius * 0.72),
            (-ht * 0.78, radius * 0.96),
            (-ht * 0.50, radius),
            (-ht * 0.28, r_gr),
            (ht * 0.28, r_gr),
            (ht * 0.50, radius),
            (ht * 0.78, radius * 0.96),
            (ht * 0.96, radius * 0.72),
            (ht, radius * 0.45),
        ]
    elif lod == 1:
        profile = [
            (-ht, radius * 0.55),
            (-ht * 0.70, radius),
            (-ht * 0.25, r_gr),
            (ht * 0.25, r_gr),
            (ht * 0.70, radius),
            (ht, radius * 0.55),
        ]
    else:
        # LOD2 solid grooved disc (<= 64 tris per deadeye)
        profile = [
            (-ht, radius * 0.65),
            (-ht * 0.55, radius),
            (ht * 0.55, radius),
            (ht, radius * 0.65),
        ]
        return make_lathe(profile, segments=segs, center=(0.0, 0.0, z_center), axis="Y")

    # Use Blender's EXACT boolean modifier on temporary objects to carve 3 flared lanyard holes cleanly
    bm_disc = make_lathe(profile, segments=segs, center=(0.0, 0.0, z_center), axis="Y")
    me_disc = bpy.data.meshes.new("_tmp_de_disc")
    bm_disc.to_mesh(me_disc)
    bm_disc.free()
    ob_disc = bpy.data.objects.new("_tmp_de_disc", me_disc)
    bpy.context.collection.objects.link(ob_disc)

    # 3 triangular hole angles: Royal Navy regulation: lower deadeye point UP (+90°), upper point DOWN (-90°)
    base_ang = math.pi * 0.5 if point_up else -math.pi * 0.5
    cutter_segs = 8 if lod == 0 else 6
    cutters = []
    for k in range(3):
        ang = base_ang + k * (2.0 * math.pi / 3.0)
        hx = math.cos(ang) * hole_ring_r
        hz = z_center + math.sin(ang) * hole_ring_r
        flare_r = hole_r * 1.38
        if lod == 0:
            c_prof = [
                (-ht - 0.03, flare_r * 1.15),
                (-ht * 0.82, flare_r),
                (-ht * 0.45, hole_r),
                (ht * 0.45, hole_r),
                (ht * 0.82, flare_r),
                (ht + 0.03, flare_r * 1.15),
            ]
        else:
            c_prof = [(-ht - 0.03, hole_r), (ht + 0.03, hole_r)]
        bm_c = make_lathe(c_prof, segments=cutter_segs, center=(hx, 0.0, hz), axis="Y")
        me_c = bpy.data.meshes.new(f"_tmp_de_cut_{k}")
        bm_c.to_mesh(me_c)
        bm_c.free()
        ob_c = bpy.data.objects.new(f"_tmp_de_cut_{k}", me_c)
        bpy.context.collection.objects.link(ob_c)
        cutters.append((ob_c, me_c))

        mod = ob_disc.modifiers.new(name=f"Hole_{k}", type="BOOLEAN")
        mod.operation = "DIFFERENCE"
        mod.solver = "EXACT"
        mod.object = ob_c

    deps = bpy.context.evaluated_depsgraph_get()
    ob_eval = ob_disc.evaluated_get(deps)
    me_eval = bpy.data.meshes.new_from_object(ob_eval)

    bm_out = bmesh.new()
    bm_out.from_mesh(me_eval)
    bmesh.ops.remove_doubles(bm_out, verts=bm_out.verts, dist=1e-5)
    bmesh.ops.triangulate(bm_out, faces=bm_out.faces, quad_method="BEAUTY", ngon_method="EAR_CLIP")
    bmesh.ops.recalc_face_normals(bm_out, faces=bm_out.faces)
    bm_out.normal_update()
    # Keep planar front/back faces crisp around sharp hole rims so smooth vertex normals never oppose face winding
    for f in bm_out.faces:
        f.smooth = abs(f.normal.y) < 0.85

    bpy.data.meshes.remove(me_eval)
    bpy.data.objects.remove(ob_disc, do_unlink=True)
    bpy.data.meshes.remove(me_disc)
    for ob_c, me_c in cutters:
        bpy.data.objects.remove(ob_c, do_unlink=True)
        bpy.data.meshes.remove(me_c)

    return bm_out


def build_deadeye_pair(out_dir: Path, recipes_dir: Path | None = None) -> dict:
    """10-inch lower & upper shroud deadeyes with iron chainplate strop, shroud turn-in & 3-part tarred lanyard."""
    de_r = 0.127           # 10-inch diameter = 0.254 m
    de_t = 0.122           # ~4.8 inches thick
    hole_ring = 0.056
    hole_r = 0.0185
    z_low = 0.215          # lower deadeye center above bottom chainplate eye (z = 0)
    z_high = 0.775         # upper deadeye center (0.56 m center-to-center lanyard drift)
    lan_r = 0.0125         # 25 mm diameter tarred hemp lanyard
    shroud_r = 0.022       # 44 mm diameter lower shroud

    def build_lod(acc: PartAccumulator) -> None:
        lod = acc.lod

        # 1. Lower deadeye (point UP) & Upper deadeye (point DOWN) in lignum vitae (surface:spar/dark)
        bm_low = _make_pierced_deadeye(de_r, de_t, hole_ring, hole_r, z_low, point_up=True, lod=lod)
        acc.add_bmesh("surface:spar/dark", bm_low, "deadeye_lower", grain_axis="X", wear_edge=0.78)

        bm_high = _make_pierced_deadeye(de_r, de_t, hole_ring, hole_r, z_high, point_up=False, lod=lod)
        acc.add_bmesh("surface:spar/dark", bm_high, "deadeye_upper", grain_axis="X", wear_edge=0.78)

        if lod == 2:
            # LOD2: clean simplified chainplate strap, 3 straight lanyard cords & shroud stub (<= 240 tris)
            bm_cp = make_beveled_box((0.036, 0.024, 0.110), center=(0.0, 0.0, 0.055), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:iron", bm_cp, "chainplate_lod2", grain_axis="Z")

            dx = hole_ring * math.cos(math.radians(30.0))
            for idx, lx in enumerate((-dx, 0.0, dx)):
                bm_l = make_beveled_box(
                    (lan_r * 1.9, lan_r * 1.9, z_high - z_low),
                    center=(lx, 0.0, 0.5 * (z_low + z_high)),
                    bevel=0.0,
                    bevel_segs=0,
                )
                acc.add_bmesh("surface:rope/tarred", bm_l, f"lanyard_lod2_{idx}", grain_axis="Z")

            bm_sh = make_beveled_box((0.068, 0.044, 0.180), center=(0.0, 0.0, z_high + de_r + 0.065), bevel=0.0, bevel_segs=0)
            acc.add_bmesh("surface:rope/tarred", bm_sh, "shroud_lod2", grain_axis="Z")
            return

        # 2. Lower deadeye forged iron binding strop & chainplate link down to z = 0 (surface:iron)
        iron_segs = 18 if lod == 0 else 10
        band_r = 0.011
        strop_pts = [
            (math.cos(2 * math.pi * i / iron_segs) * (de_r - 0.004), 0.0, z_low + math.sin(2 * math.pi * i / iron_segs) * (de_r - 0.004))
            for i in range(iron_segs)
        ]
        bm_band = make_tube(strop_pts, band_r, radial_segs=6 if lod == 0 else 4, closed=True)
        acc.add_bmesh("surface:iron", bm_band, "iron_strop", grain_axis="Z", preserve_uv0=True)

        bm_neck = make_beveled_box(
            (0.036, 0.024, 0.072),
            center=(0.0, 0.0, z_low - de_r - 0.020),
            bevel=0.004 if lod == 0 else 0.0,
            bevel_segs=1 if lod == 0 else 0,
        )
        acc.add_bmesh("surface:iron", bm_neck, "chainplate_neck", grain_axis="Z")

        eye_r = 0.028
        eye_bar = 0.011
        eye_z = eye_r + eye_bar  # bottom of eye touches z = 0
        eye_segs = 12 if lod == 0 else 8
        eye_pts = [
            (math.cos(2 * math.pi * i / eye_segs) * eye_r, 0.0, eye_z + math.sin(2 * math.pi * i / eye_segs) * eye_r)
            for i in range(eye_segs)
        ]
        bm_eye = make_tube(eye_pts, eye_bar, radial_segs=6 if lod == 0 else 4, closed=True)
        acc.add_bmesh("surface:iron", bm_eye, "chainplate_eye", grain_axis="Z", preserve_uv0=True)

        # 3. Upper deadeye tarred shroud turn-in & throat seizing (surface:rope/tarred)
        sh_segs = 20 if lod == 0 else 10
        sh_rad_segs = 6 if lod == 0 else 4
        sh_pts = [
            (-0.024, 0.0, z_high + de_r + 0.145),
            (-0.028, 0.0, z_high + de_r + 0.055),
        ]
        for i in range(sh_segs + 1):
            ang = math.radians(108.0) + math.radians(324.0) * (i / sh_segs)
            r = de_r + shroud_r * 0.25
            sh_pts.append((math.cos(ang) * r, 0.0, z_high + math.sin(ang) * r))
        sh_pts.append((0.028, 0.0, z_high + de_r + 0.055))
        sh_pts.append((0.024, 0.0, z_high + de_r + 0.145))
        bm_sh = make_tube(
            sh_pts,
            shroud_r,
            radial_segs=sh_rad_segs,
            closed=False,
            twist_lobes=3 if lod == 0 else 0,
            twist_amp=0.11,
            twist_pitch=0.11,
        )
        acc.add_bmesh("surface:rope/tarred", bm_sh, "shroud_strop", grain_axis="Z", preserve_uv0=True)

        if lod == 0:
            for sz_i, z_sz in enumerate((z_high + de_r + 0.040, z_high + de_r + 0.105)):
                sz_pts = [
                    (math.cos(2 * math.pi * k / 10) * 0.048, math.sin(2 * math.pi * k / 10) * 0.026, z_sz)
                    for k in range(10)
                ]
                bm_sz = make_tube(sz_pts, 0.008, radial_segs=5, closed=True)
                acc.add_bmesh("surface:rope/tarred", bm_sz, f"shroud_seizing_{sz_i}", grain_axis="X", preserve_uv0=True)

        # 4. 3-Part Tarred Hemp Lanyard rove cleanly through the 3 pairs of holes (surface:rope/tarred)
        # Authentic Royal Navy reeving: standing end knotted behind left-upper hole, then:
        #   Upper-Left -> Lower-Left -> (pass through) -> Upper-Center -> Lower-Center -> Upper-Right -> Lower-Right
        # Each vertical part crosses neatly through the deadeye hole axis (front-to-back) with taut tension!
        dx = hole_ring * math.cos(math.radians(30.0))
        dz = hole_ring * 0.5
        ly = de_t * 0.52

        u_left = (-dx, z_high + dz)
        u_mid = (0.0, z_high - hole_ring)
        u_right = (dx, z_high + dz)
        l_left = (-dx, z_low - dz)
        l_mid = (0.0, z_low + hole_ring)
        l_right = (dx, z_low - dz)

        def reeve_leg(p_from: tuple[float, float], y_from: float, p_to: tuple[float, float], y_to: float):
            """Smooth taut lanyard strand exiting one hole face and entering the opposing hole."""
            x0, z0 = p_from
            x1, z1 = p_to
            if lod == 0:
                return [
                    (x0, -y_from * 0.55, z0),
                    (x0, y_from * 0.65, z0),
                    (x0 + (x1 - x0) * 0.12, y_from * 1.02, z0 + (z1 - z0) * 0.10),
                    (0.5 * (x0 + x1), 0.5 * (y_from + y_to) * 0.72, 0.5 * (z0 + z1)),
                    (x1 - (x1 - x0) * 0.12, y_to * 1.02, z1 - (z1 - z0) * 0.10),
                    (x1, y_to * 0.65, z1),
                    (x1, -y_to * 0.55, z1),
                ]
            return [
                (x0, y_from * 0.6, z0),
                (0.5 * (x0 + x1), 0.5 * (y_from + y_to) * 0.65, 0.5 * (z0 + z1)),
                (x1, y_to * 0.6, z1),
            ]

        # 5 taut reeving passes (3 front-side + 2 back-side diagonal returns between upper and lower deadeyes)
        legs = [
            reeve_leg(u_left, -ly, l_left, -ly),    # Left vertical on -Y face
            reeve_leg(l_left, ly, u_mid, ly),       # Diagonal back (+Y): lower-left -> upper-center
            reeve_leg(u_mid, -ly, l_mid, -ly),      # Center vertical on -Y face
            reeve_leg(l_mid, ly, u_right, ly),      # Diagonal back (+Y): lower-center -> upper-right
            reeve_leg(u_right, -ly, l_right, -ly),  # Right vertical on -Y face
        ]
        # LOD1 uses the 3 primary taut parts to keep tri budget lean
        active_legs = legs if lod == 0 else [legs[0], legs[2], legs[4]]
        lan_segs = 6 if lod == 0 else 4
        for idx, pts in enumerate(active_legs):
            bm_l = make_tube(
                pts,
                lan_r,
                radial_segs=lan_segs,
                closed=False,
                twist_lobes=3 if lod == 0 else 0,
                twist_amp=0.10,
                twist_pitch=0.075,
            )
            acc.add_bmesh("surface:rope/tarred", bm_l, f"lanyard_leg_{idx}", grain_axis="Z", preserve_uv0=True)

        if lod == 0:
            # Matthew Walker stopper knot seated cleanly behind upper-left hole (+Y side)
            bm_knot = make_lathe(
                [(-0.020, 0.010), (-0.012, 0.024), (0.0, 0.026), (0.012, 0.024), (0.020, 0.010)],
                segments=10,
                center=(u_left[0], ly + 0.008, u_left[1]),
                axis="Y",
            )
            acc.add_bmesh("surface:rope/tarred", bm_knot, "stopper_knot", grain_axis="Z", preserve_uv0=True)

            # Hitch turn around shroud throat from right-lower exit (authentic lanyard bitter end)
            bm_knot2 = make_lathe(
                [(-0.018, 0.009), (-0.010, 0.021), (0.0, 0.023), (0.010, 0.021), (0.018, 0.009)],
                segments=10,
                center=(l_right[0], ly + 0.008, l_right[1]),
                axis="Y",
            )
            acc.add_bmesh("surface:rope/tarred", bm_knot2, "bitter_knot", grain_axis="Z", preserve_uv0=True)

    solids = [
        solid_box_bl((0.0, 0.0, 0.045), (0.040, 0.024, 0.045)),
        solid_frustum_bl(z_low - de_r, de_r + 0.012, z_low + de_r, de_r + 0.012, sides=8),
        solid_box_bl((0.0, 0.0, 0.5 * (z_low + z_high)), (hole_ring + 0.02, de_t * 0.55, 0.5 * (z_high - z_low) - de_r * 0.6)),
        solid_frustum_bl(z_high - de_r, de_r + shroud_r, z_high + de_r + 0.145, de_r * 0.65, sides=8),
    ]

    return export_prop(
        "deadeye_pair",
        build_lod,
        solids,
        out_dir,
        lod_screen_heights=(0.35, 0.12, 0.0),
        recipes_dir=recipes_dir,
    )
