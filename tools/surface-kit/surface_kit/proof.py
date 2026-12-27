"""4x4 repeat proof sheets and masked sail overlay verification sheets."""

from __future__ import annotations

from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont


def _load_font(size: int = 16) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(candidate).exists():
            return ImageFont.truetype(candidate, size=size)
    return ImageFont.load_default()


def make_4x4_tile(img_u8: np.ndarray, tile_px: int = 128) -> Image.Image:
    """Create a crisp 4x4 repeated preview (`4*tile_px` square) from a single tile."""
    small = Image.fromarray(img_u8).resize((tile_px, tile_px), Image.Resampling.LANCZOS)
    grid = Image.new("RGB", (tile_px * 4, tile_px * 4))
    for r in range(4):
        for c in range(4):
            grid.paste(small, (c * tile_px, r * tile_px))
    return grid


def render_repeat_sheet(
    items: list[dict],
    out_path: Path,
    title: str,
    cols: int = 3,
    tile_px: int = 112,
    quality: int = 82,
) -> None:
    """Build a labeled 4x4 repeat proof sheet for a group of surfaces."""
    cell_w = tile_px * 4
    header_h = 34
    pad = 16
    top_banner = 46
    rows = (len(items) + cols - 1) // cols
    sheet_w = pad + cols * (cell_w + pad)
    sheet_h = top_banner + pad + rows * (cell_w + header_h + pad)

    canvas = Image.new("RGB", (sheet_w, sheet_h), (24, 26, 30))
    draw = ImageDraw.Draw(canvas)
    font_title = _load_font(22)
    font_label = _load_font(14)

    draw.text((pad, 12), title, fill=(238, 240, 244), font=font_title)

    for idx, item in enumerate(items):
        r, c = divmod(idx, cols)
        x = pad + c * (cell_w + pad)
        y = top_banner + pad + r * (cell_w + header_h + pad)

        # Header strip
        draw.rectangle([x, y, x + cell_w, y + header_h], fill=(38, 42, 48))
        m = item["metrics"]["diff_seam"]
        label = f"{item['name']} ({item['size']}m)  edge/in X={m['ratio_x']:.2f} Y={m['ratio_y']:.2f}"
        draw.text((x + 8, y + 8), label, fill=(230, 236, 242), font=font_label)

        grid = make_4x4_tile(item["diff"], tile_px=tile_px)
        canvas.paste(grid, (x, y + header_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="WEBP", quality=quality, method=4)


def render_overlays_sheet(
    overlays: list[dict],
    sail_weave_diff: np.ndarray,
    out_path: Path,
    cell_px: int = 280,
    quality: int = 84,
) -> None:
    """Render masked sail overlays: [diff | mask | normal | placed ONCE on 4x4 sail_weave]."""
    pad = 14
    header_h = 32
    top_banner = 46
    cols = 4
    rows = len(overlays)
    sheet_w = pad + cols * (cell_px + pad)
    sheet_h = top_banner + pad + rows * (cell_px + header_h + pad)

    canvas = Image.new("RGB", (sheet_w, sheet_h), (24, 26, 30))
    draw = ImageDraw.Draw(canvas)
    font_title = _load_font(20)
    font_label = _load_font(14)
    draw.text(
        (pad, 12),
        "Masked Sail Overlays (non-repeating decals / 1D strips placed over 4x4 sail_weave)",
        fill=(238, 240, 244),
        font=font_title,
    )

    bg_4x4 = np.asarray(make_4x4_tile(sail_weave_diff, tile_px=cell_px // 4)).astype(np.float32)

    for r, ov in enumerate(overlays):
        y = top_banner + pad + r * (cell_px + header_h + pad)
        diff_im = Image.fromarray(ov["diff"]).resize((cell_px, cell_px), Image.Resampling.LANCZOS)
        mask_im = Image.fromarray(ov["mask"]).resize((cell_px, cell_px), Image.Resampling.LANCZOS)
        nor_im = Image.fromarray(ov["nor"]).resize((cell_px, cell_px), Image.Resampling.LANCZOS)

        # Simulated sail placement: overlay appears ONCE (strip or decal) over repeating 4x4 sail_weave!
        m_arr = np.asarray(mask_im).astype(np.float32)[..., None] / 255.0
        d_arr = np.asarray(diff_im).astype(np.float32)
        comp = np.clip(bg_4x4 * (1.0 - m_arr) + d_arr * m_arr, 0.0, 255.0).astype(np.uint8)
        comp_im = Image.fromarray(comp)

        titles = [
            f"{ov['name']} diff ({ov['meta']['mode']})",
            f"{ov['name']} mask (cov={ov['metrics']['coverage']:.2f})",
            f"{ov['name']} normal (OpenGL +Y)",
            f"Placed once on 4x4 sail_weave",
        ]
        imgs = [diff_im, mask_im.convert("RGB"), nor_im, comp_im]
        for c, (t, im) in enumerate(zip(titles, imgs)):
            x = pad + c * (cell_px + pad)
            draw.rectangle([x, y, x + cell_px, y + header_h], fill=(38, 42, 48))
            draw.text((x + 6, y + 8), t, fill=(230, 236, 242), font=font_label)
            canvas.paste(im, (x, y + header_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, format="WEBP", quality=quality, method=4)
