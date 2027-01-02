// Boards on a flat side: a wall, a roof, a deck. The side's outline and openings are told, or read from a finished model.
// README.md, "Boards on a flat side".
import { add, cross, dot, sub, unit } from './detail.mjs';
import { isObject } from './reader.mjs';

/** Edges this close count as one, and what is shorter, or smaller than its square, is no board. */
const ONE = 0.01;
/** No strip is narrower, and no two boards are further apart. */
const NARROW = 0.04, GAP = 0.005;
/** Places read are so far apart. What lies this close to the side belongs to it. */
const CELL = 0.01, NEAR = 0.02;
/** So many places without wall in a row are only a slit, and what is less wide or high is no opening. */
const SLIT = 3, LEAST = 0.05;
/** How much of an opening's rectangle is open, how much of all must agree, and how close to an edge nobody asks. */
const SQUARE = 0.95, WITHIN = 0.99, BESIDE = 0.01;
/** How far a straight edge may lie from what was read, and how short a cut-off corner is. */
const STRAIGHT = 0.002, CORNER = 0.03;
const length = (v) => Math.hypot(...v), turn = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
const areaOf = (ring) => ring.reduce((sum, p, i) => { const q = ring[(i + 1) % ring.length]; return sum + (p[0] * q[1] - p[1] * q[0]) / 2; }, 0);
const range = (list, k) => list.reduce(([low, high], p) => [Math.min(low, p[k]), Math.max(high, p[k])], [Infinity, -Infinity]);

/** Whether the side is to be read from a model. */
export const isReadSide = (piece) => isObject(piece) && isObject(piece.boards) && Object.hasOwn(piece.boards, 'model');

/** The side's ways: along the foot, up, and out towards whoever looks at it. */
function sideOf({ on }, read) {
  const [a, b, c] = read.points(on, 'on', 3, 3), long = length(sub(b, a));
  if (on.length !== 3) read.wrong('`on` must be three points');
  if (long < 1e-3) read.wrong('the foot in `on` has no length');
  const along = unit(sub(b, a)), rise = add(sub(c, a), along, -dot(sub(c, a), along)), high = length(rise);
  if (high < 1e-3) read.wrong('the third point of `on` lies on the foot, so the height has no length');
  const up = unit(rise);
  return { a, along, up, out: cross(along, up), long, high };
}

/** The part of a ring without dents where `k` of each point is at most `most`, or at least, with `sign` -1. */
function clipped(ring, k, most, sign = 1) {
  const off = (p) => sign * (p[k] - most);
  return ring.flatMap((p, i) => {
    const q = ring[(i + 1) % ring.length], one = off(p), two = off(q), t = one / (one - two);
    return [...(one <= 0 ? [p] : []), ...(one < 0 !== two < 0 && one !== 0 && two !== 0 ? [p.map((v, j) => (j === k ? most : v + (q[j] - v) * t))] : [])];
  });
}
/** What of a ring without dents lies in a rectangle. */
const inside = (ring, low, high) => [0, 1].reduce((left, k) => clipped(clipped(left, k, high[k]), k, low[k], -1), ring);

/** The places across the strips where they begin and end. */
function levelsOf(ends, openings, across) {
  const all = [...ends.map((at) => ({ at, fixed: true })), ...openings.flatMap(([low, high]) => [{ at: low[across], out: -1 }, { at: high[across], out: 1 }])].sort((a, b) => a.at - b.at);
  const groups = [];
  for (const each of all) if (groups.length && each.at - groups.at(-1).at(-1).at < ONE) groups.at(-1).push(each); else groups.push([each]);
  return groups.map((group) => group.find(({ fixed }) => fixed)?.at ?? (group[0].out < 0 ? group[0].at : group.at(-1).at));
}

/** What `boards` in a `.build.json` says: one piece for each board. */
export function layBoards(piece, outer, turnOf) {
  const read = outer.within('`boards`'), { boards } = piece, thick = outer.above0(piece.thick, 'thick');
  read.keys(boards, ['on', 'wide'], ['outline', 'openings', 'model', 'way', 'gap', 'joints']);
  const side = sideOf(boards, read);
  if (!Object.hasOwn(boards, 'outline')) read.wrong('needs an `outline`, or a `model` to read it from');
  const wide = read.above0(boards.wide, 'wide'), gap = boards.gap ?? 0, joints = boards.joints ?? [];
  if (!Number.isFinite(gap) || gap < 0 || gap > GAP) read.wrong(`\`gap\` is ${JSON.stringify(gap)}; it must be a number from 0 to ${GAP}`);
  if (!Array.isArray(joints) || !joints.every(Number.isFinite)) read.wrong('`joints` must be a list of numbers');
  if (Object.hasOwn(boards, 'way') && boards.way !== 'up') read.wrong(`\`way\` is ${JSON.stringify(boards.way)}; it can only be "up". Leave it out for boards along the foot`);
  const outline = read.points(boards.outline, 'outline', 2, 3);
  const dent = outline.findIndex((p, i) => turn(outline.at(i - 1), p, outline[(i + 1) % outline.length]) < 1e-9);
  if (dent >= 0 || outline.reduce((sum, p, i) => { const [a, b, c] = [outline.at(i - 1), p, outline[(i + 1) % outline.length]]; return sum + Math.atan2(turn(a, b, c), (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1])); }, 0) > 2 * Math.PI + 1e-3) read.wrong(`the \`outline\` must go round counter-clockwise, without a dent or a point that is no corner${dent >= 0 ? `: see [${outline[dent]}]` : ''}`);
  const openings = (boards.openings ?? []).map((opening, i) => read.points(opening, `openings[${i}]`, 2, 2));
  openings.forEach(([low, high], i) => {
    const name = `\`openings[${i}]\``, near = (p) => outline.every((a, k) => { const b = outline[(k + 1) % outline.length]; return turn(a, b, p) / Math.hypot(b[0] - a[0], b[1] - a[1]) > -STRAIGHT; });
    if (!(high[0] - low[0] > 1e-5 && high[1] - low[1] > 1e-5)) read.wrong(`${name}: the second corner must lie above and right of the first`);
    if (![low, high, [low[0], high[1]], [high[0], low[1]]].every(near)) read.wrong(`${name} stands out of the outline`);
    const other = openings.findIndex(([least, most], k) => k < i && [0, 1].every((j) => Math.min(high[j], most[j]) - Math.max(low[j], least[j]) > 1e-6));
    if (other >= 0) read.wrong(`${name} and \`openings[${other}]\` overlap`);
  });

  const across = boards.way === 'up' ? 0 : 1, run = 1 - across, levels = levelsOf(range(outline, across), openings, across), strips = [];
  for (const [i, to] of levels.slice(1).entries()) {
    const from = levels[i], count = Math.max(1, Math.ceil((to - from) / wide - 1e-6)), each = (to - from) / count;
    if (each < NARROW - 1e-9) read.wrong(`a strip of ${(each * 100).toFixed(1)} cm between ${from.toFixed(3)} and ${to.toFixed(3)} is too narrow; at least ${NARROW * 100} cm`);
    for (let k = 0; k < count; k++) strips.push({ from: from + k * each, to: from + (k + 1) * each });
  }
  /** What is left of each strip between its openings and joints: from where to where, and whether it is a joint there. */
  const parts = strips.map(({ from, to }) => {
    const corner = (s, t) => (across ? [t, s] : [s, t]), ring = inside(outline, corner(from, -Infinity), corner(to, Infinity)), [start, end] = range(ring, run);
    const shut = openings.filter(([low, high]) => Math.min(high[across], to) - Math.max(low[across], from) > ONE).map(([low, high]) => [low[run], high[run]]).sort((a, b) => a[0] - b[0]);
    const free = [];
    let at = start;
    for (const [low, high] of [...shut, [end, end]]) { if (low - at > 1e-6) free.push([at, low]); at = Math.max(at, high); }
    return free.flatMap(([low, high]) => {
      const cuts = [low, ...[...new Set(joints)].filter((joint) => joint > low + 1e-6 && joint < high - 1e-6).sort((a, b) => a - b), high];
      return cuts.slice(1).map((most, k) => ({ low: cuts[k], high: most, before: k > 0, after: k < cuts.length - 2 }));
    });
  });
  const half = gap / 2, made = [];
  strips.forEach(({ from, to }, k) => {
    const meets = (other, part) => (parts[other] ?? []).some(({ low, high }) => Math.min(high, part.high) - Math.max(low, part.low) > 1e-6);
    for (const part of parts[k]) {
      const low = [], high = [];
      [low[across], high[across]] = [from + (meets(k - 1, part) ? half : 0), to - (meets(k + 1, part) ? half : 0)];
      [low[run], high[run]] = [part.low + (part.before ? half : 0), part.high - (part.after ? half : 0)];
      const ring = inside(outline, low, high).filter((p, i, all) => length(sub([...p, 0], [...all.at(i - 1), 0])) > 1e-6);
      if (ring.length < 3 || areaOf(ring) < ONE * ONE) continue;
      const [least, most] = range(ring, run);
      if (most - least < ONE) continue;
      made.push(ring);
    }
  });
  const { a, along, up, out } = side, grain = across ? along : up, at = ([x, y], depth) => add(add(add(a, along, x), up, y), out, -depth);
  return made.map((ring) => {
    const [[x, X], [y, Y]] = [range(ring, 0), range(ring, 1)];
    if (areaOf(ring) < (X - x) * (Y - y) - 1e-9) return { grain, solid: [{ hull: [0, thick].flatMap((depth) => ring.map((p) => at(p, depth))) }] };
    return { grain, solid: [{ box: { at: at([(x + X) / 2, (y + Y) / 2], thick / 2), half: [(X - x) / 2, (Y - y) / 2, thick / 2], turn: turnOf(along, up, out) } }] };
  });
}

// ---- Reading a model.

/** Asks whether the model has wall at a place on the side: a face that lies there, wherever it is turned. */
function wallIn(triangles, { a, along, up, out, long, high }) {
  const BIN = 0.1, bins = new Map(), name = (i, j) => i * 1e6 + j;
  for (const corners of triangles) {
    const t = corners.map((p) => { const q = sub(p, a); return [dot(q, along), dot(q, up), dot(q, out)]; }), [[x, X], [y, Y], [near, far]] = [0, 1, 2].map((k) => range(t, k));
    if (far < -NEAR || near > NEAR || X < 0 || x > long || Y < 0 || y > high || Math.abs(turn(...t)) < 1e-12) continue;
    for (let i = Math.floor(Math.max(0, x) / BIN); i <= Math.floor(Math.min(long, X) / BIN); i++) for (let j = Math.floor(Math.max(0, y) / BIN); j <= Math.floor(Math.min(high, Y) / BIN); j++) {
      if (!bins.has(name(i, j))) bins.set(name(i, j), []);
      bins.get(name(i, j)).push(t);
    }
  }
  return (x, y) => x >= 0 && x <= long && y >= 0 && y <= high && (bins.get(name(Math.floor(x / BIN), Math.floor(y / BIN))) ?? []).some(([p, q, r]) => {
    const at = [x, y], all = turn(p, q, r), [u, v, w] = [turn(q, r, at) / all, turn(r, p, at) / all, turn(p, q, at) / all], depth = u * p[2] + v * q[2] + w * r[2];
    return Math.min(u, v, w) >= -1e-9 && depth > -NEAR + 1e-4 && depth < NEAR;
  });
}

/** The place between `yes`, where `ask` holds, and `no`, where it doesn't. */
function edgeIn(ask, yes, no) {
  for (let i = 0; i < 12; i++) { const middle = yes.map((v, k) => (v + no[k]) / 2); if (ask(...middle)) yes = middle; else no = middle; }
  return yes.map((v, k) => (v + no[k]) / 2);
}

/** The tightest ring without dents round all points, its edges straight and its corners sharp. */
function roundAll(points) {
  const sorted = points.toSorted((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (list) => { const kept = []; for (const p of list) { while (kept.length > 1 && turn(kept.at(-2), kept.at(-1), p) <= 0) kept.pop(); kept.push(p); } return kept.slice(0, -1); };
  const ring = [...half(sorted), ...half(sorted.toReversed())];
  // Only points that an edge would otherwise miss stay, beginning at the two that are furthest apart.
  const gone = (a, b, p) => Math.abs(turn(a, b, p)) / Math.hypot(b[0] - a[0], b[1] - a[1]);
  const thin = (list) => {
    const [a, b] = [list[0], list.at(-1)], offs = list.slice(1, -1).map((p) => gone(a, b, p)), most = Math.max(0, ...offs);
    if (most <= STRAIGHT) return [a];
    const k = offs.indexOf(most) + 1;
    return [...thin(list.slice(0, k + 1)), ...thin(list.slice(k))];
  };
  const far = (from) => ring.reduce((best, p, i) => (Math.hypot(p[0] - ring[from][0], p[1] - ring[from][1]) > Math.hypot(ring[best][0] - ring[from][0], ring[best][1] - ring[from][1]) ? i : best), from);
  const start = far(0), turned = [...ring.slice(start), ...ring.slice(0, start)], other = (far(start) - start + ring.length) % ring.length;
  let kept = [...thin(turned.slice(0, other + 1)), ...thin([...turned.slice(other), turned[0]])];
  // Places lie apart, so a corner comes out cut off. The edges on both sides of it go on until they meet.
  for (let i = 0; i < kept.length && kept.length > 3;) {
    const [p, q, r, s] = [-1, 0, 1, 2].map((k) => kept.at((i + k + kept.length) % kept.length)), one = [q[0] - p[0], q[1] - p[1]], two = [s[0] - r[0], s[1] - r[1]], slant = one[0] * two[1] - one[1] * two[0];
    if (Math.hypot(r[0] - q[0], r[1] - q[1]) < CORNER && slant > 1e-9) {
      const t = ((r[0] - q[0]) * two[1] - (r[1] - q[1]) * two[0]) / slant, at = [q[0] + one[0] * t, q[1] + one[1] * t];
      if (t > 0 && Math.hypot(at[0] - q[0], at[1] - q[1]) < CORNER) { const next = (i + 1) % kept.length; kept[i] = at; kept = kept.filter((_, k) => k !== next); i = 0; continue; }
    }
    i++;
  }
  return kept;
}

/** Reads the side. Gives the piece with its `outline` and `openings` told, and what there is to say about it. */
export function readSide(piece, models, outer) {
  const read = outer.within('`boards`'), { model, ...boards } = piece.boards, name = read.word(model, 'model');
  if (Object.hasOwn(boards, 'outline') || Object.hasOwn(boards, 'openings')) read.wrong('has both `model` and `outline` or `openings`; either tells what the side looks like');
  const side = sideOf(boards, read);
  if (!Object.hasOwn(models, name)) read.wrong(`there is no model \`${name}\` beside this file`);
  const wall = wallIn(models[name], side), nx = Math.ceil(side.long / CELL - 1e-6), ny = Math.ceil(side.high / CELL - 1e-6), [dx, dy] = [side.long / nx, side.high / ny];
  const at = (i, j) => [(i + 0.5) * dx, (j + 0.5) * dy], is = Array.from({ length: nx }, (_, i) => Uint8Array.from({ length: ny }, (_, j) => wall(...at(i, j))));
  const points = [], lines = [[nx, ny, (i, j) => [i, j]], [ny, nx, (j, i) => [i, j]]];
  for (const [count, along, spot] of lines) for (let i = 0; i < count; i++) {
    const own = Array.from({ length: along }, (_, j) => j).filter((j) => { const [x, y] = spot(i, j); return is[x][y]; });
    if (own.length) for (const [j, step] of [[own[0], -1], [own.at(-1), 1]]) points.push(edgeIn(wall, at(...spot(i, j)), at(...spot(i, j + step))));
  }
  if (points.length < 3) read.wrong(`\`${name}\` has no wall there: nothing of it lies within ${NEAR * 100} cm of the side`);
  const outline = roundAll(points), holds = (p, by = 0) => outline.every((a, k) => { const b = outline[(k + 1) % outline.length]; return turn(a, b, p) / Math.hypot(b[0] - a[0], b[1] - a[1]) >= by; });
  // Slits are shut, one way and then the other.
  const full = is.map((row) => row.slice());
  for (const [count, along, spot] of lines) for (let i = 0; i < count; i++) for (let j = 0, last = -Infinity; j < along; j++) {
    const [x, y] = spot(i, j);
    if (!full[x][y]) continue;
    if (j - last > 1 && j - last - 1 <= SLIT) for (let k = last + 1; k < j; k++) { const [u, v] = spot(i, k); full[u][v] = 1; }
    last = j;
  }
  const open = full.map((row, i) => row.map((wallThere, j) => !wallThere && holds(at(i, j)))), openings = [];
  for (let i = 0; i < nx; i++) for (let j = 0; j < ny; j++) {
    if (!open[i][j]) continue;
    const cells = [[i, j]];
    open[i][j] = 0;
    for (const [x, y] of cells) for (const [u, v] of [[x - 1, y], [x + 1, y], [x, y - 1], [x, y + 1]]) if (open[u]?.[v]) { open[u][v] = 0; cells.push([u, v]); }
    const found = rectangle(cells, [dx, dy]);
    if (!found) continue;
    const size = (k) => found.high[k] - found.low[k], middle = found.low.map((v, k) => ((v + found.high[k]) / 2).toFixed(2));
    if (size(0) < LEAST || size(1) < LEAST) continue;
    const whole = areaOf(inside(outline, found.low, found.high)) / (dx * dy), taken = cells.filter(([x, y]) => at(x, y).every((v, k) => v > found.low[k] && v < found.high[k])).length;
    if (taken < SQUARE * whole || cells.length * SQUARE > whole + 0.5 * (size(0) / dx + size(1) / dy)) read.wrong(`the opening near [${middle}] in \`${name}\` is not square, or the side has a dent there`);
    openings.push([found.low, found.high]);
  }
  /** The rectangle that places without wall fill, its edges found between them and the wall beside. */
  function rectangle(cells, step) {
    const ends = [0, 1].map((k) => {
      const counts = new Map();
      for (const cell of cells) counts.set(cell[k], (counts.get(cell[k]) ?? 0) + 1);
      const most = Math.max(...counts.values()), own = [...counts].filter(([, count]) => count >= most / 2).map(([index]) => index);
      return [Math.min(...own), Math.max(...own)];
    });
    if (ends.some(([low, high], k) => (high - low + 2) * step[k] < LEAST)) return null;
    const edge = (k, way) => {
      const last = ends[k][way > 0 ? 1 : 0], found = [];
      for (let t = ends[1 - k][0]; t <= ends[1 - k][1]; t++) {
        const spot = (by) => (k ? at(t, last + by) : at(last + by, t));
        if (!wall(...spot(0)) && wall(...spot(way))) found.push(edgeIn(wall, spot(way), spot(0))[k]);
      }
      return found.length ? found.sort((a, b) => a - b)[found.length >> 1] : range(outline, k)[way > 0 ? 1 : 0];
    };
    return { low: [edge(0, -1), edge(1, -1)], high: [edge(0, 1), edge(1, 1)] };
  }
  // Checked where nothing was read: between the places, and not right beside an edge.
  let asked = 0, wrong = 0;
  const fills = (x, y) => wall(x, y) || [[CELL * 1.5, 0], [0, CELL * 1.5]].some(([u, v]) => wall(x - u, y - v) && wall(x + u, y + v));
  for (let i = 1; i < nx; i++) for (let j = 1; j < ny; j++) {
    const p = [i * dx, j * dy], deep = Math.min(...openings.map(([low, high]) => Math.max(...[0, 1].flatMap((k) => [low[k] - p[k], p[k] - high[k]]))));
    const into = Math.min(...outline.map((a, k) => { const b = outline[(k + 1) % outline.length]; return turn(a, b, p) / Math.hypot(b[0] - a[0], b[1] - a[1]); }));
    if (Math.abs(deep) < BESIDE || Math.abs(into) < BESIDE) continue;
    asked++;
    if (fills(...p) !== (into > 0 && deep > 0)) wrong++;
  }
  if (wrong > (1 - WITHIN) * asked) read.wrong(`the boards are not where the model is: ${((100 * wrong) / asked).toFixed(1)}% of \`${name}\` differs`);
  const metres = ([low, high]) => `${(high[0] - low[0]).toFixed(2)} by ${(high[1] - low[1]).toFixed(2)} m at [${low.map((v) => v.toFixed(2))}]`;
  return {
    piece: { ...piece, boards: { ...boards, outline, ...(openings.length && { openings }) } },
    reading: { outline, openings, differs: asked ? wrong / asked : 0 },
    said: `read from ${name}: ${openings.length} opening${openings.length === 1 ? '' : 's'}${openings.length ? `, ${openings.map(metres).join(', ')}` : ''}`,
  };
}
