// Refuses a model whose pieces don't fit together. Nothing is mended. README.md lists the faults.
import { add, dot, sub, unit } from './detail.mjs';
import { GAP, GROUND, TOUCHING, carries, place } from './fastenings.mjs';
import { met, shared, solidOf, volumeOf } from './solids.mjs';

const GRAVITY = 9.81;
/** So many faults are told one by one. */
const TOLD = 6;
/** Of the smaller of two pieces that are in each other, so much may be in the other. */
const MAY_SHARE = 0.1;
/** The cooker looks past an edge at places so far apart, and so far beside it, in metres. */
const EVERY = 0.05, BESIDE = 0.001;
const millimetres = (v) => `${Math.round(v * 1e4) / 10} mm`, rounded = (v) => Number(v.toPrecision(4));
const middle = ({ low, high }) => low.map((v, k) => (v + high[k]) / 2);

/** The solids of a piece, ready for all the questions, with its volume and how far it reaches. */
export function bodyOf({ solid }) {
  const parts = solid.map(solidOf), on = (pick, side) => [0, 1, 2].map((k) => pick(...parts.map((part) => part[side][k])));
  return { parts, low: on(Math.min, 'low'), high: on(Math.max, 'high'), volume: parts.reduce((sum, part) => sum + volumeOf(part), 0) };
}

/** What the file expects, read. A range is [least, most]. */
export function readExpected(expect, pieces, outer) {
  if (expect === undefined) return {};
  const read = outer.within('`expect`'), wanted = {};
  read.keys(expect, [], ['count', 'mass', 'size', 'closed', 'most']);
  const range = (value, what) => {
    const [least, most] = read.numbers(value, what, 2);
    if (least < 0 || most < least) read.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be [least, most]`);
    return [least, most];
  };
  const within = (key, needs, may) => { const at = read.within(`\`${key}\``); at.keys(expect[key], needs, may); return [at, expect[key]]; };
  if (Object.hasOwn(expect, 'count')) {
    const [at, count] = within('count', [], [...new Set(pieces.map((piece) => piece.entry))]);
    wanted.count = Object.entries(count).map(([entry, value]) => [entry, ...(Number.isInteger(value) && value >= 0 ? [value, value] : Array.isArray(value) ? range(value, `count, ${entry}`) : at.wrong(`\`${entry}\` is ${JSON.stringify(value)}; it must be a whole number or [least, most]`))]);
  }
  if (Object.hasOwn(expect, 'mass')) wanted.mass = range(expect.mass, 'mass');
  if (Object.hasOwn(expect, 'size')) {
    if (!Array.isArray(expect.size) || expect.size.length !== 3) read.wrong('`size` must be three ranges: along x, y and z');
    wanted.size = expect.size.map((value, k) => range(value, `size[${k}]`));
  }
  if (Object.hasOwn(expect, 'most')) {
    const [at, most] = within('most', [], ['pieces', 'fastenings', 'bytes', 'triangles', 'draws']);
    wanted.most = Object.entries(most).map(([what, value]) => [what, at.whole(value, what, 0, Number.MAX_SAFE_INTEGER)]);
  }
  if (Object.hasOwn(expect, 'closed')) {
    const [at, closed] = within('closed', ['from'], ['openings']), { openings = [] } = closed;
    if (!Array.isArray(openings)) at.wrong('`openings` must be a list in [ ]');
    wanted.closed = {
      from: at.points(closed.from, 'from', 3, 1),
      openings: openings.map((opening, i) => {
        const here = at.within(`openings[${i}]`);
        here.keys(opening, ['name', 'from', 'to']);
        here.word(opening.name, 'name');
        const [a, b] = [opening.from, opening.to].map((corner, k) => here.numbers(corner, ['from', 'to'][k], 3));
        if (a.some((v, k) => Math.abs(v - b[k]) < 1e-5)) here.wrong('`from` and `to` must differ along all three axes, as it is a box');
        return { box: { at: a.map((v, k) => (v + b[k]) / 2), half: a.map((v, k) => Math.abs(v - b[k]) / 2), turn: [0, 0, 0, 1] } };
      }),
    };
  }
  return wanted;
}

function counted({ pieces, wanted }) {
  return (wanted.count ?? []).flatMap(([entry, least, most]) => {
    const has = pieces.filter((piece) => piece.entry === entry).length;
    return has < least || has > most ? [`the count of \`${entry}\` is ${has}, and the file expects ${least === most ? least : `${least} to ${most}`}`] : [];
  });
}

function sized({ bodies, pieces, wanted }) {
  return (wanted.size ?? []).flatMap(([least, most], k) => {
    const far = (side, sign) => bodies.reduce((best, body, i) => (sign * body[side][k] > sign * bodies[best][side][k] ? i : best), 0);
    const low = far('low', -1), high = far('high', 1), size = bodies[high].high[k] - bodies[low].low[k];
    return size < least - 1e-6 || size > most + 1e-6 ? [`its size along ${'xyz'[k]} is ${rounded(size)} m, from \`${pieces[low].name}\` at ${rounded(bodies[low].low[k])} to \`${pieces[high].name}\` at ${rounded(bodies[high].high[k])}, and the file expects ${least} to ${most}`] : [];
  });
}

function weighed({ pieces, masses, mass, wanted }) {
  if (!wanted.mass || (mass >= wanted.mass[0] && mass <= wanted.mass[1])) return [];
  const heaviest = masses.indexOf(Math.max(...masses));
  return [`it weighs ${rounded(mass)} kg, and the file expects ${wanted.mass.join(' to ')}. Its heaviest piece is \`${pieces[heaviest].name}\`, ${rounded(masses[heaviest])} kg of ${pieces[heaviest].of}`];
}

function stuck({ pairs, bodies, pieces }) {
  return pairs.flatMap(({ a, b, letIn }) => {
    if (b === null || letIn) return [];
    const both = [bodies[a], bodies[b]], smaller = both[0].volume < both[1].volume ? a : b;
    const volume = both[0].parts.reduce((sum, one) => sum + both[1].parts.reduce((more, other) => more + shared(one, other), 0), 0);
    const share = volume / bodies[smaller].volume;
    if (share <= MAY_SHARE + 1e-6) return [];
    const at = [0, 1, 2].map((k) => (Math.max(both[0].low[k], both[1].low[k]) + Math.min(both[0].high[k], both[1].high[k])) / 2);
    return [`\`${pieces[a].name}\` and \`${pieces[b].name}\` are stuck in each other at ${place(at)}: they share ${Math.round(share * 100)}% of \`${pieces[smaller].name}\`. If that is meant, say \`let_in\` in \`held\``];
  });
}

function gaps({ pairs, pieces, home }) {
  // What turns needs room.
  const together = (a, b) => home[a] === (b === null ? 0 : home[b]);
  return pairs.flatMap(({ a, b, gap, apart }) => (gap && !apart && together(a, b) ? [`a gap of ${millimetres(gap.apart)} between \`${pieces[a].name}\` and ${b === null ? 'the ground' : `\`${pieces[b].name}\``} at ${place(gap.at)}. Touching is up to ${millimetres(TOUCHING)}, clearly apart is over ${millimetres(GAP)}. If it is meant, say \`nothing\` in \`held\``] : []));
}

/** Pieces that nothing holds up. What counts as held: README.md. */
function hanging({ pieces, bodies, masses, fastenings, stands, home }) {
  const number = new Map(pieces.map(({ name }, i) => [name, i])), links = pieces.map(() => []), fromGround = [];
  for (const { a, b, toward, pull, slide } of fastenings) {
    const i = number.get(a), up = toward[1];
    const bears = Math.abs(up) * pull + Math.sqrt(Math.max(0, 1 - up * up)) * slide;
    // `i` lies on the other one where the way out of it points down.
    if (b === GROUND) { fromGround.push({ to: i, lies: carries(-up), bears }); continue; }
    const j = number.get(b);
    links[j].push({ to: i, lies: carries(-up), bears });
    links[i].push({ to: j, lies: carries(up), bears });
  }
  const weight = masses.map((mass) => mass * GRAVITY), borne = pieces.map(() => 0), held = pieces.map(() => false), next = [];
  const hold = (i) => { if (!held[i]) { held[i] = true; next.push(i); } };
  const lend = ({ to, lies, bears }) => { borne[to] += bears; if (lies || borne[to] >= weight[to] * (1 - 1e-9)) hold(to); };
  if (stands === 'ground') fromGround.forEach(lend);
  // Each loose object hangs on its own heaviest part.
  for (let k = stands === 'ground' ? 1 : 0; k <= Math.max(...home); k++) heaviest(links, weight, (i) => home[i] === k).forEach(hold);
  while (next.length) links[next.pop()].forEach(lend);
  return pieces.flatMap(({ name }, i) => {
    if (held[i]) return [];
    const others = [...new Set(links[i].map(({ to }) => `\`${pieces[to].name}\``))];
    const why = !others.length ? 'it touches nothing' : borne[i] > 0 ? `it weighs ${rounded(weight[i])} N, and what holds it bears ${rounded(borne[i])} N`
      : `it touches only ${others.slice(0, 3).join(', ')}${others.length > 3 ? ` and ${others.length - 3} more` : ''}, and nothing there holds it up`;
    return [`\`${name}\` at ${place(middle(bodies[i]))} hangs in the air: ${why}`];
  });
}

/** Of a loose thing: the heaviest group of pieces whose fastenings bear the lighter of each two. */
function heaviest(links, weight, asked) {
  const seen = weight.map((_, i) => !asked(i));
  let best = [], most = -1;
  weight.forEach((_, start) => {
    if (seen[start]) return;
    const group = [start];
    seen[start] = true;
    for (const i of group) {
      const bears = new Map();
      for (const link of links[i]) bears.set(link.to, (bears.get(link.to) ?? 0) + link.bears);
      for (const [j, all] of bears) if (!seen[j] && all >= Math.min(weight[i], weight[j])) { seen[j] = true; group.push(j); }
    }
    const sum = group.reduce((total, i) => total + weight[i], 0);
    if (sum > most) [best, most] = [group, sum];
  });
  return best;
}

/** Up first, then all round. */
const ROUND = [1, 0, -1].flatMap((y) => [0, 1, -1].flatMap((x) => [0, 1, -1].map((z) => [x, y, z]))).filter((way) => way.some(Boolean)).map(unit);

/** Lines that get out. Whoever can see out sees past some edge, so it looks right beside each of them. */
function leaks({ pieces, bodies, wanted, wallOpenings, stands }) {
  if (!wanted.closed) return [];
  const thicker = TOUCHING / 2 + 1e-5, openings = [...wallOpenings, ...wanted.closed.openings].map(solidOf);
  const solids = bodies.flatMap(({ parts }, i) => parts.map((part) => {
    const at = middle(part);
    return { part, i, at, far: Math.hypot(...sub(part.high, at)) + 2 * thicker };
  }));
  const faults = [], told = new Set();
  for (const from of wanted.closed.from) {
    const inside = solids.find(({ part }) => met(part, from, [0, 1, 0], 0) === 0);
    if (inside) return [`it is not closed: ${place(from)} in \`expect.closed.from\` is inside \`${pieces[inside.i].name}\``];
    // The nearest first, as they shut the most.
    const around = solids.map((solid) => ({ ...solid, to: sub(solid.at, from) })).sort((a, b) => Math.hypot(...a.to) - Math.hypot(...b.to));
    let last = around[0];
    const stops = ({ part, to, far }, way) => {
      const ahead = dot(to, way);
      return ahead > -far && dot(to, to) - ahead * ahead <= far * far && met(part, from, way, thicker) !== null;
    };
    const getsOut = (way) => {
      if (stands === 'ground' && way[1] < 0) return false;
      if (stops(last, way)) return false;
      const shut = around.find((solid) => stops(solid, way));
      if (shut) { last = shut; return false; }
      return !openings.some((opening) => met(opening, from, way, thicker) !== null);
    };
    // Where nothing is near, as over a low wall, no line leads past an edge.
    const free = ROUND.find(getsOut);
    if (free) { faults.push(`it is not closed: from ${place(from)} one sees out towards ${place(free)}`); continue; }
    for (const { part, i } of around) {
      if (told.has(i)) continue;
      for (const [p, q, beside] of edgesOf(part)) {
        const long = sub(q, p), steps = Math.max(1, Math.ceil(Math.hypot(...long) / EVERY));
        const seen = Array.from({ length: steps + 1 }, (_, k) => add(add(p, long, k / steps), beside, thicker + BESIDE)).find((at) => getsOut(unit(sub(at, from))));
        if (!seen) continue;
        told.add(i);
        faults.push(`it is not closed: from ${place(from)} one sees out past \`${pieces[i].name}\` at ${place(seen)}`);
        break;
      }
    }
  }
  return faults;
}

/** The edges of a solid, each once: both ends, and the way that leads off both of its faces. */
function edgesOf({ faces }) {
  const edges = new Map(), key = (p) => p.map((v) => Math.round(v * 1e6)).join();
  for (const { n, ring } of faces) ring.forEach((p, k) => {
    const q = ring[(k + 1) % ring.length], name = [key(p), key(q)].sort().join(';');
    edges.set(name, edges.has(name) ? [p, q, add(edges.get(name)[2], n)] : [p, q, n]);
  });
  return [...edges.values()];
}

/** What `expect.most` of the file forbids. */
function over(has, wanted) {
  return (wanted.most ?? []).flatMap(([what, most]) => (has[what] > most ? [`it costs too much: ${has[what]} ${what}, and the file allows ${most}`] : []));
}

const costly = ({ pieces, fastenings, objects, wanted }) => over({ pieces: pieces.length, fastenings: fastenings.length, bytes: objects.reduce((sum, { text }) => sum + Buffer.byteLength(text), 0) }, wanted);

/** The same for its picture, which is made after everything else. */
export function checkCost({ draws, triangles }, wanted, outer) {
  const faults = over({ triangles: triangles[0], draws: Math.max(...draws) }, wanted);
  if (faults.length) outer.wrong(faults.join('\n  '));
}

/** Refuses a model for the first kind of fault in it. Others often only follow from that one. */
export function check(model, outer) {
  for (const look of [counted, sized, weighed, stuck, gaps, hanging, leaks, costly]) {
    const faults = look(model);
    if (faults.length) outer.wrong(`${faults.slice(0, TOLD).join('\n  ')}${faults.length > TOLD ? `\n  and ${faults.length - TOLD} more like this` : ''}`);
  }
}
