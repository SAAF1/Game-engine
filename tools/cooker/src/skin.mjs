// Strips over a frame, and the frame: README.md, "A skin on a frame". A boat's planks, a ship's side, a plane's body.
import { bentOf } from './bent.mjs';
import { add, cross, dot, sub, unit } from './detail.mjs';

/** Metres of a straight stretch at most, unless told. */
const STEP = 0.25;
/** Places looked at between two given ones to measure a curve. */
const FINE = 16;
/** The cosine of how far the skin may turn from one corner to the next: a little over a right angle, as half a pipe of two strips does. */
const CROSSED = -0.2;
const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k), mix = (a, b, t) => add(scale(a, 1 - t), b, t);

/** Up to which entry of a growing list `at` has come, and how far into the next, 0 to 1. */
export function spot(marks, at) {
  let i = 0;
  while (i < marks.length - 2 && at > marks[i + 1]) i++;
  return [i, (at - marks[i]) / (marks[i + 1] - marks[i])];
}

/** How far along each point lies, from 0. */
export const marksOf = (points) => points.reduce((marks, p, i) => [...marks, i ? marks[i - 1] + length(sub(p, points[i - 1])) : 0], []);

/** A smooth line through all points: a function of the place on `marks`. Two points give a straight one, and the ends bend like what is next to them. */
function smooth(points, marks) {
  if (points.length === 2) return (at) => mix(...points, (at - marks[0]) / (marks[1] - marks[0]));
  const slopes = points.slice(1).map((p, i) => scale(sub(p, points[i]), 1 / (marks[i + 1] - marks[i]))), gap = (i) => marks[i + 1] - marks[i];
  const inner = slopes.slice(1).map((s, i) => mix(slopes[i], s, gap(i) / (gap(i) + gap(i + 1))));
  const lean = [sub(scale(slopes[0], 2), inner[0]), ...inner, sub(scale(slopes.at(-1), 2), inner.at(-1))];
  return (at) => {
    const [i, t] = spot(marks, at), g = gap(i), u = 1 - t;
    return [[points[i], u * u * (1 + 2 * t)], [lean[i], g * t * u * u], [points[i + 1], t * t * (3 - 2 * t)], [lean[i + 1], -g * t * t * u]].reduce((sum, [v, k]) => add(sum, v, k), [0, 0, 0]);
  };
}

/** How long a smooth line is, and `at`: the place on its marks that lies at a share of that length. */
function paced(line, marks) {
  const places = [...marks.slice(1).flatMap((to, i) => Array.from({ length: FINE }, (_, k) => marks[i] + ((to - marks[i]) * k) / FINE)), marks.at(-1)];
  const far = marksOf(places.map(line)), long = far.at(-1);
  return { long, at: (share) => { const [i, t] = spot(far, share * long); return places[i] + (places[i + 1] - places[i]) * t; } };
}

/** The way of a line at one of its points, from both neighbours. At an end, as the bend goes on there. */
function tangent(line, i) {
  const last = line.length - 1;
  if (i > 0 && i < last) return sub(line[i + 1], line[i - 1]);
  const [end, next, third] = i ? [line[last], line[last - 1], line[last - 2]] : line, way = third ? sub(add(scale(next, 4), end, -3), third) : sub(next, end);
  return i ? scale(way, -1) : way;
}

/** The ways out of the skin at each corner of `inner`, one list for each station. Square to it, from both neighbours each way. */
export function outwards(inner, own) {
  const ways = inner.map((row, i) => row.map((_, j) => {
    const along = tangent(inner.map((each) => each[j]), i), up = tangent(row, j), out = cross(up, along);
    return length(out) > 1e-9 * length(along) * length(up) && length(along) > 1e-9 ? unit(out) : null;
  }));
  // Where sections meet in one end, all lines run into one point there, and the next one shows the way.
  const all = ways.map((row) => row.map((way, j) => way ?? row[j - 1] ?? row[j + 1] ?? own.wrong('`sections` meet in more than one end')));
  all.forEach((row, i) => row.forEach((way, j) => {
    for (const next of [all[i + 1]?.[j], row[j + 1]]) if (next && dot(way, next) < CROSSED) own.wrong('the `sections` cross, or the skin turns too sharply between two strips or stretches');
  }));
  return all;
}

/** The skin as its text says it: its corners at every station and every edge of a strip, the ways out there, and how the strips are cut. */
export function skinOf(piece, read) {
  const own = read.within('`skin`'), { skin } = piece;
  own.keys(skin, ['sections', 'strips', 'long'], ['step']);
  const strips = own.whole(skin.strips, 'strips', 2, 1000), long = own.above0(skin.long, 'long'), step = Object.hasOwn(skin, 'step') ? own.above0(skin.step, 'step') : STEP;
  if (!Array.isArray(skin.sections) || skin.sections.length < 2) own.wrong('`sections` must be a list of 2 or more lines');
  const sections = skin.sections.map((points, i) => {
    const list = own.points(points, `sections[${i}]`, 3, 2), marks = marksOf(list);
    if (marks.some((mark, k) => k && mark - marks[k - 1] < 1e-5)) own.wrong(`\`sections[${i}]\` has two points in one place`);
    const line = smooth(list, marks), pace = paced(line, marks);
    return (share) => line(pace.at(share));
  });
  // Lines from the first section to the last: one in the middle that says how far along everything is, and one for each edge of a strip.
  const [middle, ...edges] = [0.5, ...Array.from({ length: strips + 1 }, (_, j) => j / strips)].map((share) => sections.map((section) => section(share)));
  for (let i = 1; i < sections.length; i++) {
    const meet = [middle, ...edges].flatMap((points, j) => (length(sub(points[i], points[i - 1])) < 1e-4 ? [j] : []));
    if (meet.length > 1 || meet.some((j) => j !== 1 && j !== strips + 1)) own.wrong(`\`sections[${i - 1}]\` and \`sections[${i}]\` meet in more than one end`);
  }
  const marks = marksOf(middle), pace = paced(smooth(middle, marks), marks), curves = edges.map((points) => smooth(points, marks));
  const longest = Math.max(pace.long, ...curves.map((curve) => paced(curve, marks).long));
  // Every second strip begins with half a plank, so all are cut at halves.
  const planks = Math.ceil(longest / long - 1e-9), halves = planks === 1 ? 1 : 2 * planks, each = Math.ceil(longest / halves / step - 1e-9);
  const inner = Array.from({ length: halves * each + 1 }, (_, i) => { const at = pace.at(i / (halves * each)); return curves.map((curve) => curve(at)); });
  return { own, strips, planks, each, inner, outward: outwards(inner, own), long: pace.long, curves, marks };
}

/** The planks of a skin, strip by strip. */
export function laySkin(piece, read) {
  const thick = read.above0(piece.thick, 'thick'), { own, strips, planks, each, inner, outward } = skinOf(piece, read), stations = inner.length - 1;
  const outer = inner.map((row, i) => row.map((p, j) => add(p, outward[i][j], thick)));
  inner.forEach((row, i) => row.forEach((p, j) => {
    for (const [a, b] of [[i + 1, j], [i, j + 1]]) {
      const next = inner[a]?.[b];
      if (next && length(sub(next, p)) > 1e-4 && dot(sub(next, p), sub(outer[a][b], outer[i][j])) <= 0) own.wrong('the skin bends tighter than it is thick, so its outside folds over itself');
    }
  }));
  return Array.from({ length: strips }, (_, j) => {
    const cuts = planks === 1 ? [0, stations] : [...new Set([0, ...Array.from({ length: planks }, (_, k) => (2 * k + 1 + (j % 2 ? 0 : 1)) * each), stations])];
    return cuts.slice(1).map((to, k) => {
      const rings = Array.from({ length: to - cuts[k] + 1 }, (_, s) => { const i = cuts[k] + s; return [inner[i][j], inner[i][j + 1], outer[i][j + 1], outer[i][j]]; });
      return bentOf(rings, unit(sub(middleOf(rings.at(-1)), middleOf(rings[0]))));
    });
  }).flat();
}
const middleOf = (ring) => scale(ring.reduce((sum, p) => add(sum, p), [0, 0, 0]), 1 / ring.length);

/** The ribs under a skin, one after the other. `skins`: all entries of the file. */
export function layRibs(piece, read, name, skins) {
  const own = read.within('`ribs`'), { ribs } = piece;
  own.keys(ribs, ['under', 'every'], ['parts']);
  const under = Object.hasOwn(skins, own.word(ribs.under, 'under')) ? skins[ribs.under] : null;
  if (!under?.skin) own.wrong(`\`under\` is \`${ribs.under}\`, and no \`skin\` is called so`);
  const every = own.above0(ribs.every, 'every'), parts = Object.hasOwn(ribs, 'parts') ? own.whole(ribs.parts, 'parts', 1, 100) : 1;
  const wide = read.above0(piece.wide, 'wide'), thick = read.above0(piece.thick, 'thick');
  const { inner, outward, long, strips } = skinOf(under, read.within(`its skin \`${ribs.under}\``)), count = Math.ceil(long / every - 1e-9);
  if (wide > long / count) own.wrong('the ribs are wider than the gaps between them');
  return Array.from({ length: count }, (_, i) => {
    const at = ((i + 0.5) / count) * (inner.length - 1), k = Math.min(Math.floor(at), inner.length - 2), t = at - k;
    // Where the rib crosses each edge of a strip: its middle, the way along the skin, and the way in. On the straight stretches that the planks have, not on the smooth skin.
    const line = Array.from({ length: strips + 1 }, (_, j) => ({ on: mix(inner[k][j], inner[k + 1][j], t), along: unit(sub(inner[k + 1][j], inner[k][j])), out: unit(mix(outward[k][j], outward[k + 1][j], t)), edge: inner.map((row) => row[j]), from: k + t }));
    const far = marksOf(line.map(({ on }) => on));
    const ringAt = (mark) => {
      const [j, share] = spot(far, mark), sides = [-1, 1].map((side) => mix(beside(line[j], (side * wide) / 2), beside(line[j + 1], (side * wide) / 2), share)), out = unit(mix(line[j].out, line[j + 1].out, share));
      return [...sides, ...sides.map((p) => add(p, out, -thick)).reverse()];
    };
    return Array.from({ length: parts }, (_, part) => {
      const [from, to] = [part, part + 1].map((p) => (p / parts) * far.at(-1)), rings = [from, ...far.filter((mark) => mark > from + 1e-4 && mark < to - 1e-4), to].map(ringAt);
      if (rings.some((ring, r) => r && ring.some((p, c) => dot(sub(p, rings[r - 1][c]), sub(middleOf(ring), middleOf(rings[r - 1]))) <= 0))) own.wrong('the skin bends tighter than the ribs are thick; give them more `parts`, or make them thinner');
      return bentOf(rings, unit(sub(middleOf(rings.at(-1)), middleOf(rings[0]))));
    });
  }).flat();
}

/** So many metres further along an edge of a strip, round its corners. */
function beside({ edge, from }, by) {
  const way = Math.sign(by);
  let left = Math.abs(by), k = way > 0 ? Math.floor(from) + 1 : Math.ceil(from) - 1, here = mix(edge[Math.floor(from)], edge[Math.floor(from) + 1], from - Math.floor(from));
  for (; k > 0 && k < edge.length - 1; k += way) {
    const gap = length(sub(edge[k], here));
    if (gap >= left) break;
    left -= gap;
    here = edge[k];
  }
  return add(here, unit(sub(edge[k], here)), left);
}
