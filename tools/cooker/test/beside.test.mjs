// A scenario in the repo can be played by anybody: the small text about each of its models lies beside it, as the cooker writes it today.
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { cookPieces } from '../src/cook.mjs';

const TESTS = new URL('../../../sandboxes/land/tests/', import.meta.url);

for (const folder of ['moving/', 'shed/'].map((each) => new URL(each, TESTS))) for (const name of readdirSync(folder).filter((file) => file.endsWith('.scenario.ron')).map((file) => file.slice(0, -'.scenario.ron'.length))) {
  test(`the models of ${name} lie beside its scenario`, async (t) => {
    const out = mkdtempSync(join(tmpdir(), 'beside-'));
    t.after(() => rmSync(out, { recursive: true }));
    const { objects } = await cookPieces(fileURLToPath(new URL(`../${name}.build.json`, import.meta.url)), out);
    for (const { file } of objects) {
      assert.equal(readFileSync(new URL(`${file}.model.ron`, folder), 'utf8'), readFileSync(join(out, `${file}.model.ron`), 'utf8'), `${file}.model.ron: cook it again, see sandboxes/land/tests`);
    }
  });
}
