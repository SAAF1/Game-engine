#!/usr/bin/env python3
"""Deterministic verification suite + paired damaged-input negative checks for lookdev cures."""
from __future__ import annotations

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

CURES_DIR = Path(__file__).resolve().parent
RENDERS_DIR = CURES_DIR / "renders"
METRICS_PATH = CURES_DIR / "metrics.json"
MAX_TOTAL_BYTES = 3 * 1024 * 1024  # 3 MB strict budget


def check_cure_a(m: dict) -> list[str]:
    errs: list[str] = []
    p = m.get("parameters", {})
    if not (0.35 <= p.get("wet_albedo_multiplier", 1.0) <= 0.50):
        errs.append(f"Cure A wet_albedo_multiplier out of [0.35, 0.50]: {p.get('wet_albedo_multiplier')}")
    if not (0.08 <= p.get("wet_roughness", 1.0) <= 0.20):
        errs.append(f"Cure A wet_roughness out of [0.08, 0.20]: {p.get('wet_roughness')}")
    if not (0.70 <= p.get("dry_roughness", 0.0) <= 0.88):
        errs.append(f"Cure A dry_roughness out of [0.70, 0.88]: {p.get('dry_roughness')}")
    if p.get("swash_width_m", 0.0) < 0.8:
        errs.append(f"Cure A swash_width_m too narrow (unfeathered hard cutoff): {p.get('swash_width_m')}")
    if m.get("after_swash_hf_detail", 0.0) <= m.get("before_swash_hf_detail", 1.0) * 1.15:
        errs.append(
            f"Cure A after foam lace HF detail ({m.get('after_swash_hf_detail')}) "
            f"must exceed before ({m.get('before_swash_hf_detail')}) by >15%"
        )
    if m.get("after_surf_foam_coverage", 0.0) <= m.get("before_surf_foam_coverage", 0.0) + 0.02:
        errs.append(
            f"Cure A after surf foam coverage ({m.get('after_surf_foam_coverage')}) "
            f"did not meaningfully increase over before ({m.get('before_surf_foam_coverage')})"
        )
    if m.get("after_wet_to_dry_ratio", 1.0) >= m.get("before_wet_to_dry_ratio", 0.0) - 0.08:
        errs.append(
            f"Cure A wet swash darkening ratio ({m.get('after_wet_to_dry_ratio')}) "
            f"not measurably darker than before ({m.get('before_wet_to_dry_ratio')})"
        )
    return errs


def check_cure_b(m: dict) -> list[str]:
    errs: list[str] = []
    p = m.get("parameters", {})
    wa = p.get("wet_oak_albedo_multiplier", 0.0)
    if not (0.50 <= wa <= 0.68):
        errs.append(f"Cure B wet_oak_albedo_multiplier out of physically calibrated oak range [0.50, 0.68]: {wa}")
    wr = p.get("wet_oak_roughness", 1.0)
    if not (0.15 <= wr <= 0.28):
        errs.append(f"Cure B wet_oak_roughness out of [0.15, 0.28]: {wr}")
    if p.get("foam_apron_width_m", 0.0) < 1.0:
        errs.append(f"Cure B foam_apron_width_m too narrow (hard waterline cutoff): {p.get('foam_apron_width_m')}")
    if m.get("after_fg_foam_apron_cov", 0.0) <= m.get("before_fg_foam_apron_cov", 0.0) + 0.015:
        errs.append(
            f"Cure B feathered foam apron coverage ({m.get('after_fg_foam_apron_cov')}) "
            f"did not expand into foreground water over before ({m.get('before_fg_foam_apron_cov')})"
        )
    if m.get("after_wet_hull_luma", 0.0) <= m.get("before_wet_hull_luma", 1.0) + 0.008:
        errs.append(
            f"Cure B wet oak hull luma ({m.get('after_wet_hull_luma')}) "
            f"must lift out of soot-black before ({m.get('before_wet_hull_luma')})"
        )
    if m.get("after_ocean_chop_detail", 0.0) <= m.get("before_ocean_chop_detail", 1.0) * 1.10:
        errs.append(
            f"Cure B ocean wind-chop HF detail ({m.get('after_ocean_chop_detail')}) "
            f"must exceed before ({m.get('before_ocean_chop_detail')}) by >10%"
        )
    return errs


def check_cure_c(m: dict) -> list[str]:
    errs: list[str] = []
    p = m.get("parameters", {})
    tz_r = p.get("tzone_roughness", 0.5)
    ch_r = p.get("cheek_roughness", 0.5)
    if (ch_r - tz_r) < 0.15:
        errs.append(f"Cure C skin roughness is too flat (cheek {ch_r} - T-zone {tz_r} < 0.15)")
    if not (1.32 <= p.get("meniscus_ior", 1.0) <= 1.35):
        errs.append(f"Cure C tear meniscus IOR out of aqueous range [1.32, 1.35]: {p.get('meniscus_ior')}")
    if p.get("meniscus_roughness", 1.0) > 0.06:
        errs.append(f"Cure C tear meniscus roughness too matte (>0.06): {p.get('meniscus_roughness')}")
    if m.get("after_lod2_brow_retention", 0.0) < 0.65:
        errs.append(f"Cure C LOD2 brow retention too low (<0.65): {m.get('after_lod2_brow_retention')}")
    if m.get("after_lod2_brow_retention", 0.0) <= m.get("before_lod2_brow_retention", 1.0):
        errs.append(
            f"Cure C after LOD2 brow retention ({m.get('after_lod2_brow_retention')}) "
            f"must exceed before ({m.get('before_lod2_brow_retention')})"
        )
    if m.get("after_skin_micro_detail", 0.0) <= m.get("before_skin_micro_detail", 1.0):
        errs.append(
            f"Cure C skin micro-pore detail ({m.get('after_skin_micro_detail')}) "
            f"must exceed flat before ({m.get('before_skin_micro_detail')})"
        )
    if m.get("after_meniscus_glint_p995", 0.0) <= m.get("before_meniscus_glint_p995", 1.0):
        errs.append(
            f"Cure C wet tear meniscus highlight ({m.get('after_meniscus_glint_p995')}) "
            f"must exceed dry before ({m.get('before_meniscus_glint_p995')})"
        )
    return errs


def check_image_health(path: Path) -> list[str]:
    errs: list[str] = []
    if not path.exists():
        return [f"Missing render: {path}"]
    im = Image.open(path).convert("RGB")
    arr = np.asarray(im, dtype=np.float32) / 255.0
    if im.width < 800 or im.height < 400:
        errs.append(f"Render too small ({im.width}x{im.height}): {path.name}")
    std = float(np.std(arr))
    if std < 0.05:
        errs.append(f"Render appears blank/flat (std={std:.4f}): {path.name}")
    return errs


def run_negative_checks(metrics: dict) -> list[str]:
    """Paired damaged-input negative checks: verify every validator catches broken lookdev."""
    failures: list[str] = []

    # 1. Damaged Cure A: unfeathered razor-sharp shore cutoff + zero foam variance + no wet darkening
    bad_a = json.loads(json.dumps(metrics["cure_a_shore"]))
    bad_a["parameters"]["swash_width_m"] = 0.05
    bad_a["parameters"]["wet_roughness"] = 0.78
    bad_a["after_swash_hf_detail"] = bad_a["before_swash_hf_detail"] * 0.95
    bad_a["after_surf_foam_coverage"] = 0.0
    bad_a["after_wet_to_dry_ratio"] = bad_a["before_wet_to_dry_ratio"]
    errs_a = check_cure_a(bad_a)
    if len(errs_a) < 4:
        failures.append(f"Negative check Cure A only flagged {len(errs_a)} faults (expected >=4): {errs_a}")

    # 2. Damaged Cure B: soot-black 0.15 wet hull + unfeathered 0m cutoff + zero-variance solid ribbon
    bad_b = json.loads(json.dumps(metrics["cure_b_bow"]))
    bad_b["parameters"]["wet_oak_albedo_multiplier"] = 0.15
    bad_b["parameters"]["foam_apron_width_m"] = 0.0
    bad_b["after_fg_foam_apron_cov"] = 0.0
    bad_b["after_wet_hull_luma"] = bad_b["before_wet_hull_luma"]
    bad_b["after_ocean_chop_detail"] = bad_b["before_ocean_chop_detail"]
    errs_b = check_cure_b(bad_b)
    if len(errs_b) < 4:
        failures.append(f"Negative check Cure B only flagged {len(errs_b)} faults (expected >=4): {errs_b}")

    # 3. Damaged Cure C: flat uniform 0.42 skin roughness + shattered LOD2 brows + dull matte tears
    bad_c = json.loads(json.dumps(metrics["cure_c_face"]))
    bad_c["parameters"]["tzone_roughness"] = 0.42
    bad_c["parameters"]["cheek_roughness"] = 0.42
    bad_c["parameters"]["meniscus_roughness"] = 0.48
    bad_c["after_lod2_brow_retention"] = 0.32
    bad_c["after_skin_micro_detail"] = bad_c["before_skin_micro_detail"] * 0.9
    bad_c["after_meniscus_glint_p995"] = bad_c["before_meniscus_glint_p995"] * 0.95
    errs_c = check_cure_c(bad_c)
    if len(errs_c) < 5:
        failures.append(f"Negative check Cure C only flagged {len(errs_c)} faults (expected >=5): {errs_c}")

    return failures


def check_size_budget() -> tuple[int, list[str]]:
    total = 0
    for p in CURES_DIR.rglob("*"):
        if p.is_file() and "__pycache__" not in p.parts:
            total += p.stat().st_size
    errs = []
    if total > MAX_TOTAL_BYTES:
        errs.append(f"Total tools/lookdev-cures size {total} bytes exceeds {MAX_TOTAL_BYTES} bytes (3 MB)")
    return total, errs


def main() -> int:
    if not METRICS_PATH.exists():
        print(f"FAIL: missing {METRICS_PATH}")
        return 1
    metrics = json.loads(METRICS_PATH.read_text())

    all_errors: list[str] = []
    for name in ("cure_a_shore.jpg", "cure_b_bow.jpg", "cure_c_face.jpg"):
        all_errors.extend(check_image_health(RENDERS_DIR / name))

    all_errors.extend(check_cure_a(metrics["cure_a_shore"]))
    all_errors.extend(check_cure_b(metrics["cure_b_bow"]))
    all_errors.extend(check_cure_c(metrics["cure_c_face"]))

    neg_errors = run_negative_checks(metrics)
    all_errors.extend(neg_errors)

    total_bytes, size_errors = check_size_budget()
    all_errors.extend(size_errors)

    if all_errors:
        print("FAIL:")
        for e in all_errors:
            print("  -", e)
        return 1

    print(
        f"PASS: all 3 cures verified (renders healthy, quantitative deltas pass, "
        f"all 3 paired damaged-input negative checks rejected damaged inputs, "
        f"size={total_bytes / 1024:.1f} KB <= 3072 KB)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
