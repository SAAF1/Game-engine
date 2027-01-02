// A closed solid cut into chunks, for what has no parts of its own: a rock, a stump. README.md, "Lumps".
// Each chunk is what lies nearest to one of some places inside, so every cut is flat and both its sides are the same plane.
import { add, cross, dot, random, restart, sub } from './detail.mjs';
import { solidOf, volumeOf } from './solids.mjs';

/** Along the grain, chunks are so many times as long as across. */
const LONG = 3;
/** How much larger than the lump its chunks may be together, because each is a hull. */
const DENTED = 1.05;
/** No chunk is smaller or larger than this, as shares of the average. */
const LEAST = 0.2, MOST = 3;
/** Places tried for each chunk, to find how the lump is spread. */
const TRIED = 40;
/** Corners closer than this are one, in metres. */
const SAME = 1e-6;
const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k);

const apart = (a, b) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Six times what lies between a flat shape and the origin, below 0 if it is seen from inside. */
const under = (ring) => ring.slice(2).reduce((sum, c, i) => sum + dot(ring[0], cross(ring[i + 1], c)), 0);
const volume = (rings) => rings.reduce((sum, ring) => sum + under(ring), 0) / 6;

/** Cuts a flat shape at a plane, and keeps what is below it. Notes in `rim` the stretch that lies on the plane, from and to. */
function below(ring, n, d, rim) {
  const off = ring.map((p) => dot(n, p) - d), kept = [];
  let from = null, to = null;
  for (const [i, p] of ring.entries()) {
    const k = (i + 1) % ring.length;
    if (off[i] <= 0) kept.push(p);
    if (off[i] <= 0 === off[k] <= 0) continue;
    const at = add(p, sub(ring[k], p), off[i] / (off[i] - off[k]));
    kept.push(at);
    if (off[i] <= 0) from = at; else to = at;
  }
  if (from && to) rim?.push([from, to]);
  return kept.length > 2 ? kept : null;
}

/** Closed shells stay closed: the cut is filled with triangles from one of its corners. Those that turn the other way take away again. */
function cutShell(rings, n, d) {
  const rim = [], left = rings.map((ring) => below(ring, n, d, rim)).filter(Boolean);
  return rim.length ? [...left, ...rim.slice(1).map(([from, to]) => [rim[0][0], to, from])] : left;
}

/** How often the rings go round a place: about 1 inside, 0 outside. */
function around(triangles, p) {
  let sum = 0;
  for (const ring of triangles) {
    const [a, b, c] = ring.map((q) => sub(q, p)), [x, y, z] = [length(a), length(b), length(c)];
    sum += 2 * Math.atan2(dot(a, cross(b, c)), x * y * z + dot(a, b) * z + dot(b, c) * x + dot(c, a) * y);
  }
  return sum / (4 * Math.PI);
}

/** The corners and the faces, as rings of places, out of the file. */
function shellOf({ corners: list, faces }, read) {
  const corners = read.points(list, 'corners', 3, 4);
  if (faces === undefined) {
    const { faces: round } = solidOf({ hull: corners });
    if (round.length < 4) read.wrong('all `corners` lie in one plane, so there is nothing inside');
    return round.map(({ ring }) => ring);
  }
  if (!Array.isArray(faces) || !faces.length) read.wrong('`faces` must be a list of [a, b, c]');
  const sides = new Map(), name = (a, b) => `${a} ${b}`;
  for (const [i, face] of faces.entries()) {
    if (!Array.isArray(face) || face.length !== 3 || new Set(face).size !== 3 || !face.every((c) => Number.isInteger(c) && c >= 0 && c < corners.length)) read.wrong(`\`faces[${i}]\` is ${JSON.stringify(face)}; it must be three different corners, 0 to ${corners.length - 1}`);
    face.forEach((a, k) => { const side = name(a, face[(k + 1) % 3]); sides.set(side, (sides.get(side) ?? 0) + 1); });
  }
  for (const [side, count] of sides) {
    const [a, b] = side.split(' ');
    if (count !== 1 || sides.get(name(b, a)) !== 1) read.wrong(`it is open: the side from corner ${a} to ${b} isn't met by exactly one other face that runs the other way`);
  }
  const rings = faces.map((face) => face.map((c) => corners[c]));
  if (!(volume(rings) > 0)) read.wrong('it is inside out: its faces run clockwise for somebody outside');
  return rings;
}

/** Whether `p` is a corner of the flat face `ring` lies in: all others are within less than half a turn, seen from it. */
function sticksOut(p, ring, n) {
  const ways = ring.filter((q) => q !== p).map((q) => sub(q, p)), up = cross(n, ways[0]);
  const turns = ways.map((way) => Math.atan2(dot(way, up), dot(way, ways[0]))).sort((a, b) => a - b);
  return turns.some((turn, i) => (i + 1 < turns.length ? turns[i + 1] : turns[0] + 2 * Math.PI) - turn > Math.PI + 1e-6);
}

/** Only what the hull needs: every corner once, and none that lies within a side or an edge. */
function cornersOf(points) {
  const once = [];
  for (const p of points) if (!once.some((q) => length(sub(p, q)) <= SAME)) once.push(p);
  if (once.length < 4) return null;
  const { faces } = solidOf({ hull: once }), real = new Set();
  for (const { n, ring } of faces) for (const p of ring) if (sticksOut(p, ring, n)) real.add(p);
  return once.filter((p) => real.has(p));
}

/** What `lump` in a `.build.json` says: one piece for each chunk. `name` deals the cuts. */
export function layLump(piece, read, name) {
  const own = read.within('`lump`');
  own.keys(piece.lump, ['corners', 'into'], ['faces']);
  const into = own.whole(piece.lump.into, 'into', 1, 1000);
  for (const key of ['moves', 'trim']) if (into > 1 && Object.hasOwn(piece, key)) own.wrong(`\`${key}\` would go with every chunk, so it needs \`"into": 1\``);
  const grain = Object.hasOwn(piece, 'grain') && piece.grain !== null ? read.direction(piece.grain, 'grain') : null;
  const shell = shellOf(piece.lump, own), whole = volume(shell), all = shell.flat();
  const triangles = shell.flatMap((ring) => ring.slice(2).map((c, i) => [ring[0], ring[i + 1], c]));
  const chunks = into === 1 ? [cornersOf(all)] : cut({ shell, triangles, all, into, grain, whole, own, name });
  const together = chunks.reduce((sum, hull) => sum + volumeOf(solidOf({ hull })), 0);
  if (together > whole * DENTED) own.wrong(`it is hollow or dented: its ${into} chunks would be ${Math.round((together / whole - 1) * 100)}% larger than it. ${into < 1000 ? 'More of them follow dents better' : 'Make it of parts'}`);
  return chunks.map((hull) => ({ grain, solid: [{ hull }] }));
}

function cut({ shell, triangles, all, into, grain, whole, own, name }) {
  const on = (pick) => [0, 1, 2].map((k) => all.reduce((best, p) => pick(best, p[k]), all[0][k])), low = on(Math.min), high = on(Math.max);
  // Along the grain a metre counts as a third of one.
  const near = (v) => (grain ? add(v, grain, dot(v, grain) * (1 / LONG - 1)) : v);
  restart(name);
  const spread = [];
  for (let tries = 0; spread.length < TRIED * into; tries++) {
    if (tries > 1000 * TRIED * into) own.wrong('it is too thin to cut');
    const p = low.map((v, k) => v + (high[k] - v) * random());
    if (around(triangles, p) > 0.5) spread.push(p);
  }
  const flat = spread.map(near);
  let seeds = flat.slice(0, into);
  // Each round moves the places to the middle of what is nearest to them, so the chunks grow alike. A few leave them uneven.
  for (let round = 1; round <= 60; round++) {
    const sums = seeds.map(() => [0, 0, 0]), counts = seeds.map(() => 0);
    for (const p of flat) {
      let best = Infinity, k = 0;
      seeds.forEach((seed, i) => { const far = (p[0] - seed[0]) ** 2 + (p[1] - seed[1]) ** 2 + (p[2] - seed[2]) ** 2; if (far < best) { best = far; k = i; } });
      sums[k] = add(sums[k], p); counts[k]++;
    }
    seeds = seeds.map((seed, k) => (counts[k] ? scale(sums[k], 1 / counts[k]) : seed));
    if (round < 3 || round > 3 && round % 6) continue;
    const chunks = chunksOf({ shell, triangles, low, high, seeds, near });
    if (!chunks.every(({ size }) => size >= (LEAST * whole) / into && size <= (MOST * whole) / into)) continue;
    // Working out a hull takes long, so only the cut that is kept gets them.
    const hulls = chunks.map(({ points }) => cornersOf(points));
    if (hulls.every(Boolean)) return hulls;
  }
  return own.wrong(`it can't be cut into ${into} chunks of about one size`);
}

/** What lies nearest to each of `seeds`, places as `near` sees them: points its hull goes round, and how large it is without the hull's reach over dents. */
function chunksOf({ shell, triangles, low, high, seeds, near }) {
  const room = solidOf({ box: { at: low.map((v, k) => (v + high[k]) / 2), half: low.map((v, k) => (high[k] - v) / 2 + 0.01), turn: [0, 0, 0, 1] } }).faces.map(({ ring }) => ring);
  return seeds.map((seed, k) => {
    const others = seeds.flatMap((other, i) => (i === k ? [] : [{ other, far: apart(other, seed) }])).sort((a, b) => a.far - b.far);
    // How far the corners of the cell are from the place: once no other place is within twice that, it is done.
    const reach = () => { let most = 0; for (const ring of cell) for (const p of ring) most = Math.max(most, apart(near(p), seed)); return most; };
    let skin = shell, closed = shell, cell = room, widest = Infinity;
    for (const { other, far } of others) {
      if (far / 2 > widest) break;
      // Half-way between the two: dot(way, near(p)) is below this. `near` is the same to both sides of a dot.
      const way = sub(other, seed), n = near(way), d = dot(way, add(seed, way, 0.5)), by = 1 / length(n);
      const plane = [scale(n, by), d * by];
      if (cell.every((ring) => ring.every((p) => dot(plane[0], p) <= plane[1]))) continue;
      skin = skin.map((ring) => below(ring, ...plane)).filter(Boolean);
      closed = cutShell(closed, ...plane);
      cell = cutShell(cell, ...plane);
      widest = reach();
    }
    const inside = cell.flat().filter((p) => p.every((v, i) => v > low[i] && v < high[i]) && around(triangles, p) > 0.5);
    return { size: volume(closed), points: [...skin.flat(), ...inside] };
  });
}
