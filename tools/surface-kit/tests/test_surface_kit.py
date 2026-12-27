"""Automated tests for tools/surface-kit — every test includes ONE damaged result that makes it FAIL."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

import numpy as np
from PIL import Image

from surface_kit.cli import build_all, build_surface
from surface_kit.color import linear_luminance, u8_to_linear
from surface_kit.height import height_to_normal
from surface_kit.metrics import (
    border_seam_metrics,
    low_freq_drift_metrics,
    normal_map_metrics,
    overlay_mask_metrics,
    tiling_periodicity_metrics,
)

TOOL_ROOT = Path(__file__).resolve().parent.parent
REPO_ROOT = TOOL_ROOT.parents[1]
SURFACES_DIR = TOOL_ROOT / "surfaces"
SCANS_DIR = SURFACES_DIR / "scans"
OVERLAYS_DIR = SURFACES_DIR / "overlays"
CATALOG_PATH = TOOL_ROOT / "catalog.json"
DEFAULT_PHOTOS = Path("/home/antigravity/SAAF1/worktrees/gemini-photos/collab/gemini/photos")


# --- Validators (each passes on good outputs and raises AssertionError on damaged results) ---


def validate_identical_trees(dir_a: Path, dir_b: Path) -> None:
    files_a = sorted(p.relative_to(dir_a) for p in dir_a.rglob("*") if p.is_file())
    files_b = sorted(p.relative_to(dir_b) for p in dir_b.rglob("*") if p.is_file())
    if files_a != files_b:
        raise AssertionError(f"File sets differ: {files_a} vs {files_b}")
    for rel in files_a:
        ha = hashlib.sha256((dir_a / rel).read_bytes()).hexdigest()
        hb = hashlib.sha256((dir_b / rel).read_bytes()).hexdigest()
        if ha != hb:
            raise AssertionError(f"Non-deterministic bytes in {rel}: {ha} != {hb}")


def validate_border_seams(img_u8: np.ndarray, max_ratio: float = 1.0) -> None:
    m = border_seam_metrics(img_u8)
    if m["ratio_x"] > max_ratio or m["ratio_y"] > max_ratio:
        raise AssertionError(f"Visible border seam: ratio_x={m['ratio_x']}, ratio_y={m['ratio_y']} (> {max_ratio})")


def validate_low_freq_drift(rgb_u8: np.ndarray, max_std: float = 0.035, preserve_y: bool = False) -> None:
    m = low_freq_drift_metrics(rgb_u8, preserve_y=preserve_y)
    if m["macro_block_std"] > max_std:
        raise AssertionError(f"Excessive low-frequency lighting drift: macro_block_std={m['macro_block_std']} (> {max_std})")


def validate_opengl_normal(nor_u8: np.ndarray, height_f32: np.ndarray | None = None, min_len: float = 0.80) -> None:
    if nor_u8.dtype != np.uint8 or nor_u8.ndim != 3 or nor_u8.shape[2] != 3:
        raise AssertionError(f"Normal map must be 8-bit RGB, got {nor_u8.dtype} {nor_u8.shape}")
    m = normal_map_metrics(nor_u8, height_f32=height_f32)
    if not (min_len <= m["len_mean"] <= 1.04):
        raise AssertionError(f"Normal vectors not unit length: len_mean={m['len_mean']} (min={min_len})")
    if m["z_mean"] < 0.70 or m["z_min"] < -0.05:
        raise AssertionError(f"Invalid Z hemisphere in normal map: z_mean={m['z_mean']}, z_min={m['z_min']}")
    if height_f32 is not None:
        if m["corr_dhdx_r"] >= -0.20:
            raise AssertionError(f"Normal X sign wrong (expected corr(dh/dx, R) < -0.20): {m['corr_dhdx_r']}")
        if m["corr_dhdy_g"] <= 0.20:
            raise AssertionError(f"Normal Y sign wrong (expected OpenGL +Y corr(dh/dy, G) > +0.20): {m['corr_dhdy_g']}")


def validate_stain_immunity(clean_nor: np.ndarray, stained_nor: np.ndarray, stain_mask: np.ndarray) -> None:
    """Normal map inside a dark stain must not deviate sharply from clean cloth (stains are not holes!)."""
    # Compare normal vectors inside the stain region (and along the stain's boundary rim where naive height creates a cliff!)
    nc = (clean_nor.astype(np.float32) / 255.0) * 2.0 - 1.0
    ns = (stained_nor.astype(np.float32) / 255.0) * 2.0 - 1.0
    rim = stain_mask > 0.1
    diff_xy = np.abs(nc[rim, :2] - ns[rim, :2]).mean()
    if diff_xy > 0.06:
        raise AssertionError(f"Dark stain corrupted normal map (mean |dn_xy|={diff_xy:.4f} > 0.06)")


def validate_plank_boards(surface_json: dict, expected_count: int) -> None:
    if surface_json.get("grain") not in ("u", "v"):
        raise AssertionError(f"Plank surface missing valid grain: {surface_json.get('grain')}")
    boards = surface_json.get("boards")
    if not isinstance(boards, list) or len(boards) != expected_count:
        raise AssertionError(f"Expected {expected_count} boards, got {boards}")
    prev_end = 0.0
    for b in boards:
        if not (isinstance(b, list) and len(b) == 2 and 0.0 <= b[0] < b[1] <= 1.0):
            raise AssertionError(f"Invalid board interval: {b}")
        if b[0] < prev_end:
            raise AssertionError(f"Overlapping/out-of-order board intervals: {boards}")
        prev_end = b[1]


def validate_overlay_mask(mask_u8: np.ndarray, nor_u8: np.ndarray, mode: str) -> None:
    m = overlay_mask_metrics(mask_u8, mode=mode)
    if m["non_repeat_border_max"] > 0.02:
        raise AssertionError(f"Overlay mask leaks onto non-repeating border: {m['non_repeat_border_max']}")
    if not (0.04 <= m["coverage"] <= 0.70):
        raise AssertionError(f"Overlay mask coverage out of range: {m['coverage']}")
    # Outside mask (mask == 0), normal must be neutral flat (128, 128, 255)
    bg = mask_u8 == 0
    if int(bg.sum()) > 100:
        n_bg = nor_u8[bg].astype(np.float32)
        dev = float(np.abs(n_bg - np.array([128.0, 128.0, 255.0], dtype=np.float32)).mean())
        if dev > 4.0:
            raise AssertionError(f"Normal map not flat outside overlay mask (mean dev={dev:.2f} > 4.0)")


def validate_cooker_schema(surface_folder: Path, name: str) -> None:
    script = (
        "import { readSurface } from './tools/cooker/src/surfaces.mjs'; "
        f"readSurface({json.dumps(str(surface_folder))}, {json.dumps(name)});"
    )
    proc = subprocess.run(["node", "--input-type=module", "-e", script], cwd=REPO_ROOT, capture_output=True, text=True)
    if proc.returncode != 0:
        raise AssertionError(f"Cooker rejected {name}: {proc.stderr.strip() or proc.stdout.strip()}")


def validate_wet_vs_dry_roughness(wet_arm: np.ndarray, dry_arm: np.ndarray) -> None:
    wet_r = float(wet_arm[..., 1].mean()) / 255.0
    dry_r = float(dry_arm[..., 1].mean()) / 255.0
    if not (wet_r + 0.20 < dry_r):
        raise AssertionError(f"Expected wet shingle noticeably glossier than dry: wet={wet_r:.3f}, dry={dry_r:.3f}")


def validate_size_budget(total_bytes: int, limit_mb: float = 10.0) -> None:
    limit_bytes = int(limit_mb * 1024 * 1024)
    if total_bytes > limit_bytes:
        raise AssertionError(f"Total size {total_bytes / (1024 * 1024):.2f} MB exceeds {limit_mb:.1f} MB budget")


def validate_no_periodicity_spike(rgb_u8: np.ndarray, max_half_corr: float = 0.14) -> None:
    m = tiling_periodicity_metrics(rgb_u8)
    if m["max_half_shift_corr"] > max_half_corr:
        raise AssertionError(
            f"Tiling periodicity / half-period clone spike detected: max_half_shift_corr={m['max_half_shift_corr']} (> {max_half_corr})"
        )


def validate_scan_bit_depth_and_format(arr: np.ndarray, expected_size: int) -> None:
    if arr.dtype != np.uint8:
        raise AssertionError(f"Scan must be 8-bit uint8 (matching assets/surfaces/scans), got {arr.dtype}")
    if arr.ndim != 3 or arr.shape[2] != 3:
        raise AssertionError(f"Scan must be 3-channel RGB, got shape {arr.shape}")
    if arr.shape[0] != expected_size or arr.shape[1] != expected_size:
        raise AssertionError(f"Scan dimensions {arr.shape[:2]} != textureSize {expected_size}")
    if expected_size % 4 != 0:
        raise AssertionError(f"textureSize {expected_size} must be a multiple of 4 for BC7/ASTC")


# --- Test Suite ---


class SurfaceKitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.catalog = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
        assert SURFACES_DIR.exists(), f"Run surface_kit first to populate {SURFACES_DIR}"

    def test_01_determinism_same_bytes_twice(self) -> None:
        """One command makes identical bytes twice; flipping 1 byte fails."""
        with tempfile.TemporaryDirectory() as t1, tempfile.TemporaryDirectory() as t2:
            d1, d2 = Path(t1), Path(t2)
            build_all(CATALOG_PATH, DEFAULT_PHOTOS, d1, proofs_dir=None, only={"sail_weave"})
            build_all(CATALOG_PATH, DEFAULT_PHOTOS, d2, proofs_dir=None, only={"sail_weave"})
            validate_identical_trees(d1, d2)

            # Damaged result: flip 1 byte in d2's diffuse scan
            p = d2 / "scans" / "sail_weave_diff.webp"
            raw = bytearray(p.read_bytes())
            raw[-1] ^= 0xFF
            p.write_bytes(bytes(raw))
            with self.assertRaises(AssertionError):
                validate_identical_trees(d1, d2)

    def test_02_border_seam_step_no_larger_than_interior(self) -> None:
        """Every tileable surface has border step <= interior neighbor step; broken border fails."""
        for spec in self.catalog["materials"]:
            name = spec["name"]
            for suffix in ("diff", "nor", "arm"):
                arr = np.asarray(Image.open(SCANS_DIR / f"{name}_{suffix}.webp").convert("RGB"))
                validate_border_seams(arr, max_ratio=1.0)

        # Damaged result: inject a sharp brightness discontinuity on column 0 of sail_weave_diff
        damaged = np.asarray(Image.open(SCANS_DIR / "sail_weave_diff.webp").convert("RGB")).copy()
        damaged[:, :6, :] = np.clip(damaged[:, :6, :].astype(np.int32) - 80, 0, 255).astype(np.uint8)
        with self.assertRaises(AssertionError):
            validate_border_seams(damaged, max_ratio=1.0)

    def test_03_low_frequency_lighting_drift_stripped(self) -> None:
        """Delighting strips slow brightness gradients; keeping a lighting ramp fails."""
        spec = next(m for m in self.catalog["materials"] if m["name"] == "sail_weave")
        clean = np.asarray(Image.open(DEFAULT_PHOTOS / spec["input"]).convert("RGB"))

        # Inject a strong 45% corner-to-corner studio lighting gradient
        h, w, _ = clean.shape
        yy, xx = np.meshgrid(np.linspace(-0.22, 0.22, h), np.linspace(-0.22, 0.22, w), indexing="ij")
        ramp = np.clip(1.0 + xx + yy, 0.55, 1.45)[..., None]
        lit_bad = np.clip(clean.astype(np.float32) * ramp, 0, 255).astype(np.uint8)

        res = build_surface(lit_bad, spec)
        validate_low_freq_drift(res["diff"], max_std=0.035)

        # Damaged result: raw un-delighted image with lighting gradient intact
        with self.assertRaises(AssertionError):
            validate_low_freq_drift(lit_bad, max_std=0.035)

    def test_04_normal_map_opengl_y_convention_and_unit_length(self) -> None:
        """All normals match OpenGL +Y up & 8-bit RGB unit length; flipping G (DirectX) fails."""
        # Build one surface in memory to check height-to-normal sign correlation directly
        spec = next(m for m in self.catalog["materials"] if m["name"] == "rope_tarred")
        raw = np.asarray(Image.open(DEFAULT_PHOTOS / spec["input"]).convert("RGB"))
        res = build_surface(raw, spec)
        validate_opengl_normal(res["nor"], height_f32=res["height"], min_len=0.98)

        # Also validate every saved scan normal on disk (post-WebP 4:2:0)
        for m in self.catalog["materials"]:
            nor = np.asarray(Image.open(SCANS_DIR / f"{m['name']}_nor.webp").convert("RGB"))
            validate_opengl_normal(nor, min_len=0.80)

        # Damaged result: flip green channel (DirectX -Y convention)
        flipped_y = res["nor"].copy()
        flipped_y[..., 1] = 255 - flipped_y[..., 1]
        with self.assertRaises(AssertionError):
            validate_opengl_normal(flipped_y, height_f32=res["height"])

    def test_05_dark_stain_on_weave_is_not_a_hole(self) -> None:
        """Painting a dark stain onto sailcloth does NOT turn into a crater in the normal map; naive brightness height fails."""
        spec = next(m for m in self.catalog["materials"] if m["name"] == "sail_weave")
        clean = np.asarray(Image.open(SCANS_DIR / "sail_weave_diff.webp").convert("RGB"))
        h, w, _ = clean.shape

        # Create a smooth dark stain (radius 130px, 55% darkening) in the center of the cloth
        yy, xx = np.ogrid[:h, :w]
        dist = np.hypot(yy - h * 0.5, xx - w * 0.5)
        stain = np.clip(1.0 - (dist - 90.0) / 35.0, 0.0, 1.0).astype(np.float32)
        stained_rgb = np.clip(clean.astype(np.float32) * (1.0 - 0.45 * stain[..., None]), 0, 255).astype(np.uint8)

        # Run structure-driven weave height/normal on clean vs stained (skip re-tiling so pixels stay aligned 1:1)
        from surface_kit.height import synthesize_maps

        clean_nor, _, _ = synthesize_maps(u8_to_linear(clean), spec)
        stained_nor, _, _ = synthesize_maps(u8_to_linear(stained_rgb), spec)
        validate_stain_immunity(clean_nor, stained_nor, stain)

        # Damaged result: naive raw-luminance height turns the dark stain into a deep pit!
        naive_clean = height_to_normal(linear_luminance(u8_to_linear(clean)), strength=2.4)
        naive_stained = height_to_normal(linear_luminance(u8_to_linear(stained_rgb)), strength=2.4)
        with self.assertRaises(AssertionError):
            validate_stain_immunity(naive_clean, naive_stained, stain)

    def test_06_plank_boards_detected_and_valid(self) -> None:
        """Plank surfaces report accurate 0..1 `boards` positions; reversed/overlapping boards fail."""
        expected = {"deck": 5, "hull_black": 4, "hull_ochre": 4}
        for name, count in expected.items():
            surf = json.loads((SURFACES_DIR / f"{name}.surface.json").read_text(encoding="utf-8"))
            validate_plank_boards(surf, expected_count=count)

        # Damaged result: reversed board bounds [0.39, 0.21]
        bad = json.loads((SURFACES_DIR / "deck.surface.json").read_text(encoding="utf-8"))
        bad["boards"][1] = [0.39, 0.21]
        with self.assertRaises(AssertionError):
            validate_plank_boards(bad, expected_count=5)

    def test_07_overlay_masks_do_not_repeat_on_masked_axes(self) -> None:
        """Sail seams, reef bands, and patches mask cleanly to 0 on non-repeating borders; bleeding border fails."""
        for spec in self.catalog["overlays"]:
            name = spec["name"]
            mask = np.asarray(Image.open(OVERLAYS_DIR / f"{name}_mask.webp").convert("L"))
            nor = np.asarray(Image.open(OVERLAYS_DIR / f"{name}_nor.webp").convert("RGB"))
            validate_overlay_mask(mask, nor, mode=spec["overlay_mode"])

        # Damaged result: patch mask bleeds white onto the outer border (would tile visibly!)
        bad_mask = np.asarray(Image.open(OVERLAYS_DIR / "sail_patch_mask.webp").convert("L")).copy()
        bad_nor = np.asarray(Image.open(OVERLAYS_DIR / "sail_patch_nor.webp").convert("RGB"))
        bad_mask[:, :8] = 255
        with self.assertRaises(AssertionError):
            validate_overlay_mask(bad_mask, bad_nor, mode="decal")

    def test_08_cooker_schema_accepts_every_surface(self) -> None:
        """`tools/cooker/src/surfaces.mjs` readSurface accepts all 19 surfaces; unknown key fails."""
        for spec in self.catalog["materials"]:
            validate_cooker_schema(SURFACES_DIR, spec["name"])

        # Damaged result 1: inject unknown key `colour` into a copy of deck.surface.json
        with tempfile.TemporaryDirectory() as td:
            bad_dir = Path(td)
            data = json.loads((SURFACES_DIR / "deck.surface.json").read_text(encoding="utf-8"))
            data["colour"] = {"tint": [1, 1, 1]}
            (bad_dir / "deck.surface.json").write_text(json.dumps(data), encoding="utf-8")
            with self.assertRaises(AssertionError):
                validate_cooker_schema(bad_dir, "deck")

            # Damaged result 2: malformed JSON syntax
            (bad_dir / "broken.surface.json").write_text("{not valid json", encoding="utf-8")
            with self.assertRaises(AssertionError):
                validate_cooker_schema(bad_dir, "broken")

    def test_09_arm_wet_vs_dry_shingle_roughness(self) -> None:
        """Wet coastal shingle is measurably glossier than dry shingle; swapping roughness fails."""
        wet_arm = np.asarray(Image.open(SCANS_DIR / "shingle_wet_arm.webp").convert("RGB"))
        dry_arm = np.asarray(Image.open(SCANS_DIR / "shingle_dry_arm.webp").convert("RGB"))
        validate_wet_vs_dry_roughness(wet_arm, dry_arm)

        # Damaged result: wet shingle mistakenly given dry roughness
        with self.assertRaises(AssertionError):
            validate_wet_vs_dry_roughness(dry_arm, dry_arm)

    def test_10_committed_size_under_10mb(self) -> None:
        """Total size of tools/surface-kit stays strictly <= 10 MB; 11 MB payload fails."""
        total = sum(p.stat().st_size for p in TOOL_ROOT.rglob("*") if p.is_file() and "__pycache__" not in p.parts)
        validate_size_budget(total, limit_mb=10.0)

        # Damaged result: 11 MB payload exceeds 10 MB budget
        with self.assertRaises(AssertionError):
            validate_size_budget(11 * 1024 * 1024, limit_mb=10.0)

    def test_11_tiling_no_half_period_clone_spike(self) -> None:
        """Organic surfaces have no artificial half-period clone / checkerboard spike; 2x-cloned tile fails."""
        organic_kinds = {"leather", "pebbles", "rock_lichen", "rock_tide", "foliage", "foam"}
        for spec in self.catalog["materials"]:
            if spec["kind"] in organic_kinds:
                arr = np.asarray(Image.open(SCANS_DIR / f"{spec['name']}_diff.webp").convert("RGB"))
                validate_no_periodicity_spike(arr, max_half_corr=0.14)

        # Damaged result: clone top-left quadrant across all 4 quadrants (classic half-period repeat artifact!)
        good = np.asarray(Image.open(SCANS_DIR / "rock_lichen_diff.webp").convert("RGB"))
        h, w, _ = good.shape
        quad = good[: h // 2, : w // 2, :]
        cloned = np.tile(quad, (2, 2, 1))
        with self.assertRaises(AssertionError):
            validate_no_periodicity_spike(cloned, max_half_corr=0.14)

    def test_12_bit_depth_and_rgb_format_matches_reference(self) -> None:
        """Every generated scan is 8-bit RGB uint8 matching textureSize (multiple of 4); 16-bit or grayscale fails."""
        for spec in self.catalog["materials"]:
            name = spec["name"]
            sz = int(spec["textureSize"])
            for suffix in ("diff", "nor", "arm"):
                im = Image.open(SCANS_DIR / f"{name}_{suffix}.webp")
                self.assertEqual(im.format, "WEBP")
                self.assertEqual(im.mode, "RGB")
                arr = np.asarray(im)
                validate_scan_bit_depth_and_format(arr, expected_size=sz)

        # Damaged result 1: 16-bit uint16 array (wrong bit depth!)
        good = np.asarray(Image.open(SCANS_DIR / "sail_weave_nor.webp"))
        bad_16bit = good.astype(np.uint16) * 257
        with self.assertRaises(AssertionError):
            validate_scan_bit_depth_and_format(bad_16bit, expected_size=good.shape[0])

        # Damaged result 2: single-channel grayscale instead of RGB
        bad_gray = good[..., 0]
        with self.assertRaises(AssertionError):
            validate_scan_bit_depth_and_format(bad_gray, expected_size=good.shape[0])


if __name__ == "__main__":
    unittest.main(verbosity=2)
