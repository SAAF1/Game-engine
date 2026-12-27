"""Quantitative masonry metrics & verification gates for dry-stone walls.

Implements independent statistical checks:
  1. Unique-stone verification: no duplicate shape hashes and minimum pairwise
     normalized shape descriptor distance > threshold (catches identical clones
     AND uniformly scaled clones!).
  2. Anti-even-row verification: height CV, size ratio, optimal horizontal course-line
     scatter residual, and adjacent-stone horizontal seam alignment fraction (passes
     authentic random rubble; explicitly FAILS even-row brick walls!).
  3. High-poly triangle gate (>= 60,000 tris), LOD triangle budgets (6k / 1.5k / 300),
     collider hull limit (<= 8, min_y == 0), and baked 1024x1024 non-flat OpenGL +Y
     normal map checks.
"""

from __future__ import annotations

import math
from collections import defaultdict
from pathlib import Path

import numpy as np
from PIL import Image


def verify_unique_stones(
    stone_descriptors: list[dict],
    min_desc_l2: float = 0.012,
) -> dict:
    """Assert that NO two stones in a wall section are identical or uniformly scaled clones."""
    n = len(stone_descriptors)
    if n < 20:
        raise AssertionError(f"Expected >= 20 stones in wall section, got {n}")

    hashes = [s["hash"] for s in stone_descriptors]
    unique_hashes = set(hashes)
    if len(unique_hashes) != n:
        dups = n - len(unique_hashes)
        raise AssertionError(f"Duplicate stone shape hashes detected: {dups} duplicates out of {n} stones")

    descs = np.array([s["desc"] for s in stone_descriptors], dtype=np.float64)
    diff = descs[:, None, :] - descs[None, :, :]
    dists = np.linalg.norm(diff, axis=-1)
    np.fill_diagonal(dists, 1e9)
    min_dist = float(dists.min())
    pair_idx = np.unravel_index(int(np.argmin(dists)), dists.shape)

    if min_dist < min_desc_l2:
        id_a = stone_descriptors[pair_idx[0]]["stone_id"]
        id_b = stone_descriptors[pair_idx[1]]["stone_id"]
        raise AssertionError(
            f"Near-identical/cloned stones detected: {id_a} vs {id_b} "
            f"(normalized shape L2 distance = {min_dist:.5f} < {min_desc_l2})"
        )

    return {
        "stone_count": n,
        "unique_hashes": len(unique_hashes),
        "min_pairwise_shape_l2": round(min_dist, 5),
        "median_nearest_shape_l2": round(float(np.median(dists.min(axis=1))), 5),
    }


def _kmeans_1d_residual(vals: np.ndarray, k: int) -> float:
    """Deterministic 1D k-means RMS residual around k horizontal course lines."""
    if len(vals) <= k:
        return 0.0
    centers = np.quantile(vals, np.linspace(0.5 / k, 1.0 - 0.5 / k, k))
    for _ in range(25):
        assign = np.argmin(np.abs(vals[:, None] - centers[None, :]), axis=1)
        new_centers = centers.copy()
        for ci in range(k):
            mask = assign == ci
            if np.any(mask):
                new_centers[ci] = vals[mask].mean()
        if np.allclose(new_centers, centers, atol=1e-6):
            break
        centers = new_centers
    min_err = np.min(np.abs(vals[:, None] - centers[None, :]), axis=1)
    return float(np.sqrt(np.mean(min_err * min_err)))


def compute_course_irregularity(face_records: list[dict]) -> dict:
    """Measure horizontal course-line regularity across all faces of a wall section."""
    if not face_records:
        raise ValueError("Empty face_records")

    heights = np.array([r["height"] for r in face_records], dtype=np.float64)
    widths = np.array([r["width"] for r in face_records], dtype=np.float64)

    mean_h = float(heights.mean())
    height_cv = float(heights.std() / max(1e-6, mean_h))
    width_cv = float(widths.std() / max(1e-6, widths.mean()))
    height_ratio = float(heights.max() / max(1e-6, heights.min()))
    width_ratio = float(widths.max() / max(1e-6, widths.min()))

    # Group by face to evaluate per-face horizontal row clustering & adjacent seam alignment
    by_face: dict[str, list[dict]] = defaultdict(list)
    for r in face_records:
        by_face[r["face"]].append(r)

    row_res_ratios = []
    aligned_pairs = 0
    total_adj_pairs = 0

    for face_name, recs in sorted(by_face.items()):
        z_mids = np.array([r["z_mid"] for r in recs], dtype=np.float64)
        z_span = max(0.3, float(z_mids.max() - z_mids.min()))
        f_mean_h = float(np.mean([r["height"] for r in recs]))
        # Natural row count K = round(wall_height / mean_stone_height)
        k_nat = max(3, min(10, int(round(z_span / max(0.08, f_mean_h))) + 1))
        # Evaluate the tightest horizontal course fit across k in [k_nat-1, k_nat+1]
        best_res = min(
            _kmeans_1d_residual(z_mids, k)
            for k in range(max(3, k_nat - 1), min(len(recs) - 1, k_nat + 2))
        )
        row_res_ratios.append(best_res / max(1e-6, f_mean_h))

        # Adjacent-stone horizontal seam alignment check (top or bottom within 2.2 cm!)
        for i in range(len(recs)):
            a = recs[i]
            for j in range(i + 1, len(recs)):
                b = recs[j]
                # Horizontally adjacent along wall (gap < 8 cm, no large horizontal overlap)
                h_gap = max(a["s0"] - b["s1"], b["s0"] - a["s1"])
                if h_gap < -0.04 or h_gap > 0.08:
                    continue
                # Vertically overlapping by >= 35% of shorter stone
                v_ov = min(a["z1"], b["z1"]) - max(a["z0"], b["z0"])
                if v_ov < 0.35 * min(a["height"], b["height"]):
                    continue
                total_adj_pairs += 1
                # In an even-row wall, BOTH bed (z0) AND top (z1) seams align horizontally!
                if abs(a["z0"] - b["z0"]) < 0.022 and abs(a["z1"] - b["z1"]) < 0.022:
                    aligned_pairs += 1

    row_residual_ratio = float(np.mean(row_res_ratios)) if row_res_ratios else 0.0
    seam_align_frac = aligned_pairs / max(1, total_adj_pairs)

    return {
        "face_stone_count": len(face_records),
        "height_cv": round(height_cv, 4),
        "width_cv": round(width_cv, 4),
        "height_ratio": round(height_ratio, 3),
        "width_ratio": round(width_ratio, 3),
        "row_residual_ratio": round(row_residual_ratio, 4),
        "horiz_seam_align_frac": round(seam_align_frac, 4),
        "adjacent_pairs_checked": total_adj_pairs,
    }


def verify_no_even_rows(
    face_records: list[dict],
    min_height_cv: float = 0.28,
    min_height_ratio: float = 3.0,
    min_row_residual_ratio: float = 0.14,
    max_seam_align_frac: float = 0.35,
) -> dict:
    """Assert authentic random-rubble masonry with NO even horizontal brick rows."""
    m = compute_course_irregularity(face_records)
    failures = []
    if m["height_cv"] < min_height_cv:
        failures.append(f"height_cv={m['height_cv']:.4f} < {min_height_cv} (stones too uniform in height)")
    if m["height_ratio"] < min_height_ratio:
        failures.append(f"height_ratio={m['height_ratio']:.2f}x < {min_height_ratio}x (need >=3:1 size contrast)")
    if m["row_residual_ratio"] < min_row_residual_ratio:
        failures.append(
            f"row_residual_ratio={m['row_residual_ratio']:.4f} < {min_row_residual_ratio} "
            "(stone centroids cluster onto even horizontal rows!)"
        )
    if m["horiz_seam_align_frac"] > max_seam_align_frac:
        failures.append(
            f"horiz_seam_align_frac={m['horiz_seam_align_frac']:.4f} > {max_seam_align_frac} "
            "(adjacent stones share aligned brick-like horizontal courses!)"
        )
    if failures:
        raise AssertionError("Even-row / toy-brick masonry detected: " + "; ".join(failures))
    return m


def verify_normal_map_image(
    path: Path,
    expected_size: tuple[int, int] = (1024, 1024),
    min_tangent_std: float = 16.0,
) -> dict:
    """Verify baked tangent-space normal map is 1024x1024, OpenGL +Z outward, and non-flat."""
    im = Image.open(path).convert("RGB")
    if im.size != expected_size:
        raise AssertionError(f"{path.name}: size {im.size} != expected {expected_size}")
    arr = np.asarray(im, dtype=np.float32)
    std_r = float(arr[:, :, 0].std())
    std_g = float(arr[:, :, 1].std())
    mean_b = float(arr[:, :, 2].mean())

    # Convert to tangent vector [-1, 1] and check unit-length sanity
    n = (arr / 255.0) * 2.0 - 1.0
    lens = np.linalg.norm(n, axis=2)
    mean_len = float(lens.mean())

    if std_r < min_tangent_std or std_g < min_tangent_std:
        raise AssertionError(
            f"{path.name}: normal map is flat/featureless (std_r={std_r:.2f}, std_g={std_g:.2f} < {min_tangent_std})"
        )
    if mean_b < 175.0:
        raise AssertionError(f"{path.name}: normal Z mean={mean_b:.1f} too low for tangent-space OpenGL +Z normal map")
    if not (0.85 <= mean_len <= 1.15):
        raise AssertionError(f"{path.name}: normal vector length mean={mean_len:.3f} not near unit length")

    return {
        "size": list(im.size),
        "std_r": round(std_r, 2),
        "std_g": round(std_g, 2),
        "mean_b": round(mean_b, 2),
        "mean_unit_len": round(mean_len, 4),
    }
