#!/usr/bin/env python3
"""Expected load, energy and flight of sticks snapped by a blow.

Worked out from the scenes alone, without the engine. Two ways:
 1. bending formulas (slow push, straight-line elastic until the strongest-
    bent fibre reaches the bending strength);
 2. a finite-element beam, first pushed slowly (checks 1), then really struck
    by a moving body, then let go at the break.
Needs numpy. Run: python3 expected.py
"""
import numpy as np

E, RHO, BEND, CRUSH, TEAR = 11.3e9, 720.0, 100e6, 18e6, 12000.0
G = E / 14  # assumed: not given; oak is stiffer along the grain than in shear
KAPPA = 5 / 6
ACROSS = 1.0e9  # assumed: squeeze stiffness across the grain, under the blow
WIDE = 0.1  # width of the striking face
LONG = 2.4

# name, thick (along the blow), broad, bolts, strike, mass, speed
SCENES = [
    ("A", 0.06, 0.06, (0.05, 0.40), 1.80, 12.0, 9.0),
    ("B", 0.05, 0.08, (0.05, 0.40), 0.90, 20.0, 8.0),
    ("C", 0.05, 0.05, (0.20, 2.20), 1.20, 15.0, 10.0),
    ("D", 0.06, 0.06, (0.05, 0.40), 1.80, 12.0, 1.0),
]


def by_formula(s, clamped):
    name, h, b, bolts, at, _, _ = s
    i, m = b * h**3 / 12, BEND * b * h**2 / 6
    if name == "C":
        # Middle push. Clamped: same largest moment at both ends and middle.
        span = bolts[1] - bolts[0]
        return (8 if clamped else 4) * m / span, m * m * span / (6 * E * i)
    arm = at - bolts[1]
    back = 0.0 if clamped else bolts[1] - bolts[0]  # part between the bolts
    return m / arm, m * m * (arm + back) / (6 * E * i)


class Beam:
    """Straight beam, bending and shear, consistent mass."""

    def __init__(self, h, b, x0, x1, size, shear=True):
        self.h, self.b, self.x0 = h, b, x0
        self.n = n = round((x1 - x0) / size)
        self.l = l = (x1 - x0) / n
        self.x = x0 + l * np.arange(n + 1)
        a, i = b * h, b * h**3 / 12
        p = 12 * E * i / (KAPPA * G * a * l * l) if shear else 0.0
        self.ke = E * i / (l**3 * (1 + p)) * np.array([
            [12, 6 * l, -12, 6 * l],
            [6 * l, (4 + p) * l * l, -6 * l, (2 - p) * l * l],
            [-12, -6 * l, 12, -6 * l],
            [6 * l, (2 - p) * l * l, -6 * l, (4 + p) * l * l]])
        me = RHO * a * l / 420 * np.array([
            [156, 22 * l, 54, -13 * l],
            [22 * l, 4 * l * l, 13 * l, -3 * l * l],
            [54, 13 * l, 156, -22 * l],
            [-13 * l, -3 * l * l, -22 * l, 4 * l * l]])
        me = me + RHO * i / (30 * l) * np.array([
            [36, 3 * l, -36, 3 * l],
            [3 * l, 4 * l * l, -3 * l, -l * l],
            [-36, -3 * l, 36, -3 * l],
            [3 * l, -l * l, -3 * l, 4 * l * l]])
        d = 2 * (n + 1)
        self.k, self.m = np.zeros((d, d)), np.zeros((d, d))
        for e in range(n):
            j = slice(2 * e, 2 * e + 4)
            self.k[j, j] += self.ke
            self.m[j, j] += me

    def node(self, x):
        return round((x - self.x0) / self.l)

    def face(self, at):
        """Even push over the striking face, as shares on the nodes."""
        g = np.zeros(2 * (self.n + 1))
        for x in at - WIDE / 2 + WIDE * (np.arange(200) + 0.5) / 200:
            e = min(int((x - self.x0) / self.l), self.n - 1)
            t = (x - self.x[e]) / self.l
            g[2 * e] += (1 - t) / 200
            g[2 * e + 2] += t / 200
        return g

    def held(self, bolts, clamped):
        out = []
        for x in bolts:
            out += [2 * self.node(x)] + ([2 * self.node(x) + 1] if clamped else [])
        return out

    def stress(self, u):
        """Outer-fibre stress at the two ends of every element."""
        ends = np.column_stack([u[0:-2:2], u[1:-2:2], u[2::2], u[3::2]])
        q = ends @ self.ke
        return np.abs(q[:, [1, 3]]) * 6 / (self.b * self.h**2)


def pushed_slowly(s, clamped, size, shear):
    _, h, b, bolts, at, _, _ = s
    bm = Beam(h, b, 0, LONG, size, shear)
    free = np.setdiff1d(np.arange(len(bm.k)), bm.held(bolts, clamped))
    g, u = bm.face(at), np.zeros(len(bm.k))
    u[free] = np.linalg.solve(bm.k[np.ix_(free, free)], g[free])
    f = BEND / bm.stress(u).max()
    return f, 0.5 * f * f * (u @ bm.k @ u)


class Blow:
    """Steps beam plus striker; they push on each other but never pull."""

    def __init__(self, bm, held, at, mass, dt):
        self.bm, self.dt = bm, dt
        d = len(bm.k)
        self.g = np.append(bm.face(at), -1.0)
        self.kc = ACROSS * bm.b * WIDE / bm.h
        self.free = np.setdiff1d(np.arange(d + 1), held)
        self.m = np.zeros((d + 1, d + 1))
        self.m[:d, :d] = bm.m
        self.m[d, d] = mass
        k = np.zeros_like(self.m)
        k[:d, :d] = bm.k
        ix = np.ix_(self.free, self.free)
        self.mm = self.m[ix]
        self.ks, self.inv = [], []
        for c in (0.0, self.kc):
            kk = (k + c * np.outer(self.g, self.g))[ix]
            self.ks.append(kk)
            self.inv.append(np.linalg.inv(self.mm + dt * dt / 4 * kk))

    def step(self, u, v):
        """Energy-keeping step (average acceleration)."""
        dt, f = self.dt, self.free
        x, w = u[f], v[f]
        on = int(self.g @ (u + 0.5 * dt * v) < 0)
        k = self.ks[on]
        w2 = self.inv[on] @ (self.mm @ w - dt * k @ x - dt * dt / 4 * (k @ w))
        u, v = u.copy(), v.copy()
        u[f], v[f] = x + dt / 2 * (w + w2), w2
        return u, v


def rigid_part(bm, v):
    """Kinetic energy of the flight and turning of the piece as a whole."""
    r = np.zeros((len(v), 2))
    r[0::2, 0] = 1
    r[0::2, 1], r[1::2, 1] = bm.x - bm.x.mean(), 1
    p = r.T @ bm.m @ v
    return 0.5 * p @ np.linalg.solve(r.T @ bm.m @ r, p)


def flight_limit(s, clamped):
    """All the bend sets free goes into the loose piece, which also has its
    share of the rest of the blow, swinging about the bolt with the striker."""
    name, h, b, bolts, at, mass, speed = s
    _, u = by_formula(s, clamped)
    line, blow = RHO * h * b, 0.5 * mass * speed**2
    if name == "C":  # two halves, each swinging on its own bolt
        half, over = at - bolts[0], bolts[0]
        felt = 2 * line * (half**3 + over**3) / 3 / half**2
    else:
        felt = line * (LONG - bolts[1])**3 / 3 / (at - bolts[1])**2
    return max(0, u - TEAR * h * b) + felt / (felt + mass) * max(0, blow - u)


def struck(s, clamped, size=0.025, dt=1e-5, follow=True):
    name, h, b, bolts, at, mass, speed = s
    bm = Beam(h, b, 0, LONG, size)
    bl = Blow(bm, bm.held(bolts, clamped), at, mass, dt)
    u, v = np.zeros(len(bm.k) + 1), np.zeros(len(bm.k) + 1)
    v[-1] = speed
    top, out = 0.0, {}
    for i in range(int(0.12 / dt)):
        u, v = bl.step(u, v)
        st = bm.stress(u[:-1])
        top = max(top, st.max())
        if top >= BEND or (v[-1] < 0 and bl.g @ u > 0):
            break
    out["peak"] = top
    if top < BEND:
        return out
    e, side = np.unravel_index(st.argmax(), st.shape)
    w = bm.x[e + side]
    x, y = u[:-1], v[:-1]
    out.update(ms=1e3 * (i + 1) * dt, where=w, stored=0.5 * x @ bm.k @ x,
               moving=0.5 * y @ bm.m @ y, striker=0.5 * mass * v[-1]**2)
    if not follow or name == "C":
        return out
    # Let go at the break; beyond it the stick is a free piece.
    cut = 2 * bm.node(w)
    pc = Beam(h, b, w, LONG, size)
    bl = Blow(pc, [], at, mass, dt)
    u, v = np.append(x[cut:], u[-1]), np.append(y[cut:], v[-1])
    first = rigid_part(pc, v[:-1])
    seen = [first]
    most = 0.5 * v[:-1] @ pc.m @ v[:-1]
    for _ in range(int(0.03 / dt)):
        u, v = bl.step(u, v)
        seen.append(rigid_part(pc, v[:-1]))
        most = max(most, 0.5 * v[:-1] @ pc.m @ v[:-1])
    # Flight and turning of the piece at the break and 30 ms on; its largest
    # kinetic energy with trembling counted; what the striker still has.
    out.update(at_break=first, later=seen[-1], most=most,
               striker_later=0.5 * mass * v[-1]**2)
    return out


if __name__ == "__main__":
    for s in SCENES:
        name, h, b, bolts, at, mass, speed = s
        blow, tear = 0.5 * mass * speed**2, TEAR * h * b
        print(f"\n{name}: blow {blow:.0f} J, one torn face {tear:.1f} J, "
              f"{RHO * h * b:.3f} kg/m")
        for c in (False, True):
            f, u = by_formula(s, c)
            print(f"  bolts {'clamp' if c else 'let it turn'}: formula {f:.0f} N, "
                  f"{u:.1f} J, less tearing {max(0, u - tear):.1f} J")
            if name != "D":
                print(f"    flight at most {flight_limit(s, c):.0f} J")
            for z, sh in ((0.05, False), (0.025, False), (0.0125, False), (0.0125, True)):
                f, u = pushed_slowly(s, c, z, sh)
                print(f"    slow, pieces {z * 1e3:.1f} mm{', shear' if sh else ''}: {f:.0f} N, {u:.1f} J")
            for z, dt in ((0.05, 2e-5), (0.025, 1e-5)):
                r = struck(s, c, z, dt, follow=z > 0.02)
                print(f"    struck, pieces {z * 1e3:.1f} mm: "
                      + ", ".join(f"{k} {v / 1e6 if k == 'peak' else v:.4g}" for k, v in r.items()))
