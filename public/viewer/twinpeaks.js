// Twin Peaks mode (pixel-game-4#204, ADR 0099): ?twinpeaks, or ?twinpeaks=1, makes a session of four materials on
// digits 1 to 4, nothing else on the palette, the right-button menu or Start's scenario list, its settings stored
// under their own key (prefs.scope) and the lodge backdrop by default. Douglas fir is the `wood` row (500 kg/m3 against
// coast Douglas fir's 530 at 12 % moisture, USDA Wood Handbook), named so in this mode only; the button keeps the
// row's name for the tools and checks that pick by it.
// POTENTIAL: could become a general ?set=<name> of curated sessions, each a module like this one.

const v = new URLSearchParams(location.search).get('twinpeaks');
export const ON = v !== null && v !== '0';

export const PLACES = [
  ['creamed corn', 'sweetcorn in a starchy cream, the kernels hold together'],
  ['oil', 'light, floats on coffee'],
  ['coffee', 'brewed, poured at 85 C, runny as water'],
  ['wood', 'douglas fir, solid, sits where drawn'],
];
export const FACTS = {
  'creamed corn': ['creamed corn', '1080 kg/m³ · 110 Pa s at rest, thins as it runs'],
  coffee: ['coffee', '973 kg/m³ · poured at 85 C'],
  wood: ['douglas fir', '500 kg/m³ · softwood, floats on coffee'],
};
// The starts made of the four only, in pixels as starts.js's.
export const STARTS = {
  empty: [],
  'fir on fir': [['body', 'wood', 140, 0, 120, 16], ['body', 'wood', 170, 80, 60, 16]],
  'a pot of coffee': [['fill', 'coffee', 0, 0, 400, 50]],
  'oil on coffee': [['fill', 'coffee', 0, 0, 400, 50], ['fill', 'oil', 0, 50, 400, 60]],
  'fir on coffee': [['fill', 'coffee', 0, 0, 400, 60], ['body', 'wood', 150, 62, 100, 16]],
};
export const BACKDROP = 'lodge';
export const allows = (name) => PLACES.some(([n]) => n === name);
