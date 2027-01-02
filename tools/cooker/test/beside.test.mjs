// A scenario in the repo can be played by anybody: it and the small text about each of its models are as the cooker writes them today.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cookPieces, markOf } from '../src/cook.mjs';

const TESTS = new URL('../../../sandboxes/land/tests/', import.meta.url);

/** What the scene of a .glb says about itself. */
const extras = (path) => {
  const file = readFileSync(path);
  return JSON.parse(file.toString('utf8', 20, 20 + file.readUInt32LE(12))).scenes[0].extras;
};
/** The folder of materials is the same, and the way there another. */
const wayless = (text) => text.replace(/^ {4}materials: "(?:.*\/)?assets\/materials",$/m, '    materials: the folder,');

for (const folder of ['moving/', 'shed/'].map((each) => new URL(each, TESTS))) for (const name of readdirSync(folder).filter((file) => file.endsWith('.scenario.ron')).map((file) => file.slice(0, -'.scenario.ron'.length))) {
  test(`${name}'s scenario and the models beside it are up to date`, async (t) => {
    const out = mkdtempSync(join(tmpdir(), 'beside-'));
    t.after(() => rmSync(out, { recursive: true }));
    const { objects } = await cookPieces(fileURLToPath(new URL(`../${name}.build.json`, import.meta.url)), out);
    for (const { file } of objects) {
      assert.equal(readFileSync(new URL(`${file}.model.ron`, folder), 'utf8'), readFileSync(join(out, `${file}.model.ron`), 'utf8'), `${file}.model.ron: cook it again, see sandboxes/land/tests`);
      assert.deepEqual(extras(join(out, `${file}.glb`)), { pieces: markOf(readFileSync(join(out, `${file}.pieces.ron`))) }, `${file}.glb says which list it was made with`);
    }
    const [there, today] = [new URL(`${name}.scenario.ron`, folder), join(out, `${name}.scenario.ron`)].map((path) => wayless(readFileSync(path, 'utf8')));
    assert.match(today, /materials: the folder,/);
    assert.equal(there, today, `${name}.scenario.ron: cook it again`);
  });
}
