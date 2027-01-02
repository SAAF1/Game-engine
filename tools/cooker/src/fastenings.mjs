// Which pieces touch, and what holds them together there: by the table in fastenings.json, and by what `held` says.
import { dot } from './detail.mjs';
import { isObject, quoted } from './reader.mjs';
import { facing, groundUnder } from './solids.mjs';

/** docs/specs/MODELS.md: pieces at most so far apart touch. Further than that and up to `GAP` is a fault. */
export const TOUCHING = 0.005, GAP = 0.02;
/** A smaller face is none, in m2: 5 by 5 mm, with room for rounding. */
const SMALLEST = TOUCHING ** 2 * 0.999;
export const GROUND = 'ground';
const DOWN = [0, -1, 0];
/** Grain that crosses by less than this runs alike. */
const ALIKE = Math.cos(Math.PI / 4);
const NOTHING = 'nothing';

/** Whether who stands on a face lies on it: it looks up by 30 degrees or more. `up` is the height of its direction. */
export const carries = (up) => up >= 0.5 - 1e-9;
export const place = (at) => `[${at.map((v) => Math.round(v * 1000) / 1000 + 0).join(', ')}]`;

/** Every two pieces less than `reach` apart along each axis, as numbers, the lower first. */
function* nearby(solids, reach) {
  const axis = [0, 1, 2].map((k) => [Math.max(...solids.map((s) => s.high[k])) - Math.min(...solids.map((s) => s.low[k])), k]).sort((a, b) => b[0] - a[0])[0][1];
  const order = solids.map((_, i) => i).sort((a, b) => solids[a].low[axis] - solids[b].low[axis] || a - b);
  let open = [];
  for (const i of order) {
    const a = solids[i];
    open = open.filter((j) => solids[j].high[axis] + reach >= a.low[axis]);
    for (const j of open) {
      const b = solids[j];
      if ([0, 1, 2].every((k) => a.low[k] <= b.high[k] + reach && b.low[k] <= a.high[k] + reach)) yield i < j ? [i, j] : [j, i];
    }
    open.push(i);
  }
}

/** The faces of two pieces at most `reach` apart, without what `others` fill between them. What several solids touch in one plane is one. */
function facesOf(a, b, reach, way, others) {
  const faces = [];
  for (const one of a.parts) for (const other of b.parts) {
    const face = facing(one, other, reach, way, others);
    if (!face) continue;
    const same = faces.find((f) => dot(f.toward, face.toward) > 1 - 1e-6 && Math.abs(dot(f.toward, f.at) - dot(f.toward, face.at)) < 1e-3);
    if (!same) { faces.push(face); continue; }
    const area = same.area + face.area;
    same.at = same.at.map((v, k) => (v * same.area + face.at[k] * face.area) / area);
    same.area = area;
    same.apart = Math.min(same.apart, face.apart);
    same.filled ||= face.filled;
  }
  return faces.filter((face) => face.area >= SMALLEST);
}

/**
 * All pairs that touch or nearly do: { a, b: pieces, `b` null for the ground, faces } and, instead of faces, `gap`.
 * `bodies`: of each piece its `parts` as `solidOf` gives them, with `low` and `high` of them all.
 */
export function pairsOf(bodies, stands) {
  const pairs = [], close = [...nearby(bodies, GAP + 1e-6)], beside = bodies.map(() => new Set());
  for (const [a, b] of close) { beside[a].add(b); beside[b].add(a); }
  const look = (a, b, other, way) => {
    // What lies between the two is near both.
    const others = [...beside[a]].filter((c) => (b === null ? bodies[c].low[1] <= GAP : beside[b].has(c))).flatMap((c) => bodies[c].parts);
    const faces = facesOf(bodies[a], other, TOUCHING, way, others);
    // With something in it a gap is meant. Whether that touches the two is asked of each pair by itself.
    const [gap] = faces.length ? [] : facesOf(bodies[a], other, GAP, way, others).filter((face) => face.apart > TOUCHING && !face.filled).sort((f, g) => f.apart - g.apart);
    if (faces.length || gap) pairs.push({ a, b, faces, gap });
  };
  for (const [a, b] of close) look(a, b, bodies[b]);
  if (stands === 'ground') bodies.forEach((body, a) => {
    if (body.low[1] <= GAP + 1e-6) look(a, null, { parts: [groundUnder(body.low, body.high)] }, DOWN);
  });
  const order = (b) => b ?? -1;
  return pairs.sort((p, q) => p.a - q.a || order(p.b) - order(q.b));
}

/** What the table says about a face: the name of a way, or `nothing`. */
function byTable({ kinds, touching }, a, b, { toward }) {
  if (b && a.lump !== undefined && a.entry === b.entry && a.lump === b.lump) return 'itself';
  const kindOf = (piece) => (piece ? kinds.get(piece.of) ?? piece.of : GROUND), found = [kindOf(a), kindOf(b)];
  let grain = null;
  if (a.grain && b?.grain) {
    if (Math.abs(dot(a.grain, b.grain)) < ALIKE) grain = 'across';
    else grain = Math.abs(dot(a.grain, toward)) > ALIKE ? 'end to end' : 'beside';
  }
  const row = touching.find(({ between: [one, other], grain: asked }) => (asked === undefined || asked === grain)
    && (one === found[0] && other === found[1] || one === found[1] && other === found[0]));
  const by = row?.by ?? 'weight';
  return by === NOTHING && carries(Math.abs(toward[1])) ? 'weight' : by;
}

/** What a way bears on a face, in newtons. Some go by what the material of `a` bears. */
function strength({ per_m2: wide, each, count: usual, of_bending: share, beside_grain: beside }, { area, toward }, { a, bending }, count = usual) {
  if (share) {
    const bears = area * (bending.get(a.of) ?? 0) * share * (a.grain && Math.abs(dot(a.grain, toward)) < ALIKE ? beside : 1);
    return { pull: bears, slide: bears };
  }
  return each ? { pull: each.pull * count, slide: each.slide * count } : { pull: wide.pull * area, slide: wide.slide * area };
}

/** One line of `held`, checked: `fits(a, b)` says whether it is about two pieces, `b` null for the ground. */
function heldLine(line, i, { ways, pieces, stands, outer }) {
  const named = isObject(line) ? `held[${i}], \`${line.a}\` and \`${line.b}\`` : `held[${i}]`, read = outer.within(named);
  read.keys(line, ['a', 'b', 'by'], ['count', 'pull', 'slide', 'let_in']);
  const has = (key) => Object.hasOwn(line, key), by = read.word(line.by, 'by');
  const [isA, isB] = ['a', 'b'].map((side) => {
    const name = read.word(line[side], side);
    if (name === GROUND) {
      if (stands !== 'ground') read.wrong("a loose thing isn't held by the ground");
      return (piece) => piece === null;
    }
    if (!pieces.some((piece) => piece.name === name || piece.entry === name)) read.wrong(`no piece or entry of \`pieces\` is called \`${name}\``);
    return (piece) => piece !== null && (piece.name === name || piece.entry === name);
  });
  if (line.a === GROUND && line.b === GROUND) read.wrong('one of the two must be a piece');
  if (has('let_in') && line.let_in !== true) read.wrong('`let_in` must be true, or left out');
  const not = (keys, why) => { const extra = keys.filter(has); if (extra.length) read.wrong(`${quoted(extra)} can't be there: ${why}`); };
  let bears = () => null;
  if (by === NOTHING) not(['count', 'pull', 'slide'], '`nothing` holds nothing');
  else if (Object.hasOwn(ways, by)) {
    const way = ways[by];
    not(['pull', 'slide'], `fastenings.json says what \`${by}\` bears. Use another word to say it here`);
    if (!way.each) not(['count'], `\`${by}\` goes by area`);
    const count = has('count') ? read.whole(line.count, 'count', 1, 1e6) : way.count;
    bears = (face, pair) => strength(way, face, pair, count);
  } else {
    not(['count'], `\`${by}\` isn't a way in fastenings.json, so \`pull\` and \`slide\` say what the whole face bears`);
    for (const key of ['pull', 'slide']) {
      if (!has(key)) read.wrong(`\`${by}\` isn't a way in fastenings.json. Use ${quoted([...Object.keys(ways), NOTHING])}, or say \`pull\` and \`slide\` in newtons`);
      if (!Number.isFinite(line[key]) || line[key] < 0) read.wrong(`\`${key}\` is ${JSON.stringify(line[key])}; it must be 0 newtons or more`);
    }
    bears = () => ({ pull: line.pull, slide: line.slide });
  }
  return { read, by, bears, letIn: line.let_in === true, found: false, fits: (a, b) => isA(a) && isB(b) || isA(b) && isB(a) };
}

/**
 * The fastenings on all faces of `pairs`. Marks a pair that is apart on purpose, or let in, with `apart` and `letIn`.
 */
export function fasten({ pieces, stands, pairs, held, tables, outer }) {
  const { ways } = tables;
  if (held !== undefined && !Array.isArray(held)) outer.wrong('`held` must be a list in [ ]');
  const lines = (held ?? []).map((line, i) => heldLine(line, i, { ways, pieces, stands, outer }));
  const fastenings = [];
  for (const pair of pairs) {
    const a = pieces[pair.a], b = pair.b === null ? null : pieces[pair.b], about = lines.filter((line) => line.fits(a, b)), last = about.at(-1);
    for (const line of about) line.found = true;
    pair.letIn = about.some((line) => line.letIn);
    pair.apart = last?.by === NOTHING;
    if (pair.apart) continue;
    for (const face of pair.faces) {
      const { at, toward, area } = face;
      const by = last?.by ?? byTable(tables, a, b, { toward });
      if (by !== NOTHING) fastenings.push({ a: a.name, b: b?.name ?? GROUND, by, at, toward, area, ...(last ? last.bears : (...on) => strength(ways[by], ...on))(face, { a, bending: tables.bending }) });
    }
  }
  const idle = lines.find((line) => !line.found);
  if (idle) idle.read.wrong('they touch nowhere, so nothing can hold there');
  return fastenings;
}

/** What was found, for people: `13 floor, each on 2 beam, by iron nail`. */
export function told(pieces, fastenings) {
  const entry = new Map(pieces.map((piece) => [piece.name, piece.entry])), size = Map.groupBy(pieces, (piece) => piece.entry);
  const groups = new Map();
  for (const { a, b, by } of fastenings) {
    let one = [entry.get(a), a], other = [entry.get(b) ?? GROUND, b];
    if (b !== GROUND && size.get(other[0]).length > size.get(one[0]).length) [one, other] = [other, one];
    const key = JSON.stringify([one[0], other[0], by]), group = groups.get(key) ?? groups.set(key, new Map()).get(key);
    const note = (x, y) => (group.get(x) ?? group.set(x, new Set()).get(x)).add(y);
    note(one[1], other[1]);
    if (one[0] === other[0]) note(other[1], one[1]);
  }
  return [...groups].map(([key, group]) => {
    const [one, other, by] = JSON.parse(key), all = size.get(one).length, counts = [...group.values()].map((set) => set.size);
    const least = Math.min(...counts), most = Math.max(...counts);
    return `${group.size < all ? `${group.size} of ${all}` : all} ${one}, each on ${other === GROUND ? 'the ground' : `${least === most ? least : `${least} to ${most}`} ${other}`}, by ${by}`;
  });
}
