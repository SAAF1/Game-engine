"""Judges a list of pieces. Knows nothing of recipes, except which parts say they close a sheet."""
import json, math, sys, time, collections, numpy as np, ways
DENS = dict(oak=700, pine=480, spruce=450, larch=560, ash=650, steel=7850, aluminium=2750, brick=1900, stone=2300, concrete=2400, iron=7200, slate=2700, elm=600, bronze=8700)
def volume(H):
    t = [(0, 1, 2, 6), (0, 2, 3, 6), (0, 3, 7, 6), (0, 7, 4, 6), (0, 4, 5, 6), (0, 5, 1, 6)]
    return sum(np.abs(np.einsum('ij,ij->i', H[:, b] - H[:, a], np.cross(H[:, c] - H[:, a], H[:, d] - H[:, a]))) / 6 for a, b, c, d in t)
def tri(H, a, b, c):                                # points at shares a, b, c inside each cell
    w = lambda i, j, k: ((a if i else 1 - a) * (b if j else 1 - b) * (c if k else 1 - c))[None, :, None]
    return sum(w(*q) * H[:, i][:, None] for i, q in enumerate([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]))
def check(P, r, sheets, done, touch=.005):
    n = len(P); H = np.concatenate([q['H'] for q in P]); own = np.repeat(np.arange(n), [len(q['H']) for q in P]); V = volume(H); pv = np.bincount(own, V, n)
    N, O = ways.planes(H); lo, hi = H.min(1) - touch, H.max(1) + touch
    order = np.argsort(lo[:, 0]); pairs = []        # cells whose boxes meet
    maxw = 0
    for a, i in enumerate(order):
        j = order[a + 1:a + 1 + np.searchsorted(lo[order[a + 1:], 0], hi[i, 0], 'right')]
        j = j[(own[j] != own[i]) & (lo[j, 1] < hi[i, 1]) & (hi[j, 1] > lo[i, 1]) & (lo[j, 2] < hi[i, 2]) & (hi[j, 2] > lo[i, 2])]
        pairs += [(i, k) for k in j]
    pairs = np.array(pairs, int).reshape(-1, 2); g = (np.arange(6) + .5) / 6; ga = [x.ravel() for x in np.meshgrid(g, g, g)]
    e = np.linspace(.02, .98, 9); fa = []           # points on the faces, pushed out by `touch`
    for ax in range(3):
        for s in (0, 1): q = [x.ravel() for x in np.meshgrid(e, e)]; q.insert(ax, np.full(81, float(s))); fa.append(q)
    fa = [np.concatenate(x) for x in zip(*fa)]; into, meets = collections.Counter(), set()
    for s in range(0, len(pairs), 1500):
        q = pairs[s:s + 1500]
        for a, b in ((q[:, 0], q[:, 1]), (q[:, 1], q[:, 0])):
            X = tri(H[a], *ga); m = ((np.einsum('pfk,pqk->pqf', N[b], X) - O[b][:, None]) < -.0008).all(2).mean(1) * V[a]
            for i in np.where(m > 0)[0]: into[(own[a[i]], own[b[i]])] += m[i]
            c = H[a].mean(1)[:, None]; X = tri(H[a], *fa); m = ((np.einsum('pfk,pqk->pqf', N[b], X) - O[b][:, None]) < touch).all(2).any(1)
            meets |= {(min(own[i], own[j]), max(own[i], own[j])) for i, j in zip(a[m], b[m])}
    share = {}
    for (a, b), v in into.items(): k = (min(a, b), max(a, b)); share[k] = max(share.get(k, 0), v)
    bad = {k: v for k, v in share.items() if v > .02 * min(pv[k[0]], pv[k[1]])}; very = sum(v > .1 * min(pv[k[0]], pv[k[1]]) for k, v in bad.items())
    let = {p['name']: p['let_in'] for p in r['parts'] if 'let_in' in p}; ok = lambda a, b: P[b]['part'] in let.get(P[a]['part'], []) or P[a]['part'] in let.get(P[b]['part'], []); bad = {k: v for k, v in bad.items() if not ok(*k)}; very = sum(v > .1 * min(pv[k[0]], pv[k[1]]) for k, v in bad.items())
    names = collections.Counter(); worst = collections.defaultdict(float)
    for (a, b), v in bad.items(): k = ' in '.join(sorted((P[a]['part'], P[b]['part']))); names[k] += 1; worst[k] = max(worst[k], v / min(pv[a], pv[b]))
    root = list(range(n))
    def f(i):
        while root[i] != i: root[i] = root[root[i]]; i = root[i]
        return i
    for a, b in meets: root[f(a)] = f(b)
    G = collections.Counter(f(i) for i in range(n)); main = G.most_common(1)[0][0]; off = collections.Counter(P[i]['part'] for i in range(n) if f(i) != main)
    # parts no builder would make
    odd = collections.defaultdict(collections.Counter); size = collections.defaultdict(list)
    for i, q in enumerate(P):
        h = q['H']
        if 'ax' not in q: size[q['part']].append((np.linalg.norm(h[-1, 4:].mean(0) - h[0, :4].mean(0)), q['wide'])); continue
        if q['ax'] == 'u': a, b, w0, w1 = (h[:, [0, 3]].mean(1), h[:, [1, 2]].mean(1), np.linalg.norm(h[:, 3] - h[:, 0], axis=1), np.linalg.norm(h[:, 2] - h[:, 1], axis=1))
        else: a, b, w0, w1 = (h[:, [0, 1]].mean(1), h[:, [3, 2]].mean(1), np.linalg.norm(h[:, 1] - h[:, 0], axis=1), np.linalg.norm(h[:, 2] - h[:, 3], axis=1))
        if q['ax'] == 'u':
            zz = np.r_[h[:, 0], h[:, 1]]; L = max(np.linalg.norm(b - a, axis=1).sum() if len({tuple(np.round(x, 4)) for x in a}) == len(a) else 0, np.linalg.norm(b[-1] - a[0]))
        else: L = max(np.linalg.norm(h.reshape(-1, 3).max(0) - h.reshape(-1, 3).min(0)) * .9, np.linalg.norm(b[-1] - a[0]))
        tris = np.linalg.norm(np.cross(h[:, 2] - h[:, 0], h[:, 3] - h[:, 1]), axis=1) / 2; w = max(w0.max(), w1.max()) if len(h) == 1 or abs(h[1:, 0] - h[:-1, 1]).max() < 1e-4 else 0
        if w == 0: x = h[:, :4].reshape(-1, 3); x = x - x.mean(0); x = x @ np.linalg.svd(x, full_matrices=False)[2][0]; L = x.max() - x.min(); w = tris.sum() / L
        size[q['part']].append((L, w)); least = min(max(w0), max(w1))
        if w < .4 * q['wide']: odd[q['part']]['sliver'] += 1
        if L < 1.0 * q['wide']: odd[q['part']]['stub'] += 1
        c = np.r_[a[:1], b]; d = np.diff(c, axis=0); 
        if len(h) > 3 and q['ax'] == 'u' and (abs(h[1:, 0] - h[:-1, 1]).max() < 1e-4):           # lay it flat: how wide a board must it be cut from, how much does it twist
            nn = ways.unit(np.cross(h[:, 1] - h[:, 0], h[:, 3] - h[:, 0])); turn = [0]
            for k in range(len(d) - 1): m = ways.unit(nn[k] + nn[k + 1]); x, y = d[k] - m * (d[k] @ m), d[k + 1] - m * (d[k + 1] @ m); turn.append(turn[-1] + math.atan2(np.cross(x, y) @ m, x @ y))
            l = np.linalg.norm(d, axis=1); p = np.c_[np.r_[0, np.cumsum(l * np.cos(turn))], np.r_[0, np.cumsum(l * np.sin(turn))]]; t = p[-1] / max(np.linalg.norm(p[-1]), 1e-9); y = p @ A(-t[1], t[0]); board = y.max() - y.min() + w
            if board > 2 * q['wide']: odd[q['part']]['needs a board twice as wide'] += 1
            q['board'] = board
    # does the skin close?
    holes = {}
    for p in r['parts']:
        if p.get('closed'):
            for nme in p['on'] if isinstance(p['on'], list) else [p['on']]:
                s = sheets[nme]; u, v = [x.ravel() for x in np.meshgrid(np.linspace(.004, .996, 160) * s.L, np.linspace(.004, .996, 90))]; keep = np.ones(len(u), bool)
                for o in s.openings: l = np.interp(u, o['u'], o['lo']); h = np.interp(u, o['u'], o['hi']); keep &= ~((u > o['u'][0] - .004) & (u < o['u'][1] + .004) & (v > l - .01) & (v < h + .01))
                u, v = u[keep], v[keep]; d0 = done[p['name']]['d'][0]; hs = np.concatenate([q['H'] for q in P if q['part'] in (p['name'], p.get('closed')) and q.get('sheet') == nme]); hit = np.zeros(len(u), bool); L0, L1 = hs.min(1) - .01, hs.max(1) + .01; tilt = p['thick'] * 1.2 if 'lap' in p else 0
                cell = max(.3, s.L / 25)
                for a, deep in [(a, deep) for a in np.arange(0, s.L, cell) for deep in np.linspace(d0 - tilt, d0 + p['thick'], 9 if tilt else 3)[1:-1]]:
                    m = (u >= a) & (u < a + cell) & ~hit
                    if m.any(): X = np.zeros((len(u), 3)); X[m] = s.P(u[m], v[m], np.full(m.sum(), deep)); k = ((L0 < X[m].max(0)) & (L1 > X[m].min(0))).all(1); hit[m] = ways.inside(X[m], hs[k], touch) if k.any() else False
                holes[p['name'] + '@' + nme] = round(float(100 * (1 - hit.mean())), 2)
    close = {}
    for p in r['parts']:                            # joints of neighbouring rows
        if 'apart' in p:
            close[p['name']] = sum(int(sum(abs(x - y) < need - 1e-6 for k in c for i, need in enumerate(p['apart']) for x in c[k] for y in c.get(k + i + 1, []))) for c in [dict(o['cut']) for o in done[p['name']]['on']])
    kg = collections.Counter()
    for i, q in enumerate(P): kg[q['of']] += pv[i] * DENS.get(q['of'], 1000)
    H_ = H.reshape(-1, 3)
    return dict(pieces=n, cells=len(H), size=[round(float(x), 2) for x in H_.max(0) - H_.min(0)], kg={k: round(v) for k, v in kg.items()}, touching=len(meets), groups=len(G), off=dict(off), overlaps=len(bad), overlaps_big=very, by=[(k, c, f'{100 * worst[k]:.0f}%') for k, c in names.most_common(8)], open_percent=holes, joints_too_close=close,
        odd={k: dict(v) for k, v in odd.items()}, parts={k: (len(v), 'long %.2f-%.2f' % (min(x[0] for x in v), max(x[0] for x in v)), 'wide %.3f-%.3f' % (min(x[1] for x in v), max(x[1] for x in v))) for k, v in size.items()}), bad, [i for i in range(n) if f(i) != main]
A = ways.A
def run(name, quiet=False):
    r = json.load(open(f'recipes/{name}.json')); t = time.time(); P, S, D = ways.build(r, 'recipes'); t1 = time.time(); c, bad, off = check(P, r, S, D); c['seconds'] = (round(t1 - t, 1), round(time.time() - t1, 1))
    if not quiet:
        print('==', name)
        for k, v in c.items():
            if k == 'parts': [print('     ', a, *b) for a, b in v.items()]
            else: print('  ', k, v)
    return P, c, bad, off
if __name__ == '__main__':
    for n in sys.argv[1:]: run(n)
