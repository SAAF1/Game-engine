// Craft and age: which load each piece of a model came in, how well it was made and how old it is. README.md, "Craft and
// age". Only what is drawn knows it.
import { bodyOf } from './checks.mjs';
import { random, restart } from './detail.mjs';
import { Reader, quoted } from './reader.mjs';

const CRAFTS = { machine: 0, trade: 128, rough: 255 }, AGES = { new: 0, used: 85, weathered: 170, ruin: 255 };
/** What a piece is without a word about it. */
export const PLAIN_DRESS = { shade: 128, age: AGES.used, craft: CRAFTS.trade };
const LOAD = 24, STEP = 85, MANY = 8;
/** Loads are laid in rows, so they are wider than high. How ragged their borders are, as a share of the distance. */
const HIGH = 1.7, RAGGED = 0.35;

const oneOf = (words, settings, what, read, otherwise) => {
  if (!Object.hasOwn(settings, what)) return otherwise;
  const word = settings[what];
  if (typeof word !== 'string' || !Object.hasOwn(words, word)) read.wrong(`\`${what}\` is ${JSON.stringify(word)}; use one of ${quoted(Object.keys(words))}`);
  return words[word];
};
const apart = (a, b) => Math.hypot(a[0] - b[0], HIGH * (a[1] - b[1]), a[2] - b[2]);
/** The chunks of a lump are one stone and came in one load, so the first of them stands for all. */
export const firsts = (numbers, pieces) => numbers.filter((i, at) => pieces[i].lump === undefined || numbers.findIndex((k) => pieces[k].lump === pieces[i].lump) === at);
const nearest = (at, seeds, off = () => 1) => seeds.reduce((best, seed, k) => { const far = apart(at, seed) * off(k); return far < best.far ? { far, k } : best; }, { far: Infinity, k: 0 }).k;
const shuffle = (list) => { for (let i = list.length - 1; i > 0; i--) { const k = Math.floor(random() * (i + 1)); [list[i], list[k]] = [list[k], list[i]]; } return list; };

/** Parts places into `count` patches: the number of its patch for each. None is empty, as long as there are enough places. */
function patches(places, count) {
  let seeds = shuffle(places.map((_, i) => i)).slice(0, count).map((i) => places[i]), home;
  // A few rounds move each patch's middle to the middle of what lies round it, so that they grow about alike.
  for (let round = 0; round < 6; round++) {
    home = places.map((at) => nearest(at, seeds));
    seeds = seeds.map((seed, k) => {
      const own = places.filter((_, i) => home[i] === k);
      return own.length ? [0, 1, 2].map((axis) => own.reduce((sum, at) => sum + at[axis], 0) / own.length) : seed;
    });
  }
  home = places.map((at) => nearest(at, seeds, () => 1 + RAGGED * random()));
  const sizes = seeds.map((_, k) => home.filter((each) => each === k).length);
  for (const [k, seed] of seeds.entries()) {
    if (sizes[k]) continue;
    const free = places.map((_, i) => i).filter((i) => sizes[home[i]] > 1);
    const i = free.reduce((a, b) => (apart(places[b], seed) < apart(places[a], seed) ? b : a));
    sizes[home[i]]--; home[i] = k; sizes[k] = 1;
  }
  return home;
}

/** Reads the settings out of the whole `list` of a `.build.json`, and gives `{ load, shade, age, craft }` for each of `pieces`. */
export function dressOf(list, pieces, read = new Reader('the list of pieces')) {
  const model = { craft: oneOf(CRAFTS, list, 'craft', read, PLAIN_DRESS.craft), age: oneOf(AGES, list, 'age', read, PLAIN_DRESS.age) };
  const repairs = list.repairs === undefined ? [] : list.repairs;
  if (!Array.isArray(repairs)) read.wrong('`repairs` must be a list in [ ]');
  const middles = pieces.map(bodyOf).map(({ low, high }) => low.map((v, k) => (v + high[k]) / 2)), repaired = pieces.map(() => -1);
  repairs.forEach((repair, r) => {
    const own = read.within(`repairs/${r}`);
    own.keys(repair, ['at', 'within']);
    const at = own.numbers(repair.at, 'at', 3), within = own.above0(repair.within, 'within');
    const reached = middles.flatMap((middle, i) => (Math.hypot(...middle.map((v, k) => v - at[k])) <= within ? [i] : []));
    if (!reached.length) read.wrong(`repairs/${r} reaches no piece`);
    for (const i of reached) if (repaired[i] < 0) repaired[i] = r;
  });
  const dressed = [];
  for (const [entry, settings] of Object.entries(list.pieces)) {
    const own = new Reader(`piece \`${entry}\``), numbers = pieces.flatMap((piece, i) => (piece.entry === entry ? [i] : []));
    const craft = oneOf(CRAFTS, settings, 'craft', own, model.craft), age = oneOf(AGES, settings, 'age', own, model.age);
    const size = Object.hasOwn(settings, 'load') ? own.whole(settings.load, 'load', 1, 65536) : LOAD;
    const stones = firsts(numbers, pieces).length, least = stones >= MANY && craft !== CRAFTS.machine ? 2 : 1, sound = numbers.filter((i) => repaired[i] < 0);
    const first = firsts(sound, pieces), count = Math.min(first.length, Math.max(least, Math.ceil(stones / size)));
    restart(`${list.name} ${entry}`);
    const homes = patches(first.map((i) => middles[i]), count), loads = Array.from({ length: count }, (_, k) => `${entry}/${k}`);
    for (const i of sound) dressed[i] = { load: loads[homes[first.findIndex((k) => k === i || (pieces[i].lump !== undefined && pieces[k].lump === pieces[i].lump))]], craft, age };
    for (const i of numbers) if (repaired[i] >= 0) dressed[i] = { load: `${entry}/repair ${repaired[i]}`, craft, age: Math.max(0, age - STEP) };
    for (const r of repairs.keys()) if (numbers.some((i) => repaired[i] === r)) loads.push(`${entry}/repair ${r}`);
    const order = shuffle(loads.map((_, k) => k)), shades = new Map(loads.map((load, k) => [load, Math.round((255 * (order[k] + 0.5)) / loads.length)]));
    for (const i of numbers) dressed[i].shade = shades.get(dressed[i].load);
  }
  return dressed;
}

/** The same from the text of a `.build.json`. */
export const dress = (text, pieces) => dressOf(JSON.parse(text), pieces);

/** Loads that differ by less than this look like one flat face: the share of the shades they span, times what the surface makes of it. */
const ALIKE = 0.05;
/** Refuses many pieces made by hand that would look all alike. `variationOf(look)` is the surface's `variation`. */
export function checkVariety(pieces, dressed, variationOf, read = new Reader('the list of pieces')) {
  const groups = Map.groupBy(pieces.keys(), (i) => `${pieces[i].entry}|${pieces[i].look}`);
  for (const numbers of groups.values()) {
    const { entry, look } = pieces[numbers[0]], shades = numbers.map((i) => dressed[i].shade);
    if (!look || firsts(numbers, pieces).length < MANY || numbers.some((i) => dressed[i].craft === CRAFTS.machine)) continue;
    const span = (Math.max(...shades) - Math.min(...shades)) / 255, variation = variationOf(look);
    if (span * variation < ALIKE) {
      read.wrong(`alike: the ${numbers.length} pieces of \`${entry}\` would look like one flat face. ${span === 0 ? 'They are all of one load' : `\`${look}\` has a \`variation\` of ${variation}`}; if that is meant, its \`craft\` is \`machine\``);
    }
  }
}
