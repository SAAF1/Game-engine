// Ropes of a `.build.json`: what hangs between two objects, or one and the ground. README.md: Ropes.
import { add, sub } from './detail.mjs';
import { GROUND, TOUCHING } from './fastenings.mjs';
import { distance } from './moves.mjs';
import { groundUnder } from './solids.mjs';

/** Room for rounding, in metres. */
const NEAR = 1e-6;
const flat = (v) => v.map((c) => c + 0), apart = ([[, p], [, q]]) => Math.hypot(...sub(p, q));
const placed = (rope, move) => ({ ...rope, ends: rope.ends.map(([on, at]) => [on, move(at)]) });
/** How a rope looks a step further, and in the mirror. */
export const ropeMoves = { shift: (rope, by) => placed(rope, (at) => add(at, by)), flip: (rope, axis) => placed(rope, (at) => flat(at.map((v, k) => (k === axis ? -v : v)))) };

/** One entry of `ropes`, read. */
export function readRope(rope, read) {
  read.keys(rope, ['ends'], ['longest', 'pull', 'gives', 'row', 'mirror']);
  const has = (key) => Object.hasOwn(rope, key);
  if (!Array.isArray(rope.ends) || rope.ends.length !== 2) read.wrong('`ends` must be two, each [piece, [x, y, z]]');
  const ends = rope.ends.map((end, i) => {
    if (!Array.isArray(end) || end.length !== 2) read.wrong(`\`ends[${i}]\` is ${JSON.stringify(end)}; it must be [piece, [x, y, z]]`);
    return [read.word(end[0], `ends[${i}][0]`), read.numbers(end[1], `ends[${i}][1]`, 3)];
  });
  const long = apart(ends), longest = has('longest') ? read.above0(rope.longest, 'longest') : long;
  if (long < NEAR) read.wrong('its two `ends` are in one place');
  if (longest < long - NEAR) read.wrong(`\`longest\` is ${longest} m, and its two \`ends\` are ${Math.round(long * 1e4) / 1e4} m apart`);
  if (has('gives') && !has('pull')) read.wrong('`gives` needs `pull`, as it is what the rope stretches before that tears it');
  if (has('gives') && read.above0(rope.gives, 'gives') > 1) read.wrong(`\`gives\` is ${rope.gives}; it must be a part of its length, up to 1`);
  return { ends, longest, ...(has('pull') && { strength: { pull: read.above0(rope.pull, 'pull') } }), ...(has('gives') && { gives: rope.gives }) };
}

/** The joints that `ropes` are, between `objects`. `home` says in which of those each piece is. */
export function ropeJoints(ropes, { name, stands, pieces, bodies, objects, home, outer }) {
  return ropes.map(({ name: called, ends, ...rope }) => {
    const read = outer.within(`rope \`${called}\``);
    const found = ends.map(([on, at]) => {
      const ground = on === GROUND;
      if (ground && stands !== GROUND) read.wrong('a loose thing has no ground to tie it to');
      const those = ground ? [] : pieces.flatMap((piece, i) => (piece.name === on || piece.entry === on ? [i] : []));
      if (!ground && !those.length) read.wrong(`no piece or entry of \`pieces\` is called \`${on}\``);
      const far = ground ? [distance(groundUnder(at, at), at)] : those.map((i) => Math.min(...bodies[i].parts.map((part) => distance(part, at))));
      const least = Math.min(...far), nearest = ground ? GROUND : pieces[those[far.findIndex((v) => v <= least + NEAR)]];
      if (least > TOUCHING + NEAR) read.wrong(`its end at [${at.map((v) => Math.round(v * 1e4) / 1e4).join(', ')}] is ${Math.round(least * 1e4) / 10} mm from ${ground ? 'the ground' : `\`${nearest.name}\``}. At most ${TOUCHING * 1e3} mm count as on it`);
      const k = ground ? -1 : home[pieces.indexOf(nearest)];
      return { k, object: ground ? GROUND : objects[k].name, at: ground ? at : flat(sub(at, objects[k].origin)) };
    });
    if (found[0].k === found[1].k) read.wrong(found[0].k < 0 ? 'both its ends are on the ground' : `both its ends are on one object, \`${found[0].object}\`. Not yet: a rope joins two. \`moves\` makes a piece an object of its own`);
    // The first object is what stays when the rest moves.
    const stays = stands === GROUND && found.every(({ k }) => k <= 0);
    if (stays) read.wrong(`neither of its ends can move: \`${found.find(({ k }) => k === 0).object}\` stands on the ground for good. Leave the rope out, or give what it holds \`moves\``);
    return { name: `${name} ${called}`, kind: 'rope', a: found[0].object, b: found[1].object, at: found[0].at, to: found[1].at, ...rope };
  });
}
