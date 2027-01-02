// What lies thinly on the pieces of a model: limewash, tar, rust. assets/coats/README.md says how a coat is written, and
// README.md, "Coats", what becomes of it. The surface shader lays them on, by numbers alone.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Reader, quoted } from './reader.mjs';
import { CookError } from './read.mjs';
import { check, number, share, text, three } from './surfaces.mjs';

export const COATS = fileURLToPath(new URL('../../../assets/coats', import.meta.url));
const MOST = 4, pull = [number(-2, 2), true];
const COAT = {
  about: [text], color: [three(0, 1)], roughness: [share], metal: [share], hides: [{ ok: (v) => share.ok(v) && v > 0, want: 'a number above 0, to 1' }], levels: [share],
  patchy: [share], size: [number(0.01, 10)], soft: [number(0.02, 1)],
  where: [{ all: pull, edges: pull, joints: pull, foot: pull, high: [number(0.05, 10), true], runs: pull, up: pull, down: pull }],
};
const NOWHERE = { all: 0, edges: 0, joints: 0, foot: 0, high: 0.5, runs: 0, up: 0, down: 0 };

export const listCoats = (folder = COATS) => readdirSync(folder).filter((file) => file.endsWith('.coat.json')).map((file) => file.replace('.coat.json', '')).sort();

/** One coat, checked, with all numbers of its `where`. */
export function readCoat(folder, name) {
  const path = join(folder, `${name}.coat.json`), fail = (message) => { throw new CookError(`${path}: ${message}`); };
  if (!existsSync(path)) fail(`no such coat. There are: ${listCoats(folder).join(', ')}`);
  let coat;
  try { coat = JSON.parse(readFileSync(path, 'utf8')); } catch (error) { fail(error.message); }
  check(coat, COAT, '', fail);
  if (!Object.entries(coat.where).some(([key, by]) => key !== 'high' && by > 0)) fail('nothing of `where` is above 0, so it lies nowhere');
  return { ...coat, where: { ...NOWHERE, ...coat.where } };
}

function readList(list, folder, read) {
  if (!Array.isArray(list)) read.wrong('`coats` must be a list in [ ]');
  const known = listCoats(folder), before = [];
  const all = list.map((one, i) => {
    const own = read.within(`coats[${i}]`), settings = typeof one === 'string' ? { coat: one } : one;
    own.keys(settings, ['coat'], ['amount', 'on']);
    const name = own.word(settings.coat, 'coat'), { amount = 1, on = null } = settings;
    if (!known.includes(name)) own.wrong(`no coat is called \`${name}\`. Use ${quoted(known)}`);
    if (before.includes(name)) own.wrong(`\`${name}\` is there twice`);
    if (!share.ok(amount)) own.wrong(`\`amount\` is ${JSON.stringify(amount)}; it must be ${share.want}`);
    if (Object.hasOwn(settings, 'on') && !before.includes(on)) own.wrong(`\`on\` is ${JSON.stringify(on)}; it must be a coat that comes before \`${name}\` in the list`);
    before.push(name);
    readCoat(folder, name);
    return { name, amount, on };
  });
  // What lies on a coat that isn't there isn't there either.
  const there = [];
  for (const one of all) if (one.amount > 0 && (one.on === null || there.some(({ name }) => name === one.on))) there.push(one);
  if (there.length > MOST) read.wrong(`it has ${there.length} \`coats\`; at most ${MOST} can lie on one thing`);
  return there;
}

/** The coats of each of `pieces`, out of the whole `list` of a `.build.json`. */
export function coatsFrom(list, pieces, folder = COATS, read = new Reader('the list of pieces')) {
  const model = Object.hasOwn(list, 'coats') ? readList(list.coats, folder, read) : [];
  const own = new Map(Object.entries(list.pieces).map(([entry, settings]) => [entry, Object.hasOwn(settings, 'coats') ? readList(settings.coats, folder, new Reader(`piece \`${entry}\``)) : model]));
  return pieces.map(({ entry }) => own.get(entry));
}

/** The same from the text of a `.build.json`. */
export const coatsOf = (source, pieces, folder = COATS) => coatsFrom(JSON.parse(source), pieces, folder);

/** What a material's name says after the look. */
export const coated = (coats) => coats.map(({ name, amount, on }) => `+${name}${amount < 1 ? `:${amount}` : ''}${on === null ? '' : `@${on}`}`).join('');

/** What the engine needs to know of a list of coats. */
export const coatTerms = (coats, folder = COATS) => coats.map(({ name, amount, on }) => {
  const { about: _, ...coat } = readCoat(folder, name);
  return { ...coat, amount, on: on === null ? -1 : coats.findIndex((other) => other.name === on) };
});
