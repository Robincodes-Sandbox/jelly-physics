// Phones and tablets (a coarse pointer or a narrow window): the scene fills the screen, the controls move into a
// menu that slides in from the left, and the only readout is frames and ticks a second. Touch has no right button
// or shift key, so the menu carries an erase toggle.

export const on = matchMedia('(pointer: coarse), (max-width: 700px)').matches;
let erase = false, readout = null, shown = '';

export const erasing = () => on && erase;

export function setup() {
  if (!on) return;
  const $ = (id) => document.getElementById(id);
  document.body.classList.add('phone');
  const nav = document.createElement('nav');
  nav.id = 'nav';
  nav.append(document.querySelector('header'), $('tools'), document.querySelector('footer'));
  document.body.append(nav);
  const menu = document.createElement('button');
  menu.id = 'menu';
  menu.textContent = 'menu';
  menu.onclick = () => { menu.textContent = nav.classList.toggle('open') ? 'close' : 'menu'; };
  const rub = document.createElement('button');
  rub.id = 'erase';
  rub.textContent = 'erase';
  rub.onclick = () => { erase = !erase; rub.classList.toggle('on', erase); };
  $('tools').insertBefore(rub, $('palette'));
  // A material picked closes the menu: the next touch is on the scene.
  $('palette').addEventListener('click', () => { nav.classList.remove('open'); menu.textContent = 'menu'; });
  readout = document.createElement('div');
  readout.id = 'readout';
  document.body.append(menu, readout);
}

// 60 ticks a second is real time.
export function show(fps, tps) {
  if (!readout) return;
  const s = `${fps} fps  ${tps} ticks/s`;
  if (s !== shown) readout.textContent = shown = s;
}
