// Full or Light on the public page (docs/design/light-version.md, pixel-game-4#523). Light: half the box, fewer solver
// steps, no edge smoothing, a still backdrop; every tool and scene stays. A phone starts Light and any other device
// Full, then real frames decide: the opening is timed while its loading picture covers it, and play is timed after.
// The box never changes under what someone has made, as Undo could not put that back; it waits for the next visit.
// ?quality=light and ?quality=full force either, and nothing is timed or remembered.
import { on as phone } from '../phone.js';
import * as twin from '../twinpeaks.js';

const KEY = 'jp-quality', FULL_RATE = 0.6, GOOD_RATE = 0.97, GOOD_S = 20, ENOUGH = 1500;
const q = new URLSearchParams(location.search);
const ON = !twin.ON && !['full', 'classic', 'replay'].some((k) => q.has(k));
const forced = ['light', 'full'].find((v) => v === q.get('quality')) ?? null;
export const wantsFull = forced === 'full';
const kept = (() => { try { return JSON.parse(localStorage.getItem(KEY)) ?? {}; } catch { return {}; } })();
const keep = (o) => { try { localStorage.setItem(KEY, JSON.stringify(Object.assign(kept, o))); } catch { /* private window */ } };

// Once may be a busy computer; after the second time this device stays Light.
const slower = () => keep({ level: 'light', slow: !!kept.once, once: true });

// `level` is the box and the solver's, set when the box is made; `picture` can go to light at any time.
let level = forced ?? kept.level ?? (phone ? 'light' : 'full'), picture = level, good = 0, why = forced ? 'asked for' : kept.level ? 'remembered' : 'first visit';
export const light = () => ON && level === 'light';
export const plain = () => ON && picture === 'light';
export const state = () => ({ level, picture, why, good: Math.round(good) });

// The opening's rate against real time, before it is shown. True when the box should be made again, Light.
export function opened(rate) {
  if (!ON || forced || level === 'light' || !(rate < FULL_RATE)) return false;
  level = picture = 'light'; why = `opening ran at ${rate.toFixed(2)}`;
  slower();
  return true;
}
// A frame of play. Behind for a while: the picture gets lighter now, the box at the next visit. True on that change.
export function played(real, rate, behind, particles) {
  if (!ON || forced) return false;
  if (behind && picture === 'full') {
    picture = 'light'; why = `play ran at ${rate.toFixed(2)}`;
    slower();
    return true;
  }
  if (level === 'full' || kept.slow || kept.level === 'full') return false;
  if (behind) good = 0;
  else if (particles > ENOUGH && rate >= GOOD_RATE) good += real;
  if (good > GOOD_S) keep({ level: 'full' });
  return false;
}
