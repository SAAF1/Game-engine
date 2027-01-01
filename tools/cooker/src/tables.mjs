// The tables that models of pieces are made with, read once: what a face holds by, and what things are made of.
import { readFileSync, readdirSync } from 'node:fs';

const MATERIALS = new URL('../../../assets/materials/', import.meta.url);
const read = (url) => readFileSync(url, 'utf8');

/** `density` in kg/m3 and `kinds`, such as wood for oak, by the name of a material. */
function materials() {
  const density = new Map(), kinds = new Map();
  for (const file of readdirSync(MATERIALS).sort()) {
    const [, name] = /^(.+)\.material\.ron$/.exec(file) ?? [];
    if (!name) continue;
    const found = Number(/^\s*density:\s*([\d.]+)/m.exec(read(new URL(file, MATERIALS)))?.[1]);
    if (!(found > 0)) throw new Error(`${file} has no density`);
    density.set(name, found);
  }
  const words = read(new URL('words.ron', MATERIALS)).replace(/\/\/.*$/gm, '').replace(/,(\s*[}\]])/g, '$1');
  for (const [kind, names] of Object.entries(JSON.parse(words))) for (const name of names) kinds.set(name, kind);
  return { density, kinds };
}

export const TABLES = { ...materials(), ...JSON.parse(read(new URL('../fastenings.json', import.meta.url))) };
