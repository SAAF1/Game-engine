// The rowing boat that the simulation's test reads is what the cooker makes of its file today.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cookPieces } from '../src/cook.mjs';
import { build } from '../src/pieces.mjs';
import { folder } from './helpers.mjs';

const SOURCE = fileURLToPath(new URL('../boat.build.json', import.meta.url));
const FIXTURES = new URL('../../../sandboxes/land/tests/boat/', import.meta.url);

test('the boat that the simulation reads is up to date', async (t) => {
  const out = folder(t), cooked = (file) => /\.(pieces|model)\.ron$/.test(file);
  await cookPieces(SOURCE, out);
  const wanted = readdirSync(out).filter(cooked).sort();
  assert.deepEqual(wanted, ['boat.model.ron', 'boat.pieces.ron']);
  assert.deepEqual(readdirSync(FIXTURES).filter(cooked).sort(), wanted);
  for (const file of wanted) assert.equal(readFileSync(new URL(file, FIXTURES), 'utf8'), readFileSync(join(out, file), 'utf8'), `${file}: cook it again, see sandboxes/land/tests/boat.rs`);
});

/** The boat's file with one thing changed in it. */
const changed = (how) => {
  const file = JSON.parse(readFileSync(SOURCE, 'utf8'));
  how(file);
  return () => build(JSON.stringify(file));
};

test('with ribs missing the boat is refused', () => {
  assert.throws(changed((file) => { file.pieces.rib.ribs.every = 0.36; file.held.length = 1; }), /count.*rib/s);
});

test('light through her side is found: it is only her open top that lets it in', () => {
  assert.throws(changed(({ expect }) => { expect.closed.openings = []; }), /not closed/);
  assert.throws(changed(({ pieces, expect }) => { delete pieces.transom; expect.mass = [100, 150]; }), /not closed/);
});
