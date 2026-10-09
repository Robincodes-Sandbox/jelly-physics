// The cases page: one case at a time from data/, picked by the select or stepped with left and right.
const $ = (id) => document.getElementById(id);
const data = 'data/';
let index = { cases: [] };
let shown = [];
let current = null;
let frame = 0;
let playing = null;
const sheets = {};

const fmt = (v) => {
  if (v === null || v === undefined || Number.isNaN(v)) return 'NaN';
  const a = Math.abs(v);
  if (a !== 0 && (a < 1e-3 || a >= 1e5)) return v.toExponential(3);
  return Number(v.toFixed(4)).toString();
};
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

// The same ramp the harness paints with: log speed, 1e-4 to 1 m/s.
const stops = [[10, 14, 60], [20, 140, 200], [230, 220, 60], [230, 60, 40], [255, 255, 255]];
{
  const c = $('ramp').getContext('2d');
  for (let x = 0; x < 160; x++) {
    const f = (x / 159) * 4, i = Math.min(3, Math.floor(f)), u = f - i;
    const col = [0, 1, 2].map((j) => Math.round(stops[i][j] + (stops[i + 1][j] - stops[i][j]) * u));
    c.fillStyle = `rgb(${col})`;
    c.fillRect(x, 0, 1, 1);
  }
}

function fillSelect() {
  const only = $('onlywrong').checked;
  shown = index.cases.filter((c) => !only || !c.pass);
  const sel = $('case');
  sel.innerHTML = '';
  const groups = {};
  for (const c of shown) {
    if (!groups[c.category]) {
      groups[c.category] = document.createElement('optgroup');
      groups[c.category].label = c.category;
      sel.appendChild(groups[c.category]);
    }
    const o = document.createElement('option');
    o.value = c.slug;
    o.textContent = `${c.pass ? 'PASS ' : 'WRONG'} ${c.id.slice(c.category.length + 1) || c.id}`;
    groups[c.category].appendChild(o);
  }
  const n = index.cases.length, bad = index.cases.filter((c) => !c.pass).length;
  $('counts').textContent = `${n - bad} PASS  ${bad} WRONG  of ${n}  at ${index.commit}`;
}

async function show(slug) {
  if (!shown.length) return;
  if (!shown.some((c) => c.slug === slug)) slug = shown[0].slug;
  $('case').value = slug;
  if (location.hash.slice(1) !== slug) history.replaceState(null, '', `#${slug}`);
  const r = await fetch(`${data}${slug}.json`, { cache: 'no-store' });
  const c = await r.json();
  if ($('case').value !== slug) return;
  current = c;
  for (const v of ['look', 'speed']) {
    if (!sheets[`${slug}-${v}`]) {
      const img = new Image();
      img.src = `${data}${slug}-${v}.png?${c.hash}`;
      sheets[`${slug}-${v}`] = img;
    }
  }
  $('verdict').textContent = c.pass ? 'PASS' : 'WRONG';
  $('verdict').className = `verdict ${c.pass ? 'pass' : 'wrong'}`;
  $('title').textContent = `${c.id}: ${c.title}`;
  $('about').textContent = c.about;
  buildFilms(c);
  $('frame').max = c.frames.n - 1;
  setFrame(Math.min(frame, c.frames.n - 1));
  expectTable(c);
  charts(c);
  params(c);
  historyTable(c);
}

function buildFilms(c) {
  const films = $('films');
  films.innerHTML = '';
  const room = Math.max(1, Math.floor((innerWidth - 60) / 2 / c.frames.w));
  const scale = Math.max(1, Math.min(6, room, Math.floor(innerHeight * 0.45 / c.frames.h)));
  for (const v of ['look', 'speed']) {
    const d = document.createElement('div');
    d.innerHTML = `<div class="cap">${(c.films && c.films[v]) || v}</div>`;
    const cv = document.createElement('canvas');
    cv.width = c.frames.w;
    cv.height = c.frames.h;
    cv.style.width = `${c.frames.w * scale}px`;
    cv.style.height = `${c.frames.h * scale}px`;
    cv.dataset.view = v;
    d.appendChild(cv);
    films.appendChild(d);
    sheets[`${c.slug}-${v}`].onload = () => drawFilms();
  }
}

function drawFilms() {
  const c = current;
  if (!c) return;
  for (const cv of $('films').querySelectorAll('canvas')) {
    const img = sheets[`${c.slug}-${cv.dataset.view}`];
    if (!img || !img.complete) continue;
    const { w, h, cols } = c.frames;
    const g = cv.getContext('2d');
    g.clearRect(0, 0, w, h);
    g.drawImage(img, (frame % cols) * w, Math.floor(frame / cols) * h, w, h, 0, 0, w, h);
  }
}

function setFrame(f) {
  frame = f;
  $('frame').value = f;
  $('time').textContent = `${fmt(current.t[f])} s  frame ${f + 1}/${current.frames.n}`;
  drawFilms();
  for (const ch of document.querySelectorAll('.chart')) ch.draw();
}

function expectTable(c) {
  const rows = c.expect.map((e) => {
    const range = e.lo === e.hi ? fmt(e.lo) : `${fmt(e.lo)} .. ${fmt(e.hi)}`;
    return `<tr class="${e.pass ? '' : 'wrong'}"><td class="${e.pass ? 'pass' : 'wrong'}">${e.pass ? 'PASS' : 'WRONG'}</td><td>${esc(e.kind)}</td>` +
      `<td>${esc(e.label)}</td><td class="num">${fmt(e.value)}</td><td>${range}</td><td class="dim">${esc(e.basis)}</td></tr>`;
  });
  $('expect').innerHTML = `<tr><th></th><th>kind</th><th>series reduce window</th><th>value</th><th>range</th><th>basis</th></tr>${rows.join('')}`;
}

// The case's own series and the judged ones first, then the rest of the defaults.
function charts(c) {
  const box = $('charts');
  box.innerHTML = '';
  const judged = new Set(c.expect.map((e) => e.series));
  const own = c.series.slice(15).map((s) => s.name);
  const order = [...c.series].sort((a, b) => {
    const k = (s) => (judged.has(s.name) ? 0 : own.includes(s.name) ? 1 : 2);
    return k(a) - k(b);
  });
  for (const s of order) {
    const d = document.createElement('div');
    d.className = `chart${judged.has(s.name) ? ' judged' : ''}`;
    d.innerHTML = `<div class="cap">${esc(s.name)} <span class="dim">${esc(s.unit)}</span><span></span></div>`;
    const cv = document.createElement('canvas');
    d.appendChild(cv);
    box.appendChild(d);
    const exps = c.expect.filter((e) => e.series === s.name);
    d.draw = () => drawChart(cv, d.querySelector('.cap span:last-child'), c, s, exps);
    const pick = (ev) => {
      const r = cv.getBoundingClientRect();
      const t = ((ev.clientX - r.left) / r.width) * c.seconds;
      let best = 0;
      c.t.forEach((x, i) => { if (Math.abs(x - t) < Math.abs(c.t[best] - t)) best = i; });
      setFrame(best);
    };
    cv.onmousedown = (ev) => { pick(ev); cv.onmousemove = (e) => e.buttons && pick(e); };
  }
  for (const ch of box.querySelectorAll('.chart')) ch.draw();
}

function drawChart(cv, readout, c, s, exps) {
  const dpr = devicePixelRatio || 1;
  const W = Math.round(cv.clientWidth * dpr), H = Math.round(cv.clientHeight * dpr);
  if (cv.width !== W || cv.height !== H) { cv.width = W; cv.height = H; }
  const g = cv.getContext('2d');
  g.fillStyle = '#16171a';
  g.fillRect(0, 0, W, H);
  const vals = s.v.filter((v) => v !== null);
  let lo = Math.min(...vals, Infinity), hi = Math.max(...vals, -Infinity);
  // A range bounds the axis only where it is near the data, so a loose band does not flatten the line.
  for (const e of exps) {
    for (const b of [e.lo, e.hi]) {
      if (!Number.isFinite(lo) || Math.abs(b - (lo + hi) / 2) < 4 * Math.max(hi - lo, Math.abs(hi) * 0.1, 1e-9)) {
        lo = Math.min(lo, b);
        hi = Math.max(hi, b);
      }
    }
  }
  if (!Number.isFinite(lo)) { lo = 0; hi = 1; }
  if (hi - lo < 1e-12) { const d = Math.abs(hi) * 0.05 || 1; hi += d; lo -= d; }
  const pad = (hi - lo) * 0.08;
  lo -= pad; hi += pad;
  const X = (t) => (t / c.seconds) * (W - 1);
  const Y = (v) => H - 1 - ((v - lo) / (hi - lo)) * (H - 1);
  for (const e of exps) {
    const x0 = X(e.from), x1 = X(e.to);
    g.fillStyle = e.pass ? 'rgba(127,191,127,0.10)' : 'rgba(224,112,90,0.12)';
    g.fillRect(x0, 0, Math.max(1, x1 - x0), H);
    g.fillStyle = e.pass ? 'rgba(127,191,127,0.22)' : 'rgba(224,112,90,0.25)';
    const ya = Y(Math.min(e.hi, hi)), yb = Y(Math.max(e.lo, lo));
    g.fillRect(x0, ya, Math.max(1, x1 - x0), Math.max(dpr, yb - ya));
  }
  g.fillStyle = '#6c6f77';
  g.font = `${10 * dpr}px ui-monospace,Menlo,monospace`;
  g.fillText(fmt(hi - pad), 3 * dpr, 11 * dpr);
  g.fillText(fmt(lo + pad), 3 * dpr, H - 3 * dpr);
  g.strokeStyle = '#c9cbd0';
  g.lineWidth = dpr;
  g.beginPath();
  let pen = false;
  s.v.forEach((v, i) => {
    if (v === null) { pen = false; return; }
    const x = X(c.t[i]), y = Y(v);
    if (pen) g.lineTo(x, y); else g.moveTo(x, y);
    pen = true;
  });
  g.stroke();
  const xf = X(c.t[frame]);
  g.fillStyle = '#e6e7ea';
  g.fillRect(xf, 0, dpr, H);
  readout.textContent = fmt(s.v[frame]);
}

function params(c) {
  const rows = [
    ['pixel', `${fmt(c.pixel_m * 100)} cm`],
    ['world', `${c.world[0]} x ${c.world[1]} px inside the walls`],
    ['seconds', `${fmt(c.seconds)} s, ${fmt(c.sample_hz)} samples a second`],
    ['ms a tick', fmt(c.ms_tick)],
    ['work a tick', `${fmt(c.work)} particle-substeps`],
    ['hash', c.hash],
    ...Object.entries(c.set).map(([k, v]) => [`set ${k}`, v]),
  ];
  $('params').innerHTML = rows.map(([k, v]) => `<tr><th>${esc(k)}</th><td>${esc(v)}</td></tr>`).join('');
}

function historyTable(c) {
  const rows = [...c.history].reverse().map((h) =>
    `<tr><td>${esc(h.commit)}</td><td class="${h.pass ? 'pass' : 'wrong'}">${h.pass ? 'PASS' : 'WRONG'}</td>` +
    `<td class="num">${fmt(h.ms_tick)}</td><td class="num">${fmt(h.work)}</td><td>${esc(h.hash)}</td></tr>`);
  $('history').innerHTML = `<tr><th>commit</th><th></th><th>ms a tick</th><th>work a tick</th><th>hash</th></tr>${rows.join('')}`;
}

function step(d) {
  if (!shown.length) return;
  const i = shown.findIndex((c) => c.slug === $('case').value);
  show(shown[(i + d + shown.length) % shown.length].slug);
}

function play() {
  if (playing) {
    clearInterval(playing);
    playing = null;
    $('play').textContent = 'play';
    return;
  }
  $('play').textContent = 'pause';
  if (frame >= current.frames.n - 1) setFrame(0);
  playing = setInterval(() => {
    if (frame >= current.frames.n - 1) return play();
    setFrame(frame + 1);
  }, 1000 / current.sample_hz);
}

$('case').onchange = () => show($('case').value);
$('prev').onclick = () => step(-1);
$('next').onclick = () => step(1);
$('play').onclick = play;
$('frame').oninput = () => setFrame(Number($('frame').value));
$('onlywrong').onchange = () => { fillSelect(); show($('case').value); };
addEventListener('keydown', (e) => {
  if (e.target.tagName === 'SELECT' && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) return;
  if (e.key === 'ArrowLeft') { e.preventDefault(); step(-1); }
  else if (e.key === 'ArrowRight') { e.preventDefault(); step(1); }
  else if (e.key === ' ') { e.preventDefault(); play(); }
});
addEventListener('hashchange', () => show(location.hash.slice(1)));
addEventListener('resize', () => current && (buildFilms(current), drawFilms(), charts(current)));

index = await (await fetch(`${data}index.json`, { cache: 'no-store' })).json();
fillSelect();
show(location.hash.slice(1));
