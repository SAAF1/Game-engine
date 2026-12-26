"""Skin colour: take the light out of the photos, lay them on the head's own sheet, and fill what hair hides."""
import cv2
import numpy as np

from . import ict
from .raster import interp, raster
from .refine import _visible


def to_linear(c):
    c = np.asarray(c, np.float32)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0, None)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


class Sheet:
    """One UV tile of the skin: for every texel, which triangle and where in it."""

    def __init__(self, tile, size):
        m = ict.load()
        f, u = m["faces"], m["fuv"]
        keep = f.max(1) < ict.SKIN
        t = np.floor(np.array([m["uv"][q[q >= 0]].mean(0)[0] for q in u[keep]])).astype(int) == tile
        f, u = f[keep][t], u[keep][t]
        self.tri, self.tuv = ict.triangles(f), ict.triangles(u)
        uv = m["uv"] - [tile, 0]
        p = np.stack([uv[:, 0] * size, (1 - uv[:, 1]) * size, np.ones(len(uv))], 1)
        self.size = size
        self.ids, _, self.bary = raster(p, self.tuv, (size, size), False)
        self.mask = self.ids >= 0

    def bake(self, attr):
        return interp(self.ids, self.bary, self.tri, attr)


def ambient(v, tri, n, rays=48, reach=6.0):
    """How much sky each vertex sees, 0..1, cosine weighted."""
    import bpy  # noqa: F401  (brings mathutils)
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    bvh = BVHTree.FromPolygons(v.tolist(), tri.tolist())
    rng = np.random.default_rng(0)
    u = (np.arange(rays) + 0.5) / rays
    ph = np.arange(rays) * 2.399963
    d = np.stack([np.sqrt(u) * np.cos(ph), np.sqrt(u) * np.sin(ph), np.sqrt(1 - u)], 1)
    out = np.zeros(len(v))
    n = np.nan_to_num(n) + 1e-6
    for i in range(len(v)):
        a = np.cross(n[i], [0.31, 0.95, 0.07])
        a /= np.linalg.norm(a)
        b = np.cross(n[i], a)
        c, s = np.cos(rng.uniform(0, 6.28)), np.sin(rng.uniform(0, 6.28))
        w = d @ np.stack([a, b, n[i]])
        o = Vector(v[i] + n[i] * 0.03)
        out[i] = sum(bvh.ray_cast(o, Vector(q), reach)[0] is None for q in w) / rays
    return out


def _sh(n):
    x, y, z = n[..., 0], n[..., 1], n[..., 2]
    return np.stack([np.ones_like(x), x, y, z, x * y, y * z, x * z, x * x - y * y, 3 * z * z - 1], -1)


def delight(view, cam, v, tri, n, ao, hair):
    """Fit soft light (second order harmonics times sky visibility) on the bare skin, per channel, and
    divide it out. Returns the photo as linear reflectance with the light gone."""
    lin = to_linear(view.rgb / 255.0)
    ids, _, bary = raster(cam.project(v), tri, cam.size)
    nn = interp(ids, bary, tri, n @ cam.R.T)
    nn /= np.maximum(np.linalg.norm(nn, axis=-1, keepdims=True), 1e-6)
    a = interp(ids, bary, tri, ao, 1)
    hh = interp(ids, bary, tri, hair, 1)
    B = _sh(nn)
    X = np.concatenate([B, np.log(np.clip(a, 0.4, 1))[..., None]], -1)
    use = (ids >= 0) & (hh < 0.25) & (nn[..., 2] > 0.2)
    out = lin.copy()
    lum = np.log(np.maximum(lin @ [0.3, 0.5, 0.2], 1e-3)).astype(np.float64)
    x, y = X[use], lum[use]
    w = np.ones(len(y))
    R = np.diag([0] + [20.0] * 8 + [2.0]) * len(y) / 2000
    prior = np.zeros(10)
    prior[9] = 0.5
    for _ in range(8):
        c = np.linalg.solve((x * w[:, None]).T @ x + R, (x * w[:, None]).T @ y + R @ prior)
        r = y - x @ c
        w = 1 / (1 + (r / 0.12) ** 2)
    c[9] = np.clip(c[9], 0, 0.9)
    shade = X @ c
    ref = np.median(y)
    gain = np.where(ids >= 0, np.exp(np.clip(ref - shade, -1.2, 1.2)), 1.0)
    return (out * gain[..., None]).astype(np.float32), c


def lay(sheet, views, images, cams, v, n, sharp=6.0):
    """Every view on the sheet: colour and trust."""
    tri_all = ict.triangles(ict.load()["faces"])
    tri_all = tri_all[tri_all.max(1) < ict.VERTS["tear_l"][0]]
    vis_v = np.zeros((len(v),))
    layers = []
    pos = sheet.bake(v)
    nor = sheet.bake(n)
    for view, img, cam in zip(views, images, cams):
        d_ids, depth, _ = raster(cam.project(v), tri_all, cam.size)
        p = cam.project(pos.reshape(-1, 3)).reshape(pos.shape)
        x, y = np.float32(p[..., 0] - 0.5), np.float32(p[..., 1] - 0.5)
        col = cv2.remap(img, x, y, cv2.INTER_CUBIC, borderMode=cv2.BORDER_REFLECT)
        dep = cv2.remap(np.where(np.isfinite(depth), depth, 1e4).astype(np.float32), x, y, cv2.INTER_NEAREST)
        to = cam.centre - pos
        cos = (nor * to).sum(-1) / np.linalg.norm(to, axis=-1) / np.maximum(np.linalg.norm(nor, axis=-1), 1e-6)
        inside = (x > 2) & (y > 2) & (x < cam.size[0] - 3) & (y < cam.size[1] - 3)
        seen = (np.abs(dep - p[..., 2]) < 0.25) & inside & sheet.mask
        far = cv2.distanceTransform(seen.astype(np.uint8), cv2.DIST_L2, 5) / sheet.size
        layers.append((col, (np.clip(cos, 0, 1) ** sharp * np.clip(far / 0.012, 0, 1)).astype(np.float32)))
    return layers


def _pyr(img, n):
    out = []
    for _ in range(n):
        d = cv2.pyrDown(img)
        out.append(img - cv2.pyrUp(d, dstsize=(img.shape[1], img.shape[0])))
        img = d
    return out + [img]


def align(col, w, ref, wr):
    """Shift one layer by small, smooth amounts so its marks land on the reference's."""
    s = 1024 / col.shape[0]
    small = lambda a: cv2.resize(a, None, fx=s, fy=s, interpolation=cv2.INTER_AREA)
    g = lambda a: (np.clip(to_srgb(small(a)[..., 1] * 1.3), 0, 1) * 255).astype(np.uint8)
    both = np.minimum(small(w), small(wr))
    A, B = g(ref), g(col)
    ok = both > 0.02
    A = np.where(ok, A, 128).astype(np.uint8)
    B = np.where(ok, B, 128).astype(np.uint8)
    dis = cv2.DISOpticalFlow_create(cv2.DISOPTICAL_FLOW_PRESET_MEDIUM)
    dis.setPatchSize(16)
    dis.setFinestScale(1)
    fl = dis.calc(A, B, None)
    m = (both * (np.linalg.norm(fl, axis=-1) < 14)).astype(np.float32)
    k = (0, 0)
    num = cv2.GaussianBlur(fl * m[..., None], k, 14)
    den = cv2.GaussianBlur(m, k, 14)
    fl = num / (den[..., None] + 0.02)
    fl = cv2.resize(fl, (col.shape[1], col.shape[0])) / s
    yy, xx = np.mgrid[0:col.shape[0], 0:col.shape[1]].astype(np.float32)
    mp = (xx + fl[..., 0], yy + fl[..., 1])
    return cv2.remap(col, *mp, cv2.INTER_CUBIC), cv2.remap(w, *mp, cv2.INTER_LINEAR)


def blend(layers, order, bands=7):
    """Multi-band blend, best view first. Returns linear colour and total trust."""
    ref, wr = layers[order[0]]
    done = [(ref, wr)]
    acc, aw = ref * wr[..., None], wr.copy()
    for k in order[1:]:
        c, w = align(*layers[k], acc / np.maximum(aw, 1e-4)[..., None], aw)
        done.append((c, w))
        acc, aw = acc + c * w[..., None], aw + w
    W = np.stack([w for _, w in done])
    hard = (W == W.max(0)) & (W > 0.01)
    # fill what a layer can't see with the blurry mean, so pyramids don't ring at its edge
    mean = acc / np.maximum(aw, 1e-4)[..., None]
    out = None
    for (c, w), h in zip(done, hard):
        c = np.where((w > 0.01)[..., None], c, mean).astype(np.float32)
        L = _pyr(np.log(np.clip(c, 0.004, 2)), bands)
        G = [h.astype(np.float32)]
        for _ in range(bands):
            G.append(cv2.pyrDown(G[-1]))
        part = [(l * g[..., None], g) for l, g in zip(L, G)]
        out = part if out is None else [(a + b, x + y) for (a, x), (b, y) in zip(out, part)]
    img = None
    for l, g in reversed(out):
        l = l / np.maximum(g, 1e-3)[..., None]
        img = l if img is None else cv2.pyrUp(img, dstsize=(l.shape[1], l.shape[0])) + l
    return np.exp(img), aw


LM68 = [1225, 1888, 1052, 367, 1719, 1722, 2199, 1447, 966, 3661, 4390, 3927, 3924, 2608, 3272, 4088, 3443, 268, 493,
        1914, 2044, 1401, 3615, 4240, 4114, 2734, 2509]
NOSE_BASE, TRAGUS = 2189, 7069  # vertices of the ICT head
LIPS = [5708, 5695, 2081, 0, 4275, 6200, 6213, 6346, 6461, 5518, 5957, 5841]


def _seg_dist(p, poly, scale=(1, 1, 1)):
    p, poly = p * scale, poly * np.asarray(scale)
    best = np.full(p.shape[:-1], 1e9)
    for a, b in zip(poly[:-1], poly[1:]):
        ab = b - a
        t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
        best = np.minimum(best, np.linalg.norm(p - a - t[..., None] * ab, axis=-1))
    return best


def _step(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def brow_line():
    """The brow on the neutral head, outer end to inner end, sideways and up: ICT-FaceKit's five brow landmarks."""
    return np.abs(ict.load()["neutral"][LM68[17:22]])[:, :2]


def brow_dist(p, line=None):
    q = np.stack([np.abs(p[..., 0]), p[..., 1]], -1)
    return np.where(p[..., 2] > 4, _seg_dist(q, brow_line() if line is None else np.array(line, float), (1, 1)), 99)


def beard_top(x, line=None):
    """Upper edge of the beard on the neutral head: height at each distance from the middle. By default it runs from
    the base of the nose, over the mouth's corner, slack across the cheek, to the front of the ear. A recipe
    may give its man's own line as [sideways, up] pairs."""
    if line is None:
        m = ict.load()["neutral"]
        nose, corner, ear = m[NOSE_BASE][1], np.abs(m[LIPS[0]]), np.abs(m[TRAGUS])
        mouth = m[LIPS[0]][1]
        line = [[0, nose], [corner[0] - 1, nose - 0.3], [corner[0], mouth + 1],
                [(corner[0] + ear[0]) / 2, (mouth + 1 + ear[1]) / 2 - 1], [ear[0], ear[1]], [ear[0] + 1, ear[1] + 1]]
    line = np.array(line, float)
    return np.interp(x, line[:, 0], line[:, 1])


def zones(sheet, brow_line=None, beard_line=None):
    """Where hair can grow, in the neutral head's own space, so the same for every man:
    brow, beard and scalp, 0..1 per texel; plus lips and eye surroundings to leave alone."""
    v0 = ict.load()["neutral"]
    p = sheet.bake(v0)
    x, y, z = np.abs(p[..., 0]), p[..., 1], p[..., 2]
    brow = brow_dist(p, brow_line)
    lips = _seg_dist(p, v0[LIPS + LIPS[:1]])
    inside = (x < 2.4) & (y < -2.6) & (y > -4.2) & (z > 9.4) & (np.hypot(x / 2.5, (y + 3.45) / 0.9) < 1)
    lips = np.where(inside, 0, lips)
    top = beard_top(x, beard_line) + 0.4  # single hairs grow above the edge
    ear = _step(np.hypot((y - 1.0) / 3.2, (z - 0.2) / 2.2), 0.95, 1.15)
    beard = _step(top - y, -0.35, 0.3) * _step(y, -12.5, -10.5) * _step(z, -1.5, 0.5) * _step(lips, 0.1, 0.25) * ear
    side = _step(z, 5.4, 3.0) * _step(y, -1.0, 1.5)
    scalp = np.maximum(_step(y, 7.6, 9.0), side * ear * _step(x, 5.0, 5.8))
    scalp = np.maximum(scalp, _step(z, -1.0, -2.2) * _step(y, -6.5, -4.5)) * ear
    m = sheet.mask
    return {"brow": _step(brow, 0.95, 0.65) * m, "beard": beard * m, "scalp": scalp * m, "lips": _step(lips, 0.2, 0.05) * m}


def hair_mask(sheet, color, trust, z, mm, sign):
    """Texels where the photo shows hair instead of skin. mm: texels per millimetre. sign: from "no" to "surely",
    against the man's own cheek: how busy the picture is where hair may grow at all (stubble) and elsewhere
    (busy), how much less red, how much darker. Depends on the photos, so the recipe says."""
    log = np.log(np.maximum(color @ np.float32([0.3, 0.5, 0.2]), 1e-3)).astype(np.float32)
    hi = log - cv2.GaussianBlur(log, (0, 0), 1.2 * mm)
    busy = np.sqrt(cv2.GaussianBlur(hi * hi, (0, 0), 1.5 * mm))
    pos = sheet.bake(ict.load()["neutral"])
    cheek = (np.abs(pos[..., 1] - 0.5) < 1.2) & (np.abs(np.abs(pos[..., 0]) - 4.2) < 1.2) & (trust > 0.05) & sheet.mask
    base = np.median(busy[cheek])
    redness = np.log(np.maximum(color[..., 0], 1e-3) / np.maximum(color[..., 1], 1e-3))
    red0 = np.median(redness[cheek])
    lum0 = np.median(log[cheek])
    red = cv2.GaussianBlur(redness.astype(np.float32), (0, 0), 0.7 * mm)
    lum = cv2.GaussianBlur(log, (0, 0), 0.7 * mm)
    hairy = np.maximum(_step(busy / base, *sign["busy"]), np.maximum(_step(red0 - red, *sign["red"]), _step(lum0 - lum, *sign["dark"])))
    x, y = np.abs(pos[..., 0]), pos[..., 1]
    upper = np.maximum(_step(y, 5.0, 6.0), _step(x, 5.2, 5.8) * _step(y, 1.6, 2.4))
    m = np.maximum.reduce([z["beard"] * _step(busy / base, *sign["stubble"]), z["brow"], z["scalp"], upper * hairy])
    m = np.maximum(m, (trust < 0.02) * 1.0)
    k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (int(3 * mm) | 1,) * 2)
    m = cv2.dilate((m > 0.35).astype(np.uint8), k)
    # small islands of "skin" between hairs aren't skin
    n, lab, st, _ = cv2.connectedComponentsWithStats((1 - m) * sheet.mask.astype(np.uint8))
    small = st[:, 4] < 250 * mm * mm
    small[0] = False
    m[small[lab]] = 1
    m[z["lips"] > 0.5] = trust[z["lips"] > 0.5] < 0.02
    return m.astype(bool) & sheet.mask


def membrane(img, hole, valid):
    """Smoothest colour through the holes, from their edges, on a pyramid."""
    known = (valid & ~hole).astype(np.float32)
    a, w = [img * known[..., None]], [known]
    while min(a[-1].shape[:2]) > 8:
        a.append(cv2.pyrDown(a[-1]))
        w.append(cv2.pyrDown(w[-1]))
    out = a[-1] / np.maximum(w[-1], 1e-6)[..., None]
    for x, ww in zip(a[-2::-1], w[-2::-1]):
        up = cv2.pyrUp(out, dstsize=(x.shape[1], x.shape[0]))
        k = np.clip(ww * 1.0, 0, 1)[..., None]
        out = np.where(k > 0.999, x, x + up * (1 - k))
    return np.where(known[..., None] > 0, img, out)


def by_example(patch, shape, seed=0):
    """Endless texture from one small patch, keeping its contrast (three overlapping random tiles)."""
    rng = np.random.default_rng(seed)
    ph, pw = patch.shape[:2]
    patch = patch - patch.mean((0, 1))
    acc = np.zeros(shape + patch.shape[2:], np.float32)
    ww = np.zeros(shape, np.float32)
    cell = min(ph, pw) // 5
    win = np.hanning(cell * 2 + 2)[1:-1]
    win = np.outer(win, win).astype(np.float32)
    for oy, ox in ((0, 0), (cell, 0), (0, cell), (cell, cell)):
        for y in range(oy - cell, shape[0], 2 * cell):
            for x in range(ox - cell, shape[1], 2 * cell):
                sy, sx = rng.integers(0, ph - 2 * cell + 1), rng.integers(0, pw - 2 * cell + 1)
                p = patch[sy:sy + 2 * cell, sx:sx + 2 * cell]
                if rng.random() < 0.5:
                    p = p[:, ::-1]
                y0, x0, y1, x1 = max(y, 0), max(x, 0), min(y + 2 * cell, shape[0]), min(x + 2 * cell, shape[1])
                if y1 <= y0 or x1 <= x0:
                    continue
                s = (slice(y0 - y, y1 - y), slice(x0 - x, x1 - x))
                q = win[s]
                acc[y0:y1, x0:x1] += p[s] * q[..., None] if patch.ndim == 3 else p[s] * q
                ww[y0:y1, x0:x1] += q * q
    ww = np.sqrt(np.maximum(ww, 1e-6))
    return acc / (ww[..., None] if patch.ndim == 3 else ww)


def mesh_fill(value, known, tri, n):
    """Smoothest values over a mesh that agree with what is known (weights 0..1)."""
    import scipy.sparse as sp
    import scipy.sparse.linalg as spl
    from .refine import laplacian
    L = laplacian(tri, n)
    W = sp.diags(np.asarray(known, float) * 50)
    A = (L.T @ L * 0.3 + L.T @ sp.eye(n) @ L * 0 + sp.diags(np.asarray(L.diagonal())) @ L * 0.5 + W + 1e-7 * sp.eye(n)).tocsc()
    lu = spl.splu(A)
    return np.stack([lu.solve(W @ value[:, k]) for k in range(value.shape[1])], 1)


def sample_vertices(sheet, img, weight):
    """Average of a sheet's texels round each skin vertex, and how much trust there is."""
    num, den = np.zeros((ict.SKIN, img.shape[2])), np.zeros(ict.SKIN)
    m = sheet.mask & (weight > 0)
    t = sheet.tri[sheet.ids[m]]
    for k in range(3):
        w = sheet.bary[m][:, k] * weight[m]
        for c in range(img.shape[2]):
            num[:, c] += np.bincount(t[:, k], w * img[m][:, c], ict.SKIN)
        den += np.bincount(t[:, k], w, ict.SKIN)
    return num / np.maximum(den, 1e-9)[:, None], den


def cheek_patch(log, sheet, ok, mm):
    """The largest clean piece of his own cheek, as detail for places the photos don't show."""
    pos = sheet.bake(ict.load()["neutral"])
    free = cv2.erode(ok.astype(np.uint8), np.ones((3, 3), np.uint8))
    free[(np.abs(pos[..., 0]) < 2.6) | (pos[..., 1] < -1.5) | (pos[..., 1] > 2.2)] = 0
    half = int(11 * mm)
    fit = cv2.boxFilter(free.astype(np.float32), -1, (2 * half, 2 * half), borderType=cv2.BORDER_CONSTANT)
    y, x = np.unravel_index(fit.argmax(), fit.shape)
    hp = log - cv2.GaussianBlur(log, (0, 0), 4 * mm)
    return np.clip(hp[y - half:y + half, x - half:x + half], -0.35, 0.35)


def finish(sheet, color, trust, hole, vertex_log, patch, mm, seed=0):
    """Photo where it shows skin, his own tone and detail everywhere else. Linear colour."""
    log = np.log(np.clip(color, 0.004, 2)).astype(np.float32)
    ok = sheet.mask & (trust > 0.02) & ~hole
    low = sheet.bake(vertex_log).astype(np.float32)
    rest = membrane((log - low) * ok[..., None], ~ok, sheet.mask)
    own = by_example(patch, log.shape[:2], seed)
    edge = np.clip(cv2.GaussianBlur((~ok).astype(np.float32), (0, 0), 0.6 * mm), 0, 1)[..., None]
    fade = np.clip(cv2.distanceTransform((~ok).astype(np.uint8), cv2.DIST_L2, 5) / (12 * mm), 0, 1)[..., None]
    fill = low + cv2.GaussianBlur(rest, (0, 0), 1.0 * mm) * (1 - fade)
    out = np.where(ok[..., None], log, fill) * (1 - edge) + fill * edge + own * edge
    return pad(np.exp(out), sheet.mask)


def pad(img, mask, times=6):
    """Bleed colour past the islands' edges, so filtering and mipmaps don't pick up what lies between."""
    m = mask.astype(np.float32)
    low, w = (img * m[..., None]).astype(np.float32), m
    pyr = [(low, w)]
    while min(low.shape[:2]) > 4:
        low, w = cv2.pyrDown(low), cv2.pyrDown(w)
        pyr.append((low, w))
    out = pyr[-1][0] / np.maximum(pyr[-1][1], 1e-6)[..., None]
    for low, w in pyr[-2::-1]:
        up = cv2.pyrUp(out, dstsize=(low.shape[1], low.shape[0]))
        k = np.clip(w * 4, 0, 1)[..., None]
        out = low / np.maximum(w, 1e-6)[..., None] * k + up * (1 - k)
    return np.where(mask[..., None], img, out).astype(np.float32)


def relief(log, mm, strength=1.0):
    """Height in mm from how dark small marks are: pores and lines are dark because they are deep."""
    g = (log @ np.float32([0.3, 0.55, 0.15])).astype(np.float32)
    b = lambda s: cv2.GaussianBlur(g, (0, 0), max(s * mm, 0.3))
    fine, mid = np.clip(b(0.05) - b(0.5), -0.3, 0.3), np.clip(b(0.35) - b(1.6), -0.3, 0.3)
    return (0.16 * fine + 0.30 * mid) * strength


def normal_map(height, mm, mask=None):
    """Height in mm on a grid of mm texels per millimetre -> tangent space normals, green up, 0..1."""
    gx = cv2.Sobel(height, cv2.CV_32F, 1, 0, ksize=3, scale=1 / 8) * mm
    gy = cv2.Sobel(height, cv2.CV_32F, 0, 1, ksize=3, scale=1 / 8) * mm
    n = np.stack([-gx, gy, np.ones_like(gx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    if mask is not None:
        n[~mask] = [0, 0, 1]
    return n * 0.5 + 0.5


def load_photo(path):
    return cv2.cvtColor(cv2.imread(str(path)), cv2.COLOR_BGR2RGB)


def camera_of(told, size):
    """The camera of one of our own renders, as written beside it: Blender's axes and metres, he faces +X."""
    from .raster import Camera
    m = np.array(told["matrix"], float)
    axes = np.array([[0, 1, 0], [0, 0, 1], [1, 0, 0]], float)  # -> his left, up, ahead
    turn = m[:3, :3].T @ axes.T
    return Camera(cv2.Rodrigues(turn)[0].ravel(), -turn @ (axes @ m[:3, 3] * 100), told["lens"] / told["sensor"] * size, (size, size))


def same_tone(images, cams, v, tri):
    """Brings later views to the first one's colour, by the points both see."""
    n = ict.normals(v, tri)[: ict.SKIN]
    seen, col = [], []
    for img, cam in zip(images, cams):
        p = cam.project(v[: ict.SKIN])
        to = cam.centre - v[: ict.SKIN]
        cos = (n * to).sum(1) / np.linalg.norm(to, axis=1)
        soft = cv2.GaussianBlur(img, (0, 0), 6)
        c = cv2.remap(soft, np.float32(p[:, 0]), np.float32(p[:, 1]), cv2.INTER_LINEAR)
        w, h = cam.size
        seen.append((cos > 0.45) & (p[:, 0] > 0.04 * w) & (p[:, 0] < 0.96 * w) & (p[:, 1] > 0.04 * h) & (p[:, 1] < 0.96 * h))
        col.append(np.log(np.clip(c.reshape(-1, 3), 0.004, 2)))
    out, tone, have = [images[0]], col[0].copy(), seen[0].copy()
    for img, c, s in zip(images[1:], col[1:], seen[1:]):
        both = s & have
        gain = np.median((tone - c)[both], 0) if both.sum() > 50 else np.zeros(3)
        out.append((img * np.exp(gain)).astype(np.float32))
        new = s & ~have
        tone[new] = c[new] + gain
        have |= s
    return out


def over(under, color, trust, sheet, mm):
    """The photos where they show him. Elsewhere what was painted, moved to the photos' tone. Log colour."""
    log = np.log(np.clip(color, 0.004, 2)).astype(np.float32)
    known = sheet.mask & (trust > 0.05)
    low = lambda a: cv2.GaussianBlur(a.astype(np.float32), (0, 0), 6 * mm)
    k = low(known.astype(np.float32))[..., None]
    shift = low((log - under) * known[..., None]) / np.maximum(k, 1e-3)
    far = np.median((log - under)[known], 0) if known.any() else 0
    rest = under + np.where(k > 0.02, shift, far)
    w = cv2.GaussianBlur(np.clip((trust - 0.03) / 0.12, 0, 1).astype(np.float32) * sheet.mask, (0, 0), 0.8 * mm)[..., None]
    w = np.minimum(w, (trust > 0.01)[..., None])
    # the image AI likes its pores darker than skin has them, most of all on the forehead
    v0 = sheet.bake(ict.load()["neutral"])
    most = (0.34 - 0.18 * _step(v0[..., 1], 4.5, 6.0))[..., None].astype(np.float32)
    soft = cv2.GaussianBlur(log, (0, 0), 0.5 * mm)
    log = soft + np.where(log < soft, -most * np.tanh((soft - log) / most), log - soft)
    return (log * w + rest * (1 - w)).astype(np.float32)


def pits(log, mm, sheet, depth, seed=0):
    """Height in mm. A photo in even light tells where pores and fine lines are, not how deep. Small dark dots
    and thin dark lines give the places; the depth is a rule. Freckles are wider than pores, and stay flat."""
    g = (log @ np.float32([0.3, 0.55, 0.15])).astype(np.float32)
    b = lambda a, s: cv2.GaussianBlur(a, (0, 0), max(s * mm, 0.45))
    dot = np.clip(b(g, 0.38) - b(g, 0.12), 0, None)
    spread = np.sqrt(b(dot ** 2, 4)) + 1e-4
    place = np.clip(dot / spread - 1.0, 0, 1.6) / 1.6
    rng = np.random.default_rng(seed)
    pos = sheet.bake(ict.load()["neutral"])
    x, y, z = np.abs(pos[..., 0]), pos[..., 1], pos[..., 2]
    # widest on the nose and the cheeks beside it, finest on temples, lids and neck
    region = 0.45 + 0.75 * np.exp(-(x / 3.6) ** 2 - ((y - 0.2) / 2.8) ** 2) * (z > 6) + 0.2 * np.exp(-(x / 4) ** 2 - ((y - 6.5) / 2) ** 2)
    grain = b(rng.normal(size=g.shape).astype(np.float32), 0.16)
    grain = np.clip(grain / grain.std(), -2, 2) * 0.10
    return (-place * depth * region + grain * depth).astype(np.float32)


def pores(shape, mm, seed=0):
    """A made skin surface for men without photos: pores, fine criss-cross lines. Log colour detail."""
    rng = np.random.default_rng(seed)
    h, w = shape
    d = np.zeros(shape, np.float32)
    n = int(h * w / mm ** 2 * 1.6)
    y, x = rng.integers(0, h, n), rng.integers(0, w, n)
    np.add.at(d, (y, x), rng.uniform(0.4, 1.0, n).astype(np.float32))
    p = cv2.GaussianBlur(d, (0, 0), 0.11 * mm)
    p = np.clip(p / p.std(), 0, 5)
    lines = np.zeros(shape, np.float32)
    for a in rng.uniform(0, np.pi, 5):
        k = cv2.getGaborKernel((int(3 * mm) | 1,) * 2, 0.45 * mm, a, 0.8 * mm, 0.25, 0, cv2.CV_32F)
        lines += np.abs(cv2.filter2D(rng.normal(size=shape).astype(np.float32), -1, k / np.abs(k).sum()))
    lines /= lines.std()
    big = cv2.GaussianBlur(rng.normal(size=(h, w, 3)).astype(np.float32), (0, 0), 1.6 * mm)
    big /= big.std()
    g = -0.045 * p - 0.022 * (lines - lines.mean())
    return g[..., None] * np.float32([0.8, 1.1, 1.1]) + big * np.float32([0.018, 0.04, 0.04])


def painted(v0, tone, rng, red=1.0, freckles=0.0):
    """Log colour per vertex for a man without photos, from one tone (linear rgb)."""
    x, y, z = np.abs(v0[:, 0]), v0[:, 1], v0[:, 2]
    blob = lambda cx, cy, cz, r: np.exp(-((x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2) / r ** 2)
    flush = 0.55 * blob(4.3, -0.4, 8.3, 2.2) + 0.8 * blob(0, 0.0, 12.6, 1.6) + 0.6 * blob(8.2, 1, 0, 2.5) + 0.3 * blob(0, -7, 11, 1.8)
    eye = blob(3.1, 2.4, 9.0, 1.2)
    from .eyes import lid_ring
    rim = np.minimum(*(np.linalg.norm(v0[:, None] - v0[None, lid_ring(s)], axis=2).min(1) for s in "rl"))
    rim = _step(rim, 0.16, 0.03)  # the wet edge of the lids is pink and dark
    lips = _step(np.where((x < 2.5) & (np.hypot(x / 2.5, (y + 3.45) / 0.88) < 1.02) & (z > 9), 0, _seg_dist(v0, v0[LIPS + LIPS[:1]])), 0.16, 0.02)
    c = np.tile(np.log(np.float64(tone)), (len(v0), 1))
    c += flush[:, None] * np.array([-0.02, -0.34, -0.30]) * red + eye[:, None] * np.array([-0.14, -0.20, -0.12])
    c += lips[:, None] * np.array([-0.22, -0.72, -0.55]) + rim[:, None] * np.array([-0.30, -0.80, -0.70])
    from .refine import laplacian
    m = ict.load()
    tri = ict.triangles(m["faces"])
    A = -0.8 * laplacian(tri[tri.max(1) < len(v0)], len(v0))
    n = rng.normal(size=(len(v0), 3))
    for _ in range(12):
        n = n + A @ n
    return c + n / n.std() * np.array([0.02, 0.05, 0.05])


def spots(sheet, mm, amount, rng):
    """Freckles and a few moles, log colour."""
    n = int(amount * 2600)
    pos = sheet.bake(ict.load()["neutral"])
    dens = np.clip(1.2 - np.hypot(pos[..., 0] / 7, (pos[..., 1] - 0.5) / 5), 0, 1) * (pos[..., 2] > 3) * sheet.mask
    d = np.zeros(dens.shape, np.float32)
    ys, xs = rng.integers(0, dens.shape[0], n * 3), rng.integers(0, dens.shape[1], n * 3)
    for y, x in zip(ys, xs):
        if rng.random() < dens[y, x]:
            cv2.circle(d, (int(x), int(y)), max(1, int(rng.uniform(0.25, 0.75) * mm)), float(rng.uniform(0.15, 0.6)), -1, cv2.LINE_AA)
    d = cv2.GaussianBlur(d, (0, 0), 0.22 * mm)
    return d[..., None] * np.float32([-0.35, -0.75, -0.9])
