// The tables that models of pieces are made with, read once: what a face holds by, and what things are made of.
import { readFileSync, readdirSync } from 'node:fs';

const MATERIALS = new URL('../../../assets/materials/', import.meta.url);
const read = (url) => readFileSync(url, 'utf8');

/** `density` in kg/m3, `bending`, which is what it bears bent, in N/m2, and `kinds`, such as wood for oak, by the name of a material. */
function materials() {
  const density = new Map(), bending = new Map(), kinds = new Map();
  for (const file of readdirSync(MATERIALS).sort()) {
    const [, name] = /^(.+)\.material\.ron$/.exec(file) ?? [];
    if (!name) continue;
    const text = read(new URL(file, MATERIALS));
    for (const [key, into, by] of [['density', density, 1], ['bending', bending, 1e6]]) {
      const found = Number(new RegExp(`^[^/]*\\b${key}:\\s*([\\d.]+)`, 'm').exec(text)?.[1]);
      // Loose stuff bears nothing bent, but the file says so.
      if (!(key === 'bending' ? found >= 0 : found > 0)) throw new Error(`${file} has no ${key}`);
      into.set(name, found * by);
    }
  }
  const words = read(new URL('words.ron', MATERIALS)).replace(/\/\/.*$/gm, '').replace(/,(\s*[}\]])/g, '$1');
  for (const [kind, names] of Object.entries(JSON.parse(words))) for (const name of names) kinds.set(name, kind);
  return { density, bending, kinds };
}

export const TABLES = { ...materials(), ...JSON.parse(read(new URL('../fastenings.json', import.meta.url))) };
