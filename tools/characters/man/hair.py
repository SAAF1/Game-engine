"""Hair, brows, beard and lashes: strands grown on the head, then narrow cards that carry them.

Every rule is written in the neutral head's space, so one recipe fits any man. Lengths in cm.
What describes one man's hair is in his recipe. Left out, it has no effect or comes from landmarks of the head."""
import cv2
import numpy as np
from scipy.spatial import cKDTree

from . import ict
from .skin import LIPS, LM68, NOSE_BASE, TRAGUS, _seg_dist, _step, beard_top, brow_dist, brow_line

KINDS = 8  # columns of the strand picture: dense, medium, sparse, wisps


def strand_picture(size=2048, seed=5):
    """RGBA, float 0..1, twice as wide as high. Grey is the shade of each hair, alpha its cover. Root at the top.
    Columns 0-2 dense tufts, 3-4 medium, 5-6 sparse, 7 a single hair."""
    ss = 2
    w, h = size // KINDS, size // 2
    rng = np.random.default_rng(seed)
    out = np.zeros((h, size, 4), np.float32)
    for k, n in enumerate((38, 34, 30, 20, 16, 10, 6, 1)):
        shade, alpha = np.full((h * ss, w * ss), 0.6, np.float32), np.zeros((h * ss, w * ss), np.float32)
        for i in rng.permutation(n):
            one = n == 1
            x0 = 0.5 if one else 0.07 + 0.86 * (i + rng.uniform(0, 1)) / n
            t = np.linspace(0, 1, 40)
            # roots and tips each at their own height, or a tuft looks cut with scissors at both ends
            start = 0.004 if one else rng.uniform(0.004, 0.22)
            end = 0.985 if one else 1 - 0.55 * rng.uniform() ** 1.6 - 0.012
            pull = (0.5 - x0) * rng.uniform(-0.1, 0.5)  # some tufts close towards the tip
            x = x0 + pull * t ** 1.5 + 0.03 * np.sin(t * rng.uniform(2, 6) + rng.uniform(0, 6)) * (not one) * t
            pts = np.stack([np.clip(x, 0.03, 0.97) * w * ss, (start + t * (end - start)) * h * ss], 1)
            tone = np.clip(rng.normal(0.62, 0.17), 0.2, 1)
            # a hair is 0.06 to 0.1 mm, on cards of 2 to 3 mm; a single one fills much of its narrow card
            width = rng.uniform(5.0, 8.5) * ss * size / 2048 * (9.0 if one else 1.0)
            pts = np.int32(pts * 16).tolist()
            for part, light in ((1.0, 0.72), (0.5, 1.08)):  # a hair is round: lighter along its middle
                for a, b, q in zip(pts[:-1], pts[1:], t):
                    th = max(1, int(round(part * width * min(1, 0.5 + q * 6) * (1 - 0.88 * max(q - 0.45, 0) / 0.55))))
                    if part == 1:
                        cv2.line(alpha, a, b, 1.0, th, cv2.LINE_AA, 4)
                    cv2.line(shade, a, b, float(tone * light), th, cv2.LINE_AA, 4)
        a = cv2.resize(alpha, (w, h), interpolation=cv2.INTER_AREA)
        c = cv2.resize(shade, (w, h), interpolation=cv2.INTER_AREA)
        a[:, :4] = a[:, -4:] = 0
        out[:, k * w:(k + 1) * w, :3], out[:, k * w:(k + 1) * w, 3] = c[..., None], a
    return out


class Head:
    """Surface to grow on: his skin, with the neutral head beside it."""

    def __init__(self, v):
        m = ict.load()
        self.v, self.v0 = v[: ict.SKIN], m["neutral"][: ict.SKIN]
        tri = ict.triangles(m["faces"])
        self.tri = tri[tri.max(1) < ict.SKIN]
        self.n = ict.normals(self.v, self.tri)
        a, b, c = (self.v[self.tri[:, i]] for i in range(3))
        self.area = 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)
        self.tree = cKDTree(self.v)
        m0 = self.v0
        # map from neutral directions to his: good enough to use as they are
        self.bald = m0
        self.hairs = None  # how to split cards into single hairs, see `threads`

    def roots(self, density, count, rng):
        """count random points where density(neutral position) is high: position, normal, neutral position."""
        cen = self.v0[self.tri].mean(1)
        p = self.area * np.maximum(density(cen), 0)
        t = rng.choice(len(p), count * 2, p=p / p.sum())
        r = rng.uniform(size=(len(t), 2))
        r[r.sum(1) > 1] = 1 - r[r.sum(1) > 1]
        w = np.c_[1 - r.sum(1), r][..., None]
        q0 = (self.v0[self.tri[t]] * w).sum(1)
        keep = rng.uniform(size=len(t)) * np.maximum(density(cen[t]), 1e-6) < density(q0)
        t, w, q0 = t[keep][:count], w[keep][:count], q0[keep][:count]
        n = (self.n[self.tri[t]] * w).sum(1)
        return (self.v[self.tri[t]] * w).sum(1), n / np.linalg.norm(n, axis=1, keepdims=True), q0

    def height(self, p):
        """Signed height over the skin, and the skin's normal there."""
        d, i = self.tree.query(p, k=4)
        w = 1 / (d + 0.02) ** 2
        w = (w / w.sum(1, keepdims=True))[..., None]
        n = (self.n[i] * w).sum(1)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        return ((p - (self.v[i] * w).sum(1)) * n).sum(1), n


def _unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


def _noise(p, scale, seed):
    """Smooth random vectors in space."""
    rng = np.random.default_rng(seed)
    out = np.zeros_like(p)
    for _ in range(5):
        k = rng.normal(size=(3, 3)) / scale
        out += np.sin(p @ k.T + rng.uniform(0, 6.28, 3))
    return out / np.sqrt(2.5)


def grow(head, root, normal, comb, length, lift, layer, rng, steps=9, gravity=0.25, stiff=0.55, messy=0.15, seed=0):
    """Strands as (n, steps + 1, 3). comb(p, n): where hair is combed there. lift: how upright it starts.
    layer: how far over the skin it may lie."""
    n = len(root)
    out = np.zeros((n, steps + 1, 3))
    p, d = root.copy(), _unit(comb(root, normal) + normal * lift[:, None])
    out[:, 0] = p - normal * 0.05
    seg = (length / steps)[:, None]
    wild = rng.normal(size=(n, 3)) * messy
    for k in range(steps):
        t = (k + 1) / steps
        h, nn = head.height(p)
        want = _unit(comb(p, nn) + np.array([0, -1.0, 0]) * gravity * (0.3 + t))
        want = want - nn * (want * nn).sum(1, keepdims=True) * np.clip(1 - h / 2.0, 0, 1)[:, None]
        push = np.clip((layer - h) / np.maximum(layer, 0.1), -1.5, 1.0)[:, None]
        d = _unit(d * stiff + (1 - stiff) * (_unit(want) + nn * push * 0.55 + wild + _noise(p, 1.6, seed) * messy))
        p = p + d * seg
        h, nn = head.height(p)
        low = np.maximum(0.06 + 0.10 * np.minimum(layer, 1) - h, 0)[:, None]
        p = p + nn * low
        out[:, k + 1] = p
    return out


def children(guides, per, spread, close, rng, wobble=0.05):
    """Strands around each guide that meet towards its tip."""
    n, s, _ = guides.shape
    g = np.repeat(guides, per, 0)
    t = np.linspace(0, 1, s)[None, :, None]
    off = rng.normal(size=(len(g), 1, 3)) * np.repeat(spread, per)[:, None, None]
    tan = _unit(np.gradient(g, axis=1))
    off = off - tan[:, :1] * (off * tan[:, :1]).sum(-1, keepdims=True)
    ph = rng.uniform(0, 6.28, (len(g), 1, 3))
    wave = np.sin(t * rng.uniform(2, 7, (len(g), 1, 1)) + ph) * wobble * t
    cut = rng.uniform(0.78, 1.05, len(g))
    out = g + off * (1 - close * t ** 1.3) + wave
    return _resample(out, cut)


def with_neighbours(strands, least=0.8, near=14):
    """Which strands run the way the ones round them do. A tuft that lies across the others looks like straw."""
    k = strands.shape[1]
    ok = np.ones(len(strands), bool)
    for at in (k // 2, k - 1):
        way = _unit(strands[:, at] - strands[:, max(at - 2, 0)])
        i = cKDTree(strands[:, at]).query(strands[:, at], k=near + 1)[1][:, 1:]
        ok &= (way * _unit(way[i].mean(1))).sum(1) > least
    return ok


def _resample(s, cut):
    k = s.shape[1]
    u = np.linspace(0, 1, k)[None] * cut[:, None] * (k - 1)
    i = np.clip(u.astype(int), 0, k - 2)
    f = (u - i)[..., None]
    r = np.arange(len(s))[:, None]
    return s[r, i] * (1 - f) + s[r, i + 1] * f


def cards(head, strands, width, kind, color_root, color_tip, rng, roll=0.5):
    """Ribbons along strands. Returns dict of arrays: pos, normal, tangent, uv, color, tri, root."""
    n, s, _ = strands.shape
    tan = _unit(np.gradient(strands, axis=1))
    _, up = head.height(strands.reshape(-1, 3))
    up = up.reshape(strands.shape)
    side = _unit(np.cross(tan, up))
    up = np.cross(side, tan)
    a = rng.normal(0, roll, n)[:, None, None]
    side, up = side * np.cos(a) + up * np.sin(a), up * np.cos(a) - side * np.sin(a)
    t = np.linspace(0, 1, s)
    w = width[:, None, None] * (0.75 + 0.35 * np.sin(np.pi * np.clip(t * 1.15, 0, 1)) - 0.5 * t ** 3)[None, :, None] * 0.5
    pos = np.stack([strands - side * w, strands + side * w], 2)
    k = np.asarray(kind)[:, None]
    flip = rng.random(n)[:, None] < 0.5
    u0, u1 = (k + np.where(flip, 0.98, 0.02)) / KINDS, (k + np.where(flip, 0.02, 0.98)) / KINDS
    v = np.broadcast_to(t[None] * 0.99 + 0.005, (n, s))
    uv = np.stack([np.stack([np.broadcast_to(u0, (n, s)), v], -1), np.stack([np.broadcast_to(u1, (n, s)), v], -1)], 2)
    col = color_root[:, None] * (1 - t[None, :, None] ** 0.7) + color_tip[:, None] * t[None, :, None] ** 0.7
    col = np.repeat(col[:, :, None], 2, 2)
    q = np.arange(n * s * 2).reshape(n, s, 2)
    a, b, c, d = q[:, :-1, 0], q[:, :-1, 1], q[:, 1:, 1], q[:, 1:, 0]
    tri = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([a, c, d], -1).reshape(-1, 3)])
    # rounded: normals lean outwards at both edges, so a tuft shades like a bundle and not like paper
    nor = _unit(np.stack([up - side * 0.6, up + side * 0.6], 2))
    f = lambda x: x.reshape(-1, x.shape[-1]).astype(np.float32)
    single = threads(head, strands, side, up, width, kind, color_root, color_tip) if head.hairs else None
    return dict(threads=single, pos=f(pos), normal=f(nor), tangent=f(np.repeat(tan[:, :, None], 2, 2)), uv=f(uv), color=f(col),
                own=np.repeat(rng.random(n), s * 2).astype(np.float32), tri=tri.astype(np.int64), root=np.repeat(np.arange(n), s * 2), first=np.repeat(np.arange(n) * s * 2, s * 2))


def threads(head, strands, side, up, width, kind, color_root, color_tip):
    """The single hairs a card stands for, for when he is close. head.hairs: `per_card` hairs on a whole tuft,
    `radius` in cm, `loose` how far they stray from it, `spread` how much wider
    than the card they stand, `steps` pieces along each.
    With `keep`, only that many are kept, most of them where cards show: along the hairline and the outline.
    With `count`, that many hairs grow from roots of their own instead, for beards and brows."""
    o = head.hairs
    rng = np.random.default_rng(len(strands))
    n, s, _ = strands.shape
    each = np.ones(n, int) if o.get("count") else np.where(np.asarray(kind) == 7, 1, np.maximum(1, np.round(o["per_card"] * np.clip(width / 0.25, 0.4, 2)))).astype(int)
    c = np.repeat(np.arange(n), each)
    m = len(c)
    k = o.get("steps", 6)
    u = np.linspace(0, 1, k + 1)[None] * rng.uniform(0.62, 1.04, m)[:, None] * (s - 1)
    i = np.clip(u.astype(int), 0, s - 2)
    f = (u - i)[..., None]
    at = lambda a: a[c[:, None], i] * (1 - f) + a[c[:, None], i + 1] * f
    t = np.linspace(0, 1, k + 1)[None, :, None]
    if o.get("keep", m) < m:
        tip = strands[:, -1]
        high = head.height(tip)[0].argsort().argsort() / n
        edge = np.clip(hairline(head.v0[head.tree.query(strands[:, 0])[1]], head.style), 0, 1)
        want = (0.1 + 1.5 * (edge < 0.95) + 1.2 * np.clip((high - 0.6) / 0.3, 0, 1))[c]
        pick = np.sort(rng.choice(m, o["keep"], replace=False, p=want / want.sum()))
        c, i, f, m = c[pick], i[pick], f[pick], len(pick)
    many = (each[c] > 1)[:, None, None]
    wide = width[c][:, None, None] * o.get("spread", 1.0) * many
    across = rng.uniform(-0.5, 0.5, m)[:, None, None] * wide
    out = np.abs(rng.normal(0, 0.35, m))[:, None, None] * width[c][:, None, None] * many
    meet = 1 - rng.uniform(0, 0.55, m)[:, None, None] * t ** 1.5
    stray = np.sin(t * rng.uniform(1.5, 6, (m, 1, 3)) + rng.uniform(0, 6.28, (m, 1, 3))) - np.sin(rng.uniform(0, 6.28, (m, 1, 3)))
    p = at(strands) + at(side) * across * meet + at(up) * out * meet * np.minimum(t * 3, 1) + stray * o.get("loose", 0.03) * t
    q = p.reshape(-1, 3)
    h, nn = head.height(q)
    p = (q + nn * np.maximum(0.01 - h, 0)[:, None] * (np.tile(np.arange(k + 1), m) > 0)[:, None]).reshape(p.shape)
    way = _unit(np.gradient(p, axis=1))
    vary = o.get("vary", 0.25)
    r = o["radius"] * rng.uniform(1 - vary, 1 + vary, m)[:, None] * (1 - 0.75 * np.clip((t[..., 0] - 0.4) / 0.6, 0, 1))
    tone = np.exp(rng.normal(0, o.get("tone", 0.22), (m, 1, 1)))
    if getattr(head, "style", None):
        # the first centimetre behind the hairline: finer, paler, sparser hair
        edge = np.clip(hairline(head.v0[head.tree.query(p[:, 0])[1]], head.style), 0, 1)
        soft = _step(edge, 0.05, 0.6)
        r = r * (0.42 + 0.58 * soft)[:, None]
        tone = tone * (1.7 - 0.7 * soft)[:, None, None]
    col = (color_root[c][:, None] * (1 - t ** 0.7) + color_tip[c][:, None] * t ** 0.7) * tone
    two = lambda a: np.repeat(a.reshape(-1, a.shape[-1]), 2, 0).astype(np.float32)
    g = np.arange(m * (k + 1)).reshape(m, k + 1)
    a, b = g[:, :-1].reshape(-1) * 2, g[:, 1:].reshape(-1) * 2
    return dict(pos=two(p), normal=two(_unit(nn.reshape(p.shape))), way=np.c_[two(way), np.tile(np.float32([1, -1]), m * (k + 1))],
                uv=two(np.stack([np.broadcast_to(t[..., 0], r.shape), r * 10], -1)), color=two(np.clip(col, 0.001, 1)),
                own=np.repeat(rng.random(m), 2 * (k + 1)).astype(np.float32),
                tri=np.concatenate([np.stack([a, a + 1, b], -1), np.stack([a + 1, b + 1, b], -1)]).astype(np.int64),
                first=np.repeat(g[:, 0] * 2, 2 * (k + 1)))


def join(parts):
    out, base, cards_ = {}, 0, 0
    tri, root, first = [], [], []
    for p in parts:
        tri.append(p["tri"] + base)
        first.append(p["first"] + base)
        root.append(p["root"] + cards_)
        base += len(p["pos"])
        cards_ += p["root"].max() + 1
    out["root"], out["first"] = np.concatenate(root), np.concatenate(first)
    out["tri"] = np.concatenate(tri)
    for k in ("pos", "normal", "tangent", "uv", "color", "own"):
        out[k] = np.concatenate([p[k] for p in parts])
    single = [p["threads"] for p in parts if p.get("threads")]
    if single:
        at = np.cumsum([0] + [len(p["pos"]) for p in single])
        out["threads"] = {k: np.concatenate([p[k] + a if k in ("tri", "first") else p[k] for p, a in zip(single, at)]) for k in single[0]}
    return out


def tint(n, colors, rng, spread=0.16):
    """Colours between dark and light (linear rgb), each strand its own."""
    dark, light = np.float64(colors[0]), np.float64(colors[1])
    k = np.clip(rng.beta(2.0, 2.2, n), 0, 1)[:, None]
    c = np.exp(np.log(dark) * (1 - k) + np.log(light) * k)
    return c * np.exp(rng.normal(0, spread, (n, 1)))


# ---- where hair grows, on the neutral head -------------------------------------------------------

def front_line():
    """Hairline over the forehead as [sideways, up] pairs: half a nose's length above the brows, square at the
    corners, then down behind the brow's end to the top of the ear."""
    m = ict.load()["neutral"]
    brow, end, ear = m[LM68[21]], np.abs(m[LM68[17]]), np.abs(m[LM68[0]])
    top = brow[1] + (brow[1] - m[NOSE_BASE][1]) / 2
    return [[0, top], [end[0] - 2, top], [end[0], (top + ear[1]) / 2], [ear[0], ear[1]]]


def hairline(p, style):
    """1 inside the scalp's hair, 0 outside. style may give the man's own line as `front`."""
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    line = np.array(style.get("front") or front_line(), float)
    front = np.interp(x, line[:, 0], line[:, 1]) + style.get("recede", 0.0)
    v0 = ict.load()["neutral"]
    tragus = v0[TRAGUS]
    burn, nape = style.get("sideburn", tragus[1]), style.get("nape", v0[LM68[4]][1])  # corner of the jaw
    wide = tragus[2] + style.get("sideburn_width", v0[LM68[1]][2] - tragus[2])
    top = _step(y - front, -0.35, 0.35)
    # beside the ear: a strip in front of it, and everything behind
    strip = _step(z, wide, wide - 1) * _step(z, tragus[2], tragus[2] + 0.5) * _step(y, burn, burn + 1.0)
    behind = _step(z, 0.3, -0.7) * _step(y, nape, nape + 1.2)
    ear = (np.hypot((y - 0.9) / 3.2, (z - 0.3) / 2.1) < 1) & (x > 6.0)
    over = _step(y, 4.0, 4.8)
    out = np.maximum.reduce([top * (z > 0), strip, behind, over * (z < 5.0)])
    return np.where(ear, 0, out) * _step(z + 0.35 * y, -14, -12)


def crown_point():
    """The point of the head farthest up and back, on the middle line."""
    v = ict.load()["neutral"][: ict.SKIN]
    v = v[np.abs(v[:, 0]) < 0.1]
    return v[np.argmax(v[:, 1] - v[:, 2])]


def scalp(head, style, rng):
    """style: length, colors, whorl, messy ... see the recipe."""
    L = style["length"]
    whorl = np.array(style["whorl"] if "whorl" in style else crown_point())
    head.style = style
    dens = lambda p: hairline(p, style)
    clumps = style["clumps"]
    # over the forehead too, where nothing from farther back covers the skin
    front = lambda p: _step(p[:, 2], 4.0, 7.0)
    thick = lambda p: dens(p) * (1 + style.get("top_density", 0) * np.maximum(_step(p[:, 1], 6.0, 9.5), 1.4 * front(p)))
    root, nor, q0 = head.roots(thick, clumps, rng)
    offset = head.v[np.argmin(np.linalg.norm(head.v0 - whorl, axis=1))]
    part = np.array(style.get("sweep", [0, 0, 0]))

    def comb(p, n):
        d = p - offset
        d = d - n * (d * n).sum(1, keepdims=True)
        near = np.exp(-np.linalg.norm(p - offset, axis=1) / 3)[:, None]
        d = _unit(d) * (1 - 0.6 * near) + 1.1 * np.cross(n, _unit(d)) * near
        side = _step(np.abs(p[:, 0]), 4.5, 7.0)[:, None]
        d = d + part * (1 - side) * (1 - near) + side * np.array([0, -0.9, style.get("side_back", 0)])
        return _unit(d - n * (d * n).sum(1, keepdims=True))

    x, y, z = np.abs(q0[:, 0]), q0[:, 1], q0[:, 2]
    top = _step(y, 6.5, 10.5)
    fringe = _step(z, 3.5, 6.5) * top
    low = _step(y, 1.0, -3.5)
    burn = _step(z, 1.0, 2.0) * _step(y, 4.5, 2.5)
    ln = L["side"] * (1 - top) + L["top"] * top
    ln = ln * (1 - fringe) + L["fringe"] * fringe
    ln = ln * (1 - low) + L["nape"] * low
    ln = ln * (1 - burn) + L["sideburn"] * burn
    temple = _step(x, 3.6, 5.2) * _step(z, 2.0, 4.0) * _step(y, 3.5, 5.0)
    ln = ln * (1 - style.get("temple", 0) * temple)
    edge = np.clip(hairline(q0, style), 0, 1)
    ln = ln * (0.7 + 0.3 * edge) * np.exp(rng.normal(0, 0.16 + 0.12 * fringe, len(q0)))
    vol = style["volume"]
    layer = vol * (0.40 + 0.75 * top + 0.35 * (1 - top) * (1 - low)) * (1 - 0.75 * burn) * rng.uniform(0.35, 1.25, len(q0))
    crown = np.exp(-(np.linalg.norm(root - offset, axis=1) / 2.6) ** 2)
    layer, ln = layer * (1 - 0.5 * crown), ln * (1 - 0.25 * crown)
    lift = 0.30 + 0.45 * top * (1 - crown) + rng.normal(0, 0.15, len(q0))
    messy = style["messy"]
    g = grow(head, root, nor, comb, ln, lift, layer, rng, steps=4 if max(L.values()) < 4 else 6, gravity=0.35, messy=messy, seed=11)
    ok = with_neighbours(g, 0.75, 8)
    g, q0, burn, layer = g[ok], q0[ok], burn[ok], layer[ok]
    per = style["cards_per_clump"]
    s = children(g, per, np.full(len(g), style["tuft"]), 0.45, rng, 0.07)
    n = len(s)
    kind = rng.choice([0, 1, 2, 3, 4, 5], n, p=[0.10, 0.12, 0.16, 0.24, 0.22, 0.16])
    # at the edge single hairs start, not tufts
    rim = np.repeat(np.clip(hairline(q0, style), 0, 1), per) < rng.uniform(0.2, 0.95, n)
    kind = np.where(rim, rng.integers(5, 8, n), kind)
    wid = rng.uniform(*style["card_width"], n) * np.where(kind == 7, 0.22, 1) * (1 - 0.35 * np.repeat(burn, per))
    base = tint(len(g), style["colors"], rng, 0.10)[np.repeat(np.arange(len(g)), per)] * np.exp(np.clip(rng.normal(0, 1, (n, 1)), -1.6, 1.3) * style.get("streaks", 0))
    under = np.repeat(layer, per)
    base *= (0.72 + 0.35 * _step(under, 0.2, 1.0))[:, None]
    ok = with_neighbours(s)
    s, wid, kind, base = s[ok], wid[ok], kind[ok], base[ok]
    a = cards(head, s, wid, kind, base * style.get("root", 1), base * style.get("tip", 1), rng, 0.45)
    own = head.hairs
    # undercoat: short, dense, close to the skin, so that hair and not paint covers the scalp
    un = style["undercoat"]
    ur, unn, uq = head.roots(lambda p: np.clip(1.6 * dens(p) - 0.15, 0, 1) ** 0.7 * (1 + 2 * front(p)), un, rng)
    ux, uy, uz = np.abs(uq[:, 0]), uq[:, 1], uq[:, 2]
    inside = np.clip(hairline(uq, style), 0, 1)
    ul = style["undercoat_length"] * (0.45 + 0.55 * inside) * np.exp(rng.normal(0, 0.2, len(uq)))
    us = grow(head, ur, unn, comb, ul, np.full(len(uq), 0.12), np.full(len(uq), 0.10), rng, steps=2, gravity=0.3, messy=0.12, seed=13)
    c = tint(len(uq), style["colors"], rng, 0.2) * 0.62
    ukind = np.where(rng.random(len(uq)) < inside * inside, rng.integers(0, 3, len(uq)), rng.integers(4, 7, len(uq)))
    if head.hairs:  # close up it is an even coat, not tufts
        head.hairs = dict(head.hairs, steps=1, spread=3.5, loose=0.12, per_card=head.hairs["per_card"] * head.hairs.get("under", 1.0))
    under_ = cards(head, us, rng.uniform(0.34, 0.60, len(uq)), ukind, c * 0.8, c * 1.1, rng, 0.12)
    head.hairs = own
    # loose single hairs that break the outline
    m = style["loose"]
    pick = rng.integers(0, len(g), m)
    f = children(g[pick], 1, np.full(m, 0.38), 0.0, rng, 0.35)
    c = tint(m, style["colors"], rng) * 1.15
    b = cards(head, f, np.full(m, 0.035) * 1.6, np.full(m, 7), c * 0.7, c * 1.2, rng, 1.0)
    return join([under_, a, b])


def beard_zone(p, style):
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    v0 = ict.load()["neutral"]
    lips = _seg_dist(p, v0[LIPS + LIPS[:1]])
    mouth = (np.hypot(x / 2.5, (y + 3.45) / 0.95) < 1) & (z > 9)
    top = beard_top(x, style.get("line"))
    fade = style.get("fade", 0)  # cm over which it thins out on the cheek
    d = _step(top - y, -0.25 - fade * 0.4, 0.5 + fade) * _step(lips, 0.16, 0.32) * (~mouth)
    d = d * _step(z, 1.4, 2.4) * _step(y + 0.15 * z, -10.6, -8.2)
    philtrum = 1 + style.get("moustache", 0) * _step(y, -3.4, -2.7) * _step(x, 3.0, 2.2) - 0.6 * np.exp(-(x / 0.35) ** 2) * (y > -2.6)
    under_lip = 1 - style.get("under_lip_gap", 0) * _step(x, 0.7, 1.2) * _step(x, 2.6, 2.0) * _step(y, -5.6, -5.0) * (y < -4.2)
    neck = 1 - style.get("neck_gap", 0) * _step(z + 0.55 * y, 4.2, 2.0) * _step(y, -6.8, -8.0)
    return d * philtrum * under_lip * neck


def beard(head, style, rng, photo_density=None):
    dens0 = lambda p: beard_zone(p, style)
    dens = dens0 if photo_density is None else (lambda p: dens0(p) * photo_density(p))
    n = style["cards"]
    root, nor, q = head.roots(dens, n, rng)
    x, y, z = q[:, 0], q[:, 1], q[:, 2]

    def comb(p, nn):
        ax = np.abs(p[:, 0:1])
        lip = _step(p[:, 1:2], -3.6, -2.6) * _step(ax, 3.4, 2.6)
        chin = _step(ax, 3.6, 1.8) * (1 - lip)
        sgn = np.sign(p[:, 0:1])
        d = np.concatenate([sgn * 0.75 * lip - sgn * 0.12 * (1 - lip), -np.ones_like(ax), 0.35 * (1 - lip) + 0.25 * chin], 1)
        return _unit(d - nn * (d * nn).sum(1, keepdims=True))

    ax = np.abs(x)
    lip = _step(y, -3.7, -2.7) * _step(ax, 3.4, 2.6)
    chin = _step(ax, 3.8, 1.5) * (1 - lip) * _step(y, -4.6, -5.4)
    neck = _step(y, -7.2, -8.4) * _step(z, 9.5, 8)
    L = style["length"]
    ln = L["cheek"] * (1 - lip) * (1 - chin) + L["lip"] * lip + L["chin"] * chin
    ln = (ln * (1 - neck) + L["neck"] * neck) * np.exp(rng.normal(0, 0.22, len(q)))
    d = np.clip(dens(q), 0, 1)
    ln = ln * (0.55 + 0.45 * np.minimum(d, 1))
    lift = rng.uniform(0.35, 0.95, len(q)) * (1 - 0.45 * lip)
    s = grow(head, root, nor, comb, ln, lift, np.full(len(q), 0.42) * (0.5 + chin), rng, steps=3 if ln.max() > 1 else 2, gravity=0.15,
             messy=style["messy"], stiff=0.7, seed=23)
    kind = np.where(rng.random(len(q)) < 0.25 + 0.45 * d, rng.integers(5, 7, len(q)), 7)
    # only long hair hangs together in tufts
    kind = np.where((rng.random(len(q)) < 0.35 * d) & (chin + lip > 0.4) & (ln > 0.7), rng.integers(3, 5, len(q)), kind)
    # beard hair is thicker than that on the head
    wid = np.where(kind == 7, 0.045, np.where(kind < 5, 0.24, np.clip(ln * 0.3, 0.1, 0.26))) * rng.uniform(0.8, 1.25, len(q))
    c = tint(len(q), style["colors"], rng, 0.2)
    if "chin_colors" in style:
        c2 = tint(len(q), style["chin_colors"], rng, 0.2)
        k = (np.maximum(chin, lip) * rng.uniform(0.2, 1.0, len(q)))[:, None]
        c = c * (1 - k) + c2 * k
    return cards(head, s, wid, kind, c * 0.75, c * 1.2, rng, 0.8)


def brows(head, style, rng):
    line = np.array(style.get("line") or brow_line().tolist())
    parts = []
    for side in (-1, 1):
        def along(p):
            """0 at the outer end, 1 at the inner."""
            return np.clip((line[0, 0] - np.abs(p[:, 0])) / (line[0, 0] - line[-1, 0]), 0, 1)

        def dens(p, side=side):
            u = along(p)
            half = style["thick"] * (0.40 + 0.70 * _step(u, 0.0, 0.5) - 0.15 * _step(u, 0.85, 1.0))
            return _step(brow_dist(p, line.tolist()), half * 1.8, half * 0.0) ** 1.2 * (0.35 + 0.65 * _step(u, 0.0, 0.45)) * (p[:, 0] * side > 0.7)

        root, nor, q = head.roots(dens, style["cards"], rng)
        u = along(q)

        def middle(p):
            """Height of the brow's middle line on his own head, beside the point."""
            i = near.query(np.abs(p[:, 0:1]))[1]
            return own[i, 1]

        own = root[np.argsort(np.abs(root[:, 0]))]
        own = np.c_[np.abs(own[:, 0]), np.convolve(np.pad(own[:, 1], 20, mode="edge"), np.ones(41) / 41, "valid")]
        near = cKDTree(own[:, :1])

        def comb(p, n, side=side):
            x = np.abs(p[:, 0:1])
            k = _step(x, line[-1, 0] + 0.1, line[-1, 0] + 1.5)
            above = np.clip((p[:, 1:2] - middle(p)[:, None]) / 0.35, -1, 1)
            d = np.concatenate([side * (0.35 + 0.65 * k), 0.85 * (1 - k) + (0.12 - 0.42 * above) * k, 0 * k], 1)
            return _unit(d - n * (d * n).sum(1, keepdims=True))

        ln = style["length"] * (0.6 + 0.5 * _step(u, 0, 0.5)) * np.exp(rng.normal(0, 0.18, len(q)))
        st = grow(head, root, nor, comb, ln, rng.uniform(0.1, 0.4, len(q)), np.full(len(q), 0.12), rng, steps=4,
                  gravity=0.0, messy=0.16, stiff=0.6, seed=31)
        kind = np.where(rng.random(len(q)) < 0.4, rng.integers(5, 7, len(q)), 7)
        c = tint(len(q), style["colors"], rng, 0.18)
        parts.append(cards(head, st, np.where(kind == 7, 0.036, 0.17), kind, c * 0.8, c * 1.1, rng, 0.5))
    return join(parts)


def lashes(head, style, rng):
    from .eyes import lid_ring
    v = head.v
    parts = []
    for side in "rl":
        ring = lid_ring(side)
        up, lo = v[ring[:20]], v[np.r_[ring[0], ring[20:], ring[19]]]
        mid = v[ring].mean(0)
        for line, n, ln, rise in ((up, 95, 0.85, 1.0), (lo, 55, 0.5, -0.8)):
            s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            u = np.sort(rng.uniform(0.03, 0.90, n))
            p = np.stack([np.interp(u * s[-1], s, line[:, i]) for i in range(3)], 1)
            fan = (p[:, 0:1] - mid[0]) * 0.35
            out = _unit(np.c_[fan, np.full((n, 1), 0.10 * rise), np.full((n, 1), 1.0)] + rng.normal(0, 0.10, (n, 3)))
            t = np.linspace(0, 1, 5)[None, :, None]
            size = (ln * (0.55 + 0.45 * np.sin(np.pi * np.clip(u, 0, 1))) * rng.uniform(0.75, 1.1, n))[:, None, None]
            st = p[:, None] + size * (out[:, None] * t * 0.9 + np.array([0, 0.75 * rise, -0.1]) * t ** 2 * 0.75)
            c = np.tile(np.float64(style["colors"][0]), (n, 1)) * np.exp(rng.normal(0, 0.15, (n, 1)))
            parts.append(cards(head, st, np.full(n, 0.034), np.full(n, 7), c, c * 1.5, rng, 0.3))
    return join(parts)


def bare_skin(p, hair_style, brow_style, beard_style):
    """Skin where nothing grows and nothing else has a colour of its own: not lids, lips or nostrils."""
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    lids = np.hypot((x - 3.1) / 2.0, (y - 3.4) / 1.1) < 1
    nostrils = (x < 1.8) & (y < -0.6) & (y > -2.2)
    near_brow = brow_dist(p, brow_style.get("line")) < 1.1
    return (beard_zone(p, beard_style) < 0.01) & (hairline(p, hair_style) < 0.01) & (z > 2) & (y > -3) & ~lids & ~nostrils & ~near_brow
