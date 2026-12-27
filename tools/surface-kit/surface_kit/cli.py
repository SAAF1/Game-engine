"""Single deterministic CPU command turning flat photos into Abraham surfaces."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
import cv2
import numpy as np
from PIL import Image

from .boards import detect_horizontal_seams
from .color import delight_linear, linear_luminance, linear_to_u8, post_tile_harmonize, u8_to_linear
from .height import synthesize_maps
from .metrics import border_seam_metrics, low_freq_drift_metrics, normal_map_metrics, overlay_mask_metrics
from .overlays import extract_foam_mask, process_overlay
from .proof import render_overlays_sheet, render_repeat_sheet
from .tiling import detect_periodic_freqs, make_seamless


import io


def _save_webp(arr: np.ndarray, path: Path, quality: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    mode = "L" if arr.ndim == 2 else "RGB"
    Image.fromarray(arr, mode=mode).save(path, format="WEBP", quality=int(quality), method=4)


def _encode_webp_bytes(arr: np.ndarray, quality: int) -> bytes:
    mode = "L" if arr.ndim == 2 else "RGB"
    buf = io.BytesIO()
    Image.fromarray(arr, mode=mode).save(buf, format="WEBP", quality=int(quality), method=4)
    return buf.getvalue()


def _renormalize_normal_u8(arr_f: np.ndarray) -> np.ndarray:
    n = (arr_f / 255.0) * 2.0 - 1.0
    n[..., 2] = np.maximum(n[..., 2], 0.05)
    inv = 1.0 / np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-6)
    n = n * inv
    return np.clip(np.rint((n * 0.5 + 0.5) * 255.0), 0.0, 255.0).astype(np.uint8)


def _blend_border_axis(arr: np.ndarray, axis: int, width: int, is_normal: bool) -> np.ndarray:
    """Smoothly harmonize opposite border strips over `width` px so independent WebP 16x16 blocks match seamlessly."""
    out = arr.astype(np.float32).copy()
    if axis == 1:
        left = out[:, :width, :].copy()
        right = out[:, -width:, :].copy()
        mid = 0.5 * (left[:, 0:1, :] + right[:, -1:, :])
        t = (0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, width, dtype=np.float32))))[None, :, None]
        out[:, :width, :] = left * (1.0 - t) + mid * t
        out[:, -width:, :] = right * (1.0 - t[:, ::-1, :]) + mid * t[:, ::-1, :]
    else:
        top = out[:width, :, :].copy()
        bot = out[-width:, :, :].copy()
        mid = 0.5 * (top[0:1, :, :] + bot[-1:, :, :])
        t = (0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, width, dtype=np.float32))))[:, None, None]
        out[:width, :, :] = top * (1.0 - t) + mid * t
        out[-width:, :, :] = bot * (1.0 - t[::-1, :, :]) + mid * t[::-1, :, :]
    if is_normal:
        return _renormalize_normal_u8(out)
    return np.clip(np.rint(out), 0.0, 255.0).astype(np.uint8)


def _polish_for_webp(img_u8: np.ndarray, quality: int, is_normal: bool = False, max_ratio: float = 0.96) -> tuple[np.ndarray, bytes]:
    """Ensure even AFTER lossy WebP encoding, border seam step <= interior neighbor step."""
    cur = img_u8
    attempts = [(0, quality), (4, quality), (8, quality), (12, quality), (16, min(92, quality + 10)), (20, min(96, quality + 18))]
    for idx, (width, q_now) in enumerate(attempts):
        if width > 0:
            raw_prev = _encode_webp_bytes(cur, q_now)
            dec_prev = np.asarray(Image.open(io.BytesIO(raw_prev)).convert("RGB"))
            m_prev = border_seam_metrics(dec_prev)
            if m_prev["ratio_x"] <= max_ratio and m_prev["ratio_y"] <= max_ratio:
                return dec_prev, raw_prev
            if m_prev["ratio_x"] > max_ratio:
                cur = _blend_border_axis(cur, axis=1, width=width, is_normal=is_normal)
            if m_prev["ratio_y"] > max_ratio:
                cur = _blend_border_axis(cur, axis=0, width=width, is_normal=is_normal)
        raw = _encode_webp_bytes(cur, q_now)
        dec = np.asarray(Image.open(io.BytesIO(raw)).convert("RGB"))
        m = border_seam_metrics(dec)
        if m["ratio_x"] <= max_ratio and m["ratio_y"] <= max_ratio:
            return dec, raw
    return dec, raw


def _load_rgb(path: Path, target_size: int | None = None) -> np.ndarray:
    im = Image.open(path).convert("RGB")
    if target_size is not None and im.size != (target_size, target_size):
        im = im.resize((target_size, target_size), Image.Resampling.LANCZOS)
    return np.asarray(im, dtype=np.uint8)


def build_surface(rgb_u8: np.ndarray, spec: dict) -> dict:
    """Run deterministic photo -> (diff_u8, nor_u8, arm_u8, surface_json, metrics) pipeline."""
    kind = spec["kind"]
    target_size = int(spec.get("textureSize", rgb_u8.shape[0]))
    rgb_lin = u8_to_linear(rgb_u8)

    # 1. Pre-tiling board detection (for plank delighting) and periodic frequency detection
    boards_pre = None
    if kind == "planks":
        _, boards_pre, _ = detect_horizontal_seams(rgb_lin, expected_boards=spec.get("expected_boards"))

    # 2. Delight: remove slow lighting gradients
    if kind == "planks":
        delight_mode = "planks"
    elif kind == "foam":
        delight_mode = "mask_bright"
    elif kind == "weed_line":
        delight_mode = "band_x"
    else:
        delight_mode = "isotropic"

    delighted = delight_linear(
        rgb_lin,
        mode=delight_mode,
        sigma=float(spec.get("delight_sigma", 110.0)) * (rgb_u8.shape[0] / 1024.0),
        boards=boards_pre,
    )

    # 3. Seamless tiling (zero-duplication phase-locked overlap quilting + wrap-exact resize to target_size)
    fx, fy = detect_periodic_freqs(linear_luminance(delighted), kind)
    tiled = make_seamless(delighted, kind=kind, fx=fx, fy=fy, target_size=target_size)

    # 4. Periodic FFT low-frequency stabilization so 4x4 repeat shows zero macro pattern from afar
    tiled = post_tile_harmonize(tiled, kind=kind)

    # 5. Re-detect exact final boards & seam mask on the tiled plank surface
    boards = None
    seam_mask = None
    if kind == "planks":
        _, boards, seam_mask = detect_horizontal_seams(tiled, expected_boards=spec.get("expected_boards"))

    # 6. Structure-driven normal (OpenGL +Y), cavity AO, and physical roughness
    nor_u8, arm_u8, height_f32 = synthesize_maps(tiled, spec, boards=boards, seam_mask=seam_mask)
    diff_u8 = linear_to_u8(tiled)

    # Pre-encode mild border polish (full post-WebP parity enforced in build_all)
    for axis in (0, 1):
        if border_seam_metrics(diff_u8)["ratio_x" if axis == 1 else "ratio_y"] > 0.96:
            diff_u8 = _blend_border_axis(diff_u8, axis=axis, width=4, is_normal=False)
        if border_seam_metrics(nor_u8)["ratio_x" if axis == 1 else "ratio_y"] > 0.96:
            nor_u8 = _blend_border_axis(nor_u8, axis=axis, width=4, is_normal=True)
        if border_seam_metrics(arm_u8)["ratio_x" if axis == 1 else "ratio_y"] > 0.96:
            arm_u8 = _blend_border_axis(arm_u8, axis=axis, width=4, is_normal=False)

    # 7. Assemble exact assets/surfaces/*.surface.json schema (strictly accepted by cook-surfaces.mjs!)
    surface_json: dict = {
        "about": spec["about"],
        "scan": spec["name"],
        "size": float(spec["size"]),
    }
    if "grain" in spec:
        surface_json["grain"] = spec["grain"]
    if boards is not None:
        surface_json["boards"] = boards
    surface_json["textureSize"] = int(spec.get("textureSize", rgb_u8.shape[0]))
    surface_json["color"] = {"tint": [1.0, 1.0, 1.0], "saturation": 1.0}
    surface_json["roughness"] = [0.0, 1.0]
    surface_json["metal"] = float(spec.get("metal", 0))
    surface_json["look"] = spec["look"]

    metrics = {
        "diff_seam": border_seam_metrics(diff_u8),
        "nor_seam": border_seam_metrics(nor_u8),
        "arm_seam": border_seam_metrics(arm_u8),
        "drift": low_freq_drift_metrics(diff_u8, preserve_y=kind in ("planks", "weed_line")),
        "normal": normal_map_metrics(nor_u8, height_f32=height_f32),
    }
    if boards is not None:
        metrics["boards"] = boards

    result = {
        "name": spec["name"],
        "group": spec["group"],
        "size": float(spec["size"]),
        "diff": diff_u8,
        "nor": nor_u8,
        "arm": arm_u8,
        "height": height_f32,
        "surface_json": surface_json,
        "metrics": metrics,
    }
    if kind == "foam":
        result["extra_mask"] = extract_foam_mask(tiled)
    return result


def build_all(
    catalog_path: Path,
    photos_dir: Path,
    out_dir: Path,
    proofs_dir: Path | None = None,
    groups: set[str] | None = None,
    only: set[str] | None = None,
) -> dict:
    """Process all materials and masked overlays defined in `catalog.json` deterministically."""
    # Single-threaded OpenCV for guaranteed CPU determinism
    cv2.setNumThreads(1)

    catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
    q = catalog["webp_quality"]
    default_size = int(catalog.get("default_texture_size", 1024))

    scans_dir = out_dir / "scans"
    overlays_dir = out_dir / "overlays"
    scans_dir.mkdir(parents=True, exist_ok=True)
    overlays_dir.mkdir(parents=True, exist_ok=True)

    report: dict = {"surfaces": {}, "overlays": {}}
    built_by_group: dict[str, list[dict]] = {"G15": [], "G10": [], "G16": []}
    sail_weave_diff: np.ndarray | None = None

    for spec in catalog["materials"]:
        name = spec["name"]
        if groups and spec["group"] not in groups:
            continue
        if only and name not in only:
            continue

        src_path = photos_dir / spec["input"]
        if not src_path.exists():
            raise FileNotFoundError(f"Missing input photo for {name}: {src_path}")

        rgb_u8 = _load_rgb(src_path, target_size=None)
        res = build_surface(rgb_u8, spec)

        # Save scans with post-WebP border seam parity verified, plus .surface.json
        diff_p = scans_dir / f"{name}_diff.webp"
        nor_p = scans_dir / f"{name}_nor.webp"
        arm_p = scans_dir / f"{name}_arm.webp"
        json_p = out_dir / f"{name}.surface.json"

        enc_diff, raw_diff = _polish_for_webp(res["diff"], q["diff"], is_normal=False, max_ratio=0.96)
        enc_nor, raw_nor = _polish_for_webp(res["nor"], q["nor"], is_normal=True, max_ratio=0.96)
        enc_arm, raw_arm = _polish_for_webp(res["arm"], q["arm"], is_normal=False, max_ratio=0.96)

        diff_p.write_bytes(raw_diff)
        nor_p.write_bytes(raw_nor)
        arm_p.write_bytes(raw_arm)
        json_p.write_text(json.dumps(res["surface_json"], indent=2) + "\n", encoding="utf-8")

        if "extra_mask" in res:
            _save_webp(res["extra_mask"], overlays_dir / f"{name}_mask.webp", q["mask"])

        res["diff"] = enc_diff
        res["metrics"]["diff_seam"] = border_seam_metrics(enc_diff)
        res["metrics"]["nor_seam"] = border_seam_metrics(enc_nor)
        res["metrics"]["arm_seam"] = border_seam_metrics(enc_arm)
        res["metrics"]["normal"] = normal_map_metrics(enc_nor, height_f32=res["height"])
        res["metrics"]["bytes"] = {
            "diff": len(raw_diff),
            "nor": len(raw_nor),
            "arm": len(raw_arm),
        }
        res["metrics"]["sha256"] = {
            "diff": hashlib.sha256(raw_diff).hexdigest()[:16],
            "nor": hashlib.sha256(raw_nor).hexdigest()[:16],
            "arm": hashlib.sha256(raw_arm).hexdigest()[:16],
            "json": hashlib.sha256(json_p.read_bytes()).hexdigest()[:16],
        }
        report["surfaces"][name] = res["metrics"]
        built_by_group.setdefault(spec["group"], []).append(res)
        if name == "sail_weave":
            sail_weave_diff = enc_diff

    built_overlays: list[dict] = []
    for spec in catalog.get("overlays", []):
        name = spec["name"]
        if groups and spec["group"] not in groups:
            continue
        if only and name not in only:
            continue

        src_path = photos_dir / spec["input"]
        if not src_path.exists():
            raise FileNotFoundError(f"Missing input photo for overlay {name}: {src_path}")

        target_size = int(spec.get("textureSize", default_size))
        rgb_u8 = _load_rgb(src_path, target_size)
        ov = process_overlay(u8_to_linear(rgb_u8), spec)

        diff_p = overlays_dir / f"{name}_diff.webp"
        nor_p = overlays_dir / f"{name}_nor.webp"
        arm_p = overlays_dir / f"{name}_arm.webp"
        mask_p = overlays_dir / f"{name}_mask.webp"
        meta_p = overlays_dir / f"{name}.overlay.json"

        _save_webp(ov["diff"], diff_p, q["diff"])
        _save_webp(ov["nor"], nor_p, q["nor"])
        _save_webp(ov["arm"], arm_p, q["arm"])
        _save_webp(ov["mask"], mask_p, q["mask"])
        meta_p.write_text(json.dumps(ov["meta"], indent=2) + "\n", encoding="utf-8")

        enc_diff = np.asarray(Image.open(diff_p).convert("RGB"))
        enc_mask = np.asarray(Image.open(mask_p).convert("L"))
        enc_nor = np.asarray(Image.open(nor_p).convert("RGB"))
        ov_metrics = overlay_mask_metrics(enc_mask, spec["overlay_mode"], diff_u8=enc_diff)
        ov_metrics["normal"] = normal_map_metrics(enc_nor)
        ov_metrics["bytes"] = {
            "diff": diff_p.stat().st_size,
            "nor": nor_p.stat().st_size,
            "arm": arm_p.stat().st_size,
            "mask": mask_p.stat().st_size,
        }
        ov_metrics["sha256"] = {
            "diff": hashlib.sha256(diff_p.read_bytes()).hexdigest()[:16],
            "nor": hashlib.sha256(nor_p.read_bytes()).hexdigest()[:16],
            "arm": hashlib.sha256(arm_p.read_bytes()).hexdigest()[:16],
            "mask": hashlib.sha256(mask_p.read_bytes()).hexdigest()[:16],
        }
        report["overlays"][name] = ov_metrics
        built_overlays.append({"name": name, "metrics": ov_metrics, **ov})

    if proofs_dir is not None:
        proofs_dir.mkdir(parents=True, exist_ok=True)
        group_titles = {
            "G15": "G15 Ship Materials — 4x4 Repeat Proof (delighted, seamless)",
            "G10": "G10 Clothes (10x10 cm) — 4x4 Repeat Proof (delighted, seamless)",
            "G16": "G16 Coastal Shore & Hills — 4x4 Repeat Proof (delighted, seamless)",
        }
        for grp, items in built_by_group.items():
            if items:
                cols = 3 if len(items) <= 6 else 4
                render_repeat_sheet(items, proofs_dir / f"repeat_4x4_{grp.lower()}.webp", group_titles.get(grp, grp), cols=cols)
        if built_overlays and sail_weave_diff is not None:
            render_overlays_sheet(built_overlays, sail_weave_diff, proofs_dir / "overlays_sheet.webp")

    return report


def main(argv: list[str] | None = None) -> int:
    tool_root = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Turn flat photos into Abraham PBR surfaces deterministically on CPU.")
    parser.add_argument("--catalog", type=Path, default=tool_root / "catalog.json")
    parser.add_argument("--photos", type=Path, required=True, help="Root folder containing G15/, G10/, G16/ photos")
    parser.add_argument("--out", type=Path, default=tool_root / "surfaces", help="Output surface library folder")
    parser.add_argument("--proofs", type=Path, default=tool_root / "proofs", help="Output 4x4 proof sheets folder")
    parser.add_argument("--no-proofs", action="store_true", help="Skip generating 4x4 proof sheets")
    parser.add_argument("--groups", nargs="*", help="Optional subset of groups (e.g. G15 G10 G16)")
    parser.add_argument("--only", nargs="*", help="Optional subset of surface/overlay names")
    parser.add_argument("--metrics-json", type=Path, default=None, help="Optional path to write full metrics JSON")
    args = parser.parse_args(argv)

    report = build_all(
        catalog_path=args.catalog,
        photos_dir=args.photos,
        out_dir=args.out,
        proofs_dir=None if args.no_proofs else args.proofs,
        groups=set(args.groups) if args.groups else None,
        only=set(args.only) if args.only else None,
    )

    if args.metrics_json is not None:
        args.metrics_json.parent.mkdir(parents=True, exist_ok=True)
        args.metrics_json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")

    # Concise summary table
    total_bytes = 0
    print(f"{'SURFACE':18s} {'DIFF X/Y':14s} {'NOR X/Y':14s} {'ARM X/Y':14s} {'DRIFT':8s} {'|N|':6s} {'KB':6s}")
    for name, m in report["surfaces"].items():
        kb = sum(m["bytes"].values()) / 1024.0
        total_bytes += sum(m["bytes"].values())
        ds, ns, ars = m["diff_seam"], m["nor_seam"], m["arm_seam"]
        print(
            f"{name:18s} {ds['ratio_x']:.2f}/{ds['ratio_y']:.2f}      "
            f"{ns['ratio_x']:.2f}/{ns['ratio_y']:.2f}      "
            f"{ars['ratio_x']:.2f}/{ars['ratio_y']:.2f}      "
            f"{m['drift']['macro_block_std']:.4f}   {m['normal']['len_mean']:.3f}  {kb:5.0f}"
        )
    if report["overlays"]:
        print("\nOVERLAYS:")
        for name, m in report["overlays"].items():
            kb = sum(m["bytes"].values()) / 1024.0
            total_bytes += sum(m["bytes"].values())
            print(
                f"{name:18s} cov={m['coverage']:.2f}  border_max={m['non_repeat_border_max']:.3f}  "
                f"repeat_ratio={m['repeat_axis_ratio']:.2f}  {kb:5.0f} KB"
            )
    print(f"\nTotal surface+overlay WebP size: {total_bytes / (1024 * 1024):.2f} MB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
