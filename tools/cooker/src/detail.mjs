// Shipbuilding in detail: boards with rounded edges, turned parts, laid rope, a gun. Used by make-detailed-ship.mjs.
// Every piece shows its own part of a scan, so nothing repeats. Level 0 is for a few metres away, 1 for across the
// water, 2 for far off.
import { Document } from '@gltf-transform/core';
import { readSurface } from './surfaces.mjs';

const TAU = 2 * Math.PI;

// ---- Numbers and vectors.
let seed = 1;
/** Starts the random numbers again from a name, so that a plank looks the same at every level and never changes. */
export function restart(name) { seed = 2166136261; for (const c of String(name)) seed = Math.imul(seed ^ c.charCodeAt(0), 16777619) >>> 0; }
export const random = () => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; const s = Math.imul(seed ^ (seed >>> 15), 2246822519); return ((s ^ (s >>> 13)) >>> 0) / 2 ** 32; };
export const between = (a, b) => a + (b - a) * random(), pick = (list) => list[Math.floor(random() * list.length)];
export const add = (a, b, k = 1) => a.map((v, i) => v + b[i] * k), sub = (a, b) => add(a, b, -1), dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const unit = (v) => { const l = Math.hypot(...v) || 1; return v.map((c) => c / l); };
export const X = [1, 0, 0], Y = [0, 1, 0], Z = [0, 0, 1];

// ---- Meshes, one for each material.
export class Parts {
  constructor(library, level = 0) { Object.assign(this, { library, level, parts: new Map(), place: null }); }
  part(material) {
    if (!this.parts.has(material)) this.parts.set(material, { p: [], n: [], uv: [], look: [], index: [] });
    return this.parts.get(material);
  }
  surface(material) { return readSurface(this.library, /^surface:([\w-]+)/.exec(material)[1]); }
  /** Builds something in its own axes: `x` and `up` are where its x and y point, `scale` its size. Scans keep their real size. */
  at(origin, x, scale, build, up = Y) {
    const side = unit(x), ahead = cross(side, up), before = this.place;
    const turn = (v) => add(add(add([0, 0, 0], side, v[0]), up, v[1]), ahead, v[2]);
    this.place = { point: (p) => add(origin, turn(p), scale), turn, scale };
    try { build(); } finally { this.place = before; }
  }
  /** `look`: a random number for each piece, and 0.5 plain, below it dirt in a corner, above it wear on an edge. */
  vertex(part, p, n, uv, look) {
    const { place } = this;
    part.p.push(...(place ? place.point(p) : p)); part.n.push(...(place ? place.turn(n) : n)); part.uv.push(...(place ? uv.map((v) => v * place.scale) : uv)); part.look.push(...look);
    return part.p.length / 3 - 1;
  }

  /** `far` parts are only seen from tens of metres away: what is smaller than a hand there is left out. */
  tiny(...sizes) { return this.far && Math.max(...sizes) * (this.place?.scale ?? 1) < 0.11; }

  /** A straight board from `from` to `to`, `width` along `side` and `thick` along `up`, both measured across its middle line. */
  board(material, from, to, side, up, width, thick, { steps, bow = 0, ...options } = {}) {
    const length = Math.hypot(...sub(to, from));
    if (this.tiny(width, length)) return;
    steps ??= Math.max(1, Math.round((length * (this.place?.scale ?? 1)) / [0.5, 1.2, 4][this.level]));
    const lift = between(-1, 1) * bow, frames = [];
    for (let i = 0; i <= steps; i++) {
      const k = i / steps;
      frames.push({ p: add(add(from, sub(to, from), k), up, lift * Math.sin(Math.PI * k)), side, up, width });
    }
    this.sweep(material, frames, thick, options);
  }

  /**
   * A board through `frames` of { p: its middle, side, up, width }. Its long edges are rounded by `round`, it shows its
   * own strip of a scanned board, and it is most worn along its edges and at its ends. `handled` wears the upper face.
   * `laid` boards lie side by side on something, with tar between them: the shader knows it by the 0.2 of their sides.
   */
  sweep(material, frames, thick, { round = 0.006, wear = 0.8, handled = 0, sheet = false, laid = false } = {}) {
    // A metal sheet has no edges to round.
    const part = this.part(material), s = this.surface(material), level = sheet ? Math.max(1, this.level) : this.level, k = this.place?.scale ?? 1;
    const strip = s.boards ? pick(s.boards) : [0, 1], room = ((strip[1] - strip[0]) * s.size) / k, widest = Math.max(...frames.map((f) => f.width));
    const across = Math.min(widest, room * 0.96), start = (strip[0] * s.size) / k + between(0, Math.max(0, room - across));
    const down = between(0, s.size), flip = random() < 0.5 ? -1 : 1, id = random(), t = thick / 2;
    const r = Math.min(round, thick * 0.45, widest * 0.45), E = 0.5 + wear / 2, D = laid && !sheet ? 0.2 : 0.34, F = 0.5 + handled / 2;
    // Around the board, for half width w: [across, up, normal across, normal up, look, share of the scanned board].
    const ring = level === 0 ? (w) => {
      const e = Math.max(0, Math.min(0.022 / k, (w - r) * 0.7));
      return [[-w + r, t, 0, 1, E, 0.02], [-w + r + e, t, 0, 1, F, 0.12], [w - r - e, t, 0, 1, F, 0.88], [w - r, t, 0, 1, E, 0.98], [w, t - r, 1, 0, E, 1], [w, -t + r, 1, 0, D, 0.8], [w - r, -t, 0, -1, D, 0.98], [-w + r, -t, 0, -1, D, 0.02], [-w, -t + r, -1, 0, D, 0.2], [-w, t - r, -1, 0, E, 0]];
    } : level === 1 ? (w) => [[-w, t, -0.04, 1, F, 0], [w, t, 0.04, 1, F, 1], [w, -t, 1, -0.5, D, 0.9], [-w, -t, -1, -0.5, D, 0.1]]
      : (w) => [[-w, t, 0, 1, F, 0], [w, t, 0, 1, F, 1]];
    const uvAt = (f, v) => { const a = ((start + across * f) / s.size) , b = (down / k + v * flip) / s.size; return s.grain === 'u' ? [b, a] : [a, b]; };
    // Two more frames just inside the ends carry the worn ends.
    if (level === 0 && wear > 0) {
      const near = (a, b) => { const l = Math.hypot(...sub(b.p, a.p)), q = Math.min(0.4, 0.05 / k / l); return { p: add(a.p, sub(b.p, a.p), q), side: a.side, up: a.up, width: a.width + (b.width - a.width) * q }; };
      frames = [frames[0], near(frames[0], frames[1]), ...frames.slice(1, -1), near(frames.at(-1), frames.at(-2)), frames.at(-1)];
    }
    let far = 0;
    const rows = frames.map((f, i) => {
      if (i) far += Math.hypot(...sub(f.p, frames[i - 1].p));
      const end = wear > 0 && (i === 0 || i === frames.length - 1);
      return ring(f.width / 2).map(([a, b, na, nb, l, share]) => {
        const p = add(add(f.p, f.side, a), f.up, b), n = unit(add(f.side.map((c) => c * na), f.up, nb));
        return { p, share, b, id: this.vertex(part, p, n, uvAt(share, far), [id, end && l >= 0.5 ? Math.max(l, 0.5 + wear * 0.42) : l]) };
      });
    });
    const count = rows[0].length, sides = level === 2 ? 1 : count;
    for (let i = 0; i + 1 < rows.length; i++) for (let j = 0; j < sides; j++) {
      // Nobody sees the underside of a plank that lies on something.
      if (laid && ((level === 0 && j >= 5 && j <= 7) || (level === 1 && j === 2))) continue;
      const q = (j + 1) % count, [a, b, c, d] = [rows[i][j], rows[i][q], rows[i + 1][q], rows[i + 1][j]].map((v) => v.id);
      part.index.push(a, b, c, a, c, d);
    }
    if (level < 2) for (const [row, other] of [[rows[0], rows[1]], [rows.at(-1), rows.at(-2)]]) {
      const n = unit(sub(row[0].p, other[0].p)), ids = row.map(({ p, share, b }) => this.vertex(part, p, n, uvAt(share, b), [id, 0.44]));
      for (let j = 1; j + 1 < count; j++) part.index.push(ids[0], ids[j], ids[j + 1]);
    }
  }

  /** Turns a profile of [distance along, radius] about an axis. `sharp` profiles keep their corners. */
  lathe(material, base, axis, profile, { sides = 32, wear = 0.5, look } = {}) {
    const { level } = this;
    if (this.tiny(Math.max(...profile.map((q) => q[1])) * 2, Math.abs(profile.at(-1)[0] - profile[0][0]))) return;
    if (level) { sides = Math.max(level === 1 ? 6 : 4, Math.round(sides / (level === 1 ? 3.6 : 7))); profile = simpler(profile, (level === 1 ? 0.012 : 0.05) / (this.place?.scale ?? 1)); }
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
  bolt(at, out, r = 0.014, material = 'surface:iron') { if (this.level === 0) this.lathe(material, at, out, [[0, r * 1.2], [0.008, r * 0.8], [0.011, 0.0001]], { sides: 5, wear: 0.7 }); }

  /** A round bar bent along points. */
  tube(material, points, radius, { sides = 8, closed = false, look = 0.5, id = random(), twist = 0, stretch = 1 } = {}) {
    // A rope tells the shader how thick it is, so that it never gets thinner than a pixel. A net would turn solid.
    if (material.startsWith('surface:rope') && material !== 'surface:rope/net' && typeof radius === 'number' && radius < 0.06) look = 1 + radius * (this.place?.scale ?? 1);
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
  rope(points, r, { sides = 4, tarred = false, plain = false } = {}) {
    if (this.far && r * (this.place?.scale ?? 1) < 0.012) return;
    const { level } = this, id = random(), material = tarred ? 'surface:rope/tarred' : 'surface:rope';
    if (level === 2 && r < 0.02) return;
    // Laid strands only show on rope thicker than a finger. Thin lines on a small gun are made a little stouter.
    const real = r * (this.place?.scale ?? 1);
    if (real < 0.0065) r *= 1.4;
    if (level || plain || real < 0.0065) return void this.tube(material, resample(points, r * [5, 14, 30][level]), r, { sides: [5, 4, 3][level], id, look: 0.47 });
    const line = resample(points, r * 2.4), pitch = r * 7.5;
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

  ring(at, normal, r, bar, material = 'surface:iron', fine = 16) {
    if (this.level === 2 || this.tiny(r * 2)) return;
    const steps = this.level ? 8 : fine;
    const u = unit(cross(normal, Math.abs(normal[1]) < 0.9 ? Y : X)), v = cross(unit(normal), u);
    this.tube(material, Array.from({ length: steps + 1 }, (_, i) => add(add(at, u, Math.cos((TAU * i) / steps) * r), v, Math.sin((TAU * i) / steps) * r)), bar, { closed: true, sides: this.level || fine < 16 ? 4 : 6, look: 0.6 });
  }

  /** A flat outline (points [a, b]) with thickness, for cheeks and brackets. Outline must be convex pieces. */
  slab(material, origin, a, b, outline, thick, { round = 0.008 } = {}) {
    const part = this.part(material), s = this.surface(material), n = unit(cross(a, b)), id = random(), shift = [random(), random()], uv = (q) => { const [c, d] = [q[0] / s.size + shift[0], q[1] / s.size + shift[1]]; return s.grain === 'v' ? [d, c] : [c, d]; };
    const at = (q, k) => add(add(add(origin, a, q[0]), b, q[1]), n, k), count = outline.length, center = outline.reduce((m, q) => [m[0] + q[0] / count, m[1] + q[1] / count], [0, 0]);
    if (this.level) round = 0;
    const inner = outline.map((q) => { const d = [center[0] - q[0], center[1] - q[1]], l = Math.hypot(...d); return [q[0] + (d[0] / l) * round * 1.4, q[1] + (d[1] / l) * round * 1.4]; });
    for (const f of [1, -1]) {
      const ids = inner.map((q) => this.vertex(part, at(q, (f * thick) / 2), n.map((c) => c * f), uv(q), [id, 0.5]));
      for (let i = 1; i + 1 < count; i++) part.index.push(...(f > 0 ? [ids[0], ids[i], ids[i + 1]] : [ids[0], ids[i + 1], ids[i]]));
    }
    outline.forEach((q, i) => {
      const r = outline[(i + 1) % count], out = unit(add(a.map((c) => c * (r[1] - q[1])), b, q[0] - r[0])), far = Math.hypot(r[0] - q[0], r[1] - q[1]);
      const strip = (p0, k0, n0, p1, k1, n1, l) => { const e = [[p0[0], k0, n0, 0, 0], [p0[1], k0, n0, far, 0], [p1[1], k1, n1, far, Math.abs(k1 - k0)], [p1[0], k1, n1, 0, Math.abs(k1 - k0)]].map(([p, k, m, u, v]) => this.vertex(part, at(p, k), m, uv([u + q[0], v + q[1]]), [id, l])); part.index.push(e[0], e[1], e[2], e[0], e[2], e[3]); };
      const [h, m] = [thick / 2, thick / 2 - round], back = n.map((c) => -c);
      strip([q, r], -m, out, [q, r], m, out, 0.5);
      if (!round) return;
      strip([q, r], m, out, [inner[i], inner[(i + 1) % count]], h, n, 0.9);
      strip([inner[i], inner[(i + 1) % count]], -h, back, [q, r], -m, out, 0.9);
    });
  }
}

/** A profile without steps shorter than `least`, but with both its ends. */
function simpler(profile, least) {
  const kept = [profile[0]];
  for (const q of profile.slice(1, -1)) if (Math.hypot(q[0] - kept.at(-1)[0], q[1] - kept.at(-1)[1]) >= least) kept.push(q);
  return [...kept, profile.at(-1)];
}

/** Points at even distances along a smooth curve through the given ones. */
export function resample(points, step) {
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

/** A lifted port lid, `wide` and `high`, hinged at the origin and pointing out along +X. */
export function buildLid(m, wide, high) {
  const out = unit([0.94, 0.34, 0]), n = unit(cross(Z, out)), half = wide / 2;
  for (let i = 0; i < 3; i++) m.board('surface:painted/ochre', add([0, 0, -half + 0.006], out, (high * (i + 0.5)) / 3), add([0, 0, half - 0.006], out, (high * (i + 0.5)) / 3), out, n, high / 3 - 0.003, 0.035, { round: 0.005 });
  for (let i = 0; i < 3; i++) { const z = -half + (wide * (i + 0.5)) / 3; m.board('surface:painted/red', add(add([0, 0, z], n, -0.03), out, 0.015), add(add([0, 0, z], n, -0.03), out, high - 0.015), Z, n, wide / 3 - 0.004, 0.026, { round: 0.005 }); }
  for (const z of [-half * 0.6, half * 0.6]) {
    m.board('surface:iron', add(add([0, 0, z], n, 0.021), out, -0.03), add(add([0, 0, z], n, 0.021), out, high * 0.88), Z, n, 0.04, 0.007, { round: 0.002, wear: 0.9 });
    m.lathe('surface:iron', add([0, 0, z - 0.03], out, -0.02), Z, [[0, 0.0001], [0, 0.012], [0.06, 0.012], [0.06, 0.0001]], { sides: 12 });
    for (const k of [0.2, 0.5, 0.75]) m.bolt(add(add([0, 0, z], n, 0.024), out, k * high), n, 0.009);
    const eye = add(add([0, 0, z], n, 0.035), out, high * 0.82);
    m.ring(eye, Z, 0.016, 0.004);
    m.rope([eye, add(eye, [-0.12, 0.05, 0]), [-0.02, 0.3, z * 0.96]], 0.006, { tarred: true });
  }
}

/** `out` moves the gun outboard. `fine`: laid ropes and coils on the deck. */
export function buildGun(m, { out = 0, fine = true } = {}) {
  const wood = 'surface:painted/red', iron = 'surface:iron', axis = unit([1, 0.012, 0]), breech = [-1.86 + out, 0.79, 0];
  // Barrel: [distance from the breech ring, radius].
  const R = (a, r) => [[a, r], [a + 0.008, r + 0.009], [a + 0.022, r + 0.009], [a + 0.03, r]];
  m.lathe(iron, breech, axis, [[-0.25, 0.0001], [-0.245, 0.03], [-0.22, 0.05], [-0.18, 0.05], [-0.15, 0.03], [-0.12, 0.034], [-0.09, 0.075], [-0.04, 0.14], [-0.01, 0.168], [0, 0.186], [0.045, 0.186], [0.055, 0.168],
    ...R(0.18, 0.163), [0.5, 0.152], ...R(0.52, 0.146), [0.95, 0.131], ...R(0.97, 0.124), [1.5, 0.107], ...R(1.95, 0.095), [2.02, 0.094], [2.1, 0.104], [2.17, 0.122], [2.2, 0.124], [2.225, 0.116], [2.235, 0.1], [2.24, 0.062], [2.235, 0.054], [1.7, 0.053], [1.7, 0.0001]], { sides: 36, wear: 0.6 });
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
  const eye = (s) => [-0.13, 0.62, s * 0.74];
  for (const s of [-1, 1]) { m.ring(add(eye(s), [-0.035, 0, 0]), Z, 0.05, 0.011); m.bolt(add(eye(s), [0.02, 0.05, 0]), [-1, 0, 0], 0.024); }
  const neck = add(breech, axis, -0.165), half = (s) => [add(eye(s), [-0.05, -0.02, 0]), [-0.4, 0.3, s * 0.83], [-0.85, 0.12, s * 0.72], [-1.35, 0.24, s * 0.5], [-1.75, 0.6, s * 0.24], add(neck, [-0.02, 0.0, s * 0.065])];
  m.rope([...half(-1), add(neck, [-0.07, 0, 0]), ...half(1).reverse()], 0.024, { plain: !fine });
  // Side tackles: two blocks and four parts of rope each.
  for (const s of [-1, 1]) {
    const from = [-0.2, 0.5, s * 1.02], to = [tx - 0.86, 0.33, s * 0.36], way = unit(sub(to, from)), one = add(from, way, 0.17), two = add(to, way, -0.17);
    m.ring(add(from, [0.05, 0, 0]), Z, 0.034, 0.008); m.bolt([-0.105, 0.53, s * 1.02], [-1, 0, 0], 0.02);
    for (const [at, d] of [[one, way], [two, way.map((c) => -c)]]) {
      const flat = unit(cross(d, Y));
      m.slab('surface:spar', at, d, unit(cross(flat, d)), Array.from({ length: 14 }, (_, i) => [Math.cos((TAU * i) / 14) * 0.085, Math.sin((TAU * i) / 14) * 0.058]), 0.062, { round: 0.02 });
      m.rope([add(at, d, -0.13), add(at, unit(cross(flat, d)), 0.062), add(at, d, 0.09), add(at, unit(cross(flat, d)), -0.062), add(at, d, -0.128)], 0.0075, { plain: !fine });
      m.lathe(iron, add(at, flat, -0.036), flat, [[0, 0.0001], [0, 0.012], [0.072, 0.012], [0.072, 0.0001]], { sides: 10 });
    }
    const lift = unit(cross(way, unit(cross(way, Y))));
    for (const k of [-0.035, -0.012, 0.012, 0.035]) m.rope([add(one, lift, k), add(add(one, sub(two, one), 0.5), Y, -0.012), add(two, lift, k)], 0.0085, { plain: !fine });
    m.rope([add(two, lift, 0.04), [two[0] - 0.1, 0.12, s * 0.62], [two[0] + 0.1, 0.014, s * 0.86], [two[0] + 0.35, 0.012, s * 0.98]], 0.0085, { plain: !fine });
    if (fine) coil(m, [two[0] + 0.52, 0, s * 1.2], 0.15, 6, 0.0085, 2);
  }
}

/** Rope laid down in a flat coil. */
export function coil(m, at, r, turns, rope, layers = 1) {
  const points = [];
  for (let l = 0; l < layers; l++) for (let i = 0; i <= turns * 14; i++) {
    const k = i / (turns * 14), t = i * (TAU / 14), size = r * (l % 2 ? k * 0.85 + 0.15 : 1 - k * 0.85) + between(-0.0025, 0.0025);
    points.push([at[0] + Math.cos(t) * size, at[1] + rope * (1.05 + l * 1.8) + between(0, 0.001), at[2] + Math.sin(t) * size]);
  }
  m.rope(points, rope);
}

/** `mast`: where the running ropes lead, in the same axes. */
export function buildFittings(m, mast) {
  // A rack of belaying pins with ropes made fast, a garland of shot and a big coil.
  const y = 1.36, x = -0.2;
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
  }
  for (let i = 0; i < 5; i++) if (i !== 3) m.tube('surface:rope', [[x, y + 0.05, 1.25 + i * 0.235], add(mast, [0, i * 0.3, 0])], 0.013, { sides: 5, look: 0.47 });
  for (const s of [-1.75]) {
    m.board('surface:spar', [-0.42, 0.05, s - 0.62], [-0.42, 0.05, s + 0.62], X, Y, 0.15, 0.1, { round: 0.012, wear: 1 });
    for (let i = 0; i < 9; i++) m.lathe('surface:iron', [-0.42, 0.075, s - 0.52 + i * 0.13], Y, Array.from({ length: 9 }, (_, k) => [0.053 - Math.cos((Math.PI * k) / 8) * 0.053, Math.max(0.0001, Math.sin((Math.PI * k) / 8) * 0.053)]), { sides: 14, wear: 0.2, look: 0.52 + 0.1 * random() });
  }
  coil(m, [-0.85, 0, 1.75], 0.33, 7, 0.022);
}

/** Colors of the variants of a surface. */
const TINTS = {
  'deck/below': [0.8, 0.74, 0.66], 'painted/below': [0.62, 0.52, 0.4], 'spar/below': [0.6, 0.55, 0.48],
  'stone/grey': [1.0, 0.98, 0.97], 'stone/tan': [1.0, 0.86, 0.7], 'stone/dark': [0.5, 0.48, 0.5], 'stone/wall': [0.43, 0.41, 0.36], 'stone/mortar': [0.3, 0.27, 0.22], spar: [0.6, 0.61, 0.6], 'spar/side': [0.98, 0.84, 0.56], 'spar/mast': [0.68, 0.61, 0.53], 'turf/gorse': [0.62, 0.7, 0.42], 'turf/heather': [0.8, 0.6, 0.55], 'turf/blade': [0.95, 0.9, 0.5], 'turf/dry': [1.0, 0.78, 0.42], 'turf/weed': [0.16, 0.12, 0.05], 'rope/net': [0.32, 0.24, 0.16], 'painted/blue': [0.13, 0.24, 0.32], 'painted/door': [0.17, 0.26, 0.22],
  'iron/glass': [0.25, 0.32, 0.36], 'canvas/red': [0.55, 0.06, 0.05], 'painted/ochre': [0.6, 0.39, 0.15], 'painted/lime': [0.8, 0.76, 0.66], 'painted/red': [0.4, 0.085, 0.06], 'rope/tarred': [0.085, 0.077, 0.07] };

/** Turns every triangle to face the way its normals point, whichever way round a board was given. */
function faceOutward({ p, n, index }) {
  const at = (list, i) => [list[i * 3], list[i * 3 + 1], list[i * 3 + 2]];
  for (let i = 0; i < index.length; i += 3) {
    const [a, b, c] = index.slice(i, i + 3), face = cross(sub(at(p, b), at(p, a)), sub(at(p, c), at(p, a)));
    if (dot(face, at(n, a)) + dot(face, at(n, b)) + dot(face, at(n, c)) < 0) [index[i + 1], index[i + 2]] = [c, b];
  }
}

/** Sorts the triangles of a part into pieces by `region(x, y, z)` of their middle. */
function pieces({ p, n, uv, look, index }, region) {
  const found = new Map();
  for (let i = 0; i < index.length; i += 3) {
    const three = index.slice(i, i + 3), name = region(...[0, 1, 2].map((k) => three.reduce((sum, c) => sum + p[c * 3 + k], 0) / 3));
    if (!found.has(name)) found.set(name, { p: [], n: [], uv: [], look: [], index: [], moved: new Map() });
    const to = found.get(name);
    for (const c of three) {
      if (!to.moved.has(c)) { to.moved.set(c, to.p.length / 3); for (const [list, from, size] of [[to.p, p, 3], [to.n, n, 3], [to.uv, uv, 2], [to.look, look, 2]]) for (let k = 0; k < size; k++) list.push(from[c * size + k]); }
      to.index.push(to.moved.get(c));
    }
  }
  return [...found].sort(([a], [b]) => (a < b ? -1 : 1));
}

/** The material called `name`, tinted if its surface has a tint. */
export const materialOf = (document, name) => document.getRoot().listMaterials().find((x) => x.getName() === name) ?? document.createMaterial(name).setBaseColorFactor([...(TINTS[name.replace('surface:', '').replace(/\+.*/, '')] ?? [1, 1, 1]), 1]);

/** Adds everything built to `document`, one node for each material and level. With `region`, one for each region too, so that those out of sight aren't drawn. */
export function addParts(document, m, suffix = '', region = null) {
  const buffer = document.getRoot().listBuffers()[0] ?? document.createBuffer(), scene = document.getRoot().listScenes()[0] ?? document.createScene('ship');
  const store = (type, array) => document.createAccessor().setType(type).setArray(array).setBuffer(buffer);
  for (const [name, whole] of [...m.parts].sort(([a], [b]) => (a < b ? -1 : 1))) {
    if (!whole.index.length) continue;
    faceOutward(whole);
    const material = materialOf(document, name);
    for (const [where, part] of region ? pieces(whole, region) : [['', whole]]) {
      const primitive = document.createPrimitive().setMaterial(material).setIndices(store('SCALAR', new Uint32Array(part.index)))
        .setAttribute('POSITION', store('VEC3', new Float32Array(part.p))).setAttribute('NORMAL', store('VEC3', new Float32Array(part.n)))
        .setAttribute('TEXCOORD_0', store('VEC2', new Float32Array(part.uv))).setAttribute('TEXCOORD_1', store('VEC2', new Float32Array(part.look)));
      const node = `${name.replace('surface:', '').replace('/', '_')}${where && `_${where}`}${suffix}`;
      scene.addChild(document.createNode(node).setMesh(document.createMesh(node).addPrimitive(primitive)));
    }
  }
  return document;
}
