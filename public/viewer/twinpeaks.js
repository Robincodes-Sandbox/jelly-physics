// Twin Peaks mode (pixel-game-4#204, ADR 0099): ?twinpeaks, or ?twinpeaks=1, makes a session of five materials on
// digits 1 to 5, nothing else on the palette, the right-button menu or Start's scenario list, its settings stored
// under their own key (prefs.scope) and the lodge backdrop by default. Steam is the `steam` row, a placeholder the live pour turns into vapour put straight into the air
// (jp-gpu live/edit.rs `pour_steam`), poured like the liquids and never matter. The fir is gone (Robin, 6 Nov: five places, steam
// and the purple sea; the purple sea is its own row of water's constants in a dark plum). Robin, 6 Nov: "twin peaks scene change coffee to coffee (black) and oil
// should be burnt engine oil", the lore's "scorched engine oil" (the Log Lady's jar, the Lodge entrance in Glastonbury
// Grove), so the oil place is the `engine oil` row (880 kg/m3, 0.2 Pa s, used SAE 30), which still floats on coffee at
// 973; this supersedes his earlier "oil should just be crude". And "call corn garmonbozia", the creamed corn's shown name in this mode (the row and the button's text stay `creamed corn`).
// POTENTIAL: could become a general ?set=<name> of curated sessions, each a module like this one.

const v = new URLSearchParams(location.search).get('twinpeaks');
export const ON = v !== null && v !== '0';

export const PLACES = [
  ['creamed corn', 'sweetcorn in a starchy cream, the kernels hold together'],
  ['engine oil', 'used motor oil, dark, floats on coffee'],
  ['coffee', 'black, brewed, poured at 85 C, runny as water'],
  ['steam', 'water vapour at 100 C, poured as a gas into the air'],
  ['purple sea', 'water, dark plum, the sea under the purple sky'],
];
export const FACTS = {
  'creamed corn': ['garmonbozia', 'creamed corn · 1080 kg/m³ · thins as it runs'],
  'engine oil': ['scorched engine oil', '880 kg/m³ · 0.2 Pa s, floats on coffee'],
  coffee: ['coffee (black)', '973 kg/m³ · poured at 85 C'],
  steam: ['steam', 'steam · water vapour at 100 C · ask Jeffries'],
  'purple sea': ['purple sea', '1000 kg/m³ · water, dark plum'],
};
// The starts made of the four only, in pixels as starts.js's.
export const STARTS = {
  empty: [],
  'a pot of coffee': [['fill', 'coffee', 0, 0, 400, 50]],
  'oil on coffee': [['fill', 'coffee', 0, 0, 400, 50], ['fill', 'engine oil', 0, 50, 400, 60]],
  // The wave maker (docs/plans/twinpeaks.md): a steel paddle 8 px wide, 100 px tall, at the left wall on a sine stroke of
  // 6 px either way with a period of 2.5 s; the sea starts 2 px right of its rest face so the stroke pushes into it.
  'the purple sea': [['fill', 'purple sea', 20, 0, 400, 70], ['paddle', 'steel', 10, 0, 8, 100, 6, 2.5]],
};
export const BACKDROP = 'lodgeiso';
export const allows = (name) => PLACES.some(([n]) => n === name);
