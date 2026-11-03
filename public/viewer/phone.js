// Phones and tablets (a coarse pointer, a narrow window or a short one): a compact top bar that takes the map
// toggles, the scene on top and the tools in a strip under it, or beside it in landscape (the stylesheet), and one
// readout of frames and ticks a second over the scene. The eraser is a tool, so touch needs no erase toggle.

export const on = matchMedia('(pointer: coarse), (max-width: 700px), (max-height: 500px)').matches;
let readout = null, shown = '';

export const erasing = () => false;

export function setup() {
  if (!on) return;
  const $ = (id) => document.getElementById(id);
  document.body.classList.add('phone');
  document.querySelector('header .gap').before(...document.querySelectorAll('footer button'));
  readout = document.createElement('div');
  readout.id = 'readout';
  $('panes').append(readout);
}

// 60 ticks a second is real time.
export function show(fps, tps) {
  if (!readout) return;
  const s = `${fps} fps  ${tps} ticks/s`;
  if (s !== shown) readout.textContent = shown = s;
}
