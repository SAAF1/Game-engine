#!/usr/bin/env python3
"""Assemble the Round 26 4x9 proof comparison sheet JPEG (< 1 MB) from PPM frames."""

import argparse
import glob
import json
import os
import sys
from PIL import Image, ImageDraw, ImageFont

SOLVERS = [
    ("truth", "Truth (Reference)", "Fixed 128×96×96 (1.18M)", "60 Hz · MacCormack + Exp", (140, 210, 255)),
    ("rival_b", "Rival B", "Moving/Growing Box 80³", "512k cells · 30 Hz · 1st-SL", (255, 200, 130)),
    ("rival_c", "Rival C", "300 Whirls (No Box)", "300 vortons · 30 Hz · Mirror", (255, 155, 155)),
    ("solver_e", "Our Best: E", "Covector + Expansion", "64×48×64 (196k) · 30 Hz", (130, 240, 165)),
]

CASES = [
    (1, "Case 1: Gun Jet Beside Wall", ["t = 0.25 s", "t = 1.00 s", "t = 2.50 s"]),
    (2, "Case 2: Rising Fuel Fireball", ["t = 0.40 s", "t = 1.40 s", "t = 2.80 s"]),
    (3, "Case 3: Floor-Rolling Dust", ["t = 0.40 s", "t = 1.40 s", "t = 2.80 s"]),
]


def load_font(size: int, bold: bool = False):
    candidates = (
        [
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
        if bold
        else [
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
    )
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--frames", default="/tmp/r26_frames")
    parser.add_argument("--metrics", default="docs/research/round26/trial/metrics.json")
    parser.add_argument("--out", default="docs/research/round26/proof-sheet.jpg")
    parser.add_argument("--clean-frames", action="store_true")
    args = parser.parse_args()

    # Load metrics if present
    metrics_map = {}
    if os.path.exists(args.metrics):
        with open(args.metrics) as f:
            data = json.load(f)
        for r in data.get("runs", []):
            metrics_map[(r["solver"], r["case_id"])] = r

    # Inspect tile dimensions from first frame
    first_frame = os.path.join(args.frames, "truth_c1_m0.ppm")
    if not os.path.exists(first_frame):
        print(f"ERROR: Missing frame {first_frame}", file=sys.stderr)
        sys.exit(1)
    with Image.open(first_frame) as im0:
        tw, th = im0.size

    # Layout geometry
    pad_outer = 16
    label_w = 246
    top_title_h = 46
    case_hdr_h = 34
    time_hdr_h = 24
    col_gap = 4
    case_gap = 18
    row_gap = 8
    footer_h = 36

    # Compute x positions for the 9 columns
    col_xs = []
    case_spans = []
    cx = pad_outer + label_w + 10
    for ci in range(3):
        c_start = cx
        for mi in range(3):
            col_xs.append(cx)
            cx += tw + (col_gap if mi < 2 else 0)
        case_spans.append((c_start, cx))
        if ci < 2:
            cx += case_gap
    total_w = cx + pad_outer

    y_grid_top = pad_outer + top_title_h + case_hdr_h + time_hdr_h + 6
    row_ys = [y_grid_top + ri * (th + row_gap) for ri in range(4)]
    total_h = row_ys[-1] + th + footer_h + pad_outer

    sheet = Image.new("RGB", (total_w, total_h), (20, 23, 29))
    draw = ImageDraw.Draw(sheet)

    f_title = load_font(22, bold=True)
    f_sub = load_font(14, bold=False)
    f_case = load_font(17, bold=True)
    f_time = load_font(13, bold=True)
    f_row_title = load_font(17, bold=True)
    f_row_sub = load_font(13, bold=False)
    f_row_stat = load_font(12, bold=False)
    f_footer = load_font(13, bold=False)

    # Top banner
    draw.text(
        (pad_outer, pad_outer),
        "Round 26 Air-Solver Proof — 4 Solvers × 3 Torture Cases × 3 Moments",
        fill=(242, 245, 250),
        font=f_title,
    )
    draw.text(
        (pad_outer, pad_outer + 26),
        "Identical Lagrangian smoke pieces, combustion/cooling, daylight sun + cast shadows, mini-FLD internal fire glow, and camera.",
        fill=(165, 175, 190),
        font=f_sub,
    )

    # Case group headers & time column headers
    y_case = pad_outer + top_title_h + 4
    y_time = y_case + case_hdr_h
    for ci, (cid, cname, tlabels) in enumerate(CASES):
        x0, x1 = case_spans[ci]
        draw.rounded_rectangle([x0, y_case, x1, y_case + case_hdr_h - 4], radius=5, fill=(34, 40, 50))
        bbox = draw.textbbox((0, 0), cname, font=f_case)
        cw = bbox[2] - bbox[0]
        draw.text(((x0 + x1 - cw) // 2, y_case + 5), cname, fill=(235, 240, 248), font=f_case)

        for mi, tlbl in enumerate(tlabels):
            tx = col_xs[ci * 3 + mi]
            tb = draw.textbbox((0, 0), tlbl, font=f_time)
            tw_txt = tb[2] - tb[0]
            draw.text((tx + (tw - tw_txt) // 2, y_time + 3), tlbl, fill=(185, 198, 215), font=f_time)

        # Subtle vertical divider between case groups
        if ci < 2:
            div_x = x1 + case_gap // 2
            draw.line([(div_x, y_case), (div_x, row_ys[-1] + th)], fill=(45, 52, 65), width=2)

    # Rows: labels + 9 tiles
    for ri, (skey, stitle, sline1, sline2, accent) in enumerate(SOLVERS):
        ry = row_ys[ri]
        # Label card
        lx0, lx1 = pad_outer, pad_outer + label_w
        card_bg = (30, 35, 44) if skey != "solver_e" else (24, 40, 34)
        draw.rounded_rectangle([lx0, ry, lx1, ry + th], radius=6, fill=card_bg)
        # Left accent bar
        draw.rectangle([lx0, ry + 6, lx0 + 5, ry + th - 6], fill=accent)

        draw.text((lx0 + 14, ry + 14), stitle, fill=accent, font=f_row_title)
        draw.text((lx0 + 14, ry + 40), sline1, fill=(225, 230, 238), font=f_row_sub)
        draw.text((lx0 + 14, ry + 59), sline2, fill=(175, 185, 200), font=f_row_sub)

        # Print average step time & per-case quick stats from metrics.json
        runs = [metrics_map.get((skey, cid)) for cid in (1, 2, 3)]
        if all(r is not None for r in runs):
            avg_ms = sum(r["sim_ms_per_step"] for r in runs) / 3.0
            tot_pen = sum(r["penetration_count"] for r in runs)
            avg_enst_ratio = sum(r["vs_truth_final"]["enstrophy_ratio"] for r in runs) / 3.0
            avg_cerr = sum(r["vs_truth_final"]["centroid_err_m"] for r in runs) / 3.0

            draw.line([(lx0 + 14, ry + 86), (lx1 - 12, ry + 86)], fill=(55, 63, 78), width=1)
            draw.text((lx0 + 14, ry + 94), f"Sim step: {avg_ms:.1f} ms/step", fill=(215, 222, 232), font=f_row_stat)
            draw.text((lx0 + 14, ry + 112), f"Wall hits: {tot_pen:,}", fill=(195, 204, 218), font=f_row_stat)
            if skey == "truth":
                draw.text((lx0 + 14, ry + 130), "Baseline reference (1.00×)", fill=(150, 190, 220), font=f_row_stat)
            else:
                draw.text(
                    (lx0 + 14, ry + 130),
                    f"Enstrophy vs Truth: {avg_enst_ratio:.2f}×",
                    fill=(195, 204, 218),
                    font=f_row_stat,
                )
                draw.text(
                    (lx0 + 14, ry + 148),
                    f"Mean centroid err: {avg_cerr:.2f} m",
                    fill=(195, 204, 218),
                    font=f_row_stat,
                )
            if skey == "rival_b":
                rz = "/".join(str(r["box_resizes"]) for r in runs)
                draw.text((lx0 + 14, ry + 166), f"Box resizes (C1/2/3): {rz}", fill=(235, 195, 130), font=f_row_stat)

        # Paste 9 rendered frames
        for ci, (cid, _, _) in enumerate(CASES):
            for mi in range(3):
                fpath = os.path.join(args.frames, f"{skey}_c{cid}_m{mi}.ppm")
                if not os.path.exists(fpath):
                    print(f"ERROR: Missing frame {fpath}", file=sys.stderr)
                    sys.exit(1)
                with Image.open(fpath) as tile:
                    sheet.paste(tile, (col_xs[ci * 3 + mi], ry))

    # Footer
    y_foot = row_ys[-1] + th + 12
    draw.text(
        (pad_outer, y_foot),
        "Shared renderer: 144×112×112 volume, dual-octave sun transmittance + Beer-powder + HG(g=0.45) + 48×40×40 mini-FLD fire diffusion + ACES tonemap.  See docs/research/round26/trial/metrics.json.",
        fill=(145, 155, 170),
        font=f_footer,
    )

    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    # Save JPEG strictly under 1 MB (target 500-880 KB)
    chosen_q = 88
    for q in (88, 84, 80, 76, 72):
        sheet.save(args.out, format="JPEG", quality=q, optimize=True, subsampling="4:2:0")
        sz = os.path.getsize(args.out)
        chosen_q = q
        if sz < 950_000:
            break
    sz_kb = os.path.getsize(args.out) / 1024.0
    print(f"Saved {args.out}: {sheet.size[0]}x{sheet.size[1]} px, quality={chosen_q}, {sz_kb:.1f} KB")

    # Ensure zero PPM files linger inside the repo
    for stray in glob.glob("docs/research/round26/**/*.ppm", recursive=True):
        os.remove(stray)
    if args.clean_frames:
        for ppm in glob.glob(os.path.join(args.frames, "*.ppm")):
            os.remove(ppm)
        print(f"Cleaned intermediate PPMs in {args.frames}")


if __name__ == "__main__":
    main()
