// "Too little variety" in README.md, "Craft and age".
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { cookPieces } from '../src/cook.mjs';
import { checkVariety, dress } from '../src/dress.mjs';
import { lay } from '../src/pieces.mjs';
import { glbJson, newIO } from '../src/read.mjs';
import { folder, refused } from './helpers.mjs';

const wall = (stone = {}, model = {}) => JSON.stringify({ name: 'try', stands: 'ground', ...model, pieces: { stone: { courses: { path: [[0, 0], [2.412, 0]], rows: 5, stone: [0.6, 0.246], gap: 0.004 }, thick: 0.3, of: 'stone', look: 'stone', ...stone } } });
const check = (text, variation) => { const { pieces } = lay(text); checkVariety(pieces, dress(text, pieces), () => variation); };
const ALL = { repairs: [{ at: [1, 0.5, 0], within: 9 }] };

test('a wall that would look like one flat face is refused', () => {
  for (const load of [1, 6, 1000]) check(wall({ load }), 0.2);
  refused(() => check(wall({}, ALL), 0.45), 'alike', /stone/);
  for (const variation of [0, 0.04]) refused(() => check(wall({ load: 6 }), variation), 'alike', /variation/);
});

test('a few pieces, and what a machine made, may be alike', () => {
  check(wall({ craft: 'machine' }, ALL), 0);
  check(wall({ courses: { path: [[0, 0], [1.808, 0]], rows: 2, stone: [0.6, 0.246], gap: 0.004 } }, ALL), 0);
});

test('`repairs` that say nothing are refused', () => {
  refused(() => dress(wall({}, { repairs: null }), []), 'repairs', /list/);
});

test('craft, age and shade get into the file, and the cooker itself refuses a flat wall', async (t) => {
  const at = folder(t), source = join(at, 'try.build.json'), colors = async (text) => {
    writeFileSync(source, text);
    await cookPieces(source, at);
    const bytes = readFileSync(join(at, readdirSync(at).find((name) => name.endsWith('.glb')))), json = glbJson(new Uint8Array(bytes));
    // The pictures of the surfaces aren't here, and nothing looks at them.
    const resources = Object.fromEntries((json.images ?? []).map(({ uri }) => [uri, new Uint8Array()]));
    resources['@glb.bin'] = new Uint8Array(bytes.subarray(28 + bytes.readUInt32LE(12)));
    const document = await (await newIO()).readJSON({ json, resources });
    const found = new Set();
    for (const mesh of document.getRoot().listMeshes()) for (const part of mesh.listPrimitives()) {
      const list = part.getAttribute('COLOR_0');
      assert.ok(list, `${mesh.getName()} has no colors`);
      for (let i = 0; i < list.getCount(); i++) found.add(list.getElement(i, []).map((v) => Math.round(v * 255)).join());
    }
    return [...found].map((each) => each.split(',').map(Number));
  };
  const all = await colors(wall({ load: 6, age: 'ruin' }, { craft: 'rough' }));
  for (const [, age, craft, alpha] of all) assert.deepEqual([age, craft, alpha], [255, 255, 0]);
  const shades = all.map(([shade]) => shade);
  assert.ok(shades.length > 1 && Math.max(...shades) - Math.min(...shades) >= 80, `shades ${shades}`);
  for (const [, age, craft] of await colors(wall({ age: 'new', craft: 'trade' }))) assert.deepEqual([age, craft], [0, 128]);
  await assert.rejects(colors(wall({}, ALL)), /alike/);
});
