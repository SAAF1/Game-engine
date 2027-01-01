// A thing as a list of single pieces: `<name>.build.json` in, `<name>.pieces.ron` out. docs/specs/MODELS.md.
// A plain function: no files, clock or network in here, so that one day a thing can be made while somebody plays.
import { layCourses } from './courses.mjs';
import { add, cross, sub, unit } from './detail.mjs';
import { piecesText } from './manifest.mjs';
import { CookError } from './read.mjs';

/** A turned piece has so many sides: at a radius of half a metre it is 1 cm flat. */
const SIDES = 16;
/** Kept in 16 bits by the picture. */
const MOST = 65536;
/** Steps of docs/specs/MODELS.md that aren't built. Refused aloud, so that nobody thinks they work. */
const LATER = { trim: 'step 3', moves: 'step 4', held: 'step 2' };
const ALWAYS = ['of', 'look'], REPEATS = ['row', 'mirror', 'grain'];

const SHAPES = {
  stick: { needs: ['wide', 'thick'], may: REPEATS, lay: stick },
  block: { needs: ['thick', 'at'], may: ['along', ...REPEATS], lay: block },
  turned: { needs: ['at', 'along'], may: REPEATS, lay: turned },
  courses: { needs: ['thick'], may: ['grain'], lay: layCourses },
};

const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k);
const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value);
const quoted = (words) => words.map((word) => `\`${word}\``).join(', ');

/** Checks single values, and says in which piece one is wrong. */
class Reader {
  constructor(place) { this.place = place; }
  wrong(message) { throw new CookError(`${this.place}: ${message}`); }
  within(place) { return new Reader(`${this.place}, ${place}`); }
  /** All of `needs`, and nothing that is in neither list. */
  keys(value, needs, may = []) {
    if (!isObject(value)) this.wrong('must be a list of settings in { }');
    for (const key of Object.keys(value)) {
      if (Object.hasOwn(LATER, key)) this.wrong(`\`${key}\` isn't built yet; it comes with ${LATER[key]} of docs/specs/MODELS.md`);
      if (!needs.includes(key) && !may.includes(key)) this.wrong(`unknown setting \`${key}\`. Use ${quoted([...needs, ...may])}`);
    }
    const missing = needs.filter((key) => !Object.hasOwn(value, key));
    if (missing.length) this.wrong(`${quoted(missing)} is missing`);
  }
  word(value, what) {
    if (typeof value !== 'string' || !value.trim()) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a word`);
    return value;
  }
  above0(value, what) {
    if (!Number.isFinite(value) || value < 1e-5) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a number above 0`);
    return value;
  }
  whole(value, what, least, most) {
    if (!Number.isInteger(value) || value < least || value > most) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a whole number from ${least} to ${most}`);
    return value;
  }
  numbers(value, what, count) {
    if (!Array.isArray(value) || value.length !== count || !value.every(Number.isFinite)) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be ${count} numbers in [ ]`);
    return value;
  }
  /** A list of points, each of `count` numbers. */
  points(value, what, count, least) {
    if (!Array.isArray(value) || value.length < least) this.wrong(`\`${what}\` must be a list of ${least} or more points`);
    return value.map((point, i) => this.numbers(point, `${what}[${i}]`, count));
  }
  direction(value, what) {
    const way = this.numbers(value, what, 3);
    if (length(way) < 1e-6) this.wrong(`\`${what}\` has no length, so it is no direction`);
    return unit(way);
  }
}

/** Right and up for somebody who looks against `along`. Where that is straight up or down, right is +X. */
function across(along) {
  const right = Math.abs(along[1]) > 1 - 1e-9 ? [1, 0, 0] : unit(cross([0, 1, 0], along));
  return [right, cross(along, right)];
}

/** The turn, as [x, y, z, w], that brings X, Y and Z to three directions square to each other. */
function turnOf(x, y, z) {
  const q = [y[2] - z[1], z[0] - x[2], x[1] - y[0], 1 + x[0] + y[1] + z[2]];
  if (q[3] < 1) {
    // Half a turn, or nearly. The largest of the other three is far from 0 then.
    const m = [x, y, z], own = m.map((v, k) => v[k]), k = own.indexOf(Math.max(...own)), [i, j] = [(k + 1) % 3, (k + 2) % 3];
    q[3] = q[k];
    q[k] = 1 + own[k] - own[i] - own[j];
    q[i] = m[k][i] + m[i][k];
    q[j] = m[k][j] + m[j][k];
  }
  return scale(q, 1 / length(q));
}

function stick(piece, read) {
  const path = read.points(piece.stick, 'stick', 3, 2);
  if (path.length > 2) read.wrong("a `stick` with more than two points bends, and that isn't built yet; it comes with step 7 of docs/specs/MODELS.md");
  const [from, to] = path, long = length(sub(to, from));
  if (long < 1e-5) read.wrong('the `stick` ends where it begins');
  const along = unit(sub(to, from)), [right, up] = across(along);
  const half = [read.above0(piece.wide, 'wide') / 2, read.above0(piece.thick, 'thick') / 2, long / 2];
  return [{ grain: along, solid: [{ box: { at: scale(add(from, to), 0.5), half, turn: turnOf(right, up, along) } }] }];
}

function block(piece, read) {
  const outline = read.points(piece.block, 'block', 2, 3), thick = read.above0(piece.thick, 'thick'), at = read.numbers(piece.at, 'at', 3);
  const along = Object.hasOwn(piece, 'along') ? read.direction(piece.along, 'along') : [0, 0, 1];
  // Without dents every corner turns the same way, and all together turn round once.
  const turns = outline.map((b, i) => {
    const a = outline.at(i - 1), c = outline[(i + 1) % outline.length], u = [b[0] - a[0], b[1] - a[1]], v = [c[0] - b[0], c[1] - b[1]];
    return Math.atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
  });
  const all = turns.reduce((sum, turn) => sum + turn, 0), dent = turns.findIndex((turn) => !(turn * Math.sign(all) > 1e-6));
  if (dent >= 0) read.wrong(`the outline of the \`block\` has a dent, or no corner, at [${outline[dent]}]. Leave that point out, or make two pieces`);
  if (Math.abs(all) > 2 * Math.PI + 1e-3) read.wrong('the outline of the `block` crosses itself');
  const [right, up] = across(along), corner = ([x, y], z) => add(add(add(at, right, x), up, y), along, z);
  return [{ grain: null, solid: [{ hull: [-thick / 2, thick / 2].flatMap((z) => outline.map((p) => corner(p, z))) }] }];
}

function turned(piece, read) {
  const profile = read.points(piece.turned, 'turned', 2, 2), at = read.numbers(piece.at, 'at', 3), along = read.direction(piece.along, 'along');
  const [right, up] = across(along);
  const ring = ([distance, radius]) => Array.from({ length: radius ? SIDES : 1 }, (_, i) => {
    const angle = (2 * Math.PI * i) / SIDES;
    return add(add(add(at, along, distance), right, radius * Math.cos(angle)), up, radius * Math.sin(angle));
  });
  const solid = profile.slice(1).map((end, i) => {
    const start = profile[i];
    if (!(end[0] - start[0] > 1e-5)) read.wrong(`\`turned\`: the distances must grow, and ${end[0]} comes after ${start[0]}`);
    if (start[1] < 0 || end[1] < 0 || start[1] + end[1] < 1e-5) read.wrong('`turned`: a radius is below 0, or 0 twice in a row');
    return { hull: [...ring(start), ...ring(end)] };
  });
  return [{ grain: null, solid }];
}

const moved = (solid, by) => solid.map(({ box, hull }) => (box ? { box: { ...box, at: add(box.at, by) } } : { hull: hull.map((p) => add(p, by)) }));

/** The other side of 0 on one axis. A box looks the same in the mirror, so only its turn changes. */
function mirrored({ grain, solid }, axis) {
  const flip = (p) => p.map((v, k) => (k === axis ? -v : v)), turn = (q) => q.map((v, k) => (k === axis || k === 3 ? v : -v));
  return { grain: grain && flip(grain), solid: solid.map(({ box, hull }) => (box ? { box: { ...box, at: flip(box.at), turn: turn(box.turn) } } : { hull: hull.map(flip) })) };
}

/** First the row, then all of it again in the mirror. */
function repeated(one, piece, read) {
  let all = [one];
  if (Object.hasOwn(piece, 'row')) {
    const row = read.within('`row`');
    row.keys(piece.row, ['count', 'step']);
    const count = row.whole(piece.row.count, 'count', 1, MOST), step = row.numbers(piece.row.step, 'step', 3);
    if (length(step) < 1e-5) row.wrong('`step` has no length, so all would lie in one place');
    all = Array.from({ length: count }, (_, i) => ({ ...one, solid: moved(one.solid, scale(step, i)) }));
  }
  if (Object.hasOwn(piece, 'mirror')) {
    const axis = ['x', 'y', 'z'].indexOf(piece.mirror);
    if (axis < 0) read.wrong(`\`mirror\` is ${JSON.stringify(piece.mirror)}; it must be "x", "y" or "z"`);
    all = [...all, ...all.map((each) => mirrored(each, axis))];
  }
  return all;
}

/** All pieces of one entry of the file. */
function laid(name, piece) {
  const read = new Reader(`piece \`${name}\``);
  if (!/^[a-z][\w-]*( [\w-]+)*$/i.test(name) || name === 'ground') read.wrong("a name begins with a letter, goes on with letters, digits, `_`, `-` and single spaces, and isn't `ground`");
  if (!isObject(piece)) read.wrong('must be a list of settings in { }');
  const kinds = Object.keys(SHAPES).filter((kind) => Object.hasOwn(piece, kind));
  if (kinds.length !== 1) read.wrong(`needs exactly one shape out of ${quoted(Object.keys(SHAPES))}, and has ${kinds.length ? quoted(kinds) : 'none'}`);
  const [kind] = kinds, { needs, may, lay } = SHAPES[kind];
  read.keys(piece, [kind, ...needs, ...ALWAYS], may);
  const of = read.word(piece.of, 'of'), look = read.word(piece.look, 'look');
  const told = Object.hasOwn(piece, 'grain') && { grain: piece.grain === null ? null : read.direction(piece.grain, 'grain') };
  const all = lay(piece, read).flatMap((one) => repeated({ ...one, ...told }, piece, read));
  return all.map((one, i) => ({ name: all.length === 1 ? name : `${name}/${i}`, of, look, ...one }));
}

/** JSON keeps only the last of two settings with the same name, and would lose a piece in silence. */
function refuseTwice(text, read) {
  const open = [];
  for (const [token] of text.matchAll(/"(?:[^"\\]|\\.)*"\s*:?|[{}]/g)) {
    if (token === '{') open.push(new Set());
    else if (token === '}') open.pop();
    else if (token.endsWith(':')) {
      const key = JSON.parse(token.slice(0, -1)), known = open.at(-1);
      if (known.has(key)) read.wrong(`\`${key}\` is there twice in the same { }; rename or remove one`);
      known.add(key);
    }
  }
}

/** Makes the pieces that the text of a `.build.json` lists. `text` in the result is the `.pieces.ron`. */
export function build(source) {
  const read = new Reader('the list of pieces');
  let list;
  try { list = JSON.parse(source); } catch (error) { read.wrong(error.message); }
  refuseTwice(source, read);
  read.keys(list, ['name', 'stands', 'pieces']);
  const { name, stands } = list;
  if (typeof name !== 'string' || !/^[\w-]+$/.test(name)) read.wrong('`name` must have only letters, digits, `_` and `-`, as the file is called so');
  if (!['ground', 'loose'].includes(stands)) read.wrong(`\`stands\` is ${JSON.stringify(stands)}; it must be "ground" or "loose"`);
  if (!isObject(list.pieces) || !Object.keys(list.pieces).length) read.wrong('`pieces` must be a list in { } with at least one piece');
  const pieces = Object.entries(list.pieces).flatMap(([each, piece]) => laid(each, piece));
  if (pieces.length > MOST) read.wrong(`it has ${pieces.length} pieces; at most ${MOST} fit`);
  return { name, stands, pieces, text: piecesText(pieces) };
}
