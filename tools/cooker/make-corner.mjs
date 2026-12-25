#!/usr/bin/env node
// Generates one detailed corner of a ship: five metres of deck, bulwark, rail and hull with a gun, from numbers.
// Bow -Z, starboard +X, deck at y = 0, the ship's side at x = 0. All of it is original.
// Every plank is a body of its own and shows another plank of the scan, so nothing repeats across the deck.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Document } from '@gltf-transform/core';
import sharp from 'sharp';
import { newIO } from './src/read.mjs';
import { readSurface } from './src/surfaces.mjs';

const HALF = 2.6, INBOARD = -3.4, TAU = 2 * Math.PI;
const PORT = { z: 0.42, low: 0.42, high: 1.14 }, RAIL = 1.62, WATER = -2.3;

// ---- Numbers and vectors.
let seed = 20261225;
const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; const s = Math.imul(seed ^ (seed >>> 15), 2246822519); return ((s ^ (s >>> 13)) >>> 0) / 2 ** 32; };
const between = (a, b) => a + (b - a) * random(), pick = (list) => list[Math.floor(random() * list.length)];
const add = (a, b, k = 1) => a.map((v, i) => v + b[i] * k), sub = (a, b) => add(a, b, -1), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v) => { const l = Math.hypot(...v) || 1; return v.map((c) => c / l); };
const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1];

// ---- Meshes, one for each material.
export class Parts {
  constructor(library) { this.library = library; this.parts = new Map(); }
  part(material) {
    if (!this.parts.has(material)) this.parts.set(material, { p: [], n: [], uv: [], look: [], index: [] });
    return this.parts.get(material);
  }
  surface(material) { return readSurface(this.library, /^surface:([\w-]+)/.exec(material)[1]); }
  /** `look`: a random number for each piece, and 0.5 plain, below it dirt in a corner, above it wear on an edge. */
  vertex(part, p, n, uv, look) { part.p.push(...p); part.n.push(...n); part.uv.push(...uv); part.look.push(...look); return part.p.length / 3 - 1; }

  /**
   * A board from `from` to `to`, `width` along `side` and `thick` along `up`, both measured across its middle line.
   * Its long edges are rounded by `round`, and it shows its own strip of a scanned board.
   */
  board(material, from, to, side, up, width, thick, { round = 0.006, wear = 0.8, steps, bow = 0, shape } = {}) {
    const part = this.part(material), s = this.surface(material), length = Math.hypot(...sub(to, from)), along = unit(sub(to, from));
    steps ??= Math.max(1, Math.round(length / 0.5));
    const strip = s.boards ? pick(s.boards) : [0, 1], room = (strip[1] - strip[0]) * s.size, across = Math.min(width, room * 0.96), start = strip[0] * s.size + between(0, Math.max(0, room - across));
    const down = between(0, s.size), flip = random() < 0.5 ? -1 : 1, id = random(), lift = between(-1, 1) * bow, r = Math.min(round, thick * 0.45, width * 0.45);
    const w = width / 2, t = thick / 2;
    // Around the board: [across, up, normal across, normal up, look]. Wear is on the rounded edges and fades onto
    // the upper face, dirt is down the sides.
    const E = 0.5 + wear / 2, D = 0.34, e = Math.min(0.022, (w - r) * 0.7);
    const ring = [[-w + r, t, 0, 1, E], [-w + r + e, t, 0, 1, 0.5], [w - r - e, t, 0, 1, 0.5], [w - r, t, 0, 1, E], [w, t - r, 1, 0, E], [w, -t + r, 1, 0, D], [w - r, -t, 0, -1, D], [-w + r, -t, 0, -1, D], [-w, -t + r, -1, 0, D], [-w, t - r, -1, 0, E]], count = ring.length;
    const uvAt = (u, v) => { const a = (start + Math.min(across, Math.max(0, (u * across) / width))) / s.size, b = (down + v * flip) / s.size; return s.grain === 'u' ? [b, a] : [a, b]; };
    const rows = [];
    for (let i = 0; i <= steps; i++) {
      const k = i / steps, middle = add(add(from, along, length * k), up, lift * Math.sin(Math.PI * k)), size = shape ? shape(k) : 1;
      rows.push(ring.map(([a, b, na, nb, l], j) => {
        const p = add(add(middle, side, a * size), up, b * size), n = unit(add(side.map((c) => c * na), up, nb));
        // The upper face keeps the scan's own scale. The sides carry on from it.
        const u = j < 4 ? a + w : j < 6 ? width - (t - b) : j < 8 ? w - a : t - b;
        return { p, id: this.vertex(part, p, n, uvAt(u, length * k), [id, l]) };
      }));
    }
    for (let i = 0; i < steps; i++) for (let j = 0; j < count; j++) {
      const q = (j + 1) % count, [a, b, c, d] = [rows[i][j], rows[i][q], rows[i + 1][q], rows[i + 1][j]].map((v) => v.id);
      part.index.push(a, b, c, a, c, d);
    }
    for (const [row, n, end] of [[rows[0], along.map((v) => -v), 0], [rows[steps], along, 1]]) {
      const ids = row.map(({ p }, j) => this.vertex(part, p, n, uvAt(ring[j][0] + w, (ring[j][1] + t) * 0.5), [id, 0.44]));
      for (let j = 1; j + 1 < count; j++) part.index.push(...(end ? [ids[0], ids[j], ids[j + 1]] : [ids[0], ids[j + 1], ids[j]]));
    }
  }

  /** Turns a profile of [distance along, radius] about an axis. `sharp` profiles keep their corners. */
  lathe(material, base, axis, profile, { sides = 32, wear = 0.5, look } = {}) {
    const part = this.part(material), s = this.surface(material), a = unit(axis), u = unit(cross(a, Math.abs(a[1]) < 0.9 ? Y : X)), v = cross(a, u), id = random(), shift = [random(), random()];
    const widest = Math.max(...profile.map((q) => q[1])), repeats = Math.max(1, Math.round((TAU * widest) / s.size));
    let far = 0;
    for (let i = 0; i + 1 < profile.length; i++) {
      const [q, r] = [profile[i], profile[i + 1]], step = Math.hypot(r[0] - q[0], r[1] - q[1]);
      if (step < 1e-6) continue;
      const slope = [(q[1] - r[1]) / step, (r[0] - q[0]) / step], first = part.p.length / 3;
      // Small pieces of a profile are roundings: they share normals with their neighbours, long ones stay straight.
      const bend = (k) => { const [m, n] = [profile[k], profile[k + 1]]; if (!m || !n) return slope; const l = Math.hypot(n[0] - m[0], n[1] - m[1]) || 1; return [(m[1] - n[1]) / l, (n[0] - m[0]) / l]; };
      const soft = (other) => { const t = slope[0] * other[0] + slope[1] * other[1]; return t > 0.5 ? unit([slope[0] + other[0], slope[1] + other[1], 0]) : slope; };
      const ends = [soft(bend(i - 1)), soft(bend(i + 1))];
      for (let k = 0; k <= sides; k++) {
        const t = (TAU * k) / sides, out = add(u.map((c) => c * Math.cos(t)), v, Math.sin(t));
        [[q, ends[0], far], [r, ends[1], far + step]].forEach(([[h, radius], [na, nr], along]) => {
          // Flat ends show straight grain, not a pie.
          const uv = Math.abs(slope[0]) > 0.9 && radius + Math.abs(r[1] - q[1]) > 0.03 ? [(Math.cos(t) * radius) / s.size + shift[0], (Math.sin(t) * radius) / s.size + shift[1]] : [(k / sides) * repeats + shift[0], along / s.size + shift[1]];
          this.vertex(part, add(add(base, a, h), out, radius), unit(add(a.map((c) => c * na), out, nr)), s.grain === 'u' ? [uv[1], uv[0]] : uv, [id, look ?? (step < 0.02 ? 0.5 + wear / 2 : 0.5)]);
        });
      }
      for (let k = 0; k < sides; k++) { const c = first + k * 2; part.index.push(c, c + 2, c + 3, c, c + 3, c + 1); }
      far += step;
    }
  }
  bolt(at, out, r = 0.014, material = 'surface:iron') { this.lathe(material, at, out, [[-0.002, r * 1.25], [0.002, r * 1.2], [0.006, r], [0.0095, r * 0.6], [0.011, 0.0001]], { sides: 10, wear: 0.7 }); }

  /** A round bar bent along points. */
  tube(material, points, radius, { sides = 8, closed = false, look = 0.5, id = random(), twist = 0, stretch = 1 } = {}) {
    const part = this.part(material), s = this.surface(material), count = points.length, first = part.p.length / 3, shift = [random(), random()];
    let up = null, far = 0;
    for (let i = 0; i < count; i++) {
      const [before, after] = closed ? [points[(i + count - 2) % (count - 1)], points[(i + 1) % (count - 1)]] : [points[Math.max(0, i - 1)], points[Math.min(count - 1, i + 1)]];
      const along = unit(sub(after, before));
      up = up ? unit(sub(up, along.map((c) => c * dot(up, along)))) : unit(cross(along, Math.abs(along[1]) < 0.9 ? Y : X));
      const side = cross(along, up);
      if (i) far += Math.hypot(...sub(points[i], points[i - 1]));
      const r = typeof radius === 'function' ? radius(i / (count - 1)) : radius;
      for (let k = 0; k <= sides; k++) {
        const t = (TAU * k) / sides + twist * far, n = add(up.map((c) => c * Math.cos(t)), side, Math.sin(t));
        this.vertex(part, add(points[i], n, r), n, [((k / sides) * TAU * r * stretch) / s.size + shift[0], far / s.size + shift[1]], [id, look]);
      }
    }
    for (let i = 0; i + 1 < count; i++) for (let k = 0; k < sides; k++) { const a = first + i * (sides + 1) + k, b = a + sides + 1; part.index.push(a, a + 1, b + 1, a, b + 1, b); }
  }

  /** Three strands laid round each other, as real rope is. */
  rope(points, r, { sides = 6, tarred = false } = {}) {
    const line = resample(points, r * 0.62), pitch = r * 7.5, id = random(), material = tarred ? 'surface:rope/tarred' : 'surface:rope';
    let up = null, far = 0;
    const frames = line.map((p, i) => {
      const along = unit(sub(line[Math.min(line.length - 1, i + 1)], line[Math.max(0, i - 1)]));
      up = up ? unit(sub(up, along.map((c) => c * dot(up, along)))) : unit(cross(along, Math.abs(along[1]) < 0.9 ? Y : X));
      if (i) far += Math.hypot(...sub(p, line[i - 1]));
      return { p, up, side: cross(along, up), far };
    });
    for (let s = 0; s < 3; s++) this.tube(material, frames.map((f) => {
      const t = (f.far / pitch + s / 3) * TAU;
      return add(add(f.p, f.up, Math.cos(t) * r * 0.54), f.side, Math.sin(t) * r * 0.54);
    }), r * 0.5, { sides, id: (id + s * 0.07) % 1, look: 0.47, stretch: 2 });
  }

  ring(at, normal, r, bar, material = 'surface:iron') {
    const u = unit(cross(normal, Math.abs(normal[1]) < 0.9 ? Y : X)), v = cross(unit(normal), u);
    this.tube(material, Array.from({ length: 21 }, (_, i) => add(add(at, u, Math.cos((TAU * i) / 20) * r), v, Math.sin((TAU * i) / 20) * r)), bar, { closed: true, sides: 8, look: 0.6 });
  }

  /** A flat outline (points [a, b]) with thickness, for cheeks and brackets. Outline must be convex pieces. */
  slab(material, origin, a, b, outline, thick, { round = 0.008 } = {}) {
    const part = this.part(material), s = this.surface(material), n = unit(cross(a, b)), id = random(), shift = [random(), random()], uv = (q) => { const [c, d] = [q[0] / s.size + shift[0], q[1] / s.size + shift[1]]; return s.grain === 'v' ? [d, c] : [c, d]; };
    const at = (q, k) => add(add(add(origin, a, q[0]), b, q[1]), n, k), count = outline.length, center = outline.reduce((m, q) => [m[0] + q[0] / count, m[1] + q[1] / count], [0, 0]);
    const inner = outline.map((q) => { const d = [center[0] - q[0], center[1] - q[1]], l = Math.hypot(...d); return [q[0] + (d[0] / l) * round * 1.4, q[1] + (d[1] / l) * round * 1.4]; });
    for (const f of [1, -1]) {
      const ids = inner.map((q) => this.vertex(part, at(q, (f * thick) / 2), n.map((c) => c * f), uv(q), [id, 0.5]));
      for (let i = 1; i + 1 < count; i++) part.index.push(...(f > 0 ? [ids[0], ids[i], ids[i + 1]] : [ids[0], ids[i + 1], ids[i]]));
    }
    outline.forEach((q, i) => {
      const r = outline[(i + 1) % count], out = unit(add(a.map((c) => c * (r[1] - q[1])), b, q[0] - r[0])), far = Math.hypot(r[0] - q[0], r[1] - q[1]);
      const strip = (p0, k0, n0, p1, k1, n1, l) => { const e = [[p0[0], k0, n0, 0, 0], [p0[1], k0, n0, far, 0], [p1[1], k1, n1, far, Math.abs(k1 - k0)], [p1[0], k1, n1, 0, Math.abs(k1 - k0)]].map(([p, k, m, u, v]) => this.vertex(part, at(p, k), m, uv([u + q[0], v + q[1]]), [id, l])); part.index.push(e[0], e[1], e[2], e[0], e[2], e[3]); };
      const [h, m] = [thick / 2, thick / 2 - round], back = n.map((c) => -c);
      strip([q, r], m, out, [inner[i], inner[(i + 1) % count]], h, n, 0.9);
      strip([q, r], -m, out, [q, r], m, out, 0.5);
      strip([inner[i], inner[(i + 1) % count]], -h, back, [q, r], -m, out, 0.9);
    });
  }
}

/** Points at even distances along a smooth curve through the given ones. */
function resample(points, step) {
  const smooth = [];
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b, c, d] = [points[Math.max(0, i - 1)], points[i], points[i + 1], points[Math.min(points.length - 1, i + 2)]];
    for (let k = 0; k < 24; k++) { const t = k / 24; smooth.push(b.map((_, j) => 0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t ** 3))); }
  }
  smooth.push(points.at(-1));
  const out = [smooth[0]];
  let left = step;
  for (let i = 1; i < smooth.length; i++) {
    let from = smooth[i - 1], far = Math.hypot(...sub(smooth[i], from));
    while (far >= left) { from = add(from, unit(sub(smooth[i], from)), left); out.push(from); far -= left; left = step; }
    left -= far;
  }
  return out;
}

/** Lengths of planks that end at different places in neighbouring rows. */
function butts(row, from, to) {
  const cuts = [from]; let z = from - [0.4, 2.2, 1.2, 3.0][row % 4] + 3.6;
  while (z < to - 0.3) { if (z > from + 0.3) cuts.push(z); z += 3.6; }
  return [...cuts, to];
}

function buildDeck(m) {
  const gap = 0.007, beams = [-2.1, -1.4, -0.7, 0, 0.7, 1.4, 2.1];
  let x = -0.34, row = 0;
  while (x > INBOARD) {
    const width = 0.155 + 0.02 * random(), cuts = butts(row, -HALF, HALF);
    for (let i = 0; i + 1 < cuts.length; i++) {
      const height = between(-0.0012, 0.0012);
      m.board('surface:deck', [x - width / 2, -0.03 + height, cuts[i] + gap / 2], [x - width / 2, -0.03 + height, cuts[i + 1] - gap / 2], X, Y, width - gap, 0.06, { round: 0.004, wear: 0.35, bow: 0.0008 });
      for (const z of beams) if (z > cuts[i] + 0.05 && z < cuts[i + 1] - 0.05) for (const k of [-0.28, 0.28]) {
        // Wooden plugs over the bolts, nearly flush.
        m.lathe('surface:deck', [x - width / 2 + k * width, height - 0.004, z + between(-0.02, 0.02)], Y, [[0, 0.0115], [0.0045, 0.0112], [0.0052, 0.0001]], { sides: 12, look: 0.3 + 0.2 * random() });
      }
    }
    x -= width; row++;
  }
  // The pitch in the seams, a little below the planks.
  m.board('surface:tarred', [(x - 0.34) / 2, -0.034, -HALF], [(x - 0.34) / 2, -0.034, HALF], X, Y, -0.34 - x, 0.06, { round: 0.001, wear: 0 });
  // Waterway: the heavy timber where deck and side meet.
  m.board('surface:painted/ochre', [-0.235, 0.045, -HALF], [-0.235, 0.045, HALF], X, Y, 0.21, 0.15, { round: 0.03, wear: 0.9 });
}

const lean = (y) => -0.055 * Math.max(0, y) ** 1.5 + (y < 0 ? 0.03 * y : 0);

function buildSide(m) {
  const slope = (y) => unit([lean(y + 0.05) - lean(y - 0.05), 0.1, 0]);
  const strakes = (material, bottom, top, height, thick, x, sign, { round, bolts, wear, row = 0 }) => {
    for (let y = bottom; y < top - 0.02; row++) {
      const h = Math.min(height * between(0.95, 1.05), top - y), next = top - y - h < height * 0.4 ? top - y : h, middle = y + next / 2, up = slope(middle), out = unit(cross(up, Z).map((c) => c * sign));
      const open = middle > PORT.low && middle < PORT.high;
      for (const [a, b] of open ? [[-HALF, -PORT.z], [PORT.z, HALF]] : [[-HALF, HALF]]) {
        const cuts = open ? [a, b] : butts(row, a, b);
        for (let i = 0; i + 1 < cuts.length; i++) {
          const shift = between(-0.0012, 0.0012), at = (z) => add([x + lean(middle), middle, z], out, shift);
          m.board(material, at(cuts[i] + 0.0015), at(cuts[i + 1] - 0.0015), sign > 0 ? up.map((c) => -c) : up, out, next - 0.003, thick, { round, wear, bow: 0.0006 });
          for (const z of FRAMES) if (z > cuts[i] + 0.04 && z < cuts[i + 1] - 0.04) for (const k of [-0.27, 0.27]) m.bolt(add(add(at(z + k * 0.12), up, k * next), out, thick / 2), out, bolts, material);
        }
      }
      y += next;
    }
  };
  const FRAMES = [-2.25, -1.6, -0.95, -0.52, 0.52, 0.95, 1.6, 2.25];
  strakes('surface:tarred', -1.05, 0.36, 0.2, 0.1, 0.19, 1, { round: 0.007, bolts: 0.013, wear: 0.7 });
  strakes('surface:painted/ochre', 0.36, 1.2, 0.21, 0.09, 0.185, 1, { round: 0.006, bolts: 0.012, wear: 0.8, row: 2 });
  strakes('surface:tarred', 1.2, RAIL, 0.2, 0.09, 0.185, 1, { round: 0.006, bolts: 0.012, wear: 0.7, row: 1 });
  // Inside: heavier planks low down, thinner ones above, red as they often were.
  strakes('surface:painted/red', 0.12, PORT.low, 0.15, 0.09, -0.085, -1, { round: 0.008, bolts: 0.011, wear: 0.95, row: 3 });
  strakes('surface:painted/red', PORT.low, RAIL, 0.2, 0.05, -0.065, -1, { round: 0.005, bolts: 0.009, wear: 0.9, row: 1 });
  // Wales and a moulding outside.
  for (const [y, h, t] of [[0.27, 0.24, 0.17], [1.23, 0.07, 0.15]]) m.board('surface:tarred', [0.2 + lean(y), y, -HALF], [0.2 + lean(y), y, HALF], slope(y).map((c) => -c), unit(cross(slope(y), Z)), h, t, { round: 0.022, wear: 0.8 });
  // The timbers round the port.
  const x = 0.06 + lean(0.8), deep = 0.36;
  for (const y of [PORT.low - 0.03, PORT.high + 0.03]) m.board('surface:painted/red', [x, y, -PORT.z - 0.06], [x, y, PORT.z + 0.06], X, Y, deep, 0.09, { round: 0.012, wear: 1 });
  for (const s of [-1, 1]) m.board('surface:painted/red', [x + lean(0.3), PORT.low, s * (PORT.z + 0.03)], [x, PORT.high, s * (PORT.z + 0.03)], X, Z, deep, 0.09, { round: 0.012, wear: 1 });
  // Rail: a broad cap on a thinner one.
  const top = lean(RAIL) + 0.06;
  m.board('surface:spar', [top, RAIL + 0.03, -HALF], [top, RAIL + 0.03, HALF], X, Y, 0.36, 0.06, { round: 0.012, wear: 0.9 });
  m.board('surface:spar', [top, RAIL + 0.098, -HALF], [top, RAIL + 0.098, HALF], X, Y, 0.43, 0.075, { round: 0.03, wear: 1 });
  for (const z of FRAMES) m.lathe('surface:deck', [top + between(-0.04, 0.04), RAIL + 0.131, z], Y, [[0, 0.014], [0.005, 0.0135], [0.0058, 0.0001]], { sides: 12, look: 0.35 });

  // Copper below: overlapping sheets with rows of nails.
  let y = -1.05;
  for (let row = 0; y > WATER - 0.7; row++, y -= 0.34) for (let z = -HALF - (row % 2) * 0.6; z < HALF; z += 1.18) {
    const [a, b] = [Math.max(z, -HALF), Math.min(z + 1.2, HALF)], up = slope(y - 0.18);
    if (b - a < 0.1) continue;
    const out = unit(cross(up, Z)), at = (s) => add([0.247 + lean(y - 0.18), y - 0.18, s], out, between(0, 0.001) + (row % 2) * 0.0012);
    m.board('surface:copper', at(a), at(b), up.map((c) => -c), out, 0.365, 0.004, { round: 0.0015, wear: 0.8, bow: 0.003, steps: 4 });
    for (let s = a + 0.05; s < b; s += 0.1) m.lathe('surface:copper', add(add(at(s), up, 0.168), out, 0.002), out, [[0, 0.006], [0.0015, 0.004], [0.002, 0.0001]], { sides: 6, look: 0.8 });
  }
  return { slope, top };
}

/** A port lid, lifted, with its straps and tackle. */
function buildLid(m) {
  const hinge = [0.27 + lean(PORT.high), PORT.high + 0.1, 0], out = unit([0.94, 0.34, 0]), n = unit(cross(Z, out)), h = PORT.high - PORT.low + 0.02;
  for (let i = 0; i < 3; i++) m.board('surface:painted/ochre', add(add(hinge, out, (h * (i + 0.5)) / 3), Z, -PORT.z + 0.01), add(add(hinge, out, (h * (i + 0.5)) / 3), Z, PORT.z - 0.01), out, n, h / 3 - 0.004, 0.05, { round: 0.006 });
  for (let i = 0; i < 4; i++) m.board('surface:painted/red', add(add(add(hinge, Z, -PORT.z + 0.03 + (i + 0.5) * 0.195), n, -0.045), out, 0.02), add(add(add(hinge, Z, -PORT.z + 0.03 + (i + 0.5) * 0.195), n, -0.045), out, h - 0.02), Z, n, 0.19, 0.04, { round: 0.006 });
  for (const z of [-0.24, 0.24]) {
    m.board('surface:iron', add(add(add(hinge, Z, z), n, 0.029), out, -0.04), add(add(add(hinge, Z, z), n, 0.029), out, h * 0.86), Z, n, 0.055, 0.009, { round: 0.003, wear: 0.9 });
    m.lathe('surface:iron', add(add(hinge, Z, z - 0.045), out, -0.03), Z, [[0, 0.0001], [0, 0.016], [0.09, 0.016], [0.09, 0.0001]], { sides: 14 });
    for (const k of [0.15, 0.4, 0.62]) m.bolt(add(add(add(hinge, Z, z), n, 0.033), out, k * h), n, 0.011);
    m.ring(add(add(add(hinge, Z, z), n, 0.05), out, h * 0.8), Z, 0.022, 0.005);
    const eye = add(add(add(hinge, Z, z), n, 0.06), out, h * 0.8);
    m.rope([eye, add(eye, [-0.2, 0.09, 0]), [0.245 + lean(1.5), 1.5, z * 0.96]], 0.008, { tarred: true });
  }
}

function buildGun(m) {
  const wood = 'surface:painted/red', iron = 'surface:iron', axis = unit([1, 0.012, 0]), breech = [-1.86, 0.79, 0];
  // Barrel: [distance from the breech ring, radius].
  const R = (a, r) => [[a, r], [a + 0.008, r + 0.009], [a + 0.022, r + 0.009], [a + 0.03, r]];
  m.lathe(iron, breech, axis, [[-0.25, 0.0001], [-0.245, 0.03], [-0.22, 0.05], [-0.18, 0.05], [-0.15, 0.03], [-0.12, 0.034], [-0.09, 0.075], [-0.04, 0.14], [-0.01, 0.168], [0, 0.186], [0.045, 0.186], [0.055, 0.168],
    ...R(0.18, 0.163), [0.5, 0.152], ...R(0.52, 0.146), [0.95, 0.131], ...R(0.97, 0.124), [1.5, 0.107], ...R(1.95, 0.095), [2.02, 0.094], [2.1, 0.104], [2.17, 0.122], [2.2, 0.124], [2.225, 0.116], [2.235, 0.1], [2.24, 0.062], [2.235, 0.054], [1.7, 0.053], [1.7, 0.0001]], { sides: 48, wear: 0.8 });
  const trunnion = add(breech, axis, 0.93);
  m.lathe(iron, add(trunnion, Z, -0.27), Z, [[0, 0.0001], [0, 0.05], [0.004, 0.054], [0.536, 0.054], [0.54, 0.05], [0.54, 0.0001]], { sides: 24 });
  m.lathe(iron, add(add(breech, axis, 0.09), Y, 0.158), Y, [[0, 0.02], [0.014, 0.018], [0.016, 0.006], [0.01, 0.0001]], { sides: 12 });

  // Carriage: stepped cheeks as three blocks each, axles, trucks, bed and quoin.
  const tx = trunnion[0];
  for (const s of [-1, 1]) {
    const o = [0, 0, s * 0.215];
    const blocks = [[[tx - 0.2, 0.22], [tx + 0.24, 0.22], [tx + 0.24, 0.6], [tx + 0.16, 0.74], [tx - 0.2, 0.74]], [[tx - 0.46, 0.22], [tx - 0.2, 0.22], [tx - 0.2, 0.62], [tx - 0.46, 0.62]], [[tx - 0.72, 0.22], [tx - 0.46, 0.22], [tx - 0.46, 0.5], [tx - 0.72, 0.5]], [[tx - 0.98, 0.22], [tx - 0.72, 0.22], [tx - 0.72, 0.38], [tx - 0.98, 0.38]]];
    for (const b of blocks) m.slab(wood, o, X, Y, b, 0.095, { round: 0.009 });
    m.board(iron, [tx - 0.12, 0.752, s * 0.215], [tx - 0.05, 0.752, s * 0.215], Z, Y, 0.07, 0.012, { round: 0.003 });
    m.board(iron, [tx + 0.05, 0.752, s * 0.215], [tx + 0.13, 0.752, s * 0.215], Z, Y, 0.07, 0.012, { round: 0.003 });
    m.tube(iron, Array.from({ length: 13 }, (_, i) => [tx + Math.cos((Math.PI * i) / 12) * 0.064, 0.79 + Math.sin((Math.PI * i) / 12) * 0.064, s * 0.215]), 0.011, { sides: 8, look: 0.7 });
    for (const [x, y] of [[-0.12, 0.34], [0.14, 0.34], [-0.33, 0.45], [-0.33, 0.3], [-0.6, 0.34], [-0.86, 0.3], [0.05, 0.6]]) m.bolt([tx + x, y, s * 0.2625], [0, 0, s], 0.016);
    m.ring([tx - 0.33, 0.56, s * 0.29], X, 0.036, 0.0075); m.bolt([tx - 0.33, 0.596, s * 0.263], [0, 0, s], 0.018);
    m.ring([tx - 0.9, 0.3, s * 0.285], X, 0.028, 0.006);
  }
  for (const [x, r] of [[tx + 0.08, 0.17], [tx - 0.8, 0.145]]) {
    m.board(wood, [x, r + 0.01, -0.3], [x, r + 0.01, 0.3], X, Y, 0.13, 0.13, { round: 0.012 });
    for (const s of [-1, 1]) {
      m.lathe('surface:spar', [x, r, s * 0.3], [0, 0, s], [[0, 0.03], [0, r - 0.01], [0.01, r], [0.085, r], [0.095, r - 0.01], [0.095, 0.045]], { sides: 36, wear: 1 });
      m.lathe(iron, [x, r, s * 0.395], [0, 0, s], [[0, 0.055], [0.006, 0.054], [0.008, 0.036], [0.04, 0.035], [0.045, 0.028], [0.045, 0.0001]], { sides: 20 });
      m.board(iron, [x, r - 0.05, s * 0.42], [x, r + 0.055, s * 0.42], X, Z, 0.012, 0.012, { round: 0.002 });
    }
  }
  m.board(wood, [tx - 0.95, 0.4, 0], [tx - 0.1, 0.48, 0], Z, Y, 0.2, 0.05);
  m.slab('surface:spar', [0, 0, 0], X, Y, [[breech[0] - 0.05, 0.45], [breech[0] + 0.3, 0.49], [breech[0] + 0.3, 0.6], [breech[0] - 0.05, 0.63]], 0.13);

  // Breeching: thick rope from the side, round the cascabel and back.
  const eye = (s) => [-0.13 + lean(0.6), 0.62, s * 0.74];
  for (const s of [-1, 1]) { m.ring(add(eye(s), [-0.035, 0, 0]), Z, 0.05, 0.011); m.bolt(add(eye(s), [0.02, 0.05, 0]), [-1, 0, 0], 0.024); }
  const neck = add(breech, axis, -0.165), half = (s) => [add(eye(s), [-0.05, -0.02, 0]), [-0.4, 0.3, s * 0.83], [-0.85, 0.12, s * 0.72], [-1.35, 0.24, s * 0.5], [-1.75, 0.6, s * 0.24], add(neck, [-0.02, 0.0, s * 0.065])];
  m.rope([...half(-1), add(neck, [-0.07, 0, 0]), ...half(1).reverse()], 0.024, { sides: 8 });
  // Side tackles: two blocks and four parts of rope each.
  for (const s of [-1, 1]) {
    const from = [-0.2 + lean(0.5), 0.5, s * 1.02], to = [tx - 0.86, 0.33, s * 0.36], way = unit(sub(to, from)), one = add(from, way, 0.17), two = add(to, way, -0.17);
    m.ring(add(from, [0.05, 0, 0]), Z, 0.034, 0.008); m.bolt([-0.105 + lean(0.5), 0.53, s * 1.02], [-1, 0, 0], 0.02);
    for (const [at, d] of [[one, way], [two, way.map((c) => -c)]]) {
      const flat = unit(cross(d, Y));
      m.slab('surface:spar', at, d, unit(cross(flat, d)), Array.from({ length: 14 }, (_, i) => [Math.cos((TAU * i) / 14) * 0.085, Math.sin((TAU * i) / 14) * 0.058]), 0.062, { round: 0.02 });
      m.rope([add(at, d, -0.13), add(at, unit(cross(flat, d)), 0.062), add(at, d, 0.09), add(at, unit(cross(flat, d)), -0.062), add(at, d, -0.128)], 0.0075);
      m.lathe(iron, add(at, flat, -0.036), flat, [[0, 0.0001], [0, 0.012], [0.072, 0.012], [0.072, 0.0001]], { sides: 10 });
    }
    const lift = unit(cross(way, unit(cross(way, Y))));
    for (const k of [-0.035, -0.012, 0.012, 0.035]) m.rope([add(one, lift, k), add(add(one, sub(two, one), 0.5), Y, -0.012), add(two, lift, k)], 0.0085);
    m.rope([add(two, lift, 0.04), [two[0] - 0.1, 0.12, s * 0.62], [two[0] + 0.1, 0.014, s * 0.86], [two[0] + 0.35, 0.012, s * 0.98]], 0.0085);
    coil(m, [two[0] + 0.52, 0, s * 1.2], 0.15, 6, 0.0085, 2);
  }
}

/** Rope laid down in a flat coil. */
function coil(m, at, r, turns, rope, layers = 1) {
  const points = [];
  for (let l = 0; l < layers; l++) for (let i = 0; i <= turns * 14; i++) {
    const k = i / (turns * 14), t = i * (TAU / 14), size = r * (l % 2 ? k * 0.85 + 0.15 : 1 - k * 0.85) + between(-0.0025, 0.0025);
    points.push([at[0] + Math.cos(t) * size, at[1] + rope * (1.05 + l * 1.8) + between(0, 0.001), at[2] + Math.sin(t) * size]);
  }
  m.rope(points, rope);
}

function buildFittings(m) {
  // A rack of belaying pins with ropes made fast, a garland of shot and a big coil.
  const y = 1.36, x = -0.2 + lean(1.36);
  m.board('surface:spar', [x, y, 1.05], [x, y, 2.4], X, Y, 0.13, 0.05, { round: 0.01, wear: 1 });
  for (const z of [1.15, 2.3]) m.board('surface:iron', [x + 0.05, y - 0.12, z], [x + 0.02, y - 0.03, z], Z, X, 0.03, 0.012, { round: 0.003 });
  for (let i = 0; i < 5; i++) {
    const z = 1.25 + i * 0.235;
    m.lathe('surface:spar', [x, y - 0.19, z], Y, [[0, 0.0001], [0.004, 0.011], [0.18, 0.0135], [0.215, 0.0135], [0.225, 0.02], [0.27, 0.021], [0.32, 0.016], [0.36, 0.017], [0.38, 0.011], [0.385, 0.0001]], { sides: 16, wear: 0.9 });
    if (i === 3) continue;
    for (let k = 0; k < 3; k++) m.rope([[x - 0.022, y + 0.075 + k * 0.012, z - 0.022], [x - 0.03, y, z + 0.03 - k * 0.01], [x - 0.022, y - 0.085 - k * 0.012, z + 0.022], [x + 0.022, y - 0.09 - k * 0.012, z - 0.02], [x + 0.03, y, z + 0.02], [x + 0.022, y + 0.08 + k * 0.012, z + 0.02], [x - 0.022, y + 0.083 + k * 0.012, z - 0.02]], 0.0085);
    for (let k = 0; k < 4; k++) {
      const drop = 0.52 + 0.07 * k + between(-0.03, 0.03), w = 0.045 + 0.012 * k;
      m.rope([[x - 0.03 - k * 0.012, y + 0.05, z], [x - 0.05 - k * 0.013, y - 0.1, z - w], [x - 0.052 - k * 0.012, y - drop * 0.7, z - w * 1.1], [x - 0.05 - k * 0.012, y - drop, z], [x - 0.052 - k * 0.012, y - drop * 0.7, z + w * 1.1], [x - 0.05 - k * 0.013, y - 0.1, z + w], [x - 0.03 - k * 0.012, y + 0.052, z + 0.004]], 0.0085);
    }
    m.rope([[x + 0.0, y + 0.02, z], [x + 0.05, y + 0.5, z - 0.02], [x + 0.12, 4.2, z - 0.1]], 0.0085);
  }
  for (const s of [-1.75]) {
    m.board('surface:spar', [-0.42, 0.05, s - 0.62], [-0.42, 0.05, s + 0.62], X, Y, 0.15, 0.1, { round: 0.012, wear: 1 });
    for (let i = 0; i < 9; i++) m.lathe('surface:iron', [-0.42, 0.075, s - 0.52 + i * 0.13], Y, Array.from({ length: 15 }, (_, k) => [0.053 - Math.cos((Math.PI * k) / 14) * 0.053, Math.max(0.0001, Math.sin((Math.PI * k) / 14) * 0.053)]), { sides: 24, wear: 0.2, look: 0.52 + 0.1 * random() });
  }
  coil(m, [-0.95, 0, 1.9], 0.33, 7, 0.02, 3);
  for (const z of [-2.2, 2.05]) { m.ring([-1.5, 0.018, z], [0.1, 1, 0.1], 0.055, 0.011); m.lathe('surface:iron', [-1.5 + 0.055, 0, z], Y, [[0, 0.03], [0.004, 0.029], [0.005, 0.016], [0.02, 0.014], [0.026, 0.0001]], { sides: 14 }); }
}

const TINTS = { 'painted/ochre': [0.6, 0.39, 0.15], 'painted/red': [0.4, 0.085, 0.06], 'rope/tarred': [0.16, 0.12, 0.09] };

/** Turns every triangle to face the way its normals point, whichever way round a board was given. */
function faceOutward({ p, n, index }) {
  const at = (list, i) => [list[i * 3], list[i * 3 + 1], list[i * 3 + 2]];
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, c] = index.slice(i, i + 3), face = cross(sub(at(p, b), at(p, a)), sub(at(p, c), at(p, a)));
    if (dot(face, at(n, a)) + dot(face, at(n, b)) + dot(face, at(n, c)) < 0) [index[i + 1], index[i + 2]] = [c, b];
  }
}

export async function makeCorner(library) {
  seed = 20261225;
  const m = new Parts(library);
  buildDeck(m); buildSide(m); buildLid(m); buildGun(m); buildFittings(m);
  return (await newIO()).writeBinary(assemble(m));
}

/** One plank with tiny pictures of its own: enough to run the surface shader in checks without the library. */
export async function makePlank(library) {
  seed = 1;
  const m = new Parts(library), side = 32;
  m.board('surface:deck', [0, 0, -0.6], [0, 0, 0.6], X, Y, 0.3, 0.06);
  const document = assemble(m), [material] = document.getRoot().listMaterials();
  const picture = async (name, pixel) => document.createTexture(name).setMimeType('image/png').setImage(await sharp(Buffer.from(Array.from({ length: side * side }, (_, i) => pixel(i % side, random())).flat()), { raw: { width: side, height: side, channels: 3 } }).png().toBuffer());
  const shades = await picture('orm', (_, r) => [255, 170 + 60 * r, 0].map(Math.round));
  material.setName('plank').setExtras({ surface: readSurface(library, 'deck').look })
    .setBaseColorTexture(await picture('color', (x, r) => [0.62, 0.55, 0.45].map((c) => Math.round(c * (180 + 40 * Math.sin(x) + 30 * r)))))
    .setNormalTexture(await picture('normal', (x) => [Math.round(128 + 20 * Math.cos(x)), 128, 254]))
    .setMetallicRoughnessTexture(shades).setOcclusionTexture(shades);
  return (await newIO()).writeBinary(document);
}

function assemble(m) {
  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene('corner');
  const store = (type, array) => document.createAccessor().setType(type).setArray(array).setBuffer(buffer);
  for (const [name, part] of [...m.parts].sort(([a], [b]) => (a < b ? -1 : 1))) {
    faceOutward(part);
    const tint = TINTS[name.replace('surface:', '')] ?? [1, 1, 1], material = document.createMaterial(name).setBaseColorFactor([...tint, 1]);
    const primitive = document.createPrimitive().setMaterial(material).setIndices(store('SCALAR', new Uint32Array(part.index)))
      .setAttribute('POSITION', store('VEC3', new Float32Array(part.p))).setAttribute('NORMAL', store('VEC3', new Float32Array(part.n)))
      .setAttribute('TEXCOORD_0', store('VEC2', new Float32Array(part.uv))).setAttribute('TEXCOORD_1', store('VEC2', new Float32Array(part.look)));
    scene.addChild(document.createNode(name.replace('surface:', '')).setMesh(document.createMesh(name).addPrimitive(primitive)));
  }
  return document;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const here = fileURLToPath(new URL('../../', import.meta.url)), out = process.argv[2] ?? join(here, 'out/made'), bytes = await makeCorner(join(here, 'assets/surfaces'));
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'corner.glb'), bytes);
  writeFileSync(join(out, 'corner.cook.json'), `${JSON.stringify({ source: 'corner.glb', surfaces: { from: '../../assets/surfaces', link: '../surfaces' } }, null, 2)}\n`);
  writeFileSync(join(out, 'plank.glb'), await makePlank(join(here, 'assets/surfaces')));
  writeFileSync(join(out, 'plank.cook.json'), `${JSON.stringify({ source: 'plank.glb' }, null, 2)}\n`);
  console.log(`corner.glb: ${(bytes.length / 1e6).toFixed(1)} MB`);
}
