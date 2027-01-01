// Reads the settings of a `.build.json`, one value at a time. Used by pieces.mjs and what belongs to it.
import { unit } from './detail.mjs';
import { CookError } from './read.mjs';

/** Steps of docs/specs/MODELS.md that aren't built. Refused aloud, so that nobody thinks they work. */
const LATER = { trim: 'step 3', moves: 'step 4' };
export const isObject = (value) => value !== null && typeof value === 'object' && !Array.isArray(value);
export const quoted = (words) => words.map((word) => `\`${word}\``).join(', ');

/** Checks single values, and says in which piece one is wrong. */
export class Reader {
  constructor(place) { this.place = place; }
  wrong(message) { throw new CookError(`${this.place}: ${message}`); }
  within(place) { return new Reader(`${this.place}, ${place}`); }
  /** All of `needs`, and nothing that is in neither list. */
  keys(value, needs, may = []) {
    if (!isObject(value)) this.wrong('must be a list of settings in { }');
    for (const key of Object.keys(value)) {
      if (Object.hasOwn(LATER, key)) this.wrong(`\`${key}\` isn't built yet; it comes with ${LATER[key]} of docs/specs/MODELS.md`);
      if (!needs.includes(key) && !may.includes(key)) this.wrong(`unknown setting \`${key}\`. Use ${quoted([...needs, ...may])}`);
    }
    const missing = needs.filter((key) => !Object.hasOwn(value, key));
    if (missing.length) this.wrong(`${quoted(missing)} is missing`);
  }
  word(value, what) {
    if (typeof value !== 'string' || !value.trim()) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a word`);
    return value;
  }
  above0(value, what) {
    if (!Number.isFinite(value) || value < 1e-5) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a number above 0`);
    return value;
  }
  whole(value, what, least, most) {
    if (!Number.isInteger(value) || value < least || value > most) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be a whole number from ${least} to ${most}`);
    return value;
  }
  numbers(value, what, count) {
    if (!Array.isArray(value) || value.length !== count || !value.every(Number.isFinite)) this.wrong(`\`${what}\` is ${JSON.stringify(value)}; it must be ${count} numbers in [ ]`);
    return value;
  }
  /** A list of points, each of `count` numbers. */
  points(value, what, count, least) {
    if (!Array.isArray(value) || value.length < least) this.wrong(`\`${what}\` must be a list of ${least} or more points`);
    return value.map((point, i) => this.numbers(point, `${what}[${i}]`, count));
  }
  direction(value, what) {
    const way = this.numbers(value, what, 3);
    if (Math.hypot(...way) < 1e-6) this.wrong(`\`${what}\` has no length, so it is no direction`);
    return unit(way);
  }
}
