// The inspection page: bugs.json's bugs with their evidence drawn from the scenarios' frames and series, a status and
// a note per bug saved through notes.php, and a browser over every scenario.
const COLS = ['#9fb6c8', '#e0705a', '#7fbf7f', '#e0c060', '#b08fd0', '#d0d0d0'];
const PANEL = 410; // a flat map's panel and its gap, in image pixels
const imgs = new Map();
const csvs = new Map();

function img(src) {
  if (!imgs.has(src)) imgs.set(src, new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = () => no(new Error(src)); i.src = src; }));
  return imgs.get(src);
}

async function csv(src) {
  if (!csvs.has(src)) {
    csvs.set(src, fetch(src).then((r) => r.text()).then((t) => {
      const [head, ...lines] = t.trim().split('\n');
      const keys = head.split(',');
      return lines.map((l) => Object.fromEntries(l.split(',').map((v, i) => [keys[i], isNaN(+v) ? v : +v])));
    }));
  }
  return csvs.get(src);
}

function el(tag, attrs = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k === 'class') e.className = v; else if (k === 'html') e.innerHTML = v; else e.setAttribute(k, v);
  }
  for (const k of kids) if (k != null) e.append(k);
  return e;
}

// A crop of a frame, scaled up with its pixels kept square. `crop` is [x, y, w, h] in the image's pixels; `panel`
// picks one of a flat map's four.
async function frame(src, crop, scale, panel) {
  const c = el('canvas');
  try {
    const i = await img(src);
    let [x, y, w, h] = crop || [0, 0, i.width, i.height];
    if (panel != null) { x += panel * PANEL; if (!crop) w = PANEL - 2; }
    c.width = w * scale; c.height = h * scale;
    const g = c.getContext('2d');
    g.imageSmoothingEnabled = false;
    g.drawImage(i, x, y, w, h, 0, 0, w * scale, h * scale);
  } catch { c.width = 120; c.height = 20; c.getContext('2d').fillStyle = '#e0705a'; c.getContext('2d').fillText('missing ' + src, 4, 14); }
  return c;
}

const PANELS = ['material', 'speed', 'packing', 'sleep'];

async function frames(ev) {
  const f = el('figure', {}, el('figcaption', {}, ev.caption || ''));
  const strip = el('div', { class: 'strip' });
  f.append(strip);
  for (const s of ev.seconds) {
    const src = `${ev.scenario}/${ev.img}-${s}.png`;
    const panels = ev.panels ?? (ev.img.startsWith('flat') ? [null] : [null]);
    for (const p of panels) {
      const label = `${s} s${p != null ? ' ' + PANELS[p] : ''}`;
      strip.append(el('div', {}, label, await frame(src, ev.crop, ev.scale || 1, p)));
    }
  }
  return f;
}

// Lines on a canvas: each {label, pts: [[x, y]...]}, axes labelled at their extremes.
function plot(lines, opts = {}) {
  const W = opts.w || 440, H = opts.h || 150, L = 46, B = 16;
  const c = el('canvas', { width: W, height: H });
  const g = c.getContext('2d');
  const xs = lines.flatMap((l) => l.pts.map((p) => p[0])), ys = lines.flatMap((l) => l.pts.map((p) => p[1])).filter(Number.isFinite);
  if (!ys.length) return c;
  let [x0, x1] = [Math.min(...xs), Math.max(...xs)], [y0, y1] = [Math.min(...ys), Math.max(...ys)];
  if (opts.y) [y0, y1] = [opts.y[0] ?? y0, opts.y[1] ?? y1];
  if (y1 === y0) { y0 -= 1; y1 += 1; }
  const X = (x) => L + (x - x0) / (x1 - x0 || 1) * (W - L - 4), Y = (y) => H - B - (y - y0) / (y1 - y0) * (H - B - 4);
  g.fillStyle = '#16171a'; g.fillRect(0, 0, W, H);
  g.strokeStyle = '#2a2c31'; g.strokeRect(L, 2, W - L - 4, H - B - 2);
  g.fillStyle = '#6c6f77'; g.font = '10px ui-monospace,Menlo,monospace';
  const fmt = (v) => Math.abs(v) >= 1000 ? v.toFixed(0) : +v.toPrecision(3) + '';
  g.fillText(fmt(y1), 2, 10); g.fillText(fmt(y0), 2, H - B);
  g.fillText(fmt(x0), L, H - 4); g.fillText(fmt(x1) + (opts.xunit || ''), W - 40, H - 4);
  lines.forEach((l, i) => {
    g.strokeStyle = l.colour || COLS[i % COLS.length]; g.lineWidth = 1.2; g.beginPath();
    l.pts.forEach(([x, y], j) => (j ? g.lineTo(X(x), Y(y)) : g.moveTo(X(x), Y(y))));
    g.stroke();
  });
  const leg = el('div', { class: 'dim' });
  lines.forEach((l, i) => leg.append(el('span', { style: `color:${l.colour || COLS[i % COLS.length]};margin-right:10px` }, l.label)));
  return el('div', {}, c, leg);
}

// Series from series.csv, body.csv or run.csv: each line {scenario, flat ('all' sums the flats), material, col, label,
// file, scale, relative}.
async function chart(ev, size = {}) {
  const lines = [];
  for (const s of ev.lines) {
    const rows = await csv(`${s.scenario}/${s.file || 'series'}.csv`);
    let pts;
    if ((s.file || 'series') === 'run') pts = rows.map((r) => [r.t, r[s.col]]);
    else {
      const m = new Map();
      for (const r of rows) {
        if (s.material && r.material !== s.material) continue;
        if (s.flat !== 'all' && s.flat != null && r.flat !== s.flat) continue;
        const v = r[s.col];
        if (s.flat === 'all' || s.flat == null) m.set(r.t, (m.get(r.t) || 0) + v); else m.set(r.t, v);
      }
      pts = [...m].sort((a, b) => a[0] - b[0]);
    }
    if (s.scale) pts = pts.map(([x, y]) => [x, y * s.scale]);
    if (s.relative) { const b = pts[0]?.[1] || 0; pts = pts.map(([x, y]) => [x, y - b]); }
    lines.push({ label: s.label, pts });
  }
  return el('figure', {}, el('figcaption', {}, ev.caption || ''), plot(lines, { y: ev.y, xunit: ' s', ...size }));
}

// Column tops from tops.csv: one line a second, for one flat and class (soil, grain or liquid).
async function tops(ev) {
  const rows = await csv(`${ev.scenario}/tops.csv`);
  const lines = ev.seconds.map((s, i) => ({
    label: `${s} s`,
    colour: ev.seconds.length > 1 ? `hsl(${200 - 200 * i / (ev.seconds.length - 1)},55%,62%)` : COLS[0],
    pts: rows.filter((r) => r.t === s && r.flat === ev.flat && r[ev.cls] >= 0 && (!ev.x || (r.col >= ev.x[0] && r.col <= ev.x[1]))).map((r) => [r.col, r[ev.cls]]),
  }));
  return el('figure', {}, el('figcaption', {}, ev.caption || ''), plot(lines, { w: ev.w || 560, h: 170, y: ev.y, xunit: ' px' }));
}

function table(ev) {
  const t = el('table', {}, el('tr', {}, ...ev.head.map((h) => el('th', {}, h))));
  for (const r of ev.rows) t.append(el('tr', {}, ...r.map((v) => el('td', {}, String(v)))));
  return el('figure', {}, el('figcaption', {}, ev.caption || ''), t);
}

// A picture made for the bug (a plot or a field from the particle dumps), as is.
async function picture(ev) {
  return el('figure', {}, el('figcaption', {}, ev.caption || ''), await frame(ev.src, ev.crop, ev.scale || 1));
}

async function evidence(ev) {
  if (ev.kind === 'frames') return frames(ev);
  if (ev.kind === 'img') return picture(ev);
  if (ev.kind === 'chart') return chart(ev);
  if (ev.kind === 'tops') return tops(ev);
  if (ev.kind === 'table') return table(ev);
  return el('div', {}, JSON.stringify(ev));
}

let notes = {};
async function loadNotes() {
  try { notes = await (await fetch('notes.php')).json(); } catch { notes = JSON.parse(localStorage.getItem('inspect-notes') || '{}'); }
}
const timers = {};
function save(id, status, note, saved) {
  notes[id] = { status, note };
  localStorage.setItem('inspect-notes', JSON.stringify(notes));
  clearTimeout(timers[id]);
  saved.textContent = 'saving';
  timers[id] = setTimeout(async () => {
    try {
      const r = await fetch('notes.php', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ id, status, note }) });
      saved.textContent = r.ok ? `saved ${new Date().toLocaleTimeString()}` : `not saved: ${r.status} (kept in this browser)`;
    } catch (e) { saved.textContent = 'not saved: no server (kept in this browser)'; }
    cardState();
  }, 600);
}

const STATUSES = ['unconfirmed', 'confirmed', 'modify', 'not a bug', 'later'];
const LAYERS = { hinterland: 'hinterland', front: 'front 2D' };
const status = (b) => notes[b.id]?.status || 'unconfirmed';
const areas = (b) => (b.area || '').split(',').map((a) => a.trim()).filter(Boolean);
let list = { bugs: [] };
// The filters: a set per group, empty meaning all; a bug shows when it matches every group with a choice.
const GROUPS = [
  ['layer', (b) => [b.layer]],
  ['severity', (b) => [b.severity]],
  ['area', areas],
  ['status', (b) => [status(b)]],
  ['round', (b) => [`round ${b.round || 1}`]],
];
const chosen = Object.fromEntries(GROUPS.map(([g]) => [g, new Set(JSON.parse(localStorage.getItem('inspect-f-' + g) || '[]'))]));
const shown = () => list.bugs.filter((b) => GROUPS.every(([g, f]) => !chosen[g].size || f(b).some((v) => chosen[g].has(v))));

// A bug's thumbnail: its `thumb` image fitted whole into the card, or its first chart drawn small.
async function thumb(b) {
  if (!b.thumb) {
    const ev = (b.evidence || []).find((e) => e.kind === 'chart');
    if (ev) return (await chart(ev, { w: 288, h: 160 })).querySelector('canvas');
  }
  const c = el('canvas', { width: 288, height: 160 });
  const g = c.getContext('2d');
  g.imageSmoothingEnabled = false;
  try {
    const t = b.thumb, i = await img(t.src);
    const [x, y, w, h] = t.crop || [0, 0, i.width, i.height];
    const k = Math.min(288 / w, 160 / h);
    g.drawImage(i, x, y, w, h, (288 - w * k) / 2, (160 - h * k) / 2, w * k, h * k);
  } catch { g.fillStyle = '#6c6f77'; g.fillText('no picture', 8, 16); }
  return c;
}

function filters() {
  const root = document.getElementById('filters');
  root.replaceChildren(...GROUPS.map(([g, f]) => {
    const vals = g === 'status' ? STATUSES : [...new Set(list.bugs.flatMap(f))];
    const row = el('div', {}, el('span', { class: 'k' }, g));
    for (const v of vals) {
      const n = list.bugs.filter((b) => f(b).includes(v)).length;
      if (!n && g !== 'status') continue;
      const c = el('span', { class: 'chip' + (chosen[g].has(v) ? ' on' : '') }, g === 'layer' ? LAYERS[v] || v : v, el('span', { class: 'dim' }, String(n)));
      c.onclick = () => {
        chosen[g].has(v) ? chosen[g].delete(v) : chosen[g].add(v);
        localStorage.setItem('inspect-f-' + g, JSON.stringify([...chosen[g]]));
        filters(); grid();
      };
      row.append(c);
    }
    return row;
  }));
}

const cards = new Map();
async function index() {
  for (const b of list.bugs) {
    const a = el('a', { class: 'card', href: `#${b.id}` }, el('canvas', { width: 288, height: 160 }),
      el('div', {}, el('span', { class: 'nm' }, `${b.n}. ${b.name || b.short}`)),
      el('div', { class: 'dim' }, b.short || ''),
      el('div', { class: 'tags' }, el('span', { class: `sev ${b.severity}` }, b.severity), el('span', { class: `layer ${b.layer}` }, LAYERS[b.layer] || b.layer || ''), el('span', { class: 'dim' }, b.area || ''), b.fixed ? el('span', { class: 'fix' }, `fixed ${b.fixed.commit}`) : null, el('span', { class: 'st' })));
    cards.set(b.id, a);
  }
  filters(); grid(); cardState();
  for (const b of list.bugs) thumb(b).then((c) => cards.get(b.id).querySelector('canvas').replaceWith(c));
}
function grid() { document.getElementById('grid').replaceChildren(...shown().map((b) => cards.get(b.id))); }
function cardState() {
  for (const b of list.bugs) {
    const a = cards.get(b.id), s = status(b);
    if (!a) continue;
    a.classList.remove('confirmed', 'notabug', 'modify', 'later');
    if (s !== 'unconfirmed') a.classList.add(s.replace(/ /g, ''));
    a.querySelector('.st').textContent = s === 'unconfirmed' ? '' : s;
  }
}

// One bug in full: its text, its evidence, and the status and notes; prev and next walk the filtered index.
async function detail(b) {
  const main = el('div', {},
    el('div', { class: 'head' }, el('span', { class: `sev ${b.severity}` }, b.severity), el('span', { class: `layer ${b.layer}` }, LAYERS[b.layer] || ''), el('h2', {}, `${b.n}. ${b.name}: ${b.title}`), el('span', { class: 'dim' }, b.area || '')),
    el('p', { html: b.what }));
  for (const [k, v] of [['measured', b.measured], ['where', b.where], ['suspect', b.suspect], ['test', b.test]]) if (v) main.append(el('p', { html: `<span class="k">${k}:</span> ${v}` }));
  if (b.fixed) main.append(el('p', { class: 'fixed', html: `<span class="k">fixed:</span> ${b.fixed.date}, ${b.fixed.commit}. ${b.fixed.how} <span class="k">check:</span> ${b.fixed.check}` }));
  const ev = el('div', { class: 'ev' });
  main.append(ev);
  const st = el('select', {}, ...STATUSES.map((s) => el('option', { value: s }, s)));
  const ta = el('textarea', { placeholder: 'notes: confirm, correct, or say what you see' });
  const saved = el('div', { class: 'saved' });
  st.value = status(b);
  ta.value = notes[b.id]?.note || '';
  st.onchange = () => save(b.id, st.value, ta.value, saved);
  ta.oninput = () => save(b.id, st.value, ta.value, saved);
  document.getElementById('bugs').replaceChildren(el('section', { class: 'bug', id: 'bug-' + b.id }, main, el('div', { class: 'side' }, st, ta, saved)));
  const seq = shown().includes(b) ? shown() : list.bugs, i = seq.indexOf(b);
  const link = (o, t) => (o ? el('a', { href: `#${o.id}` }, t) : el('span', { class: 'dim' }, t));
  document.getElementById('pager').replaceChildren(el('a', { href: '#' }, 'index'), link(seq[i - 1], `prev${seq[i - 1] ? ': ' + seq[i - 1].name : ''}`), link(seq[i + 1], `next${seq[i + 1] ? ': ' + seq[i + 1].name : ''}`), el('span', { class: 'dim' }, `${i + 1} of ${seq.length}, arrow keys walk`));
  for (const e of b.evidence || []) ev.append(await evidence(e));
}

let browsed = false;
function route() {
  const h = decodeURIComponent(location.hash.slice(1));
  const b = list.bugs.find((x) => x.id === h);
  const view = b ? 'detail' : h === 'scenarios' ? 'browse' : 'index';
  for (const v of ['index', 'detail', 'browse']) document.getElementById(v).hidden = v !== view;
  for (const a of document.querySelectorAll('#views a')) a.classList.toggle('on', a.dataset.v === (view === 'browse' ? 'scenarios' : 'index'));
  if (b) { detail(b); scrollTo(0, 0); }
  if (view === 'browse' && !browsed) { browsed = true; browse(); }
}
addEventListener('keydown', (e) => {
  if (document.getElementById('detail').hidden || /TEXTAREA|SELECT|INPUT/.test(document.activeElement?.tagName)) return;
  const a = [...document.querySelectorAll('#pager a')];
  if (e.key === 'ArrowLeft' && a[1]?.textContent.startsWith('prev')) location.hash = a[1].getAttribute('href');
  if (e.key === 'ArrowRight') { const n = a.find((x) => x.textContent.startsWith('next')); if (n) location.hash = n.getAttribute('href'); }
  if (e.key === 'Escape') location.hash = '';
});

async function browse() {
  const list = await (await fetch('scenarios.json', { cache: 'no-store' })).json();
  const sel = document.getElementById('scen'), sec = document.getElementById('sec'), zoom = document.getElementById('zoom');
  for (const s of list) sel.append(el('option', { value: s.name }, `${s.name}: ${s.title}`));
  const draw = async () => {
    const s = list.find((x) => x.name === sel.value);
    sec.max = s.seconds;
    document.getElementById('secv').textContent = `${sec.value} s`;
    document.getElementById('scenNote').textContent = `${s.title}. crossing ${s.cross ? 'on' : 'off'}, sleep ${s.settle ? 'on' : 'off'}. ${s.note}`;
    const fr = document.getElementById('frames');
    const kids = [el('figure', {}, el('figcaption', {}, 'the 3D look'), await frame(`${s.name}/look-${sec.value}.png`, null, 1)),
      el('figure', {}, el('figcaption', {}, 'the flats as cards'), await frame(`${s.name}/cards-${sec.value}.png`, null, 1))];
    for (let f = 0; f < s.flats; f++) {
      const crop = zoom.checked ? [0, 136, 4 * PANEL - 2, 120] : null;
      kids.push(el('figure', {}, el('figcaption', {}, `flat ${f} (${f === 0 ? 'front' : f === s.flats - 1 ? 'back' : 'middle'}): material, speed, packing, sleep`), await frame(`${s.name}/flat${f}-${sec.value}.png`, crop, zoom.checked ? 2 : 1)));
    }
    fr.replaceChildren(...kids);
  };
  const charts = async () => {
    const n = sel.value, fl = [...Array(list.find((x) => x.name === n).flats).keys()], mats = [...new Set((await csv(`${n}/series.csv`)).map((r) => r.material))];
    const ch = document.getElementById('charts');
    const out = [];
    for (const m of mats) {
      out.push(await chart({ caption: `${m}: particles per flat`, lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'count', label: `flat ${f}` })) }));
      out.push(await chart({ caption: `${m}: mean speed per flat, m/s`, lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'mean_v', label: `flat ${f}` })) }));
      out.push(await chart({ caption: `${m}: share asleep per flat`, y: [0, 1], lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'asleep', label: `flat ${f}` })) }));
      out.push(await chart({ caption: `${m}: centre of mass above the floor per flat, px`, lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'com_y_px', label: `flat ${f}` })) }));
      out.push(await chart({ caption: `${m}: voids in its body, %`, lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'voids_pct', file: 'body', label: `flat ${f}` })) }).catch(() => null));
      out.push(await chart({ caption: `${m}: its pixels holding 2+ particles, %`, lines: fl.map((f) => ({ scenario: n, flat: f, material: m, col: 'packed_pct', file: 'body', label: `flat ${f}` })) }).catch(() => null));
    }
    out.push(await chart({ caption: 'particles in the world (a back flat\'s particle is four front ones)', lines: [{ scenario: n, file: 'run', col: 'particles', label: 'particles' }] }));
    out.push(await chart({ caption: 'fastest particle, m/s', lines: [{ scenario: n, file: 'run', col: 'vmax', label: 'vmax' }] }));
    ch.replaceChildren(...out.filter(Boolean), ...(fl.length > 1 ? await depth(n, fl) : []));
  };
  // Across the flats (tools/inspect-depth.py): its checks, the sea's level against x and time, the crossing's
  // discharge, and the levels, matter and energy per flat.
  const depth = async (n, fl) => {
    let j;
    try { j = await (await fetch(`${n}/depth.json`, { cache: 'no-store' })).json(); } catch { return []; }
    const out = [el('h3', {}, 'across the flats')];
    const t = el('table', {}, el('tr', {}, el('th', {}, ''), el('th', {}, 'check'), el('th', {}, 'measured')));
    for (const c of j.checks) t.append(el('tr', {}, el('td', { class: c.ok ? 'ok' : 'wrong' }, c.ok ? 'ok' : 'WRONG'), el('td', {}, c.what), el('td', {}, c.measured)));
    out.push(el('figure', {}, el('figcaption', {}, `arrival (5 mm up) ${fl.map((f) => `f${f} ${j.arrival[f] ?? '-'} s`).join(', ')}; long-wave time per flat ${j.wave_s} s`), t));
    out.push(el('figure', {}, el('figcaption', {}, 'sea level against x (physical) and time, down; a band per flat, the back on top; red up, blue down, 5 cm full'), await frame(`${n}/depth-kymo.png`, null, 1)));
    out.push(el('figure', {}, el('figcaption', {}, 'from above, each second (tools/inspect-plan.py): a row a flat, the front at the bottom, x physical; colour the level, 5 cm full, brown dry bed; white the surface flow along x, 0.5 m/s a half cell; yellow the crossing\'s discharge to the next flat, up toward the back'), await frame(`${n}/plan.png`, null, 1)));
    out.push(el('figure', {}, el('figcaption', {}, 'the crossing\'s discharge q per unit and tick, a band per pair; red a to b, blue b to a, yellow a grain trade'), await frame(`${n}/depth-q.png`, null, 1)));
    const by = (col, caption, scale) => chart({ caption, lines: fl.map((f) => ({ scenario: n, file: 'depth', flat: f, col, scale, label: `flat ${f}` })) });
    out.push(await by('surface_m', 'sea level over its start per flat, cm', 100));
    out.push(await by('liquid', 'liquid per flat, front particles'));
    out.push(await by('grain', 'soil and grain per flat, front particles'));
    out.push(await by('ke', 'kinetic energy per flat: half v squared summed over front particles, m2/s2'));
    out.push(await by('bed_excess_m', 'steepest bed step to the next flat past dz tan(30), cm', 100));
    return out;
  };
  sel.onchange = () => { draw(); charts(); };
  sec.oninput = draw;
  zoom.onchange = draw;
  await draw();
  await charts();
}

await loadNotes();
try {
  list = await (await fetch('bugs.json', { cache: 'no-store' })).json();
  const by = (l) => list.bugs.filter((b) => b.layer === l).length;
  document.getElementById('meta').textContent = `${list.bugs.length} bugs (${by('hinterland')} hinterland, ${by('front')} front 2D), run at ${list.commit} on ${list.date}.`;
  await index();
} catch (e) { document.getElementById('grid').append(el('p', {}, 'no bugs.json yet: ' + e.message)); }
addEventListener('hashchange', route);
route();
