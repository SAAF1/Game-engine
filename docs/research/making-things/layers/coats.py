"""A try-out of coats: one function lays paint, plaster, moss, ice and rust on anything.

Not engine code. It draws flat pieces of wall as height fields, 2.5 mm to a dot. `python3 coats.py out.jpg`
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter as blur, map_coordinates

W, H, DOT = 960, 720, 0.0025
SCANS = Path(__file__).resolve().parents[4] / "assets/surfaces/scans"
Y, X = np.mgrid[0:H, 0:W] * DOT  # metres; Y runs down


def noise(size, seed, stretch=(1, 1), octaves=4):
    """Lumps `size` metres wide with finer ones on top, about 0 to 1, 0.5 on average."""
    rng, total, share = np.random.default_rng(seed), np.zeros((H, W)), 0.5
    for _ in range(octaves):
        grid = rng.random((64, 64))
        total += share * map_coordinates(grid, [Y / size / stretch[0], X / size / stretch[1]], order=3, mode="grid-wrap")
        size, share = size / 2.1, share / 2
    return total / (1 - 0.5**octaves)


def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def scan(name, metres, seed=0):
    pic = np.asarray(Image.open(SCANS / f"{name}_diff.webp").convert("RGB"), float) / 255
    n = pic.shape[0]
    at = [((Y + seed * 0.37) / metres * n).astype(int) % n, ((X + seed * 0.71) / metres * n).astype(int) % n]
    return pic[at[0], at[1]] ** 2.2


# --- what stands: heights in metres, color, and a number for each piece ---
def stones(aged, seed=3):
    rng = np.random.default_rng(seed)
    height, color = np.full((H, W), -0.02), np.zeros((H, W, 3)) + [0.30, 0.27, 0.22]
    owner, texture = np.full((H, W), -1), scan("seaside_rock", 1.4)
    texture = texture / texture.mean((0, 1))
    wobble = (noise(0.12, 5) - 0.5, noise(0.12, 6) - 0.5)
    top, n, middles = -0.05, 0, []
    while top < H * DOT:
        tall, left = rng.uniform(0.2, 0.32), -rng.uniform(0, 0.4)
        load = rng.normal(0, 1, 3)  # the cartload this course came from
        while left < W * DOT:
            long = rng.uniform(0.28, 0.62)
            x, y = X + 0.035 * aged * wobble[0], Y + 0.035 * aged * wobble[1]
            inside = np.minimum.reduce([x - left, left + long - x, y - top, top + tall - y]) - 0.008
            on = inside > 0
            round_ = 0.03 if aged else 0.004
            h = 0.012 * step(0, round_, inside) + (rng.uniform(-0.008, 0.008) + 0.01 * (noise(0.07, 9) - 0.5)) * aged
            height = np.where(on, h, height)
            if aged:
                light = 1 + 0.11 * load[0] + 0.05 * rng.normal()
                tint = np.array([1 + 0.05 * load[1], 1, 1 - 0.07 * load[1]]) * [0.36, 0.32, 0.26]
            else:
                light, tint = rng.uniform(0.5, 1.5), np.array([0.34, 0.33, 0.32])
            color[on] = (texture * light * tint)[on]
            owner[on] = n
            middles.append((left + long / 2, top + tall / 2))
            left, n = left + long, n + 1
        top += tall
    return height, np.clip(color, 0, 1), owner, middles


def planks(seed=2):
    color, height = scan("oak_wood_planks", 1.7) * 0.9, np.zeros((H, W))
    wide = 0.2
    side = np.abs((Y / wide) % 1 - 0.5) * 2
    height = 0.004 * (1 - step(0.93, 1.0, side)) + 0.0015 * noise(0.03, 8, (0.3, 6))
    return height, color * (0.35 + 0.65 * (1 - step(0.95, 1.0, side)))[..., None]


def plates():
    height, color = 0.0006 * noise(0.5, 4), np.zeros((H, W, 3)) + [0.33, 0.33, 0.34]
    height += 0.008 * (step(0.89, 0.892, Y) + step(1.19, 1.192, X))
    for x in np.arange(0.06, 2.4, 0.12):
        for y in (0.83, 0.95):
            height = np.maximum(height, height + 0.012 * np.sqrt(np.clip(1 - ((X - x) ** 2 + (Y - y) ** 2) / 0.014**2, 0, 1)))
    return height, color


# --- the one function, and what a blow takes off ---
def lost(hits, sticks, seed=0, gone=None):
    """Where blows have knocked a coat off. Whatever lies on that coat is given the same, so it goes too."""
    ragged, left = noise(0.16, 70 + seed) - 0.5, np.ones((H, W))
    for x, y, r in hits:
        reach = r * (1 + 2.6 * (1 - sticks))
        left = np.minimum(left, step(-0.02, 0.0, np.hypot(X - x, Y - y) / reach - 1 + 0.9 * ragged + 0.25 * (noise(0.04, 80 + seed) - 0.5)))
    return 1 - left if gone is None else np.maximum(1 - left, gone)


def coat(under, *, color, thick, where, scan_of=None, smooth=0.0, hides=1.0, gone=None):
    """Lay something on what is `under` it.

    color, scan_of   its look: one color, and a shared picture only if it needs one
    thick            metres. 0 is a stain
    where            0 to 1 for each spot: a rule, not a painted picture
    smooth           metres of unevenness below that it levels out
    hides            how much of the color below is lost
    gone             where it has been knocked off, or what it lay on has: see `lost`
    """
    height, base = under
    left = where if gone is None else where * (1 - gone)
    body = blur(height, max(smooth, 0.001) / DOT) if smooth else height
    top = body + thick * left if not smooth else np.where(left > 0.5, np.maximum(body + thick, height), height)
    own = np.array(color) * (scan_of / scan_of.mean((0, 1)) if scan_of is not None else 1)
    share = (left * hides)[..., None]
    return top, np.clip(base * (1 - share) + own * share, 0, 1)


def light(under):
    """Sun from the upper left with real shadows, sky, and dark creases."""
    height, color = under
    dy, dx = np.gradient(height, DOT)
    sun = np.array([-0.62, -0.5, 0.6]) / np.linalg.norm([-0.62, -0.5, 0.6])
    nz = 1 / np.sqrt(1 + dx * dx + dy * dy)
    face = np.clip((-dx * sun[0] - dy * sun[1] + sun[2]) * nz, 0, None)
    shade = np.ones((H, W))
    for i in range(1, 34):
        off = i * 1.7
        d = np.hypot(sun[0], sun[1])
        seen = map_coordinates(height, [np.mgrid[0:H, 0:W][0] + off * sun[1] / d, np.mgrid[0:H, 0:W][1] + off * sun[0] / d], order=1, mode="nearest")
        shade = np.minimum(shade, 1 - step(0, 0.002, seen - height - off * DOT * sun[2] / d))
    crease = np.clip(1 - 28 * (blur(height, 6) - height) - 9 * (blur(height, 22) - height), 0.15, 1.15)
    out = color * (1.75 * (face * shade)[..., None] * [1.0, 0.93, 0.82] + 0.5 * crease[..., None] * [0.82, 0.93, 1.1])
    return (np.clip(out / (1 + 0.25 * out), 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)


def knocked(wall, middles, hit):
    """The stones nearest to the blow fall out and leave a hole, with rubble in it."""
    height, color, owner, _ = wall
    away = [i for i, m in enumerate(middles) if np.hypot(m[0] - hit[0], m[1] - hit[1]) < hit[2]]
    out = np.isin(owner, away)
    core = noise(0.09, 31)
    return (np.where(out, -0.16 + 0.10 * core, height), np.where(out[..., None], color.mean((0, 1)) * (0.35 + 0.8 * core[..., None]), color)), out


def panels():
    up = Y / (H * DOT)  # 0 at the top, 1 at the foot
    new, old = stones(False), stones(True)
    height, color, _, middles = old
    damp = step(0.55, 1.0, up + 0.5 * (noise(0.35, 11) - 0.5))
    edges = np.clip((height - blur(height, 5)) * 140, 0, 1)
    joints = np.clip((blur(height, 5) - height) * 140, 0, 1)
    wet = lambda under, amount=0.6, gone=None: coat(under, color=[0.07, 0.066, 0.05], thick=0, where=damp, hides=amount, gone=gone)
    moss = lambda under, much, gone=None: coat(under, color=[0.052, 0.07, 0.02], scan_of=scan("sparse_grass", 0.9) ** 0.6, thick=0.006, gone=gone,
                                    where=step(0.56, 0.72, much * damp + 0.55 * noise(0.13, 21) + 0.25 * np.clip((blur(under[0], 4) - under[0]) * 120, 0, 1)))
    yield "1  Now: every stone rolls its own dice", light(new[:2])
    bare = coat((height, color), color=[0.10, 0.09, 0.075], thick=0, where=joints, hides=0.75)
    bare = coat(bare, color=[0.55, 0.5, 0.42], thick=0, where=edges, hides=0.35)
    yield "2  Same stones: cartloads, worn edges, dark joints", light(moss(wet(bare), 0.45))
    wash = coat(bare, color=[0.72, 0.68, 0.6], thick=0.0008, hides=0.9,
                where=1 - step(0.5, 0.62, 0.55 * noise(0.2, 41) + 0.32 * edges + 0.42 * damp * noise(0.05, 42)))
    yield "3  + Limewash: a paint, no thickness", light(wet(wash, 0.3))
    plaster = dict(color=[0.66, 0.57, 0.43], thick=0.022, smooth=0.05)
    trowel = lambda u: (u[0] + 0.004 * noise(0.3, 51) + 0.0012 * noise(0.03, 52), u[1] * (0.85 + 0.3 * noise(0.4, 53))[..., None])
    whole = trowel(coat((height, color), where=np.ones((H, W)), **plaster))
    yield "4  + Plaster: 2 cm thick. No stones are drawn", light(moss(wet(whole), 0.5))
    blow = (1.25, 0.8, 0.22)
    broken, hole = knocked(old, middles, blow)
    off = lost([blow, (2.1, 1.45, 0.05)], sticks=0.45, seed=1, gone=blur(hole.astype(float), 2) > 0.4)
    shot = coat((broken[0], np.where(hole[..., None], broken[1], bare[1])), where=np.ones((H, W)), gone=off, **plaster)
    yield "5  A cannonball: plaster flakes wider than the hole", light(moss(wet(shot, gone=off), 0.5, gone=off))
    ice = coat(bare, color=[0.55, 0.68, 0.78], thick=0.03, smooth=0.022, hides=0.55, gone=lost([(1.7, 1.0, 0.1)], sticks=0.2, seed=7),
               where=1 - step(0.6, 0.9, up + 0.25 * np.sin(X * 23) * noise(0.2, 61) + 0.3 * (noise(0.1, 62, (4, 1)) - 0.5)))
    yield "6  Ice: the same code, other numbers", light(ice)
    wood = planks()
    paint = coat(wood, color=[0.03, 0.12, 0.17], thick=0.0012, hides=0.97, gone=lost([(1.6, 0.5, 0.05)], sticks=0.5, seed=3),
                 where=1 - step(0.52, 0.57, 0.75 * noise(0.07, 91, (0.35, 3.5)) + 0.42 * noise(0.5, 92) - 0.03))
    yield "7  Peeling paint on planks: the same code", light(paint)
    steel = plates()
    primer = coat(steel, color=[0.36, 0.09, 0.05], thick=0.0004, where=np.ones((H, W)))
    grown = noise(0.09, 95) * 0.55 + 0.45 * noise(0.5, 96)
    seam = np.exp(-np.abs(Y - 0.9) / 0.05) * 0.13 + 0.12 * step(0, 0.7, Y - 0.9) * noise(0.05, 97, (12, 0.6))
    top = coat(primer, color=[0.4, 0.42, 0.4], thick=0.0006, where=1 - step(0.55, 0.57, grown + seam))
    rust = coat(top, color=[0.24, 0.075, 0.02], scan_of=scan("rust_coarse_01", 0.8), thick=0.0012, where=step(0.59, 0.65, grown + seam))
    yield "8  Steel: primer, paint, then rust. The same code", light(rust)


if __name__ == "__main__":
    gap, bar = 10, 44
    page = Image.new("RGB", (4 * W + 5 * gap, 2 * (H + bar) + 3 * gap), (24, 24, 24))
    draw = ImageDraw.Draw(page)
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 30)
    for i, (name, pic) in enumerate(panels()):
        x, y = gap + (i % 4) * (W + gap), gap + (i // 4) * (H + bar + gap)
        draw.text((x + 6, y + 4), name, fill=(235, 235, 235), font=font)
        page.paste(Image.fromarray(pic), (x, y + bar))
    page.resize((page.width // 2, page.height // 2), Image.LANCZOS).save(sys.argv[1], quality=88)
    page.save(sys.argv[1].replace(".jpg", "-large.jpg"), quality=88)
