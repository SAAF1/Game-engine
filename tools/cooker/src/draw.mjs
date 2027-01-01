// What is drawn of a list of pieces, made from the same solids that they weigh and collide with. README.md, "How it is
// drawn". A plain function, like the rest of it: the surfaces' settings are all it reads.
import { Document } from '@gltf-transform/core';
import { bodyOf } from './checks.mjs';
import { add, between, cross, dot, materialOf, pick, random, restart, sub, unit } from './detail.mjs';
import { overlap, solidOf, without } from './solids.mjs';
import { CookError } from './read.mjs';
import { readSurface } from './surfaces.mjs';

/** Pieces of one region at most. */
const REGION = 250;
/** A side this close to others, in metres, counts as covered by them, and each of those reaches `SPREAD` further for it. */
const REACH = 0.005, SPREAD = 0.0025;
/** How far edges are rounded, how far wear goes in from them, how far what closes a seam goes into the stone beside it. */
const ROUND = 0.006, WORN = 0.022, INTO = 0.001;
/** What is narrower, in metres, each level may leave out or flatten. It begins where that is two dots of a picture 1,440 high. */
const NARROW = [0.0015, ROUND, 2 * WORN, 0.11], DOTS = 2, LINES = 1440;
/** Nothing is drawn further from its solid. */
const ELSEWHERE = 0.02;
/** Looks, as the surface reads them: 0.5 is plain, below it dirt, above it wear. */
const PLAIN = 0.5, EDGE = 0.9, SEAM = 0.62, DEEP = 0.15, DARK = 0.05;
const length = (v) => Math.hypot(...v), key = (p) => p.map((v) => Math.round(v * 1e6)).join();
const shuffled = (number) => (((number * 40503) % 65536) + 0.5) / 65536;

// ---- What covers what.

/** Pairs of pieces whose boxes are no further apart than REACH. */
function neighbours(bodies) {
  const close = bodies.map(() => []), order = bodies.map((_, i) => i).sort((a, b) => bodies[a].low[0] - bodies[b].low[0]);
  order.forEach((a, at) => {
    for (let k = at + 1; k < order.length && bodies[order[k]].low[0] <= bodies[a].high[0] + REACH; k++) {
      const b = order[k];
      if ([1, 2].every((i) => bodies[a].low[i] <= bodies[b].high[i] + REACH && bodies[b].low[i] <= bodies[a].high[i] + REACH)) { close[a].push(b); close[b].push(a); }
    }
  });
  return close;
}

/** Who covers a side whole, and how far away: { covers, gap, by: their sides, ground }, or null if some of it can be seen. */
function covered(face, others, stands) {
  if (stands === 'ground' && face.n[1] < -0.999 && face.ring.every((p) => p[1] <= REACH)) return { covers: [], gap: 0, by: [], ground: true };
  const found = { covers: [], gap: 0, by: [], ground: false };
  let left = [face.ring];
  for (const [number, sides] of others) for (const side of sides) {
    if (dot(side.n, face.n) > -0.999) continue;
    const gap = Math.max(...face.ring.map((p) => side.d - dot(side.n, p)).map((v) => -v));
    if (Math.abs(gap) > REACH + 1e-6 || !(overlap(face.ring, side.ring, face.n) > 1e-6)) continue;
    if (!found.covers.includes(number)) found.covers.push(number);
    found.by.push(side);
    found.gap = Math.max(found.gap, gap);
    left = without(left, side.ring, face.n, SPREAD);
  }
  return found.covers.length && !left.length ? found : null;
}

// ---- One solid with flat sides.

/** The outline of a side, further in by `by`, a number or one for each of its edges, or null if little of it would be left. */
function inset({ n, ring }, by) {
  const far = (i) => by.at?.(i) ?? by;
  const ways = ring.map((p, i) => unit(sub(ring[(i + 1) % ring.length], p))), inward = ways.map((way) => cross(n, way));
  const moved = ring.map((p, i) => {
    const before = inward.at(i - 1), after = inward[i];
    const both = dot(before, after), [a, b] = [far(i - 1), far(i)], apart = 1 - both * both;
    return apart < 1e-6 ? add(p, after, b) : add(add(p, before, (a - both * b) / apart), after, (b - both * a) / apart);
  });
  const fine = moved.every((p, i) => dot(sub(moved[(i + 1) % ring.length], p), ways[i]) > 0.3 * length(sub(ring[(i + 1) % ring.length], ring[i])));
  return fine ? moved : null;
}

/** The corners and edges of a solid, with the sides that meet there. */
function jointsOf(faces) {
  const edges = new Map(), corners = new Map();
  faces.forEach(({ ring }, f) => ring.forEach((p, i) => {
    const q = ring[(i + 1) % ring.length], [a, b] = [key(p), key(q)];
    edges.set(`${a};${b}`, { f, i, p, q, a, b });
    if (!corners.has(a)) corners.set(a, { p, at: [] });
    corners.get(a).at.push({ f, i, next: b });
  }));
  for (const edge of edges.values()) edge.other = edges.get(`${edge.b};${edge.a}`);
  return { edges, corners };
}

/** Where the scan lies on a side: along the grain if it has one there. Each side shows its own part. */
function layer(surface, n, grain, wide) {
  const flat = (v) => add(v, n, -dot(v, n)), lies = grain && length(flat(grain)) > 0.3;
  const along = unit(lies ? flat(grain) : Math.abs(n[1]) > 0.9 ? flat([1, 0, 0]) : cross([0, 1, 0], n)), across = cross(n, along);
  const strip = surface.boards ? pick(surface.boards) : [0, 1], room = (strip[1] - strip[0]) * surface.size;
  const squeeze = surface.boards ? Math.min(1, (room * 0.96) / wide(across)[1]) : 1, [least, span] = wide(across);
  const start = strip[0] * surface.size + between(0, Math.max(0, room - span * squeeze)), down = between(0, surface.size), flip = random() < 0.5 ? -1 : 1;
  return (p) => {
    const a = (start + (dot(p, across) - least) * squeeze) / surface.size, b = (down + flip * dot(p, along)) / surface.size;
    return surface.grain === 'u' ? [b, a] : [a, b];
  };
}

function layersOf(faces, grain, surface) {
  return faces.map(({ n, ring }) => layer(surface, n, grain, (way) => {
    const at = ring.map((p) => dot(p, way)), low = Math.min(...at);
    return [low, Math.max(...at) - low];
  }));
}

/** Nobody covers this. */
const OPEN = null;
/** What is drawn if any of these sides can be seen, or else with whoever covers one of them. */
const together = (...hides) => (hides.includes(OPEN) ? OPEN : { covers: [...new Set(hides.flatMap((hide) => hide.covers))] });

/** With rounded edges, and strips that shut the seams. `hides[f]` is from `covered`. */
function rounded(faces, hides, layers, put, neighbourDrawn) {
  const { edges, corners } = jointsOf(faces);
  let by = ROUND, rings;
  for (let tries = 0; tries < 8 && !rings; tries++) {
    const all = faces.map((face) => inset(face, by));
    if (all.every(Boolean)) rings = all; else by /= 2;
  }
  if (!rings) return plain(faces, hides, layers, put, () => 0);
  const open = (edge) => hides[edge.f] === OPEN && hides[edge.other.f] === OPEN;
  // Worn where both edges at a corner are free, and less so at a seam.
  const looks = faces.map(({ ring }, f) => ring.map((p, i) => {
    if (hides[f]) return DEEP;
    const free = [[p, ring[(i + 1) % ring.length]], [ring.at(i - 1), p]].filter(([a, b]) => open(edges.get(`${key(a)};${key(b)}`)));
    return SEAM + ((EDGE - SEAM) * free.length) / 2;
  }));
  faces.forEach(({ n }, f) => {
    const ring = rings[f], hide = hides[f], worn = inset({ n, ring }, Math.min(WORN, 4 * by));
    const corner = (p, look) => ({ p, n, uv: layers[f](p), look }), rim = ring.map((p, i) => corner(p, looks[f][i]));
    if (!worn || hide) return put(hide, rim);
    const middle = worn.map((p) => corner(p, PLAIN));
    put(hide, middle);
    ring.forEach((_, i) => { const k = (i + 1) % ring.length; put(hide, [rim[i], rim[k], middle[k], middle[i]]); });
  });
  const at = ({ f, i }, uv) => ({ p: rings[f][i], n: faces[f].n, uv: uv(rings[f][i]), look: looks[f][i] });
  for (const edge of edges.values()) {
    const { f, i, a, b, other } = edge, end = (i + 1) % rings[f].length, uv = layers[f];
    if (a < b) put(together(hides[f], hides[other.f]), [at({ f, i: end }, uv), at({ f, i }, uv), at({ f: other.f, i: (other.i + 1) % rings[other.f].length }, uv), at({ f: other.f, i: other.i }, uv)]);
    strip(edge);
  }
  for (const { at: around } of corners.values()) {
    const after = new Map(around.map((one) => [edges.get(`${key(faces[one.f].ring[one.i])};${one.next}`).other.f, one])), ring = [around[0]];
    while (ring.length < around.length) ring.push(after.get(ring.at(-1).f));
    put(together(...ring.map(({ f }) => hides[f])), ring.map((one) => at(one, layers[around[0].f])));
    for (const one of around) shutCorner(one);
  }

  /** Where two seams meet, the edge between them is cut back too. Each stone closes that place itself, as deep as the strips. */
  function shutCorner({ f, i }) {
    const { n, ring } = faces[f], k = (i + ring.length - 1) % ring.length, p = ring[i];
    const beside = [[p, ring[(i + 1) % ring.length]], [ring[k], p]].map(([a, b]) => hides[edges.get(`${key(a)};${key(b)}`).other.f]);
    if (!beside.every((hide) => hide && !hide.ground)) return;
    const deep = add(p, n, -by), three = [deep, add(deep, unit(sub(ring[(i + 1) % ring.length], p)), by + INTO), add(deep, unit(sub(ring[k], p)), by + INTO)];
    shut(f, three, beside);
  }

  /** Looks out of side f, where the rounding of its edge ends, over the seam beside the covered side there. */
  function strip({ f, p, q, a, b, other }) {
    const beside = hides[other.f], { n } = faces[f], out = faces[other.f].n;
    if (!beside || beside.ground || !(ownsSeam(out) || neighbourDrawn(beside))) return;
    const way = unit(sub(q, p)), gaps = [];
    const reach = (corner, sign) => {
      const ends = corners.get(corner).at.map((one) => one.f).filter((g) => g !== f && g !== other.f && dot(faces[g].n, way) * sign > 0.01);
      const shut = ends.map((g) => hides[g]);
      gaps.push(...shut.filter(Boolean));
      return shut.length && shut.every((hide) => hide) ? Math.max(0, ...shut.map((hide) => hide.gap)) + INTO : -by;
    };
    const from = add(add(p, n, -by), way, -reach(a, -1)), to = add(add(q, n, -by), way, reach(b, 1)), wide = beside.gap + INTO;
    // Seen from side f, side f is left of the way from p to q, and the seam is right of it.
    shut(f, [add(from, out, -INTO), add(from, out, wide), add(to, out, wide), add(to, out, -INTO)], [beside, ...gaps]);
  }

  /** What closes the seams beside side f, between it and those that cover `beside`. */
  function shut(f, ring, beside) {
    const { n } = faces[f], uv = layers[f];
    put(hides[f], ring.map((c) => ({ p: c, n, uv: uv(c), look: DARK })), true);
    // Its back shows only out of the hole that is left when what covers the other side is gone, and only if its front is
    // there. A tenth of a millimetre behind, as both at one place would be a matter of luck.
    const back = n.map((c) => -c), { covers } = together(...beside), seen = hides[f] ? covers.filter((cover) => hides[f].covers.includes(cover)) : covers;
    put({ covers: seen }, ring.toReversed().map((c) => ({ p: add(c, n, -1e-4), n: back, uv: uv(c), look: DARK })), true);
  }
}

/** Of two sides that look at each other, the one that closes the seam between them. */
const ownsSeam = (n) => (Math.abs(n[0]) > 1e-3 ? n[0] : Math.abs(n[1]) > 1e-3 ? n[1] : n[2]) > 0;

/** The point moved so that each side there goes out by its share. */
function pushed(p, sides) {
  let move = [0, 0, 0];
  // As many goes as it takes: sides that are square to each other need one.
  for (let i = 0; i < 50; i++) for (const [n, by] of sides) move = add(move, n, by - dot(n, move));
  return add(p, move);
}

/**
 * Without roundings. What is covered goes out by `reach(hide)`, and so shuts the seam. With `lines` each side still has its
 * worn edges, and the dark of its seams.
 */
function plain(faces, hides, layers, put, reach, lines = false) {
  const { edges, corners } = jointsOf(faces), moved = new Map();
  for (const [name, { p, at }] of corners) moved.set(name, at.some(({ f }) => hides[f]) ? pushed(p, at.map(({ f }) => [faces[f].n, hides[f] ? reach(hides[f]) : 0])) : p);
  faces.forEach(({ n, ring }, f) => {
    const outer = ring.map((p) => moved.get(key(p))), corner = (p, look, turned = n) => ({ p, n: turned, uv: layers[f](p), look });
    const next = ring.map((p, i) => edges.get(`${key(p)};${key(ring[(i + 1) % ring.length])}`).other.f), beside = next.map((other) => hides[other]);
    const wide = beside.map((hide) => (hide ? ROUND + reach(hide) : WORN)), tries = lines && !hides[f] ? [1, 0.5, 0.25] : [];
    const inner = tries.reduce((found, part) => found ?? inset({ n, ring: outer }, wide.map((by) => by * part)), null);
    put(hides[f], (inner ?? outer).map((p) => corner(p, PLAIN)));
    if (inner) beside.forEach((hide, i) => {
      // Lit as if it were rounded: a free edge less strongly, as its strip is wider than the rounding.
      const k = (i + 1) % ring.length, look = hide ? DARK : EDGE, turned = unit(add(n, faces[next[i]].n, hide ? 2 : 0.2));
      put(hides[f], [corner(outer[i], look, turned), corner(outer[k], look, turned), corner(inner[k], PLAIN), corner(inner[i], PLAIN)]);
    });
  });
}

// ---- Turned pieces.

/** How many sides keep a circle within `off`. One with too few in its solid is drawn as its solid, so as not to stand out of it. */
function sidesOf(radius, level) {
  const coarse = radius * (1 - Math.cos(Math.PI / 16)) > 0.9 * ELSEWHERE;
  const sides = Math.ceil(Math.PI / Math.acos(Math.max(0, 1 - NARROW[level] / radius)));
  return Math.min(coarse ? 16 : 64, Math.max(level > 1 ? 6 : 8, sides));
}

const ringAt = ({ at, along, right, up }, [distance, radius], sides) => Array.from({ length: radius ? sides : 1 }, (_, i) => {
  const angle = (2 * Math.PI * i) / sides;
  return add(add(add(at, along, distance), right, radius * Math.cos(angle)), up, radius * Math.sin(angle));
});

/** The flat ends, as sides: first the one at the start. */
function endsOf(turned) {
  const { along, profile } = turned, sides = sidesOf(Math.max(...profile.map(([, radius]) => radius)), 0);
  return [[profile[0], along.map((v) => -v)], [profile.at(-1), along]].map(([end, n]) => {
    if (!end[1]) return null;
    const ring = ringAt(turned, end, sides);
    return { n, d: dot(n, ring[0]), ring: dot(cross(sub(ring[1], ring[0]), sub(ring[2], ring[1])), n) > 0 ? ring : ring.toReversed() };
  });
}

function round(turned, ends, level, surface, put) {
  const { at, along, right, up } = turned, turnsLeft = dot(cross(right, up), along) > 0;
  const widest = Math.max(...turned.profile.map(([, radius]) => radius)), sides = sidesOf(widest, level);
  let profile = turned.profile.map(([distance, radius]) => ({ distance, radius, look: PLAIN }));
  // An end that can be seen is rounded, and one that is covered goes on over the seam.
  for (const last of [false, true]) {
    const end = last ? profile.at(-1) : profile[0], next = last ? profile.at(-2) : profile[1], hide = ends[+last], sign = last ? -1 : 1;
    if (!end.radius) continue;
    if (hide) end.distance -= sign * Math.max(0, hide.gap);
    else if (level === 0) {
      const long = Math.abs(next.distance - end.distance), by = Math.min(ROUND, 0.2 * end.radius, 0.2 * long);
      const edge = { distance: end.distance + sign * by, radius: end.radius + ((next.radius - end.radius) * by) / long, look: EDGE };
      const flat = { ...end, radius: end.radius - by, look: EDGE };
      profile = last ? [...profile.slice(0, -1), edge, flat] : [flat, edge, ...profile.slice(1)];
    }
  }
  const steps = profile.slice(1).map((end, i) => unit([end.radius - profile[i].radius, end.distance - profile[i].distance]));
  // Across a step the shade goes on evenly, unless it is a real corner, or the whole side would look bulged.
  const normalAt = (i, step) => {
    const beside = profile[i].look === EDGE ? null : steps[i === step ? i - 1 : i], own = steps[step];
    const [out, ahead] = beside && beside[0] * own[0] + beside[1] * own[1] > 0.7 ? [own[0] + beside[0], own[1] + beside[1]] : own;
    return unit([ahead, -out]);
  };
  const repeats = Math.max(1, Math.round((2 * Math.PI * widest) / surface.size)), shift = [random(), random()];
  const uvAt = (turn, far) => { const a = shift[0] + turn * repeats, b = shift[1] + far / surface.size; return surface.grain === 'u' ? [b, a] : [a, b]; };
  const corner = (i, step, k) => {
    const { distance, radius, look } = profile[i], angle = (2 * Math.PI * (k % sides)) / sides, round = add(right.map((v) => v * Math.cos(angle)), up, Math.sin(angle));
    const [out, ahead] = normalAt(i, step);
    return { p: add(add(at, along, distance), round, radius), n: unit(add(round.map((v) => v * out), along, ahead)), uv: uvAt(k / sides, distance), look };
  };
  const face = (corners) => put(OPEN, turnsLeft ? corners : corners.toReversed());
  for (let step = 0; step + 1 < profile.length; step++) for (let k = 0; k < sides; k++) {
    const four = [corner(step, step, k), corner(step, step, k + 1), corner(step + 1, step, k + 1), corner(step + 1, step, k)];
    face(profile[step].radius ? (profile[step + 1].radius ? four : four.slice(0, 3)) : [four[0], four[2], four[3]]);
  }
  for (const last of [false, true]) {
    const { distance, radius, look } = last ? profile.at(-1) : profile[0], n = along.map((v) => (last ? v : -v));
    if (!radius) continue;
    const ring = ringAt(turned, [distance, radius], sides), start = [random(), random()];
    const cap = ring.map((p) => ({ p, n, uv: [start[0] + dot(sub(p, at), right) / surface.size, start[1] + dot(sub(p, at), up) / surface.size], look }));
    put(ends[+last], turnsLeft === last ? cap : cap.toReversed());
  }
}

// ---- All of it.

/** How wide a shape looks at its widest, across its narrow side: a bolt's head its whole width, a spoke what it is thick. */
function widthOf({ parts }) {
  const points = parts.flatMap((part) => part.points), normals = parts.flatMap((part) => part.normals);
  const wide = (way) => points.reduce((most, p) => Math.max(most, dot(p, way)), -Infinity) - points.reduce((least, p) => Math.min(least, dot(p, way)), Infinity);
  const thin = normals.reduce((best, n) => (wide(n) < wide(best) - 1e-6 ? n : best));
  // Seen along its thinnest way.
  const ways = parts.flatMap((part) => part.edges).map((edge) => cross(thin, edge)).filter((way) => length(way) > 1e-3);
  return Math.min(...ways.map((way) => wide(unit(way))));
}

/** Halves until no part has more than REGION: the region of each piece. */
function regionsOf(bodies) {
  const middles = bodies.map(({ low, high }) => low.map((v, k) => (v + high[k]) / 2)), region = [];
  let count = 0;
  const halve = (numbers) => {
    if (numbers.length <= REGION) { for (const number of numbers) region[number] = count; count++; return; }
    const spans = [0, 1, 2].map((k) => { const at = numbers.map((i) => middles[i][k]); return at.reduce((a, b) => Math.max(a, b)) - at.reduce((a, b) => Math.min(a, b)); });
    const k = spans.indexOf(Math.max(...spans)), sorted = numbers.toSorted((a, b) => middles[a][k] - middles[b][k] || a - b), half = Math.ceil(sorted.length / 2);
    halve(sorted.slice(0, half));
    halve(sorted.slice(half));
  };
  halve(bodies.map((_, i) => i));
  return region;
}

/** Refuses what is drawn of one piece if it isn't closed, is inside out, or isn't where its solid is. `near`: whether to ask the last. */
export function checkDrawn({ p, index }, solid, name, near = true) {
  const wrong = (message) => { throw new CookError(`piece \`${name}\`: ${message}`); };
  const names = new Map(), corner = (i) => p.slice(3 * i, 3 * i + 3), points = [], own = [];
  for (let i = 0; i < p.length / 3; i++) {
    const at = corner(i), called = at.map((v) => Math.round(v * 1e5)).join();
    if (!names.has(called)) { names.set(called, points.length); points.push(at); }
    own.push(names.get(called));
  }
  const edges = new Map();
  let volume = 0;
  for (let t = 0; t < index.length; t += 3) {
    const three = [0, 1, 2].map((k) => own[index[t + k]]), [a, b, c] = three.map((i) => sub(points[i], points[0]));
    volume += dot(a, cross(b, c));
    three.forEach((a, k) => {
      const b = three[(k + 1) % 3], [edge, way] = a < b ? [a * points.length + b, 1] : [b * points.length + a, -1];
      if (a !== b) edges.set(edge, (edges.get(edge) ?? 0) + way);
    });
  }
  if (!(volume > 0) || [...edges.values()].some((sum) => sum !== 0)) wrong('what is drawn is not a closed shape, or is inside out');
  if (!near) return;
  const parts = solid.map(solidOf), far = (part, at) => part.faces.reduce((most, { n, d }) => Math.max(most, dot(n, at) - d), -Infinity);
  let off = 0;
  for (const at of points) {
    const away = parts.map((part) => far(part, at));
    off = Math.max(off, Math.min(...away), -Math.min(...away));
  }
  for (const { faces } of parts) for (const { n, d } of faces) off = Math.max(off, d - points.reduce((most, at) => Math.max(most, dot(n, at)), -Infinity));
  if (off > ELSEWHERE + 1e-6) wrong(`what is drawn isn't where its solid is: it is ${Math.round(off * 1000)} mm off, and at most ${ELSEWHERE * 1000} are allowed`);
}

/**
 * What is drawn of `pieces`, as a glTF `document`. `levels` has the names of the nodes of each level, and `draws` and
 * `triangles` a number for each. `library`: the folder of surfaces. Without `melted` each piece is a node, to compare.
 */
export function draw(pieces, { stands, library, melted = true }) {
  const bodies = pieces.map(bodyOf), close = neighbours(bodies), region = regionsOf(bodies), surfaces = new Map();
  const surfaceOf = (look, name) => {
    if (!surfaces.has(look)) {
      try { surfaces.set(look, readSurface(library, look.split('/')[0])); } catch (error) { throw error instanceof CookError ? new CookError(`piece \`${name}\`: \`look\`: ${error.message}`) : error; }
    }
    return surfaces.get(look);
  };
  const sides = bodies.map(({ parts }) => parts.flatMap((part) => part.faces));
  // A turned piece's own sides are its two ends; the rest of it can't be covered.
  const faces = pieces.map(({ turned }, i) => (turned ? endsOf(turned) : bodies[i].parts.map((part) => part.faces)));
  const hide = (face, i) => face && covered(face, close[i].map((k) => [k, sides[k]]), stands);
  const hides = faces.map((all, i) => all.map((one) => (Array.isArray(one) ? one.map((face) => hide(face, i)) : hide(one, i))));
  const hidden = new Set(hides.flatMap((all, i) => all.flatMap((one, part) => (Array.isArray(one) ? one.flatMap((hide, f) => (hide ? [faces[i][part][f]] : [])) : []))));
  /** Whether one of the sides that cover a side is drawn itself. */
  const drawn = ({ by }) => by.some((side) => !hidden.has(side));

  const nodes = NARROW.map(() => new Map()), triangles = NARROW.map(() => 0), trims = pieces.map(({ trim = [] }) => trim.map(bodyOf));
  const nodeOf = (level, look, number, under) => {
    const where = `${look}|${String(region[number]).padStart(6, '0')}|${melted ? '' : String(number).padStart(6, '0')}|${under ? 1 : 0}`;
    if (!nodes[level].has(where)) nodes[level].set(where, { look, number, under, p: [], n: [], uv: [], look2: [], index: [] });
    return nodes[level].get(where);
  };
  const store = (node, corners, first, second) => {
    // Flat shapes that go on into each other share corners, within a piece.
    if (node.last !== first) Object.assign(node, { last: first, known: new Map() });
    const at = corners.map(({ p, n, uv, look }) => {
      const same = [...p, ...n, ...uv, second ?? look].join();
      if (!node.known.has(same)) { node.known.set(same, node.p.length / 3); node.p.push(...p); node.n.push(...n); node.uv.push(...uv); node.look2.push(first, second ?? look); }
      return node.known.get(same);
    });
    for (let i = 2; i < at.length; i++) node.index.push(at[0], at[i - 1], at[i]);
  };
  /** Takes flat shapes of one piece at one level: into its node, or under each piece that covers them. `mesh` gets all but strips. */
  const putter = (level, look, number, mesh) => (hide, corners, strip) => {
    if (mesh && !strip) {
      const start = mesh.p.length / 3;
      for (const { p } of corners) mesh.p.push(...p);
      for (let i = 2; i < corners.length; i++) mesh.index.push(start, start + i - 1, start + i);
    }
    if (hide) for (const cover of hide.covers) store(nodeOf(level, look, number, true), corners, shuffled(number), shuffled(cover));
    else { store(nodeOf(level, look, number, false), corners, shuffled(number)); triangles[level] += corners.length - 2; }
  };

  pieces.forEach((piece, number) => {
    const { name, look, grain, turned, trim = [] } = piece, surface = surfaceOf(look, name);
    for (const level of NARROW.keys()) {
      const mesh = { p: [], index: [] }, put = putter(level, look, number, mesh);
      restart(name);
      if (turned) round(turned, hides[number], level, surface, put);
      else faces[number].forEach((part, k) => {
        const layers = layersOf(part, grain, surface), own = hides[number][k];
        if (level === 0) rounded(part, own, layers, put, drawn);
        else plain(part, own, layers, put, (hide) => (hide.ground ? 0 : drawn(hide) ? hide.gap : Math.max(0, hide.gap) / 2 + 0.00025), level === 1);
      });
      checkDrawn(mesh, piece.solid, name, level < 2);
      trim.forEach((one, k) => {
        if (level && widthOf(trims[number][k]) < NARROW[level]) return;
        const { parts } = trims[number][k], from = surfaceOf(one.look, name), into = putter(level, one.look, number);
        restart(`${name} ${k}`);
        if (one.turned) round(one.turned, [OPEN, OPEN], level, from, into);
        else for (const { faces: each } of parts) (level ? plain : rounded)(each, each.map(() => OPEN), layersOf(each, one.grain, from), into, () => 0, level === 1);
      });
    }
  });

  // A level that saves less than a tenth isn't worth its room.
  const levels = [0];
  for (let level = 1; level < NARROW.length; level++) if (triangles[level] <= 0.9 * triangles[levels.at(-1)]) levels.push(level);
  const document = new Document(), buffer = document.createBuffer(), scene = document.createScene('pieces'), names = [], taken = new Map();
  const accessor = (type, array) => document.createAccessor().setType(type).setArray(array).setBuffer(buffer);
  for (const [at, level] of levels.entries()) {
    names.push([]);
    for (const [, { look, number, under, p, n, uv, look2, index }] of [...nodes[level]].sort(([a], [b]) => (a < b ? -1 : 1))) {
      const name = `${look.replaceAll('/', '_')}_${region[number]}${melted ? '' : `_${number}`}${under ? '_hidden' : ''}_LOD${at}`;
      if (taken.has(name)) throw new CookError(`the looks \`${taken.get(name)}\` and \`${look}\` would have parts of the same name; rename one`);
      taken.set(name, look);
      const primitive = document.createPrimitive().setMaterial(materialOf(document, `surface:${look}`)).setIndices(accessor('SCALAR', new Uint32Array(index)))
        .setAttribute('POSITION', accessor('VEC3', new Float32Array(p))).setAttribute('NORMAL', accessor('VEC3', new Float32Array(n)))
        .setAttribute('TEXCOORD_0', accessor('VEC2', new Float32Array(uv))).setAttribute('TEXCOORD_1', accessor('VEC2', new Float32Array(look2)));
      scene.addChild(document.createNode(name).setMesh(document.createMesh(name).addPrimitive(primitive)));
      if (!under) names[at].push(name);
    }
  }
  const all = [...bodies, ...trims.flat()], reach = (pick, side) => [0, 1, 2].map((k) => all.reduce((best, body) => pick(best, body[side][k]), all[0][side][k]));
  const across = length(sub(reach(Math.max, 'high'), reach(Math.min, 'low')));
  const heights = [...levels.slice(1).map((level) => Math.min(20, (DOTS * across) / (LINES * NARROW[level]))), 0];
  return { document, levels: names, draws: names.map((list) => list.length), triangles: levels.map((level) => triangles[level]), heights };
}
