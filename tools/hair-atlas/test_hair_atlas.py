"""Verification suite for tools/hair-atlas.

Run with the Blender 5.3.1 Python venv:
    /home/antigravity/.cache/bpy531-venv/bin/python -m unittest discover -s tools/hair-atlas -v
"""

import hashlib
import math
import sys
import tempfile
import unittest
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

ATLAS_DIR = Path(__file__).resolve().parent
if str(ATLAS_DIR) not in sys.path:
    sys.path.insert(0, str(ATLAS_DIR))

import make  # noqa: E402


def _trace_column_strands(s_col: np.ndarray, d_col: np.ndarray) -> dict[int, list[tuple[int, float, int, float, float]]]:
    """Trace each strand ID in one 256-px column directly from PNG pixels.

    Returns `{strand_id: [(y, x_center, run_width, tx_enc, ty_enc), ...]}` for rows where
    that strand ID forms a single unoccluded contiguous run (width >= 2, alpha > 128).
    """
    h, w, _ = s_col.shape
    alpha_mask = s_col[..., 3] > 128
    ids = d_col[..., 3]
    tx_map = d_col[..., 0].astype(np.float32) / 255.0 * 2.0 - 1.0
    ty_map = d_col[..., 1].astype(np.float32) / 255.0 * 2.0 - 1.0

    # Collect per-row runs grouped by strand ID; keep only rows where the ID appears in one clean run
    traces: dict[int, list[tuple[int, float, int, float, float]]] = {}
    unique_sids = np.unique(ids[alpha_mask & (ids > 0)])
    for sid in unique_sids:
        sid_int = int(sid)
        m = alpha_mask & (ids == sid_int)
        ys = np.where(m.any(axis=1))[0]
        if len(ys) < 16:
            continue
        rows = []
        for y in ys:
            xs = np.where(m[y])[0]
            if len(xs) < 2:
                continue
            # Require a single contiguous horizontal run on this row (unoccluded cross-section)
            if int(xs[-1] - xs[0] + 1) != len(xs):
                continue
            xc = float(xs.mean())
            tx_v = float(tx_map[y, xs].mean())
            ty_v = float(ty_map[y, xs].mean())
            rows.append((int(y), xc, int(len(xs)), tx_v, ty_v))
        if len(rows) >= 16:
            traces[sid_int] = rows
    return traces


def validate_atlas_pixels(shade: np.ndarray, data: np.ndarray, style: str = "head") -> dict:
    """Inspect actual pixel content of a (shade, data) RGBA uint8 atlas pair.

    Raises AssertionError if any geometric, shading, directional, AO, uniqueness, or format
    requirement is violated — including flipped sideways tangents, flat grey shade, shade 4x
    too dark, duplicate/identical columns, edge-squashed vertical bars, or fake root AO ramps.
    """
    if shade.shape != (1024, 2048, 4):
        raise AssertionError(f"{style}_shade wrong shape: {shade.shape}")
    if data.shape != (1024, 2048, 4):
        raise AssertionError(f"{style}_data wrong shape: {data.shape}")

    # 1. Pure greyscale RGB in shade
    if not (np.array_equal(shade[..., 0], shade[..., 1]) and np.array_equal(shade[..., 1], shade[..., 2])):
        raise AssertionError(f"{style}_shade RGB channels are not neutral greyscale")

    h, w_tot, _ = shade.shape
    w = w_tot // make.KINDS

    # 2. 4 clear pixels on left and right of every 256 px column
    for k in range(make.KINDS):
        s_col = shade[:, k * w : (k + 1) * w, 3]
        d_col = data[:, k * w : (k + 1) * w, 3]
        if int(s_col[:, :4].max()) != 0 or int(s_col[:, -4:].max()) != 0:
            raise AssertionError(f"{style} shade col {k} 4px border is not clear")
        if int(d_col[:, :4].max()) != 0 or int(d_col[:, -4:].max()) != 0:
            raise AssertionError(f"{style} data col {k} 4px border is not clear")

    mask = shade[..., 3] > 128
    if int(mask.sum()) < 50_000:
        raise AssertionError(f"{style} has too few covered pixels: {int(mask.sum())}")

    # 3. Strand IDs: 0 on empty pixels, 1..255 on covered pixels
    if int(data[..., 3][shade[..., 3] == 0].max()) != 0:
        raise AssertionError(f"{style} has non-zero strand ID on empty pixel")
    if int(data[..., 3][mask].min()) <= 0:
        raise AssertionError(f"{style} has zero strand ID on covered pixel")

    # 4. Shade pixel content: reject flat grey shade AND shade 4x too dark (in sRGB or linear)
    srgb = shade[..., 0][mask].astype(np.float32) / 255.0
    lin = make._to_linear(srgb)
    srgb_mean = float(srgb.mean())
    lin_mean = float(lin.mean())
    srgb_std = float(srgb.std())
    srgb_range = float(np.percentile(srgb, 95) - np.percentile(srgb, 5))

    if not (0.52 <= srgb_mean <= 0.85) or not (0.25 <= lin_mean <= 0.72):
        raise AssertionError(
            f"{style} shade brightness out of range (possible dark/washed bake): "
            f"sRGB mean={srgb_mean:.3f} (need 0.52..0.85), linear mean={lin_mean:.3f} (need 0.25..0.72)"
        )
    if srgb_std < 0.06 or srgb_range < 0.22:
        raise AssertionError(
            f"{style} shade lacks 3D shading contrast (possible flat grey): "
            f"std={srgb_std:.4f} (need >=0.06), p95-p05={srgb_range:.4f} (need >=0.22)"
        )
    # Single hair in col 7 must also exhibit cylindrical shading (not a flat uniform strip)
    c7_shade = shade[:, 7 * w : 8 * w, :]
    c7_mask = c7_shade[..., 3] > 200
    c7_std = float((c7_shade[..., 0][c7_mask].astype(np.float32) / 255.0).std())
    if c7_std < 0.02:
        raise AssertionError(f"{style} col 7 single hair lacks cylindrical shading: std={c7_std:.4f} (<0.02)")

    # 5. Pairwise column uniqueness: reject duplicate / identical (or mirrored) columns
    col_alphas = [shade[:, k * w : (k + 1) * w, 3].astype(np.float32) / 255.0 for k in range(make.KINDS)]
    for i in range(make.KINDS):
        ai = col_alphas[i]
        ai_c = ai - ai.mean()
        ni = float(np.linalg.norm(ai_c)) + 1e-8
        for j in range(i + 1, make.KINDS):
            for variant_name, aj in (("direct", col_alphas[j]), ("mirrored", col_alphas[j][:, ::-1])):
                mae = float(np.mean(np.abs(ai - aj)))
                aj_c = aj - aj.mean()
                corr = float(np.sum(ai_c * aj_c) / (ni * (float(np.linalg.norm(aj_c)) + 1e-8)))
                if mae < 0.04 or corr > 0.75:
                    raise AssertionError(
                        f"{style} cols {i} and {j} ({variant_name}) are too similar/identical: "
                        f"alpha MAE={mae:.4f}, corr={corr:.3f}"
                    )

    # 6. Verify R/G tangent direction directly against traced 2D strand silhouettes in the PNG
    tx_all = data[..., 0][mask].astype(np.float32) / 255.0 * 2.0 - 1.0
    ty_all = data[..., 1][mask].astype(np.float32) / 255.0 * 2.0 - 1.0
    if float(np.median(ty_all)) <= 0.85:
        raise AssertionError(f"{style} tangent ty median={float(np.median(ty_all)):.3f} (must point downward >0.85)")

    obs_tx_list: list[float] = []
    enc_tx_list: list[float] = []
    edge_bar_violations = 0
    beard_root_ratios: list[float] = []

    step_dy = 10
    for k in range(make.KINDS):
        s_col = shade[:, k * w : (k + 1) * w, :]
        d_col = data[:, k * w : (k + 1) * w, :]
        traces = _trace_column_strands(s_col, d_col)
        for sid, rows in traces.items():
            row_map = {r[0]: r for r in rows}
            # Compare encoded tx against observed dx/ds along strand silhouette
            for y, xc, width_px, tx_v, _ in rows:
                if (y + step_dy) in row_map:
                    _, xc2, _, tx_v2, _ = row_map[y + step_dy]
                    dx = xc2 - xc
                    tx_obs = dx / math.hypot(dx, float(step_dy))
                    if abs(tx_obs) >= 0.04:
                        obs_tx_list.append(tx_obs)
                        enc_tx_list.append(0.5 * (tx_v + tx_v2))

            # Check for edge-squashed vertical bars in cols 0..6
            if k < 7:
                edge_run = 0
                edge_xs: list[float] = []
                prev_y = -999
                for y, xc, _, _, _ in rows:
                    near_edge = xc < 22.0 or xc > (w - 22.0)
                    if near_edge and (y - prev_y) <= 2:
                        edge_run += 1
                        edge_xs.append(xc)
                    else:
                        if edge_run >= 35 and float(np.std(edge_xs)) < 0.25:
                            edge_bar_violations += 1
                        edge_run = 1 if near_edge else 0
                        edge_xs = [xc] if near_edge else []
                    prev_y = y
                if edge_run >= 35 and float(np.std(edge_xs)) < 0.25:
                    edge_bar_violations += 1

                # Beard root taper check: top emergence should be narrower than mid-shaft (not flat-cut 10px pipes)
                if style == "beard":
                    y_min, y_max = rows[0][0], rows[-1][0]
                    span_y = y_max - y_min
                    if span_y >= 120:
                        top_ws = [r[2] for r in rows if r[0] <= y_min + 12]
                        mid_ws = [r[2] for r in rows if y_min + 0.25 * span_y <= r[0] <= y_min + 0.55 * span_y]
                        if len(top_ws) >= 3 and len(mid_ws) >= 10:
                            mid_med = float(np.median(mid_ws))
                            if mid_med >= 4.0:
                                beard_root_ratios.append(float(np.median(top_ws)) / mid_med)

    if len(obs_tx_list) < 50:
        raise AssertionError(f"{style} insufficient curved strand segments to verify tangent ({len(obs_tx_list)})")
    obs_arr = np.array(obs_tx_list, dtype=np.float64)
    enc_arr = np.array(enc_tx_list, dtype=np.float64)
    tx_corr = float(np.corrcoef(obs_arr, enc_arr)[0, 1])
    sign_agree = float(np.mean(np.sign(obs_arr) == np.sign(enc_arr)))
    if tx_corr < 0.70 or sign_agree < 0.85:
        raise AssertionError(
            f"{style} sideways tangent R does not match strand curve geometry (possibly flipped): "
            f"corr={tx_corr:.3f} (need >=0.70), sign_agree={sign_agree:.3f} (need >=0.85)"
        )

    if edge_bar_violations > 0:
        raise AssertionError(f"{style} detected {edge_bar_violations} edge-squashed straight vertical bars")

    if style == "beard":
        if len(beard_root_ratios) < 10:
            raise AssertionError(f"beard insufficient traced strands for root taper check ({len(beard_root_ratios)})")
        med_root_ratio = float(np.median(beard_root_ratios))
        if med_root_ratio >= 0.70:
            raise AssertionError(
                f"beard roots look flat-cut instead of tapered: median root/shaft width ratio={med_root_ratio:.3f} (>=0.70)"
            )

    # 7. Real 3D inter-strand AO in Blue channel:
    #    - Lone hair in col 7 must be unoccluded (~1.0, >=0.90) at BOTH root and tip (no painted ramp!)
    #    - Dense columns (cols 0-2) must be genuinely darker than col 7 (real inter-strand occlusion!)
    #    - Smooth multi-ray blue channel (low local high-frequency noise on interior pixels)
    c7_data = data[:, 7 * w : 8 * w, :]
    c7_top_m = c7_shade[: h // 4, :, 3] > 128
    c7_bot_m = c7_shade[h // 2 :, :, 3] > 128
    c7_ao_root = float(c7_data[: h // 4, :, 2][c7_top_m].mean() / 255.0)
    c7_ao_tip = float(c7_data[h // 2 :, :, 2][c7_bot_m].mean() / 255.0)
    c7_ao_all = float(c7_data[..., 2][c7_shade[..., 3] > 128].mean() / 255.0)
    if c7_ao_root < 0.90 or c7_ao_tip < 0.90:
        raise AssertionError(
            f"{style} col 7 lone hair AO should be unoccluded (~1.0), got root={c7_ao_root:.3f}, tip={c7_ao_tip:.3f} "
            "(fake vertical root ramp or scalp occluder present)"
        )

    dense_ao_vals = data[:, : 3 * w, 2][shade[:, : 3 * w, 3] > 128].astype(np.float32) / 255.0
    dense_ao_mean = float(dense_ao_vals.mean())
    if dense_ao_mean >= c7_ao_all - 0.03:
        raise AssertionError(
            f"{style} dense cols 0-2 AO ({dense_ao_mean:.3f}) is not darker than lone col 7 ({c7_ao_all:.3f}); "
            "real inter-strand occlusion missing"
        )

    # AO smoothness on same-strand interior pixels (rejects grainy 1-ray AO)
    ao_f = data[..., 2].astype(np.float32) / 255.0
    ao_blur = cv2.blur(ao_f, (3, 3))
    ids_full = data[..., 3]
    same_id_3x3 = (
        (ids_full[1:-1, 1:-1] > 0)
        & (shade[1:-1, 1:-1, 3] > 200)
        & (ids_full[:-2, 1:-1] == ids_full[1:-1, 1:-1])
        & (ids_full[2:, 1:-1] == ids_full[1:-1, 1:-1])
        & (ids_full[1:-1, :-2] == ids_full[1:-1, 1:-1])
        & (ids_full[1:-1, 2:] == ids_full[1:-1, 1:-1])
    )
    ao_hf_std = float((ao_f[1:-1, 1:-1][same_id_3x3] - ao_blur[1:-1, 1:-1][same_id_3x3]).std())
    if ao_hf_std >= 0.025:
        raise AssertionError(f"{style} blue AO channel is too grainy: high-freq std={ao_hf_std:.4f} (>=0.025)")

    return dict(
        srgb_mean=srgb_mean,
        lin_mean=lin_mean,
        srgb_std=srgb_std,
        tx_corr=tx_corr,
        sign_agree=sign_agree,
        c7_ao_root=c7_ao_root,
        c7_ao_tip=c7_ao_tip,
        dense_ao_mean=dense_ao_mean,
        ao_hf_std=ao_hf_std,
        tx_std=float(tx_all.std()),
    )


class CommittedAtlasTests(unittest.TestCase):
    """Check all TASK-hair-atlas.md deliverables, pixel content, and quantitative gates on committed outputs."""

    def _load_pair(self, name: str):
        shade_path = ATLAS_DIR / f"{name}_shade.png"
        data_path = ATLAS_DIR / f"{name}_data.png"
        self.assertTrue(shade_path.exists(), f"Missing {shade_path}")
        self.assertTrue(data_path.exists(), f"Missing {data_path}")
        shade = np.asarray(Image.open(shade_path), dtype=np.uint8)
        data = np.asarray(Image.open(data_path), dtype=np.uint8)
        return shade_path, data_path, shade, data

    def test_pixel_content_layout_tangents_ao_and_uniqueness(self):
        stats = {}
        for name in ("head", "beard"):
            _, _, shade, data = self._load_pair(name)
            stats[name] = validate_atlas_pixels(shade, data, style=name)

        # Beard strands are curlier -> broader horizontal tangent spread than head
        self.assertGreater(stats["beard"]["tx_std"], stats["head"]["tx_std"] * 1.3, "beard should be curlier than head")

    def test_coverage_within_10pp_of_baseline(self):
        # Compute live baseline from tools/characters/man/hair.py if available
        chars_dir = ATLAS_DIR.parent / "characters"
        baseline = list(make.BASELINE_COVERAGE_PCT)
        if chars_dir.exists():
            sys.path.insert(0, str(chars_dir))
            from man.hair import strand_picture

            ref = strand_picture(2048, seed=5)
            w = 2048 // make.KINDS
            baseline = [float(ref[:, k * w : (k + 1) * w, 3].mean() * 100.0) for k in range(make.KINDS)]

        for name in ("head", "beard"):
            shade_path, data_path, _, _ = self._load_pair(name)
            m = make.measure_atlas(shade_path, data_path)
            for c in m["columns"]:
                k = c["col"]
                delta = abs(c["mean_cov_pct"] - baseline[k])
                self.assertLessEqual(
                    delta,
                    10.0,
                    f"{name} col {k} coverage {c['mean_cov_pct']:.2f}% differs from baseline {baseline[k]:.2f}% by {delta:.2f} pp (>10 pp)",
                )

    def test_physical_strand_widths(self):
        head_m = make.measure_atlas(ATLAS_DIR / "head_shade.png", ATLAS_DIR / "head_data.png")
        beard_m = make.measure_atlas(ATLAS_DIR / "beard_shade.png", ATLAS_DIR / "beard_data.png")

        # Head cols 0..6: 0.06 to 0.10 mm on a 2.5 mm card
        for c in head_m["columns"][:7]:
            self.assertGreaterEqual(c["width_p50_mm"], 0.06, f"head col {c['col']} too thin: {c['width_p50_mm']} mm")
            self.assertLessEqual(c["width_p75_mm"], 0.10, f"head col {c['col']} too thick: {c['width_p75_mm']} mm")

        # Beard cols 0..6: coarser than head, up to 0.15 mm
        for ch, cb in zip(head_m["columns"][:7], beard_m["columns"][:7]):
            self.assertGreater(cb["width_p50_mm"], ch["width_p50_mm"], f"beard col {cb['col']} not coarser than head")
            self.assertLessEqual(cb["width_p75_mm"], 0.15, f"beard col {cb['col']} exceeds 0.15 mm: {cb['width_p75_mm']} mm")

        # Col 7: single hair matching baseline (~58 px)
        for name, m in (("head", head_m), ("beard", beard_m)):
            c7 = m["columns"][7]
            self.assertEqual(c7["unique_ids"], 1, f"{name} col 7 must contain exactly 1 strand ID")
            self.assertGreaterEqual(c7["id_run_p50_px"], 52.0, f"{name} col 7 too narrow: {c7['id_run_p50_px']} px")
            self.assertLessEqual(c7["id_run_p75_px"], 64.0, f"{name} col 7 too wide: {c7['id_run_p75_px']} px")

    def test_comparison_image_and_size_budget(self):
        cmp_path = ATLAS_DIR / "compare.jpg"
        self.assertTrue(cmp_path.exists(), f"Missing {cmp_path}")
        with Image.open(cmp_path) as im:
            w, h = im.size
            self.assertGreaterEqual(w, 1200)
            self.assertGreaterEqual(h, 600)
            arr = np.asarray(im.convert("RGB"), dtype=np.float32)
            # Verify right-most G06/G07 photo panels are real photos, not flat grey placeholders
            right_strip = arr[60:-20, -320:-20, :]
            self.assertGreater(float(right_strip.std()), 15.0, "compare.jpg photo panels look flat/missing")

        # Total committed files in tools/hair-atlas/ must be <= 6 MB (6,000,000 bytes)
        total_bytes = sum(
            p.stat().st_size
            for p in ATLAS_DIR.rglob("*")
            if p.is_file() and "__pycache__" not in p.parts
        )
        self.assertLessEqual(
            total_bytes,
            6_000_000,
            f"tools/hair-atlas/ total size {total_bytes / 1e6:.2f} MB exceeds 6.00 MB budget",
        )


class NegativeMutationTests(unittest.TestCase):
    """Explicit negative-check proofs: each damaged atlas variant MUST make validate_atlas_pixels fail."""

    @classmethod
    def setUpClass(cls):
        cls.pairs = {}
        for name in ("head", "beard"):
            cls.pairs[name] = (
                np.asarray(Image.open(ATLAS_DIR / f"{name}_shade.png"), dtype=np.uint8),
                np.asarray(Image.open(ATLAS_DIR / f"{name}_data.png"), dtype=np.uint8),
            )

    def test_rejects_flipped_sideways_tangent(self):
        for name, (shade, data) in self.pairs.items():
            bad_data = data.copy()
            bad_data[..., 0] = 255 - bad_data[..., 0]
            with self.assertRaisesRegex(AssertionError, "sideways tangent", msg=f"{name} flipped tx must fail"):
                validate_atlas_pixels(shade, bad_data, style=name)

    def test_rejects_flat_grey_shade(self):
        for name, (shade, data) in self.pairs.items():
            bad_shade = shade.copy()
            bad_shade[..., :3] = 175
            with self.assertRaisesRegex(AssertionError, "flat grey|contrast", msg=f"{name} flat grey shade must fail"):
                validate_atlas_pixels(bad_shade, data, style=name)

    def test_rejects_shade_4x_too_dark(self):
        for name, (shade, data) in self.pairs.items():
            # Case A: 4x darker in sRGB u8 space
            bad_srgb = shade.copy()
            bad_srgb[..., :3] = (bad_srgb[..., :3].astype(np.float32) / 4.0).astype(np.uint8)
            with self.assertRaisesRegex(AssertionError, "brightness", msg=f"{name} 4x dark (sRGB) must fail"):
                validate_atlas_pixels(bad_srgb, data, style=name)

            # Case B: 4x darker in linear luminance space (re-encoded to sRGB)
            bad_lin = shade.copy()
            lin_v = make._to_linear(bad_lin[..., 0].astype(np.float32) / 255.0) * 0.25
            srgb_u8 = np.clip(make._to_srgb(lin_v) * 255.0 + 0.5, 0, 255).astype(np.uint8)
            bad_lin[..., 0] = bad_lin[..., 1] = bad_lin[..., 2] = srgb_u8
            with self.assertRaisesRegex(AssertionError, "brightness", msg=f"{name} 4x dark (linear) must fail"):
                validate_atlas_pixels(bad_lin, data, style=name)

    def test_rejects_three_identical_columns(self):
        w = 2048 // make.KINDS
        for name, (shade, data) in self.pairs.items():
            bad_shade = shade.copy()
            bad_data = data.copy()
            for dst_col in (1, 2):
                bad_shade[:, dst_col * w : (dst_col + 1) * w, :] = shade[:, 0:w, :]
                bad_data[:, dst_col * w : (dst_col + 1) * w, :] = data[:, 0:w, :]
            with self.assertRaisesRegex(AssertionError, "similar/identical", msg=f"{name} 3 identical cols must fail"):
                validate_atlas_pixels(bad_shade, bad_data, style=name)

    def test_rejects_painted_root_ramp_on_lone_hair(self):
        w = 2048 // make.KINDS
        for name, (shade, data) in self.pairs.items():
            bad_data = data.copy()
            ramp = np.linspace(0.49, 1.0, 1024, dtype=np.float32)[:, None]
            c7_b = bad_data[:, 7 * w : 8 * w, 2].astype(np.float32) * ramp
            bad_data[:, 7 * w : 8 * w, 2] = np.clip(c7_b, 0, 255).astype(np.uint8)
            with self.assertRaisesRegex(AssertionError, "col 7 lone hair AO", msg=f"{name} fake col 7 ramp must fail"):
                validate_atlas_pixels(shade, bad_data, style=name)


class ExternalNpzAndDeterminismTests(unittest.TestCase):
    """Test external .npz ingestion (no edge squashing, linear color, 4-pt upsampling), error paths, and determinism."""

    def test_load_npz_with_color_low_point_count_and_no_edge_squashing(self):
        rng = np.random.default_rng(42)
        n, p = 250, 4  # mimics public_man_beard.npz (4 points + linear color)
        roots = rng.uniform(-0.08, 0.08, (n, 1, 3)).astype(np.float32)
        t = np.linspace(0.0, 1.0, p, dtype=np.float32)[None, :, None]
        # Strongly curved downward strands (~1 cm long) that would trigger np.clip if clamping were used
        pts = roots + np.concatenate(
            [
                0.0028 * np.sin(t * 4.5 + rng.uniform(0, 6.28, (n, 1, 1))),
                np.broadcast_to(-0.012 * t, (n, p, 1)),
                0.0018 * np.cos(t * 3.5 + rng.uniform(0, 6.28, (n, 1, 1))),
            ],
            axis=-1,
        ).astype(np.float32)
        rad = np.broadcast_to(np.array([4.0e-5, 3.6e-5, 2.8e-5, 1.0e-5], dtype=np.float32), (n, p)).copy()
        col = rng.uniform(0.002, 0.05, (n, p, 3)).astype(np.float16)

        with tempfile.TemporaryDirectory(prefix="test_npz_") as td:
            npz_path = Path(td) / "sample.npz"
            np.savez(npz_path, points=pts, radius=rad, color=col)

            loaded = make.load_npz_strands(npz_path, seed=5, raw=False)
            self.assertEqual(loaded["points"].ndim, 3)
            self.assertEqual(loaded["points"].shape[2], 3)
            self.assertGreaterEqual(loaded["points"].shape[1], 24)  # upsampled smoothly from 4 pts
            self.assertEqual(loaded["radius"].shape, loaded["points"].shape[:2])
            self.assertTrue(np.all((loaded["strand_id"] >= 1) & (loaded["strand_id"] <= 255)))
            self.assertTrue(np.all((loaded["tone"] >= 0.24) & (loaded["tone"] <= 0.96)))
            # Cols 0-6 preserve exact input radius scale (~0.04 mm peak radius)
            c06 = loaded["column"] < 7
            self.assertAlmostEqual(float(loaded["radius"][c06, 0].mean()), 4.0e-5, places=6)

            # Verify zero strands are squashed flat against column margins or cross the 4-px clear border
            for i in range(len(loaded["points"])):
                k = int(loaded["column"][i])
                x_left = -make.ATLAS_WIDTH_M * 0.5 + k * make.CARD_WIDTH_M
                x_right = x_left + make.CARD_WIDTH_M
                x = loaded["points"][i, :, 0]
                r = loaded["radius"][i]
                self.assertTrue(np.all(x - r >= x_left + 0.00004), f"npz strand {i} enters left 4px clear border")
                self.assertTrue(np.all(x + r <= x_right - 0.00004), f"npz strand {i} enters right 4px clear border")
                dx = np.abs(np.diff(x))
                near_edge = ((x - x_left) < 0.00022) | ((x_right - x) < 0.00022)
                self.assertFalse(
                    int(np.sum(dx < 1e-7)) >= 2 and bool(np.any(near_edge)),
                    f"npz strand {i} was squashed flat against a column edge",
                )

            # Raw mode also works
            raw_loaded = make.load_npz_strands(npz_path, seed=5, raw=True)
            self.assertEqual(raw_loaded["points"].shape, (n, p, 3))

    def test_missing_reference_photo_raises_instead_of_grey_panel(self):
        with self.assertRaises(FileNotFoundError):
            make._load_photo_crop(Path("/nonexistent/missing_g06.jpg"), None, (0.0, 0.0, 1.0, 1.0), 64)
        with self.assertRaises(FileNotFoundError):
            make._load_photo_crop(None, "nonexistent-ref:no/such/photo.jpg", (0.0, 0.0, 1.0, 1.0), 64)

    def test_same_seed_gives_identical_pixels_twice(self):
        """Bake twice at 512x256 with the same seed and verify bit-identical PNG outputs."""
        strands = make.generate_head_strands(seed=5)
        with tempfile.TemporaryDirectory(prefix="test_det_") as td:
            td_path = Path(td)
            s1, d1 = td_path / "run1_shade.png", td_path / "run1_data.png"
            s2, d2 = td_path / "run2_shade.png", td_path / "run2_data.png"
            make.bake_atlas(strands, s1, d1, style="head", size=512, seed=5, samples=4, ao_samples=8)
            make.bake_atlas(strands, s2, d2, style="head", size=512, seed=5, samples=4, ao_samples=8)

            self.assertEqual(
                hashlib.sha256(s1.read_bytes()).hexdigest(),
                hashlib.sha256(s2.read_bytes()).hexdigest(),
                "shade.png was not bit-exact deterministic across runs with same seed",
            )
            self.assertEqual(
                hashlib.sha256(d1.read_bytes()).hexdigest(),
                hashlib.sha256(d2.read_bytes()).hexdigest(),
                "data.png was not bit-exact deterministic across runs with same seed",
            )


if __name__ == "__main__":
    unittest.main()
