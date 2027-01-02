"""Makes things.ron and swings.ron from springs and masses alone. No closed formula for
give, stored work, end speed or swing. Run: python3 expected.py (writes next to itself)."""
import os, numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
# name, size in m (round: thick / flat: wide, thick), long m, way, GPa, kg/m3, MPa, J/m2, load as share of strength
THINGS = [
 ('climbing_rope', (.010,),      20., 'Pulled', 1.0, 1000,  250, 50000, .5),
 ('bow_string',    (.003,),      1.6, 'Pulled', 80., 1440, 1500, 50000, .25),
 ('iron_bar',      (.025,),      3.0, 'Pulled', 200, 7800,  350, 100000, 1.),
 ('slack_vine',    (.020,),      6.0, 'Pulled', 2.0,  900,   30, 20000, 0.),
 ('jerked_wire',   (.006,),      30., 'Pulled', 190, 7850, 1200, 60000, 4.),
 ('tent_line',     (.004,),      6.0, 'Pulled', 3.0, 1380,  160, 50000, .7),
 ('glass_rod',     (.008,),      0.8, 'Middle', 70., 2500,   60, 8, 1.),
 ('pine_plank',    (.20, .03),   3.0, 'Middle', 10.,  500,   45, 15000, 1.),
 ('ice_sheet',     (1.0, .06),   2.5, 'Spread', 9.0,  917,  1.5, 2, 1.),
 ('glass_pane',    (1.0, .004),  1.0, 'Spread', 70., 2500,   40, 8, .5),
 ('bow_limb',      (.035, .012), .75, 'End',    14.,  700,  120, 20000, 1.),
 ('icicle',        (.050,),      0.8, 'End',    9.0,  917,  1.2, 2, 1.),
]
SWINGS = [
 ('mast_loses_stay',      (.30,),     14., 'End',    11., 600,  60, 20000, .3),
 ('branch_climber_off',   (.09,),     3.5, 'End',    8.0, 900,  55, 20000, .5),
 ('fishing_rod_line_cut', (.010,),    2.7, 'End',    30., 1800, 500, 30000, .05),
 ('plank_crate_off',      (.30, .05), 5.0, 'Middle', 10., 500,  45, 15000, .4),
 ('steel_girder_drop',    (.15, .25), 12., 'Middle', 200, 7850, 300, 100000, .5),
]
LOSS = .03
AT = (.15, .5, 1., 1.6)                        # looked at after these many swings

def face(size):
    """Area and bending spring of the cut face, added up from 4000 thin strips."""
    h = size[-1]; y = (np.arange(4000) + .5) / 4000 * h - h / 2; dy = h / 4000
    w = np.full(4000, size[0]) if len(size) == 2 else 2 * np.sqrt(h * h / 4 - y * y)
    return (w * dy).sum(), (w * y * y * dy).sum(), h / 2

def chain(t, n):
    """n springs in a row, loaded until the worst strip carries the asked stress, at rest."""
    _, size, L, way, E, r, S, _, share = t
    A, I, h = face(size); E *= 1e9; s = S * 1e6 * min(share, 1.); d = L / n
    m = np.full(n + 1, r * A * d); m[0] /= 2; m[-1] /= 2
    if way == 'Pulled':
        k = E * A / d; B = np.zeros((n, n + 1))
        for i in range(n): B[i, i:i+2] = -1, 1
        held = [0]; P = np.zeros(n + 1); P[n] = 1
    else:
        k = E * I / d**3; B = np.zeros((n - 1, n + 1))
        for i in range(n - 1): B[i, i:i+3] = 1, -2, 1
        P = np.zeros(n + 1); held = [0, 1] if way == 'End' else [0, n]
        if way == 'Middle': P[n//2] = 1
        elif way == 'End': P[n] = 1
        else: P[:] = 1 / n; P[0] = P[n] = .5 / n
    free = [i for i in range(n + 1) if i not in held]
    K = k * B.T @ B; u = np.zeros(n + 1)
    u[free] = np.linalg.solve(K[np.ix_(free, free)], P[free])
    q = k * (B @ u)                              # force in each spring for a load of 1 N
    worst = np.abs(q).max() / A if way == 'Pulled' else np.abs(q).max() * d * h / I
    F = s / worst; u *= F
    return dict(k=k, B=B, K=K, m=m, u=u, F=F, free=free, d=d, way=way, n=n,
                stored=(k * (B @ u)**2).sum() / 2, give=np.abs(u).max())

def tones(K, m, f):
    s = 1 / np.sqrt(m[f]); w2, Q = np.linalg.eigh(K[np.ix_(f, f)] * s[:, None] * s)
    return np.sqrt(np.maximum(w2, 0)), Q, s

def torn_speed(c, late=1.):
    """Cut at the root (End) or in the middle (the others), mean speed of the torn end in the first moments."""
    n, B, m, u = c['n'], c['B'], c['m'].copy(), c['u']
    if c['way'] == 'End':                        # tears at the root: all of it flies, nothing holds it
        f = list(range(n + 1)); K = c['K']; end = 0
    else:                                        # tears in the middle: look at one half
        h = n // 2; part = B[:h] if c['way'] == 'Pulled' else B[:h-1]
        K = c['k'] * part.T @ part; m[h] /= 2; f = list(range(1, h + 1)); end = h
    w, Q, s = tones(K, m, f); q = Q.T @ (u[f] / s); j = f.index(end); a = Q[j] * s[j] * q
    # window: well after the first spring has moved, well before news from the far end is back
    spring = np.sqrt(c['k'] / c['m'][1])
    if c['way'] == 'Pulled': t1, t2 = .1 * n / spring, .4 * n / spring
    else: t1, t2 = (x * late * n * n / spring for x in (.0002, .001))
    return abs((a * (np.cos(w * t2) - np.cos(w * t1))).sum()) / (t2 - t1)

def swing(c):
    f = c['free']; at = c['n'] if c['way'] == 'End' else c['n'] // 2
    w, Q, s = tones(c['K'], c['m'], f); j = f.index(at); a = Q[j] * s[j] * (Q.T @ (c['u'][f] / s))
    each = 2 * np.pi / w[0]; wd = w * np.sqrt(1 - LOSS**2)   # every tone loses 3% of critical, starts at rest
    y = lambda t: (a * np.exp(-LOSS * w * t) * (np.cos(wd * t) + LOSS * w / wd * np.sin(wd * t))).sum()
    return 1 / each, [(x * each, y(x * each)) for x in AT]

g = lambda x: repr(float(f'{x:.4g}'))
def inputs(t):
    size = f'round({g(t[1][0])})' if len(t[1]) == 1 else f'flat({g(t[1][0])}, {g(t[1][1])})'
    return (f'name: "{t[0]}", size: {size}, long_m: {g(t[2])}, way: {t[3]},\n     stiffness_gpa: {g(t[4])}, '
            f'density_kg_m3: {g(t[5])}, strength_mpa: {g(t[6])}, toughness_j_m2: {g(t[7])}, load_share: {g(t[8])},')

if __name__ == '__main__':
    out = ['// Made by expected.py. Don\'t edit by hand. Tolerance 25%.',
           '// gives_m is the largest give: the far end if pulled or held at one end, else the middle.',
           '// Held at one end (End) it tears at the root, the others in the middle. load_n is the whole load. end_speed_m_s is the torn end just after, before tearing takes anything.', '[']
    print('mesh n, 2n, 4n: stored J, end speed m/s; later window; tearing J')
    for t in THINGS:
        r = [chain(t, n) for n in (80, 160, 320)]; v = [torn_speed(c) for c in r]; c = r[-1]
        print(f"{t[0]:15}", *(f"{x['stored']:9.4g}" for x in r), '|', *(f'{x:7.3f}' for x in v),
              f"| {torn_speed(c, 5) if t[3] != 'Pulled' else v[-1]:7.3f} | {t[7]*face(t[1])[0]:.3g}")
        out.append(f"    ({inputs(t)}\n     load_n: {g(c['F'])}, gives_m: {g(c['give'])}, stored_j: {g(c['stored'])}, end_speed_m_s: {g(v[-1])}),")
    open(os.path.join(HERE, 'things.ron'), 'w').write('\n'.join(out + [']', '']))
    out = ['// Made by expected.py. Don\'t edit by hand. The load goes at 0 s and the thing stays whole.',
           '// places: (seconds, metres from the unloaded place, plus = where the load had pushed it).',
           '// Tolerance 25%; for the places that is 25% of gives_m, as they pass through 0.', '[']
    print('give m, swings per second')
    for t in SWINGS:
        r = [chain(t, n) for n in (80, 160, 320)]; z = [swing(c) for c in r]; c = r[-1]
        print(f'{t[0]:21}', *(f"{x['give']:8.4f}" for x in r), '|', *(f'{x[0]:7.4f}' for x in z), '|', *(f"{p[1]/c['give']:6.3f}" for p in z[-1][1]))
        out.append(f"    ({inputs(t)} loss: {LOSS},\n     load_n: {g(c['F'])}, gives_m: {g(c['give'])}, swings_per_s: {g(z[-1][0])},\n     places: [{', '.join(f'({g(a)}, {g(b)})' for a, b in z[-1][1])}]),")
    open(os.path.join(HERE, 'swings.ron'), 'w').write('\n'.join(out + [']', '']))
