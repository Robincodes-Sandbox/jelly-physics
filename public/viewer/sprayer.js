// The sprayer's controls and readout (pixel-game-4#191, ADR 0115): a stream row's width, set through the engine
// (`GpuView::vehicle_stream_width`, held to the row's range in data/mounts.toml), and what it delivers at the power and
// width set (`GpuView::vehicle_stream_rate`, jp-play sprayer.rs): width px and cm, mass flow kg/s and the jet's force
// N, by ADR 0110's laws at the world's scale. The keys are control.js's, [ narrower and ] wider while a stream is
// picked; the pad's d-pad left and right (gamepad.js).
//
// POTENTIAL: the width becomes a field of the controller's intent (#273, cpu-loop's control.rs) once that lands, so a
// machine player sets it as it sets the power.

// The width's step, px: a key press or a d-pad press.
export const WIDTH_STEP = 1;

// What mount `m`'s picked stream delivers now, or null for anything else: { widthPx, widthM, speed m/s, flow kg/s,
// force N, kg one particle, lo, hi px }.
export function rate(m) {
  const w = m?.weapon();
  if (w?.kind !== 'stream') return null;
  const a = m.view.vehicle_stream_rate(m.id, w.slot, m.power, m.palette());
  if (!a || a.length < 8) return null;
  return { widthPx: a[0], widthM: a[1], speed: a[2], flow: a[3], force: a[4], kg: a[5], lo: a[6], hi: a[7] };
}

// Mount `m`'s picked stream stepped `d` px wider, or set `to` px: returns the width it runs at, or null for no stream.
export function width(m, { d, to } = {}) {
  const r = rate(m);
  if (!r) return null;
  const want = Math.round(to ?? r.widthPx + (d ?? 0));
  return m.setWidth(Math.min(r.hi, Math.max(r.lo, want)));
}

const num = (x, small) => x.toFixed(x < small ? 2 : x < 10 * small ? 1 : 0);

// The readout's parts for rate `r`: the width in px and cm, the flow and the force.
export function readout(r) {
  if (!r) return [];
  return [`w ${r.widthPx} px ${num(r.widthM * 100, 1)} cm`, `${num(r.flow, 1)} kg/s`, `${num(r.force, 1)} N`];
}
