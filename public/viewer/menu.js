// The controller's pause menu (pixel-game-4#65), opened with Start, in the house dialog's style. A menu is a title and
// rows; a row has a `label` (text or a function giving it), and any of `pick()` for A or a click, `side(d)` for the
// d-pad's left and right (a value to step through), and `rows` for a submenu. `pick` returning true keeps the menu
// open; otherwise it closes. B goes back a level or closes, Start closes.

let root = null, stack = [], at = 0;

const css = document.createElement('style');
css.textContent = `#menu{position:fixed;inset:0;z-index:25;background:#05060ab3;display:grid;place-items:center}
#menu>div{background:var(--panel);border:1px solid var(--ink);box-shadow:4px 4px 0 #000;padding:14px 16px;width:min(320px,calc(100vw - 32px));box-sizing:border-box}
#menu h2{margin:0 0 10px;font-size:11px;font-weight:normal;text-transform:uppercase;letter-spacing:.06em;color:var(--dim)}
#menu button{display:flex;justify-content:space-between;width:100%;margin:0 0 6px;padding:5px 10px;text-align:left}
#menu button.at{border-color:var(--ink);background:var(--line)}
#menu button small{color:var(--dim)}
#menu p{margin:8px 0 0;color:var(--dim);font-size:11px}`;
document.head.append(css);

const text = (v) => (typeof v === 'function' ? v() : v ?? '');

export function open(title, rows) {
  close();
  root = document.createElement('div');
  root.id = 'menu';
  root.onclick = (e) => { if (e.target === root) close(); };
  document.body.append(root);
  stack = [{ title, rows }];
  at = 0;
  paint();
}

function paint() {
  const { title, rows } = stack.at(-1);
  const box = document.createElement('div');
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-label', title);
  const h = document.createElement('h2');
  h.textContent = title;
  box.append(h);
  rows.forEach((row, i) => {
    const b = document.createElement('button');
    b.className = i === at ? 'at' : '';
    const l = document.createElement('span');
    l.textContent = text(row.label);
    b.append(l);
    const v = row.value && text(row.value);
    if (v || row.rows) { const s = document.createElement('small'); s.textContent = row.rows ? '>' : `< ${v} >`; b.append(s); }
    b.onclick = () => { at = i; pick(); };
    box.append(b);
  });
  const p = document.createElement('p');
  p.textContent = 'A choose  B back  start close';
  box.append(p);
  root.replaceChildren(box);
}

export function move(d) {
  if (!root) return;
  const n = stack.at(-1).rows.length;
  at = (at + d + n) % n;
  paint();
}

export function side(d) {
  const row = root && stack.at(-1).rows[at];
  if (!row?.side) return;
  row.side(d);
  paint();
}

export function pick() {
  const row = root && stack.at(-1).rows[at];
  if (!row) return;
  if (row.rows) { stack.push({ title: text(row.label), rows: row.rows, from: at }); at = 0; paint(); return; }
  if (row.pick?.()) { if (root) paint(); return; }
  close();
}

export function back() {
  if (!root) return;
  if (stack.length > 1) { at = stack.pop().from; paint(); return; }
  close();
}

export function close() {
  root?.remove();
  root = null;
  stack = [];
}

// For the checks: open or not, the menu's path of titles, the row at and every row's label and value.
export const state = () => ({
  open: !!root, path: stack.map((m) => m.title), at,
  rows: root ? stack.at(-1).rows.map((r) => [text(r.label), r.value ? text(r.value) : '']) : [],
});
