// How a stick that bends is drawn: as one piece that runs on, not as the stretches that it collides with. README.md, "Bent sticks".
import { add, between, cross, dot, sub, unit } from './detail.mjs';

const length = (v) => Math.hypot(...v), mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t), next = (k) => (k + 1) % 4;

/** The way a side looks between two cuts. Side k goes from corner k to the one after it. */
const looksTo = (one, two, k) => unit(cross(sub(two[next(k)], one[k]), sub(two[k], one[next(k)])));

/** The sides of each stretch, four to a stretch, then the two ends. */
export function sidesOfStrip(rings) {
  const side = (ring, n) => ({ n, d: dot(n, ring.reduce((sum, p) => add(sum, p, 1 / 4), [0, 0, 0])), ring });
  const all = rings.slice(1).flatMap((two, s) => [0, 1, 2, 3].map((k) => side([rings[s][k], rings[s][next(k)], two[next(k)], two[k]], looksTo(rings[s], two, k))));
  const end = (ring) => side(ring, unit(cross(sub(ring[2], ring[0]), sub(ring[3], ring[1]))));
  return [...all, end(rings[0].toReversed()), end(rings.at(-1))];
}

/** The numbers of the cuts that are needed, if no corner may be off by more than `off` without the others. */
function needed(rings, off) {
  const keep = new Set([0, rings.length - 1]), far = [0];
  rings.slice(1).forEach((ring, i) => far.push(far[i] + length(sub(middle(ring), middle(rings[i])))));
  const halve = (from, to) => {
    let worst = off, at = 0;
    for (let i = from + 1; i < to; i++) for (let k = 0; k < 4; k++) {
      const away = length(sub(rings[i][k], mix(rings[from][k], rings[to][k], (far[i] - far[from]) / (far[to] - far[from]))));
      if (away > worst) [worst, at] = [away, i];
    }
    if (at) { keep.add(at); halve(from, at); halve(at, to); }
  };
  halve(0, rings.length - 1);
  return [...keep].sort((a, b) => a - b);
}
const middle = (ring) => ring.reduce((sum, p) => add(sum, p, 1 / 4), [0, 0, 0]);

/**
 * Puts all of a strip. `hides`: who covers each of `sidesOfStrip`, `reach(hide)` how far a covered side goes out to shut its seam,
 * `off` how far corners may be from their place, `round` how far edges are rounded and `worn` how far wear goes in, 0 for none.
 */
export function strip(rings, hides, surface, put, { together, reach, off, round, worn, looks: { PLAIN, EDGE, SEAM, DEEP } }) {
  const kept = needed(rings, off), cuts = kept.map((i) => rings[i]), stretches = cuts.length - 1, ends = hides.slice(-2);
  const hide = Array.from({ length: stretches }, (_, s) => [0, 1, 2, 3].map((k) => together(...Array.from({ length: kept[s + 1] - kept[s] }, (_, i) => hides[4 * (kept[s] + i) + k]))));
  /** How far side k goes out at a cut: as far as either stretch there needs. Two that were straightened apart still meet. */
  const outAt = (i, k) => Math.max(0, ...[i - 1, i].map((s) => (hide[s]?.[k] ? Math.max(...sources(s, k).map((one) => (one ? reach(one) : 0))) + (kept.length < rings.length ? off : 0) : 0)));
  const sources = (s, k) => Array.from({ length: kept[s + 1] - kept[s] }, (_, i) => hides[4 * (kept[s] + i) + k]);
  const normal = Array.from({ length: stretches }, (_, s) => [0, 1, 2, 3].map((k) => looksTo(cuts[s], cuts[s + 1], k)));
  const turned = cuts.map((_, i) => [0, 1, 2, 3].map((k) => unit(add((normal[i - 1] ?? normal[i])[k], (normal[i] ?? normal[i - 1])[k]))));
  const far = [0];
  cuts.slice(1).forEach((ring, i) => far.push(far[i] + length(sub(middle(ring), middle(cuts[i])))));

  // Where the cuts that are drawn lie: [cut, far along, whether it is an end that shows].
  const thin = Math.min(...cuts.flatMap((ring) => [0, 1].map((k) => length(sub(ring[k + 1], ring[k]))))), by = Math.min(round, thin / 4);
  const at = cuts.map((corners, i) => ({ corners: corners.map((p, k) => {
    const before = (k + 3) % 4;
    return add(add(p, turned[i][k], outAt(i, k)), turned[i][before], outAt(i, before));
  }), normals: turned[i], far: far[i], edge: false, s: i, seam: [0, 1, 2, 3].map((k) => outAt(i, k) > 0 || Boolean(hide[i - 1]?.[k] ?? hide[i]?.[k])) }));
  const between2 = (a, b, t, edge) => ({ corners: a.corners.map((p, k) => mix(p, b.corners[k], t)), normals: a.normals.map((n, k) => unit(mix(n, b.normals[k], t))), far: a.far + (b.far - a.far) * t, edge, s: a.s, seam: a.seam.map((one, k) => one || b.seam[k]) });
  const all = [...at], tips = [at[0].corners, at.at(-1).corners].map((corners) => corners);
  const startLong = far[1], endLong = far.at(-1) - far.at(-2);
  const open = ends.map((end) => !end);
  // An end that shows is rounded and worn like the other edges; one that is covered goes on over its seam.
  const tipOf = (last) => {
    const tip = last ? at.at(-1) : at[0], beside = last ? at.at(-2) : at[1], long = last ? endLong : startLong, span = (d) => Math.min(0.2, d / long);
    if (!open[+last]) {
      const out = reach(ends[+last]) / long;
      return [{ ...tip, corners: tip.corners.map((p, k) => mix(p, beside.corners[k], -out)), far: tip.far + (last ? 1 : -1) * out * long }];
    }
    const s = last ? stretches - 1 : 0;
    return [...(by || worn ? [{ ...between2(tip, beside, by ? span(by) : 0, true), s }] : [tip]), ...(worn ? [{ ...between2(tip, beside, span(by + worn), false), s }] : [])];
  };
  all.splice(0, 1, ...tipOf(false));
  all.splice(-1, 1, ...tipOf(true).toReversed());

  // Each side in each cut: its corners, and between them where its wear ends.
  const showing = [0, 1, 2, 3].map((k) => hide.some((one) => !one[k]));
  const rows = all.map(({ corners, normals, edge, seam, far }) => [0, 1, 2, 3].map((k) => {
    const [a, b] = [corners[k], corners[next(k)]], long = length(sub(b, a)), before = (k + 3) % 4, way = unit(sub(b, a));
    const spots = worn && showing[k] ? [by, by + Math.min(worn, long * 0.3 - by / 2), long - by - Math.min(worn, long * 0.3 - by / 2), long - by] : [by, long - by];
    const edgeLook = (other) => (seam[other] ? SEAM : EDGE), rim = [edgeLook(before), ...(spots.length > 2 ? [edge ? EDGE : PLAIN, edge ? EDGE : PLAIN] : []), edgeLook(next(k))];
    return spots.map((spot, i) => ({ p: add(a, way, spot), n: normals[k], across: spot - long / 2, far, look: worn ? rim[i] : PLAIN }));
  }));
  // The scan lies along the whole strip and bends with it. Each side shows its own part.
  const lies = [0, 1, 2, 3].map((k) => {
    const wide = Math.max(...cuts.map((ring) => length(sub(ring[next(k)], ring[k]))));
    return { wide, start: between(0, surface.size), down: between(0, surface.size), flip: between(0, 1) < 0.5 ? -1 : 1, ...boardOf(surface, wide) };
  });
  const uv = (k, across, along) => {
    const { wide, flip, down, left, squeeze } = lies[k], a = (left + (across + wide / 2) * squeeze) / surface.size, b = (down + flip * along) / surface.size;
    return surface.grain === 'u' ? [b, a] : [a, b];
  };
  const corner = ({ p, n, across, far, look }, k, covered) => ({ p, n, uv: uv(k, across, far), look: covered && worn ? DEEP : look });
  for (let i = 0; i + 1 < all.length; i++) {
    const own = hide[Math.min(all[i].s, stretches - 1)];
    for (let k = 0; k < 4; k++) {
      const [one, two] = [rows[i][k], rows[i + 1][k]];
      for (let j = 0; j + 1 < one.length; j++) put(own[k], [one[j], one[j + 1], two[j + 1], two[j]].map((c) => corner(c, k, own[k])));
      if (by) {
        // The rounded edge between this side and the one after it, which goes on a little over this side's scan.
        const after = next(k), edge = [one.at(-1), rows[i][after][0], rows[i + 1][after][0], two.at(-1)];
        put(together(own[k], own[after]), edge.map((c, at) => ({ ...corner(c, k), uv: uv(k, (at < 2 ? one : two).at(-1).across + (at % 3 ? by : 0), c.far) })));
      }
    }
  }
  for (const last of [false, true]) {
    const ring = last ? rows.at(-1) : rows[0], covered = ends[+last], n = sidesOfStrip(rings).at(last ? -1 : -2).n, tip = tips[+last], start = [between(0, 1), between(0, 1)];
    const right = unit(sub(tip[1], tip[0])), up = cross(n, right), turn = (list) => (last ? list : list.toReversed());
    const flat = (p, look) => ({ p, n, uv: [start[0] + dot(sub(p, tip[0]), right) / surface.size, start[1] + dot(sub(p, tip[0]), up) / surface.size], look: worn ? look : PLAIN });
    if (covered || !by) { put(covered, turn(around(ring).map(({ p }) => flat(p, covered ? DEEP : EDGE)))); continue; }
    const inner = tip.map((p, k) => { const [a, b] = [unit(sub(tip[next(k)], p)), unit(sub(tip[(k + 3) % 4], p))]; return flat(add(add(p, a, by), b, by), EDGE); });
    put(null, turn(inner));
    for (let k = 0; k < 4; k++) {
      const rim = (c) => ({ p: c.p, n: c.n, uv: flat(c.p).uv, look: c.look });
      put(null, turn([inner[k], ...ring[k].map(rim), inner[next(k)]]));
      put(null, turn([inner[next(k)], rim(ring[k].at(-1)), rim(ring[next(k)][0])]));
    }
  }
}

/** All points round a cut, each once. */
const around = (ring) => ring.flat().filter(({ p }, i, all) => length(sub(p, all[(i + all.length - 1) % all.length].p)) > 1e-7);

/** Which board of the scan a side shows, and how much narrower the scan must be for it. */
function boardOf(surface, wide) {
  const boards = surface.boards ?? [[0, 1]], [low, high] = boards[Math.min(boards.length - 1, Math.floor(between(0, boards.length)))];
  const room = (high - low) * surface.size, squeeze = surface.boards ? Math.min(1, (room * 0.96) / wide) : 1;
  return { squeeze, left: low * surface.size + between(0, Math.max(0, room - wide * squeeze)) };
}
