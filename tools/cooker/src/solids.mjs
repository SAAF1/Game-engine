// Solids without dents, as the pieces of a model are made of: where two of them face each other, how much they share,
// and whether a line meets one. Used by fastenings.mjs and checks.mjs.
import { add, cross, dot, sub, unit } from './detail.mjs';

/** Room for rounding, in metres. */
const NEAR = 1e-6;
/** The cosine of half a degree: closer than that, a side counts as square to a direction. */
const FLAT = 0.99996;
/** A space thinner than this has room for nothing, in metres. */
const THIN = 1e-4;
const length = (v) => Math.hypot(...v);

/** The point that a turn, as [x, y, z, w], brings `p` to. */
function turnedBy([x, y, z, w], p) {
  const t = cross([x, y, z], p).map((v) => 2 * v);
  return add(add(p, t, w), cross([x, y, z], t));
}

/** The corners of a flat face, in order round `n`. */
function ringRound(points, n) {
  const middle = points.reduce((sum, p) => add(sum, p), [0, 0, 0]).map((v) => v / points.length);
  const right = unit(sub(points[0], middle)), up = cross(n, right);
  const angle = (p) => Math.atan2(dot(sub(p, middle), up), dot(sub(p, middle), right));
  return points.map((p) => [angle(p), p]).sort((a, b) => a[0] - b[0]).map(([, p]) => p);
}

/** Each flat face round a cloud of corners: every three of them that have all others on one side. */
function facesRound(points) {
  const faces = [], known = [];
  for (let i = 0; i < points.length; i++) for (let j = i + 1; j < points.length; j++) for (let k = j + 1; k < points.length; k++) {
    // This runs for every three corners, and most are left after a few others, so it makes as few lists as it can.
    const [a, b, c] = [points[i], points[j], points[k]];
    const ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2], vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
    const x = uy * vz - uz * vy, y = uz * vx - ux * vz, z = ux * vy - uy * vx, long = Math.sqrt(x * x + y * y + z * z);
    if (long <= 1e-6 * Math.sqrt((ux * ux + uy * uy + uz * uz) * (vx * vx + vy * vy + vz * vz))) continue;
    const room = NEAR * long;
    let below = false, above = false;
    for (let at = 0; at < points.length && !(below && above); at++) {
      const p = points[at], off = x * (p[0] - a[0]) + y * (p[1] - a[1]) + z * (p[2] - a[2]);
      if (off < -room) below = true; else if (off > room) above = true;
    }
    if (below && above || known.some((face) => face.has(i) && face.has(j) && face.has(k))) continue;
    let n = [x / long, y / long, z / long];
    if (above) n = n.map((c) => -c);
    const on = points.flatMap((p, at) => (Math.abs(dot(n, sub(p, points[i]))) <= NEAR ? [at] : []));
    known.push(new Set(on));
    faces.push({ n, d: dot(n, points[i]), ring: ringRound(on.map((at) => points[at]), n) });
  }
  return faces;
}

/** Directions without their doubles; a direction and its opposite are the same. */
function different(ways) {
  const kept = [];
  for (const way of ways) if (!kept.some((other) => Math.abs(dot(way, other)) > 1 - 1e-9)) kept.push(way);
  return kept;
}

/** A box or hull of a piece, with all that is asked below: corners, faces that look outward, edges, and its reach. */
export function solidOf({ box, hull }) {
  let points = hull, faces;
  if (box) {
    const axes = [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map((axis) => turnedBy(box.turn, axis));
    const corner = (...signs) => signs.reduce((p, sign, k) => add(p, axes[k], sign * box.half[k]), box.at);
    points = [-1, 1].flatMap((x) => [-1, 1].flatMap((y) => [-1, 1].map((z) => corner(x, y, z))));
    faces = axes.flatMap((axis, k) => [-1, 1].map((sign) => {
      const ring = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => { const at = [a, b]; at.splice(k, 0, sign); return corner(...at); });
      const n = axis.map((c) => c * sign);
      return { n, d: dot(n, ring[0]), ring: ringRound(ring, n) };
    }));
  } else faces = facesRound(hull);
  const on = (pick) => [0, 1, 2].map((k) => points.reduce((best, p) => pick(best, p[k]), points[0][k]));
  const low = on(Math.min), high = on(Math.max);
  const edges = different(faces.flatMap(({ ring }) => ring.map((p, i) => unit(sub(ring[(i + 1) % ring.length], p)))));
  return { points, faces, edges, normals: different(faces.map((face) => face.n)), low, high };
}

/** Everything below y = 0, as wide as it has to be. */
export const groundUnder = (low, high) => solidOf({ box: { at: [(low[0] + high[0]) / 2, -500, (low[2] + high[2]) / 2], half: [high[0] - low[0] + 1, 500, high[2] - low[2] + 1], turn: [0, 0, 0, 1] } });

/** From `a` to `b` along `n`: how far apart they are, or below 0 how deep in each other. Turns `n` so that it points from a to b. */
function alongWay(a, b, n) {
  let [aLow, aHigh, bLow, bHigh] = [Infinity, -Infinity, Infinity, -Infinity];
  for (const p of a.points) { const at = dot(p, n); aLow = Math.min(aLow, at); aHigh = Math.max(aHigh, at); }
  for (const p of b.points) { const at = dot(p, n); bLow = Math.min(bLow, at); bHigh = Math.max(bHigh, at); }
  return bLow - aHigh >= aLow - bHigh ? { n, apart: bLow - aHigh } : { n: n.map((c) => -c), apart: aLow - bHigh };
}

/** The direction in which two solids are furthest apart, or least deep in each other. */
function between(a, b) {
  let best = null;
  const look = (n, more) => {
    const way = alongWay(a, b, n);
    if (!best || way.apart > best.apart + more) best = way;
  };
  for (const n of [...a.normals, ...b.normals]) look(n, 1e-9);
  // Two edges that cross and at least touch. Only where no face says already that they are apart as far.
  for (const u of a.edges) for (const v of b.edges) {
    const n = cross(u, v);
    if (length(n) < 1e-6) continue;
    const way = alongWay(a, b, unit(n));
    if (way.apart > Math.max(-NEAR, best.apart + NEAR)) best = way;
  }
  return best;
}

/** What is left of a flat outline where a·x + b·y <= c. */
function cut(outline, a, b, c) {
  const kept = [];
  outline.forEach((p, i) => {
    const q = outline[(i + 1) % outline.length], here = a * p[0] + b * p[1] - c, there = a * q[0] + b * q[1] - c;
    if (here <= 0) kept.push(p);
    if (here < 0 !== there < 0 && here !== there) { const k = here / (here - there); kept.push([p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k]); }
  });
  return kept;
}

/** The outline round flat points, against the clock. */
function outlineOf(points) {
  const sorted = points.toSorted((p, q) => (Math.abs(p[0] - q[0]) > 1e-9 ? p[0] - q[0] : p[1] - q[1]));
  const half = (list) => {
    const line = [];
    for (const p of list) {
      while (line.length > 1) {
        const [a, b] = line.slice(-2);
        if ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 1e-12) break;
        line.pop();
      }
      line.push(p);
    }
    return line.slice(0, -1);
  };
  return [...half(sorted), ...half(sorted.toReversed())];
}

/** Outlines in space, seen on the plane square to `n`. */
function onPlane(n, ...rings) {
  const right = unit(cross(Math.abs(n[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0], n)), up = cross(n, right), origin = rings[0][0];
  const flat = (p) => { const from = sub(p, origin); return [dot(from, right), dot(from, up)]; };
  return { rings: rings.map((ring) => ring.map(flat)), back: ([x, y]) => add(add(origin, right, x), up, y) };
}
const areaOf = (outline) => Math.abs(outline.reduce((sum, p, i) => { const q = outline[(i + 1) % outline.length]; return sum + p[0] * q[1] - q[0] * p[1]; }, 0)) / 2;
/** Each edge of an outline as [a, b, c], with a·x + b·y <= c inside, `more` metres further out. */
const edgesOf = (outline, more = 0) => outlineOf(outline).map((p, i, all) => {
  const q = all[(i + 1) % all.length], a = q[1] - p[1], b = p[0] - q[0], long = Math.hypot(a, b);
  return [a / long, b / long, (a * p[0] + b * p[1]) / long + more];
});

/** m2 that two flat outlines share, seen along `n`. */
export function overlap(one, other, n) {
  const { rings: [a, b] } = onPlane(n, one, other);
  return areaOf(edgesOf(b).reduce((left, edge) => cut(left, ...edge), a));
}

/** What is left of a flat outline, in parts, without what `over`, `more` metres larger all round, covers of it. */
function minus(outline, over, more = 0) {
  const left = [];
  let rest = outline;
  for (const [a, b, c] of edgesOf(over, more)) {
    left.push(cut(rest, -a, -b, -c));
    rest = cut(rest, a, b, c);
  }
  // Less than a square millimetre is rounding.
  return areaOf(rest) > 1e-6 ? left.filter((part) => areaOf(part) > 1e-6) : [outline];
}

/** What is left of flat outlines without what `other`, `more` metres larger all round, covers of them along `n`. */
export function without(outlines, other, n, more) {
  return outlines.flatMap((outline) => {
    const { rings: [whole, over], back } = onPlane(n, outline, other);
    return minus(whole, over, more).map((part) => part.map(back));
  });
}

/** The part of a solid from `low` to `high` along `n`, as the points round it. None if it only reaches in by rounding. */
function slice({ points, faces }, n, low, high) {
  const at = points.map((p) => dot(p, n));
  if (Math.max(...at) <= low || Math.min(...at) >= high) return [];
  const found = points.filter((_, i) => at[i] >= low && at[i] <= high);
  for (const { ring } of faces) ring.forEach((p, i) => {
    const q = ring[(i + 1) % ring.length], here = dot(p, n), there = dot(q, n);
    for (const level of [low, high]) if (here < level !== there < level) found.push(add(p, sub(q, p), (level - here) / (there - here)));
  });
  return found;
}

/**
 * The face where two solids are at most `reach` apart: { apart, toward: out of a into b, area, at: its middle, half-way
 * between them }, or null. `way`: the direction to look in, if it is known. `others`: solids that may lie between the two.
 * Where one does, they don't face each other.
 */
export function facing(a, b, reach, way, others = []) {
  if ([0, 1, 2].some((k) => a.low[k] - b.high[k] > reach + NEAR || b.low[k] - a.high[k] > reach + NEAR)) return null;
  const { n, apart } = way ? alongWay(a, b, way) : between(a, b);
  if (apart > reach + NEAR) return null;
  const right = unit(cross(Math.abs(n[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0], n)), up = cross(n, right);
  // Measured from a corner nearby, as numbers stay exact so.
  const origin = a.points[0], flat = (p) => { const from = sub(p, origin); return [dot(from, right), dot(from, up)]; };
  let outline = outlineOf(a.points.map(flat));
  const other = outlineOf(b.points.map(flat));
  other.forEach((p, i) => {
    const q = other[(i + 1) % other.length], a = q[1] - p[1], b = p[0] - q[0];
    outline = cut(outline, a, b, a * p[0] + b * p[1]);
  });
  // The side of a that looks at b, and the other way round, as heights over the plane: h = c - a·x - b·y.
  const heights = (solid, sign) => solid.faces.flatMap(({ n: out, d }) => {
    const steep = dot(out, n);
    return steep * sign > 1e-4 ? [[dot(out, right) / steep, dot(out, up) / steep, (d - dot(out, origin)) / steep, Math.abs(steep) > FLAT]] : [];
  });
  const tops = heights(a, 1), bottoms = heights(b, -1);
  // Where a flat side lies on another, what leans away beside it doesn't bear, however close it is.
  const lies = [tops, bottoms].every((side) => side.some((height) => height[3]));
  for (const [ax, ay, ac, aFlat] of tops) for (const [bx, by, bc, bFlat] of bottoms) {
    if (!outline.length) return null;
    const x = ax - bx, y = ay - by, c = (lies && !(aFlat && bFlat) ? Math.max(0, apart) : reach) + NEAR + ac - bc;
    if (Math.hypot(x, y) < 1e-9) { if (c < 0) return null; } else outline = cut(outline, x, y, c);
  }
  const at = ([a, b, c], [x, y]) => c - a * x - b * y, above = (p) => Math.min(...tops.map((top) => at(top, p))), below = (p) => Math.max(...bottoms.map((bottom) => at(bottom, p)));
  let parts = [outline];
  if (others.length && outline.length) {
    const from = dot(origin, n), low = from + Math.min(...outline.map(above)) + THIN / 2, high = from + Math.max(...outline.map(below)) - THIN / 2;
    if (low < high) for (const other of others) {
      const over = slice(other, n, low, high);
      if (over.length > 2) parts = parts.flatMap((part) => minus(part, over.map(flat)));
    }
  }
  let twice = 0, middle = [0, 0];
  for (const part of parts) part.forEach((p, i) => {
    const q = part[(i + 1) % part.length], piece = p[0] * q[1] - q[0] * p[1];
    twice += piece;
    middle = add(middle, add(p, q), piece / 3);
  });
  if (!(twice > 1e-12)) return null;
  const [x, y] = middle.map((v) => v / twice), height = (above([x, y]) + below([x, y])) / 2;
  return { apart, toward: n, area: twice / 2, at: add(add(add(origin, right, x), up, y), n, height), ...(parts[0] !== outline && { filled: true }) };
}

/** m3 inside faces that close round something. */
function volumeIn(faces) {
  const from = faces[0]?.ring[0];
  let six = 0;
  for (const { ring } of faces) for (let i = 2; i < ring.length; i++) six += dot(sub(ring[0], from), cross(sub(ring[i - 1], from), sub(ring[i], from)));
  return six / 6;
}
export const volumeOf = (solid) => volumeIn(solid.faces);

/** m3 that two solids share. */
export function shared(a, b) {
  if ([0, 1, 2].some((k) => a.low[k] >= b.high[k] || b.low[k] >= a.high[k])) return 0;
  let faces = a.faces;
  for (const { n, d } of b.faces) {
    const rim = [], left = [];
    for (const face of faces) {
      const ring = [];
      face.ring.forEach((p, i) => {
        const q = face.ring[(i + 1) % face.ring.length], here = dot(n, p) - d, there = dot(n, q) - d;
        if (here <= 0) ring.push(p);
        if (here < 0 && there > 0 || here > 0 && there < 0) { const on = add(p, sub(q, p), here / (here - there)); ring.push(on); rim.push(on); }
        else if (here === 0) rim.push(p);
      });
      if (ring.length > 2) left.push({ n: face.n, ring });
    }
    // A face that lies in this plane already closes it.
    if (rim.length > 2 && !left.some((face) => dot(face.n, n) > 1 - 1e-9 && Math.abs(dot(n, face.ring[0]) - d) < 1e-9)) left.push({ n, ring: ringRound(rim, n) });
    if (left.length < 4) return 0;
    faces = left;
  }
  return Math.max(0, volumeIn(faces));
}

/** How far along `way` from `from` a line goes into a solid that is `more` thicker all round, or null. 0 if it begins inside. */
export function met({ faces }, from, way, more) {
  let enter = 0, leave = Infinity;
  for (const { n, d } of faces) {
    const speed = dot(n, way), off = d + more - dot(n, from);
    if (Math.abs(speed) < 1e-12) { if (off < 0) return null; continue; }
    const at = off / speed;
    if (speed < 0) enter = Math.max(enter, at); else leave = Math.min(leave, at);
    if (enter > leave) return null;
  }
  return enter;
}
