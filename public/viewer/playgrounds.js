// Built-in setups use fractions of the playable box so they fit the same way on a phone or desktop.
import { enabled } from './flags.js';
import { scenes, buildScene } from './workshop-scenes.js';
export const PLAYGROUNDS = [
  { requires: ['player','machinery'], id: '@workshop', name: 'Workshop', sky: 'ruins', description: 'Cross the bridge above the lava.' },
  ...scenes,
  { id: '@levels', name: 'Levels', sky: 'city', material: 'water', description: 'Flood the shelves from the top left.' },
  { requires: ['machinery'], id: '@platforms', name: 'Platforms', sky: 'mountain', material: 'gravel', description: 'Drop gravel onto the pinned beams.' },
  { id: '@landscape', name: 'Landscape', sky: 'coast', material: 'water', description: 'Pour water down the hills into the pond.' },
].filter(p => enabled('presets') && (p.requires || []).every(enabled));

export function layPlayground(id, view, worldW, worldH, wall) {
  const innerW = worldW - 2 * wall;
  const innerH = worldH - wall;
  const ids = Object.fromEntries(JSON.parse(view.materials()).map(({ id, name }) => [name, id]));
  const scene = scenes.find(p => p.id === id);
  if (scene) return buildScene(scene, view, ids, innerW, innerH, wall);
  const X = (x) => wall + Math.round(x * innerW);
  const Y = (y) => wall + Math.round(y * innerH);
  const rect = (material, x, y, right, top) => {
    if (id === '@platforms' && material === 'wood' && view.platform) {
      view.platform(X(x), Y(y), X(right)-X(x), Y(top)-Y(y), ids.wood, true);
    } else view.paint(ids[material], X(x), Y(y), X(right), Y(top));
  };
  if (id === '@workshop') {
    const d = wall / 4;
    const width = innerW / d, height = innerH / d;
    const deck = Y(width < 225 ? 0.44 : 0.31);
    const left = X(0.27), right = X(width < 225 ? 0.73 : 0.68);
    // The deck stays clear of the hot pool. A stone shelf carries a sealed lava cube.
    view.paint(ids.rock, wall, wall, left, deck);
    view.paint(ids.rock, right, wall, wall + innerW, deck);
    view.platform(left, deck - 5*d, right - left, 5*d, ids.wood, true);
    view.paint(ids.lava, left, wall, right, Math.min(deck - 22*d, wall + 16*d));
    view.spawn_runner(X(0.5), deck + 21*d);
    if (enabled('gelatin') && width >= 225) view.spawn_gelatin_sized(X(0.84), deck + 27*d, ids.lava, 0);
    if (width >= 320 && height >= 190) view.workshop_place(4, X(0.2), deck + 63*d, 0.65, 1);
    if (!enabled('enemies')) return;
    const compact = width < 225;
    view.spawn_robot(0, X(compact ? 0.16 : 0.30), deck + 11*d);
    view.spawn_robot(0, X(compact ? 0.84 : 0.68), deck + 11*d);
    view.spawn_robot(1, X(0.71), Math.min(worldH - 12*d, deck + 85*d));
    if (!compact) view.spawn_robot(1, X(0.37), Math.min(worldH - 12*d, deck + 101*d));
  } else if (id === '@levels') {
    rect('brick', 0, 0.16, 0.73, 0.195);
    rect('brick', 0.27, 0.35, 1, 0.385);
    rect('brick', 0, 0.54, 0.66, 0.575);
    rect('brick', 0.35, 0.72, 1, 0.755);
    rect('rock', 0.16, 0, 0.30, 0.09);
    rect('rock', 0.59, 0, 0.68, 0.10);
  } else if (id === '@platforms') {
    rect('wood', 0.07, 0.23, 0.35, 0.258);
    rect('wood', 0.54, 0.18, 0.87, 0.208);
    rect('wood', 0.38, 0.40, 0.63, 0.43);
    rect('wood', 0.07, 0.56, 0.28, 0.59);
    rect('wood', 0.69, 0.62, 0.93, 0.65);
    rect('rock', 0.43, 0, 0.50, 0.22);
    rect('rock', 0.92, 0, 1, 0.37);
  } else if (id === '@landscape') {
    const profile = [[0, 0.46], [0.12, 0.52], [0.23, 0.39], [0.39, 0.13], [0.53, 0.09], [0.66, 0.10], [0.78, 0.265], [0.89, 0.38], [1, 0.325]];
    const base = wall;
    const right = wall + innerW;
    const earth = new Uint8Array(innerW * (Y(0.53) - base));
    const tops = [];
    for (let x = 0, segment = 0; x < innerW; x++) {
      const u = (x + 0.5) / innerW;
      while (u > profile[segment + 1][0]) segment++;
      const [a, lo] = profile[segment], [b, hi] = profile[segment + 1];
      const y = Y(lo + (hi - lo) * (u - a) / (b - a)) - base;
      tops.push(y);
      for (let row = 0; row < y; row++) earth[row * innerW + x] = 1;
    }
    view.shape(ids.rock, wall, base, innerW, earth.length / innerW, earth, 0, 0, NaN, NaN, true);
    const waterline = Y(0.19);
    for (let x = wall; x < right;) {
      const floor = base + tops[x - wall];
      let end = x + 1;
      while (end < right && base + tops[end - wall] === floor) end++;
      if (floor < waterline) view.paint(ids.water, x, floor, end, waterline);
      x = end;
    }
  }
}
