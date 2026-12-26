import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { extents, rigging } from '../make-detailed-ship.mjs';

const library = fileURLToPath(new URL('../../../assets/surfaces', import.meta.url));
const minus = (a, b) => a.map((v, i) => v - b[i]), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/** Where from `a` to `b` the line goes through a triangle, 0 to 1, or null. */
function through(a, b, [p, q, r]) {
  const way = minus(b, a), u = minus(q, p), v = minus(r, p), h = cross(way, v), det = dot(u, h);
  if (Math.abs(det) < 1e-12) return null;
  const s = minus(a, p), i = dot(s, h) / det, k = cross(s, u), j = dot(way, k) / det, t = dot(v, k) / det;
  return i >= 0 && j >= 0 && i + j <= 1 && t >= 0 && t <= 1 ? t : null;
}

test('no rope and no other sail goes through a sail', () => {
  const { lines, sails } = rigging(library), N = 16, found = [];
  assert.equal(sails.length, 8);
  assert.ok(lines.length > 200);
  const cloth = sails.map(({ name, shape }) => {
    const at = Array.from({ length: N + 1 }, (_, j) => Array.from({ length: N + 1 }, (_, i) => shape(i / N, j / N))), triangles = [], edges = [];
    for (let j = 0; j <= N; j++) for (let i = 0; i <= N; i++) {
      if (i < N) edges.push([at[j][i], at[j][i + 1]]);
      if (j < N) edges.push([at[j][i], at[j + 1][i]]);
      if (i < N && j < N) triangles.push([at[j][i], at[j][i + 1], at[j + 1][i + 1]], [at[j][i], at[j + 1][i + 1], at[j + 1][i]]);
    }
    return { name, triangles, edges };
  });
  const say = (what, name, p) => found.push(`${what} goes through the ${name} at ${p.map((v) => v.toFixed(1))}`);
  for (const { name, triangles } of cloth) {
    for (const { kind, points } of lines) {
      const [first, last] = [points[0], points.at(-1)];
      for (let k = 0; k + 1 < points.length; k++) for (const triangle of triangles) {
        const t = through(points[k], points[k + 1], triangle);
        if (t === null) continue;
        const p = points[k].map((v, i) => v + (points[k + 1][i] - v) * t);
        // A line may be made fast to the sail it works, within a hand's breadth or two of its end.
        if (Math.min(Math.hypot(...minus(p, first)), Math.hypot(...minus(p, last))) > 0.3) say(`a ${kind} line from ${first.map((v) => v.toFixed(1))} to ${last.map((v) => v.toFixed(1))}`, name, p);
      }
    }
    for (const other of cloth) if (other.name !== name) for (const [a, b] of other.edges) for (const triangle of triangles) { const t = through(a, b, triangle); if (t !== null) say(`the ${other.name}`, name, a); }
  }
  assert.deepEqual([...new Set(found)], []);
});

test('no coarse level reaches outside the finest one', () => {
  const [finest, ...others] = extents(library);
  others.forEach((sections, i) => {
    for (const [name, [low, high]] of Object.entries(sections)) for (let k = 0; k < 3; k++) {
      // Ropes get a little stouter with distance.
      const out = Math.max(finest[name][0][k] - low[k], high[k] - finest[name][1][k]);
      assert.ok(out < 0.05, `level ${i + 1}: the ${name} reaches ${out.toFixed(2)} m further along ${'xyz'[k]}`);
    }
  });
});

test('no chain plate hangs in front of a gun port', () => {
  const { iron, ports } = rigging(library), found = new Set();
  let low = 0;
  for (let i = 0; i < iron.length; i += 3) {
    const [x, y, z] = iron.slice(i, i + 3);
    if (Math.abs(x) < 3) continue; // hoops on the masts
    low++;
    for (const [from, to] of ports) if (z > from - 0.05 && z < to + 0.05) found.add(`iron at ${x.toFixed(1)}, ${y.toFixed(1)}, ${z.toFixed(2)}`);
  }
  assert.ok(low > 100, 'the chain plates are gone');
  assert.deepEqual([...found], []);
});
