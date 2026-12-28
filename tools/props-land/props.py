"""Procedural builders for the 6 Land & Coast Props (CODING.md #10).

All 6 props are built in headless Blender (`bpy==5.3.1`, CPU only) with real-world dimensions in metres,
beveled edges, watertight closed manifold solids, shared `assets/surfaces/*.surface.json` materials,
3 LODs (`<= 6,000`, `<= 1,500`, `<= 300` tris), and `<= 12` convex collision pieces each.

Coordinate convention inside builders (Blender Z-up):
- +Z = up, ground at z = 0.0
- -Y = forward (maps to glTF +Z; Blender +Y maps to glTF -Z)
- +X = right
"""

from __future__ import annotations

import math
from typing import Callable

from mathutils import Euler, Matrix, Vector

from geom import (
    SolidCollector,
    box_collider_blender,
    hull_collider_blender,
)

PROP_NAMES: tuple[str, ...] = ("fence", "gate", "cart", "well", "trough", "beach_boat")


# ---------------------------------------------------------------------------
# 1. FENCE — 3-rail mortised oak post-and-rail fence section
#    Ref: J.C. Loudon, "An Encyclopaedia of Agriculture" (1825), §2988-2994.
#    Dimensions: 2.54 m wide (2.40 m post centers), 0.18 m deep, 1.12 m tall.
# ---------------------------------------------------------------------------
def build_fence(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"fence_LOD{lod}", seed=101)
    post_x = 1.20
    post_w = 0.135
    post_h = 1.07
    bev = 0.009 if lod == 0 else (0.007 if lod == 1 else 0.0)
    segs = 2 if lod == 0 else (1 if lod == 1 else 0)

    # Twin oak posts with tarred ground-contact collars and pyramid rain-shedding caps.
    for sx in (-post_x, post_x):
        c.add_box((sx, 0.0, 0.5 * post_h), (post_w, post_w, post_h), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.65)
        if lod < 2:
            # Ground-contact tarred base collar (prevents rot).
            c.add_box((sx, 0.0, 0.09), (post_w + 0.014, post_w + 0.014, 0.18), "surface:tarred", bevel=0.006, bevel_segs=1, wear=0.85)
            # Pyramid beveled cap on top of post (total height 1.12 m).
            cap_h = 0.055
            c.add_lathe(
                (sx, 0.0, post_h - 0.005),
                (0.0, 0.0, 1.0),
                [(0.0, post_w * 0.72), (0.012, post_w * 0.72), (cap_h, 0.016)],
                sides=4,
                mat="surface:spar",
                wear=0.7,
                phase_rad=math.pi / 4.0,
            )

    # Three split-rail horizontal bars mortised into the posts.
    rail_zs = (0.30, 0.64, 0.96)
    rail_len = 2.0 * post_x - post_w * 0.4
    for idx, rz in enumerate(rail_zs):
        c.add_box(
            (0.0, 0.0, rz),
            (rail_len, 0.046, 0.105),
            "surface:deck",
            bevel=0.008 if lod == 0 else (0.005 if lod == 1 else 0.0),
            bevel_segs=segs,
            wear=0.72,
            board_id=0.15 + 0.25 * idx,
        )
        # Mortise pegs & iron nails at LOD0.
        if lod == 0:
            for sx in (-post_x, post_x):
                c.add_cylinder(
                    (sx, -0.078, rz),
                    (sx, 0.078, rz),
                    0.009,
                    0.009,
                    sides=6,
                    mat="surface:spar",
                    cap_bevel=0.002,
                    wear=0.6,
                )

    # Central vertical stiffening dropper picket (standard 19th-century 8-ft bay reinforcement).
    if lod < 2:
        c.add_box((0.0, -0.036, 0.60), (0.078, 0.034, 0.86), "surface:deck", bevel=0.005, bevel_segs=1, wear=0.75)
        if lod == 0:
            for rz in rail_zs:
                c.add_cylinder((0.0, -0.058, rz), (0.0, -0.044, rz), 0.009, 0.008, sides=6, mat="surface:iron", cap_bevel=0.002, wear=0.8)

    colliders = [
        box_collider_blender((-post_x - 0.075, -0.075, 0.0), (-post_x + 0.075, 0.075, 1.12)),
        box_collider_blender((post_x - 0.075, -0.075, 0.0), (post_x + 0.075, 0.075, 1.12)),
        box_collider_blender((-post_x + 0.06, -0.055, 0.22), (post_x - 0.06, 0.045, 1.03)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 2. GATE — Traditional five-bar mortised timber yard gate with iron strap hinges
#    Ref: Loudon (1825) §3005; Museum of English Rural Life (MERL) five-bar gates.
#    Dimensions: 1.24 m wide, 0.14 m deep, 1.14 m tall.
# ---------------------------------------------------------------------------
def build_gate(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"gate_LOD{lod}", seed=202)
    half_w = 0.58
    bev = 0.008 if lod == 0 else (0.006 if lod == 1 else 0.0)
    segs = 2 if lod == 0 else (1 if lod == 1 else 0)

    # Heavy hanging stile (left, -X) and lighter slamming stile (right, +X).
    c.add_box((-half_w, 0.0, 0.57), (0.098, 0.078, 1.14), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.6)
    c.add_box((half_w, 0.0, 0.545), (0.078, 0.072, 1.09), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.6)

    # Five horizontal rails (heavier top rail, four graduated lower rails).
    rails = [
        (0.18, 0.066),
        (0.37, 0.066),
        (0.56, 0.066),
        (0.76, 0.070),
        (0.99, 0.095),
    ]
    span = 2.0 * half_w - 0.06
    for idx, (rz, rh) in enumerate(rails):
        c.add_box(
            (0.0, 0.0, rz),
            (span, 0.038, rh),
            "surface:deck",
            bevel=0.006 if lod == 0 else (0.004 if lod == 1 else 0.0),
            bevel_segs=segs,
            wear=0.68,
            board_id=0.1 + 0.18 * idx,
        )

    # Rising diagonal compression brace (bottom hanging heel to top slamming rail) + center strut.
    c.add_beam(
        (-half_w + 0.04, 0.026, 0.19),
        (half_w - 0.05, 0.026, 0.98),
        width=0.068,
        thickness=0.028,
        mat="surface:spar",
        up_hint=(0.0, 1.0, 0.0),
        bevel=0.005 if lod < 2 else 0.0,
        bevel_segs=1 if lod < 2 else 0,
        wear=0.65,
    )
    if lod < 2:
        c.add_box((0.0, -0.024, 0.58), (0.060, 0.026, 0.84), "surface:spar", bevel=0.005, bevel_segs=1, wear=0.62)

    # Forged iron strap hinges (top and bottom on hanging stile) + spring fall latch.
    if lod < 2:
        for hz in (0.20, 0.96):
            # Front & rear forged strap bands wrapping the hanging stile and top/bottom rail.
            c.add_box((-half_w + 0.21, -0.042, hz), (0.48, 0.014, 0.046), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.72)
            c.add_box((-half_w + 0.21, 0.042, hz), (0.48, 0.014, 0.046), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.72)
            # Hinge knuckle barrel & pintle pin protruding left.
            c.add_cylinder(
                (-half_w - 0.062, 0.0, hz - 0.032),
                (-half_w - 0.062, 0.0, hz + 0.032),
                0.018,
                0.018,
                sides=10 if lod == 0 else 6,
                mat="surface:iron",
                cap_bevel=0.003,
                wear=0.65,
            )
            c.add_box((-half_w - 0.035, 0.0, hz), (0.065, 0.036, 0.044), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.7)
            if lod == 0:
                for bx in (-half_w + 0.06, -half_w + 0.22, -half_w + 0.38):
                    c.add_cylinder((bx, -0.054, hz), (bx, 0.054, hz), 0.009, 0.009, sides=6, mat="surface:iron", cap_bevel=0.002)

        # Iron fall-latch bar and keeper loop on slamming stile.
        c.add_box((half_w - 0.04, -0.046, 0.87), (0.22, 0.016, 0.028), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.6)
        c.add_box((half_w + 0.045, -0.046, 0.87), (0.038, 0.024, 0.065), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.65)
        if lod == 0:
            c.add_cylinder((half_w - 0.13, -0.062, 0.84), (half_w - 0.13, -0.062, 0.95), 0.010, 0.010, sides=8, mat="surface:iron", cap_bevel=0.002)

    colliders = [
        box_collider_blender((-half_w - 0.08, -0.055, 0.0), (-half_w + 0.055, 0.055, 1.14)),
        box_collider_blender((-half_w + 0.05, -0.05, 0.12), (half_w - 0.04, 0.05, 1.05)),
        box_collider_blender((half_w - 0.045, -0.055, 0.0), (half_w + 0.065, 0.055, 1.09)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 3. CART — Two-wheeled wooden coastal/yard handcart with spoked wheels & shafts
#    Ref: G. Sturt, "The Wheelwright's Shop" (1923); MERL two-wheel handcart.
#    Dimensions: 1.88 m long (along Y), 0.96 m wide (along X), 0.78 m tall.
# ---------------------------------------------------------------------------
def build_cart(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"cart_LOD{lod}", seed=303)
    wheel_r = 0.34  # 0.68 m diameter (27 in)
    track_half = 0.44
    axle_y = 0.08  # slightly aft of bed center so cart rests stably on rear legs
    axle_z = wheel_r
    bev = 0.007 if lod == 0 else (0.005 if lod == 1 else 0.0)
    segs = 2 if lod == 0 else (1 if lod == 1 else 0)

    # Helper: spoked wooden wheel with iron tire & turned nave/hub.
    for sx in (-1.0, 1.0):
        wx = sx * track_half
        if lod == 2:
            # Solid 8-sided chamfered wheel disc for LOD2 (compact & watertight).
            c.add_lathe(
                (wx - 0.028, axle_y, axle_z),
                (1.0, 0.0, 0.0),
                [(0.0, wheel_r - 0.01), (0.008, wheel_r), (0.048, wheel_r), (0.056, wheel_r - 0.01)],
                sides=8,
                mat="surface:spar",
                wear=0.75,
            )
        else:
            rim_segs = 18 if lod == 0 else 8
            spoke_n = 10 if lod == 0 else 6
            # Turned oak nave / hub.
            hub_prof = [
                (-0.085, 0.048),
                (-0.072, 0.062),
                (-0.030, 0.074),
                (0.030, 0.074),
                (0.072, 0.062),
                (0.085, 0.048),
            ]
            c.add_lathe((wx, axle_y, axle_z), (1.0, 0.0, 0.0), hub_prof, sides=12 if lod == 0 else 6, mat="surface:spar", wear=0.65)
            # Iron hub bands & axle linchpin cap.
            if lod == 0:
                for ox in (-0.072, 0.056):
                    c.add_lathe(
                        (wx + ox, axle_y, axle_z),
                        (1.0, 0.0, 0.0),
                        [(0.0, 0.064), (0.003, 0.068), (0.013, 0.068), (0.016, 0.064)],
                        sides=12,
                        mat="surface:iron",
                        wear=0.7,
                    )
                c.add_cylinder((wx + sx * 0.08, axle_y, axle_z), (wx + sx * 0.115, axle_y, axle_z), 0.022, 0.018, sides=8, mat="surface:iron", cap_bevel=0.003)

            # Wooden felloe rim & iron tire (outer radius exactly wheel_r so lowest point touches z = 0.0).
            felloe_r = wheel_r - 0.033
            tire_r = wheel_r - 0.011
            felloe_pts = [(wx, axle_y + math.cos(2.0 * math.pi * k / rim_segs) * felloe_r, axle_z + math.sin(2.0 * math.pi * k / rim_segs) * felloe_r) for k in range(rim_segs)]
            tire_pts = [(wx, axle_y + math.cos(2.0 * math.pi * k / rim_segs) * tire_r, axle_z + math.sin(2.0 * math.pi * k / rim_segs) * tire_r) for k in range(rim_segs)]
            c.add_tube(felloe_pts, radii=0.024, sides=6 if lod == 0 else 4, mat="surface:spar", closed_loop=True, wear=0.72)
            c.add_tube(tire_pts, radii=0.011, sides=6 if lod == 0 else 4, mat="surface:iron", closed_loop=True, wear=0.82)

            # Radial tapered oak spokes.
            for k in range(spoke_n):
                a = 2.0 * math.pi * k / spoke_n + 0.15
                ca, sa = math.cos(a), math.sin(a)
                p0 = (wx, axle_y + ca * 0.055, axle_z + sa * 0.055)
                p1 = (wx, axle_y + ca * (felloe_r - 0.012), axle_z + sa * (felloe_r - 0.012))
                c.add_cylinder(p0, p1, 0.017, 0.013, sides=6 if lod == 0 else 4, mat="surface:spar", cap_bevel=0.002 if lod == 0 else 0.0, wear=0.65)

    # Heavy oak axle beam + iron axle spindles.
    c.add_box((0.0, axle_y, axle_z), (0.76, 0.075, 0.075), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.7)
    if lod < 2:
        c.add_cylinder((-track_half - 0.07, axle_y, axle_z), (track_half + 0.07, axle_y, axle_z), 0.022, 0.022, sides=8, mat="surface:iron", cap_bevel=0.003)

    # Bed elevation sits just above the axle bolster.
    bed_z = 0.42
    bed_w = 0.68
    bed_y0, bed_y1 = -0.46, 0.56  # 1.02 m long bed (front -Y, rear +Y)
    bed_cy = 0.5 * (bed_y0 + bed_y1)
    bed_len = bed_y1 - bed_y0

    # Twin longitudinal shafts running under the bed and extending forward (-Y) as handles.
    for sx in (-0.28, 0.28):
        # Main under-frame shaft rail.
        c.add_box((sx, -0.32, bed_z - 0.036), (0.054, 1.80, 0.054), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.65)
        # Forward tapered ergonomic handgrip extending to y = -1.28 m.
        if lod < 2:
            c.add_cylinder((sx, -1.18, bed_z - 0.036), (sx, -1.32, bed_z - 0.025), 0.024, 0.019, sides=8 if lod == 0 else 6, mat="surface:spar", cap_bevel=0.005, wear=0.45)
        # Rear drop resting leg touching the ground (z = 0.0) so cart sits stably.
        c.add_beam(
            (sx, 0.44, bed_z - 0.04),
            (sx, 0.48, 0.0 if lod == 2 else 0.006),
            width=0.052,
            thickness=0.048,
            mat="surface:spar",
            up_hint=(1.0, 0.0, 0.0),
            bevel=bev,
            bevel_segs=segs,
            wear=0.82,
        )
        # Foot pad flush at z = 0.0 (LOD0/1).
        if lod < 2:
            c.add_box((sx, 0.48, 0.018), (0.062, 0.070, 0.036), "surface:tarred", bevel=0.004, bevel_segs=1, wear=0.9)

    # Transverse cross-bolsters under the bed.
    if lod < 2:
        for by in (-0.42, 0.08, 0.50):
            c.add_box((0.0, by, bed_z - 0.036), (bed_w - 0.02, 0.058, 0.054), "surface:spar", bevel=0.005, bevel_segs=1, wear=0.7)

    # Planked bed floor (5 individual beveled boards at LOD0, unified slab at LOD1/2).
    if lod == 0:
        n_planks = 5
        pw = (bed_w - 0.03) / n_planks
        for k in range(n_planks):
            px = -0.5 * (bed_w - 0.03) + (k + 0.5) * pw
            c.add_box((px, bed_cy, bed_z), (pw - 0.006, bed_len, 0.028), "surface:deck", bevel=0.005, bevel_segs=1, wear=0.78, board_id=0.12 + 0.19 * k)
    else:
        c.add_box((0.0, bed_cy, bed_z), (bed_w, bed_len, 0.032), "surface:deck", bevel=bev, bevel_segs=segs, wear=0.78)

    # Sideboards, headboard, and tailboard (0.34 m tall, slightly splayed outward).
    wall_h = 0.33
    wall_z = bed_z + 0.014 + 0.5 * wall_h
    splay = 0.14  # ~8 deg flare
    for sx in (-1.0, 1.0):
        # Upper & lower side planks at LOD0, single side panel at LOD1/2.
        if lod == 0:
            for k, oz in enumerate((-0.085, 0.085)):
                c.add_box(
                    (sx * (0.5 * bed_w + 0.02 + oz * math.sin(splay)), bed_cy, wall_z + oz),
                    (0.026, bed_len, 0.155),
                    "surface:deck",
                    rot_euler=(0.0, sx * splay, 0.0),
                    bevel=0.005,
                    bevel_segs=1,
                    wear=0.72,
                    board_id=0.2 + 0.3 * k,
                )
            # Sideboard vertical cleats.
            for cy in (-0.36, 0.08, 0.46):
                c.add_box(
                    (sx * (0.5 * bed_w + 0.038), cy, wall_z),
                    (0.024, 0.044, wall_h + 0.02),
                    "surface:spar",
                    rot_euler=(0.0, sx * splay, 0.0),
                    bevel=0.004,
                    bevel_segs=1,
                    wear=0.7,
                )
        else:
            c.add_box(
                (sx * (0.5 * bed_w + 0.02), bed_cy, wall_z),
                (0.028, bed_len, wall_h),
                "surface:deck",
                rot_euler=(0.0, sx * splay, 0.0),
                bevel=bev,
                bevel_segs=segs,
                wear=0.72,
            )

    # Front headboard & rear tailboard.
    for sy in (bed_y0 + 0.015, bed_y1 - 0.015):
        c.add_box((0.0, sy, wall_z), (bed_w + 0.03, 0.028, wall_h), "surface:deck", bevel=bev, bevel_segs=segs, wear=0.75)

    # Forged iron corner L-brackets tying sideboards to headboard/tailboard.
    if lod == 0:
        for sx in (-1.0, 1.0):
            for sy in (bed_y0 + 0.015, bed_y1 - 0.015):
                for bz in (bed_z + 0.09, bed_z + 0.27):
                    c.add_box((sx * (0.5 * bed_w + 0.03), sy, bz), (0.055, 0.055, 0.032), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.78)

    colliders = [
        # Left & right wheels
        box_collider_blender((-track_half - 0.06, axle_y - wheel_r, 0.0), (-track_half + 0.06, axle_y + wheel_r, 2.0 * wheel_r)),
        box_collider_blender((track_half - 0.06, axle_y - wheel_r, 0.0), (track_half + 0.06, axle_y + wheel_r, 2.0 * wheel_r)),
        # Main bed + lower frame
        box_collider_blender((-0.38, bed_y0, 0.36), (0.38, bed_y1, bed_z + wall_h + 0.03)),
        # Left & right forward shafts
        box_collider_blender((-0.32, -1.32, bed_z - 0.08), (-0.24, bed_y0, bed_z)),
        box_collider_blender((0.24, -1.32, bed_z - 0.08), (0.32, bed_y0, bed_z)),
        # Rear legs
        box_collider_blender((-0.33, 0.42, 0.0), (-0.23, 0.54, bed_z - 0.02)),
        box_collider_blender((0.23, 0.42, 0.0), (0.33, 0.54, bed_z - 0.02)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 4. WELL — Coursed stone yard well with timber frame, windlass, rope, bucket & shingled roof
#    Ref: Weald & Downland Living Museum wellheads; T.H. Turner, "Domestic Architecture".
#    Dimensions: 1.56 m eaves width, 1.44 m depth, 2.34 m ridge height; wellhead 1.24 m OD x 0.86 m.
# ---------------------------------------------------------------------------
def build_well(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"well_LOD{lod}", seed=404)
    wall_r_out = 0.59
    wall_r_in = 0.42
    wall_h = 0.78
    coping_h = 0.085
    parapet_z = wall_h + coping_h  # 0.865 m

    # 1. Coursed stone cylindrical wellhead.
    if lod == 0:
        # Solid mortar core (recessed at top to form dark well interior, 100% closed watertight).
        c.add_lathe(
            (0.0, 0.0, 0.0),
            (0.0, 0.0, 1.0),
            [(0.0, wall_r_out - 0.02), (wall_h, wall_r_out - 0.02), (wall_h, wall_r_in + 0.01), (0.28, wall_r_in + 0.01)],
            sides=16,
            mat="surface:painted/mortar",
            wear=0.75,
        )
        # 4 staggered courses x 10 individual beveled stone blocks around the cylinder.
        courses = 4
        blocks_per_course = 10
        ch = wall_h / courses
        for row in range(courses):
            z0 = row * ch + 0.005
            z1 = (row + 1) * ch - 0.005
            ang_off = (math.pi / blocks_per_course) * (row % 2)
            for k in range(blocks_per_course):
                a0 = ang_off + 2.0 * math.pi * k / blocks_per_course + 0.025
                a1 = ang_off + 2.0 * math.pi * (k + 1) / blocks_per_course - 0.025
                r_jitter = 0.010 * math.sin(row * 3.7 + k * 2.3)
                ro = wall_r_out + r_jitter
                ri = wall_r_in
                pts_xy = [
                    (ri * math.cos(a0), ri * math.sin(a0)),
                    (ro * math.cos(a0), ro * math.sin(a0)),
                    (ro * math.cos(a1), ro * math.sin(a1)),
                    (ri * math.cos(a1), ri * math.sin(a1)),
                ]
                c.add_prism(pts_xy, z0, z1, "surface:painted/stone", bevel=0.010, bevel_segs=1, wear=0.7 + 0.08 * (k % 3))
        # Overhanging 12-segment beveled circular stone coping ring.
        for k in range(12):
            a0 = 2.0 * math.pi * k / 12 + 0.012
            a1 = 2.0 * math.pi * (k + 1) / 12 - 0.012
            ri, ro = wall_r_in - 0.02, wall_r_out + 0.045
            pts_xy = [
                (ri * math.cos(a0), ri * math.sin(a0)),
                (ro * math.cos(a0), ro * math.sin(a0)),
                (ro * math.cos(a1), ro * math.sin(a1)),
                (ri * math.cos(a1), ri * math.sin(a1)),
            ]
            c.add_prism(pts_xy, wall_h, parapet_z, "surface:painted/stone", bevel=0.012, bevel_segs=1, wear=0.55)
    else:
        # LOD1 & LOD2: clean octagonal / 12-gon stepped stone cylinder + overhanging coping ring.
        sides = 12 if lod == 1 else 8
        prof = [
            (0.0, wall_r_out + 0.01),
            (0.03, wall_r_out),
            (wall_h - 0.01, wall_r_out),
            (wall_h, wall_r_out + 0.045),
            (parapet_z - 0.012, wall_r_out + 0.045),
            (parapet_z, wall_r_out + 0.03),
        ]
        c.add_lathe((0.0, 0.0, 0.0), (0.0, 0.0, 1.0), prof, sides=sides, mat="surface:painted/stone", wear=0.7)
        if lod == 1:
            # Dark recessed water/interior cap disc seated inside parapet.
            c.add_lathe((0.0, 0.0, parapet_z - 0.02), (0.0, 0.0, 1.0), [(0.0, wall_r_in), (0.025, wall_r_in - 0.01)], sides=10, mat="surface:tarred", wear=0.9)

    # 2. Timber posts & roof frame rising from parapet.
    post_x = 0.52
    eave_z = 1.78
    ridge_z = 2.34
    bev = 0.008 if lod == 0 else (0.006 if lod == 1 else 0.0)
    segs = 1 if lod < 2 else 0

    for sx in (-post_x, post_x):
        c.add_box((sx, 0.0, 0.5 * (parapet_z - 0.06 + eave_z)), (0.115, 0.115, eave_z - parapet_z + 0.06), "surface:spar", bevel=bev, bevel_segs=segs, wear=0.6)
        if lod < 2:
            # Angled knee braces supporting roof tie-beam.
            c.add_beam(
                (sx, 0.0, eave_z - 0.36),
                (sx * 0.62, 0.0, eave_z - 0.03),
                width=0.072,
                thickness=0.072,
                mat="surface:spar",
                up_hint=(0.0, 1.0, 0.0),
                bevel=0.006,
                bevel_segs=1,
                wear=0.62,
            )
            # Transverse eave plate beam running front-to-back.
            c.add_box((sx, 0.0, eave_z - 0.04), (0.095, 1.24, 0.095), "surface:spar", bevel=0.006, bevel_segs=1, wear=0.65)

    # Gable tie beams and ridge beam.
    if lod < 2:
        c.add_box((0.0, 0.0, eave_z - 0.04), (2.0 * post_x + 0.16, 0.09, 0.09), "surface:spar", bevel=0.006, bevel_segs=1, wear=0.62)
        c.add_box((0.0, 0.0, ridge_z - 0.05), (1.46, 0.08, 0.09), "surface:spar", bevel=0.006, bevel_segs=1, wear=0.6)
        # Gable king-post rafters at left/right ends.
        for sx in (-post_x, post_x):
            for sy in (-1.0, 1.0):
                c.add_beam(
                    (sx, 0.0, ridge_z - 0.03),
                    (sx, sy * 0.72, eave_z - 0.08),
                    width=0.068,
                    thickness=0.076,
                    mat="surface:spar",
                    up_hint=(1.0, 0.0, 0.0),
                    bevel=0.005,
                    bevel_segs=1,
                    wear=0.65,
                )

    # 3. Windlass drum, coiled hemp rope, forged iron S-crank, and resting wooden bucket.
    wind_z = 1.26
    c.add_cylinder((-post_x + 0.05, 0.0, wind_z), (post_x - 0.05, 0.0, wind_z), 0.082, 0.082, sides=12 if lod == 0 else (8 if lod == 1 else 6), mat="surface:spar", cap_bevel=0.006, wear=0.65)
    # Coiled hemp rope around center of windlass.
    if lod < 2:
        c.add_lathe(
            (-0.26, 0.0, wind_z),
            (1.0, 0.0, 0.0),
            [(0.0, 0.084), (0.02, 0.106), (0.50, 0.106), (0.52, 0.084)],
            sides=14 if lod == 0 else 8,
            mat="surface:rope",
            wear=0.72,
        )
        # Vertical hanging rope descending into the well shaft.
        c.add_cylinder((0.0, 0.095, wind_z), (0.0, 0.095, 0.42), 0.015, 0.015, sides=8 if lod == 0 else 5, mat="surface:rope", cap_bevel=0.003, wear=0.78)
        # Iron axle gudgeons & forged S-crank handle on right post (+X).
        c.add_cylinder((-post_x - 0.08, 0.0, wind_z), (post_x + 0.12, 0.0, wind_z), 0.018, 0.018, sides=8 if lod == 0 else 6, mat="surface:iron", cap_bevel=0.003, wear=0.7)
        crank_pts = [
            (post_x + 0.10, 0.0, wind_z),
            (post_x + 0.12, 0.0, wind_z),
            (post_x + 0.12, -0.22, wind_z + 0.16),
            (post_x + 0.15, -0.22, wind_z + 0.16),
        ]
        c.add_tube(crank_pts, radii=0.014, sides=8 if lod == 0 else 5, mat="surface:iron", closed_loop=False, wear=0.65)
        # Wooden turning grip on crank handle.
        c.add_cylinder((post_x + 0.14, -0.22, wind_z + 0.16), (post_x + 0.30, -0.22, wind_z + 0.16), 0.020, 0.018, sides=8 if lod == 0 else 6, mat="surface:spar", cap_bevel=0.004, wear=0.4)

    # Small iron-hooped wooden well bucket resting on front coping stone at LOD0.
    if lod == 0:
        bx, by, bz = 0.0, -0.49, parapet_z
        c.add_lathe(
            (bx, by, bz),
            (0.0, 0.0, 1.0),
            [(0.0, 0.095), (0.012, 0.102), (0.24, 0.132), (0.25, 0.122)],
            sides=12,
            mat="surface:deck",
            wear=0.75,
        )
        for hz, hr in ((0.055, 0.112), (0.195, 0.130)):
            c.add_lathe((bx, by, bz + hz), (0.0, 0.0, 1.0), [(0.0, hr), (0.003, hr + 0.005), (0.022, hr + 0.005), (0.025, hr)], sides=12, mat="surface:iron", wear=0.75)

    # 4. Pitched gable roof with overlapping beveled wood shingle courses (LOD0) or solid roof planes (LOD1/2).
    roof_len_x = 1.56
    slope_dy = 0.72
    slope_dz = ridge_z - (eave_z - 0.08)
    slope_len = math.hypot(slope_dy, slope_dz)
    pitch = math.atan2(slope_dz, slope_dy)  # ~39 deg

    for sy in (-1.0, 1.0):
        # Rotate around +X so +Y slopes DOWN toward +Y eave (-pitch) and -Y slopes DOWN toward -Y eave (+pitch).
        rot_x = -sy * pitch
        if lod == 0:
            # Roof sheathing board + 4 overlapping beveled wood shingle courses per side.
            mid_y = sy * 0.5 * slope_dy
            mid_z = 0.5 * (ridge_z + eave_z - 0.08)
            c.add_box((0.0, mid_y, mid_z - 0.015), (roof_len_x - 0.04, slope_len, 0.028), "surface:spar", rot_euler=(rot_x, 0.0, 0.0), bevel=0.004, bevel_segs=1, wear=0.7)
            courses_r = 4
            for r in range(courses_r):
                frac = (r + 0.5) / courses_r
                cy = sy * (0.04 + frac * (slope_dy - 0.04))
                cz = ridge_z - 0.01 - frac * (slope_dz - 0.02) + 0.024 + 0.004 * (courses_r - r)
                c.add_box(
                    (0.0, cy, cz),
                    (roof_len_x, slope_len / courses_r + 0.06, 0.022),
                    "surface:deck",
                    rot_euler=(rot_x - sy * 0.04, 0.0, 0.0),
                    bevel=0.005,
                    bevel_segs=1,
                    wear=0.75,
                    board_id=0.15 + 0.2 * r,
                )
        else:
            mid_y = sy * 0.5 * slope_dy
            mid_z = 0.5 * (ridge_z + eave_z - 0.08) + 0.015
            c.add_box((0.0, mid_y, mid_z), (roof_len_x, slope_len + 0.04, 0.045), "surface:deck", rot_euler=(rot_x, 0.0, 0.0), bevel=bev, bevel_segs=segs, wear=0.75)

    # Tarred timber ridge cap sealing the apex.
    c.add_box((0.0, 0.0, ridge_z + 0.032), (roof_len_x + 0.02, 0.13, 0.055), "surface:tarred", bevel=0.008 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.82)

    # Convex colliders (6 pieces <= 12): octagonal stone wellhead hull, 2 posts, 2 roof slopes, windlass.
    well_pts = []
    for z in (0.0, parapet_z):
        for k in range(8):
            a = 2.0 * math.pi * k / 8
            well_pts.append(((wall_r_out + 0.045) * math.cos(a), (wall_r_out + 0.045) * math.sin(a), z))
    roof_l_pts = [
        (-0.78, 0.0, ridge_z + 0.06), (0.78, 0.0, ridge_z + 0.06),
        (-0.78, 0.0, ridge_z - 0.06), (0.78, 0.0, ridge_z - 0.06),
        (-0.78, -slope_dy - 0.02, eave_z - 0.04), (0.78, -slope_dy - 0.02, eave_z - 0.04),
        (-0.78, -slope_dy - 0.02, eave_z - 0.14), (0.78, -slope_dy - 0.02, eave_z - 0.14),
    ]
    roof_r_pts = [(x, -y, z) for (x, y, z) in roof_l_pts]
    colliders = [
        hull_collider_blender(well_pts),
        box_collider_blender((-post_x - 0.065, -0.065, parapet_z - 0.02), (-post_x + 0.065, 0.065, eave_z)),
        box_collider_blender((post_x - 0.065, -0.065, parapet_z - 0.02), (post_x + 0.065, 0.065, eave_z)),
        box_collider_blender((-post_x, -0.11, wind_z - 0.11), (post_x + 0.30, 0.11, wind_z + 0.18)),
        hull_collider_blender(roof_l_pts),
        hull_collider_blender(roof_r_pts),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 5. TROUGH — Heavy hewn stone watering trough on oak sleeper bearers
#    Ref: MERL & Historic England rural carved limestone/granite horse troughs.
#    Dimensions: 1.52 m long, 0.62 m wide, 0.56 m high.
# ---------------------------------------------------------------------------
def build_trough(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"trough_LOD{lod}", seed=505)
    bearer_h = 0.11
    basin_min = (-0.76, -0.31, bearer_h)
    basin_max = (0.76, 0.31, 0.56)
    wall_t = 0.095
    floor_t = 0.11
    bev = 0.015 if lod == 0 else (0.010 if lod == 1 else 0.0)
    segs = 2 if lod == 0 else (1 if lod == 1 else 0)

    # Monolithic carved stone hollow basin (single watertight genus-0 volume).
    c.add_hollow_basin(
        basin_min,
        basin_max,
        wall_t=wall_t,
        floor_t=floor_t,
        mat="surface:painted/stone",
        bevel=bev,
        bevel_segs=segs,
        inner_taper=0.032,
        wear=0.68,
    )

    # Twin heavy oak bearer sleepers underneath (flush at z = 0.0 across all LODs).
    for sx in (-0.48, 0.48):
        c.add_box((sx, 0.0, 0.5 * bearer_h), (0.16, 0.64, bearer_h), "surface:spar", bevel=0.008 if lod < 2 else 0.0, bevel_segs=1 if lod < 2 else 0, wear=0.8)
        if lod == 0:
            c.add_box((sx, 0.0, 0.016), (0.175, 0.655, 0.032), "surface:tarred", bevel=0.005, bevel_segs=1, wear=0.92)

    # Forged iron reinforcing tie-bands wrapping the upper stone perimeter (historic crack repair) + drain spigot.
    if lod < 2:
        band_z = 0.45
        for sy in (-0.315, 0.315):
            c.add_box((0.0, sy, band_z), (1.535, 0.018, 0.044), "surface:iron", bevel=0.004, bevel_segs=1, wear=0.75)
        for sx in (-0.765, 0.765):
            c.add_box((sx, 0.0, band_z), (0.018, 0.635, 0.044), "surface:iron", bevel=0.004, bevel_segs=1, wear=0.75)
        # Brass/copper-collared oak drain bung on right (+X) end near basin floor.
        c.add_lathe(
            (0.75, 0.0, bearer_h + 0.075),
            (1.0, 0.0, 0.0),
            [(0.0, 0.034), (0.012, 0.036), (0.028, 0.028), (0.032, 0.020)],
            sides=10 if lod == 0 else 6,
            mat="surface:copper",
            wear=0.55,
        )
        c.add_cylinder((0.775, 0.0, bearer_h + 0.075), (0.83, 0.0, bearer_h + 0.075), 0.018, 0.014, sides=8 if lod == 0 else 6, mat="surface:spar", cap_bevel=0.003, wear=0.6)

        if lod == 0:
            # Forged corner bolt bosses along iron tie-band.
            for sx in (-0.774, 0.774):
                for sy in (-0.28, 0.28):
                    c.add_box((sx, sy, band_z), (0.022, 0.024, 0.024), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.7)

    # Hollow 5-piece collider decomposition (floor slab + 4 walls -> cavity stays genuinely hollow!).
    colliders = [
        box_collider_blender((-0.76, -0.32, 0.0), (0.76, 0.32, bearer_h + floor_t)),
        box_collider_blender((-0.76, -0.315, bearer_h + floor_t), (0.76, -0.31 + wall_t, 0.56)),
        box_collider_blender((-0.76, 0.31 - wall_t, bearer_h + floor_t), (0.76, 0.315, 0.56)),
        box_collider_blender((-0.765, -0.31 + wall_t, bearer_h + floor_t), (-0.76 + wall_t, 0.31 - wall_t, 0.56)),
        box_collider_blender((0.76 - wall_t, -0.31 + wall_t, bearer_h + floor_t), (0.765, 0.31 - wall_t, 0.56)),
    ]
    return c, colliders


# ---------------------------------------------------------------------------
# 6. BEACH_BOAT — 12-ft (3.65 m) clinker-built coastal wooden skiff / dinghy on the beach
#    Ref: E.J. March, "Inshore Craft of Britain" (1970); NMM Greenwich 12-ft clinker dinghy.
#    Dimensions: 3.65 m LOA (along Y), 1.34 m beam (along X), 0.64 m sheer at bow.
#    Rests naturally on keel & bilge with a gentle 6 deg beach list; distinct companion to
#    make-shore.mjs's 4.2 m green/blue boat.
# ---------------------------------------------------------------------------
def _boat_hull_params(t: float) -> tuple[float, float, float]:
    """Return (half_beam, keel_z, sheer_z) at longitudinal station t in [0, 1] (0=bow -Y, 1=stern +Y)."""
    # Full forward bow curve tapering sharply to stem, fuller aft to wineglass transom.
    t_c = max(0.0, min(1.0, t))
    bow_taper = (min(1.0, max(0.025, t_c / 0.14))) ** 0.58
    stern_taper = 1.0 - 0.28 * (max(0.0, (t_c - 0.55) / 0.45)) ** 1.65
    mid_full = math.sin(math.pi * (0.14 + 0.72 * t_c)) ** 0.52
    half_beam = 0.67 * bow_taper * stern_taper * mid_full
    # Traditional upward bow & stern rocker along keel.
    keel_z = 0.045 + 0.18 * (max(0.0, (0.18 - t_c) / 0.18)) ** 2.0 + 0.075 * (max(0.0, (t_c - 0.72) / 0.28)) ** 2.0
    # Graceful sweeping sheerline (highest at bow, dipping amidships, lifting to transom).
    sheer_z = 0.47 + 0.18 * (1.0 - t_c) ** 2.2 + 0.08 * (t_c ** 2.6)
    return half_beam, keel_z, sheer_z


def _boat_skin_pt(t: float, s: float, side: float, length: float, out_offset: float = 0.0) -> Vector:
    """Point on hull surface: t in [0,1] bow->stern, s in [0,1] keel->sheer, side in {-1,+1}."""
    hb, kz, sz = _boat_hull_params(t)
    ang = s * (0.5 * math.pi)
    x = hb * (math.sin(ang) ** 0.82)
    z = kz + (sz - kz) * ((1.0 - math.cos(ang)) ** 0.90)
    y = (t - 0.5) * length  # bow at -Y (glTF +Z), stern at +Y (glTF -Z)
    return Vector((side * (x + out_offset), y, z))


def build_beach_boat(lod: int) -> tuple[SolidCollector, list[dict[str, object]]]:
    c = SolidCollector(f"beach_boat_LOD{lod}", seed=606)
    length = 3.64
    strakes = 6 if lod == 0 else (4 if lod == 1 else 2)
    n_stat = 10 if lod == 0 else (6 if lod == 1 else 4)
    plank_t = 0.018 if lod == 0 else (0.022 if lod == 1 else 0.028)
    plank_bev = 0.0035 if lod == 0 else 0.0

    # 1. Clinker (lapstrake) hull planking — overlapping stepped thick closed strakes.
    for side in (-1.0, 1.0):
        for k in range(strakes):
            s0 = k / strakes
            s1 = min(1.02, (k + 1.12) / strakes)
            frames = []
            for i in range(n_stat + 1):
                t = i / n_stat
                p_lo = _boat_skin_pt(t, s0, side, length, out_offset=0.005 * k)
                p_hi = _boat_skin_pt(t, s1, side, length, out_offset=0.005 * k + 0.008)
                up_vec = p_hi - p_lo
                width = max(0.03, up_vec.length)
                up_dir = up_vec.normalized()
                # Tangent along boat length for outward normal calculation.
                t_a, t_b = max(0.0, t - 0.02), min(1.0, t + 0.02)
                s_mid = 0.5 * (s0 + s1)
                fwd = (_boat_skin_pt(t_b, s_mid, side, length) - _boat_skin_pt(t_a, s_mid, side, length)).normalized()
                out_n = fwd.cross(up_dir).normalized()
                if out_n.x * side < 0.0:
                    out_n = -out_n
                mid = 0.5 * (p_lo + p_hi)
                frames.append((mid, up_dir, out_n, width))

            if k == 0:
                mat = "surface:tarred"
            elif k == strakes - 1:
                mat = "surface:painted/hull_blue"
            else:
                mat = "surface:painted/hull_cream"
            c.add_swept_plank(frames, thickness=plank_t, mat=mat, bevel=plank_bev, wear=0.72, board_id=0.12 + 0.14 * k)

    # 2. Solid oak keel & curved stempost.
    keel_pts = [(0.0, (i / n_stat - 0.5) * length, _boat_hull_params(i / n_stat)[1] - 0.012) for i in range(n_stat + 1)]
    keel_frames = [(p, (1.0, 0.0, 0.0), (0.0, 0.0, 1.0), 0.068) for p in keel_pts]
    c.add_swept_plank(keel_frames, thickness=0.064, mat="surface:spar", bevel=0.006 if lod < 2 else 0.0, wear=0.82)

    if lod < 2:
        stem_pts = [
            (0.0, -0.5 * length + 0.20, 0.12),
            (0.0, -0.5 * length + 0.04, 0.28),
            (0.0, -0.5 * length - 0.03, 0.48),
            (0.0, -0.5 * length - 0.06, 0.67),
        ]
        stem_frames = [(p, (1.0, 0.0, 0.0), (0.0, -1.0, 0.0), 0.056) for p in stem_pts]
        c.add_swept_plank(stem_frames, thickness=0.072, mat="surface:spar", bevel=0.006, wear=0.78)

    # 3. Transom board at stern (t = 1.0).
    hb_st, kz_st, sz_st = _boat_hull_params(1.0)
    transom_y = 0.5 * length
    transom_xy = [
        (-hb_st * 0.42, kz_st),
        (hb_st * 0.42, kz_st),
        (hb_st * 0.92, kz_st + 0.48 * (sz_st - kz_st)),
        (hb_st * 1.02, sz_st),
        (-hb_st * 1.02, sz_st),
        (-hb_st * 0.92, kz_st + 0.48 * (sz_st - kz_st)),
    ]
    # Extrude transom along Y by rotating a prism or building layered horizontal planks.
    n_tp = 3 if lod == 0 else 1
    for k in range(n_tp):
        f0 = k / n_tp
        f1 = (k + 1) / n_tp
        fm = 0.5 * (f0 + f1)
        w_row = hb_st * (0.48 + 0.52 * (fm ** 0.6)) * 2.0
        z_row = kz_st + fm * (sz_st - kz_st)
        h_row = (sz_st - kz_st) / n_tp + 0.006
        c.add_box(
            (0.0, transom_y - 0.01, z_row),
            (w_row, 0.034, h_row),
            "surface:painted/hull_blue",
            bevel=0.004 if lod < 2 else 0.0,
            bevel_segs=1 if lod < 2 else 0,
            wear=0.7,
            board_id=0.25 * k,
        )

    # 4. Continuous rounded oak gunwale rub-rails along sheerline.
    if lod < 2:
        for side in (-1.0, 1.0):
            gw_frames = []
            for i in range(n_stat + 1):
                t = i / n_stat
                p = _boat_skin_pt(t, 1.0, side, length, out_offset=0.005 * strakes + 0.004)
                gw_frames.append((p, (side, 0.0, 0.0), (0.0, 0.0, 1.0), 0.052))
            c.add_swept_plank(gw_frames, thickness=0.036, mat="surface:spar", bevel=0.006 if lod == 0 else 0.0, wear=0.62)

    # 5. Steamed oak interior ribs / frames (LOD0 only for close-up craft detail, cleanly inside strakes).
    if lod == 0:
        for rib_i in range(7):
            t = 0.18 + rib_i * 0.105
            for side in (-1.0, 1.0):
                rib_pts = [_boat_skin_pt(t, s, side, length, out_offset=-0.024) for s in (0.12, 0.36, 0.62, 0.84, 0.96)]
                c.add_tube(rib_pts, radii=0.011, sides=5, mat="surface:spar", closed_loop=False, cap_bevel=0.002, wear=0.65)

    # 6. Seating thwarts (fore, midships rowing thwart, stern sheets) & bottom duckboard floorboards.
    thwart_ts = (0.24, 0.52, 0.84) if lod < 2 else (0.35, 0.72)
    for idx, t in enumerate(thwart_ts):
        hb, _, sz = _boat_hull_params(t)
        ty = (t - 0.5) * length
        tz = sz - 0.155
        tw = max(0.32, 2.0 * hb * 0.92)
        c.add_box(
            (0.0, ty, tz),
            (tw, 0.22 if idx < 2 else 0.28, 0.030),
            "surface:deck",
            bevel=0.006 if lod == 0 else (0.004 if lod == 1 else 0.0),
            bevel_segs=1 if lod < 2 else 0,
            wear=0.58,
            board_id=0.2 + 0.25 * idx,
        )

    # Bottom slatted floorboards (sole).
    if lod == 0:
        for k in (-1, 0, 1):
            c.add_box((k * 0.17, 0.08, 0.115), (0.145, 1.92, 0.022), "surface:deck", bevel=0.004, bevel_segs=1, wear=0.82, board_id=0.18 * (k + 2))
    elif lod == 1:
        c.add_box((0.0, 0.08, 0.115), (0.48, 1.86, 0.024), "surface:deck", bevel=0.004, bevel_segs=1, wear=0.82)

    # 7. Coastal hardware at LOD0: twin iron rowlock sockets, bow painter ring, and coiled hemp bow painter.
    if lod == 0:
        for side in (-1.0, 1.0):
            p_rl = _boat_skin_pt(0.60, 1.0, side, length, out_offset=0.028)
            c.add_box((p_rl.x, p_rl.y, p_rl.z + 0.022), (0.042, 0.085, 0.028), "surface:iron", bevel=0.003, bevel_segs=1, wear=0.7)
            c.add_cylinder((p_rl.x, p_rl.y, p_rl.z + 0.030), (p_rl.x, p_rl.y, p_rl.z + 0.072), 0.011, 0.011, sides=6, mat="surface:iron", cap_bevel=0.002)
        # Bow iron mooring ring & short coiled painter rope on fore thwart.
        ring_pts = [
            (0.0, -0.5 * length - 0.07 + 0.035 * math.cos(2.0 * math.pi * k / 10), 0.56 + 0.035 * math.sin(2.0 * math.pi * k / 10))
            for k in range(10)
        ]
        c.add_tube(ring_pts, radii=0.009, sides=6, mat="surface:iron", closed_loop=True, wear=0.75)
        painter_pts = [
            (0.0, -0.5 * length - 0.04, 0.56),
            (0.06, -0.5 * length + 0.25, 0.52),
            (0.04, -0.5 * length + 0.65, 0.44),
            (0.10, -0.5 * length + 0.84, 0.43),
            (-0.08, -0.5 * length + 0.88, 0.43),
            (-0.06, -0.5 * length + 0.74, 0.44),
        ]
        c.add_tube(painter_pts, radii=0.012, sides=6, mat="surface:rope", closed_loop=False, cap_bevel=0.003, wear=0.7)

    # Apply natural 6 deg beach list around Y axis and rest lowest point cleanly at z = 0.0!
    list_rad = math.radians(6.0)
    rot_m = Euler((0.0, list_rad, 0.0), "XYZ").to_matrix().to_4x4()
    for v in c._bm.verts:
        v.co = rot_m @ v.co
    min_z = min(v.co.z for v in c._bm.verts)
    for v in c._bm.verts:
        v.co.z -= min_z

    # Helper to apply the exact same beach list + ground shift to collider points.
    def xform(pt: tuple[float, float, float]) -> list[float]:
        v = rot_m @ Vector(pt)
        return [v.x, v.y, v.z - min_z]

    # 5 convex hull colliders (<= 12) preserving the open cockpit!
    def hull_slice(t0: float, t1: float, side_sign: float | None) -> dict[str, object]:
        pts: list[list[float]] = []
        for t in (t0, t1):
            hb, kz, sz = _boat_hull_params(t)
            y = (t - 0.5) * length
            if side_sign is None:
                pts.extend([
                    xform((-hb, y, sz)), xform((hb, y, sz)),
                    xform((-hb * 0.65, y, kz)), xform((hb * 0.65, y, kz)),
                ])
            else:
                s = side_sign
                pts.extend([
                    xform((s * hb, y, sz)), xform((s * (hb - 0.14), y, sz)),
                    xform((s * hb * 0.72, y, kz + 0.04)), xform((s * (hb * 0.72 - 0.14), y, kz + 0.04)),
                ])
        return hull_collider_blender(pts)

    sole_pts = []
    for t in (0.14, 0.86):
        hb, kz, _ = _boat_hull_params(t)
        y = (t - 0.5) * length
        for sx in (-1.0, 1.0):
            sole_pts.append(xform((sx * hb * 0.68, y, kz)))
            sole_pts.append(xform((sx * hb * 0.68, y, kz + 0.12)))

    colliders = [
        hull_slice(0.0, 0.24, None),      # bow
        hull_slice(0.24, 0.86, -1.0),     # port hull wall
        hull_slice(0.24, 0.86, 1.0),      # starboard hull wall
        hull_collider_blender(sole_pts),  # bottom sole
        hull_slice(0.86, 1.0, None),      # stern transom
    ]
    return c, colliders


PROP_BUILDERS: dict[str, Callable[[int], tuple[SolidCollector, list[dict[str, object]]]]] = {
    "fence": build_fence,
    "gate": build_gate,
    "cart": build_cart,
    "well": build_well,
    "trough": build_trough,
    "beach_boat": build_beach_boat,
}
