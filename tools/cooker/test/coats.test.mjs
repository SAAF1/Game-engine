// What lies thinly on a surface. Written before the code: the answers come from the two READMEs, worked out by hand.
import assert from 'node:assert/strict';
import { cpSync, mkdirSync, readFileSync, readdirSync, realpathSync, symlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { coatsOf, listCoats, readCoat } from '../src/coats.mjs';
import { draw } from '../src/draw.mjs';
import { lay } from '../src/pieces.mjs';
import { glbJson } from '../src/read.mjs';
import { folder, refused } from './helpers.mjs';

const cooker = fileURLToPath(new URL('..', import.meta.url)), assets = join(cooker, '../../assets'), library = join(assets, 'surfaces');
const TAR = { about: 'Black', color: [0.02, 0.015, 0.01], roughness: 0.4, metal: 0, hides: 1, levels: 0.6, patchy: 0.2, size: 0.25, soft: 0.1, where: { all: 1 } };
const COATS = {
  tar: TAR,
  moss: { ...TAR, about: 'Green', color: [0.1, 0.2, 0.05], roughness: 1, where: { all: -0.2, joints: 0.8, foot: 1.5, high: 1.25, down: -2 } },
  soot: { ...TAR, about: 'Dust', soft: 1, where: { up: 2, edges: -0.5, runs: 0.25 } },
  lime: TAR, rust: { ...TAR, metal: 1 },
};
function write(at, coats = COATS) {
  mkdirSync(at, { recursive: true });
  for (const [name, coat] of Object.entries(coats)) writeFileSync(join(at, `${name}.coat.json`), JSON.stringify(coat));
  return at;
}
const file = (pieces, more = {}) => JSON.stringify({ name: 'try', stands: 'ground', pieces, ...more });
const post = (x, more = {}) => ({ stick: [[x, 0, 0], [x, 1, 0]], wide: 0.1, thick: 0.1, of: 'oak', look: 'spar', ...more });
const bolt = (x) => ({ trim: [{ turned: [[0, 0.06], [0.03, 0.06]], at: [x, 0.5, 0.05], along: [0, 0, 1], look: 'iron' }] });
const wall = { courses: { path: [[0, 0], [2.412, 0]], rows: 5, stone: [0.6, 0.246], gap: 0.004 }, thick: 0.3, of: 'stone', look: 'stone' };
const coated = (text, at) => coatsOf(text, lay(text).pieces, at);

test('a folder gives its coats, sorted, and nothing else that lies there', (t) => {
  const at = write(folder(t));
  writeFileSync(join(at, 'README.md'), '# Coats');
  assert.deepEqual(listCoats(at), ['lime', 'moss', 'rust', 'soot', 'tar']);
});

test('a coat may go up to its limits and no further', (t) => {
  const at = folder(t), read = (coat) => { write(at, { mine: coat }); return readCoat(at, 'mine'); };
  const limits = { roughness: [0, 1], metal: [0, 1], levels: [0, 1], patchy: [0, 1], size: [0.01, 10], soft: [0.02, 1] };
  for (const [key, [low, high]] of Object.entries(limits)) {
    for (const good of [low, high]) read({ ...TAR, [key]: good });
    for (const bad of [low - 0.001, high + 0.001, 'much']) refused(() => read({ ...TAR, [key]: bad }), key, /./);
  }
  for (const good of [0.001, 1]) read({ ...TAR, hides: good });
  for (const bad of [0, -0.1, 1.001, 'all']) refused(() => read({ ...TAR, hides: bad }), 'hides', /./);
  for (const good of [[0, 0, 0], [1, 1, 1]]) read({ ...TAR, color: good });
  for (const bad of [[0, 0], [0, 0, 0, 1], [0, 0, 1.01], [-0.01, 0, 0], ['red', 0, 0], '#ffffff', 0.5]) refused(() => read({ ...TAR, color: bad }), 'color', /./);
  for (const key of ['all', 'edges', 'joints', 'foot', 'runs', 'up', 'down']) {
    read({ ...TAR, where: { [key]: 2 } });
    read({ ...TAR, where: { all: 1, [key]: key === 'all' ? 1 : -2 } });
    for (const bad of [2.01, -2.01, 'here']) refused(() => read({ ...TAR, where: { up: 1, down: 1, [key]: bad } }), key, /./);
  }
  for (const high of [0.05, 10]) read({ ...TAR, where: { foot: 1, high } });
  for (const high of [0.04, 10.01, 'knee']) refused(() => read({ ...TAR, where: { foot: 1, high } }), 'high', /./);
  for (const where of [{}, { all: 0 }, { all: -1, foot: -0.5 }]) refused(() => read({ ...TAR, where }), 'where', /./);
});

test("each piece has the coats of its entry, or else the model's", (t) => {
  const at = write(folder(t)), tar = { name: 'tar', amount: 1, on: null };
  const text = file({
    plain: post(0, { row: { count: 2, step: [0.5, 0, 0] } }), bare: post(2, { coats: [] }), own: post(3, { coats: ['moss'] }),
    full: post(4, { coats: [{ coat: 'lime', amount: 0.25 }, 'tar', { coat: 'moss', amount: 0 }, { coat: 'soot', on: 'tar' }, { coat: 'rust', amount: 0.5, on: 'lime' }] }),
  }, { coats: ['tar'] });
  const moss = { name: 'moss', amount: 1, on: null }, full = [{ name: 'lime', amount: 0.25, on: null }, tar, { name: 'soot', amount: 1, on: 'tar' }, { name: 'rust', amount: 0.5, on: 'lime' }];
  assert.deepEqual(coated(text, at), [[tar], [tar], [], [moss], full]);
  assert.deepEqual(coated(file({ a: post(0), b: post(1) }), at), [[], []]);
  assert.deepEqual(coated(file({ a: post(0, { coats: [{ coat: 'tar', amount: 1 }] }) }), at), [[tar]]);
});

test('a wrong list is refused, on the model and on an entry', (t) => {
  const at = write(folder(t));
  const wrong = (coats, name, words = /./) => {
    refused(() => coated(file({ a: post(0) }, { coats }), at), name, words);
    refused(() => coated(file({ a: post(0, { coats }) }), at), name, words);
  };
  coated(file({ a: post(0) }, { coats: ['tar', 'moss', 'soot', 'lime'] }), at);
  wrong(['tar', 'moss', 'soot', 'lime', 'rust'], 'coats');
  // With the names that there are.
  for (const unknown of ['paint', { coat: 'paint' }]) for (const name of Object.keys(COATS)) wrong([unknown], 'paint', new RegExp(name));
  for (const again of ['tar', { coat: 'tar', amount: 0.5 }]) wrong(['tar', 'moss', again], 'tar');
  for (const amount of [-0.1, 1.1, 'half']) wrong([{ coat: 'tar', amount }], 'amount');
  // `on` a later one, itself, one that isn't in the list, and none at all.
  for (const list of [[{ coat: 'soot', on: 'tar' }, 'tar'], [{ coat: 'tar', on: 'tar' }], ['moss', { coat: 'soot', on: 'tar' }]]) wrong(list, 'tar');
  wrong(['tar', { coat: 'soot', on: 'paint' }], 'paint');
  for (const coats of ['tar', { coat: 'tar' }, [3], [{ amount: 0.5 }], [{ coat: 'tar', thick: 1 }]]) wrong(coats, 'coat');
});

function drawn(text, at) {
  const { pieces, stands } = lay(text);
  return { pieces, ...draw(pieces, { stands, library, ...(at && { coats: coatsOf(text, pieces, at) }) }) };
}
const shown = (model, level = 0) => model.document.getRoot().listNodes().filter((node) => model.levels[level].includes(node.getName()));
/** Node and material of what one sees at the finest level. */
const named = (model) => shown(model).map((node) => [node.getName(), node.getMesh().listPrimitives()[0].getMaterial().getName()]).sort();

test('each list of coats has its material, its nodes and its draws', (t) => {
  const at = write(folder(t)), soot = { coat: 'soot', amount: 0.25, on: 'tar' };
  const text = file({
    a: post(0, { coats: [] }), b: post(0.5), c: post(1, { coats: [{ coat: 'tar', amount: 1 }] }), d: post(1.5, { coats: ['tar', 'moss'] }), e: post(2, { coats: ['moss', 'tar'] }),
    f: post(2.5, { coats: ['tar', soot] }), g: post(3, { coats: ['tar', { coat: 'soot', on: 'tar' }] }), h: post(3.5, { coats: [{ coat: 'moss', amount: 0.6 }] }),
    i: post(4, { coats: [{ coat: 'moss', amount: 0 }], ...bolt(4) }), j: post(4.5, bolt(4.5)), k: post(5, { coats: [{ coat: 'tar', amount: 0.5 }] }),
  }, { coats: ['tar'] });
  const model = drawn(text, at);
  assert.deepEqual(named(model), [
    ['spar', 'spar'], ['spar_tar', 'spar+tar'], ['spar_tar_moss', 'spar+tar+moss'], ['spar_moss_tar', 'spar+moss+tar'], ['spar_tar_soot_0_25_tar', 'spar+tar+soot:0.25@tar'],
    ['spar_tar_soot_tar', 'spar+tar+soot@tar'], ['spar_moss_0_6', 'spar+moss:0.6'], ['spar_tar_0_5', 'spar+tar:0.5'], ['iron', 'iron'], ['iron_tar', 'iron+tar'],
  ].map(([node, material]) => [`${node}_0_LOD0`, `surface:${material}`]).sort());
  assert.equal(model.draws[0], 10);
  assert.deepEqual(model.levels.map((names) => names.length), model.draws);
  const materials = model.document.getRoot().listMaterials().map((m) => m.getName());
  assert.equal(new Set(materials).size, materials.length, 'the same material twice');
  assert.deepEqual(named(drawn(file({ a: post(0) }), at)), [['spar_0_LOD0', 'surface:spar']]);
});

/** All triangles of each level, seen or hidden, as text: places, normals, and what each corner knows. Sorted, whatever node they are in. */
function shapes({ document }) {
  const found = {};
  for (const node of document.getRoot().listNodes()) for (const primitive of node.getMesh()?.listPrimitives() ?? []) {
    const index = primitive.getIndices(), kind = node.getName().match(/(_hidden)?_LOD\d+$/)[0], parts = ['POSITION', 'NORMAL', 'TEXCOORD_0', 'TEXCOORD_1', 'COLOR_0'].map((name) => primitive.getAttribute(name));
    const corner = (i) => parts.map((part) => part.getElement(i, [])).join(), list = found[kind] ??= [];
    for (let i = 0; i < index.getCount(); i += 3) list.push([0, 1, 2].map((c) => corner(index.getScalar(i + c))).join('|'));
  }
  for (const list of Object.values(found)) list.sort();
  return found;
}
test('coats change no triangle and no solid', (t) => {
  const at = write(folder(t)), model = (said) => file({ stone: { ...wall, ...(said && { coats: ['lime', { coat: 'moss', amount: 0.5 }] }) }, post: post(3, bolt(3)) }, said && { coats: ['tar'] });
  const plain = drawn(model(false)), said = drawn(model(true), at);
  assert.ok(plain.levels.length > 1, 'more levels than one, or this shows little');
  assert.deepEqual([said.triangles, said.draws, said.heights], [plain.triangles, plain.draws, plain.heights]);
  assert.deepEqual(shapes(said), shapes(plain));
  assert.deepEqual(lay(model(true)).pieces.map((p) => p.solid), lay(model(false)).pieces.map((p) => p.solid));
});

/** A cooker of its own, whose `assets/coats` are ours: `cookPieces` takes no other folder. */
async function ours(t) {
  const root = folder(t), copy = join(root, 'tools/cooker');
  for (const part of ['src', 'fastenings.json', 'package.json']) cpSync(join(cooker, part), join(copy, part), { recursive: true });
  symlinkSync(realpathSync(join(cooker, 'node_modules')), join(copy, 'node_modules'));
  write(join(root, 'assets/coats'));
  for (const part of ['surfaces', 'materials']) symlinkSync(join(assets, part), join(root, 'assets', part));
  const { cookPieces } = await import(pathToFileURL(join(copy, 'src/cook.mjs')));
  return async (name, text) => {
    const out = join(root, name);
    mkdirSync(out);
    writeFileSync(join(out, 'try.build.json'), text);
    await cookPieces(join(out, 'try.build.json'), out);
    return out;
  };
}
const EIGHT = { all: 0, edges: 0, joints: 0, foot: 0, high: 0.5, runs: 0, up: 0, down: 0 };
/** What a cooked material has to know of a coat. */
function known(name, amount, on) {
  const { about, where, ...rest } = COATS[name];
  return { ...rest, where: { ...EIGHT, ...where }, amount, on };
}
const extras = (path) => glbJson(readFileSync(path)).materials.map((m) => m.extras);

test('the cooked materials know their coats, and how low the thing goes, also what moves', async (t) => {
  const cook = await ours(t), coats = ['tar', { coat: 'moss', amount: 0.6 }, { coat: 'soot', on: 'tar' }], list = [known('tar', 1, -1), known('moss', 0.6, -1), known('soot', 1, 0)];
  // The leaf hangs from 0.1 to 1.1. Its file counts from its hinge, at 0.3.
  const leaf = { stick: [[0.5, 0.1, 0], [0.5, 1.1, 0]], wide: 0.1, thick: 0.05, of: 'oak', look: 'spar', moves: { hinge_on: 'post', at: [0.45, 0.3, 0], axis: [0, 1, 0] } };
  const gate = await cook('gate', file({ post: post(0, bolt(0)), plain: post(-1, { coats: [] }), leaf }, { coats }));
  for (const end of ['glb', 'astc.glb']) {
    const all = extras(join(gate, `try.${end}`)), own = all.filter((e) => e.coats), [moving, ...more] = extras(join(gate, `try_leaf.${end}`));
    assert.deepEqual([all.length, own.length, more.length], [3, 2, 0], 'post, its bolt and a bare post; a leaf');
    for (const each of [...all, moving]) assert.ok(each.surface, 'the surface stays beside it');
    for (const [{ coats: { foot, ...rest } }, low] of [...own.map((e) => [e, 0]), [moving, -0.2]]) {
      assert.deepEqual(rest, { list });
      assert.ok(Math.abs(foot - low) < 1e-4, `${end}: foot ${foot}, not ${low}`);
    }
  }
  const high = await cook('high', file({ a: { ...post(0), stick: [[0, 0.7, 0], [0, 1.7, 0]] } }, { stands: 'loose', coats: ['tar'] }));
  assert.ok(Math.abs(extras(join(high, 'try.glb'))[0].coats.foot - 0.7) < 1e-4, 'the lowest place, not the ground');
});

test('no coats, an empty list and an amount of 0 cook to the same bytes; coats leave the solids as they are', async (t) => {
  const cook = await ours(t), entry = (more) => ({ stone: { ...wall, ...more } });
  const none = await cook('none', file(entry())), glbs = readdirSync(none).filter((name) => name.endsWith('.glb'));
  assert.equal(glbs.length, 2);
  for (const e of extras(join(none, 'try.glb'))) assert.ok(!Object.hasOwn(e, 'coats'));
  const same = { model: file(entry(), { coats: [] }), entry: file(entry({ coats: [] }), { coats: ['tar'] }), zero: file(entry({ coats: [{ coat: 'tar', amount: 0 }] })) };
  for (const [name, text] of Object.entries(same)) { const out = await cook(name, text); for (const glb of glbs) assert.ok(readFileSync(join(out, glb)).equals(readFileSync(join(none, glb))), `${name}: ${glb}`); }
  const some = await cook('some', file(entry({ coats: ['tar'] })));
  // Solids, fastenings and strengths.
  assert.equal(readFileSync(join(some, 'try.pieces.ron'), 'utf8'), readFileSync(join(none, 'try.pieces.ron'), 'utf8'));
});
