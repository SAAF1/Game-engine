// A thing as a list of single pieces: `<name>.build.json` in, `<name>.pieces.ron` out. docs/specs/MODELS.md.
// A plain function: no files, clock or network in here, so that one day a thing can be made while somebody plays.
import { floatOf } from './floats.mjs';
import { bodyOf, check, readExpected } from './checks.mjs';
import { isBent, layBent, squared, toTheLeft } from './bent.mjs';
import { layCourses, wallOpenings } from './courses.mjs';
import { isReadSide, layBoards, readSide } from './boards.mjs';
import { layLump } from './lump.mjs';
import { isMoulded, moulded } from './mould.mjs';
import { layRibs, laySkin } from './skin.mjs';
import { coatsFrom } from './coats.mjs';
import { add, cross, sub, unit } from './detail.mjs';
import { dressOf } from './dress.mjs';
import { GROUND, fasten, pairsOf, told } from './fastenings.mjs';
import { piecesText } from './manifest.mjs';
import { inMirror, partObjects, readMoves, stepped } from './moves.mjs';
import { readRope, ropeJoints, ropeMoves } from './ropes.mjs';
import { Reader, isObject, quoted } from './reader.mjs';
import { TABLES } from './tables.mjs';

/** A turned piece has so many sides: at a radius of half a metre it is 1 cm flat. */
const SIDES = 16;
/** Kept in 16 bits by the picture. */
const MOST = 65536;
const ALWAYS = ['of', 'look'], REPEATS = ['row', 'mirror', 'grain', 'trim', 'moves'], DRESS = ['craft', 'age', 'load', 'coats'];

const SHAPES = {
  stick: { needs: ['wide', 'thick'], may: ['facing', ...REPEATS], lay: stick },
  block: { needs: ['thick', 'at'], may: ['along', ...REPEATS], lay: block },
  turned: { needs: ['at', 'along'], may: REPEATS, lay: turned },
  lump: { needs: [], may: REPEATS, lay: layLump },
  skin: { needs: ['thick'], may: ['mirror', 'grain'], lay: laySkin },
  ribs: { needs: ['wide', 'thick'], may: ['mirror', 'grain'], lay: layRibs },
  courses: { needs: ['thick'], may: ['grain'], lay: layCourses },
  boards: { needs: ['thick'], may: ['grain'], lay: (piece, read) => layBoards(piece, read, turnOf) },
};

const length = (v) => Math.hypot(...v), scale = (v, k) => v.map((c) => c * k);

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
  if (isBent(piece, path)) return [layBent(piece, path, read, across)];
  const [from, to] = path, long = length(sub(to, from));
  if (long < 1e-5) read.wrong('the `stick` ends where it begins');
  const along = unit(sub(to, from)), told = Object.hasOwn(piece, 'facing') && squared(read.direction(piece.facing, 'facing'), along);
  if (told === null) read.wrong('`facing` points along the `stick`');
  const [right, up] = told ? [cross(told, along), told] : across(along);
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
  return [{ grain: null, solid, turned: { at, along, right, up, profile } }];
}

const moved = (solid, by) => solid.map(({ box, hull }) => (box ? { box: { ...box, at: add(box.at, by) } } : { hull: hull.map((p) => add(p, by)) }));

/** The same a step further: the solid, how it was turned, and its trim. */
export const shifted = (one, by) => ({
  ...one, solid: moved(one.solid, by), ...(one.turned && { turned: { ...one.turned, at: add(one.turned.at, by) } }), ...(one.rings && { rings: one.rings.map((ring) => ring.map((p) => add(p, by))) }), ...(one.trim && { trim: one.trim.map((each) => shifted(each, by)) }),
  ...(one.moves && { moves: stepped(one.moves, by) }),
});

/** The other side of 0 on one axis. A box looks the same in the mirror, so only its turn changes. */
function mirrored({ grain, solid, turned, rings, trim, moves, ...rest }, axis) {
  const flip = (p) => p.map((v, k) => (k === axis ? -v : v)), turn = (q) => q.map((v, k) => (k === axis || k === 3 ? v : -v));
  return {
    ...rest, grain: grain && flip(grain), solid: solid.map(({ box, hull }) => (box ? { box: { ...box, at: flip(box.at), turn: turn(box.turn) } } : { hull: hull.map(flip) })),
    ...(turned && { turned: { ...turned, at: flip(turned.at), along: flip(turned.along), right: flip(turned.right), up: flip(turned.up) } }), ...(rings && { rings: toTheLeft(rings.map((ring) => ring.map(flip))) }), ...(trim && { trim: trim.map((each) => mirrored(each, axis)) }),
    ...(moves && { moves: inMirror(moves, flip) }),
  };
}

/** First the row, then all of it again in the mirror. */
function repeated(one, piece, read, { shift, flip } = { shift: shifted, flip: mirrored }) {
  let all = [one];
  if (Object.hasOwn(piece, 'row')) {
    const row = read.within('`row`');
    row.keys(piece.row, ['count', 'step']);
    const count = row.whole(piece.row.count, 'count', 1, MOST), step = row.numbers(piece.row.step, 'step', 3);
    if (length(step) < 1e-5) row.wrong('`step` has no length, so all would lie in one place');
    all = Array.from({ length: count }, (_, i) => shift(one, scale(step, i)));
  }
  if (Object.hasOwn(piece, 'mirror')) {
    const axis = ['x', 'y', 'z'].indexOf(piece.mirror);
    if (axis < 0) read.wrong(`\`mirror\` is ${JSON.stringify(piece.mirror)}; it must be "x", "y" or "z"`);
    all = [...all, ...all.map((each) => flip(each, axis))];
  }
  return all;
}

/** What is only drawn: shapes of their own look, without solid or weight, that go where their piece goes. */
function trimOf(list, outer) {
  if (!Array.isArray(list)) outer.wrong('`trim` must be a list in [ ]');
  return list.flatMap((shape, i) => {
    const read = outer.within(`trim[${i}]`), { kind, needs, lay } = shapeOf(shape, read, ['stick', 'block', 'turned']);
    read.keys(shape, [kind, ...needs, 'look'], ['row', ...(kind === 'block' ? ['along'] : kind === 'stick' ? ['facing'] : [])]);
    const look = read.word(shape.look, 'look');
    return lay(shape, read).flatMap((one) => repeated({ ...one, look }, shape, read));
  });
}

/** Which one of `kinds` it is, and what belongs to that. */
function shapeOf(piece, read, kinds) {
  if (!isObject(piece)) read.wrong('must be a list of settings in { }');
  const has = Object.keys(SHAPES).filter((kind) => Object.hasOwn(piece, kind));
  if (has.length !== 1 || !kinds.includes(has[0])) read.wrong(`needs exactly one shape out of ${quoted(kinds)}, and has ${has.length ? quoted(has) : 'none'}`);
  return { kind: has[0], ...SHAPES[has[0]] };
}

/** All pieces of one entry of the file. */
function laid(name, piece, entries) {
  const read = new Reader(`piece \`${name}\``);
  nameOf(name, read);
  const { kind, needs, may, lay } = shapeOf(piece, read, Object.keys(SHAPES));
  read.keys(piece, [kind, ...needs, ...ALWAYS], [...may, ...DRESS]);
  const of = read.word(piece.of, 'of'), look = read.word(piece.look, 'look');
  const told = Object.hasOwn(piece, 'grain') && { grain: piece.grain === null ? null : read.direction(piece.grain, 'grain') };
  const trim = Object.hasOwn(piece, 'trim') && { trim: trimOf(piece.trim, read) };
  const ones = lay(piece, read, name, entries).map((one) => repeated({ ...one, ...told, ...trim, ...(Object.hasOwn(piece, 'moves') && { moves: readMoves(piece.moves, one.turned, read) }) }, piece, read));
  // One whole lump after the other, each with its number: its chunks hold each other.
  const all = ones[0].flatMap((_, copy) => ones.map((copies) => ({ ...copies[copy], ...(kind === 'lump' && { lump: copy }) })));
  return numbered(name, all).map((one) => ({ name: one.name, entry: name, of, look, ...one }));
}
const numbered = (name, all) => all.map((one, i) => ({ ...one, name: all.length === 1 ? name : `${name}/${i}` }));
function nameOf(name, read) {
  if (!/^[a-z][\w-]*( [\w-]+)*$/i.test(name) || name === GROUND) read.wrong("a name begins with a letter, goes on with letters, digits, `_`, `-` and single spaces, and isn't `ground`");
}

/** All ropes that the file lists, each with its name. */
function ropesOf(list, outer) {
  if (!isObject(list)) outer.wrong('`ropes` must be a list in { }');
  return Object.entries(list).flatMap(([name, rope]) => {
    const read = outer.within(`rope \`${name}\``);
    nameOf(name, read);
    return numbered(name, repeated(readRope(rope, read), rope, read, ropeMoves));
  });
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

/** The text, read and laid out. `models`: the triangles of the finished ones that it reads. */
function laidOut(source, models) {
  const read = new Reader('the list of pieces');
  let list;
  try { list = JSON.parse(source); } catch (error) { read.wrong(error.message); }
  refuseTwice(source, read);
  read.keys(list, ['name', 'stands', 'pieces'], ['held', 'ropes', 'expect', 'craft', 'age', 'repairs', 'coats', 'floats']);
  const { name, stands } = list;
  if (typeof name !== 'string' || !/^[\w-]+$/.test(name)) read.wrong('`name` must have only letters, digits, `_` and `-`, as the file is called so');
  if (!['ground', 'loose'].includes(stands)) read.wrong(`\`stands\` is ${JSON.stringify(stands)}; it must be "ground" or "loose"`);
  if (Object.hasOwn(list, 'floats')) {
    if (list.floats !== true) read.wrong(`\`floats\` is ${JSON.stringify(list.floats)}; it can only be true. Leave it out if it doesn't float`);
    if (stands === 'ground') read.wrong('it `stands` on the "ground", so it can\'t have `floats`');
  }
  if (!isObject(list.pieces) || !Object.keys(list.pieces).length) read.wrong('`pieces` must be a list in { } with at least one piece');
  const readings = {}, shaped = Object.entries(list.pieces).filter(([, piece]) => isMoulded(piece) || isReadSide(piece)).map(([each, piece]) => {
    const { piece: made, reading, said } = (isMoulded(piece) ? moulded : readSide)(piece, models, new Reader(`piece \`${each}\``));
    list.pieces[each] = made;
    readings[each] = reading;
    return `${each}: ${said}`;
  });
  const pieces = Object.entries(list.pieces).flatMap(([each, piece]) => laid(each, piece, list.pieces));
  if (pieces.length > MOST) read.wrong(`it has ${pieces.length} pieces; at most ${MOST} fit`);
  return { name, stands, pieces, list, read, readings, shaped };
}

/** The finished models that the text reads from. None if it can't be read at all, which `build` says better. */
export function modelsIn(source) {
  try { return [...new Set(Object.values(JSON.parse(source).pieces).flatMap((piece) => (isMoulded(piece) ? [piece.skin.sections.model] : isReadSide(piece) ? [piece.boards.model] : [])))].filter((name) => typeof name === 'string'); } catch { return []; }
}

/** Lays the pieces that the text of a `.build.json` lists, and doesn't ask whether they fit together. */
export function lay(source, models = {}) {
  const { name, stands, pieces } = laidOut(source, models);
  return { name, stands, pieces };
}

/**
 * Makes all of it: the pieces, what holds them, their `mass` in kg, and `said`, what was found in words. Refuses a model
 * with a fault. `objects` and `joints`: one object, or more if something `moves`. `text` is the `.pieces.ron` of the one
 * that stays. `tables`: strengths and materials, as in tables.mjs.
 * `models`: by the name of each finished model that it reads, its triangles, three corners each. `readings`: what was read.
 */
export function build(source, tables = TABLES, models = {}) {
  const { name, stands, pieces, list, read, readings, shaped } = laidOut(source, models), bodies = pieces.map(bodyOf);
  const masses = pieces.map((piece, i) => {
    const density = tables.density.get(piece.of);
    if (!density) new Reader(`piece \`${piece.name}\``).wrong(`no material is called \`${piece.of}\`. Use ${quoted([...tables.density.keys()])}`);
    return bodies[i].volume * density;
  });
  const wanted = readExpected(list.expect, pieces, read), pairs = pairsOf(bodies, stands);
  const parted = partObjects({ name, stands, pieces, bodies, fastenings: fasten({ pieces, stands, pairs, held: list.held, tables, outer: read }), outer: read });
  const { fastenings, home, turns = [] } = parted, number = new Map(pieces.map((piece, i) => [piece.name, i]));
  const objects = parted.objects.map(({ members, ...object }, k) => {
    const back = scale(object.origin, -1), stays = object.origin.every((v) => v === 0);
    const own = members.map((i) => (stays ? pieces[i] : shifted(pieces[i], back)));
    const holds = fastenings.filter(({ a }) => home[number.get(a)] === k).map((each) => (stays ? each : { ...each, at: add(each.at, back) }));
    return { ...object, pieces: own, fastenings: holds, mass: members.reduce((sum, i) => sum + masses[i], 0), text: piecesText(own, holds) };
  });
  const ropes = ropeJoints(Object.hasOwn(list, 'ropes') ? ropesOf(list.ropes, read) : [], { ...parted, name, stands, pieces, bodies, outer: read }), joints = [...parted.joints, ...ropes];
  const dressed = dressOf(list, pieces, read), coats = coatsFrom(list, pieces, undefined, read);
  for (const object of objects) for (const [key, all] of Object.entries({ dress: dressed, coats })) object[key] = object.pieces.map((piece) => all[number.get(piece.name)]);
  const twice = joints.find((joint, i) => joints.findIndex((other) => other.name === joint.name) !== i);
  if (twice) read.wrong(`two joints are called \`${twice.name}\`; rename one`);
  const wallsOpen = Object.entries(list.pieces).flatMap(([each, piece]) => (Object.hasOwn(piece, 'courses') ? wallOpenings(piece, new Reader(`piece \`${each}\``)) : []));
  const mass = masses.reduce((sum, each) => sum + each, 0);
  check({ pieces, bodies, masses, mass, stands, pairs, fastenings, wanted, wallOpenings: wallsOpen, objects, home }, read);
  const float = list.floats && floatOf(bodies.filter((_, i) => home[i] === 0), mass, read);
  const floats = float ? [`floats at y = ${float.level.toFixed(3)}${float.entry === null ? '' : `, and the sea comes in at y = ${float.entry.toFixed(3)}`}`] : [];
  return { name, stands, pieces, fastenings, mass, ...(float && { float }), readings, said: [...shaped, ...floats, ...told(pieces, fastenings), ...turns, ...ropes.map(({ name: called, a, b, longest }) => `${called}: a rope of ${longest.toFixed(2)} m from ${a} to ${b}`)], text: objects[0].text, wanted, objects, joints };
}
