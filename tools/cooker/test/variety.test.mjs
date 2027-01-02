// "Too little variety" in README.md, "Craft and age".
import { test } from 'node:test';
import { checkVariety, dress } from '../src/dress.mjs';
import { lay } from '../src/pieces.mjs';
import { refused } from './helpers.mjs';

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
