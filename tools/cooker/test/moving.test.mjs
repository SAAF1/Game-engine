// The cart, the gate, the post on ropes and the ship's mast that the simulation's test reads are what the cooker makes of their files today.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { markOf } from '../src/cook.mjs';
import { build } from '../src/pieces.mjs';

const repo = (path) => new URL(`../../../${path}`, import.meta.url), FOLDER = 'sandboxes/land/tests/moving/';

test('the committed cart, gate, post and mast are up to date', () => {
  const wanted = new Map(['cart', 'gate', 'held-post', 'ship-mast'].flatMap((name) => build(readFileSync(repo(`tools/cooker/${name}.build.json`), 'utf8')).objects.map(({ file, text }) => [`${file}.pieces.ron`, text])));
  assert.deepEqual(readdirSync(repo(FOLDER)).filter((file) => file.endsWith('.pieces.ron')).sort(), [...wanted.keys()].sort());
  for (const [file, text] of wanted) assert.equal(readFileSync(repo(FOLDER + file), 'utf8'), text, `${file}: cook it again, see sandboxes/land/tests/moving.rs`);
});

test('a picture carries the mark of its list, the same that eng-assets works out', () => {
  assert.equal(markOf('abc'), 0x1a47e90b);
});
