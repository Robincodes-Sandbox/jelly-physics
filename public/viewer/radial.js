// The right button's menu, around the pointer: the modes on an inner ring, and the materials of the one under the
// pointer on an outer ring; a mode with no materials (erase) is picked itself. Either a gesture (press, move to a mode, on to a material, release) or clicks. Escape, a
// click elsewhere or a gesture's release on nothing closes it. It covers the page while open, so nothing under it
// takes the pointer.

const INNER = 46;
// Where the modes sit, in order: left, right, below.
const ANGLES = [Math.PI, 0, Math.PI / 2];
// Room on the outer ring for each item, px of arc.
const ITEM = 78;

let root = null;

// Opens at client (x, y). `modes` is [[mode, label], ...]; `items(mode)` gives [[id, name, '#rrggbb'], ...];
// `choose(mode, id)` takes the pick; `current` is [mode, id] to mark.
export function openRadial(x, y, modes, items, choose, current) {
  closeRadial();
  root = document.createElement('div');
  root.id = 'radial';
  const centre = document.createElement('div');
  centre.className = 'centre';
  const ring = document.createElement('div');
  const place = (b, a, r) => {
    b.style.transform = `translate(-50%, -50%) translate(${Math.cos(a) * r}px, ${Math.sin(a) * r}px)`;
  };
  const show = (mode) => {
    for (const b of centre.querySelectorAll('.mode')) b.classList.toggle('on', b.dataset.mode === mode);
    const list = items(mode);
    const r = Math.max(INNER + 84, (list.length * ITEM) / (2 * Math.PI));
    // Kept on the page, the outer ring and half an item clear of its edges.
    const m = r + ITEM / 2 + 8;
    centre.style.left = `${Math.min(Math.max(x, m), Math.max(m, innerWidth - m))}px`;
    centre.style.top = `${Math.min(Math.max(y, r + 20), Math.max(r + 20, innerHeight - r - 20))}px`;
    ring.replaceChildren();
    list.forEach(([id, name, colour], k) => {
      const b = document.createElement('button');
      b.className = 'item';
      b.innerHTML = `<i style="background:${colour}"></i>${name}`;
      b.classList.toggle('on', current[0] === mode && current[1] === id);
      b.dataset.mode = mode;
      b.dataset.id = id;
      b.onclick = () => { choose(mode, id); closeRadial(); };
      place(b, -Math.PI / 2 + (2 * Math.PI * k) / list.length, r);
      ring.append(b);
    });
  };
  modes.forEach(([mode, label], k) => {
    const b = document.createElement('button');
    b.className = 'mode';
    b.textContent = label;
    b.dataset.mode = mode;
    b.onpointerenter = () => show(mode);
    b.onclick = () => { if (items(mode).length) show(mode); else { choose(mode, 0); closeRadial(); } };
    place(b, ANGLES[k % ANGLES.length], INNER);
    centre.append(b);
  });
  centre.append(ring);
  root.append(centre);
  document.body.append(root);
  show(current[0]);
  const moved = { far: false };
  root.onpointermove = (e) => { if (Math.hypot(e.clientX - x, e.clientY - y) > 12) moved.far = true; };
  root.oncontextmenu = (e) => e.preventDefault();
  // A release of the right button after a gesture picks what it is over, or closes on nothing.
  root.onpointerup = (e) => {
    if (e.button !== 2 || !moved.far) return;
    const b = e.target.closest('button');
    const bare = b?.classList.contains('mode') && !items(b.dataset.mode).length;
    if (b?.classList.contains('item') || bare) choose(b.dataset.mode, Number(b.dataset.id ?? 0));
    if (!b?.classList.contains('mode') || bare) closeRadial();
  };
  root.onpointerdown = (e) => { if (!e.target.closest('button')) closeRadial(); };
  addEventListener('keydown', escape, true);
}

export function closeRadial() {
  root?.remove();
  root = null;
  removeEventListener('keydown', escape, true);
}

export const radialOpen = () => root !== null;

function escape(e) {
  if (e.key === 'Escape') { e.stopPropagation(); closeRadial(); }
}
