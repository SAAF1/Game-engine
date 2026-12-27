"""Authentic DSWA northern coastal random-rubble dry-stone wall packing solver.

Generates three modular, seamlessly joinable wall sections with ZERO even rows,
ZERO toy bricks, and ZERO duplicate stones:
  1. `dry_stone_wall_straight` (~2.50 m straight battered run)
  2. `dry_stone_wall_corner`   (~1.60 x 1.60 m 90-degree L-corner with interlocking quoins)
  3. `dry_stone_wall_end`      (~1.60 m weathered cheek-end / gateway pillar & tumbled end)

Uses a continuous 1D lowest-valley skyline solver with:
  - Unequal heavy footing boulders at base (min_z = 0)
  - 3.5:1+ size ratio mixing tall "jumper/riser" boulders, long flat "spanner" slabs,
    medium irregular fieldstones, and small angular pinning wedges
  - Running-bond joint crossing ("one on two, two on one") — never stacked seams
  - Full-thickness protruding through-stones at staggered heights
  - Recessed dark rubble hearting core (zero daylight leaks through crevices)
  - Irregular canted "cock-and-hen" ragged coping stones along the ridge
"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

import numpy as np

from rock_sculpt import SculptedStone, SeededRng, sculpt_fieldstone, value_noise_3d


# Battered wall profile constants (meters, Blender Z-up)
BASE_WIDTH = 0.68      # total thickness at ground z = 0.0
SHOULDER_WIDTH = 0.42  # total thickness at shoulder z = 0.94
SHOULDER_Z = 0.94      # nominal shoulder height before ragged coping


def half_width_at_z(z: float) -> float:
    """Linear battered half-width from base (0.34 m) to shoulder (0.21 m)."""
    t = max(0.0, min(1.0, z / SHOULDER_Z))
    return 0.5 * (BASE_WIDTH * (1.0 - t) + SHOULDER_WIDTH * t)


@dataclass
class WallSectionData:
    name: str
    stones: list[SculptedStone]
    hearting_verts: np.ndarray   # (N, 3) float64 Blender Z-up
    hearting_faces: np.ndarray   # (M, 3) int32 outward CCW
    hearting_colors: np.ndarray  # (N, 4) float32
    hearting_uv: np.ndarray      # (N, 2) float32
    colliders_gltf: list[dict]   # [{"hull": [[x, y, z], ...]}, ...] in glTF Y-up
    face_records: list[dict] = field(default_factory=list)  # for anti-even-row metrics


def _build_hearting_box(
    x0: float,
    x1: float,
    y_center: float,
    z_top_fn,
    inset: float,
    seed_name: str,
    axis: str = "X",
) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """Build a watertight, battered, rough-displaced inner dark rubble hearting core.

    Inset ~6.5 cm inside the outer stone faces so crevices plunge into real shadowed
    depth and never show sky/daylight through the wall.
    """
    rng = SeededRng(f"hearting::{seed_name}")
    nu = max(14, int(round(abs(x1 - x0) / 0.10)))
    nz = 10
    nv = 4

    # Parametric grid on the 6 faces of a battered prism, welded cleanly as a closed mesh
    # Build via clean vertex grid on a closed topological box!
    # Easiest watertight approach: build 2D cross-section rings along the wall axis + end caps!
    s_vals = np.linspace(x0, x1, nu + 1)
    # Cross-section perimeter loop (CCW when viewed from +s):
    # bottom (y- -> y+), right face (z=0 -> z_top), top (y+ -> y-), left face (z_top -> z=0)
    verts_list: list[np.ndarray] = []
    ring_size = 2 * nv + 2 * nz  # unique vertices per ring

    for si, s in enumerate(s_vals):
        zt = float(z_top_fn(s))
        zt = max(0.22, zt)
        ring_pts = []
        # Bottom edge: v from -1 to +1 (excluding +1)
        hw0 = max(0.06, half_width_at_z(0.0) - inset)
        for j in range(nv):
            frac = -1.0 + 2.0 * (j / nv)
            ring_pts.append((s, y_center + frac * hw0, 0.0))
        # +Y battered face: z from 0 to zt (excluding zt)
        for k in range(nz):
            zf = zt * (k / nz)
            hw = max(0.05, half_width_at_z(zf) - inset)
            ring_pts.append((s, y_center + hw, zf))
        # Top edge: v from +1 to -1 (excluding -1)
        hwt = max(0.05, half_width_at_z(zt) - inset)
        for j in range(nv):
            frac = 1.0 - 2.0 * (j / nv)
            ring_pts.append((s, y_center + frac * hwt, zt))
        # -Y battered face: z from zt to 0 (excluding 0)
        for k in range(nz):
            zf = zt * (1.0 - k / nz)
            hw = max(0.05, half_width_at_z(zf) - inset)
            ring_pts.append((s, y_center - hw, zf))
        verts_list.extend(ring_pts)

    verts = np.array(verts_list, dtype=np.float64)
    if axis == "Y":
        # Swap X and Y (wall runs along Y, centered at X = y_center)
        verts = np.stack([verts[:, 1], verts[:, 0], verts[:, 2]], axis=1)

    # Slight rocky roughness on interior vertices (keep z=0 flat on ground!)
    n_seed = rng.u32()
    rough = value_noise_3d(verts, 5.5, n_seed) * 0.016
    z_mask = np.clip(verts[:, 2] / 0.10, 0.0, 1.0)
    if axis == "X":
        verts[:, 1] += rough * z_mask
    else:
        verts[:, 0] += rough * z_mask
    verts[:, 2] = np.maximum(0.0, verts[:, 2] + rough * 0.4 * z_mask)

    faces = []
    # Side quads between consecutive rings
    for si in range(nu):
        b0 = si * ring_size
        b1 = (si + 1) * ring_size
        for r in range(ring_size):
            rn = (r + 1) % ring_size
            a, b, c, d = b0 + r, b0 + rn, b1 + rn, b1 + r
            if axis == "X":
                faces.append((a, c, b))
                faces.append((a, d, c))
            else:
                faces.append((a, b, c))
                faces.append((a, c, d))

    # End caps with center vertices (watertight!)
    c_start = verts[0:ring_size].mean(axis=0)
    c_end = verts[nu * ring_size : (nu + 1) * ring_size].mean(axis=0)
    idx_start = len(verts)
    idx_end = len(verts) + 1
    verts = np.vstack([verts, c_start[None, :], c_end[None, :]])

    for r in range(ring_size):
        rn = (r + 1) % ring_size
        if axis == "X":
            faces.append((idx_start, r, rn))
            faces.append((idx_end, nu * ring_size + rn, nu * ring_size + r))
        else:
            faces.append((idx_start, rn, r))
            faces.append((idx_end, nu * ring_size + r, nu * ring_size + rn))

    faces_arr = np.array(faces, dtype=np.int32)

    # Dark shadowed damp earth/rubble vertex colors + simple planar UV
    n_pts = len(verts)
    noise_c = value_noise_3d(verts, 9.0, rng.u32())
    val = np.clip(0.14 + 0.06 * noise_c, 0.08, 0.24)
    colors = np.stack(
        [
            val,
            np.full(n_pts, 0.44, dtype=np.float32),
            np.zeros(n_pts, dtype=np.float32),
            np.clip(0.55 + 0.35 * (1.0 - verts[:, 2]), 0.3, 0.95),
        ],
        axis=1,
    ).astype(np.float32)

    uv = np.stack([(verts[:, 0] + verts[:, 1]) * 1.4, verts[:, 2] * 1.4], axis=1).astype(np.float32)
    return verts, faces_arr, colors, uv


def _merge_hearting_meshes(
    meshes: list[tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]]
) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    vs, fs, cs, uvs = [], [], [], []
    v_off = 0
    for v, f, c, u in meshes:
        vs.append(v)
        fs.append(f + v_off)
        cs.append(c)
        uvs.append(u)
        v_off += len(v)
    return (
        np.vstack(vs),
        np.vstack(fs),
        np.vstack(cs),
        np.vstack(uvs),
    )


def _pack_random_rubble_face(
    section_name: str,
    face_tag: str,
    s_start: float,
    s_end: float,
    point_and_frame_fn,
    shoulder_z_fn,
    rng: SeededRng,
    face_sign: float,
    stones_out: list[SculptedStone],
    face_records_out: list[dict],
    skip_intervals: list[tuple[float, float, float, float]] | None = None,
    subdiv_large: int = 3,
    subdiv_small: int = 2,
) -> None:
    """Pack one battered wall face with irregular random-rubble stones (ZERO even rows!).

    Algorithm:
      1. Maintain a 1 cm resolution skyline height profile H[i] across [s_start, s_end].
      2. Place heavy, unequal-height irregular footing boulders along z = 0 so the base
         already forms a broken, undulating skyline (heights 0.14 - 0.34 m!).
      3. Iteratively fill the LOWEST valley in H[i] using a 4:1 size-ratio mix of:
           - Tall chunky "jumper/riser" boulders (0.19 - 0.30 m tall) that break any row line!
           - Long flat "spanner/slate" slabs (0.055 - 0.105 m tall, 0.25 - 0.44 m wide)
             bridging across vertical joints below!
           - Medium irregular fieldstones (0.10 - 0.18 m tall)
           - Small angular pinning wedges (0.048 - 0.095 m tall, 0.08 - 0.15 m wide)
      4. Joint-crossing rule: bias horizontal span so stone edges stay clear of joints below.
    """
    length = s_end - s_start
    if length < 0.15:
        return

    step = 0.01  # 1 cm skyline grid
    n_bins = max(12, int(round(length / step)))
    skyline = np.zeros(n_bins, dtype=np.float64)
    target_z = np.array(
        [float(shoulder_z_fn(s_start + (i + 0.5) * step)) for i in range(n_bins)],
        dtype=np.float64,
    )
    # Track vertical joint s-positions at current skyline surface for running-bond crossing
    recent_joints: list[tuple[float, float]] = []  # (s_pos, z_top)

    # Pre-seed skyline if skip_intervals (e.g., corner quoins or through-stones) occupy parts
    if skip_intervals:
        for ia, ib, za, zb in skip_intervals:
            i0 = max(0, int(math.floor((ia - s_start) / step)))
            i1 = min(n_bins, int(math.ceil((ib - s_start) / step)))
            if i1 > i0 and za <= 0.02:
                skyline[i0:i1] = np.maximum(skyline[i0:i1], zb)

    stone_idx = 0

    def emit_stone(role: str, s0: float, s1: float, z0: float, z1: float, depth_v: float, proud: float) -> None:
        nonlocal stone_idx
        stone_idx += 1
        s_mid = 0.5 * (s0 + s1)
        z_mid = 0.5 * (z0 + z1)
        w_u = max(0.065, s1 - s0)
        h_w = max(0.045, z1 - z0)

        # Evaluate local centerline point and battered outward basis
        c_line, t_vec, n_out = point_and_frame_fn(s_mid)
        n_face = n_out * face_sign
        hw = half_width_at_z(z_mid)
        # Depth capped so stone doesn't burst through opposite face
        d_clamped = min(depth_v, max(0.14, 1.35 * hw))
        # Position stone so its outer face sits at hw + proud (battered surface with natural relief)
        v_center = hw + proud - 0.48 * d_clamped
        center_world = c_line + n_face * v_center + np.array([0.0, 0.0, z_mid], dtype=np.float64)

        # Local basis columns: [tangent_u, outward_face_v, up_w]
        # Keep right-handed frame so triangle winding stays strictly outward!
        up_vec = np.array([0.0, 0.0, 1.0], dtype=np.float64)
        u_axis = np.cross(n_face, up_vec)
        u_len = np.linalg.norm(u_axis)
        if u_len < 1e-6:
            u_axis = t_vec
        else:
            u_axis /= u_len
        # Check right-handedness: det([u, n_face, up]) = (u x n_face) . up
        if float(np.dot(np.cross(u_axis, n_face), up_vec)) < 0:
            u_axis = -u_axis
        basis = np.column_stack([u_axis, n_face, up_vec])

        # Use subdiv=3 (1280 tris) on larger stones, subdiv=2 (320 tris) on smaller stones/pinnings
        area = w_u * h_w
        subdiv = subdiv_large if (area >= 0.030 or role in ("footing", "jumper", "quoin")) else subdiv_small

        st = sculpt_fieldstone(
            stone_id=f"{section_name}:{face_tag}:{stone_idx:03d}",
            role=role,
            size_xyz=(w_u, d_clamped, h_w),
            center_world=center_world,
            frame_basis=basis,
            subdivisions=subdiv,
            wall_height_frac=max(0.0, min(1.0, z_mid / 1.15)),
        )
        # Clamp base footings cleanly onto z >= 0.0 so min_z == 0.0 (no buried roots poking below ground)
        if z0 <= 0.02:
            min_z = float(st.verts_world[:, 2].min())
            if min_z < 0.0:
                st.verts_world[:, 2] -= min_z
                st.center_world[2] -= min_z
            elif min_z > 0.008:
                st.verts_world[:, 2] -= min_z
                st.center_world[2] -= min_z

        stones_out.append(st)
        face_records_out.append(
            {
                "face": f"{section_name}:{face_tag}",
                "stone_id": st.stone_id,
                "role": role,
                "s0": round(float(s0), 4),
                "s1": round(float(s1), 4),
                "s_mid": round(float(s_mid), 4),
                "z0": round(float(z0), 4),
                "z1": round(float(z1), 4),
                "z_mid": round(float(z_mid), 4),
                "width": round(float(w_u), 4),
                "height": round(float(h_w), 4),
            }
        )

    # ------------------------------------------------------------------
    # Pass 1: Heavy unequal-height footing boulders along z = 0
    # ------------------------------------------------------------------
    cursor = s_start
    while cursor < s_end - 0.08:
        # Skip if already occupied by corner quoin
        bi = min(n_bins - 1, max(0, int((cursor - s_start) / step)))
        if skyline[bi] > 0.05:
            cursor += 0.04
            continue

        rem = s_end - cursor
        if rem < 0.24:
            w = rem
        elif rem < 0.42:
            w = rem if rng.random() < 0.55 else rng.between(0.16, rem - 0.14)
        else:
            w = rng.between(0.20, 0.48)

        # Wildly varied footing heights (0.14 m to 0.34 m!) -> immediately breaks horizontal line!
        h_choice = rng.random()
        if h_choice < 0.30:
            h = rng.between(0.24, 0.34)
        elif h_choice < 0.70:
            h = rng.between(0.16, 0.24)
        else:
            h = rng.between(0.12, 0.17)

        # Respect sloped shoulder on weathered end section
        mid_bin = min(n_bins - 1, max(0, int((cursor + 0.5 * w - s_start) / step)))
        h = min(h, max(0.12, target_z[mid_bin] * 0.78))

        s0 = cursor
        s1 = min(s_end, cursor + w)
        # Small realistic stone-to-stone edge gap (6-14 mm)
        gap = rng.between(0.006, 0.014)
        emit_stone(
            role="footing",
            s0=s0 + 0.5 * gap,
            s1=s1 - 0.5 * gap,
            z0=0.0,
            z1=h,
            depth_v=rng.between(0.28, 0.38),
            proud=rng.between(-0.012, 0.032),
        )
        i0 = max(0, int(round((s0 - s_start) / step)))
        i1 = min(n_bins, int(round((s1 - s_start) / step)))
        skyline[i0:i1] = np.maximum(skyline[i0:i1], h)
        recent_joints.append((s1, h))
        cursor = s1

    # ------------------------------------------------------------------
    # Pass 2: Iterative Lowest-Valley Random-Rubble Filling (NO EVEN ROWS!)
    # ------------------------------------------------------------------
    max_iters = 260
    for _ in range(max_iters):
        deficit = target_z - skyline
        if float(deficit.max()) < 0.065:
            break

        # Find the lowest valley bin that still has meaningful room below shoulder
        eligible = np.where(deficit >= 0.065)[0]
        if len(eligible) == 0:
            break

        # Pick the globally lowest elevation among eligible bins (breaks rows naturally!)
        min_idx = int(eligible[np.argmin(skyline[eligible])])
        h_min = float(skyline[min_idx])

        # Expand valley left and right while skyline stays within +0.055 m of h_min
        tol_step = rng.between(0.035, 0.075)
        l_idx = min_idx
        while l_idx > 0 and skyline[l_idx - 1] <= h_min + tol_step and deficit[l_idx - 1] >= 0.055:
            l_idx -= 1
        r_idx = min_idx
        while r_idx < n_bins - 1 and skyline[r_idx + 1] <= h_min + tol_step and deficit[r_idx + 1] >= 0.055:
            r_idx += 1

        val_s0 = s_start + l_idx * step
        val_s1 = s_start + (r_idx + 1) * step
        val_w = val_s1 - val_s0

        # Allow stones to bridge slightly onto a higher adjacent shoulder (crossing joints!)
        if val_w < 0.14 and (l_idx > 0 or r_idx < n_bins - 1):
            # Narrow pocket: 60% pinning wedge, 40% wider spanner bridging across!
            if rng.random() < 0.62:
                role = "pinning"
                s0, s1 = val_s0, val_s1
                if s1 - s0 < 0.085:
                    pad = 0.5 * (0.085 - (s1 - s0))
                    s0 = max(s_start, s0 - pad)
                    s1 = min(s_end, s1 + pad)
                h = rng.between(0.052, 0.105)
            else:
                role = "spanner"
                span_w = rng.between(0.24, 0.42)
                s_c = 0.5 * (val_s0 + val_s1) + rng.between(-0.05, 0.05)
                s0 = max(s_start, s_c - 0.5 * span_w)
                s1 = min(s_end, s0 + span_w)
                s0 = max(s_start, s1 - span_w)
                h = rng.between(0.062, 0.112)
        else:
            # Choose authentic random-rubble archetype with strong 3.5:1+ size contrast!
            pick = rng.random()
            if pick < 0.24:
                # Tall chunky JUMPER / RISER boulder — destroys horizontal course lines!
                role = "jumper"
                w_target = rng.between(0.18, min(0.36, max(0.20, val_w * 0.92)))
                h = rng.between(0.19, 0.29)
            elif pick < 0.54:
                # Long thin SPANNER / SLATE slab — bridges 2+ joints!
                role = "spanner"
                w_target = rng.between(0.26, min(0.46, max(0.28, val_w + 0.14)))
                h = rng.between(0.055, 0.105)
            elif pick < 0.86:
                # Irregular medium fieldstone
                role = "body"
                w_target = rng.between(0.15, min(0.32, max(0.18, val_w * 0.95)))
                h = rng.between(0.105, 0.185)
            else:
                # Small angular pinning wedge tucked into irregular corner
                role = "pinning"
                w_target = rng.between(0.085, 0.145)
                h = rng.between(0.050, 0.095)

            # Place inside valley (biased toward left/right edge or spanning across valley center)
            if w_target >= val_w:
                s_c = 0.5 * (val_s0 + val_s1) + rng.between(-0.04, 0.04)
                s0 = max(s_start, s_c - 0.5 * w_target)
                s1 = min(s_end, s0 + w_target)
                s0 = max(s_start, s1 - w_target)
            else:
                # Place near one side of valley so the remaining pocket stays irregular!
                if rng.random() < 0.5:
                    s0 = val_s0
                    s1 = min(s_end, s0 + w_target)
                else:
                    s1 = val_s1
                    s0 = max(s_start, s1 - w_target)

            # Joint-crossing nudge: avoid aligning left/right edge with a recent joint below!
            for js, jz in recent_joints[-28:]:
                if abs(jz - h_min) < 0.14:
                    if abs(s0 - js) < 0.032 and (s1 - s0) > 0.14:
                        shift = rng.between(0.035, 0.065) * (1.0 if s0 >= js else -1.0)
                        ns0 = max(s_start, min(s_end - (s1 - s0), s0 + shift))
                        s1 = ns0 + (s1 - s0)
                        s0 = ns0
                        break
                    if abs(s1 - js) < 0.032 and (s1 - s0) > 0.14:
                        shift = rng.between(0.035, 0.065) * (1.0 if s1 >= js else -1.0)
                        ns0 = max(s_start, min(s_end - (s1 - s0), s0 + shift))
                        s1 = ns0 + (s1 - s0)
                        s0 = ns0
                        break

        i0 = max(0, int(round((s0 - s_start) / step)))
        i1 = min(n_bins, int(round((s1 - s_start) / step)))
        if i1 <= i0:
            skyline[min_idx] += 0.08
            continue

        # Seat firmly down IN the valley (20th percentile, NEVER lifted onto a high neighbor leaving a cavern!)
        base_z = float(np.quantile(skyline[i0:i1], 0.22)) - 0.012
        base_z = max(0.0, base_z)
        local_target = float(np.mean(target_z[i0:i1]))
        rem_h = local_target - base_z
        if rem_h < 0.048:
            skyline[i0:i1] = np.maximum(skyline[i0:i1], local_target)
            continue

        # Trim height smoothly near the irregular top shoulder (leaving slight natural wave +-3 cm)
        if h > rem_h + 0.03:
            h = max(0.052, rem_h + rng.between(-0.015, 0.028))

        z0 = base_z
        z1 = z0 + h

        gap = rng.between(0.002, 0.007)
        # Varied proudness: jumpers & some body stones protrude proudly; pinnings recess slightly
        if role == "pinning":
            proud = rng.between(-0.024, 0.006)
            depth_v = rng.between(0.16, 0.24)
        elif role == "jumper":
            proud = rng.between(0.006, 0.038)
            depth_v = rng.between(0.25, 0.34)
        elif role == "spanner":
            proud = rng.between(-0.012, 0.026)
            depth_v = rng.between(0.23, 0.33)
        else:
            proud = rng.between(-0.014, 0.028)
            depth_v = rng.between(0.22, 0.32)

        emit_stone(
            role=role,
            s0=s0 + 0.5 * gap,
            s1=s1 - 0.5 * gap,
            z0=z0,
            z1=z1,
            depth_v=depth_v,
            proud=proud,
        )

        # Update skyline with gentle random slope across stone top so next stone settles organically
        slope = rng.between(-0.014, 0.014)
        top_prof = z1 + np.linspace(-slope, slope, i1 - i0)
        skyline[i0:i1] = np.maximum(skyline[i0:i1], top_prof)
        recent_joints.append((s0, z1))
        recent_joints.append((s1, z1))

    # ------------------------------------------------------------------
    # Pass 3: Master-waller pinning/chocking sweep (fills any bare pocket >= 8 x 6 cm!)
    # ------------------------------------------------------------------
    grid_res = 0.02
    ns = max(8, int(round(length / grid_res)))
    nz = max(8, int(round(1.00 / grid_res)))
    occ = np.zeros((ns, nz), dtype=np.bool_)
    this_face = f"{section_name}:{face_tag}"
    for rec in face_records_out:
        if rec["face"] != this_face:
            continue
        is0 = max(0, int(math.floor((rec["s0"] - s_start) / grid_res)))
        is1 = min(ns, int(math.ceil((rec["s1"] - s_start) / grid_res)))
        iz0 = max(0, int(math.floor(rec["z0"] / grid_res)))
        iz1 = min(nz, int(math.ceil(rec["z1"] / grid_res)))
        occ[is0:is1, iz0:iz1] = True

    # Scan for uncovered pockets well inside the wall face and wedge pinning stones cleanly into them
    for _ in range(36):
        best_pocket = None
        best_area = 0
        for si in range(1, ns - 1):
            s_here = s_start + (si + 0.5) * grid_res
            z_lim = float(shoulder_z_fn(s_here)) - 0.04
            iz_max = min(nz - 1, int(z_lim / grid_res))
            for zi in range(2, iz_max):
                if occ[si, zi]:
                    continue
                # Expand empty rectangle greedily
                w_cells = 1
                while si + w_cells < ns - 1 and not occ[si + w_cells, zi]:
                    w_cells += 1
                h_cells = 1
                while zi + h_cells < iz_max and not np.any(occ[si : si + w_cells, zi + h_cells]):
                    h_cells += 1
                if w_cells >= 4 and h_cells >= 3 and (w_cells * h_cells) > best_area:
                    best_area = w_cells * h_cells
                    best_pocket = (si, zi, w_cells, h_cells)
        if best_pocket is None:
            break
        si, zi, wc, hc = best_pocket
        ps0 = s_start + si * grid_res - 0.012
        ps1 = s_start + (si + wc) * grid_res + 0.012
        pz0 = zi * grid_res - 0.012
        pz1 = (zi + hc) * grid_res + 0.012
        # Keep pinning stone dimensions realistic (max 24 x 16 cm)
        if ps1 - ps0 > 0.24:
            ps1 = ps0 + 0.24
        if pz1 - pz0 > 0.16:
            pz1 = pz0 + 0.16
        emit_stone(
            role="pinning",
            s0=max(s_start, ps0),
            s1=min(s_end, ps1),
            z0=max(0.0, pz0),
            z1=pz1,
            depth_v=rng.between(0.18, 0.26),
            proud=rng.between(-0.022, 0.010),
        )
        is0 = max(0, int(math.floor((ps0 - s_start) / grid_res)))
        is1 = min(ns, int(math.ceil((ps1 - s_start) / grid_res)))
        iz0 = max(0, int(math.floor(pz0 / grid_res)))
        iz1 = min(nz, int(math.ceil(pz1 / grid_res)))
        occ[is0:is1, iz0:iz1] = True


def _place_through_stones(
    section_name: str,
    tag: str,
    s_positions: list[float],
    point_and_frame_fn,
    rng: SeededRng,
    stones_out: list[SculptedStone],
) -> None:
    """Place classic northern dry-stone full-width through-stones (tie stones)."""
    for idx, s_pos in enumerate(s_positions):
        c_line, t_vec, n_out = point_and_frame_fn(s_pos)
        z_mid = rng.between(0.45, 0.74)
        hw = half_width_at_z(z_mid)
        full_depth = 2.0 * hw + rng.between(0.035, 0.068)  # protrudes slightly both faces!
        w_u = rng.between(0.22, 0.34)
        h_w = rng.between(0.10, 0.155)
        up_vec = np.array([0.0, 0.0, 1.0], dtype=np.float64)
        u_axis = np.cross(n_out, up_vec)
        u_axis /= max(1e-6, np.linalg.norm(u_axis))
        if float(np.dot(np.cross(u_axis, n_out), up_vec)) < 0:
            u_axis = -u_axis
        basis = np.column_stack([u_axis, n_out, up_vec])
        center_world = c_line + np.array([0.0, 0.0, z_mid], dtype=np.float64)
        st = sculpt_fieldstone(
            stone_id=f"{section_name}:{tag}:through:{idx:02d}",
            role="through",
            size_xyz=(w_u, full_depth, h_w),
            center_world=center_world,
            frame_basis=basis,
            subdivisions=3,
            wall_height_frac=z_mid / 1.15,
        )
        stones_out.append(st)


def _place_ragged_coping(
    section_name: str,
    tag: str,
    s_start: float,
    s_end: float,
    point_and_frame_fn,
    shoulder_z_fn,
    rng: SeededRng,
    stones_out: list[SculptedStone],
    cant_sign: float = 1.0,
) -> None:
    """Place authentic northern coastal canted/angled ragged coping stones (cock-and-hen).

    Each coping stone is a rough flat-ish irregular slab set on edge at ~65-82 deg cant
    with widely varying heights (0.17 - 0.30 m) and thicknesses (0.075 - 0.145 m), creating
    a craggy organic skyline (crest z ~ 1.13 - 1.27 m) — NEVER a flat brick cap!
    """
    cursor = s_start
    idx = 0
    while cursor < s_end - 0.05:
        thick = rng.between(0.078, 0.148)
        rem = s_end - cursor
        if rem < thick + 0.055:
            thick = rem
        s_mid = cursor + 0.5 * thick
        z_sh = float(shoulder_z_fn(s_mid))
        if z_sh < 0.45:
            break

        c_line, t_vec, n_out = point_and_frame_fn(s_mid)
        up_vec = np.array([0.0, 0.0, 1.0], dtype=np.float64)

        # Cant angle along wall tangent (tilted 10 to 26 deg from vertical, like real camstones!)
        cant_rad = cant_sign * math.radians(rng.between(10.0, 25.0))
        cc, sc = math.cos(cant_rad), math.sin(cant_rad)
        # Rotate (t_vec, up_vec) in the wall-longitudinal plane
        u_tilted = cc * t_vec - sc * up_vec
        w_tilted = sc * t_vec + cc * up_vec
        # Ensure right-handed basis [u_tilted, n_out, w_tilted]
        v_axis = np.cross(w_tilted, u_tilted)
        v_axis /= max(1e-6, np.linalg.norm(v_axis))
        basis = np.column_stack([u_tilted, v_axis, w_tilted])

        cope_h = rng.between(0.19, 0.31)
        cope_w = rng.between(0.36, 0.45)  # spans across wall top width
        # Embed bottom ~3.5 cm into shoulder so coping stones sit deeply locked in place
        z_center = z_sh - 0.032 + 0.48 * cope_h * cc
        lat_wiggle = rng.between(-0.018, 0.018)
        center_world = c_line + v_axis * lat_wiggle + np.array([0.0, 0.0, z_center], dtype=np.float64)

        st = sculpt_fieldstone(
            stone_id=f"{section_name}:{tag}:coping:{idx:02d}",
            role="coping",
            size_xyz=(thick * 0.94, cope_w, cope_h),
            center_world=center_world,
            frame_basis=basis,
            subdivisions=3 if idx % 2 == 0 else 2,
            wall_height_frac=0.95,
        )
        stones_out.append(st)
        idx += 1
        cursor += thick * rng.between(0.92, 1.04)


def _battered_prism_hull_gltf(
    x0: float,
    x1: float,
    y_center: float,
    z_top: float,
    axis: str = "X",
) -> dict:
    """Convex battered wall prism collider in glTF Y-up coordinates (min_y = 0.0)."""
    hw_bot = 0.5 * BASE_WIDTH
    hw_top = 0.5 * SHOULDER_WIDTH
    pts_bl = []
    for s in (x0, x1):
        for sign in (-1.0, 1.0):
            pts_bl.append((s, y_center + sign * hw_bot, 0.0))
            pts_bl.append((s, y_center + sign * hw_top, z_top))
    if axis == "Y":
        pts_bl = [(p[1], p[0], p[2]) for p in pts_bl]
    # Blender (X, Y, Z) -> glTF (X, Z, -Y)
    pts_gltf = [[round(p[0], 5), round(p[2], 5), round(-p[1], 5)] for p in pts_bl]
    return {"hull": pts_gltf}


# ---------------------------------------------------------------------------
# Section 1: Straight Modular Wall (~2.50 m)
# ---------------------------------------------------------------------------

def build_straight_section() -> WallSectionData:
    name = "dry_stone_wall_straight"
    rng = SeededRng("wall_section::straight::v1")
    stones: list[SculptedStone] = []
    face_records: list[dict] = []

    half_len = 1.25  # 2.50 m total length

    def p_frame(s: float):
        return (
            np.array([s, 0.0, 0.0], dtype=np.float64),
            np.array([1.0, 0.0, 0.0], dtype=np.float64),
            np.array([0.0, 1.0, 0.0], dtype=np.float64),
        )

    def shoulder_z(s: float) -> float:
        # Subtle organic undulation along the 2.5m crest (+/- 2.5 cm)
        return SHOULDER_Z + 0.022 * math.sin(s * 2.3 + 0.7) + 0.012 * math.cos(s * 5.1)

    # Front (+Y) and Back (-Y) faces packed independently with unique random rubble!
    _pack_random_rubble_face(
        name, "front", -half_len, half_len, p_frame, shoulder_z, rng, +1.0, stones, face_records
    )
    _pack_random_rubble_face(
        name, "back", -half_len, half_len, p_frame, shoulder_z, rng, -1.0, stones, face_records
    )
    # Full-width protruding through-stones
    _place_through_stones(name, "main", [-0.82, 0.08, 0.88], p_frame, rng, stones)
    # Ragged canted coping along ridge
    _place_ragged_coping(name, "main", -half_len + 0.03, half_len - 0.03, p_frame, shoulder_z, rng, stones, cant_sign=1.0)

    # Dark recessed rubble hearting core
    hv, hf, hc, huv = _build_hearting_box(
        -half_len + 0.03, half_len - 0.03, 0.0, lambda s: shoulder_z(s) - 0.02, inset=0.068, seed_name=name, axis="X"
    )

    colliders = [_battered_prism_hull_gltf(-half_len, half_len, 0.0, 1.18, axis="X")]

    return WallSectionData(
        name=name,
        stones=stones,
        hearting_verts=hv,
        hearting_faces=hf,
        hearting_colors=hc,
        hearting_uv=huv,
        colliders_gltf=colliders,
        face_records=face_records,
    )


# ---------------------------------------------------------------------------
# Section 2: 90-degree L-Corner (~1.60 x 1.60 m) with Interlocking Quoins
# ---------------------------------------------------------------------------

def build_corner_section() -> WallSectionData:
    name = "dry_stone_wall_corner"
    rng = SeededRng("wall_section::corner::v1")
    stones: list[SculptedStone] = []
    face_records: list[dict] = []

    # Leg A runs along X from x = -1.60 to x = 0.0 (centered on y = 0.0)
    # Leg B runs along +Y from y = 0.0 to y = +1.60 (centered on x = 0.0)
    # Outer corner vertex sits around (x = +hw, y = -hw)
    # Inner corner vertex sits around (x = -hw, y = +hw)

    def leg_a_frame(s: float):
        return (
            np.array([s, 0.0, 0.0], dtype=np.float64),
            np.array([1.0, 0.0, 0.0], dtype=np.float64),
            np.array([0.0, 1.0, 0.0], dtype=np.float64),
        )

    def leg_b_frame(s: float):
        return (
            np.array([0.0, s, 0.0], dtype=np.float64),
            np.array([0.0, 1.0, 0.0], dtype=np.float64),
            np.array([1.0, 0.0, 0.0], dtype=np.float64),
        )

    def shoulder_a(s: float) -> float:
        return SHOULDER_Z + 0.018 * math.sin(s * 2.7 + 1.1)

    def shoulder_b(s: float) -> float:
        return SHOULDER_Z + 0.018 * math.cos(s * 2.5 + 0.4)

    # 1. Interlocking irregular fieldstone corner QUOINS at the outer corner (x > 0, y < 0)
    #    Alternating long-on-X / long-on-Y with widely varying heights (0.12 - 0.28 m) — NOT even blocks!
    qz = 0.0
    q_idx = 0
    while qz < SHOULDER_Z - 0.04:
        qh = rng.between(0.13, 0.28) if q_idx == 0 else rng.between(0.11, 0.25)
        if qz + qh > SHOULDER_Z + 0.01:
            qh = max(0.08, SHOULDER_Z - qz)
        z_mid = qz + 0.5 * qh
        hw = half_width_at_z(z_mid)
        long_on_x = (q_idx % 2 == 0)
        len_x = rng.between(0.36, 0.52) if long_on_x else rng.between(0.24, 0.34)
        len_y = rng.between(0.24, 0.34) if long_on_x else rng.between(0.36, 0.52)
        proud_x = rng.between(-0.008, 0.022)
        proud_y = rng.between(-0.008, 0.022)
        cx = hw + proud_x - 0.48 * len_x
        cy = -(hw + proud_y) + 0.48 * len_y
        basis = np.eye(3, dtype=np.float64)
        st = sculpt_fieldstone(
            stone_id=f"{name}:quoin:{q_idx:02d}",
            role="quoin",
            size_xyz=(len_x, len_y, qh),
            center_world=np.array([cx, cy, z_mid], dtype=np.float64),
            frame_basis=basis,
            subdivisions=3,
            wall_height_frac=z_mid / 1.15,
        )
        if qz <= 0.01:
            min_z = float(st.verts_world[:, 2].min())
            st.verts_world[:, 2] -= min_z
            st.center_world[2] -= min_z
        stones.append(st)
        qz += qh - 0.008
        q_idx += 1

    # 2. Pack the 4 faces stopping cleanly against the outer quoins & inner corner
    # Leg A outer face (-Y): runs from x = -1.60 up to x = +0.02 (meets quoins cleanly)
    _pack_random_rubble_face(
        name, "legA_outer", -1.60, 0.02, leg_a_frame, shoulder_a, rng, -1.0, stones, face_records
    )
    # Leg A inner face (+Y): runs from x = -1.60 up to x = -0.22 (meets inner corner)
    _pack_random_rubble_face(
        name, "legA_inner", -1.60, -0.20, leg_a_frame, shoulder_a, rng, +1.0, stones, face_records
    )
    # Leg B outer face (+X): runs from y = -0.02 up to y = +1.60 (meets quoins cleanly)
    _pack_random_rubble_face(
        name, "legB_outer", -0.02, 1.60, leg_b_frame, shoulder_b, rng, +1.0, stones, face_records
    )
    # Leg B inner face (-X): runs from y = +0.20 up to y = +1.60 (meets inner corner)
    _pack_random_rubble_face(
        name, "legB_inner", 0.20, 1.60, leg_b_frame, shoulder_b, rng, -1.0, stones, face_records
    )

    # Inner corner vertical knit stones (fill inner elbow cleanly at x ~ -0.26, y ~ +0.26)
    iz = 0.0
    i_idx = 0
    while iz < SHOULDER_Z - 0.04:
        ih = rng.between(0.11, 0.24)
        if iz + ih > SHOULDER_Z:
            ih = max(0.08, SHOULDER_Z - iz)
        z_mid = iz + 0.5 * ih
        hw = half_width_at_z(z_mid)
        st = sculpt_fieldstone(
            stone_id=f"{name}:inner_knit:{i_idx:02d}",
            role="body",
            size_xyz=(rng.between(0.22, 0.34), rng.between(0.22, 0.34), ih),
            center_world=np.array([-hw * 0.72, hw * 0.72, z_mid], dtype=np.float64),
            frame_basis=np.eye(3, dtype=np.float64),
            subdivisions=2,
            wall_height_frac=z_mid / 1.15,
        )
        if iz <= 0.01:
            min_z = float(st.verts_world[:, 2].min())
            st.verts_world[:, 2] -= min_z
            st.center_world[2] -= min_z
        stones.append(st)
        iz += ih - 0.008
        i_idx += 1

    # Through-stones on both legs
    _place_through_stones(name, "legA", [-1.18, -0.54], leg_a_frame, rng, stones)
    _place_through_stones(name, "legB", [0.56, 1.20], leg_b_frame, rng, stones)

    # Coping stones wrapping both legs + diagonal corner cap stones
    _place_ragged_coping(name, "legA", -1.56, -0.14, leg_a_frame, shoulder_a, rng, stones, cant_sign=1.0)
    _place_ragged_coping(name, "legB", 0.14, 1.56, leg_b_frame, shoulder_b, rng, stones, cant_sign=1.0)

    # Corner turn coping stones (3 fanned irregular stones pivoting smoothly around 90 deg)
    for ci, ang_deg in enumerate((20.0, 45.0, 70.0)):
        ang = math.radians(ang_deg)
        t_v = np.array([math.cos(ang), math.sin(ang), 0.0], dtype=np.float64)
        n_v = np.array([math.sin(ang), -math.cos(ang), 0.0], dtype=np.float64)
        up_v = np.array([0.0, 0.0, 1.0], dtype=np.float64)
        basis = np.column_stack([t_v, n_v, up_v])
        cope_h = rng.between(0.22, 0.30)
        off_r = 0.04
        c_pos = np.array([-off_r * math.cos(ang), off_r * math.sin(ang), SHOULDER_Z - 0.03 + 0.48 * cope_h])
        st = sculpt_fieldstone(
            stone_id=f"{name}:corner_coping:{ci:02d}",
            role="coping",
            size_xyz=(rng.between(0.11, 0.15), rng.between(0.38, 0.46), cope_h),
            center_world=c_pos,
            frame_basis=basis,
            subdivisions=3,
            wall_height_frac=0.96,
        )
        stones.append(st)

    # Dark recessed hearting core (two overlapping battered legs forming clean L)
    h_a = _build_hearting_box(
        -1.56, 0.24, 0.0, lambda s: shoulder_a(s) - 0.02, inset=0.068, seed_name=f"{name}_A", axis="X"
    )
    h_b = _build_hearting_box(
        -0.24, 1.56, 0.0, lambda s: shoulder_b(s) - 0.02, inset=0.068, seed_name=f"{name}_B", axis="Y"
    )
    hv, hf, hc, huv = _merge_hearting_meshes([h_a, h_b])

    # 2 clean convex battered prism colliders covering the L-corner
    colliders = [
        _battered_prism_hull_gltf(-1.60, 0.34, 0.0, 1.18, axis="X"),
        _battered_prism_hull_gltf(-0.34, 1.60, 0.0, 1.18, axis="Y"),
    ]

    return WallSectionData(
        name=name,
        stones=stones,
        hearting_verts=hv,
        hearting_faces=hf,
        hearting_colors=hc,
        hearting_uv=huv,
        colliders_gltf=colliders,
        face_records=face_records,
    )


# ---------------------------------------------------------------------------
# Section 3: Weathered Cheek-End / Gateway Pillar & Tumbled Gap End (~1.60 m)
# ---------------------------------------------------------------------------

def build_end_section() -> WallSectionData:
    name = "dry_stone_wall_end"
    rng = SeededRng("wall_section::end::v1")
    stones: list[SculptedStone] = []
    face_records: list[dict] = []

    # Runs from x = -0.80 (mates cleanly with straight section!) to x = +0.80
    # Full battered wall from -0.80 to +0.26, heavy weathered cheek-end pillar at +0.26..+0.44,
    # partially tumbled / slumped shoulder & fallen stones at +0.44..+0.80!

    def p_frame(s: float):
        return (
            np.array([s, 0.0, 0.0], dtype=np.float64),
            np.array([1.0, 0.0, 0.0], dtype=np.float64),
            np.array([0.0, 1.0, 0.0], dtype=np.float64),
        )

    def shoulder_z(s: float) -> float:
        if s <= 0.18:
            return SHOULDER_Z + 0.018 * math.sin(s * 3.1 + 0.5)
        # Gentle slump toward the weathered cheek-end
        t = max(0.0, min(1.0, (s - 0.18) / 0.24))
        return SHOULDER_Z * (1.0 - 0.10 * t)

    # 1. Heavy interlocking CHEEK-END / GATEWAY PILLAR stones at x in [+0.16, +0.44]
    #    Built from wide, heavy, irregular double-headed tie stones (alternating broad/narrow)
    cz = 0.0
    c_idx = 0
    while cz < 0.86:
        ch = rng.between(0.15, 0.28) if c_idx == 0 else rng.between(0.11, 0.24)
        if cz + ch > 0.89:
            ch = max(0.09, 0.89 - cz)
        z_mid = cz + 0.5 * ch
        hw = half_width_at_z(z_mid)
        cheek_len = rng.between(0.24, 0.36)
        cheek_w = 2.0 * hw + rng.between(-0.01, 0.03)
        # Battered end face leans slightly inward with height
        x_end = 0.44 - 0.09 * (z_mid / SHOULDER_Z)
        cx = x_end - 0.48 * cheek_len
        st = sculpt_fieldstone(
            stone_id=f"{name}:cheek_end:{c_idx:02d}",
            role="quoin",
            size_xyz=(cheek_len, cheek_w, ch),
            center_world=np.array([cx, rng.between(-0.012, 0.012), z_mid], dtype=np.float64),
            frame_basis=np.eye(3, dtype=np.float64),
            subdivisions=3,
            wall_height_frac=z_mid / 1.15,
        )
        if cz <= 0.01:
            min_z = float(st.verts_world[:, 2].min())
            st.verts_world[:, 2] -= min_z
            st.center_world[2] -= min_z
        stones.append(st)
        cz += ch - 0.008
        c_idx += 1

    # 2. Pack Front (+Y) and Back (-Y) faces from x = -0.80 to +0.20 (meeting the cheek-end)
    _pack_random_rubble_face(
        name, "front", -0.80, 0.22, p_frame, shoulder_z, rng, +1.0, stones, face_records
    )
    _pack_random_rubble_face(
        name, "back", -0.80, 0.22, p_frame, shoulder_z, rng, -1.0, stones, face_records
    )

    # Through-stone near center
    _place_through_stones(name, "main", [-0.36], p_frame, rng, stones)

    # Ragged coping along the full-height run + heavy upright end-cap stone on the cheek-end
    _place_ragged_coping(name, "main", -0.77, 0.26, p_frame, shoulder_z, rng, stones, cant_sign=1.0)

    # Heavy sentinel coping cap stone crowning the cheek-end (slightly taller, sturdy northern gate-head!)
    end_cap = sculpt_fieldstone(
        stone_id=f"{name}:cheek_cap:00",
        role="coping",
        size_xyz=(0.24, 0.44, 0.26),
        center_world=np.array([0.28, 0.0, 0.99], dtype=np.float64),
        frame_basis=np.eye(3, dtype=np.float64),
        subdivisions=3,
        wall_height_frac=0.98,
    )
    stones.append(end_cap)

    # 3. Weathered tumbled / slumped gap stones resting naturally against the foot of the cheek-end
    #    (x in [+0.42, +0.80], sitting firmly on z = 0 with natural scatter — realistic coastal weathering!)
    tumble_specs = [
        # (cx, cy, sx, sy, sz, yaw_deg)
        (0.50,  0.04, 0.26, 0.34, 0.22,  14.0),
        (0.54, -0.14, 0.24, 0.26, 0.17, -28.0),
        (0.66,  0.08, 0.25, 0.22, 0.14,  42.0),
        (0.47,  0.17, 0.20, 0.22, 0.15, -18.0),
        (0.71, -0.11, 0.22, 0.19, 0.12,  65.0),
        (0.52, -0.02, 0.22, 0.28, 0.15,  -8.0),  # resting partly on top of the lower slumped pair!
    ]
    for ti, (tx, ty, sx, sy, sz, yaw) in enumerate(tumble_specs):
        ang = math.radians(yaw)
        ca, sa = math.cos(ang), math.sin(ang)
        basis = np.array([[ca, -sa, 0.0], [sa, ca, 0.0], [0.0, 0.0, 1.0]], dtype=np.float64)
        tz = 0.25 if ti == 5 else 0.5 * sz
        st = sculpt_fieldstone(
            stone_id=f"{name}:tumbled:{ti:02d}",
            role="tumbled",
            size_xyz=(sx, sy, sz),
            center_world=np.array([tx, ty, tz], dtype=np.float64),
            frame_basis=basis,
            subdivisions=3 if ti < 3 else 2,
            wall_height_frac=0.15,
        )
        if ti != 5:
            min_z = float(st.verts_world[:, 2].min())
            st.verts_world[:, 2] -= min_z
            st.center_world[2] -= min_z
        stones.append(st)

    # Dark recessed hearting core inside main body & cheek-end
    hv, hf, hc, huv = _build_hearting_box(
        -0.77, 0.34, 0.0, lambda s: shoulder_z(s) - 0.03, inset=0.068, seed_name=name, axis="X"
    )

    # 2 clean convex colliders: main wall+cheek-end prism + low tumbled toe prism (<= 8 hulls!)
    colliders = [
        _battered_prism_hull_gltf(-0.80, 0.42, 0.0, 1.18, axis="X"),
        _battered_prism_hull_gltf(0.36, 0.82, 0.0, 0.34, axis="X"),
    ]

    return WallSectionData(
        name=name,
        stones=stones,
        hearting_verts=hv,
        hearting_faces=hf,
        hearting_colors=hc,
        hearting_uv=huv,
        colliders_gltf=colliders,
        face_records=face_records,
    )


ALL_SECTION_BUILDERS = {
    "dry_stone_wall_straight": build_straight_section,
    "dry_stone_wall_corner": build_corner_section,
    "dry_stone_wall_end": build_end_section,
}
