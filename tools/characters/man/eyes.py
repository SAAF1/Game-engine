"""Eyeballs: placed behind the lids, turned to where he looks, with an iris made from a few colours."""
import cv2
import numpy as np

from . import ict
from .landmarks import lid_margins

IRIS_ANGLE = 22.5  # degrees from the axis to the edge of the iris, on ICT's 1.55 cm ball


def lid_ring(side):
    v0 = ict.load()["neutral"]
    upper, lower = np.r_[1507, np.arange(1546, 1527, -1)], np.arange(1508, 1528)
    ids = np.r_[upper, lower]
    if side == "l":
        ids = np.array([np.linalg.norm(v0[: ict.SKIN] - v0[i] * [-1, 1, 1], axis=1).argmin() for i in ids])
    return ids


def ball(v, side):
    """Centre and radius of the white, without the bulge of the cornea."""
    p = v[slice(*ict.VERTS[f"sclera_{side}"])]
    q = p[p[:, 2] < np.percentile(p[:, 2], 60)]
    s = np.linalg.lstsq(np.c_[2 * q, np.ones(len(q))], (q ** 2).sum(1), rcond=None)[0]
    return s[:3], np.sqrt(s[3] + s[:3] @ s[:3])


def place(v, gaze=None):
    """Rebuild both eyeballs from the neutral ones, just behind the lids. gaze: {side: unit vector}."""
    v0 = ict.load()["neutral"]
    out = v.copy()
    info = {}
    for side in "rl":
        c0, r0 = ball(v0, side)
        rim = v[lid_ring(side)]
        rim = rim[3:-3] if len(rim) > 10 else rim
        c = ball(v, side)[0].copy()
        for _ in range(40):  # the lid's edge rests on the ball
            d = c - rim
            dist = np.linalg.norm(d, axis=1)
            w = np.exp(-((dist - dist.min()) / 0.12) ** 2)
            c = c + (d / dist[:, None] * ((r0 + 0.035 - dist) * w)[:, None]).sum(0) / w.sum() * [0.15, 0.15, 1.0]
        a = np.r_[slice(*ict.VERTS[f"sclera_{side}"]), slice(*ict.VERTS[f"iris_{side}"])]
        g = np.array([0, 0, 1.0]) if gaze is None else gaze[side]
        z = g / np.linalg.norm(g)
        x = np.cross([0, 1, 0], z)
        x /= np.linalg.norm(x)
        R = np.stack([x, np.cross(z, x), z], 1)
        out[a] = (v0[a] - c0) @ R.T + c
        info[side] = (c, r0, z)
    return out, info


def look_at(info, cam, lm):
    """Unit gaze vectors that put each iris where the photo has it (landmarks 468 right, 473 left)."""
    out = {}
    for side, i in (("r", 468), ("l", 473)):
        c, r, _ = info[side]
        x, y = lm[i]
        ray = np.array([(x - cam.size[0] / 2) / cam.f, -(y - cam.size[1] / 2) / cam.f, -1.0]) @ cam.R
        ray /= np.linalg.norm(ray)
        o = cam.centre - c
        b = o @ ray
        s = -b - np.sqrt(max(b * b - (o @ o - (r * 1.02) ** 2), 0))
        p = o + s * ray
        out[side] = p / np.linalg.norm(p)
    return out


def sheet(side, colors, size=1024, seed=3, photo=None):
    """Colour (linear) of the ball. colors: iris, inner, ring, white (linear rgb).
    photo: a square, linear picture of one iris, which it fills; without it the iris is made from the colours."""
    from .raster import interp, raster
    m = ict.load()
    v0 = m["neutral"]
    keep = m["mats"] == ("M_ScleraRight" if side == "r" else "M_ScleraLeft")
    tri, tuv = ict.triangles(m["faces"][keep]), ict.triangles(m["fuv"][keep])
    uv = m["uv"]
    ids, _, bary = raster(np.stack([uv[:, 0] * size, (1 - uv[:, 1]) * size, np.ones(len(uv))], 1), tuv, (size, size), False)
    c, _ = ball(v0, side)
    d = interp(ids, bary, tri, v0 - c)
    d /= np.maximum(np.linalg.norm(d, axis=-1, keepdims=True), 1e-6)
    ang = np.degrees(np.arccos(np.clip(d[..., 2], -1, 1)))
    phi = np.arctan2(d[..., 1], d[..., 0])
    rng = np.random.default_rng(seed + (side == "l"))
    r = ang / IRIS_ANGLE
    pupil = 0.34

    def ring_noise(n, sm):
        """Noise around the iris, stretched along the radius: n fibres, changing sm times on the way out."""
        g = rng.normal(size=(sm + 2, n)).astype(np.float32)
        g = np.concatenate([g, g, g], 1)
        u = ((phi / (2 * np.pi) + 1) % 1) * n + n
        w = np.clip((r - pupil) / (1 - pupil), 0, 1) * sm
        return cv2.remap(g, u.astype(np.float32), w.astype(np.float32), cv2.INTER_CUBIC, borderMode=cv2.BORDER_REFLECT)

    fine = 0.55 * ring_noise(260, 3) + 0.6 * ring_noise(110, 3) + 0.4 * ring_noise(34, 4)
    crypt = np.clip(ring_noise(22, 3) - 0.9, 0, 2)
    iris, inner, ring, white = (np.float32(colors[k]) for k in ("iris", "inner", "ring", "white"))
    collar = 0.40 + pupil * 0.55 + 0.035 * ring_noise(28, 1)
    k = np.clip((collar - r) / 0.12 + 0.5, 0, 1)[..., None]
    col = iris * (1 - k) + inner * k
    col = col * np.exp(0.34 * fine - 0.5 * crypt)[..., None]
    edge = np.clip((r - 0.80 - 0.02 * ring_noise(40, 1)) / 0.18, 0, 1)[..., None]
    col = col * (1 - edge) + ring * edge
    p = 1 / (1 + np.exp((r - pupil) * 90))[..., None]
    col = col * (1 - p) + 0.002 * p
    if photo is not None:
        at = [(photo.shape[0] / 2 * (1 + 0.985 * np.clip(r, 0, 1) * f(phi))).astype(np.float32) for f in (np.cos, lambda a: -np.sin(a))]
        col = cv2.remap(photo, *at, cv2.INTER_LINEAR)
    # white of the eye: warm, veins thicker towards the corners
    side_ = np.abs(d[..., 0])
    w = white * (1 - 0.18 * np.clip((ang - 30) / 50, 0, 1)[..., None] * np.float32([0.25, 1, 1.15]))
    corner = np.clip((side_ - 0.45) / 0.4, 0, 1)[..., None]
    w = w * (1 - corner * np.float32([0.10, 0.30, 0.28]))  # pink towards the corners
    veins = np.zeros((size, size), np.float32)
    for _ in range(46):
        a0 = rng.choice([0, np.pi]) + rng.normal(0, 0.55)
        t = np.linspace(75, rng.uniform(27, 48), 60)
        a = a0 + np.cumsum(rng.normal(0, 0.012, 60)) + 0.06 * np.sin(t / rng.uniform(2, 6))
        q = np.stack([np.sin(np.radians(t)) * np.cos(a), np.sin(np.radians(t)) * np.sin(a)], 1)
        # sheet is a flat view of the ball: find texels by nearest direction, on a coarse map
        su, sv = _to_sheet(q, d, ids)
        pts = np.int32(np.stack([su, sv], 1) * 8)
        for i in range(59):
            cv2.line(veins, pts[i].tolist(), pts[i + 1].tolist(), float(0.25 + 0.5 * (t[i] - 27) / 48), 1 + (i < 20 and rng.random() < 0.3), cv2.LINE_AA, 3)
    veins = cv2.GaussianBlur(veins, (0, 0), size / 1500)
    w = w * np.exp(-veins[..., None] * np.float32([0.12, 0.75, 0.7]))
    lim = 1 / (1 + np.exp(-(r - 1.0) * 26))[..., None]
    out = col * (1 - lim) + w * lim
    out[ids < 0] = white
    return out.astype(np.float32)


def iris_uv(side):
    """Middle and radius of the iris on the sheet, v down."""
    m = ict.load()
    v0 = m["neutral"]
    k = m["mats"] == ("M_ScleraRight" if side == "r" else "M_ScleraLeft")
    f, u = m["faces"][k], m["fuv"][k]
    q = f >= 0
    uv = m["uv"][u[q]]
    d = v0[f[q]] - ball(v0, side)[0]
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    near = d[:, 2] > np.cos(np.radians(28))
    c = np.linalg.lstsq(np.c_[d[near][:, :2], np.ones(near.sum())], uv[near], rcond=None)[0]
    r = np.sin(np.radians(IRIS_ANGLE)) * np.sqrt(abs(np.linalg.det(c[:2])))
    return [round(float(c[2, 0]), 4), round(float(1 - c[2, 1]), 4), round(float(r), 4)]


_grid = {}


def _to_sheet(q, d, ids):
    from scipy.spatial import cKDTree
    key = id(d)
    if key not in _grid:
        _grid.clear()
        s = np.s_[::6, ::6]
        ok = (ids[s] >= 0) & (d[s][..., 2] > 0.05)
        yy, xx = np.mgrid[0:d.shape[0]:6, 0:d.shape[1]:6]
        _grid[key] = (cKDTree(d[s][ok][:, :2]), xx[ok], yy[ok])
    tree, xx, yy = _grid[key]
    dist, i = tree.query(q, k=4)
    w = 1 / (dist + 1e-4)
    w /= w.sum(1, keepdims=True)
    return (xx[i] * w).sum(1), (yy[i] * w).sum(1)
