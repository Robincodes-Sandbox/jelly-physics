// ?metrics=1: a row of the sim's metrics every tick (jp_harness::metrics::COLUMNS, then the tick's ms), kept for
// the last ten minutes of ticks, plotted under the view and downloadable as CSV. With a saved state the same columns
// come from `jp state <file> --run <s> --csv <out>`, with each phase's ms as well.

const KEEP = 36000;
// Plotted, each scaled to its own maximum over the window shown: [column, colour].
const LINES = [['particles', '#c9cbd0'], ['woken', '#e0a040'], ['settled', '#4aa0e0'], ['tick_ms', '#e05050'], ['grid_cells', '#70c070']];
const SHOWN = ['tick', 'particles', 'added', 'woken', 'settled', 'settled_px', 'substeps', 'pcg_iter', 'grid_cells', 'y_max_px', 'tick_ms'];

export function create(jp) {
  const names = [];
  for (let i = 0; i < jp.jp_metric_count(); i++) {
    const ptr = jp.jp_metric_name(i);
    names.push(new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, jp.jp_name_len()).slice()));
  }
  names.push('tick_ms');
  const cols = names.length;
  const rows = new Float64Array(KEEP * cols);
  const col = (n) => names.indexOf(n);
  const canvas = document.createElement('canvas');
  canvas.height = 120;
  canvas.className = 'metrics';
  const line = document.createElement('div');
  line.className = 'label';
  const m = { n: 0, canvas, line };
  const at = (k) => ((m.n - 1 - k) % KEEP) * cols;

  m.record = (h, ms) => {
    const r = (m.n % KEEP) * cols;
    rows.set(new Float64Array(jp.memory.buffer, jp.jp_metrics(h), cols - 1), r);
    rows[r + cols - 1] = ms;
    m.n++;
  };

  m.plot = () => {
    const ctx = canvas.getContext('2d');
    const w = canvas.width, ht = canvas.height, span = Math.min(m.n, w);
    ctx.fillStyle = '#0e0f11';
    ctx.fillRect(0, 0, w, ht);
    if (!span) return;
    LINES.forEach(([name, colour], li) => {
      const c = col(name);
      let max = 1e-9;
      for (let k = 0; k < span; k++) max = Math.max(max, rows[at(k) + c]);
      ctx.strokeStyle = colour;
      ctx.beginPath();
      for (let k = 0; k < span; k++) {
        const y = ht - 2 - (rows[at(k) + c] / max) * (ht - 14);
        k ? ctx.lineTo(w - 1 - k, y) : ctx.moveTo(w - 1 - k, y);
      }
      ctx.stroke();
      ctx.fillStyle = colour;
      ctx.fillText(`${name} ${max >= 100 ? Math.round(max) : max.toFixed(2)}`, 4 + li * 96, 10);
    });
    const r = at(0);
    line.textContent = SHOWN.map((n) => `${n} ${+rows[r + col(n)].toFixed(2)}`).join('  ');
  };

  m.csv = () => {
    const out = [names.join(',')];
    for (let k = Math.min(m.n, KEEP) - 1; k >= 0; k--) {
      const r = at(k);
      out.push(Array.from(rows.subarray(r, r + cols), (x) => +x.toFixed(4)).join(','));
    }
    return new Blob([out.join('\n') + '\n'], { type: 'text/csv' });
  };
  return m;
}
