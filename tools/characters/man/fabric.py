"""Cloth sheets: colour, relief and wear laid out along the threads. All made here from numbers."""
import cv2
import numpy as np

from .raster import interp, raster
from .skin import normal_map, pad, to_linear


def pack(piece, size, margin=1.2):
    """Place the islands (centimetres) on one square sheet. Returns uv per corner 0..1 (v down) and px per cm."""
    ids = np.unique(piece.part)
    box = {i: (piece.uv[piece.part == i].reshape(-1, 2).min(0), piece.uv[piece.part == i].reshape(-1, 2).max(0)) for i in ids}
    order = sorted(ids, key=lambda i: -(box[i][1] - box[i][0])[1])
    area = sum(np.prod(box[i][1] - box[i][0] + 2 * margin) for i in ids)
    side = np.sqrt(area)
    while True:
        x = y = row = 0.0
        at, ok = {}, True
        for i in order:
            w, h = box[i][1] - box[i][0] + 2 * margin
            if w > side:
                ok = False
                break
            if x + w > side:
                x, y, row = 0.0, y + row, 0.0
            at[i] = np.array([x, y]) + margin - box[i][0]
            x, row = x + w, max(row, h)
        if ok and y + row <= side:
            break
        side *= 1.02
    move = np.stack([at[i] for i in piece.part])
    return (piece.uv + move[:, None]) / side, size / side


def _fbm(shape, px, rng, scales, gains):
    out = np.zeros(shape, np.float32)
    for s, g in zip(scales, gains):
        r = s * px
        k = max(int(r / 4), 1)
        n = rng.normal(size=(shape[0] // k + 2, shape[1] // k + 2)).astype(np.float32)
        n = cv2.GaussianBlur(n, (0, 0), max(r / k, 0.5))
        n = cv2.resize(n, (shape[1], shape[0]), interpolation=cv2.INTER_CUBIC)
        out += g * n / n.std()
    return out


def _lines(x, period, width, soft):
    """Antialiased stripes: 1 inside a band of `width` at every period."""
    d = np.abs((x / period + 0.5) % 1 - 0.5) * period
    return np.clip((width / 2 - d) / soft + 0.5, 0, 1)


def sheets(piece, cfg, size, ao, body_y, seed=0):
    """cfg: see the recipe. ao: 0..1 per vertex. body_y: height over the ground per vertex, for dirt.
    Returns uv, dict(color linear, normal, orm)."""
    rng = np.random.default_rng(seed)
    uv, px = pack(piece, size)
    q = piece.q
    f = np.concatenate([np.stack([np.arange(len(q)) * 4 + k for k in t], 1) for t in ((0, 1, 2), (0, 2, 3))])
    depth = np.where(piece.inner, 2.0, 1.0)
    P = np.concatenate([uv.reshape(-1, 2) * size, np.repeat(depth, 4)[:, None]], 1)
    ids, _, bary = raster(P, f, (size, size), False)
    mask = ids >= 0
    cv = q.reshape(-1)
    get = lambda a: interp(ids, bary, f, a).astype(np.float32)
    U = get(piece.uv.reshape(-1, 2))
    AO, Y, E = get(ao[cv]), get(body_y[cv]), get(np.minimum(piece.edge, 6)[cv])
    nrm = piece.normals()
    # how much a place sticks out: folds and seams wear pale there
    from .refine import laplacian
    tri = np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    L = laplacian(tri, len(piece.p))
    curv = ((L @ piece.p) * nrm).sum(1)
    curv = np.clip(curv / max(np.percentile(np.abs(curv), 95), 1e-6), -1, 1)
    wear = get(curv[cv])

    soft = 1.4 / px
    base = to_linear(np.float32(cfg["color"]) / 255)
    col = np.ones((size, size, 3), np.float32) * base
    if "check" in cfg:
        c = cfg["check"]
        pale, line = (to_linear(np.float32(c[k]) / 255) for k in ("pale", "line"))
        per, wide = c["period"], c["gap"]
        a, b = _lines(U[..., 0], per, wide, soft), _lines(U[..., 1], per, wide, soft)
        k = 0.5 * (a + b)[..., None]
        col = col * (1 - k) + pale * k
        l1, l2 = _lines(U[..., 0] + per * 0.32, per, 0.05, soft), _lines(U[..., 1] + per * 0.32, per, 0.05, soft)
        k = (0.5 * (l1 + l2))[..., None] * 0.6
        col = col * (1 - k) + line * k
    # single threads thicker or paler than their neighbours, along both ways of the weave
    slub = np.zeros((size, size), np.float32)
    for ax in (0, 1):
        n = rng.normal(size=(1, 4096)).astype(np.float32)
        coord = np.float32((U[..., ax] * 14) % 4090)
        other = np.float32(np.zeros_like(coord))
        slub += cv2.remap(n, coord, other, cv2.INTER_LINEAR)
    slub *= 0.7 + 0.5 * _fbm((size, size), px, rng, [1.2], [1])
    fade = _fbm((size, size), px, rng, [9, 3, 0.8], [0.6, 0.4, 0.25])
    lg = 0.035 * cfg.get("slub", 1.0) * slub + 0.05 * fade + cfg.get("wear", 0) * wear
    if "photo" in cfg:
        # uneven threads of a real cloth, laid along ours. Its own colour and light stay out.
        g = cv2.imread(str(cfg["photo"]), cv2.IMREAD_GRAYSCALE).astype(np.float32)
        n = max(int(cfg.get("photo_cm", 10) * px), 8)
        g = np.log(cv2.resize(g, (n, n), interpolation=cv2.INTER_AREA) + 4)
        g = g - cv2.GaussianBlur(g, (0, 0), 1.2 * px)
        at = [np.float32(n - 1 - np.abs((U[..., k] * px + 0.37 * n * k) % (2 * n) - (n - 1)).clip(0, n - 1)) for k in (0, 1)]
        real = cv2.remap(g, at[0], at[1], cv2.INTER_LINEAR)
        lg = lg + cfg.get("photo_depth", 1.0) * np.clip(real, -0.5, 0.4)
        slub = slub + 2.5 * real / max(float(real.std()), 1e-3)
    edge = np.exp(-(E / 0.25) ** 2)
    lg = lg + cfg.get("wear", 0) * 1.2 * edge * (0.6 + 0.4 * fade)
    col = col * np.exp(lg)[..., None]
    if cfg.get("dirt", 0) > 0:
        tar = np.clip(_fbm((size, size), px, rng, [3.0, 1.0, 0.3], [0.7, 0.5, 0.3]) - 1.0, 0, 1.2)
        thigh = np.exp(-((Y - 60) / 28) ** 2) + 0.5 * np.exp(-((Y - 14) / 8) ** 2)
        brown = to_linear(np.float32(cfg["dirt_color"]) / 255)
        grime = np.clip(cfg["dirt"] * (0.55 * tar * thigh + 0.16 * np.clip(-wear, 0, 1) + 0.22 * np.exp(-((Y - 10) / 7) ** 2) + 0.10 * np.clip(fade, 0, 2)), 0, 0.85)[..., None]
        col = col * (1 - grime) + brown * grime
        # drops of tar
        d = np.zeros((size, size), np.float32)
        for _ in range(int(cfg["dirt"] * 90)):
            cv2.circle(d, (int(rng.integers(size)), int(rng.integers(size))), max(1, int(rng.exponential(0.10) * px)), float(rng.uniform(0.4, 0.95)), -1, cv2.LINE_AA)
        d = (cv2.GaussianBlur(d, (0, 0), 0.03 * px + 0.4) * np.clip(thigh, 0, 1))[..., None]
        col = col * (1 - d) + np.float32([0.018, 0.013, 0.010]) * d

    # relief, in mm: crumples, slubs, seams
    cr = cfg.get("crumple", 1.0)
    ridge = -np.abs(_fbm((size, size), px, rng, [2.6], [1])) * 0.8 - np.abs(_fbm((size, size), px, rng, [1.1], [1])) * 0.35
    h = cr * 0.55 * ridge + 0.03 * slub + cr * 0.08 * _fbm((size, size), px, rng, [0.35], [1])
    for at in cfg.get("stitch", [0.35, 2.2]):
        dash = np.clip(np.sin((U[..., 0] + U[..., 1]) * 2 * np.pi / 0.32) * 2, -0.4, 1)
        line = np.exp(-((E - at) / 0.07) ** 2)
        pucker = np.exp(-((E - at) / 0.35) ** 2) * _fbm((size, size), px, rng, [0.45], [1])
        h = h - 0.35 * line * (0.5 + 0.5 * dash) + 0.18 * pucker
    h = cv2.GaussianBlur(h.astype(np.float32), (0, 0), 0.7)
    mm = px / 10
    normal = normal_map(h, mm, mask)
    rough = np.clip(cfg["rough"] + 0.05 * fade, 0.05, 1)
    orm = np.stack([np.clip(AO, 0, 1), rough, np.zeros_like(rough)], -1)
    return uv, dict(sheet_cm=size / px, color=pad(np.clip(col, 0, 1), mask), normal=np.float32(normal), orm=pad(np.float32(orm), mask))
