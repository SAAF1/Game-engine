"""Clothes cut as they were around 1805: straight pieces of cloth. A garment is first laid flat, front on back,
which gives every thread its length; then it is put round the man and falls."""
import numpy as np


class Flat:
    """Cells of a lattice in two layers (0 front, 1 back). Corners become one vertex where `same` says so."""

    def __init__(self, pitch):
        self.h = pitch
        self.key, self.flat, self.layer = {}, [], []
        self.quads, self.corner, self.uv_layer = [], [], []

    def vertex(self, key, xy, layer):
        if key not in self.key:
            self.key[key] = len(self.flat)
            self.flat.append(xy)
            self.layer.append(layer)
        return self.key[key]

    def done(self):
        self.flat, self.layer = np.array(self.flat, float), np.array(self.layer)
        self.quads = np.array(self.quads)
        self.corner = np.array(self.corner, float)
        self.uv_layer = np.array(self.uv_layer)
        return self


def shirt(width=70.0, length=62.0, sleeve_width=25.0, sleeve_length=26.0, neck=18.0, slit=20.0, pitch=1.0):
    """Laid flat, x across, y down from the shoulder line. Sleeves are part of the same sheet, seams are lines."""
    f = Flat(pitch)
    W, K, S = round(width / 2 / pitch), round(sleeve_width / pitch), round(slit / pitch)
    N, L, A = round(neck / 2 / pitch), round(length / pitch), round(sleeve_length / pitch)

    def vert(i, j, layer, left):
        lay = layer
        if j == 0 and abs(i) >= N:
            lay = 2  # shoulder seam and top fold of the sleeve
        elif abs(i) == W and j >= K:
            lay = 2  # side seam
        elif abs(i) > W and j == K:
            lay = 2  # underside of the sleeve
        side = 0
        if layer == 0 and i == 0 and j < S:
            side = -1 if left else 1  # the open slit in front
        return f.vertex((i, j, lay, side), (i * pitch, j * pitch), lay)

    for layer in (0, 1):
        for j in range(L):
            for i in range(-W - A, W + A):
                if not (-W <= i < W) and j >= K:
                    continue
                c = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
                q = [vert(a, b, layer, i < 0) for a, b in c]
                xy = [(a * pitch, b * pitch) for a, b in c]
                if layer == 1:
                    q, xy = q[::-1], xy[::-1]
                f.quads.append(q), f.corner.append(xy), f.uv_layer.append(layer)
    f = f.done()
    f.W, f.K, f.S, f.N, f.L, f.A = W, K, S, N, L, A
    f.kind = "shirt"
    return f


def trousers(waist=48.0, hip=58.0, thigh=36.0, hem=27.0, rise=30.0, inseam=66.0, splay=9.5, pitch=1.1):
    """Laid flat, y down from the waistband. thigh, hem: width of one leg laid flat."""
    f = Flat(pitch)
    C, L = round(rise / pitch), round((rise + inseam) / pitch)
    n = round(hip / 2 / pitch)

    def xy(i, j, leg):
        y = j * pitch
        if j <= C:
            t = j / C
            half = (waist + (hip - waist) * min(1, t * 1.7)) / 2
            half = half * (1 - max(0, t - 0.6) / 0.4) + (splay + thigh / 2) * max(0, t - 0.6) / 0.4 if t > 0.6 else half
            return (i / n * half, y)
        t = (j - C) / (L - C)
        cx = splay + (19.0 - splay) * t
        wd = thigh + (hem - thigh) * min(1, t * 1.6) ** 0.8
        s = abs(i) / n
        start = (cx - wd / 2) if t > 0 else 0
        inner = start * min(1, t * 6)
        return (leg * (inner + s * (cx + wd / 2 - inner)), y)

    def vert(i, j, layer, leg):
        lay = 2 if abs(i) == n or (i == 0 and j >= C) else layer
        side = leg if (i == 0 and j > C) else 0
        return f.vertex((i, j, lay, side), xy(i, j, leg), lay)

    for layer in (0, 1):
        for j in range(L):
            for i in range(-n, n):
                leg = -1 if i < 0 else 1
                c = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)]
                q = [vert(a, b, layer, leg) for a, b in c]
                p = [xy(a, b, leg) for a, b in c]
                if layer == 1:
                    q, p = q[::-1], p[::-1]
                f.quads.append(q), f.corner.append(p), f.uv_layer.append(layer)
    f = f.done()
    f.C, f.L, f.n = C, L, n
    f.kind = "trousers"
    return f


def _around(t, layer, r_side, r_front, r_back):
    """Where a point t (-1..1 across a flat tube) sits on the round tube: sideways and forward."""
    th = (1 - t) * np.pi / 2
    s = np.where(layer == 0, r_front, -r_back) * np.sin(th)
    return np.cos(th) * r_side, np.where(layer == 2, 0, s)


def dress_shirt(f, joints, chest):
    """Start position round the man. chest: (z middle, half width, half depth) of the trunk."""
    sh = {s: joints[f"upperarm_{s}"] for s in "lr"}
    el = {s: joints[f"lowerarm_{s}"] for s in "lr"}
    top = sh["l"][1] + 7.5
    zc, hw, hd = chest
    W, h = f.W * f.h, f.h
    x, y = f.flat[:, 0], f.flat[:, 1]
    p = np.zeros((len(x), 3))
    t = np.clip(x / W, -1, 1)
    ease = np.clip(y / 12, 0, 1) ** 0.5
    sx, sz = _around(t, f.layer, hw + 5, (hd + 4) * (0.35 + 0.65 * ease), (hd + 4) * (0.35 + 0.65 * ease))
    slope = 5.5 * np.clip((np.abs(x) - 7) / 18, 0, 1.4)
    p[:, 0], p[:, 1], p[:, 2] = sx * (0.92 + 0.08 * ease), top - slope * (1 - np.clip(y / 26, 0, 1)) - y * 0.93, zc + sz
    neckrow = (y == 0) & (np.abs(x) < f.N * h)
    p[neckrow, 2] = zc + np.where(f.layer[neckrow] == 0, 5.5, -6.0) * np.cos(x[neckrow] / (f.N * h) * np.pi / 2)
    # sleeves: rings round the upper arm
    for s, sg in (("l", 1), ("r", -1)):
        m = (x * sg >= W - 9) & (y <= f.K * h + 1e-6)
        axis = el[s] - sh[s]
        axis /= np.linalg.norm(axis)
        u = np.cross(axis, [0, 0, 1.0]) * sg
        u /= np.linalg.norm(u)  # up, square to the arm
        if u[1] < 0:
            u = -u
        fwd = np.cross(axis, u)
        fwd = fwd if fwd[2] > 0 else -fwd
        a = (np.abs(x[m]) - W) + 3.0
        c, d = _around(1 - 2 * y[m] / (f.K * h), f.layer[m], 9.0, 9.0, 9.5)
        ring = sh[s] + axis * a[:, None] + u * c[:, None] + fwd * d[:, None]
        k = np.clip((np.abs(x[m]) - W + 9) / 10, 0, 1)[:, None]
        k = k * k * (3 - 2 * k)
        p[m] = p[m] * (1 - k) + ring * k
    return p


def dress_trousers(f, joints, hips):
    zc, hw, hd = hips
    top = joints["pelvis"][1] + 11.0
    x, y = f.flat[:, 0], f.flat[:, 1]
    C = f.C * f.h
    p = np.zeros((len(x), 3))
    up = y <= C + 1e-6
    row = {}
    for yy in np.unique(y):
        m = y == yy
        row[yy] = np.abs(x[m]).max()
    half = np.array([row[b] for b in y])
    a, b = _around(np.clip(x / half, -1, 1), f.layer, hw + 3, hd + 3, hd + 3.5)
    p[up] = np.c_[a, top - y, zc + b][up]
    for s, sg in (("l", 1), ("r", -1)):
        hip, knee, ankle = joints[f"thigh_{s}"], joints[f"calf_{s}"], joints[f"foot_{s}"]
        m = ~up & ((x * sg > 0) | ((x == 0) & False))
        yy = top - y[m]
        ax = np.stack([np.interp(yy, [ankle[1], knee[1], hip[1]], [ankle[k], knee[k], hip[k]]) for k in range(3)], 1)
        inner = np.array([np.abs(x[m][y[m] == b]).min() for b in y[m]])
        o = half[m]
        t = 2 * (np.abs(x[m]) - inner) / (o - inner) - 1
        r = 2 * (o - inner) / 2 / np.pi * 1.02 + 0.3
        c, d = _around(t, f.layer[m], r, r, r)
        q = np.c_[ax[:, 0] + sg * c, yy, ax[:, 2] + d]
        k = np.clip((C + 6 - y[m]) / 6, 0, 1)[:, None]
        flat = np.c_[a[m], yy, zc + b[m]]
        p[m] = q * (1 - k) + flat * k
    return p
