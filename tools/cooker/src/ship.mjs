// Works out what a ship needs besides her looks: hollow collision shapes, float columns, balance and
// the volume that has to stay dry. Everything here is in engine axes: bow -Z, starboard +X, up +Y.
//
import { CookError } from './read.mjs';

const DENSITY = 1025;
const STATION = 0.25, ROW = 0.1;          // how finely the side view of the hull is read, metres
const DEFAULTS = {
  wall: 0.3, wallTolerance: 0.1, deck: 0.12, deckCell: 0.25, deckTolerance: 0.02,
  waterline: 0, metacentricHeight: 1.5, columns: [6, 24], slices: true, dragVertical: 0, dragHorizontal: 0, maskMargin: 0.1,
};
const LISTS = ['hull', 'decks', 'hatches', 'ladders', 'posts', 'blocks', 'sockets'];
const KEYS = [...LISTS, ...Object.keys(DEFAULTS), 'floatTop', 'mass', 'centerOfMass', 'solids', 'smoothDecks'];

const lerp = (a, b, t) => a + (b - a) * t;
const mix = (a, b, t) => a.map((v, i) => lerp(v, b[i], t));
const minus = (a, b) => a.map((v, i) => v - b[i]);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (v) => { const l = Math.hypot(...v) || 1; return v.map((c) => c / l); };

/** A picture of triangles along one axis that keeps the largest `depth` at each sample. */
export class Raster {
  constructor([u0, u1, du], [v0, v1, dv]) {
    Object.assign(this, { u0, v0, du, dv, nu: Math.floor((u1 - u0) / du + 1e-9) + 1, nv: Math.floor((v1 - v0) / dv + 1e-9) + 1 });
    this.data = new Float64Array(this.nu * this.nv).fill(-Infinity);
  }
  /** Each corner is [u, v, depth]. */
  triangle(a, b, c) { this.cover(a, b, c, (at, depth) => { if (depth > this.data[at]) this.data[at] = depth; }); }
  /** Calls `each(sample, depth)` for every sample that the triangle covers. */
  cover(a, b, c, each) {
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (Math.abs(area) < 1e-12) return;
    const range = (k, from, step, count) => [
      Math.max(0, Math.ceil((Math.min(a[k], b[k], c[k]) - from) / step - 1e-6)),
      Math.min(count - 1, Math.floor((Math.max(a[k], b[k], c[k]) - from) / step + 1e-6)),
    ];
    const [i0, i1] = range(0, this.u0, this.du, this.nu), [j0, j1] = range(1, this.v0, this.dv, this.nv);
    for (let i = i0; i <= i1; i++) for (let j = j0; j <= j1; j++) {
      const u = this.u0 + i * this.du, v = this.v0 + j * this.dv;
      const wb = ((u - a[0]) * (c[1] - a[1]) - (v - a[1]) * (c[0] - a[0])) / area;
      const wc = ((b[0] - a[0]) * (v - a[1]) - (b[1] - a[1]) * (u - a[0])) / area;
      if (wb < -1e-6 || wc < -1e-6 || wb + wc > 1 + 1e-6) continue;
      each(i * this.nv + j, a[2] + wb * (b[2] - a[2]) + wc * (c[2] - a[2]));
    }
  }
}

/** Fills dents narrower than `size` samples and leaves everything else as it was, also at both ends. */
function fillDents(values, size) {
  const half = Math.ceil(size / 2), pad = new Array(half).fill(-Infinity);
  const slide = (from, best, worst) => from.map((_, i) => {
    let found = worst;
    for (let k = Math.max(0, i - half); k <= Math.min(from.length - 1, i + half); k++) found = best(found, from[k]);
    return found;
  });
  // Without the padding the first and last values would only see their larger neighbours.
  return slide(slide([...pad, ...values, ...pad], Math.max, -Infinity), Math.min, Infinity)
    .slice(half, half + values.length).map((v, i) => Math.max(v, values[i]));
}

/** The outside of the hull: how far it reaches from the middle at any station and height. */
export class HullForm {
  constructor(triangles) {
    const low = [Infinity, Infinity, Infinity], high = low.map(() => -Infinity);
    for (const t of triangles) for (const p of t) p.forEach((v, i) => { low[i] = Math.min(low[i], v); high[i] = Math.max(high[i], v); });
    // Stations end exactly at the bow and stern, or the last wall would stand inside the transom.
    const length = high[2] - low[2] - 2e-3;
    this.step = length / Math.max(1, Math.round(length / STATION));
    const raster = new Raster([low[2] + 1e-3, high[2], this.step], [low[1] + 1e-3, high[1], ROW]);
    for (const t of triangles) raster.triangle(...t.map(([x, y, z]) => [z, y, Math.abs(x)]));
    this.y0 = raster.v0;
    this.stations = [];
    for (let i = 0; i < raster.nu; i++) {
      let widths = Array.from(raster.data.subarray(i * raster.nv, (i + 1) * raster.nv));
      const first = widths.findIndex((w) => w >= 0), last = widths.findLastIndex((w) => w >= 0);
      if (first < 0) continue;
      widths = fillDents(widths.map((w) => Math.max(w, 0)).slice(first, last + 1), 1.4 / ROW);
      // A bowsprit's knee or a rudder isn't a place to stand or float on.
      if (Math.max(...widths) > 0.3) this.stations.push({ z: raster.u0 + i * this.step, first, widths });
    }
    if (this.stations.length < 8) throw new CookError('ship: the `hull` nodes hold no hull. They should be the outer planking, both sides');
    // Ports, once more along the ship, for those as tall as the dents above.
    const rows = raster.nv, along = this.stations.map(() => new Array(rows).fill(0));
    for (let j = 0; j < rows; j++) {
      const row = fillDents(this.stations.map(({ first, widths }) => widths[j - first] ?? 0), 1.4 / this.step);
      row.forEach((w, i) => { along[i][j] = w; });
    }
    this.stations.forEach((s, i) => { s.widths = s.widths.map((_, k) => along[i][s.first + k]); });
    const tops = fillDents(this.stations.map((s) => s.first + s.widths.length - 1), 1.4 / this.step);
    this.stations.forEach((s, i) => { while (s.first + s.widths.length - 1 < tops[i]) s.widths.push(s.widths.at(-1)); });
  }
  get ends() { return [this.stations[0].z, this.stations.at(-1).z]; }
  bottom(s) { return this.y0 + s.first * ROW; }
  top(s) { return this.y0 + (s.first + s.widths.length - 1) * ROW; }
  /** Half width at height `y` of one station, or -1 above and below her. */
  widthAt(s, y) {
    const row = (y - this.y0) / ROW - s.first;
    if (row < 0 || row > s.widths.length - 1) return -1;
    const k = Math.min(s.widths.length - 2, Math.floor(row));
    return lerp(s.widths[k], s.widths[k + 1], row - k);
  }
  /** Half width anywhere along her, or -1 outside. */
  width(z, y) {
    const at = (z - this.stations[0].z) / this.step, i = Math.floor(at);
    if (at < 0 || at > this.stations.length - 1) return -1;
    const a = this.widthAt(this.stations[i], y), b = i + 1 < this.stations.length ? this.widthAt(this.stations[i + 1], y) : a;
    return a < 0 || b < 0 ? (at - i < 0.5 ? a : b) : lerp(a, b, at - i);
  }
  /** Points [x, y] from the keel up the starboard side to the rail, evenly spaced along the planking. */
  section(s, count) {
    const line = [[0, this.bottom(s)], ...s.widths.map((w, k) => [w, this.y0 + (s.first + k) * ROW])];
    const far = [0];
    for (let i = 1; i < line.length; i++) far.push(far[i - 1] + Math.hypot(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]));
    let k = 0;
    return Array.from({ length: count + 1 }, (_, i) => {
      const goal = (far.at(-1) * i) / count;
      while (k < far.length - 2 && far[k + 1] < goal) k++;
      return mix(line[k], line[k + 1], Math.min(1, (goal - far[k]) / (far[k + 1] - far[k] || 1)));
    });
  }
  /** The same hull shrunk to what its neighbouring stations share, and cut off flat below `floor`. */
  inside(floor) {
    const form = Object.create(HullForm.prototype), all = this.stations;
    form.y0 = this.y0;
    form.step = this.step;
    form.stations = all.flatMap((s, i) => {
      const near = all.slice(Math.max(0, i - 1), i + 2), end = (t) => t.first + t.widths.length;
      const first = Math.max(...near.map((t) => t.first), Math.ceil((floor - this.y0) / ROW)), last = Math.min(...near.map(end));
      if (last - first < 3) return [];
      return [{ z: s.z, first, widths: Array.from({ length: last - first }, (_, k) => Math.min(...near.map((t) => t.widths[first + k - t.first]))) }];
    });
    return form;
  }
}

/**
 * Covers a grid of points with as few four-cornered patches as the tolerance allows.
 * `points[i][j]` may be null, which leaves a hole. `fits(gap, normal)` judges how far a point is from the patch.
 */
function patches(points, fits) {
  const rows = points.length - 1, columns = points[0].length - 1, done = Array.from({ length: rows }, () => new Array(columns).fill(false));
  const solid = (i, j) => i < rows && j < columns && !done[i][j] && points[i][j] && points[i + 1][j] && points[i][j + 1] && points[i + 1][j + 1];
  const good = (i0, i1, j0, j1) => {
    for (let i = i0; i < i1; i++) for (let j = j0; j < j1; j++) if (!solid(i, j)) return false;
    const [a, b, c, d] = [points[i0][j0], points[i0][j1], points[i1][j0], points[i1][j1]];
    const normal = unit(cross(minus(d, a), minus(c, b)));
    for (let i = i0; i <= i1; i++) for (let j = j0; j <= j1; j++) {
      const u = (i - i0) / (i1 - i0), v = (j - j0) / (j1 - j0);
      if (!fits(minus(points[i][j], mix(mix(a, b, v), mix(c, d, v), u)), normal)) return false;
    }
    return true;
  };
  const found = [];
  for (let i = 0; i < rows; i++) for (let j = 0; j < columns; j++) {
    if (!solid(i, j)) continue;
    // Grow as far as possible one way and then the other, both ways round, and keep the larger patch.
    const grow = (first) => {
      let [i1, j1] = [i + 1, j + 1];
      for (const way of [first, 1 - first, first]) while (good(i, i1 + 1 - way, j, j1 + way)) way ? j1++ : i1++;
      return [i1, j1, (i1 - i) * (j1 - j)];
    };
    const [one, two] = [grow(0), grow(1)], [i1, j1] = one[2] >= two[2] ? one : two;
    for (let a = i; a < i1; a++) for (let b = j; b < j1; b++) done[a][b] = true;
    found.push([points[i][j], points[i][j1], points[i1][j1], points[i1][j]]);
  }
  return found;
}

function walls(form, { wall, wallTolerance }) {
  const chosen = form.stations.filter((_, i, all) => i % 2 === 0 || i === all.length - 1), parts = [];
  // Points may slide along the planking, because every slab reaches a little over its neighbours.
  const slide = 0.08, near = (gap, normal) => {
    const out = Math.abs(gap[0] * normal[0] + gap[1] * normal[1] + gap[2] * normal[2]);
    return out <= wallTolerance && Math.hypot(...gap) <= slide + out;
  };
  const wider = (corners) => corners.map((p, i) => {
    // Along both edges that meet in this corner, so that long narrow panels grow sideways too.
    const [q, r] = [corners[(i + 1) % 4], corners[(i + 3) % 4]].map((other) => unit(minus(p, other)));
    return p.map((v, k) => v + (q[k] + r[k]) * slide);
  });
  const grid = chosen.map((s) => form.section(s, 40).map(([x, y]) => [x, y, s.z]));
  for (const corners of patches(grid, near)) {
    const [a, b, c, d] = corners, normal = unit(cross(minus(c, a), minus(d, b)));
    const middle = corners.reduce((sum, p) => sum.map((v, i) => v + p[i] / 4), [0, 0, 0]);
    // Inwards is towards the middle line, or up where the planking is nearly flat.
    const inwards = normal[0] * -middle[0] + normal[1] * 0.5 * Math.abs(normal[1]) > 0 ? 1 : -1;
    const face = wider(corners), slab = [...face, ...face.map((p) => p.map((v, i) => v + normal[i] * wall * inwards))];
    for (const side of [1, -1]) parts.push({ kind: 'wall', points: slab.map(([x, y, z]) => [x * side, y, z]) });
  }
  // Bow and stern: the first and last section, filled in rows.
  for (const [end, inwards] of [[grid[0], 1], [grid.at(-1), -1]]) {
    const rows = end.map(([x, y, z]) => [[x, y, z], [-x, y, z]]);
    for (const corners of patches(rows, near)) {
      parts.push({ kind: 'wall', points: [...corners, ...corners.map(([x, y, z]) => [x, y, z + wall * inwards])] });
    }
  }
  return parts;
}

/**
 * Which grid lines to keep so that straight lines between them stay within `tolerance` of the values.
 * `lines` must have a number everywhere. Only those marked in `matters`, if given, are compared.
 */
function straightCuts(lines, tolerance, matters) {
  const found = [0], last = lines.length - 1;
  const fits = (from, to) => {
    for (let i = from + 1; i < to; i++) for (let k = 0; k < lines[i].length; k++) {
      if (matters && !matters[i][k]) continue;
      if (!(Math.abs(lines[i][k] - lerp(lines[from][k], lines[to][k], (i - from) / (to - from))) <= tolerance)) return false;
    }
    return true;
  };
  while (found.at(-1) < last) {
    let to = found.at(-1) + 1;
    while (to < last && fits(found.at(-1), to + 1)) to++;
    found.push(to);
  }
  return found;
}

/** The part of a flat, convex polygon where `side(point)` isn't negative. `side` must be linear. */
function clip(polygon, side) {
  const out = [];
  polygon.forEach((p, i) => {
    const q = polygon[(i + 1) % polygon.length], [a, b] = [side(p), side(q)];
    if (a >= 0) out.push(p);
    if ((a > 0 && b < 0) || (a < 0 && b > 0)) out.push(mix(p, q, a / (a - b)));
  });
  return out;
}

/** What is left of a flat polygon outside a rectangle in x and z, as convex pieces. */
function cutOut(polygon, { x, z }) {
  const pieces = [];
  let rest = polygon;
  for (const outside of [(p) => x[0] - p[0], (p) => p[0] - x[1], (p) => z[0] - p[2], (p) => p[2] - z[1]]) {
    pieces.push(clip(rest, outside));
    rest = clip(rest, (p) => -outside(p));
  }
  return pieces;
}

/** Covers all marked cells with rectangles. */
function rectangles(marked) {
  const found = [];
  for (let i = 0; i < marked.length; i++) for (let j = 0; j < marked[i].length; j++) {
    if (!marked[i][j]) continue;
    let [i1, j1] = [i, j];
    while (marked[i][j1 + 1]) j1++;
    while (marked[i1 + 1]?.slice(j, j1 + 1).every(Boolean)) i1++;
    for (let a = i; a <= i1; a++) marked[a].fill(false, j, j1 + 1);
    found.push([i, i1, j, j1]);
  }
  return found;
}

/**
 * Slabs that follow a deck's rounding. First one surface of flat tiles that share whole edges, so there
 * are no steps for a crate to rock on. Then that surface is trimmed at the planking and the hatches.
 */
function deckSlabs(name, triangles, form, hatches, { deck, deckCell, deckTolerance, wall }) {
  const flat = triangles.flat(), reach = (k) => [Math.min(...flat.map((p) => p[k])), Math.max(...flat.map((p) => p[k]))];
  const [z0, z1] = reach(2), half = Math.ceil((Math.max(...reach(0).map(Math.abs)) + 1) / deckCell);
  const rows = Math.max(1, Math.round((z1 - z0) / deckCell)), dz = (z1 - z0 - 2e-3) / rows;
  const raster = new Raster([z0 + 1e-3, z1, dz], [-half * deckCell, half * deckCell, deckCell]);
  for (const t of triangles) raster.triangle(...t.map(([x, y, z]) => [z, x, y]));
  const xAt = (j) => raster.v0 + j * deckCell, zAt = (i) => raster.u0 + i * dz;

  const known = [], filled = [], edges = [[], []], open = [];
  for (let i = 0; i <= rows; i++) {
    const row = Array.from(raster.data.subarray(i * raster.nv, (i + 1) * raster.nv), (y) => (Number.isFinite(y) ? y : NaN));
    const has = row.flatMap((y, j) => (Number.isNaN(y) ? [] : [j])), [first, last] = [has[0], has.at(-1)];
    if (first === undefined) throw new CookError(`ship: deck "${name}" has a gap from side to side; split it into two nodes`);
    known.push(row);
    open.push(row.map((y, j) => j > first && j < last && Number.isNaN(y)));
    // The tiles need a height everywhere. In holes and beyond the edges it only has to carry on smoothly.
    filled.push(row.map((y, j) => {
      if (!Number.isNaN(y)) return y;
      let after = has.findIndex((k) => k > j);
      after = Math.max(1, after < 0 ? has.length - 1 : after);
      const [a, b] = [has[after - 1] ?? first, has[after] ?? last];
      return a === b ? row[a] : lerp(row[a], row[b], (j - a) / (b - a));
    }));
    [first, last].forEach((k, side) => {
      // Carry on from the drawn edge into the planking, but never through it.
      const drawn = Math.abs(xAt(k)), edge = form.width(zAt(i), row[k]) - 0.4 * wall;
      edges[side].push((side ? 1 : -1) * (edge < 0 ? drawn : Math.min(edge, drawn + 1)));
    });
  }
  const turned = (grid) => grid[0].map((_, j) => grid.map((row) => row[j]));
  const drawn = known.map((row) => row.map((y) => !Number.isNaN(y)));
  // Half the tolerance each way, because the errors of both directions add up.
  const zs = straightCuts(filled, deckTolerance / 2, drawn), xs = straightCuts(turned(filled), deckTolerance / 2, turned(drawn));
  const bends = straightCuts(edges[0].map((x, i) => [x, edges[1][i]]), 0.1 * wall);
  const holes = [
    ...hatches.filter((h) => h.deck === name),
    ...rectangles(open).map(([i0, i1, j0, j1]) => ({ x: [xAt(j0 - 0.5), xAt(j1 + 0.5)], z: [zAt(i0 - 0.5), zAt(i1 + 0.5)] })),
  ];

  const tops = [];
  for (let i = 0; i + 1 < zs.length; i++) for (let j = 0; j + 1 < xs.length; j++) {
    const [a, b, c, d] = [[i, j], [i, j + 1], [i + 1, j + 1], [i + 1, j]].map(([p, q]) => [xAt(xs[q]), filled[zs[p]][xs[q]], zAt(zs[p])]);
    // Jolt rests a body on one face of a hull at a time. A twisted tile has two faces on top, and a crate
    // over the fold between them rocks for ever. So every tile is flat: twisted ones become two triangles.
    const twisted = Math.abs(a[1] + c[1] - b[1] - d[1]) > 1e-6;
    let pieces = twisted ? [[a, b, c], [a, c, d]] : [[a, b, c, d]];
    const inside = (p) => edges.every((edge, side) => (side ? edge[p] >= Math.max(b[0], c[0]) : edge[p] <= a[0]));
    let whole = true;
    for (let k = zs[i]; k <= zs[i + 1]; k++) whole &&= inside(k);
    if (!whole) {
      pieces = pieces.flatMap((piece) => bends.slice(1).map((to, k) => {
        const [from, z2, z3] = [bends[k], zAt(bends[k]), zAt(to)];
        if (z3 <= a[2] || z2 >= d[2]) return [];
        let part = clip(clip(piece, (p) => p[2] - z2), (p) => z3 - p[2]);
        edges.forEach((edge, side) => { part = clip(part, (p) => (side ? 1 : -1) * (lerp(edge[from], edge[to], (p[2] - z2) / (z3 - z2)) - p[0])); });
        return part;
      }));
    }
    for (const hole of holes) pieces = pieces.flatMap((piece) => cutOut(piece, hole));
    tops.push(...pieces);
  }
  // Slivers hold nobody up.
  const area = (p) => Math.abs(p.reduce((sum, [x, , z], i) => { const q = p[(i + 1) % p.length]; return sum + x * q[2] - q[0] * z; }, 0)) / 2;
  return tops.filter((p) => p.length > 2 && area(p) > 1e-3).map((p) => ({ kind: 'deck', points: [...p, ...p.map(([x, y, z]) => [x, y - deck, z])] }));
}

const boxAt = (center, half) => [-1, 1].flatMap((i) => [-1, 1].flatMap((j) => [-1, 1].map((k) => [center[0] + i * half[0], center[1] + j * half[1], center[2] + k * half[2]])));

/** A ladder as steps, because its slope is too steep to walk up. */
function ladderSteps({ foot, head, width }) {
  const rise = head[1] - foot[1], run = [head[0] - foot[0], 0, head[2] - foot[2]], length = Math.hypot(...run);
  if (!(rise > 0) || length < 0.1) throw new CookError('ship: a ladder needs its head above and beside its foot');
  const steps = Math.ceil(rise / 0.22), forward = unit(run), side = cross([0, 1, 0], forward), depth = length / steps;
  return Array.from({ length: steps }, (_, i) => {
    const middle = foot.map((v, k) => v + run[k] * ((i + 0.5) / steps)), top = foot[1] + (rise * (i + 1)) / steps;
    return { kind: 'ladder', points: [-1, 1].flatMap((a) => [-1, 1].flatMap((b) => [0, 0.06].map((down) => [
      middle[0] + side[0] * a * width / 2 + forward[0] * b * depth * 0.6, top - down, middle[2] + side[2] * a * width / 2 + forward[2] * b * depth * 0.6,
    ]))) };
  });
}

function post({ foot, head, radius }) {
  return { kind: 'post', points: [foot, head].flatMap((p) => Array.from({ length: 8 }, (_, i) => {
    const a = ((i + 0.5) * Math.PI) / 4, r = radius / Math.cos(Math.PI / 8);
    return [p[0] + Math.cos(a) * r, p[1], p[2] + Math.sin(a) * r];
  })) };
}

/** How high the deck lies at any (x, z). Hatches count as shut, and beyond its edges it goes on as at the nearest one. */
function deckOver(triangles, half, [z0, z1]) {
  const cell = 0.125, over = new Raster([z0, z1, cell], [-half, half, cell]);
  for (const t of triangles) over.triangle(...t.map(([x, y, z]) => [z, x, y]));
  const nearest = (values, at, known) => values.reduce((best, v, k) => (known(v) && !(Math.abs(k - at) >= Math.abs(best - at)) ? k : best), NaN);
  const rows = Array.from({ length: over.nu }, (_, i) => Array.from(over.data.subarray(i * over.nv, (i + 1) * over.nv)));
  const full = rows.map((row) => row.map((_, j) => row[nearest(row, j, Number.isFinite)]));
  const lines = full.map((_, i) => full[nearest(full, i, (row) => row[0] !== undefined)]);
  const index = (v, from, count) => Math.max(0, Math.min(count - 1, Math.round((v - from) / cell)));
  return (x, z) => lines[index(z, z0, over.nu)][index(x, -half, over.nv)];
}

/** Vertical columns that together push like the hull, and the fine ones they are made from. `topAt` is where they end. */
function columns(triangles, form, topAt, waterline, [across, along]) {
  const fine = 0.125, [z0, z1] = form.ends, half = Math.max(...form.stations.map((s) => Math.max(...s.widths)));
  const cells = new Map(), all = [], nx = Math.ceil((2 * half) / fine), nz = Math.ceil((z1 - z0) / fine), dx = (2 * half) / nx, dz = (z1 - z0) / nz;
  // The planking seen from below: its lowest point over every (x, z), in the middle of each cell.
  const below = new Raster([-half + dx / 2, half, dx], [z0 + dz / 2, z1, dz]);
  for (const t of triangles) below.triangle(...t.map(([x, y, z]) => [x, z, -y]));
  for (let i = 0; i < nx; i++) for (let j = 0; j < nz; j++) {
    const bottom = -below.data[i * below.nv + j];
    const x = -half + (i + 0.5) * dx, z = z0 + (j + 0.5) * dz, top = topAt(x, z);
    if (!(bottom < top)) continue;
    const column = { x, z, bottom, top, area: dx * dz }, key = `${Math.floor((i * across) / nx)} ${Math.floor((j * along) / nz)}`;
    all.push(column);
    cells.set(key, [...(cells.get(key) ?? []), column]);
  }
  const coarse = [...cells.values()].map((group) => {
    const area = group.reduce((s, c) => s + c.area, 0), mean = (k) => group.reduce((s, c) => s + c[k] * c.area, 0) / area;
    return { x: mean('x'), z: mean('z'), bottom: mean('bottom'), top: mean('top'), area };
  // A sliver at the edge would count as much as the others in the drag.
  }).filter((c) => c.area > 0.02 * ((2 * half) / across) * ((z1 - z0) / along));
  // Averages lose a little of the rounding. Make up for it, so she floats where she is drawn.
  const loss = displaced(all, waterline).volume / displaced(coarse, waterline).volume;
  for (const c of coarse) c.area *= loss || 1;
  return { fine: all, coarse };
}

/** Volume under water and where it is, for a flat sea at `level`. */
function displaced(list, level) {
  let volume = 0, x2 = 0, y = 0, z = 0;
  for (const c of list) {
    const deep = Math.min(level, c.top) - c.bottom;
    if (deep <= 0) continue;
    const v = deep * c.area;
    volume += v; y += v * (c.bottom + deep / 2); z += v * c.z; x2 += c.x * c.x * c.area;
  }
  return { volume, center: [0, y / volume, z / volume], metacentricRadius: x2 / volume };
}

function levelFor(list, volume) {
  let [low, high] = [Math.min(...list.map((c) => c.bottom)), Math.max(...list.map((c) => c.top))];
  if (displaced(list, high).volume < volume) return null;
  for (let i = 0; i < 60; i++) { const mid = (low + high) / 2; if (displaced(list, mid).volume < volume) low = mid; else high = mid; }
  return (low + high) / 2;
}

/** Sideways distance between weight and lift when she heels: positive brings her back up. */
export function rightingArm(list, volume, center, degrees) {
  const a = (degrees * Math.PI) / 180, [sin, cos] = [Math.sin(a), Math.cos(a)];
  // In world space the point (x, y) of the hull is at (x cos + y sin, y cos - x sin): starboard goes down.
  const up = (c, y) => y * cos - c.x * sin;
  /** From where to where a column is wet. Past 90 degrees its bottom is the drier end. */
  const wet = (c, level) => {
    const [a, b] = [up(c, c.bottom), up(c, c.top)], cut = c.bottom + ((c.top - c.bottom) * (level - a)) / (b - a);
    return a < level ? [c.bottom, b < level ? c.top : cut] : [b < level ? cut : c.top, c.top];
  };
  let [low, high] = [-50, 50];
  for (let i = 0; i < 60; i++) {
    const level = (low + high) / 2;
    if (list.reduce((s, c) => { const [from, to] = wet(c, level); return s + (to - from) * c.area; }, 0) < volume) low = level; else high = level;
  }
  let push = 0, total = 0;
  for (const c of list) {
    const [from, to] = wet(c, high), v = (to - from) * c.area;
    total += v; push += v * (c.x * cos + ((from + to) / 2) * sin);
  }
  return push / total - center[1] * sin;
}

/** The hull again, a little smaller and closed at the top: no water is drawn inside. */
function mask(outer, floor, { maskMargin: margin }) {
  const form = outer.inside(floor), count = 16, vertices = [], triangles = [];
  const chosen = form.stations.filter((_, i) => i % 2 === 1);
  for (const s of chosen) {
    const line = form.section(s, count), inside = line.map(([x, y], i) => {
      const [a, b] = [line[Math.max(0, i - 1)], line[Math.min(count, i + 1)]], [nx, ny] = unit([b[1] - a[1], -(b[0] - a[0])]);
      const at = i === 0 ? [0, y + margin] : [x - nx * margin, i === count ? y - margin : y - ny * margin];
      // Where she is very thin or hollow, just stay inside.
      at[0] = Math.max(0.01, Math.min(at[0], form.widthAt(s, Math.min(at[1], form.top(s))) - margin / 2));
      return at;
    });
    // A straight edge would cut the corner of a hollow curve, so pull such edges in.
    for (let pass = 0; pass < 6; pass++) for (let i = 1; i < count; i++) for (let t = 0; t <= 1; t += 0.125) {
      const [x, y] = mix(inside[i], inside[i + 1], t), over = x - Math.max(0.01, form.widthAt(s, y) - margin / 4);
      if (over > 0) for (const p of [inside[i], inside[i + 1]]) p[0] = Math.max(0.01, p[0] - over);
    }
    vertices.push([0, inside[0][1], s.z], ...inside.slice(1).map(([x, y]) => [x, y, s.z]), ...inside.slice(1).reverse().map(([x, y]) => [-x, y, s.z]));
  }
  const ring = 2 * count + 1, at = (i, k) => i * ring + (k % ring);
  for (let i = 0; i + 1 < chosen.length; i++) for (let k = 0; k < ring; k++) {
    triangles.push([at(i, k), at(i, k + 1), at(i + 1, k + 1)], [at(i, k), at(i + 1, k + 1), at(i + 1, k)]);
  }
  const last = chosen.length - 1;
  // Rungs from side to side, so the caps stay inside a hollow section.
  for (const [i, flip] of [[0, false], [last, true]]) for (let k = 0; k < count; k++) {
    const [a, b, c, d] = [at(i, k), at(i, k + 1), at(i, ring - k - 1), k ? at(i, ring - k) : at(i, 0)];
    for (const t of k ? [[a, d, c], [a, c, b]] : [[a, c, b]]) triangles.push(flip ? t.reverse() : t);
  }
  // Where the stern rises quickly, triangles between two sections can still poke out. Pull those in too.
  let outside = Infinity;
  for (let pass = 0; pass < 40 && outside > 0; pass++) {
    outside = 0;
    for (const t of triangles) {
      const corners = t.map((i) => vertices[i]), p = [0, 1, 2].map((k) => (corners[0][k] + corners[1][k] + corners[2][k]) / 3);
      const over = Math.abs(p[0]) - outer.width(p[2], p[1]);
      if (over <= 0) continue;
      outside = Math.max(outside, over);
      for (const v of corners) v[0] = Math.sign(v[0]) * Math.max(Math.min(0.01, Math.abs(v[0])), Math.abs(v[0]) - over - 0.01);
    }
  }
  let volume = 0;
  for (const [a, b, c] of triangles) { const n = cross(vertices[b], vertices[c]); volume += vertices[a].reduce((s, v, i) => s + v * n[i], 0) / 6; }
  if (volume < 0) for (const t of triangles) t.reverse();
  if (outside > 0) throw new CookError(`ship: the dry volume would stick out ${outside.toFixed(2)} m through the planking; raise maskMargin above ${margin}`);
  return { vertices, triangles, volume: Math.abs(volume) };
}

/** How far the points of a shape reach out of its own flattest plane, roughly. Zero encloses no space. */
function thickness(points) {
  const far = (score) => points.reduce((best, p) => (score(p) > score(best) ? p : best));
  const a = points[0], b = far((p) => Math.hypot(...minus(p, a))), u = minus(b, a);
  const c = far((p) => Math.hypot(...cross(u, minus(p, a)))), normal = unit(cross(u, minus(c, a)));
  const reach = points.map((p) => minus(p, a).reduce((sum, v, k) => sum + v * normal[k], 0));
  return Math.max(...reach) - Math.min(...reach);
}

/** Rotation (x, y, z, w) that points -Z along `facing` and keeps up as far up as it can be. */
export function facingRotation(facing) {
  const f = unit(facing), yaw = Math.atan2(-f[0], -f[2]), pitch = Math.asin(Math.max(-1, Math.min(1, f[1])));
  const [sy, cy, sp, cp] = [Math.sin(yaw / 2), Math.cos(yaw / 2), Math.sin(pitch / 2), Math.cos(pitch / 2)];
  return [cy * sp, sy * cp, -sy * sp, cy * cp];
}

/** A shape made elsewhere: `{ box: { at, half, turn } }` or `{ hull: [corners] }`, in the recipe's axes. */
export function readySolid({ box, hull }, index, turn) {
  if (!box && !(hull?.length >= 4)) throw new CookError(`solid ${index} is neither a box nor a hull of at least 4 corners`);
  if (hull) return { kind: 'ready', points: hull.map(turn) };
  const [x, y, z, w] = box.turn ?? [0, 0, 0, 1];
  const corner = (p) => {
    const t = cross([x, y, z], p).map((v) => 2 * v), u = cross([x, y, z], t);
    return turn(p.map((v, k) => v + w * t[k] + u[k] + box.at[k]));
  };
  return { kind: 'ready', points: boxAt([0, 0, 0], box.half).map(corner) };
}

/** Matches a node name, or `node:material`. `*` stands for anything. */
function matcher(patterns) {
  const tests = patterns.map((p) => new RegExp(`^${p.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*')}$`));
  return ({ name, material }) => tests.some((t) => t.test(name) || t.test(`${name}:${material}`));
}

/**
 * `parts`: drawn nodes as `{ name, material, triangles }` in engine axes. `turn`: takes a point or direction
 * from the recipe's axes, which are the source model's, to the engine's.
 */
export function buildShip(recipe, parts, turn) {
  const unknown = Object.keys(recipe).filter((k) => !KEYS.includes(k));
  if (unknown.length) throw new CookError(`ship: unknown setting ${unknown}. Use ${KEYS.join(', ')}`);
  const s = { ...DEFAULTS, ...recipe };
  for (const key of LISTS) s[key] ??= [];
  const named = (patterns, what) => {
    const found = parts.filter((p) => matcher(patterns)(p));
    if (!found.length) throw new CookError(`ship: no node matches ${what} ${JSON.stringify(patterns)}. The model has: ${parts.map((p) => p.name).join(', ')}`);
    return found;
  };
  const planking = named(s.hull, 'hull').flatMap((p) => p.triangles), form = new HullForm(planking);
  const span = (a, b, k) => [Math.min(a[k], b[k]), Math.max(a[k], b[k])];
  const hatches = s.hatches.map(({ deck, from, to }) => {
    if (!parts.some((p) => p.name === deck)) throw new CookError(`ship: hatch in "${deck}", but there is no such deck`);
    const [a, b] = [turn(from), turn(to)];
    return { deck, x: span(a, b, 0), z: span(a, b, 2) };
  });
  const deckParts = s.decks.length ? named(s.decks, 'decks') : [];
  const slabs = () => deckParts.flatMap((p) => deckSlabs(p.name, p.triangles, form, hatches, s));
  const all = s.solids ? [...s.solids.map((solid, i) => readySolid(solid, i, turn)), ...(s.smoothDecks ? slabs() : [])] : [
    ...walls(form, s),
    ...slabs(),
    ...s.ladders.flatMap((l) => ladderSteps({ width: l.width, foot: turn(l.foot), head: turn(l.head) })),
    ...s.posts.map((p) => post({ radius: p.radius, foot: turn(p.foot), head: turn(p.head) })),
    ...s.blocks.map((b) => ({ kind: 'block', points: boxAt(turn(b.center), turn(b.half).map(Math.abs)) })),
  ];

  const flat = all.findIndex((p) => p.kind === 'ready' && thickness(p.points) < 1e-3);
  if (flat >= 0) throw new CookError(`ship: solid ${flat} is flat and encloses no space`);
  // Where the hull runs to a point, some panels have no width left.
  const shapes = all.filter((p) => thickness(p.points) >= 1e-3);

  // Balance.
  const lowest = Math.min(...form.stations.map((st) => form.top(st))), top = s.floatTop ?? lowest;
  const topAt = typeof top === 'number' ? () => top : deckOver(named([top], 'floatTop').flatMap((p) => p.triangles), Math.max(...form.stations.map((st) => Math.max(...st.widths))), form.ends);
  const { fine, coarse } = columns(planking, form, topAt, s.waterline, s.columns);
  const drawn = displaced(fine, s.waterline), mass = s.mass ?? drawn.volume * DENSITY, volume = mass / DENSITY;
  const level = levelFor(coarse, volume);
  if (level === null) throw new CookError(`ship: ${Math.round(mass / 1000)} t would sink her; the hull up to ${typeof top === 'number' ? `${top} m` : top} carries less`);
  const wet = displaced(coarse, level);
  const metacentre = wet.center[1] + wet.metacentricRadius;
  const center = s.centerOfMass ? turn(s.centerOfMass) : [0, metacentre - s.metacentricHeight, wet.center[2]];
  const arms = Object.fromEntries([10, 20, 30, 40].map((d) => [d, rightingArm(coarse, volume, center, d)]));
  if (!(drawn.volume > 0)) throw new CookError('ship: nothing of the hull is under the waterline; list the nodes of her bottom under `hull` too');
  if (!(arms[20] > 0)) throw new CookError('ship: she would not come back from a 20 degree heel; raise metacentricHeight or floatTop');

  // Nobody sees below the lowest deck, and a flat bottom there keeps the volume simple.
  const floor = Math.min(...deckParts.flatMap((p) => p.triangles.flatMap((t) => t.map(([, y]) => y)))) - s.deck;
  const dry = mask(form, Number.isFinite(floor) ? floor : -Infinity, s), count = (kind) => shapes.filter((p) => p.kind === kind).length;
  return {
    shapes, center,
    float: { drag_vertical: s.dragVertical, drag_horizontal: s.dragHorizontal, slices: s.slices ? { bow: form.ends[0], stern: form.ends[1], count: s.columns[1] } : null, columns: coarse.map((c) => ({ bottom: [c.x, c.bottom, c.z], height: c.top - c.bottom, area: c.area })) },
    mask: dry,
    sockets: s.sockets.map(({ name, at, facing }) => ({ name, at: turn(at), rotation: facingRotation(facing ? turn(facing) : [0, 0, -1]) })),
    form,
    report: {
      shapes: { total: shapes.length, walls: count('wall'), decks: count('deck'), ladders: count('ladder'), posts: count('post'), blocks: count('block'), ready: count('ready') },
      massTonnes: mass / 1000, tonnesAtDrawnWaterline: (drawn.volume * DENSITY) / 1000, waterline: level, drawnWaterline: s.waterline,
      centerOfMass: center, metacentricHeight: metacentre - center[1], rightingArmMetres: arms, floatColumns: coarse.length,
      dryVolumeCubicMetres: dry.volume, maskTriangles: dry.triangles.length,
    },
  };
}
