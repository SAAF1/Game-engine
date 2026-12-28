"""Makes ahead.webp and behind.webp, the stored steps of a puff, from pictures of smoke lit from six sides. Needs numpy and
Pillow.

    git archive origin/gemini/pictures docs/research/pictures/f | tar x -C /tmp
    python3 make.py /tmp/docs/research/pictures/f

Each is 8 steps wide and 10 high, 256 points each: 64 steps of a puff of smoke, then 16 of fire that turns into one.
`ahead` holds the light that comes from the right, from above and from in front, and in alpha how much is covered.
`behind` holds the light from the left, from below and from behind, and in alpha how hot it glows. The light is
multiplied by the cover, so that smaller copies have no dark edges.
"""

import pathlib
import sys

import numpy as np
from PIL import Image

STEP = 256


def steps(a, across):
    """One after the other."""
    a = a.reshape(across, STEP, across, STEP, -1)
    return a.transpose(0, 2, 1, 3, 4).reshape(across * across, STEP, STEP, -1)


def main(folder):
    def read(name):
        a = np.asarray(Image.open(folder / name)).astype(np.float32) / 255
        return a if a.ndim == 3 else a[..., None]

    fire = steps(read("gunfire-16-rgba.png"), 4)
    cover = np.concatenate([steps(read("smoke-64-alpha.png"), 8), fire[..., 3:]])
    glow = np.concatenate([np.zeros_like(cover[:64]), fire[..., :3].mean(-1, keepdims=True)])
    here = pathlib.Path(__file__).parent
    for name, side, last in [("ahead", "pos", cover), ("behind", "neg", glow)]:
        light = [steps(read(f"{kind}-light-{side}.png"), n) for kind, n in [("smoke-64", 8), ("gunfire-16", 4)]]
        both = np.concatenate([np.concatenate(light) * cover, last], -1)
        sheet = both.reshape(10, 8, STEP, STEP, 4).transpose(0, 2, 1, 3, 4).reshape(10 * STEP, 8 * STEP, 4)
        picture = Image.fromarray((sheet * 255 + 0.5).astype(np.uint8), "RGBA")
        picture.save(here / f"{name}.webp", quality=88, alpha_quality=90, exact=True, method=6)


main(pathlib.Path(sys.argv[1]))
