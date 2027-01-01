// The cart, the gate and the post on ropes that the simulation's test reads are what the cooker makes of their files today.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { build } from '../src/pieces.mjs';

const repo = (path) => new URL(`../../../${path}`, import.meta.url), FOLDER = 'sandboxes/land/tests/moving/';

test('the committed cart, gate and post are up to date', () => {
  const wanted = new Map(['cart', 'gate', 'held-post'].flatMap((name) => build(readFileSync(repo(`tools/cooker/${name}.build.json`), 'utf8')).objects.map(({ file, text }) => [`${file}.pieces.ron`, text])));
  assert.deepEqual(readdirSync(repo(FOLDER)).filter((file) => file.endsWith('.pieces.ron')).sort(), [...wanted.keys()].sort());
  for (const [file, text] of wanted) assert.equal(readFileSync(repo(FOLDER + file), 'utf8'), text, `${file}: cook it again, see sandboxes/land/tests/moving.rs`);
});
