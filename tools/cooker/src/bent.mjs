// A stick that bends, twists or changes its width on the way: README.md, "Bent sticks". Also a straight one that faces a way of its own.
import { add, cross, dot, sub, unit } from './detail.mjs';

/** The cosines of: how far a point may turn, a stretch may leave the way from end to end, and a stick may twist from point to point. */
const TURN = Math.cos(Math.PI / 4), LEAVE = Math.cos(Math.PI / 3), TWIST = Math.cos(Math.PI / 4);
/** Room for rounding in the three above. */
const NEAR = 1e-9;
/** The sine of 5 degrees: what faces closer along the stick than that faces nowhere. */
const ALONG = Math.sin(Math.PI / 36);
const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k);

/** One value, or a list with one for each point. */
function forEach(value, count, what, read, one) {
  const many = Array.isArray(value) && (what !== 'facing' || Array.isArray(value[0]));
  if (!many) return Array(count).fill(one(value, what));
  if (value.length !== count) read.wrong(`\`${what}\` has ${value.length} values, and the \`stick\` ${count} points; it needs one for each`);
  return value.map((each, i) => one(each, `${what}[${i}]`));
}

/** Whether a stick is more than one box. */
export const isBent = (piece, path) => path.length > 2 || Array.isArray(piece.wide) || Array.isArray(piece.thick) || Array.isArray(piece.facing?.[0]);

/** `facing` made square to `along`, or null if it points along it. */
export function squared(facing, along) {
  const off = add(facing, along, -dot(facing, along));
  return length(off) < ALONG ? null : unit(off);
}

/** The four corners round each point, always in the same order, and the way the wood grows. `across` is the rule for a stick that doesn't say where it faces. */
export function layBent(piece, path, read, across) {
  const ways = path.slice(1).map((p, i) => {
    const way = sub(p, path[i]);
    if (length(way) < 1e-5) read.wrong(`points ${i} and ${i + 1} of the \`stick\` are one place`);
    return unit(way);
  });
  const wide = forEach(piece.wide, path.length, 'wide', read, (v, what) => read.above0(v, what)), thick = forEach(piece.thick, path.length, 'thick', read, (v, what) => read.above0(v, what));
  const facing = Object.hasOwn(piece, 'facing') ? forEach(piece.facing, path.length, 'facing', read, (v, what) => read.direction(v, what)) : null;
  const whole = sub(path.at(-1), path[0]);
  if (length(whole) < 1e-5) read.wrong('the `stick` ends where it begins; make it of pieces');
  const grain = unit(whole);
  ways.forEach((way, i) => {
    if (i && dot(way, ways[i - 1]) < TURN - NEAR) read.wrong(`the \`stick\` turns by over 45° at point ${i}; give it more points there, or make it of pieces`);
  });
  ways.forEach((way, i) => {
    if (dot(way, grain) < LEAVE - NEAR) read.wrong(`the stretch from point ${i} of the \`stick\` leaves the way from end to end by over 60°, so its wood would be cut across; make it of pieces`);
  });
  let before = null;
  const rings = path.map((p, i) => {
    const into = ways[i - 1] ?? ways[i], out = ways[i] ?? into, along = unit(add(into, out));
    const up = facing ? squared(facing[i], along) : across(along)[1];
    if (!up) read.wrong(`\`facing\` points along the \`stick\` at point ${i}`);
    if (before && dot(up, before) < TWIST - NEAR) read.wrong(`the \`stick\` twists by over 45° from point ${i - 1} to ${i}; say with \`facing\` where its broad side looks`);
    before = up;
    const right = cross(up, along), corner = (x, y) => add(scale(right, (x * wide[i]) / 2), up, (y * thick[i]) / 2);
    // The cut lies askew to both stretches, so it is longer that way for them to keep their width.
    const turn = sub(out, into), askew = length(turn) > 1e-9 ? unit(turn) : null, longer = askew ? 1 / dot(along, out) - 1 : 0;
    return [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)].map((c) => add(p, askew ? add(c, askew, dot(c, askew) * longer) : c));
  });
  rings.slice(1).forEach((ring, i) => {
    if (ring.some((corner, k) => dot(sub(corner, rings[i][k]), ways[i]) < 1e-5)) read.wrong(`the \`stick\` bends so tightly between points ${i} and ${i + 1} that its inside folds over itself`);
  });
  return bentOf(rings, grain);
}

/** A piece out of its cuts: one hull for each stretch between two of them. Seen from the end that `rings` lead to, each goes round to the left. */
export const bentOf = (rings, grain) => ({ grain, rings: toTheLeft(rings), solid: rings.slice(1).map((ring, i) => ({ hull: [...rings[i], ...ring] })) });

/** The corners of each cut in an order that goes round to the left, seen from where the cuts lead to. */
export function toTheLeft(rings) {
  const [a, b, c, d] = rings[0], left = dot(cross(sub(c, a), sub(d, b)), sub(rings[1][0], a)) > 0;
  return left ? rings : rings.map(([one, two, three, four]) => [two, one, four, three]);
}
