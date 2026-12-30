"""One builder, no kind of thing in it. A recipe (JSON) names SHEETS (surfaces) and PARTS in the order they are built.
A part is: rows on a sheet | sticks | lattice | turned | place (another recipe). What comes later gives way to what is
already on the same sheet. A place on a sheet: u in metres along it, v = share 0..1 across it, d = metres in from it."""
import json, math, os, sys, numpy as np
E = 1e-6
A = lambda *x: np.array(x, float)
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)

# ---------------------------------------------------------------- sheets
def evenly(p, n):                                   # n points at even distance along a polyline
    p = np.array(p, float); s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    t = np.linspace(0, s[-1], n); return np.stack([np.interp(t, s, p[:, i]) for i in range(p.shape[1])], 1)
class Sheet:
    """Through a list of curves. Two straight curves make a flat wall, half a hull's sections make a hull."""
    def __init__(s, at, curves, smooth=True, mirror=False, inward=None, ruled='share', M=97):
        s.at = np.array(at, float); s.C = np.stack([evenly(c, M) for c in curves]); s.M = M; s.mirror = mirror; s.ruled = ruled; s.openings = []
        s.at -= s.at[0]; s.L = s.at[-1]; h = np.diff(s.at)[:, None, None]; d = np.diff(s.C, axis=0) / h
        s.flat = not smooth
        if smooth and len(s.at) > 2:                # no overshoot: the smaller slope wins (monotone cubic)
            w = (h[1:] * d[:-1] + h[:-1] * d[1:]) / (h[1:] + h[:-1]); same = d[:-1] * d[1:] > 0
            m = np.where(same, np.sign(w) * np.minimum(abs(w), 3 * np.minimum(abs(d[:-1]), abs(d[1:]))), 0)
            s.T = np.concatenate([(1.5 * d[:1] - .5 * m[:1]), m, (1.5 * d[-1:] - .5 * m[-1:])])
        else: s.T = None; s.D = d
        s.bent = np.abs(s.C[:, 1:-1] - (s.C[:, :1] + (s.C[:, -1:] - s.C[:, :1]) * np.linspace(0, 1, M)[None, 1:-1, None])).max() > 1e-4
        s.closed = abs(s.C[:, 0] - s.C[:, -1]).max() < 1e-6
        s.sign = 1.; u, v = np.meshgrid(np.linspace(.1, .9, 7) * s.L, np.linspace(.1, .9, 7)); u, v = u.ravel(), v.ravel()
        n = s.normal(u, v); p = s.raw(u, v)
        goal = np.tile(A(*inward), (len(p), 1)) if inward else (A(0, 1, 1) * s.C.reshape(-1, 3).mean(0) if mirror else s.C.reshape(-1, 3).mean(0)) - p
        s.sign = 1. if (n * goal).sum() > 0 else -1.
    def raw(s, u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float)); i = np.clip(np.searchsorted(s.at, u, 'right') - 1, 0, len(s.at) - 2)
        h = s.at[i + 1] - s.at[i]; t = (u - s.at[i]) / h; x = np.clip(v, 0, 1) * (s.M - 1); j = np.minimum(x.astype(int), s.M - 2); f = (x - j)[..., None]
        g = lambda X, k: X[k, j] * (1 - f) + X[k, j + 1] * f
        t = t[..., None]; h = h[..., None]
        if s.T is None: return g(s.C, i) * (1 - t) + g(s.C, i + 1) * t
        return g(s.C, i) * (2*t**3 - 3*t**2 + 1) + g(s.C, i + 1) * (3*t**2 - 2*t**3) + h * (g(s.T, i) * (t**3 - 2*t**2 + t) + g(s.T, i + 1) * (t**3 - t**2))
    def normal(s, u, v):
        e, k = max(.002, s.L * .004), .02; u = np.asarray(u, float); v = np.asarray(v, float)
        a = s.raw(np.minimum(u + e, s.L), v) - s.raw(np.maximum(u - e, 0), v); b = s.raw(u, (v + k) % 1.) - s.raw(u, (v - k) % 1.) if s.closed else s.raw(u, np.minimum(v + k, 1)) - s.raw(u, np.maximum(v - k, 0))
        n = np.cross(a, b); n = n * A(1, 1, 0) if getattr(s, 'upright', False) else n; return unit(n) * s.sign      # upright: frames stand across, not square to the skin
    def P(s, u, v, d=0.): return s.raw(u, v) + s.normal(u, v) * np.asarray(d, float)[..., None]
    def G(s, u):                                    # distance across at u
        u = np.atleast_1d(np.asarray(u, float)); q = s.raw(u[:, None], np.linspace(0, 1, 65)[None]); return np.linalg.norm(np.diff(q, axis=1), axis=2).sum(1)
    def v_at(s, u, y=None, m=None):                 # share across at a height y, or at m metres
        if m is not None: return np.clip(m / np.maximum(s.G(u), 1e-9), 0, 1)
        v = np.linspace(0, 1, 129); q = s.raw(np.atleast_1d(u)[:, None], v[None])[..., 1]
        return np.array([np.interp(y, *(lambda o: (r[o], v[o]))(np.argsort(r))) for r in q])
def curve(c):
    if 'circle' in c or 'arc' in c:
        r = c.get('circle') or c['arc'][0]; a0, a1 = (0, 360) if 'circle' in c else c['arc'][1:]; o = c.get('centre', [0, 0]); a = np.radians(np.linspace(a0, a1, 97))
        r = r if isinstance(r, list) else [r, r]; return np.c_[o[0] + r[0] * np.cos(a), o[1] + r[1] * np.sin(a)]
    return np.array(c['points'], float)
def make_sheet(r, sheets, done):
    if 'sections' in r:                             # outlines [x, y] at distances along z (or 3D points as they are)
        turn = {'z': lambda p, a: np.c_[p, np.full(len(p), a)], 'y': lambda p, a: np.c_[p[:, 0], np.full(len(p), a), p[:, 1]], 'x': lambda p, a: np.c_[np.full(len(p), a), p[:, 1], p[:, 0]]}[r.get('axis', 'z')]
        c = [curve(q) for q in r['sections']]; at = [q['at'] for q in r['sections']]
        s = Sheet(at, [p if p.shape[1] == 3 else turn(p, a) for p, a in zip(c, at)], r.get('smooth', True), r.get('mirror') == 'x', r.get('in'), r.get('rows', 'share'))
    elif 'flat' in r:                               # corner, a point along it, height (or height at several distances)
        o, e, top = r['flat']; o, e = A(*o), A(*e); L = np.linalg.norm(e - o); up = unit(A(*r.get('up', [0, 1, 0])))
        top = top if isinstance(top, list) else [[0, top], [L, top]]
        s = Sheet([q[0] for q in top], [[o + (e - o) * q[0] / L, o + (e - o) * q[0] / L + up * q[1]] for q in top], False, False, r.get('in'), r.get('rows', 'even'))
    elif 'slice' in r:                              # a floor (level) or a wall across (at) inside another sheet
        q = r['slice']; h = sheets[q['of']]; d = done[q['behind']]['d'][1] if 'behind' in q else 0; v = np.linspace(0, 1, 200); keys, cur = [], []
        if 'level' in q:
            for u in np.linspace(*q.get('from', [0, h.L]), 40):
                p = h.P(np.full(200, u), v, np.full(200, d)); k = np.where((p[:-1, 1] < q['level']) & (p[1:, 1] >= q['level']))[0]
                if len(k) and p[k[-1], 0] > .02: x = p[k[-1]] + (p[k[-1] + 1] - p[k[-1]]) * (q['level'] - p[k[-1], 1]) / (p[k[-1] + 1, 1] - p[k[-1], 1]); keys.append(x[2]); cur.append([x * A(-1, 1, 1), x])
            inward = [0, -1, 0]
        else:
            p = h.P(np.full(200, q['at']), v, np.full(200, d)); p = p[p[:, 0] > .01]; p = p[np.argsort(p[:, 1], kind='stable')]
            for y in np.linspace(p[0, 1] + .01, min(p[-1, 1], q.get('top', 1e9)), 30): x = np.interp(y, p[:, 1], p[:, 0]); z = np.interp(y, p[:, 1], p[:, 2]); keys.append(y); cur.append([A(-x, y, z), A(x, y, z)])
            inward = [0, 0, 1]
        s = Sheet(keys, cur, False, False, r.get('in', inward), r.get('rows', 'even'))
    if 'slice' in r: s.flat = False                 # a curved outline has to be followed
    s.upright = r.get('upright', False)
    for n, o in r.get('openings', {}).items():      # along [a, b]; up [y0, y1] world heights, or across [m0, m1]
        a, b = o['along']; k = 'up' if 'up' in o else 'across'; f = lambda u, y: float(s.v_at(u, **{'y' if k == 'up' else 'm': y})[0])
        for i in range(o.get('count', 1)):
            u0, u1 = a + i * o.get('every', 0), b + i * o.get('every', 0); s.openings.append(dict(name=n, u=(u0, u1), lo=(f(u0, o[k][0]), f(u1, o[k][0])), hi=(f(u0, o[k][1]), f(u1, o[k][1])), d=(-9, 9), open=True))
    return s

# ---------------------------------------------------------------- rows on a sheet
def less(cell, w):
    """Takes box `w` out of a cell. A box: u=(a, b), lo and hi = share across at a and at b, d = depth from, to."""
    a, b = cell['u']; c, e = w['u']
    if c >= b - E or e <= a + E or w['d'][0] >= cell['d'][1] - E or w['d'][1] <= cell['d'][0] + E: return [cell]
    at = lambda q, k, u: q[k][0] + (q[k][1] - q[k][0]) * (u - q['u'][0]) / max(q['u'][1] - q['u'][0], 1e-12)
    part = lambda q, x, y: dict(u=(x, y), lo=(at(q, 'lo', x), at(q, 'lo', y)), hi=(at(q, 'hi', x), at(q, 'hi', y)), d=q['d'])
    x, y = max(a, c), min(b, e); m = part(cell, x, y); wl = (at(w, 'lo', x), at(w, 'lo', y)); wh = (at(w, 'hi', x), at(w, 'hi', y))
    if min(m['hi'][0] - wl[0], m['hi'][1] - wl[1]) <= 1e-5 or min(wh[0] - m['lo'][0], wh[1] - m['lo'][1]) <= 1e-5: return [cell]
    out = [part(cell, a, x)] if x > a + E else []
    if y < b - E: out.append(part(cell, y, b))
    d0, d1 = max(cell['d'][0], w['d'][0]), min(cell['d'][1], w['d'][1])
    if d0 > cell['d'][0] + E: out.append({**m, 'd': (cell['d'][0], d0)})
    if d1 < cell['d'][1] - E: out.append({**m, 'd': (d1, cell['d'][1])})
    m = {**m, 'd': (d0, d1)}
    low = {**m, 'hi': tuple(min(m['hi'][i], max(wl[i], m['lo'][i])) for i in (0, 1))}; high = {**m, 'lo': tuple(max(m['lo'][i], min(wh[i], m['hi'][i])) for i in (0, 1))}
    return out + [q for q in (low, high) if max(q['hi'][0] - q['lo'][0], q['hi'][1] - q['lo'][1]) > 1e-4]
def split(c, s, step, ax):                          # a wide piece on a curve is bent across as well
    wide = (np.mean(c['hi']) - np.mean(c['lo'])) * s.G([np.mean(c['u'])])[0] if ax == 'u' else c['u'][1] - c['u'][0]; n = math.ceil(wide / step - .1)
    if n < 2: return [c]
    x = np.linspace(0, 1, n + 1); mix = lambda a, b, t: tuple(a[i] + (b[i] - a[i]) * t for i in (0, 1))
    if ax == 'u': return [{**c, 'lo': mix(c['lo'], c['hi'], a), 'hi': mix(c['lo'], c['hi'], b)} for a, b in zip(x, x[1:])]
    u = lambda t: c['u'][0] + (c['u'][1] - c['u'][0]) * t; at = lambda k, t: c[k][0] + (c[k][1] - c[k][0]) * t
    return [{**c, 'u': (u(a), u(b)), 'lo': (at('lo', a), at('lo', b)), 'hi': (at('hi', a), at('hi', b))} for a, b in zip(x, x[1:])]
def together(cells):                                # cells that share a face are one piece
    n = len(cells); g = list(range(n))
    def f(i):
        while g[i] != i: i = g[i]
        return i
    over = lambda p, q: min(p[1], q[1]) - max(p[0], q[0])
    for i in range(n):
        for j in range(i):
            a, b = cells[i], cells[j]; o = [over(a['u'], b['u']), over((min(a['lo']), max(a['hi'])), (min(b['lo']), max(b['hi']))), over(a['d'], b['d'])]
            if min(o) > -1e-5 and sorted(o)[1] > 1e-4: g[f(i)] = f(j)
    out = {}
    for i in range(n): out.setdefault(f(i), []).append(cells[i])
    return list(out.values())
def joints(p, L, k, supports, start):               # where the pieces of row k end
    if 'long' not in p: return []
    if supports is None:
        x = start + (((k * p.get('shift', .5)) % 1) or 1) * p['long']; return list(np.arange(x, L - 1e-3, p['long']))
    s = np.sort(supports); m = max(2, int(round(p['long'] / np.median(np.diff(s)))))
    step = p.setdefault('_step', best_step(p, s, m)); return [s[i] for i in range(len(s)) if i % m == (step * k) % m and s[i] - s[0] > .15 * p['long'] and s[-1] - s[i] > .15 * p['long']]
def best_step(p, s, m):                             # joints in neighbouring rows as far apart as asked, or as far as can be
    gap = np.median(np.diff(s)); need = p.get('apart', []); score = []
    for q in range(1, m):
        far = [min((q * i) % m, m - (q * i) % m) * gap for i in range(1, 4)]
        score.append((-sum(f < n for f, n in zip(far, need)), min(far[0], 2 * gap), far[1], far[2], -q))
    return -max(score)[4] if score else 1
def rows(p, s, done, sheets):
    """All rows of one part as lists of cells. Everything a kind of building differs in is a number in p."""
    along = p.get('along', 'u'); gd = done.get(p.get('behind') or p.get('before')); t = p['thick']
    d = (gd['d'][1], gd['d'][1] + t) if 'behind' in p else (gd['d'][0] - t, gd['d'][0]) if 'before' in p else (p.get('depth', 0), p.get('depth', 0) + t)
    w = p['wide']; a0, a1 = p.get('from', 0), p.get('to', None); lap = p.get('lap', 0); strips = []; step = p.get('step', .25)
    uu = np.linspace(0, s.L, 200); Gmax = s.G(uu).max(); grid = lambda a, b, n: list(np.linspace(a, b, max(1, n) + 1))
    if 'round' in p:                                # members round every opening: two sides, a head and a sill
        for o in s.openings:
            if p['round'] not in ('all', o['name']): continue
            a, b = o['u']; g = s.G([(a + b) / 2])[0]; h = w / g
            side = p.get('sides', 'full'); lo, hi = (0, 1) if side == 'full' else (min(o['lo']) - h, max(o['hi']) + h)
            for x in (a - w, b): strips.append(dict(k=len(strips), ax='v', u=(x, x + w), v=(lo, hi), cut=[]))
            if min(o['lo']) > .01: strips.append(dict(k=len(strips), ax='u', lo=lambda u, o=o, h=h: np.interp(u, o['u'], o['lo']) - h, hi=lambda u, o=o: np.interp(u, o['u'], o['lo']), r=(a, b), cut=[]))
            strips.append(dict(k=len(strips), ax='u', hi=lambda u, o=o, h=h: np.interp(u, o['u'], o['hi']) + h * p.get('head', 1), lo=lambda u, o=o: np.interp(u, o['u'], o['hi']), r=(a, b), cut=[]))
    elif along == 'v':
        r0, r1 = a0, (s.L if a1 is None else a1)
        at = [float(np.interp(z, *(lambda q: (q, uu) if q[-1] > q[0] else (q[::-1], uu[::-1]))(s.raw(uu, .5 + 0 * uu)[:, 2]))) for z in done[p['with']]['z'] if s.raw(0., .5)[2] < z < s.raw(s.L, .5)[2]] if 'with' in p else p.get('at') or (list(np.arange(r0 + w / 2, r1 - w * .75, p['every'])) + [r1 - w / 2] if 'every' in p else None)
        if at is None: n = max(1, round((r1 - r0) / w)); f = (r1 - r0) / n; at = [r0 + f * (i + .5) for i in range(n)]; w = f
        for k, x in enumerate(at): strips.append(dict(k=k, ax='v', u=(x - w / 2, x + w / 2), v=(0, 1), cut=joints(p, Gmax, k, None, 0), g=s.G([x])[0]))
    else:
        r0, r1 = a0, (s.L if a1 is None else a1); sup = next((o['at'] for o in done[p['ends_on']]['on'] if o['sheet'] is s), None) if 'ends_on' in p else None; ev = s.ruled == 'even'
        n = max(1, round(Gmax / w)) if 'every' not in p else max(1, round((Gmax - (w if ev else 0)) / p['every']))
        for k in range(n + ('every' in p and not s.closed)):
            if 'at' in p or 'far' in p: break
            if 'every' in p: mg = p.get('margin', 0) + w / 2; f = (lambda u, k=k: (mg + (Gmax - 2 * mg) * k / n) / s.G(u)) if ev else (lambda u, k=k: np.clip(k / n, mg / s.G(u), 1 - mg / s.G(u)));  lo = lambda u, f=f: f(u) - .5 * w / s.G(u); hi = lambda u, f=f: f(u) + .5 * w / s.G(u)
            else:
                g = Gmax / n
                lo = (lambda u, k=k: (k * g - lap * (k > 0)) / s.G(u)) if ev else (lambda u, k=k: k / n - lap * (k > 0) / s.G(u)); hi = (lambda u, k=k: (k + 1) * g / s.G(u)) if ev else (lambda u, k=k: np.full(np.shape(u), (k + 1) / n))
            t0, t1 = [(q[k % 2] if q else 0) for q in p.get('tooth', {}).get(p['_on'], [None, None])]; strips.append(dict(k=k, ax='u', lo=lo, hi=hi, r=(r0 + t0, r1 - t1), cut=joints(p, r1, k, sup, r0)))
        for k, (m, far) in enumerate([(m, 0) for m in p.get('at', [])] + [(m, 1) for m in p.get('far', [])]):   # rows so many metres from the near or the far edge
            strips.append(dict(k=k, ax='u', lo=lambda u, m=m, far=far: (s.G(u) - m - w if far else m) / s.G(u), hi=lambda u, m=m, far=far: (s.G(u) - m if far else m + w) / s.G(u), r=(r0, r1), cut=joints(p, r1, k, sup, r0)))
    pieces = []; block = s.openings + [c for q in done.values() for o in q['on'] if o['sheet'] is s for c in o['cells'] if c['d'][0] < d[1] and c['d'][1] > d[0]]
    for st in strips:
        if st['ax'] == 'v':
            g = st.get('g') or s.G([np.mean(st['u'])])[0]; b = sorted({0, 1, *[x / g for x in st['cut'] if x < g - 1e-3]}); st['v'] = (max(0, st['v'][0]), min(1, st['v'][1])); b = [x for x in b if st['v'][0] < x < st['v'][1]] + list(st['v']); b.sort()
            runs = [[dict(u=st['u'], lo=(x, x), hi=(y, y), d=d) for x, y in zip(q, q[1:])] for q in ([*grid(i, j, math.ceil((j - i) * g / step) if s.bent else 1)] for i, j in zip(b, b[1:]))]
        else:
            r0, r1 = st['r']; b = [r0] + [x for x in st['cut'] if r0 + 1e-3 < x < r1 - 1e-3] + [r1]; runs = []; ex = [x for x in s.at if r0 < x < r1] if s.flat else []
            x = np.linspace(r0, r1, 400); f0, f1 = st['lo'](x) - 1, st['hi'](x) - 1
            for f in (f0, f1): i = np.where(f[:-1] * f[1:] < 0)[0]; ex += list(x[i] + (x[i + 1] - x[i]) * f[i] / (f[i] - f[i + 1]))
            for i, j in zip(b, b[1:]):
                e = grid(i, j, math.ceil((j - i) / step) if not s.flat else 1); e = sorted({*e, *[q for q in ex if i < q < j]}); l, h = np.clip(st['lo'](np.array(e)), 0, 1), np.clip(st['hi'](np.array(e)), 0, 1)
                runs.append([dict(u=(e[q], e[q + 1]), lo=(l[q], l[q + 1]), hi=(h[q], h[q + 1]), d=d) for q in range(len(e) - 1) if max(h[q] - l[q], h[q + 1] - l[q + 1]) > 1e-4 and min(h[q] - l[q], h[q + 1] - l[q + 1]) > -1e-6])
        for run in runs:
            ua, ub = min((c['u'][0] for c in run), default=0), max((c['u'][1] for c in run), default=0)
            for w_ in [b for b in block if b['u'][0] < ub and b['u'][1] > ua]: run = [c for q in run for c in less(q, w_)]
            if 'every' in p or 'round' in p: run = [c for c in run if (c['u'][1] - c['u'][0] > .5 * w if st['ax'] == 'v' else (np.mean(c['hi']) - np.mean(c['lo'])) * s.G([np.mean(c['u'])])[0] > .5 * w)]
            if s.bent or not s.flat: run = [q for c in run for q in split(c, s, step, st['ax'])]
            pieces += [(st, g) for g in together(run)]
    out = []
    for st, cells in pieces:
        H = []
        for c in cells:
            u = A(c['u'][0], c['u'][1], c['u'][1], c['u'][0]); v = A(c['lo'][0], c['lo'][1], c['hi'][1], c['hi'][0]); tilt = 0
            if lap: l, h = st['lo'](u), st['hi'](u); tl = t * (w + lap) / w; tilt = -tl * (1 - (v - l) / (h - l))
            q = np.r_[s.P(u, v, c['d'][0] + tilt), s.P(u, v, c['d'][1] + tilt)]
            if s.mirror: q[:, 0] = np.maximum(q[:, 0], 0)      # nothing crosses the middle: it is bevelled there
            H.append(q)
        out.append(dict(part=p['name'], of=p.get('of', 'oak'), row=st['k'], ax=st['ax'], H=np.array(H), wide=w, joined=p.get('joined', '')))
    me = done.setdefault(p['name'], dict(d=d, on=[])); me.setdefault('z', [float(s.raw(np.mean(st['u']), .999)[2]) for st in strips if st['ax'] == 'v']); me['on'].append(dict(sheet=s, cells=[c for _, g in pieces for c in g], at=[np.mean(st['u']) for st in strips if st['ax'] == 'v'], cut=[(st['k'], st['cut']) for st in strips]))
    if s.mirror: out += [{**q, 'H': q['H'] * A(-1, 1, 1)} for q in out]
    return out

# ---------------------------------------------------------------- sticks, lattices, turned things, other recipes
def planes(H):                                      # six planes of each cell, pointing out: normal, offset
    f = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]]; q = H[:, f]; c = H.mean(1)[:, None]
    n = np.cross(q[:, :, 2] - q[:, :, 0], q[:, :, 3] - q[:, :, 1]); l = np.linalg.norm(n, axis=2, keepdims=True); n = n / np.maximum(l, 1e-12); m = q.mean(2)
    flip = ((m - c) * n).sum(2, keepdims=True) < 0; n = np.where(flip, -n, n); n = np.where(l < 1e-9, 0, n); return n, (n * m).sum(2)
def inside(pts, H, slack=0.):
    n, o = planes(H); return ((np.einsum('cfk,pk->pcf', n, pts) - o[None]) < slack).all(2).any(1)
def stick(path, w, t, up=None):
    p = np.array(path, float); d = np.diff(p, axis=0); d = unit(np.r_[d[:1], unit(d[:-1]) + unit(d[1:]), d[-1:]]); up = A(*up) if up else (A(0, 1, 0) if abs(d[:, 1]).mean() < .9 else A(0, 0, 1))
    side = unit(np.cross(d, up)); u = np.cross(side, d); w, t = np.broadcast_to(w, len(p)) / 2, np.broadcast_to(t, len(p)) / 2
    r = np.stack([p + side * (a * w)[:, None] + u * (b * t)[:, None] for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1); return np.concatenate([r[:-1], r[1:]], 1)
def fitted(path, before):                           # cuts an end back until its middle is out of what is already there
    p = np.array(path, float); near = [q['H'] for q in before if (q['H'].reshape(-1, 3).min(0) < p.max(0) + .01).all() and (q['H'].reshape(-1, 3).max(0) > p.min(0) - .01).all()]
    if near:
        H = np.concatenate(near)
        for e, o in ((0, 1), (-1, -2)):
            L = np.linalg.norm(p[o] - p[e]); t = np.arange(0, .45, .002 / L); hit = inside(p[e] + (p[o] - p[e]) * t[:, None], H); k = np.where(~hit)[0]; p[e] = p[e] + (p[o] - p[e]) * t[k[0] if len(k) else 0]
    return p
def between(path, before):                          # the stretches of a straight stick that lie clear of what is there
    a, b = np.array(path[0], float), np.array(path[-1], float)
    if len(path) > 2 or not before: return [fitted(path, before)]
    t = np.linspace(0, 1, max(2, int(np.linalg.norm(b - a) / .004))); H = [q['H'] for q in before if (q['H'].reshape(-1, 3).min(0) < np.maximum(a, b) + .01).all() and (q['H'].reshape(-1, 3).max(0) > np.minimum(a, b) - .01).all()]
    if not H: return [path]
    free = ~inside(a + (b - a) * t[:, None], np.concatenate(H)); e = np.flatnonzero(np.diff(np.r_[False, free, False])); return [np.array([a + (b - a) * t[i], a + (b - a) * t[j - 1]]) for i, j in zip(e[::2], e[1::2]) if j - i > 8]
def spread(p):                                      # copies: row of `count` by `step`, mirror
    n = p.get('row', {'count': 1, 'step': [0, 0, 0]}); out = [A(*n['step']) * i for i in range(n['count'])]; return out
def build(r, folder='.', at=None):
    sheets, done, out = {}, {}, []; r = json.loads(json.dumps(r)); waiting = dict(r.get('sheets', {}))
    def sheet(n):
        if n not in sheets: sheets[n] = make_sheet(waiting[n], {k: sheet(k) for k in [waiting[n].get('slice', {}).get('of')] if k}, done)
        return sheets[n]
    for p in r['parts']:
        if 'on' in p:
            for n in p['on'] if isinstance(p['on'], list) else [p['on']]:
                q = rows({**p, '_on': n}, sheet(n), done, sheets); out += [{**x, 'sheet': n} for x in q]
        elif 'sticks' in p or 'edge' in p:
            paths = p.get('sticks')
            if 'edge' in p:                         # a stick along the edge of a sheet: keel, stem, sill, ridge
                n, side = p['edge']; s = sheet(n); t = np.linspace(0, 1, p.get('points', 24)); x = s.raw(*{'v0': (t * s.L, 0 * t), 'v1': (t * s.L, 0 * t + 1), 'u0': (0 * t, t), 'u1': (0 * t + s.L, t)}[side])
                if s.mirror: x[:, 0] = 0
                paths = [x + A(*p.get('move', [0, 0, 0]))]
            for path in paths:
                for s in spread(p):
                    for m in ([1, -1] if p.get('mirror') else [1]):
                        q = (np.array(path, float) + s) * A(m, 1, 1); before = list(out)
                        for q in (between(q, before) if p.get('fit') else [q]): out.append(dict(part=p['name'], of=p['of'], H=stick(q, p['wide'], p['thick'], p.get('up')), wide=p['wide'], joined=p.get('joined', '')))
        elif 'lattice' in p:                        # corners along a path, tied by rungs and braces, bay after bay
            l = p['lattice']; S = l['sections']; n = l['bays']; k = np.linspace(0, 1, n + 1) * (len(S) - 1); C = np.array([c['corners'] for c in S], float); i = np.minimum(k.astype(int), len(S) - 2); N = C[i] + (C[i + 1] - C[i]) * (k - i)[:, None, None]; m = N.shape[1]
            add = lambda a, b, size, nm, fit: out.append(dict(part=p['name'] + '/' + nm, of=p['of'], H=stick(fitted([a, b], out) if fit else [a, b], *size), wide=size[0], joined=p.get('joined', '')))
            for c in range(m):
                for j in range(0, n, l.get('chord_bays', 1)): add(N[j, c], N[min(n, j + l.get('chord_bays', 1)), c], l['chord'], 'chord', False)
            for j in range(n + 1):
                for c in range(m if m > 2 else 1): add(N[j, c], N[j, (c + 1) % m], l['rung'], 'rung', True)
            for j in range(n):
                for c in range(m if m > 2 else 1): a, b = (c, (c + 1) % m) if (j + c) % 2 else ((c + 1) % m, c); add(N[j, a], N[j + 1, b], l['brace'], 'brace', True)
        elif 'turned' in p:                         # profile [along, radius (, hole radius)] about an axis: one piece
            q = p['turned']; ax = unit(A(*p['along'])); x = unit(np.cross(ax, A(0, 1, 0) if abs(ax[1]) < .9 else A(0, 0, 1))); y = np.cross(ax, x); a = np.linspace(0, 2 * np.pi, p.get('sides', 12) + 1); ring = np.cos(a)[:, None] * x + np.sin(a)[:, None] * y
            for s in spread(p):
                H = [np.array([o + ax * z + ring[i] * rr for z, rr, i in ((g[0], (g + [.002])[2], k), (g[0], (g + [.002])[2], k + 1), (g[0], g[1], k + 1), (g[0], g[1], k), (h[0], (h + [.002])[2], k), (h[0], (h + [.002])[2], k + 1), (h[0], h[1], k + 1), (h[0], h[1], k))]) for o in [A(*p['at']) + s] for g, h in zip(q, q[1:]) for k in range(len(a) - 1)]
                out.append(dict(part=p['name'], of=p['of'], H=np.array(H), wide=2 * max(g[1] for g in q), joined=p.get('joined', '')))
        elif 'place' in p:                          # another recipe, whole, at some places
            sub = build(json.load(open(os.path.join(folder, p['place']))), folder)[0]
            for i, (o, yaw) in enumerate(p['at']):
                c, z = math.cos(math.radians(yaw)), math.sin(math.radians(yaw)); R = np.array([[c, 0, z], [0, 1, 0], [-z, 0, c]]); out += [{**q, 'part': p['name'] + '/' + q['part'], 'H': q['H'] @ R.T + A(*o)} for q in sub]
    return out, sheets, done
