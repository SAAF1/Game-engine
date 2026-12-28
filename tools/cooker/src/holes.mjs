// Finds where water gets through the sides of a ship: gun ports, which are gaps in her drawn planks, and scuppers at
// the edge of her deck, which are too small to be drawn. Hatches need nothing here: the decks of her collision shape
// have them. Everything is in engine axes: bow -Z, starboard +X, up +Y.
import { Raster } from './ship.mjs';

/** How finely the sides are looked at, along and up, metres. */
const ALONG = 0.1, UP = 0.05;
/** Planks are at most so far inside and outside of the hull's widest place, and a hole reaches as far, metres. */
const PLANKS = [0.7, 0.5];
/** Smaller gaps than this are seams and cracks, metres. */
const LEAST = 0.2;
/** A rail as wide as this has no planks to look for, metres below her top. */
const RAIL = 0.1;
/** Metres from scupper to scupper, over this part of her length. Bow and stern are closed. */
const APART = 2.4, PART = 0.8;
/** Half its width, and from where to where above the deck it is. One layer of cells of 20 cm always has its middle there. */
const SCUPPER = { half: 0.2, from: 0.04, to: 0.24 };
/** How far inside of her side the deck's edge is looked for, metres. The lowest counts, or a gun would be deck. */
const EDGE = [0.4, 0.55, 0.7, 0.85, 1];

const facesUp = ([a, b, c]) => {
  const u = b.map((v, i) => v - a[i]), v = c.map((w, i) => w - a[i]);
  const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  return n[1] > 0.7 * Math.hypot(...n);
};

/** `edge(z, side)` is how high the lowest deck above `water` lies at her side, or NaN. */
function deckEdges(triangles, form, water) {
  const [z0, z1] = form.ends, half = Math.max(...form.stations.flatMap((s) => s.widths));
  const seen = new Raster([z0, z1, ALONG], [-half, half, UP]), tops = form.stations.map((s) => form.top(s));
  const topAt = (z) => tops[Math.max(0, Math.min(tops.length - 1, Math.round((z - z0) / form.step)))];
  for (const t of triangles) {
    if (!facesUp(t)) continue;
    seen.cover(...t.map(([x, y, z]) => [z, x, y]), (at, y) => {
      const z = z0 + Math.floor(at / seen.nv) * ALONG;
      // What lies near her top is a rail.
      if (y > water && y < topAt(z) - 0.35 && y > seen.data[at]) seen.data[at] = y;
    });
  }
  return (z, side) => {
    const i = Math.max(0, Math.min(seen.nu - 1, Math.round((z - z0) / ALONG))), wide = form.width(z, topAt(z) - 0.5);
    const found = EDGE.map((inside) => seen.data[i * seen.nv + Math.round((side * (wide - inside) + half) / UP)]).filter(Number.isFinite);
    return found.length ? Math.min(...found) : NaN;
  };
}

/** A box through one side of her, from `low` to `high` as [z, y]. */
function through(form, side, low, high) {
  const at = [0, 0.5, 1].flatMap((i) => [0, 0.5, 1].map((j) => form.width(low[0] + (high[0] - low[0]) * i, low[1] + (high[1] - low[1]) * j))).filter((w) => w > 0);
  const [from, to] = [Math.max(0, Math.min(...at) - PLANKS[0]), Math.max(...at) + PLANKS[1]];
  return { middle: [(side * (from + to)) / 2, (low[1] + high[1]) / 2, (low[0] + high[0]) / 2], half: [(to - from) / 2, (high[1] - low[1]) / 2, (high[0] - low[0]) / 2] };
}

/** The gaps in the planks of one side, between deck and rail. */
function ports(triangles, form, side, edge) {
  const [z0, z1] = form.ends, y1 = Math.max(...form.stations.map((s) => form.top(s)));
  const seen = new Raster([z0 + ALONG / 2, z1, ALONG], [form.y0, y1, UP]), closed = new Uint8Array(seen.nu * seen.nv);
  const place = (at) => [seen.u0 + Math.floor(at / seen.nv) * ALONG, seen.v0 + (at % seen.nv) * UP];
  for (const t of triangles) seen.cover(...t.map(([x, y, z]) => [z, y, x * side]), (at, x) => {
    if (closed[at] || x <= 0) return;
    const off = x - form.width(...place(at));
    if (-PLANKS[0] < off && off < PLANKS[1]) closed[at] = 1;
  });
  const bounds = Array.from({ length: seen.nu }, (_, i) => {
    const z = seen.u0 + i * ALONG, station = form.stations[Math.min(form.stations.length - 1, Math.round((z - z0) / form.step))];
    return [edge(z, side) + 0.05, form.top(station) - RAIL];
  });
  const open = (at) => { const y = place(at)[1], [low, high] = bounds[Math.floor(at / seen.nv)]; return !closed[at] && y > low && y < high; };
  const found = [], done = new Uint8Array(closed.length);
  for (let start = 0; start < closed.length; start++) {
    if (done[start] || !open(start)) continue;
    const todo = [start], low = [Infinity, Infinity], high = [-Infinity, -Infinity];
    done[start] = 1;
    while (todo.length) {
      const at = todo.pop(), row = at % seen.nv;
      place(at).forEach((v, k) => { const reach = [ALONG, UP][k] / 2; low[k] = Math.min(low[k], v - reach); high[k] = Math.max(high[k], v + reach); });
      for (const [next, is] of [[at - 1, row > 0], [at + 1, row + 1 < seen.nv], [at - seen.nv, at >= seen.nv], [at + seen.nv, at + seen.nv < closed.length]]) {
        if (is && !done[next] && open(next)) { done[next] = 1; todo.push(next); }
      }
    }
    if (high[0] - low[0] > LEAST && high[1] - low[1] > LEAST) found.push(through(form, side, low, high));
  }
  return found;
}

/** `parts` are the drawn nodes, `form` the outside of the hull, `water` how high the sea stands when she floats at rest. */
export function findHoles(parts, form, water) {
  const triangles = parts.flatMap((p) => p.triangles), edge = deckEdges(triangles, form, water), [z0, z1] = form.ends;
  const count = Math.floor((PART * (z1 - z0)) / APART);
  return [1, -1].flatMap((side) => {
    const scuppers = Array.from({ length: count }, (_, i) => (z0 + z1) / 2 + (i - (count - 1) / 2) * APART).flatMap((z) => {
      const deck = edge(z, side);
      return Number.isNaN(deck) ? [] : [through(form, side, [z - SCUPPER.half, deck + SCUPPER.from], [z + SCUPPER.half, deck + SCUPPER.to])];
    });
    return [...ports(triangles, form, side, edge), ...scuppers];
  });
}
