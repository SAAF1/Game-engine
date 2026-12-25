// Sails: a cloth settles in a steady wind once, while the model is made, and keeps that shape.
import { add, between, cross, random, restart, unit } from './detail.mjs';

const minus = (a, b) => add(a, b, -1), size = (v) => Math.hypot(...v), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const lerp = (a, b, t) => add(a, minus(b, a), t);
const COLUMNS = 18, ROWS = 14, CLOTH = 0.61; // sailcloth was woven about two feet wide

/**
 * `corners`: head left, head right, foot right, foot left. `held(u, v)` says which edges are tied to a spar or stay;
 * the two lower corners always are. `slack` is how much more cloth there is than the straight distance, across and down.
 * `roach` cuts the foot in an arc, as a share of the height. Returns the place at any (u, v), 0 to 1 across and down.
 */
export function settle(corners, wind, { held, slack = [1.05, 1.03], roach = 0, steps = 500 }) {
  const [a, b, c, d] = corners, W = COLUMNS + 1, count = W * (ROWS + 1), index = (i, j) => j * W + i;
  const flat = (u, v) => { const down = v * (1 - roach * 4 * u * (1 - u) * v); return lerp(lerp(a, b, u), lerp(d, c, u), down); };
  const place = Array.from({ length: count }, (_, k) => flat((k % W) / COLUMNS, Math.floor(k / W) / ROWS)), before = place.map((p) => [...p]);
  const fixed = place.map((_, k) => { const [i, j] = [k % W, Math.floor(k / W)]; return held(i / COLUMNS, j / ROWS) || (j === ROWS && (i === 0 || i === COLUMNS)); });
  const ties = [];
  const tie = (k, l, more, firm) => { if (!(fixed[k] && fixed[l])) ties.push([k, l, size(minus(place[k], place[l])) * more, firm]); };
  for (let j = 0; j <= ROWS; j++) for (let i = 0; i <= COLUMNS; i++) {
    if (i < COLUMNS) tie(index(i, j), index(i + 1, j), slack[0], 1);
    if (j < ROWS) tie(index(i, j), index(i, j + 1), slack[1], 1);
    if (i < COLUMNS && j < ROWS) { tie(index(i, j), index(i + 1, j + 1), slack[0], 0.25); tie(index(i + 1, j), index(i, j + 1), slack[0], 0.25); }
  }
  for (let step = 0; step < steps; step++) {
    const push = place.map(() => [0, -0.0012, 0]);
    for (let j = 0; j < ROWS; j++) for (let i = 0; i < COLUMNS; i++) {
      const four = [index(i, j), index(i + 1, j), index(i + 1, j + 1), index(i, j + 1)], n = cross(minus(place[four[2]], place[four[0]]), minus(place[four[3]], place[four[1]]));
      const l = size(n) || 1, f = (dot(n, wind) / l) * 0.0045;
      for (const k of four) for (let q = 0; q < 3; q++) push[k][q] += (n[q] / l) * f * 0.25;
    }
    for (let k = 0; k < count; k++) if (!fixed[k]) for (let q = 0; q < 3; q++) {
      const now = place[k][q]; place[k][q] += (now - before[k][q]) * 0.93 + push[k][q]; before[k][q] = now;
    }
    for (let round = 0; round < 6; round++) for (const [k, l, rest, firm] of ties) {
      const way = minus(place[l], place[k]), far = size(way);
      if (far <= rest || far < 1e-9) continue; // cloth pulls and never pushes
      const share = ((far - rest) / far) * firm, [m, n] = fixed[k] ? [0, 1] : fixed[l] ? [1, 0] : [0.5, 0.5];
      for (let q = 0; q < 3; q++) { place[k][q] += way[q] * share * m; place[l][q] -= way[q] * share * n; }
    }
  }
  // Smooth between the points of the settled net.
  const spline = (p, q, r, s, t) => q.map((_, k) => 0.5 * (2 * q[k] + (r[k] - p[k]) * t + (2 * p[k] - 5 * q[k] + 4 * r[k] - s[k]) * t * t + (3 * q[k] - p[k] - 3 * r[k] + s[k]) * t ** 3));
  const hold = (x, most) => Math.max(0, Math.min(most, x));
  return (u, v) => {
    const x = hold(u, 1) * COLUMNS, y = hold(v, 1) * ROWS, i = Math.min(COLUMNS - 1, Math.floor(x)), j = Math.min(ROWS - 1, Math.floor(y));
    const row = (n) => spline(...[-1, 0, 1, 2].map((o) => { const m = i + o; const at = (k) => place[index(k, hold(n, ROWS))]; return m < 0 ? lerp(at(1), at(0), 2) : m > COLUMNS ? lerp(at(COLUMNS - 1), at(COLUMNS), 2) : at(m); }), x - i);
    return spline(...[-1, 0, 1, 2].map((o) => { const n = j + o; return n < 0 ? lerp(row(1), row(0), 2) : n > ROWS ? lerp(row(ROWS - 1), row(ROWS), 2) : row(n); }), y - j);
  };
}

/** Draws a settled sail: separate cloths with doubled seams, reef bands with their points, and the rope around its edge. */
export function drawSail(m, name, shape, { wide, high, reefs = [], edge = 0.016 }) {
  m.drawn?.sails.push({ name, shape });
  const { level } = m, part = m.part('surface:canvas'), s = m.surface('surface:canvas'), cloths = Math.max(2, Math.round(wide / CLOTH)), seam = 0.06 / wide;
  const normal = (u, v) => { const e = 0.004, n = cross(minus(shape(u + e, v), shape(u - e, v)), minus(shape(u, v + e), shape(u, v - e))); return size(n) > 1e-12 ? unit(n) : unit(cross(minus(shape(0.9, 0.5), shape(0.1, 0.5)), minus(shape(0.5, 0.9), shape(0.5, 0.1)))); };
  const rows = [11, 8, 5][level], bands = level < 2 ? reefs : [], half = 0.075, lines = [...new Set([...Array.from({ length: rows + 1 }, (_, j) => j / rows), ...bands.flatMap((v) => [v - half / high, v - (half - 0.012) / high, v + (half - 0.012) / high, v + half / high])])].sort((a, b) => a - b).filter((v) => v >= 0 && v <= 1);
  const doubled = (v) => v < 0.12 / high || v > 1 - 0.12 / high || bands.some((b) => Math.abs(v - b) < (half - 0.006) / high);
  // Hands, ropes and weather have darkened the canvas near its edges.
  const handled = (u, v) => { const far = Math.min(u * wide, (1 - u) * wide, v * high, (1 - v) * high) / 0.9; return 0.13 * Math.max(0, 1 - far) ** 1.5; };
  const step = level === 2 ? Math.ceil(cloths / 5) : 1;
  for (const face of [1, -1]) for (let k = 0; k < cloths; k += step) {
    restart(`${name} cloth ${k}`);
    const id = random(), shift = [random(), random()], [from, to] = [k / cloths, Math.min(1, (k + step) / cloths)];
    // The seam is two layers thick, so less light comes through it.
    const across = level === 0 ? [[from, 0.17], [from + seam, 0.17], [from + seam * 1.05, 0.5], [(from + to) / 2, 0.5], [to, 0.5]] : level === 1 ? [[from, 0.17], [from + seam, 0.17], [from + seam * 1.05, 0.5], [to, 0.5]] : [[from, 0.46], [to, 0.5]];
    const first = part.p.length / 3;
    for (const v of lines) for (const [u, look] of across) {
      const n = normal(u, v).map((c) => c * face);
      m.vertex(part, shape(u, v), n, [(u * wide) / s.size + shift[0], (v * high) / s.size + shift[1]], [id, (level < 2 && doubled(v) ? Math.min(look, 0.24) : look) - handled(u, v)]);
    }
    const w = across.length;
    for (let j = 0; j + 1 < lines.length; j++) for (let i = 0; i + 1 < w; i++) { const a = first + j * w + i; part.index.push(a, a + 1, a + w + 1, a, a + w + 1, a + w); }
  }
  if (level === 2) return;
  restart(`${name} ropes`);
  const around = [], n = level ? 8 : 14;
  for (let i = 0; i < n; i++) around.push(shape(i / n, 0));
  for (let i = 0; i < n; i++) around.push(shape(1, i / n));
  for (let i = 0; i < n; i++) around.push(shape(1 - i / n, 1));
  for (let i = 0; i <= n; i++) around.push(shape(0, 1 - i / n));
  m.tube('surface:rope', around.filter((p, i) => !i || size(minus(p, around[i - 1])) > 1e-3), edge, { sides: level ? 3 : 4, look: 0.45 });
  if (level === 0) for (const v of bands) for (let k = 0; k < cloths; k++) for (const face of [1, -1]) {
    const u = (k + 0.5) / cloths, at = shape(u, v), out = normal(u, v).map((c) => c * face), low = shape(u + between(-0.12, 0.12) / wide, Math.min(1, v + between(0.3, 0.42) / high));
    m.tube('surface:rope', [add(at, out, 0.004), add(lerp(at, low, 0.4), out, 0.03), add(low, out, 0.016)], 0.007, { sides: 3, look: 0.45 });
  }
}
