// The sections of a skin, read from a finished model: README.md, "Read from a finished model".
import { add, cross, dot, sub, unit } from './detail.mjs';
import { marksOf, outwards, skinOf, spot } from './skin.mjs';
import { isObject } from './reader.mjs';

/** Metres between two sections at most, unless told, and how far inside both ends the model is read. */
const EVERY = 0.3, INSIDE = 0.01;
/** Metres between two rays, and between two points of a section that is read. */
const RAY = 0.01, POINT = 0.05;
/** Metres. A section that begins further out than this has a hole there, and so has one whose rail lies this much lower than on both sides within `NEAR`. */
const LATE = 0.03, LOW = 0.05, NEAR = 0.7;
/** Within so many metres of its edge a skin may end in a rail or its own thickness. */
const RAIL = 0.06;
/** Metres that a place may be moved to make the lines along the skin even. */
const FAIR = 0.005;
/** How much may be missing, how far the planks may lie beside the model, for what share of the places, and how far those are apart. */
const MISSING = 0.05, OFF = 0.02, WITHIN = 0.99, PLACE = 0.03;
/** In so many metres an edge may bend so much more or less than beside them: the length of the difference of two ways, 5 degrees. */
const WINDOW = 0.3, KINK = 2 * Math.sin((2.5 * Math.PI) / 180), FINE = 0.025;
const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k), mix = (a, b, t) => add(scale(a, 1 - t), b, t);
const place = (p) => `(${p.map((c) => c.toFixed(2)).join(', ')})`;

/** Whether the `sections` of a skin are to be read from a model. */
export const isMoulded = (piece) => isObject(piece) && isObject(piece.skin) && isObject(piece.skin.sections);

/** Reads them. Gives the piece with its sections as lists, and what there is to say about it. `models`: the triangles of each file, three corners each. */
export function moulded(piece, models, read) {
  const own = read.within('`skin`').within('`sections`'), { sections } = piece.skin, thick = read.above0(piece.thick, 'thick');
  own.keys(sections, ['model', 'first', 'last'], ['every']);
  const name = own.word(sections.model, 'model'), every = Object.hasOwn(sections, 'every') ? own.above0(sections.every, 'every') : EVERY;
  const [first, last] = ['first', 'last'].map((key) => own.points(sections[key], key, 3, 2));
  for (const [key, line] of Object.entries({ first, last })) {
    if (line.length !== 2) own.wrong(`\`${key}\` must be a straight line of two points`);
    if (length(sub(line[1], line[0])) < 1e-3) own.wrong(`\`${key}\` has no length`);
  }
  const ways = [0, 1].map((k) => sub(last[k], first[k])), along = add(...ways), far = Math.max(...ways.map(length));
  if (far < 4 * INSIDE) own.wrong('`first` and `last` lie in one place');
  const ups = [first, last].map(([from, to]) => unit(sub(to, from)));
  if (ways.some((way) => dot(way, along) <= 0) || dot(...ups) <= 0 || ups.some((up) => length(cross(up, along)) < 0.1 * length(along))) own.wrong('`first` and `last` cross, or don\'t stand beside each other');
  if (!Object.hasOwn(models, name)) own.wrong(`there is no model \`${name}\` beside this file`);

  const count = Math.max(1, Math.ceil(far / every - 1e-9)), edge = INSIDE / far, shares = Array.from({ length: count + 1 }, (_, i) => Math.min(1 - edge, Math.max(edge, i / count)));
  const triangles = Float64Array.from(models[name].flat(2)), cut = (share) => cutAt(triangles, mix(first[0], last[0], share), mix(first[1], last[1], share), along);
  const { contours, missing } = readAll(shares.map(cut), shares.map((share) => share * far));
  const percent = (part) => `${(100 * part).toFixed(part && part < 0.1 ? 1 : 0)}%`;
  if (!contours || missing > MISSING) own.wrong(`\`${name}\` can't be read there: ${contours ? percent(missing) : 'all'} of it is missing between \`first\` and \`last\``);
  const points = Math.max(4, Math.ceil(Math.max(...contours.map((each) => marksOf(each).at(-1))) / POINT) + 1), rows = contours.map((each) => evenly(each, points));
  // The ends are read a little inside, and go on to their line as they came.
  const on = (row, next, by) => row.map((p, j) => add(p, sub(p, next[j]), by));
  if (count > 1) { const by = edge / (1 / count - edge); [rows[0], rows[count]] = [on(rows[0], rows[1], by), on(rows[count], rows[count - 1], by)]; }
  const even = faired(rows), out = outwards(even, own), lists = even.map((row, i) => row.map((p, j) => add(p, out[i][j], -thick)));
  // Further in, a slanting end lies short of its line's cut, or past it.
  for (const [end, next, line] of [[0, 1, first], [count, count - 1, last]]) {
    const { normal } = frameOf(...line, along);
    lists[end] = lists[end].map((p, j) => { const way = sub(p, lists[next][j]), by = dot(sub(line[0], p), normal) / dot(way, normal); return add(p, way, by); });
  }
  const made = { ...piece, skin: { ...piece.skin, sections: lists } };
  // Checked where nothing was read: half-way between, against the outside of the planks as they come out.
  const skin = skinOf(made, read), outer = skin.inner.map((row, i) => row.map((p, j) => add(p, skin.outward[i][j], thick)));
  const places = Array.from({ length: count }, (_, i) => cut((i + 0.5) / count)).flatMap((each) => { const { hits } = range(each); return thinned(hits.map(each.place)); });
  const offs = places.map((at) => ({ at, off: farFrom(outer, at) })).sort((a, b) => b.off - a.off), within = offs.length ? offs.filter(({ off }) => off <= OFF).length / offs.length : 0;
  const worst = offs.slice(0, 3);
  if (within < WITHIN) own.wrong(`the planks are not where the model is: ${percent(1 - within)} of \`${name}\` lies over ${OFF * 100} cm beside them${worst.length ? `, at worst ${(worst[0].off * 100).toFixed(1)} cm at ${place(worst[0].at)}` : ''}. Cut it at more places, or leave out what isn't skin`);
  for (const curve of skin.curves) { const at = kinkOf(curve, skin.marks); if (at) own.wrong(`an edge of a strip zigzags near ${place(at)}: the model is uneven there, or something on it was read as skin`); }
  return {
    piece: made,
    reading: { sections: lists, missing, far: { within, worst } },
    said: `read from ${name} at ${count + 1} places, ${percent(missing)} missing; ${percent(within)} of it lies within ${OFF * 100} cm of the planks${worst.length ? `, the worst ${worst.map(({ at, off }) => `${(off * 100).toFixed(1)} cm at ${place(at)}`).join(', ')}` : ''}`,
  };
}

/** The ways of a cut: up along its line, straight outwards, and square through it. */
function frameOf(from, to, along) {
  const up = unit(sub(to, from)), out = unit(cross(up, along));
  return { up, out, normal: cross(out, up) };
}

/** A flat cut along a line and straight outwards: its parts as `[u, v]`, outwards from the line's first point and up along it. */
function cutAt(triangles, from, to, along) {
  const { up, out, normal } = frameOf(from, to, along), high = length(sub(to, from)), parts = [];
  for (let t = 0; t < triangles.length; t += 9) {
    const far = [0, 3, 6].map((k) => (triangles[t + k] - from[0]) * normal[0] + (triangles[t + k + 1] - from[1]) * normal[1] + (triangles[t + k + 2] - from[2]) * normal[2]);
    if (far[0] >= 0 === far[1] >= 0 && far[1] >= 0 === far[2] >= 0) continue;
    const ends = [];
    for (let a = 0; a < 3; a++) {
      const b = (a + 1) % 3;
      if (far[a] >= 0 === far[b] >= 0) continue;
      const k = far[a] / (far[a] - far[b]), p = [0, 1, 2].map((axis) => triangles[t + 3 * a + axis] * (1 - k) + triangles[t + 3 * b + axis] * k - from[axis]);
      ends.push([dot(p, out), dot(p, up)]);
    }
    if (Math.max(ends[0][0], ends[1][0]) > -high / 2) parts.push(ends);
  }
  // Looked at from a point further in and as high as the line: what is furthest from it is the outside.
  const eye = [-high / 2, high];
  const hit = (angle) => {
    const way = [Math.cos(angle), -Math.sin(angle)];
    let best = -1;
    for (const [a, b] of parts) {
      const p = [a[0] - eye[0], a[1] - eye[1]], q = [b[0] - eye[0], b[1] - eye[1]], over = p[0] * way[1] - p[1] * way[0], under = q[0] * way[1] - q[1] * way[0];
      if (over >= 0 === under >= 0) continue;
      const k = over / (over - under);
      best = Math.max(best, (p[0] + (q[0] - p[0]) * k) * way[0] + (p[1] + (q[1] - p[1]) * k) * way[1]);
    }
    return best > 0 ? best : null;
  };
  const wide = parts.reduce((most, ends) => ends.reduce((each, [u, v]) => (v > -high / 2 && v <= high ? Math.max(each, u) : each), most), 0);
  const at = (angle, r) => [eye[0] + Math.cos(angle) * r, eye[1] - Math.sin(angle) * r];
  return { hit, high, wide, at, angle: (u, v) => Math.atan2(eye[1] - v, u - eye[0]), place: ([u, v]) => add(add(from, out, u), up, v) };
}

/** Angles from steep to level, close enough for a skin that goes straight up as for one that goes `wide` outwards first. */
function anglesOf({ high, wide, angle }) {
  const line = (from, to) => { const n = Math.ceil(Math.hypot(to[0] - from[0], to[1] - from[1]) / RAY); return Array.from({ length: n + 1 }, (_, i) => angle(from[0] + ((to[0] - from[0]) * i) / n, from[1] + ((to[1] - from[1]) * i) / n)); };
  const all = [...line([0, -high / 2], [0, high]), ...(wide > RAY ? [...line([0, 0], [wide, 0]), ...line([wide, 0], [wide, high])] : [])].sort((a, b) => b - a);
  return all.reduce((kept, each) => { if (!kept.length || kept.at(-1) - each > 1e-3) kept.push(each); return kept; }, []).concat(0);
}

/** What one cut shows from the line's first point outwards: the hits from steep to level, and the rays that they belong to. */
function range(cut, angles = anglesOf(cut)) {
  const rays = angles.map((angle) => { const r = cut.hit(angle); return r === null ? null : cut.at(angle, r); });
  return { rays, hits: rays.filter((each) => each && each[0] >= 0) };
}

/** The sections of all cuts, holes filled from what lies round them, and how much of it all that was. */
function readAll(cuts, marks) {
  const widest = cuts.reduce((most, cut) => Math.max(most, cut.wide), 0), angles = cuts.map((cut) => anglesOf({ ...cut, wide: widest }));
  const count = Math.max(...angles.map((each) => each.length));
  // All cuts have the same rays, so that what lies beside a hole has the same number.
  const rays = cuts.map((cut, i) => range(cut, fitted(angles[i], count)).rays), fan = angles.map((each) => fitted(each, count));
  const begun = rays.map((row) => row.findIndex((each) => each && each[0] >= 0)), ended = rays.map((row) => row.findLastIndex((each) => each && each[0] >= 0));
  const good = begun.flatMap((each, i) => (each < 0 ? [] : [i]));
  if (!good.length) return {};
  const rail = (i) => rays[i][ended[i]][1], known = (i) => begun[i] >= 0;
  const ends = ended.map((each, i) => {
    if (!known(i)) return null;
    const beside = [-1, 1].map((side) => good.filter((k) => (k - i) * side > 0 && Math.abs(marks[k] - marks[i]) <= NEAR).reduce((most, k) => Math.max(most, rail(k)), -Infinity));
    return Math.min(...beside) - rail(i) > LOW ? null : each;
  });
  const starts = begun.map((each, i) => (!known(i) || (!(each && rays[i][each - 1]) && rays[i][each][0] > LATE) ? null : each));
  for (const list of [starts, ends]) if (list.every((each) => each === null)) return {};
  const filled = (list) => list.map((each, i) => each ?? Math.round(between(list, i, marks, (k) => list[k])));
  const from = filled(starts), to = filled(ends);
  let holes = 0, all = 0;
  const radius = (i, j) => { const p = rays[i][j]; return p && Math.hypot(p[0] + cuts[i].high / 2, p[1] - cuts[i].high); };
  const contours = cuts.map((cut, i) => {
    const points = [];
    for (let j = from[i]; j <= to[i]; j++) {
      all++;
      if (rays[i][j]) { points.push(rays[i][j]); continue; }
      holes++;
      const ways = [beside((k) => radius(i, k), j, from[i], to[i], (k) => (fan[i][k] - fan[i][j]) * cut.high), beside((k) => radius(k, j), i, 0, cuts.length - 1, (k) => marks[k] - marks[i])].filter(Boolean);
      const sum = ways.reduce((total, { far }) => total + 1 / far ** 2, 0);
      if (sum) points.push(cut.at(fan[i][j], ways.reduce((total, { far, value }) => total + value / far ** 2, 0) / sum));
    }
    if (points.length < 2) return null;
    // Both ends on the model itself: from as far out as the line, or where the skin begins, up to its rail.
    const limit = (hit, miss) => { for (let n = 0; n < 16; n++) { const middle = (hit + miss) / 2, r = cut.hit(middle); if (r === null || cut.at(middle, r)[0] < 0) miss = middle; else hit = middle; } return hit; };
    if (starts[i] !== null && begun[i] > 0) points.reverse().push(...edgeOf(points, cut, limit(fan[i][begun[i]], fan[i][begun[i] - 1]))), points.reverse();
    if (ends[i] !== null && ended[i] < count - 1) points.push(...edgeOf(points, cut, limit(fan[i][ended[i]], fan[i][ended[i] + 1])));
    return points.map(cut.place);
  });
  return contours.includes(null) ? {} : { contours, missing: holes / all };
}

/** The last bit of a section, up to where the skin ends and its own thickness, a rail or a keel turns off. Takes the coarse one off `points`. `level`: the last ray that hits. */
function edgeOf(points, cut, level) {
  const end = points.at(-1), back = points.findLastIndex((p) => Math.hypot(p[0] - end[0], p[1] - end[1]) > RAIL), before = points.findLastIndex((p, k) => k < back && Math.hypot(p[0] - points[back][0], p[1] - points[back][1]) > RAIL);
  if (before < 0) return [cut.at(level, cut.hit(level))];
  const [from, on] = [points[before], points[back]], way = [on[0] - from[0], on[1] - from[1]], steep = cut.angle(...on), fine = [];
  for (let n = 1; n <= 100; n++) {
    const angle = steep + ((level - steep) * n) / 100, r = cut.hit(angle);
    if (r === null) continue;
    const p = cut.at(angle, r), last = fine.at(-1) ?? on, step = [p[0] - last[0], p[1] - last[1]];
    if (step[0] * way[0] + step[1] * way[1] < Math.SQRT1_2 * Math.hypot(...step) * Math.hypot(...way)) break;
    fine.push(p);
  }
  points.length = back + 1;
  return fine;
}

/** A list of angles brought to `count` of them. */
const fitted = (angles, count) => Array.from({ length: count }, (_, j) => { const at = (j / (count - 1)) * (angles.length - 1), i = Math.min(Math.floor(at), angles.length - 2); return angles[i] + (angles[i + 1] - angles[i]) * (at - i); });

/** The value at `i` of a list with gaps, from the nearest known ones on both sides. */
function between(list, i, marks, value) {
  const found = beside((k) => (list[k] === null ? null : value(k)), i, 0, list.length - 1, (k) => marks[k] - marks[i]);
  return found.value;
}
/** The same for anything that has a value at each number, and how long the gap is. */
function beside(value, i, first, last, way) {
  const sides = [-1, 1].flatMap((step) => { for (let k = i + step; k >= first && k <= last; k += step) { const each = value(k); if (each !== null) return [{ value: each, far: Math.abs(way(k)) || 1e-9 }]; } return []; });
  if (!sides.length) return null;
  const [a, b = a] = sides;
  return { value: (a.value * b.far + b.value * a.far) / (a.far + b.far), far: a.far + b.far };
}

/** So many points on a line, all equally far apart along it. */
function evenly(line, count) {
  const marks = marksOf(line);
  return Array.from({ length: count }, (_, j) => { const [i, t] = spot(marks, (j / (count - 1)) * marks.at(-1)); return mix(line[i], line[i + 1], t || 0); });
}
/** Points a few centimetres apart out of many. */
const thinned = (points) => points.reduce((kept, p) => { if (!kept.length || length(sub(p, kept.at(-1))) >= PLACE) kept.push(p); return kept; }, []);

/** Takes out of each line along the skin what goes up and down from one section to the next, at most `FAIR`: a flat-sided model has that, a bend hasn't. */
function faired(rows) {
  let now = rows;
  for (let n = 0; n < 8; n++) {
    now = now.map((row, i) => (i < 2 || i > rows.length - 3 ? row : row.map((p, j) => {
      const wave = [[-2, 1], [-1, -4], [0, 6], [1, -4], [2, 1]].reduce((sum, [k, by]) => add(sum, now[i + k][j], by), [0, 0, 0]), moved = sub(add(p, wave, -1 / 16), rows[i][j]), far = length(moved);
      return far > FAIR ? add(rows[i][j], moved, FAIR / far) : add(rows[i][j], moved);
    })));
  }
  return now;
}

/** How far a place lies from a grid of corners, m. */
function farFrom(rows, at) {
  let best = Infinity;
  for (let i = 1; i < rows.length; i++) for (let j = 1; j < rows[i].length; j++) {
    const [a, b, c, d] = [rows[i - 1][j - 1], rows[i - 1][j], rows[i][j], rows[i][j - 1]];
    best = Math.min(best, toTriangle(at, a, b, c), toTriangle(at, a, c, d));
  }
  return best;
}
function toTriangle(p, a, b, c) {
  const normal = cross(sub(b, a), sub(c, a)), size = length(normal);
  const sides = [[a, b], [b, c], [c, a]];
  if (size > 1e-12 && sides.every(([q, r]) => dot(cross(sub(r, q), sub(p, q)), normal) >= 0)) return Math.abs(dot(sub(p, a), normal)) / size;
  return Math.min(...sides.map(([q, r]) => { const way = sub(r, q), long = dot(way, way); return length(sub(p, add(q, way, long ? Math.min(1, Math.max(0, dot(sub(p, q), way) / long)) : 0))); }));
}

/** Where a line first bends much more or less than it does beside there, or null. */
function kinkOf(curve, marks) {
  const count = Math.ceil(marks.at(-1) / FINE), line = Array.from({ length: count + 1 }, (_, i) => curve((i / count) * marks.at(-1)));
  const long = marksOf(line).at(-1), points = evenly(line, count + 1), step = Math.round(WINDOW / (long / count));
  const ways = points.slice(1).map((p, i) => unit(sub(p, points[i]))), bend = (i) => sub(ways[i + step], ways[i]);
  for (let i = step; i + 2 * step < ways.length; i++) if (length(sub(bend(i), scale(add(bend(i - step), bend(i + step)), 0.5))) > KINK) return points[i + Math.round(step / 2)];
  return null;
}
