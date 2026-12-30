"""Reads a heap of triangles by slices into the very same `sections` a person would type. 25 lines; no names used."""
import json, numpy as np
S = json.load(open('/tmp/claude-0/s/367913761463/scratchpad/mouldtrial/skin.json')); T = np.array(S['hull'], float).reshape(-1, 3, 3)
def slice_at(z):
    d = T[:, :, 2] - z; m = (d > 0).any(1) & ~(d > 0).all(1); seg = []
    for t, e in zip(T[m], d[m]):
        p = [t[a] + (t[b] - t[a]) * e[a] / (e[a] - e[b]) for a, b in ((0, 1), (1, 2), (2, 0)) if (e[a] > 0) != (e[b] > 0)]; seg.append((p[0][:2], p[1][:2]))
    return np.array(seg)
def outline(z, n=240):                              # furthest hit of rays from the middle of the top
    q = slice_at(z); wide = np.abs(q[..., 0]).max(); top = q[(q[..., 0] > .6 * wide).all(1)][..., 1].max(); o = np.array([0, top - 1e-3]); out = []
    for a in np.linspace(-np.pi / 2 + 1e-3, -1e-3, n):
        D = np.array([np.cos(a), np.sin(a)]); A = q[:, 0] - o; e = q[:, 1] - q[:, 0]; den = D[0] * e[:, 1] - D[1] * e[:, 0]; den[abs(den) < 1e-12] = np.nan
        t = (A[:, 0] * e[:, 1] - A[:, 1] * e[:, 0]) / den; u = (A[:, 0] * D[1] - A[:, 1] * D[0]) / den; ok = (t > 0) & (u >= -1e-9) & (u <= 1 + 1e-9); out.append(np.nanmax(np.where(ok, t, np.nan)) if ok.any() else np.nan)
    t = np.array(out); r = np.array([np.nanmedian(t[max(0, i - 12):i + 13]) for i in range(n)]); bad = ~(abs(t - r) < .12); i = np.arange(n); t[bad] = np.interp(i[bad], i[~bad], t[~bad])
    a = np.linspace(-np.pi / 2 + 1e-3, -1e-3, n); p = o + np.c_[np.cos(a), np.sin(a)] * t[:, None]; p[0, 0] = max(p[0, 0], .02); return p
z0, z1 = T[..., 2].min(), T[..., 2].max(); zs = np.linspace(z0 + .05, z1 - .05, 30); sec = [{'at': round(float(z - zs[0]), 3), 'points': [[round(float(x), 3), round(float(y), 3), round(float(z), 3)] for x, y in outline(z)[::8]]} for z in zs]
r = json.load(open('recipes/ship_rules.json')); r['sheets']['hull']['sections'] = sec; json.dump(r, open('recipes/moulded_ship.json', 'w')); print('sections read', len(sec), 'length', round(z1 - z0, 2))
