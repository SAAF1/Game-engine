// What turns on a hinge: which pieces go along with it, and the objects and joints that come of that. README.md: What moves.
import { add, cross, dot, sub } from './detail.mjs';
import { GROUND } from './fastenings.mjs';
import { isObject } from './reader.mjs';

/** So far, in metres, a hinge may lie beside the line of the first. */
const BESIDE = 1e-3;
const flat = (v) => v.map((c) => c + 0);

/** What `moves` says of a piece that is loose by itself, without a hinge. */
const FREE = { free: true, at: [[0, 0, 0]] };

/** `moves` of one piece, read. `turned` is what its shape says about its own axis, if it has one. */
export function readMoves(value, turned, outer) {
  if (value === 'free') return FREE;
  if (!isObject(value)) outer.wrong(`\`moves\` is ${JSON.stringify(value)}; it must be settings in { } or "free"`);
  const read = outer.within('`moves`'), has = (key) => Object.hasOwn(value, key);
  read.keys(value, ['hinge_on', ...(turned ? [] : ['at', 'axis'])], [...(turned ? ['at', 'axis'] : []), 'limits', 'grip', 'strength']);
  const on = read.word(value.hinge_on, 'hinge_on'), axis = has('axis') ? read.direction(value.axis, 'axis') : turned.along;
  let at;
  if (has('at')) at = typeof value.at?.[0] === 'number' ? [read.numbers(value.at, 'at', 3)] : read.points(value.at, 'at', 3, 1);
  else at = [add(turned.at, turned.along, (turned.profile[0][0] + turned.profile.at(-1)[0]) / 2)];
  for (const [i, p] of at.entries()) {
    const away = sub(p, at[0]);
    if (Math.hypot(...cross(away, axis)) > BESIDE) read.wrong(`\`at[${i}]\` isn't on the line along \`axis\` through \`at[0]\`, so the two hinges would jam`);
    if (at.slice(0, i).some((q) => Math.hypot(...sub(p, q)) < BESIDE)) read.wrong(`\`at[${i}]\` is where another one is already`);
  }
  const moves = { on, at, axis };
  if (has('limits')) {
    const [low, high] = read.numbers(value.limits, 'limits', 2);
    if (!(low <= 0 && high >= 0 && low < high && low >= -180 && high <= 180)) read.wrong(`\`limits\` is ${JSON.stringify(value.limits)}; it must be [from, to] in degrees, from -180 to 180, with 0 between them`);
    moves.limits = [low, high];
  }
  const atLeast0 = (number, what) => { if (!Number.isFinite(number) || number < 0) read.wrong(`\`${what}\` is ${JSON.stringify(number)}; it must be 0 or more`); return number; };
  if (has('grip')) moves.grip = atLeast0(value.grip, 'grip');
  if (has('strength')) {
    const { strength } = value, here = read.within('`strength`');
    here.keys(strength, ['pull'], ['bend']);
    moves.strength = Object.fromEntries(Object.entries(strength).map(([key, number]) => [key, here.above0(number, key)]));
  }
  return moves;
}

/** How a hinge looks a step further, and in the mirror. There the same limits turn it the other way round. */
export const stepped = (moves, by) => (moves.free ? moves : { ...moves, at: moves.at.map((p) => add(p, by)) });
export const inMirror = (moves, flip) => (moves.free ? moves : { ...moves, at: moves.at.map(flip), axis: flat(flip(moves.axis).map((v) => -v)) });

/** How far a point is from a solid without dents: 0 inside. */
export function distance({ faces }, p) {
  if (faces.every(({ n, ring }) => dot(n, sub(p, ring[0])) <= 1e-9)) return 0;
  return Math.min(...faces.map(({ n, ring }) => {
    const middle = ring.reduce((sum, q) => add(sum, q), [0, 0, 0]).map((v) => v / ring.length);
    let inside = true, edge = Infinity;
    ring.forEach((a, i) => {
      const way = sub(ring[(i + 1) % ring.length], a), long = dot(way, way), out = cross(way, n), away = sub(p, a);
      if (dot(out, away) * Math.sign(dot(out, sub(middle, a))) < 0) inside = false;
      edge = Math.min(edge, Math.hypot(...sub(away, way.map((v) => v * (long ? Math.min(1, Math.max(0, dot(away, way) / long)) : 0)))));
    });
    return inside ? Math.abs(dot(n, sub(p, ring[0]))) : edge;
  }));
}

/**
 * The piece of `members` that the engine takes a hinge to sit on, once something comes off: see `nearest` in
 * crates/eng-sim/src/snapping.rs. By the boxes around the solids, then by their middles, then the first.
 */
function enginePick(bodies, members, p) {
  let best;
  for (const i of members) for (const { faces } of bodies[i].parts) {
    const low = [0, 1, 2].map((k) => Math.min(...faces.flatMap(({ ring }) => ring.map((q) => q[k])))), high = [0, 1, 2].map((k) => Math.max(...faces.flatMap(({ ring }) => ring.map((q) => q[k]))));
    const box = Math.hypot(...p.map((v, k) => v - Math.min(high[k], Math.max(low[k], v)))), middle = Math.hypot(...p.map((v, k) => v - (low[k] + high[k]) / 2));
    if (!best || box < best.box - 1e-6 || (box < best.box + 1e-6 && middle < best.middle - 1e-6)) best = { i, box, middle };
  }
  return best.i;
}

/**
 * Takes the model apart into `objects`, each with the numbers of its `members`, and the `joints` between them. Drops from
 * `fastenings` what lies between a piece that moves and what carries it.
 */
export function partObjects({ name, stands, pieces, bodies, fastenings, outer }) {
  const movers = pieces.flatMap(({ moves }, i) => (moves ? [i] : [])), number = new Map(pieces.map((piece, i) => [piece.name, i]));
  if (!movers.length) return { objects: [{ name, file: name, origin: [0, 0, 0], stands, members: pieces.map((_, i) => i) }], joints: [], fastenings, home: pieces.map(() => 0) };
  const wrong = (i, message) => outer.within(`piece \`${pieces[i].name}\`, \`moves\``).wrong(message);
  const carries = (i) => (piece) => piece.name === pieces[i].moves.on || piece.entry === pieces[i].moves.on;
  const carrier = new Map(movers.filter((i) => !pieces[i].moves.free).map((i) => {
    const { on, at } = pieces[i].moves, those = pieces.flatMap((piece, j) => (carries(i)(piece) ? [j] : []));
    if (!those.length) wrong(i, `\`hinge_on\`: no piece or entry of \`pieces\` is called \`${on}\``);
    if (those.includes(i)) wrong(i, `\`hinge_on\`: it can't hinge on \`${on}\`, as that is itself`);
    const far = those.map((j) => Math.min(...bodies[j].parts.map((part) => distance(part, at[0])))), least = Math.min(...far);
    return [i, those[far.findIndex((v) => v <= least + 1e-6)]];
  }));
  const hinged = (i, j) => pieces[i].moves && j !== undefined && carries(i)(pieces[j]);
  const left = fastenings.filter(({ a, b }) => { const [i, j] = [number.get(a), number.get(b)]; return !hinged(i, j) && !(j !== undefined && hinged(j, i)); });
  const links = pieces.map(() => []);
  for (const { a, b } of left) {
    const i = number.get(a), j = number.get(b) ?? GROUND;
    links[i].push(j);
    if (j !== GROUND) links[j].push(i);
  }
  const home = pieces.map(() => 0), groups = movers.map((start, k) => {
    const before = new Map([[start, null]]), queue = [start], told = (end) => {
      const way = [];
      for (let i = end; i !== null; i = before.get(i)) way.unshift(i === GROUND ? 'the ground' : `\`${pieces[i].name}\``);
      return way.join(' – ');
    };
    const cure = 'If two of them only stand close, part them with `nothing` in `held`';
    for (const i of queue) for (const j of links[i]) {
      // What is free may stand on the ground itself. What else stands there stays.
      if (before.has(j) || j === GROUND && i === start && pieces[start].moves.free) continue;
      before.set(j, i);
      if (j === GROUND || j === carrier.get(start)) wrong(start, `it can't ${pieces[start].moves.free ? 'be free' : 'turn'}, as what stays holds it: ${told(j)}. ${cure}`);
      if (pieces[j].moves) wrong(start, `\`${pieces[j].name}\` moves too, and the two hold each other: ${told(j)}. ${cure}`);
      queue.push(j);
    }
    for (const i of queue) home[i] = k + 1;
    return queue.sort((a, b) => a - b);
  });
  const free = movers.find((i) => pieces[i].moves.free);
  if (free !== undefined && home.every(Boolean)) wrong(free, 'it can\'t be `free`, as nothing of the model would stay. Something must');
  // Every hinge must lead to what stays, or is free, in the end.
  movers.forEach((start) => {
    const seen = new Set();
    for (let i = start; home[i] && !pieces[movers[home[i] - 1]].moves.free; i = carrier.get(movers[home[i] - 1])) {
      if (seen.has(home[i])) wrong(start, `it hangs on itself in a ring: ${[...seen].map((k) => `\`${pieces[movers[k - 1]].name}\``).join(', ')}. Something must stay`);
      seen.add(home[i]);
    }
  });
  const objects = [{ name, file: name, origin: [0, 0, 0], stands, members: pieces.flatMap((_, i) => (home[i] ? [] : [i])) },
    ...movers.map((i, k) => ({ name: `${name} ${pieces[i].name}`, file: `${name}_${pieces[i].name.replace(/[^\w-]/g, '_')}`, origin: pieces[i].moves.at[0], stands: left.some(({ a, b }) => b === GROUND && home[number.get(a)] === k + 1) ? GROUND : 'loose', members: groups[k] }))];
  // A joint in a scene names two things, not two pieces. So the engine goes by what is nearest when one of them breaks.
  for (const i of movers.filter((i) => !pieces[i].moves.free)) for (const [whose, should] of [[home[carrier.get(i)], carrier.get(i)], [home[i], i]]) for (const p of pieces[i].moves.at) {
    const is = enginePick(bodies, objects[whose].members, p);
    if (is !== should) wrong(i, `\`${pieces[is].name}\` is nearer to the hinge at [${p.map((v) => +v.toFixed(3)).join(', ')}] than \`${pieces[should].name}\`, which it is on. When something comes off, the hinge would go with \`${pieces[is].name}\`. Put \`at\` nearer to \`${pieces[should].name}\``);
  }
  const files = new Map();
  for (const { name: called, file } of objects) {
    // Some disks don't tell capitals apart.
    const key = file.toLowerCase();
    if (files.has(key)) outer.wrong(`\`${files.get(key)}\` and \`${called}\` would both be written to the file \`${file}\`; rename one`);
    files.set(key, called);
  }
  const joints = movers.flatMap((i, k) => {
    if (pieces[i].moves.free) return [];
    const { at, axis, limits, grip, strength } = pieces[i].moves, from = objects[home[carrier.get(i)]], b = objects[k + 1].name;
    return at.map((p, n) => ({
      name: `${b} hinge${at.length > 1 ? ` ${n + 1}` : ''}`, a: from.name, b, at: flat(sub(p, from.origin)), axis, ...(limits && { limits }), ...(grip !== undefined && { grip }), ...(strength && { strength }),
    }));
  });
  return { objects, joints, fastenings: left, home, turns: movers.map((i) => `${pieces[i].name} ${pieces[i].moves.free ? 'is loose by itself' : `turns on ${pieces[carrier.get(i)].name}`}`) };
}
