#!/usr/bin/env node
// Generates the shore of the ship-and-shore scene, in three models that share their surfaces:
//   shore      ground above and under water, and the simple rocks and bushes of the hills. One level, because it is
//              always all around the camera
//   beach      pebbles, grass, weed, driftwood and gear near the boathouse, with the finer rocks and bushes around it
//   boathouse  a stone boathouse with slip, winch and boat
// Axes as the ship of that scene has them: +X towards the sea, Y up from the sea, z along the shore.
import sharp from 'sharp';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document } from '@gltf-transform/core';
import { Parts, X, Y, Z, add, addParts, between, coil, cross, random, restart, unit } from './src/detail.mjs';
import { newIO } from './src/read.mjs';

const TAU = 2 * Math.PI, minus = (a, b) => add(a, b, -1), size = (v) => Math.hypot(...v), clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v)), mix = (a, b, t) => a + (b - a) * t, smooth = (t) => t * t * (3 - 2 * t);
/** The water's edge. The camera of view C stands 4 m inland of it at z = 18 and looks along the shore. */
const SHORE = -70, EYE = [SHORE - 4, 18];
export const HOUSE = [SHORE - 13, 1.6, 46];

// ---- The ground, one function for the picture, the collisions and the depth of the water.
/** Heights along the shore at z = -260, -130, -20, 90 and 260: sea floor, water's edge, top of the beach, bank, hills. */
const PROFILE = [[SHORE + 44, [-8, -8, -8, -8, -8]], [SHORE + 16, [-3, -3, -3, -3, -3]], [SHORE, [-0.1, 0.2, 0, 0.1, -0.2]], [SHORE - 16, [2.4, 2, 2.2, 2.6, 2.2]], [SHORE - 26, [5, 4, 3.2, 4.6, 6]], [SHORE - 130, [22, 17, 11, 15, 26]], [SHORE - 300, [30, 38, 24, 20, 34]]];
const ALONG = [-260, -130, -20, 90, 260];

function hash(x, z, k = 0) { let h = Math.imul(x, 0x8da6b343) ^ Math.imul(z, 0xd8163841) ^ Math.imul(k, 0xcb1ab31f); h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d); h = Math.imul(h ^ (h >>> 12), 0x297a2d39); return ((h ^ (h >>> 15)) >>> 0) / 2 ** 32; }
function noise(x, z, k = 0) {
  const [i, j] = [Math.floor(x), Math.floor(z)], [u, v] = [smooth(x - i), smooth(z - j)];
  return mix(mix(hash(i, j, k), hash(i + 1, j, k), u), mix(hash(i, j + 1, k), hash(i + 1, j + 1, k), u), v) * 2 - 1;
}
const layered = (x, z, k) => noise(x, z, k) * 0.6 + noise(x * 2.1, z * 2.1, k + 1) * 0.28 + noise(x * 4.3, z * 4.3, k + 2) * 0.12;

const LEAST_GULLY = 3.4;
/** 0 on open slopes to 1 along the bed of a gully. They run down to the beach and wind a little. */
function gully(x, z) {
  const across = (q) => { const winding = q + 9 * noise(x * 0.025, q * 0.012, 60) + 3 * noise(x * 0.09, 7, 61); return noise(winding * 0.034, 3.7, 64) + 0.35 * noise(winding * 0.09, x * 0.012, 65); };
  // At least a few metres from the bed to the edge, or the walls get steeper than the drawn triangles and the height map can follow.
  return smooth(clamp(1 - Math.abs(across(z)) / Math.max(0.17, LEAST_GULLY * Math.abs(across(z + 0.5) - across(z - 0.5)))));
}

export function ground(x, z) {
  const i = clamp(ALONG.findIndex((q) => q > z) - 1, 0, 3) + (z >= 260 ? 3 : 0), a = Math.min(3, i), t = smooth(clamp((z - ALONG[a]) / (ALONG[a + 1] - ALONG[a])));
  const at = PROFILE.map(([px, h]) => [px, mix(h[a], h[a + 1], t)]);
  let k = at.findIndex(([px], n) => n > 0 && px <= x);
  if (k < 0) k = at.length - 1;
  const f = clamp((at[k - 1][0] - x) / (at[k - 1][0] - at[k][0]));
  let y = mix(at[k - 1][1], at[k][1], f);
  const inland = SHORE - x;
  // Storms leave a ridge of pebbles along the top of the beach, and the waves leave shallow scallops.
  y += 0.16 * Math.exp(-(((inland - 11 - noise(z * 0.06, 3) * 1.5) / 1.6) ** 2)) + 0.05 * Math.sin(z * 0.75 + noise(z * 0.1, 9) * 3) * Math.exp(-(((inland - 3) / 3) ** 2));
  y += 0.06 * layered(x * 0.5, z * 0.5, 20);
  const hill = smooth(clamp((inland - 17) / 25));
  y += layered(x * 0.09, z * 0.09, 30) * mix(0.02, 0.9, hill) + layered(x * 0.02, z * 0.02, 40) * 5 * smooth(clamp((inland - 40) / 90));
  // Broken ground starts above the bank, so that the beach and the house keep the outline agreed with the scene.
  const broken = smooth(clamp((inland - 25) / 22));
  y -= gully(x, z) * 2.8 * broken;
  // Ledges: here and there the slope goes in steps, where harder rock comes through.
  const firm = smooth(clamp((noise(x * 0.018, z * 0.03, 62) - 0.05) * 2.6)) * broken, step = 1.7, k2 = y / step + 0.25 * noise(x * 0.05, z * 0.05, 63), part = k2 - Math.floor(k2);
  y += firm * step * (smooth(clamp((part - 0.35) / 0.3)) - part) * 0.85;
  // Level ground for the house, and a bed for its slip.
  const [hx, , hz] = HOUSE, out = Math.max(Math.abs(x - hx) - 6.2, Math.abs(z - hz) - 4.0, 0);
  if (out < 2.5) y = mix(1.55, y, smooth(out / 2.5));
  if (x > hx + 5 && x < hx + 18 && Math.abs(z - hz) < 3) y = mix(1.6 - ((x - hx - 5) / 12) * 2.5 + 0.1, y, smooth(clamp((Math.abs(z - hz) - 1.8) / 1.2)));
  return y;
}
const normalAt = (x, z, e = 0.2) => unit([ground(x - e, z) - ground(x + e, z), 2 * e, ground(x, z - e) - ground(x, z + e)]);

/** Numbers from `a` to `b`, `fine` apart around the middle part and further apart towards the ends, `most` at most. */
function spread(a, from, to, b, fine, most = Infinity, growth = 1.22) {
  const list = [];
  for (let v = from; v < to + 1e-6; v += fine) list.push(v);
  for (let v = to, s = fine; v < b;) { s = Math.min(most, s * growth); v = Math.min(b, v + s); list.push(v); }
  for (let v = from, s = fine; v > a;) { s = Math.min(most, s * growth); v = Math.max(a, v - s); list.unshift(v); }
  return list;
}

/** Where grass begins, metres from the water's edge. */
const grassFrom = (z) => 15.5 + noise(z * 0.11, 50) * 2.2 + noise(z * 0.5, 51) * 0.9;

/** Light and dark, green and dry stretches of hill. The surface shader reads it as it does the number of a plank. */
const shade = (kind, x, z) => (kind === 'turf' ? 0.48 + 0.06 * clamp(1.6 * layered(x * 0.035, z * 0.035, 95) + 0.5 * noise(x * 0.3, z * 0.3, 96), -1, 1) : 0.5);

/** How much shows through: earth where the grass has worn away on steep places and in gullies, sand and grit between the pebbles. */
function bare(kind, x, z) {
  const inland = SHORE - x;
  if (kind === 'turf') return clamp((0.93 - normalAt(x, z, 0.8)[1]) * 5.5 + gully(x, z) * 0.55 + 0.5 * layered(x * 0.06, z * 0.06, 97) - 0.12 + 0.5 * clamp(1 - (inland - grassFrom(z)) / 3));
  // Fine stuff lies at the water's edge and below it, and in drifts higher up.
  return clamp(smooth(clamp((3.2 - inland + noise(z * 0.25, 98) * 1.2) / 2.5)) * 0.85 + clamp(layered(x * 0.35, z * 0.16, 99) * 1.9 - 0.28) + 0.75 * clamp((inland - 13) / 5));
}

/** The ground as it is drawn: two nets of points. `at(row, z)` is a point, and `skip` says that nobody sees a cell. */
const ZS = spread(-260, 13, 60, 260, 0.95, 5), DEEP = 285, turfEdge = (z) => SHORE - grassFrom(z);
const NETS = {
  // A cell goes only when its near side is well under the grass at both ends, or a slit would open between the two.
  pebbles: { rows: spread(-96, -90, -65, -26, 0.95, 4.8), at: (x, z) => [x, ground(x, z), z], skip: (i, j) => { const x = NETS.pebbles.rows[i + 1]; return [ZS[j], ZS[j + 1]].every((z) => turfEdge(z) - x > 1.6); } },
  // The turf's rows follow its own edge, so that it is a smooth line, and dip under the pebbles there.
  turf: { rows: spread(0, 0, 8, DEEP, 0.95, 7), at: (s, z) => { const x = turfEdge(z) - (turfEdge(z) + 370) * (s / DEEP); return [x, ground(x, z) + 0.05 * clamp(s / 1.5) - 0.04, z]; }, skip: () => false },
};

function land(m) {
  const sizes = { pebbles: 2.16, turf: 2.0 };
  for (const [kind, { rows, at, skip }] of Object.entries(NETS)) {
    const part = m.part(`surface:${kind}`), made = new Map();
    const corner = (i, j) => {
      const key = i * 10000 + j;
      if (!made.has(key)) { const [x, y, z] = at(rows[i], ZS[j]); made.set(key, m.vertex(part, [x, y, z], normalAt(x, z), [x / sizes[kind], z / sizes[kind]], [shade(kind, x, z), 0.5 - 0.5 * bare(kind, x, z)])); }
      return made.get(key);
    };
    for (let i = 0; i + 1 < rows.length; i++) for (let j = 0; j + 1 < ZS.length; j++) {
      if (skip(i, j)) continue;
      const [p, q, r, s] = [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)];
      part.index.push(p, q, r, p, r, s);
    }
  }
}

/** The height of the drawn ground. Far from the house its triangles are metres wide and miss the bumps of `ground`, so what stands there goes by this. */
export function drawn(x, z) {
  const j = clamp(ZS.findIndex((q) => q > z) - 1, 0, ZS.length - 2), v = (z - ZS[j]) / (ZS[j + 1] - ZS[j]);
  let top = -Infinity;
  for (const net of Object.values(NETS)) {
    const { rows, skip } = net, made = (net.made ??= []), point = (i, j) => (made[i * ZS.length + j] ??= net.at(rows[i], ZS[j]));
    // Along this z each row crosses at one place, and the places run in one direction.
    const across = (i) => mix(point(i, j)[0], point(i, j + 1)[0], v), sign = Math.sign(across(1) - across(0));
    let i = 0, end = rows.length - 1;
    if ((x - across(0)) * sign < 0 || (x - across(end)) * sign > 0) continue;
    while (end - i > 1) { const middle = (i + end) >> 1; if ((x - across(middle)) * sign >= 0) i = middle; else end = middle; }
    if (skip(i, j)) continue;
    const [p, q, r, s] = [point(i, j), point(i, j + 1), point(i + 1, j + 1), point(i + 1, j)];
    for (const [a, b, c] of [[p, q, r], [p, r, s]]) {
      const area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]), u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / area, w = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / area;
      if (u > -1e-9 && w > -1e-9 && u + w < 1 + 1e-9) top = Math.max(top, a[1] + u * (b[1] - a[1]) + w * (c[1] - a[1]));
    }
  }
  return top;
}

// ---- Stones.
const PHI = (1 + Math.sqrt(5)) / 2;
/** A ball of triangles: 20, 80, 320 … */
const BALLS = [];
function ball(level) {
  if (BALLS[level]) return BALLS[level];
  if (!level) {
    const p = [[-1, PHI, 0], [1, PHI, 0], [-1, -PHI, 0], [1, -PHI, 0], [0, -1, PHI], [0, 1, PHI], [0, -1, -PHI], [0, 1, -PHI], [PHI, 0, -1], [PHI, 0, 1], [-PHI, 0, -1], [-PHI, 0, 1]].map(unit);
    return (BALLS[0] = { p, t: [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]] });
  }
  const from = ball(level - 1), p = [...from.p], t = [], halves = new Map();
  const half = (a, b) => { const key = a < b ? `${a},${b}` : `${b},${a}`; if (!halves.has(key)) { halves.set(key, p.length); p.push(unit(add(p[a], p[b]))); } return halves.get(key); };
  for (const [a, b, c] of from.t) { const [d, e, f] = [half(a, b), half(b, c), half(c, a)]; t.push([a, d, f], [d, b, e], [f, e, c], [d, e, f]); }
  return (BALLS[level] = { p, t });
}

/** One stone: `r` its three half sizes, turned about Y by `turn` and tipped by `tip`. `rough` 0 is a pebble, 1 a broken rock. */
function stone(m, material, at, r, options = {}) {
  const { rough = 0, detail = 0 } = options, part = m.part(material), s = m.surface(material), { t } = ball(detail), id = random(), salt = Math.floor(random() * 1e6), first = part.p.length / 3, shift = [random(), random()], place = stonePoints(r, salt, options);
  const normals = place.map(() => [0, 0, 0]);
  for (const [a, b, d] of t) { const n = cross(minus(place[b], place[a]), minus(place[d], place[a])); for (const v of [a, b, d]) normals[v] = add(normals[v], n); }
  // The picture is wrapped on from above and the sides at once, which stretches least on flat stones.
  place.forEach((v, i) => { const n = unit(normals[i]); m.vertex(part, add(at, v), n, [(v[0] + v[1] * 0.7) / s.size + shift[0], (v[2] + v[1] * 0.7) / s.size + shift[1]], [id, rough ? 0.5 + 0.12 * n[1] : 0.5]); });
  for (const [a, b, d] of t) part.index.push(first + a, first + b, first + d);
}
/** The corners of a stone around its middle. `salt` is what makes each one different. */
function stonePoints(r, salt, { turn = 0, tip = 0, rough = 0, detail = 0 } = {}) {
  const { p } = ball(detail);
  const [c, q, ct, st] = [Math.cos(turn), Math.sin(turn), Math.cos(tip), Math.sin(tip)];
  return p.map((v) => {
    let k = 1 + (0.1 + 0.25 * rough) * noise(v[0] * 1.3 + v[1] * 1.7 + 5, v[2] * 1.3 - v[1] * 0.9, salt);
    if (rough) k += rough * (0.13 * noise(v[0] * 3.1 + v[1] * 2.3, v[2] * 3.1 + v[1] * 1.1, salt + 1) + 0.06 * noise(v[0] * 7 + v[1] * 5, v[2] * 7 - v[1] * 3, salt + 2));
    // Broken rock is flat in places: cut by a few planes.
    if (rough) for (let n = 0; n < 5; n++) { const d = unit([hash(salt, n, 1) - 0.5, hash(salt, n, 2) - 0.35, hash(salt, n, 3) - 0.5]), far = (v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) * k; if (far > 0.72) k *= 0.72 / far; }
    const [x, y, z] = [v[0] * r[0] * k, v[1] * r[1] * k, v[2] * r[2] * k], [x2, y2] = [x * ct - y * st, x * st + y * ct];
    return [x2 * c + z * q, y2, -x2 * q + z * c];
  });
}

/** Rocks big enough to stop someone, for the picture and the collisions: x, z, size. */
const ROCKS = (() => {
  restart('rocks');
  const list = [[-71.5, 33.5, 0.75], [-69.8, 35.2, 1.05], [-68.6, 32.6, 0.6], [-66.5, 36.5, 0.9], [-72.2, 63.0, 1.2], [-69.0, 66.0, 1.7], [-66.0, 61.0, 1.0], [-74.5, 70.0, 1.5], [-68.0, 74.0, 2.2], [-63.5, 78.0, 1.8], [-70.6, 68.2, 0.7], [-86.2, 27.4, 0.55]].map((r) => [...r, random() * TAU]);
  const clear = (x, z) => Math.hypot(x - EYE[0], z - EYE[1]) > 9 && !(z > 24 && z < 62 && x < -70 && x > -90) && Math.hypot(x - HOUSE[0], z - HOUSE[2]) > 10;
  // Rock comes through where the slope is steep: outcrops along ledges, all layered the same way, with fallen pieces below.
  let made = 0;
  for (let k = 0; k < 900 && made < 40; k++) {
    const x = -88 - 150 * random() ** 1.5, z = between(-190, 240), steep = 1 - normalAt(x, z, 1.5)[1];
    if (steep < 0.035 + 0.06 * random() || !clear(x, z)) continue;
    made++;
    const big = between(0.9, 2.6) * (x < -110 ? 1.3 : 1), n = normalAt(x, z, 1.5), along = [-n[2], n[0]], l = Math.hypot(...along) || 1, count = Math.floor(between(3, 8));
    for (let i = 0; i < count; i++) {
      const t = (i - (count - 1) / 2) * big * 1.05 + between(-0.5, 0.5), down = i % 3 === 2 ? between(1.5, 4) * big : between(-0.4, 0.4) * big, px = x + (along[0] / l) * t + n[0] * down * 2, pz = z + (along[1] / l) * t + n[2] * down * 2;
      if (clear(px, pz)) list.push([px, pz, big * (i % 3 === 2 ? between(0.2, 0.45) : between(0.55, 1)), Math.atan2(along[1], along[0]) + between(-0.25, 0.25)]);
    }
  }
  // A few loose ones on the beach.
  for (let k = 0; k < 16; k++) { const z = between(-110, 200), x = between(-73, -64); if (clear(x, z)) for (let i = 0; i < 3; i++) list.push([x + between(-2, 2), z + between(-2, 2), between(0.35, 1.3) / (i + 1), random() * TAU]); }
  // Big ones that the ice left behind stand on the grass, alone or two and three together.
  for (let k = 0, made = 0; k < 200 && made < 14; k++) {
    const x = -95 - 95 * random(), z = between(-150, 215);
    if (!clear(x, z) || normalAt(x, z, 1.5)[1] < 0.93) continue;
    made++;
    for (let i = 0, big = between(1.5, 2.7); i < 1 + Math.floor(random() * 2.6); i++) list.push([x + i * between(-1, 1) * big, z + i * big * 1.9, big / (1 + 0.45 * i), random() * TAU, true]);
  }
  return list;
})();
/** Where a rock lies, how big it is and how it is turned. More than half of most is in the ground, and a third of those that stand. */
function rockAt(k) {
  const [x, z, r, turn, stands] = ROCKS[k];
  restart(`rock ${k}`);
  if (stands) return { at: [x, drawn(x, z) + r * between(0.2, 0.35), z], half: [r * between(1.0, 1.3), r * between(0.75, 0.95), r * between(0.8, 1.0)], options: { turn: -turn, tip: between(-0.15, 0.15), rough: 1 } };
  return { at: [x, drawn(x, z) - r * between(0.02, 0.2), z], half: [r * between(1.0, 1.5), r * between(0.5, 0.8), r * between(0.7, 1.0)], options: { turn: -turn, tip: 0.18 + between(-0.08, 0.08), rough: 1 } };
}
/** The corners of a rock as it is drawn at `detail`, in the model's axes. The collision shape is the hull of these. */
export function rockCorners(k, detail) {
  const { at, half, options } = rockAt(k);
  random(); // the number that its color gets
  return stonePoints(half, Math.floor(random() * 1e6), { ...options, detail }).map((p) => add(at, p));
}
/** Rocks with collisions. Smaller ones are stepped over. */
export const solidRocks = () => ROCKS.map(([x, z, r], k) => ({ k, r, close: byTheHouse(x, z) })).filter(({ r }) => r > 0.45);

/** Whether something belongs to the beach model, which has levels, or to the shore, which draws it simply. */
const byTheHouse = (x, z) => x > -112 && z > -12 && z < 88;
/** How finely a rock is drawn at the finest level. Its collision shape is made from the same corners. */
export function rockDetail(k) {
  const [x, z, r] = ROCKS[k];
  if (!byTheHouse(x, z)) return r > 1.2 ? 1 : 0;
  return Math.hypot(x - EYE[0], z - EYE[1]) < 13 ? 3 : r > 0.6 ? 2 : 1;
}
function rocks(m, close) {
  ROCKS.forEach(([x, z], k) => {
    if (byTheHouse(x, z) !== close) return;
    const { at, half, options } = rockAt(k);
    stone(m, 'surface:rock', at, half, { ...options, detail: Math.max(0, rockDetail(k) - m.level) });
  });
}

/** Gorse and heather: ragged clumps that keep to hollows, the lee of rocks and the foot of the slope. */
function scrub(m, close) {
  let made = 0;
  for (let k = 0; k < 6000 && made < 340; k++) {
    restart(`scrub ${k}`);
    const x = -88 - 165 * random() ** 1.3, z = between(-230, 245), patch = noise(x * 0.028, z * 0.028, 110) + 0.45 * noise(x * 0.11, z * 0.11, 111) + 0.35 * gully(x, z);
    if (patch < 0.24 + 0.3 * random() || SHORE - x < grassFrom(z) + 2.5 || Math.hypot(x - HOUSE[0], z - HOUSE[2]) < 9) continue;
    made++;
    if (byTheHouse(x, z) !== close) continue;
    const r = between(0.5, 1.45), part = m.part(random() < 0.3 ? 'surface:turf/heather' : 'surface:turf/gorse'), { p, t } = ball(close ? Math.max(0, 2 - m.level) : 0), id = random(), first = part.p.length / 3, base = drawn(x, z), wide = between(1.0, 1.7), high = between(0.55, 0.85);
    // Every point of the ball sticks out a different way, which gives a ragged outline and broken light.
    const place = p.map((v, i) => { const k2 = 1 + 0.42 * (hash(i, k, 7) - 0.5) + 0.25 * noise(v[0] * 2 + k, v[2] * 2, 112); return [x + v[0] * r * wide * k2, base + (v[1] * high + 0.12) * r * k2, z + v[2] * r * wide * k2]; });
    place.forEach((v, i) => { const n = unit(add(add(p[i], Y, 0.5), [hash(i, k, 8) - 0.5, hash(i, k, 9) - 0.5, hash(i, k, 10) - 0.5], 1.1)); m.vertex(part, v, n, [v[0] * 0.9 + v[1] * 0.5, v[2] * 0.9 + v[1] * 0.5], [0.42 + 0.12 * id, 0.5]); });
    for (const [a, b, c] of t) if (place[a][1] > base - 0.3 || place[b][1] > base - 0.3) part.index.push(first + a, first + b, first + c);
  }
}

/** Where the slip's sleepers lie. */
const onSlip = (x, z) => x > HOUSE[0] + 4.8 && x < HOUSE[0] + 18 && Math.abs(z - HOUSE[2]) < 1.85;

function pebbles(m) {
  const { level } = m, colors = ['grey', 'grey', 'tan', 'dark', 'grey', 'tan'];
  // Many small ones at the camera's feet, fewer and larger ones further on; the scan carries on below them.
  const zones = [[19.5, 23.5, -79.5, -70, 22, 0.85], [23.5, 29, -82, -69, 9, 1.1], [29, 37, -84, -69, 3.5, 1.4], [37, 56, -80, -69, 2, 1.7], [13, 19.5, -80, -69, 1.6, 1.4]];
  zones.forEach(([z0, z1, x0, x1, dense, big], n) => {
    const count = Math.round((z1 - z0) * (x1 - x0) * dense);
    for (let k = 0; k < count; k++) {
      restart(`pebble ${n} ${k}`);
      const x = between(x0, x1), z = between(z0, z1), r = 0.022 * big * (1 + 2.6 * random() ** 5) + random() * 0.012;
      // Waves sort them: they lie in drifts.
      if (noise(x * 0.5, z * 0.35, 60) < -0.25 + random() * 0.5 - 0.25 || SHORE - x > grassFrom(z) - 1) continue;
      if (level === 1 && r < 0.055) continue;
      if (level === 2 && r < 0.09) continue;
      if ((Math.abs(x - HOUSE[0]) < 5.6 && Math.abs(z - HOUSE[2]) < 3.6) || onSlip(x, z)) continue;
      const round = [r * between(0.95, 1.5), r * between(0.5, 0.75), r * between(0.8, 1.15)];
      stone(m, `surface:stone/${colors[Math.floor(random() * colors.length)]}`, [x, ground(x, z) + round[1] * between(0.15, 0.6), z], round, { turn: random() * TAU, tip: between(-0.3, 0.3), detail: level === 0 && n < 2 && r > 0.07 ? 1 : 0 });
    }
  });
}

/** Blades bend over and are drawn from both sides. */
function grass(m) {
  const { level } = m, tufts = [880, 420, 0][level];
  for (let k = 0; k < tufts; k++) {
    restart(`tuft ${k}`);
    if (level === 0 && k % 3 === 0 && k > 420) continue;
    const near = k % 3 !== 0, z = near ? between(19, 60) : between(-10, 95), inland = grassFrom(z) - 0.9 + Math.abs(random() + random() - 0.6) * (near ? 7 : 15), x = SHORE - inland, dry = random() < 0.35;
    if (Math.abs(x - HOUSE[0]) < 5.7 && Math.abs(z - HOUSE[2]) < 3.7) continue;
    const part = m.part(dry ? 'surface:turf/dry' : 'surface:turf/blade'), blades = level ? 6 : 7, tall = between(0.16, 0.42) * (dry ? 1.25 : 1), id = random();
    for (let b = 0; b < blades; b++) {
      const a = random() * TAU, foot = [x + Math.cos(a) * random() * 0.13, 0, z + Math.sin(a) * random() * 0.13], h = tall * between(0.6, 1.1), lean = between(0.2, 0.75) * h, w = level ? 0.013 : 0.0075, side = [-Math.sin(a) * w, 0, Math.cos(a) * w], out = [Math.cos(a), 0, Math.sin(a)];
      foot[1] = ground(foot[0], foot[2]) - 0.02;
      const middle = add(add(foot, out, lean * 0.35), Y, h * 0.62), tip = add(add(foot, out, lean), Y, h), n = unit(add(Y, out, -0.6));
      for (const face of [1, -1]) {
        const q = [[add(foot, side), 0], [add(foot, side, -1), 0], [add(middle, side, 0.7), 0.6], [add(middle, side, -0.7), 0.6], [tip, 1]].map(([p, v]) => m.vertex(part, p, unit(add(Y, n, 0.8 * face)), [id * 7 + v * 0.02, b * 0.13 + v * 0.2], [id, 0.42 + 0.08 * v]));
        const tri = [[0, 1, 3], [0, 3, 2], [2, 3, 4]]; for (const [i, j, l] of tri) part.index.push(...(face > 0 ? [q[0 + i], q[j], q[l]] : [q[i], q[l], q[j]]));
      }
    }
  }
}

/** What the last high tide left: weed in a broken line, and wood. */
function tideline(m) {
  const { level } = m;
  if (level < 2) for (let k = 0; k < (level ? 90 : 210); k++) {
    restart(`weed ${k}`);
    const z = between(17, 66), inland = 5.0 + noise(z * 0.2, 70) * 0.7 + (random() + random() - 1) * 0.55, x = SHORE - inland, part = m.part('surface:turf/weed'), id = random();
    if (noise(z * 0.45, 71) < -0.35 || Math.abs(z - HOUSE[2]) < 2.2) continue;
    for (let b = 0; b < 4; b++) {
      let [px, pz, a] = [x + between(-0.1, 0.1), z + between(-0.1, 0.1), random() * TAU]; const w = between(0.012, 0.03), first = part.p.length / 3, n = 5;
      for (let i = 0; i <= n; i++) {
        const y = ground(px, pz) + 0.022 + 0.018 * Math.sin(i * 1.9 + b), side = [-Math.sin(a) * w * (1 - (i / n) ** 3), 0, Math.cos(a) * w * (1 - (i / n) ** 3)];
        for (const f of [1, -1]) m.vertex(part, add([px, y, pz], side, f), unit([side[0] * 14 * f, 1, side[2] * 14 * f]), [i * 0.1, f * 0.02 + id], [id, 0.5]);
        px += Math.cos(a) * 0.085; pz += Math.sin(a) * 0.085; a += between(-0.7, 0.7);
      }
      for (let i = 0; i < n; i++) { const q = first + i * 2; part.index.push(q, q + 1, q + 3, q, q + 3, q + 2); }
    }
  }
  const logs = [[-76.4, 27.2, 2.6, 0.1, 0.5], [-74.9, 31.4, 1.5, 0.06, 2.0], [-77.6, 34.6, 3.6, 0.15, 1.25], [-75.6, 24.0, 0.9, 0.035, 2.6], [-76.0, 53.5, 2.4, 0.09, 0.9], [-75.2, 21.6, 0.55, 0.022, 0.3]];
  logs.forEach(([x, z, long, r, turn], k) => {
    restart(`log ${k}`);
    const way = [Math.sin(turn), 0, Math.cos(turn)], side = cross(way, Y), n = level === 2 ? 4 : 12, bend = between(-0.12, 0.12) * long, points = Array.from({ length: n + 1 }, (_, i) => { const t = i / n; return add(add([x, 0, z], way, (t - 0.5) * long), side, bend * Math.sin(t * Math.PI)); });
    // Wood is stiff: it lies along the slope of the ground under it, a little sunk in.
    const under = points.map((p) => ground(p[0], p[2])), middle = under.reduce((a, b) => a + b) / (n + 1), slope = under.reduce((sum, y, i) => sum + (y - middle) * (i / n - 0.5), 0) / points.reduce((sum, _, i) => sum + (i / n - 0.5) ** 2, 0);
    points.forEach((p, i) => { p[1] = middle + slope * (i / n - 0.5) + r * 0.45; });
    m.tube('surface:deck', points, (t) => r * (1 - 0.45 * t) * (1 + 0.13 * Math.sin(t * 23 + k)) * (t < 0.001 || t > 0.999 ? 0.5 : 1), { sides: [10, 6, 4][level], look: 0.56 });
    if (level < 2 && r > 0.05) for (let b = 0; b < 3; b++) { const i = 3 + b * 3, a = points[i], up = unit(add(add(Y, side, between(-1.2, 1.2)), way, 0.8)); m.tube('surface:deck', [a, add(a, up, r * 1.8), add(add(a, up, r * 3.2), Y, r * 0.5)], (t) => r * 0.32 * (1 - 0.6 * t), { sides: 5, look: 0.56 }); }
  });
}

/** Posts with rope, barrels, a rowing boat, and a net drying on a rail. */
function gear(m) {
  const { level } = m, on = (x, z, up = 0) => [x, ground(x, z) + up, z];
  const posts = [[-73.2, 39.2], [-73.6, 42.3], [-72.6, 50.6]];
  posts.forEach(([x, z], k) => {
    restart(`post ${k}`);
    const foot = on(x, z, -0.3), tip = add(foot, unit([between(-0.08, 0.08), 1, between(-0.08, 0.08)]), 1.35), way = unit(minus(tip, foot));
    m.lathe('surface:tarred', foot, way, [[0, 0.13], [0.7, 0.125], [1.2, 0.12], [1.3, 0.1], [1.33, 0.0001]], { sides: 14, wear: 0.9 });
    const turns = [], r = 0.145; for (let i = 0; i <= 44; i++) { const a = (i / 14.5) * TAU; turns.push(add(add(foot, way, 0.86 + i * 0.0034), [Math.cos(a) * r, 0, Math.sin(a) * r])); }
    if (level === 0 && k === 0) m.rope(turns, 0.017); else m.lathe('surface:rope', add(foot, way, 0.85), way, [[0, 0.13], [0, 0.16], [0.16, 0.16], [0.16, 0.13]], { sides: 12 });
  });
  const sag = (a, b, drop) => Array.from({ length: 9 }, (_, i) => { const t = i / 8, p = add(a, minus(b, a), t); p[1] = Math.max(p[1] - drop * 4 * t * (1 - t), ground(p[0], p[2]) + 0.02); return p; });
  m.rope(sag(on(-73.2, 39.2, 0.62), on(-73.6, 42.3, 0.62), 0.55), 0.017);
  m.rope([on(-73.2, 39.2, 0.6), on(-73.6, 38.4, 0.03), on(-74.6, 37.0, 0.03), on(-76.6, 35.4, 0.03), inBoat(0, 0.66, -2.2)], 0.014);
  restart('coil on the beach'); m.at(on(-74.4, 36.0, 0.0), X, 1, () => coil(m, [0, 0.02, 0], 0.3, level ? 3 : 5, 0.024));

  for (const [k, x, z, tipped] of [[0, -80.4, 41.0, 0], [1, -81.2, 41.35, 0], [2, -79.5, 40.2, 1]]) {
    restart(`barrel ${k}`);
    const way = tipped ? unit(minus(on(x + 0.31, z + 0.78), on(x, z))) : Y, foot = tipped ? add(on(x, z), normalAt(x, z, 0.6), 0.27) : on(x, z, -0.02), staves = [[0, 0.0001], [0.02, 0.22], [0.0, 0.225], [0.0, 0.24], [0.2, 0.28], [0.42, 0.3], [0.64, 0.28], [0.84, 0.24], [0.84, 0.225], [0.82, 0.22], [0.82, 0.0001]];
    m.lathe('surface:deck', foot, way, staves, { sides: 22, wear: 0.8 });
    for (const [h, r] of [[0.06, 0.25], [0.24, 0.287], [0.56, 0.29], [0.75, 0.256]]) m.lathe('surface:iron', add(foot, way, h), way, [[0, r], [0.003, r + 0.006], [0.04, r + 0.006], [0.043, r]], { sides: 22, wear: 0.5 });
  }

  boat(m);

  // A net over a rail between two forked posts.
  const [a, b] = [on(-83.2, 33.4), on(-82.0, 36.6)], top = [a, b].map((p) => add(p, Y, 1.35));
  restart('net rail');
  for (const p of [a, b]) m.tube('surface:deck', [add(p, Y, -0.2), add(p, Y, 1.4)], 0.045, { sides: level ? 4 : 8, look: 0.56 });
  const along = unit(minus(top[1], top[0])); m.tube('surface:deck', [add(top[0], along, -0.25), add(top[1], along, 0.25)], 0.035, { sides: level ? 4 : 8, look: 0.56 });
  if (level < 2) {
    const [nu, nv] = level ? [10, 5] : [34, 15], out = cross(along, Y), long = size(minus(top[1], top[0]));
    const at = (u, v) => { const drape = 0.17 * Math.sin(u * 9 + 1) * v + 0.05 * Math.sin(u * 23), down = v * (1.02 + 0.16 * Math.sin(u * 7)); const p = add(add(add(top[0], along, u * long), out, 0.045 + drape * 0.7 + v * 0.12), Y, 0.04 - down * 1.18); p[1] = Math.max(p[1], ground(p[0], p[2]) + 0.03); return p; };
    for (let i = 0; i <= nu; i++) m.tube('surface:rope/net', Array.from({ length: nv + 1 }, (_, j) => at((i + 0.5 * (j % 2)) / (nu + 0.5), j / nv)), 0.0035 * (level ? 2 : 1), { sides: 3, look: 0.47 });
    for (let i = 0; i <= nu; i++) m.tube('surface:rope/net', Array.from({ length: nv + 1 }, (_, j) => at((i + 0.5 * ((j + 1) % 2)) / (nu + 0.5), j / nv)), 0.0035 * (level ? 2 : 1), { sides: 3, look: 0.47 });
    m.tube('surface:rope', Array.from({ length: 25 }, (_, i) => at(i / 24, 1)), 0.009, { sides: 4, look: 0.47 });
    for (let k = 1; k < 12; k++) stone(m, 'surface:spar', at(k / 12, 0.99), [0.035, 0.03, 0.035], { detail: level ? 0 : 1 });
  }
}

/** How the boat lies: along the slope, her keel a little sunk in. */
const BOAT = (() => {
  const [x, z, turn] = [-76.9, 37.2, -0.55], up = normalAt(x, z, 1.5), side = unit(cross(up, cross([Math.cos(turn), 0, Math.sin(turn)], up)));
  return { origin: add([x, ground(x, z), z], up, -0.07), side, up, ahead: cross(side, up) };
})();
/** A place in the boat's own axes, seen from the shore's. Her bow is at z = -2.1. */
export const inBoat = (x, y, z) => add(add(add(BOAT.origin, BOAT.side, x), BOAT.up, y), BOAT.ahead, z);

/** A clinker-built rowing boat, 4.2 m, sitting on the pebbles with her oars inside. */
function boat(m) {
  const { level } = m, LONG = 4.2, strakes = 6, n = [16, 8, 4][level];
  const half = (t) => 0.74 * Math.sin(Math.PI * clamp(t * 0.8 + 0.2)) ** 0.62 * (t > 0.98 ? 0.97 : 1) * clamp(t / 0.06, 0.03, 1) ** 0.6, sheer = (t) => 0.55 + 0.26 * (1 - t) ** 2.4 + 0.1 * t ** 3, keel = (t) => 0.05 + 0.24 * clamp((0.12 - t) / 0.12) ** 2 + 0.05 * t ** 4;
  const skin = (t, s, side, out = 0) => { const a = (s * Math.PI) / 2, x = half(t) * Math.sin(a) ** 0.8, y = keel(t) + (sheer(t) - keel(t)) * (1 - Math.cos(a)) ** 0.92; return [side * (x + out), y, (t - 0.5) * LONG]; };
  m.at(BOAT.origin, BOAT.side, 1, () => {
    for (const side of [1, -1]) for (let k = 0; k < strakes; k++) {
      restart(`strake ${side} ${k}`);
      const frames = Array.from({ length: n + 1 }, (_, i) => { const t = i / n, a = skin(t, k / strakes, side), b = skin(t, (k + 1.12) / strakes, side), u = unit(minus(b, a)), ahead = unit(minus(skin(Math.min(1, t + 0.02), (k + 0.5) / strakes, side), skin(Math.max(0, t - 0.02), (k + 0.5) / strakes, side))); let o = unit(cross(ahead, u)); if (o[0] * side < 0) o = o.map((c) => -c); return { p: add(add(a, minus(b, a), 0.5), o, 0.004 + 0.004 * (k % 2)), side: u, up: o, width: Math.max(0.01, size(minus(b, a))) }; });
      m.sweep(k === strakes - 1 ? 'surface:painted/blue' : 'surface:painted/lime', frames, 0.014, { round: 0.003, wear: 0.9 });
    }
    restart('boat inside');
    for (const side of [1, -1]) m.sweep('surface:spar', Array.from({ length: n + 1 }, (_, i) => ({ p: add(skin(i / n, 1.03, side), Y, 0.0), side: [side, 0, 0], up: Y, width: 0.055 })), 0.035, { round: 0.008, wear: 1 });
    const w = half(1); for (let k = 0; k < 4; k++) { const y = keel(1) + ((sheer(1) - keel(1)) * (k + 0.5)) / 4, ww = w * Math.sin(Math.acos(clamp(1 - (k + 0.6) / 4.1))) ** 0.8; m.board('surface:painted/blue', [-ww, y, LONG / 2], [ww, y, LONG / 2], Y, Z, (sheer(1) - keel(1)) / 4 + 0.004, 0.03, { round: 0.004 }); }
    m.board('surface:spar', [0, 0.03, -LONG / 2 + 0.3], [0, 0.06, LONG / 2], X, Y, 0.06, 0.1, { round: 0.01 });
    m.sweep('surface:spar', [[0, 0.06, -1.85], [0, 0.25, -2.05], [0, 0.6, -2.14], [0, 0.92, -2.17]].map((p) => ({ p, side: X, up: [0, 0, -1], width: 0.055 })), 0.08, { round: 0.01 });
    for (const t of [0.3, 0.56, 0.84]) { const h = half(t) * 0.93; m.board('surface:deck', [-h, sheer(t) - 0.2, (t - 0.5) * LONG], [h, sheer(t) - 0.2, (t - 0.5) * LONG], Z, Y, 0.22, 0.03, { round: 0.006, wear: 1, handled: 0.4 }); }
    if (level < 2) for (let k = 0; k < 9; k++) { const t = 0.14 + k * 0.09; for (const side of [1, -1]) m.tube('surface:spar', [0.05, 0.35, 0.6, 0.8, 1].map((s) => skin(t, s, side, -0.02)), 0.013, { sides: 4, look: 0.5 }); }
    for (let k = 0; k < 3; k++) m.board('surface:deck', [(k - 1) * 0.19, 0.13, -1.1], [(k - 1) * 0.19, 0.13, 1.5], X, Y, 0.17, 0.02, { round: 0.003 });
    for (const side of [1, -1]) { const from = [side * 0.24, 0.42, -1.3], to = [side * 0.12, 0.55, 1.55]; m.tube('surface:spar', [from, to], (t) => 0.024 - 0.004 * t, { sides: level ? 4 : 8, look: 0.62 }); m.board('surface:spar', add(from, minus(to, from), 0.0), add(from, minus(to, from), 0.24), X, Y, 0.12, 0.016, { round: 0.004, wear: 1 }); }
  }, BOAT.up);
}

// ---- The boathouse, in its own axes: +X to the sea, its floor at y = 0.
const HALF = [5, 3], WALL = 0.5, EAVES = 3.0, RIDGE = 6.1, DOOR = { half: 1.45, high: 2.75 };
const roofLine = (z) => mix(RIDGE, EAVES, Math.abs(z) / HALF[1]);

/** A wall of uneven stones in rough courses. `at(u, y)` is a point of its face, `out` the way it looks, `inside(u, y)` whether there is wall. */
function rubble(m, name, long, high, at, out, inside, fine = true) {
  // The two walls that face away from the beach never need the finest stones.
  const level = fine ? m.level : Math.max(1, m.level), part = m.part('surface:stone/wall'), s = m.surface('surface:stone/wall'), along = unit(minus(at(1, 0), at(0, 0)));
  const warp = (u, y) => [u + 0.085 * noise(u * 1.9, y * 2.3, name.length), y + 0.1 * noise(u * 1.15 + 9, y * 1.5, name.length + 7) + 0.03 * noise(u * 4.1, y * 3.7, name.length + 8)];
  let y = -0.9, row = 0;
  while (y < high - 0.12) {
    restart(`${name} course ${row}`);
    // The last course ends just below the roof.
    let h = between(0.17, 0.36) * (y < 0.3 ? 1.25 : 1);
    if (y + h > high - 0.25) h = Math.max(0.05, high - 0.1 - y);
    let u = 0, k = 0;
    while (u < long - 0.01) {
      restart(`${name} ${row} ${k}`);
      // Big blocks bind the corners, long and short in turn.
      const first = u === 0, corner = first || u > long - 0.75, w = corner ? (row % 2 ? 0.62 : 0.36) : between(0.2, 0.62), end = long - u - w < 0.2 ? long : u + w, [cu, cy] = [(u + end) / 2, y + h / 2];
      // Here and there two flat stones lie where one would fit.
      const layers = !corner && h > 0.24 && random() < 0.4 ? [[y, y + h * between(0.38, 0.62)]] : [[y, y + h]];
      if (layers[0][1] < y + h) layers.push([layers[0][1], y + h]);
      if (inside(cu, cy, (end - u) / 2, h / 2)) for (const [low, high2] of layers) {
        const id = random(), shift = [random(), random()], deep = level === 2 ? 0 : (corner ? 0.05 : between(0.015, 0.055)), gap = level === 2 ? 0 : 0.012, n = level === 0 ? 4 : 2;
        const face = (a, b) => { // a, b from 0 to 1 over the stone
          const [wu, wy] = warp(mix(u + gap, end - gap, a), mix(low + gap, high2 - gap, b)), edge = Math.min(a, 1 - a, b, 1 - b), lift = level === 2 ? 0 : deep * (edge < 0.01 ? 0.25 : 1) + 0.02 * noise(wu * 7, wy * 7, 80 + row);
          return add(at(wu, wy), out, lift);
        };
        const marks = level === 0 ? [0, 0.14, 0.86, 1] : [0, 1], grid = [];
        for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
          const [a, b] = [marks[i], marks[j]], p = face(a, b), tilt = level === 0 ? add(add(out, along, (a - 0.5) * (i % 3 ? 0.25 : 1.3)), Y, (b - 0.5) * (j % 3 ? 0.25 : 1.3)) : out;
          grid.push(m.vertex(part, p, unit(tilt), [(a * (end - u)) / s.size + shift[0], (b * (high2 - low)) / s.size + shift[1]], [id, level === 0 ? (i % 3 && j % 3 ? 0.55 : 0.4) : 0.5]));
        }
        for (let i = 0; i + 1 < n; i++) for (let j = 0; j + 1 < n; j++) { const q = i * n + j; part.index.push(grid[q], grid[q + 1], grid[q + n + 1], grid[q], grid[q + n + 1], grid[q + n]); }
        // The sides go back into the mortar.
        if (level === 0) {
          const rim = [[0, 0], [1, 0], [1, 1], [0, 1]];
          const rings = rim.map(([a, b]) => { const p = face(a, b), n2 = unit(add(add([0, 0, 0], along, a - 0.5), Y, b - 0.5)); return [p, add(p, out, -0.07)].map((v, q) => m.vertex(part, v, n2, [(a * (end - u)) / s.size + shift[0], (b * h + q * 0.07) / s.size + shift[1]], [id, q ? 0.2 : 0.36])); });
          rings.forEach((r, i) => { const t = rings[(i + 1) % rings.length]; part.index.push(r[0], t[0], t[1], r[0], t[1], r[1]); });
        }
      }
      u = end; k++;
    }
    y += h; row++;
  }
}

function flatWall(m, material, corners, out, look = 0.4) {
  const part = m.part(material), s = m.surface(material), along = unit(minus(corners[1], corners[0])), up = cross(out, along), ids = corners.map((p) => { const d = minus(p, corners[0]); return m.vertex(part, p, out, [d.reduce((t, c, i) => t + c * along[i], 0) / s.size, d.reduce((t, c, i) => t + c * up[i], 0) / s.size], [0.5, look]); });
  for (let i = 1; i + 1 < ids.length; i++) part.index.push(ids[0], ids[i], ids[i + 1]);
}

function house(m) {
  const { level } = m, [hx, hz] = HALF, MORTAR = 'surface:stone/mortar', inDoor = (z, y, w = 0) => Math.abs(z) < DOOR.half + w && y < DOOR.high;
  // Four walls: mortar behind, stones before it.
  const WINDOW = { x: -0.6, y: 1.35, half: [0.36, 0.42] };
  for (const side of [1, -1]) {
    const seen = side < 0, hole = (u, y, w, h) => seen && Math.abs(u - hx - WINDOW.x) < WINDOW.half[0] + w * 0.5 && Math.abs(y - WINDOW.y) < WINDOW.half[1] + h * 0.5;
    rubble(m, `long ${side}`, hx * 2, EAVES, (u, y) => [u - hx, y, side * hz], [0, 0, side], (u, y, w, h) => !hole(u, y, w, h), seen);
    const z = side * (hz - 0.03), [a, b, c, d] = [WINDOW.x - WINDOW.half[0], WINDOW.x + WINDOW.half[0], WINDOW.y - WINDOW.half[1], WINDOW.y + WINDOW.half[1]];
    const sheets = seen ? [[-hx, a, -1, EAVES], [b, hx, -1, EAVES], [a, b, -1, c], [a, b, d, EAVES]] : [[-hx, hx, -1, EAVES]];
    for (const [x0, x1, y0, y1] of sheets) flatWall(m, MORTAR, [[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]], [0, 0, side]);
    if (seen) {
      restart('window');
      flatWall(m, 'surface:tarred', [[a, c, z + 0.3], [b, c, z + 0.3], [b, d, z + 0.3], [a, d, z + 0.3]], [0, 0, side], 0.1);
      for (const x of [a, b]) flatWall(m, MORTAR, [[x, c, z], [x, d, z], [x, d, z + 0.35], [x, c, z + 0.35]], [x === a ? 1 : -1, 0, 0], 0.2);
      m.board('surface:deck', [a - 0.22, d + 0.08, z - 0.03], [b + 0.22, d + 0.08, z - 0.03], Y, [0, 0, side], 0.19, 0.16, { round: 0.015, wear: 0.9 });
      m.board('surface:stone/grey', [a - 0.12, c - 0.06, z - 0.05], [b + 0.12, c - 0.06, z - 0.05], [0, 0, side], Y, 0.26, 0.1, { round: 0.02, wear: 0.9 });
      for (const x of [a + 0.03, WINDOW.x, b - 0.03]) m.board('surface:painted/door', [x, c, z + 0.12], [x, d, z + 0.12], X, [0, 0, side], 0.055, 0.05, { round: 0.006 });
      for (const y of [c + 0.03, WINDOW.y, d - 0.03]) m.board('surface:painted/door', [a, y, z + 0.12], [b, y, z + 0.12], Y, [0, 0, side], 0.055, 0.05, { round: 0.006 });
      // One shutter stands open against the wall.
      for (let k = 0; k < 3; k++) m.board('surface:painted/door', [b + 0.14 + k * 0.215, c + 0.01, z - 0.11], [b + 0.14 + k * 0.215, d, z - 0.11], X, [0, 0, side], 0.205, 0.03, { round: 0.005, wear: 1 });
      for (const y of [c + 0.16, d - 0.16]) m.board('surface:iron', [b + 0.0, y, z - 0.135], [b + 0.62, y, z - 0.135], Y, [0, 0, side], 0.05, 0.01, { round: 0.002 });
    }
  }
  for (const side of [1, -1]) {
    const front = side > 0;
    rubble(m, `gable ${side}`, hz * 2, RIDGE, (u, y) => [side * hx, y, u - hz], [side, 0, 0], (u, y, w, h) => y + h * 0.6 < roofLine(Math.min(hz, Math.abs(u - hz) + w * 0.5)) - 0.02 && !(front && inDoor(u - hz, y - h * 0.4, w * 0.6)) && !(front && y > DOOR.high - 0.1 && y < DOOR.high + 0.36 && Math.abs(u - hz) < DOOR.half + 0.45), front);
    const x = side * (hx - 0.03), d = DOOR.half;
    if (front) for (const [z0, z1] of [[-hz, -d], [d, hz]]) flatWall(m, MORTAR, [[x, -1, z0], [x, -1, z1], [x, roofLine(z1), z1], [x, roofLine(z0), z0]], [side, 0, 0]);
    flatWall(m, MORTAR, front ? [[x, DOOR.high, -d], [x, DOOR.high, d], [x, roofLine(d), d], [x, RIDGE, 0], [x, roofLine(d), -d]] : [[x, -1, -hz], [x, -1, hz], [x, EAVES, hz], [x, RIDGE, 0], [x, EAVES, -hz]], [side, 0, 0]);
  }
  // Doorway: thick reveals, an oak lintel, and darkness behind.
  const x = hx - 0.03, d = DOOR.half;
  restart('doorway');
  for (const side of [1, -1]) flatWall(m, 'surface:stone/wall', [[x, -0.3, side * d], [x - WALL, -0.3, side * d], [x - WALL, DOOR.high, side * d], [x, DOOR.high, side * d]], [0, 0, -side], 0.35);
  m.board('surface:deck', [hx - 0.12, DOOR.high + 0.13, -d - 0.42], [hx - 0.12, DOOR.high + 0.13, d + 0.42], X, Y, 0.42, 0.3, { round: 0.03, wear: 0.9 });
  const back = -hx + WALL, room = hz - WALL;
  flatWall(m, MORTAR, [[back, 0, -room], [back, 0, room], [back, EAVES, room], [back, EAVES, -room]], X, 0.05);
  for (const side of [1, -1]) flatWall(m, MORTAR, [[back, 0, side * room], [x - WALL, 0, side * room], [x - WALL, EAVES, side * room], [back, EAVES, side * room]], [0, 0, -side], 0.05);
  for (const side of [1, -1]) flatWall(m, MORTAR, [[x - WALL, 0, side * room], [x - WALL, 0, side * d], [x - WALL, EAVES, side * d], [x - WALL, EAVES, side * room]], [-1, 0, 0], 0.05);
  flatWall(m, 'surface:tarred', [[back, 0.02, -room], [x, 0.02, -room], [x, 0.02, room], [back, 0.02, room]], Y, 0.2);
  flatWall(m, 'surface:tarred', [[back, EAVES, -room], [x, EAVES, -room], [x, EAVES, room], [back, EAVES, room]], [0, -1, 0], 0.05);

  // Doors: heavy planks on ledges, iron straps. One stands open, the other ajar.
  for (const [side, angle] of [[1, 1.9], [-1, 0.42]]) m.at([hx + 0.02, 0.06, side * d], unit([Math.sin(angle), 0, -side * Math.cos(angle)]), 1, () => {
    restart(`door ${side}`);
    const wide = d - 0.02, front = [0, 0, side], planks = 6;
    for (let k = 0; k < planks; k++) { const u = ((k + 0.5) * wide) / planks; m.board('surface:painted/door', [u, between(0, 0.03), 0], [u, DOOR.high - 0.1, 0], X, front, wide / planks - 0.006, 0.05, { round: 0.006, wear: 1 }); }
    for (const y of [0.35, 1.3, 2.25]) { m.board('surface:painted/door', [0.05, y, -side * 0.045], [wide - 0.05, y, -side * 0.045], Y, front, 0.17, 0.04, { round: 0.01, wear: 1 }); }
    for (const y of [0.45, 2.15]) for (const f of [1, -1]) { m.board('surface:iron', [0, y, f * 0.034 * (f * side > 0 ? 1 : 2.1)], [wide * 0.8, y, f * 0.034 * (f * side > 0 ? 1 : 2.1)], Y, [0, 0, f], 0.075, 0.012, { round: 0.003, wear: 0.8 }); if (f * side > 0) for (let k = 0; k < 6; k++) m.bolt([0.12 + k * wide * 0.13, y, f * 0.04], [0, 0, f], 0.018); }
    m.ring([wide - 0.14, 1.2, side * 0.05], [0, 0, 1], 0.06, 0.009);
    m.lathe('surface:iron', [0, 0.38, 0], Y, [[0, 0.02], [0.14, 0.02], [0.14, 0.0001]], { sides: 10 });
  });

  roof(m);
  // Lamp bracket, a lifebuoy-sized coil and floats beside the door.
  restart('beside the door');
  m.at([hx + 0.08, 1.75, 2.2], [0, 0, 1], 1, () => { for (let k = 0; k < (level ? 1 : 4); k++) m.rope(Array.from({ length: 25 }, (_, i) => { const a = (i / 24) * TAU; return [Math.cos(a) * (0.2 + k * 0.012), Math.sin(a) * (0.29 + k * 0.02) - 0.25, -0.02 - k * 0.012]; }), 0.012); });
  m.lathe('surface:iron', [hx + 0.02, 1.8, 2.2], X, [[0, 0.012], [0.14, 0.012], [0.14, 0.022], [0.16, 0.0001]], { sides: 8 });
  slip(m);
}

/** Slates in overlapping rows on a ridge that has sagged. */
function roof(m) {
  const { level } = m, [hx, hz] = HALF, over = 0.28, long = hx + over, run = hz + 0.3, rise = RIDGE + 0.12 - (EAVES - 0.12), slope = Math.hypot(run, rise), rows = [21, 11, 1][level], wide = [0.3, 0.6, 12][level];
  const sag = (x, t) => -0.17 * Math.cos((clamp(x / long, -1, 1) * Math.PI) / 2) ** 2 * (1 - t * 0.55) + 0.03 * noise(x * 0.7, t * 3, 90);
  for (const side of [1, -1]) {
    const at = (x, t, lift = 0) => { const n = [0, run / slope, (side * rise) / slope]; return add([x, RIDGE + 0.12 - rise * t + sag(x, t), side * run * t], n, lift); }, down = unit([0, -rise, side * run]), up = [0, run / slope, (side * rise) / slope];
    // Boards below close the roof.
    for (let i = 0; i < 6; i++) { const [a, b] = [i / 6, (i + 1) / 6].map((v) => -long + 0.06 + v * (2 * long - 0.12)); flatWall(m, 'surface:tarred', [at(a, 0, -0.03), at(b, 0, -0.03), at(b, 0.99, -0.03), at(a, 0.99, -0.03)], up, 0.3); flatWall(m, 'surface:deck', [at(a, 0, -0.06), at(b, 0, -0.06), at(b, 0.99, -0.06), at(a, 0.99, -0.06)], up.map((c) => -c), 0.35); }
    for (let r = 0; r < rows; r++) {
      restart(`slates ${side} ${r}`);
      const step = slope / rows, count = Math.max(1, Math.round((2 * long) / wide)), w = (2 * long) / count;
      for (let k = 0; k < count + (rows > 1 ? r % 2 : 0); k++) {
        restart(`slate ${side} ${r} ${k}`);
        const x = -long + (k + 0.5) * w - (rows > 1 && r % 2 ? w / 2 : 0), [x0, x1] = [Math.max(-long, x - w / 2 + 0.004), Math.min(long, x + w / 2 - 0.004)];
        if (x1 - x0 < 0.05 || (level === 0 && random() < 0.012)) continue;
        const slipDown = random() < 0.05 ? between(0.01, 0.05) : between(-0.006, 0.006), t0 = Math.max(0, (r * step - 0.05) / slope), t1 = Math.min(1.01, ((r + 1) * step + 0.02 + slipDown) / slope), xm = (x0 + x1) / 2, turn = between(-0.012, 0.012);
        if (rows === 1) { flatWall(m, 'surface:slate', [at(x0, 0, 0.03), at(x1, 0, 0.03), at(x1, 1, 0.03), at(x0, 1, 0.03)], up); continue; }
        const a = add(at(xm, t0, 0.006), X, turn), b = add(at(xm, t1, 0.02 + random() * 0.008), X, -turn);
        slate(m, a, b, x1 - x0, down, up, r === rows - 1);
      }
    }
    // Barge boards and rafter ends.
    if (level < 2) for (const end of [1, -1]) { restart(`barge ${side} ${end}`); m.sweep('surface:deck', Array.from({ length: 5 }, (_, i) => ({ p: at(end * (long - 0.03), i / 4, -0.1), side: up, up: [end, 0, 0], width: 0.2 })), 0.04, { round: 0.008, wear: 1 }); }
    if (level === 0) for (let k = 0; k < 11; k++) { const px = -hx + 0.3 + (k * (2 * hx - 0.6)) / 10; restart(`rafter ${side} ${k}`); m.board('surface:deck', at(px, 0.86, -0.12), at(px, 1.0, -0.12), X, up, 0.09, 0.13, { round: 0.008 }); }
  }
  for (let k = 0; k < (level ? 6 : 24); k++) {
    restart(`ridge ${k}`);
    const w = (2 * long) / (level ? 6 : 24), a = -long + k * w, y = (x) => RIDGE + 0.17 + sag(x, 0);
    m.sweep('surface:slate', [[a + 0.004, 0], [a + w + 0.02, 1]].map(([px]) => ({ p: [px, y(px), 0], side: Z, up: Y, width: 0.3 })), 0.07, { round: 0.03, wear: 0.7 });
  }
}

/** A thin slab from `a` down to `b`: its face, its lower edge and its sides. */
function slate(m, a, b, wide, down, up, seenBelow) {
  const part = m.part('surface:slate'), s = m.surface('surface:slate'), id = random(), shift = [random(), random()], long = size(minus(b, a)), w = wide / 2, thick = 0.014, chip = random() < 0.25 ? between(0.02, 0.06) : 0;
  const v = (p, n, u, q, l) => m.vertex(part, p, n, [u / s.size + shift[0], q / s.size + shift[1]], [id, l]);
  const low = [add(b, X, -w), add(add(b, X, w), down, -chip)], face = [v(add(a, X, -w), up, 0, 0, 0.45), v(add(a, X, w), up, wide, 0, 0.45), v(low[1], up, wide, long, 0.72), v(low[0], up, 0, long, 0.72)];
  part.index.push(face[0], face[1], face[2], face[0], face[2], face[3]);
  const edge = [low[0], low[1], add(low[1], up, -thick), add(low[0], up, -thick)].map((p, i) => v(p, down, i % 3 ? wide : 0, i > 1 ? thick : 0, 0.8));
  part.index.push(edge[0], edge[1], edge[2], edge[0], edge[2], edge[3]);
  if (seenBelow) { const q = [add(a, X, -w), add(a, X, w), low[1], low[0]].map((p, i) => v(add(p, up, -thick), up.map((c) => -c), i % 3 ? wide : 0, i > 1 ? long : 0, 0.4)); part.index.push(q[0], q[1], q[2], q[0], q[2], q[3]); }
  if (m.level === 0) for (const [f, p0, p1] of [[-1, add(a, X, -w), low[0]], [1, add(a, X, w), low[1]]]) { const q = [p0, p1, add(p1, up, -thick), add(p0, up, -thick)].map((p, i) => v(p, [f, 0, 0], i % 3 ? long : 0, i > 1 ? thick : 0, 0.6)); part.index.push(q[0], q[1], q[2], q[0], q[2], q[3]); }
}

/** The slip runs from the door into the water: two rails on cross timbers. A winch stands at its head. */
function slip(m) {
  const { level } = m, from = [5.3, 0.06, 0], to = [17, -2.4, 0], long = size(minus(to, from)), way = unit(minus(to, from)), up = unit([-way[1], way[0], 0]), at = (d, z, lift = 0) => add(add([from[0], from[1], z], way, d), up, lift);
  for (let d = 0.3, k = 0; d < long; d += 0.62, k++) { restart(`sleeper ${k}`); m.board('surface:tarred', at(d, -1.6 + between(-0.06, 0.06), -0.02), at(d, 1.6 + between(-0.06, 0.06), -0.02), way, up, 0.2, 0.13, { round: 0.02, wear: 0.9 }); }
  for (const z of [-0.95, 0.95]) { restart(`rail ${z}`); m.board('surface:deck', at(0, z, 0.1), at(long, z, 0.1), Z, up, 0.17, 0.12, { round: 0.015, wear: 1, handled: 0.4 }); m.board('surface:iron', at(0, z, 0.165), at(long, z, 0.165), Z, up, 0.06, 0.012, { round: 0.003, wear: 0.9 }); }
  // Winch: a drum between two frames, with cranks and the rope that hauls boats up.
  const middle = [6.4, 0.72, -2.35];
  restart('winch');
  for (const z of [-0.55, 0.55]) {
    m.board('surface:deck', add(middle, [-0.6, -1.4, z]), add(middle, [0.0, 0.12, z]), Z, X, 0.11, 0.14, { round: 0.012, wear: 1 }); m.board('surface:deck', add(middle, [0.6, -1.4, z]), add(middle, [0.0, 0.12, z]), Z, X, 0.11, 0.14, { round: 0.012, wear: 1 });
    m.board('surface:deck', add(middle, [-0.55, -0.62, z]), add(middle, [0.6, -0.62, z]), Z, Y, 0.12, 0.14, { round: 0.012 });
    const s = Math.sign(z), hub = add(middle, [0, 0, z + s * 0.14]); m.tube('surface:iron', [add(middle, [0, 0, z]), hub, add(hub, [0.24 * s, 0.26, 0]), add(hub, [0.24 * s, 0.26, s * 0.26])], 0.02, { sides: level ? 4 : 8, look: 0.75 });
  }
  m.lathe('surface:spar', add(middle, [0, 0, -0.5]), Z, [[0, 0.0001], [0, 0.22], [0.04, 0.22], [0.05, 0.12], [0.95, 0.12], [0.96, 0.22], [1.0, 0.22], [1.0, 0.0001]], { sides: 22, wear: 0.9 });
  const turns = []; for (let i = 0; i <= 8 * 14; i++) { const a = (i / 14) * TAU; turns.push(add(middle, [Math.cos(a) * 0.14, Math.sin(a) * 0.14, -0.42 + i * 0.0056])); }
  if (level === 0) m.rope(turns, 0.026, { plain: true }); else m.lathe('surface:rope', add(middle, [0, 0, -0.44]), Z, [[0, 0.12], [0, 0.155], [0.6, 0.155], [0.6, 0.12]], { sides: 14 });
  m.rope([turns.at(-1), add(middle, [0.9, -0.5, 0.5]), [8.0, -0.42, -1.2], [9.4, -0.78, -0.5], [11.0, -1.15, -0.1]], 0.018);
}

// ---- Collisions.
const boxOf = ([x0, y0, z0], [x1, y1, z1]) => ({ box: { at: [(x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2], half: [(x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2] } });
/** The corners that stick out furthest in any of many directions: enough for a collision shape, and few. */
function outermost(points, count = 200) {
  if (points.length <= count) return points;
  const found = new Set();
  for (let i = 0; i < count; i++) {
    const y = 1 - (2 * i + 1) / count, a = i * 2.39996, r = Math.sqrt(1 - y * y), d = [Math.cos(a) * r, y, Math.sin(a) * r];
    let best = 0, far = -Infinity;
    points.forEach((p, k) => { const f = p[0] * d[0] + p[1] * d[1] + p[2] * d[2]; if (f > far) [best, far] = [k, f]; });
    found.add(best);
  }
  return [...found].map((k) => points[k]);
}
const rockSolids = (close) => solidRocks().filter((rock) => rock.close === close).map(({ k }) => ({ hull: outermost(rockCorners(k, rockDetail(k))) }));
/** The drawn ground as a picture of heights, a pixel every half metre: 16 bits of grey, columns towards +x and rows towards +z. */
export async function groundPicture(spacing = 0.5) {
  const [x0, x1, z0, z1] = [-370, -26, -260, 260], columns = (x1 - x0) / spacing + 1, rows = (z1 - z0) / spacing + 1, tops = [];
  // A hair inside its outer edge, where there is ground on both sides.
  for (let j = 0; j < rows; j++) for (let i = 0; i < columns; i++) tops.push(drawn(clamp(x0 + i * spacing, x0 + 0.01, x1 - 0.01), clamp(z0 + j * spacing, z0 + 0.01, z1 - 0.01)));
  const [low, high] = [Math.floor(tops.reduce((a, b) => Math.min(a, b))), Math.ceil(tops.reduce((a, b) => Math.max(a, b)))];
  const grey = Uint16Array.from(tops, (y) => Math.round(((y - low) / (high - low)) * 65535));
  const png = await sharp(grey, { raw: { width: columns, height: rows, channels: 1 } }).toColourspace('grey16').png({ palette: false }).toBuffer();
  return { png, columns, rows, ground: { file: 'shore.ground.png', spacing, low, high, at: [(x0 + x1) / 2, 0, (z0 + z1) / 2] } };
}
function houseSolids() {
  const [hx, hz] = HALF, d = DOOR.half, w = WALL, roofs = [1, -1].map((s) => ({ hull: [-hx - 0.28, hx + 0.28].flatMap((x) => [[x, RIDGE - 0.1, 0], [x, RIDGE + 0.12, 0], [x, EAVES - 0.35, s * (hz + 0.3)], [x, EAVES - 0.12, s * (hz + 0.3)]]) }));
  return [boxOf([-hx, -1, -hz], [hx, EAVES, -hz + w]), boxOf([-hx, -1, hz - w], [hx, EAVES, hz]), boxOf([-hx, -1, -hz], [-hx + w, EAVES, hz]), boxOf([hx - w, -1, -hz], [hx, EAVES, -d]), boxOf([hx - w, -1, d], [hx, EAVES, hz]), boxOf([hx - w, DOOR.high, -d], [hx, EAVES, d]),
    boxOf([-hx, -1, -hz], [hx + 0.3, 0.02, hz]), ...roofs, ...[-hx + w / 2, hx - w / 2].map((x) => ({ hull: [x - w / 2, x + w / 2].flatMap((q) => [[q, EAVES, -hz], [q, EAVES, hz], [q, RIDGE, 0]]) })),
    { hull: [[5, 0.02], [5.3, 0.1], [17, -2.36]].flatMap(([x, y]) => [-1.6, 1.6].flatMap((z) => [[x, y, z], [x, y - 0.4, z]])) }, boxOf([5.9, -0.4, -3.0], [7.0, 0.9, -1.7])];
}
function beachSolids() {
  const at = (x, z, r, high) => boxOf([x - r, ground(x, z) - 0.2, z - r], [x + r, ground(x, z) + high, z + r]);
  return [...rockSolids(true), at(-73.2, 39.2, 0.12, 1.05), at(-73.6, 42.3, 0.12, 1.05), at(-72.6, 50.6, 0.12, 1.05), at(-80.4, 41, 0.27, 0.82), at(-81.2, 41.35, 0.27, 0.82), at(-79.4, 40.6, 0.32, 0.58),
    { hull: [0, 0.72].flatMap((h) => [[0.72, 0.4], [-0.72, 0.4], [0.6, 2.1], [-0.6, 2.1], [0.55, -1.2], [-0.55, -1.2], [0.05, -2.15], [-0.05, -2.15]].map(([a, b]) => { return inBoat(a * (h ? 1 : 0.55), h, b); })) }];
}

/** The height of the ground on a square grid, metres above the sea, for the water's shallows. Same layout as a physics height ground. */
export function heights(side = 261, spacing = 2) {
  const origin = [-230, 0], half = ((side - 1) * spacing) / 2, list = [];
  for (let j = 0; j < side; j++) for (let i = 0; i < side; i++) { const x = origin[0] - half + i * spacing, z = origin[1] - half + j * spacing; list.push(Math.round((x > -26 ? -8 : drawn(clamp(x, -369.99, -26.01), clamp(z, -259.99, 259.99))) * 1000) / 1000); }
  return { side, spacing, origin, heights: list };
}

export async function makeShore(library) {
  const io = await newIO(), models = {}, counts = {};
  const build = async (name, levels, draw) => {
    const document = new Document(); counts[name] = [];
    for (const level of levels) { const m = new Parts(library, level); draw(m); // The land is large. In pieces, a shadow map or a picture only gets those it covers.
      addParts(document, m, levels.length > 1 ? `_LOD${level}` : '', levels.length > 1 ? null : (x, y, z) => (z < -45 ? 'south' : z > 115 ? 'north' : x > -120 ? 'near' : 'inland')); counts[name].push([...m.parts.values()].reduce((sum, p) => sum + p.index.length / 3, 0)); }
    models[name] = await io.writeBinary(document);
  };
  await build('shore', [0], (m) => { land(m); scrub(m, false); });
  await build('rocks', [0], (m) => rocks(m, false));
  await build('beach', [0, 1, 2], (m) => { pebbles(m); grass(m); tideline(m); gear(m); rocks(m, true); scrub(m, true); });
  await build('boathouse', [0, 1, 2], house);
  const { png, ground } = await groundPicture();
  return { models, counts, png, ground, solids: { rocks: rockSolids(false), beach: beachSolids(), boathouse: houseSolids() } };
}
const LEVELS = { beach: [2.4, 0.7, 0], boathouse: [1.2, 0.2, 0] };
/** Of what `makeShore` returns. The ground is one height map; everything that lies on it has shapes of its own. */
export const shoreRecipe = (name, { solids, ground }) => ({ source: `${name}.glb`, ...(name === 'shore' ? { ground } : { solids: solids[name] }), ...(name === 'beach' && { ends: ['*'] }), ...(LEVELS[name] && { lodScreenHeights: LEVELS[name] }) });

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const here = fileURLToPath(new URL('../../', import.meta.url)), out = process.argv[2] ?? join(here, 'out/made'), made = await makeShore(join(here, 'assets/surfaces')), { models, counts, solids, ground, png } = made;
  mkdirSync(out, { recursive: true });
  for (const [name, bytes] of Object.entries(models)) {
    writeFileSync(join(out, `${name}.glb`), bytes);
    writeFileSync(join(out, `${name}.cook.json`), `${JSON.stringify({ ...shoreRecipe(name, made), surfaces: { from: '../../assets/surfaces', link: '../surfaces' } })}\n`);
    console.log(`${name}.glb: ${(bytes.length / 1e6).toFixed(1)} MB, triangles: ${counts[name].join(', ')}, collision shapes: ${solids[name]?.length ?? 'a height map'}`);
  }
  writeFileSync(join(out, ground.file), png);
  mkdirSync(join(here, 'out/shore'), { recursive: true });
  writeFileSync(join(here, 'out/shore/shore.heights.json'), JSON.stringify(heights()));
}
