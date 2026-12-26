"""Makes lace.png, the pattern of foam on water, from a picture of foam on black. Needs numpy and Pillow.

    git show 0f4648c:collab/gemini/photos/G16/foam_lace.jpg > /tmp/foam_lace.jpg
    python3 make.py /tmp/foam_lace.jpg

Each value says when a spot turns white: with 30% foam, everything above 0.7 is. So all values are equally frequent.
The tile is 2 m wide and repeats without a seam.
"""

import pathlib
import sys

import numpy as np
from PIL import Image

SIDE = 512


def blur(a, sigma):
    """Wraps around at the edges."""
    f = np.fft.fftfreq(a.shape[0]) ** 2
    return np.fft.ifft2(np.fft.fft2(a) * np.exp(-2 * (np.pi * sigma) ** 2 * (f[:, None] + f[None, :]))).real


def ranks(a):
    out = np.empty(a.size)
    out[np.argsort(a, axis=None)] = (np.arange(a.size) + 0.5) / a.size
    return out.reshape(a.shape)


picture = np.asarray(Image.open(sys.argv[1]).convert("L"), float) / 255
n = picture.shape[0]
assert picture.shape == (n, n)
# Close the seams: near an edge, change over to the same picture shifted by half its size.
ramp = np.clip((0.5 - np.abs(np.arange(n) / n - 0.5)) / 0.12, 0, 1)
ramp = ramp * ramp * (3 - 2 * ramp)
for axis in (0, 1):
    share = ramp[:, None] if axis == 0 else ramp[None, :]
    # The brighter one wins in between, so strands end in others and don't fade.
    shifted = np.roll(picture, n // 2, axis)
    picture = np.maximum(picture * np.minimum(2 * share, 1), shifted * np.minimum(2 - 2 * share, 1))
small = blur(picture, 0.25 * n / SIDE).reshape(SIDE, n // SIDE, SIDE, n // SIDE).mean((1, 3))
# Black is all the same black. This way holes close from their rims.
small = small + 0.3 * blur(small, SIDE / 100) + 0.3 * blur(small, SIDE / 40)
# As much foam everywhere: the picture has thick foam at the bottom and hardly any at the top. So each spot is compared
# with those around it: which share of them is darker?
levels = np.quantile(small, np.linspace(0, 1, 66)[1:-1])
darker = np.stack([blur((small < level).astype(float), SIDE / 14) for level in levels])
step = np.clip(np.searchsorted(levels, small), 1, len(levels) - 1)
low, high = levels[step - 1], levels[step]
part = np.clip((small - low) / np.maximum(high - low, 1e-9), 0, 1)
take = lambda at: np.take_along_axis(darker, at[None], 0)[0]
even = take(step - 1) * (1 - part) + take(step) * part
out = pathlib.Path(__file__).with_name("lace.png")
Image.fromarray((ranks(even + 1e-3 * small) * 255.999).astype(np.uint8)).save(out, optimize=True)
print(out, out.stat().st_size, "bytes")
