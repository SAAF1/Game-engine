"""Verification suite for tools/hair-atlas.

Run with the Blender 5.3.1 Python venv:
    /home/antigravity/.cache/bpy531-venv/bin/python -m unittest discover -s tools/hair-atlas -v
"""

import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ATLAS_DIR = Path(__file__).resolve().parent
if str(ATLAS_DIR) not in sys.path:
    sys.path.insert(0, str(ATLAS_DIR))

import make  # noqa: E402


class CommittedAtlasTests(unittest.TestCase):
    """Check all TASK-hair-atlas.md deliverables and quantitative gates on committed outputs."""

    def _load_pair(self, name: str):
        shade_path = ATLAS_DIR / f"{name}_shade.png"
        data_path = ATLAS_DIR / f"{name}_data.png"
        self.assertTrue(shade_path.exists(), f"Missing {shade_path}")
        self.assertTrue(data_path.exists(), f"Missing {data_path}")
        shade = np.asarray(Image.open(shade_path), dtype=np.uint8)
        data = np.asarray(Image.open(data_path), dtype=np.uint8)
        return shade_path, data_path, shade, data

    def test_layout_format_and_clear_borders(self):
        for name in ("head", "beard"):
            _, _, shade, data = self._load_pair(name)
            self.assertEqual(shade.shape, (1024, 2048, 4), f"{name}_shade.png wrong shape")
            self.assertEqual(data.shape, (1024, 2048, 4), f"{name}_data.png wrong shape")
            # Greyscale shade: R == G == B everywhere
            self.assertTrue(np.array_equal(shade[..., 0], shade[..., 1]), f"{name}_shade R != G")
            self.assertTrue(np.array_equal(shade[..., 1], shade[..., 2]), f"{name}_shade G != B")
            # 4 clear pixels on left and right of every 256px column
            w = 2048 // make.KINDS
            for k in range(make.KINDS):
                s_col = shade[:, k * w : (k + 1) * w, 3]
                d_col = data[:, k * w : (k + 1) * w, 3]
                self.assertEqual(int(s_col[:, :4].max()), 0, f"{name} shade col {k} left border not clear")
                self.assertEqual(int(s_col[:, -4:].max()), 0, f"{name} shade col {k} right border not clear")
                self.assertEqual(int(d_col[:, :4].max()), 0, f"{name} data col {k} left border not clear")
                self.assertEqual(int(d_col[:, -4:].max()), 0, f"{name} data col {k} right border not clear")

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

    def test_data_channels_tangent_ao_and_ids(self):
        tx_stds = {}
        for name in ("head", "beard"):
            shade_path, data_path, shade, data = self._load_pair(name)
            mask = shade[..., 3] > 128
            tx = data[..., 0][mask].astype(np.float32) / 255.0 * 2.0 - 1.0
            ty = data[..., 1][mask].astype(np.float32) / 255.0 * 2.0 - 1.0
            tx_stds[name] = float(np.std(tx))
            # Root-to-tip flow points downward (+v -> ty > 0)
            self.assertGreater(float(np.median(ty)), 0.85, f"{name} tangent ty should point root-to-tip")
            # Strand IDs: 0 on empty pixels, 1..255 on covered pixels
            self.assertEqual(int(data[..., 3][shade[..., 3] == 0].max()), 0, f"{name} non-zero ID on empty pixel")
            self.assertGreater(int(data[..., 3][mask].min()), 0, f"{name} zero ID on covered pixel")

            # AO darker near roots (top) than tips (bottom) across columns
            m = make.measure_atlas(shade_path, data_path)
            for c in m["columns"]:
                self.assertLess(
                    c["ao_root_mean"],
                    c["ao_tip_mean"],
                    f"{name} col {c['col']} root AO ({c['ao_root_mean']}) not darker than tip AO ({c['ao_tip_mean']})",
                )

        # Beard strands are curlier -> broader horizontal tangent spread than head
        self.assertGreater(tx_stds["beard"], tx_stds["head"] * 1.3, "beard should be curlier than head")

    def test_comparison_image_and_size_budget(self):
        cmp_path = ATLAS_DIR / "compare.jpg"
        self.assertTrue(cmp_path.exists(), f"Missing {cmp_path}")
        with Image.open(cmp_path) as im:
            w, h = im.size
            self.assertGreaterEqual(w, 1200)
            self.assertGreaterEqual(h, 600)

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


class ExternalNpzAndDeterminismTests(unittest.TestCase):
    """Test external .npz ingestion (including linear color & 4-7 point strands) and bit-exact determinism."""

    def test_load_npz_with_color_and_low_point_count(self):
        rng = np.random.default_rng(42)
        n, p = 250, 4  # mimics public_man_beard.npz (4 points + linear color)
        roots = rng.uniform(-0.08, 0.08, (n, 1, 3)).astype(np.float32)
        t = np.linspace(0.0, 1.0, p, dtype=np.float32)[None, :, None]
        # Curved downward strands (~1 cm long)
        pts = roots + np.concatenate(
            [
                0.0015 * np.sin(t * 4.0 + rng.uniform(0, 6.28, (n, 1, 1))),
                np.broadcast_to(-0.012 * t, (n, p, 1)),
                0.0012 * np.cos(t * 3.5 + rng.uniform(0, 6.28, (n, 1, 1))),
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

            # Raw mode also works
            raw_loaded = make.load_npz_strands(npz_path, seed=5, raw=True)
            self.assertEqual(raw_loaded["points"].shape, (n, p, 3))

    def test_same_seed_gives_identical_pixels_twice(self):
        """Bake twice at 512x256 with the same seed and verify bit-identical PNG outputs."""
        strands = make.generate_head_strands(seed=5)
        with tempfile.TemporaryDirectory(prefix="test_det_") as td:
            td_path = Path(td)
            s1, d1 = td_path / "run1_shade.png", td_path / "run1_data.png"
            s2, d2 = td_path / "run2_shade.png", td_path / "run2_data.png"
            make.bake_atlas(strands, s1, d1, style="head", size=512, seed=5, samples=4)
            make.bake_atlas(strands, s2, d2, style="head", size=512, seed=5, samples=4)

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
