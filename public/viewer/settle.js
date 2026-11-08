// Settle mode on the viewer (ADR 0116, pixel-game-4#269, #270): the status line's "full sim 1.2 s" / "settling 3.4 s"
// / "settled", and the settle map, which tints matter on the full sim red, settling amber, asleep grains grey and water
// asleep (steady, lapping) blue. `?settle` opens with the map on, L flips it; `?settlemode=0` runs without settle mode,
// the reference: regions stay on the full sim until the sleep's own law finds them still, and water does not lap.

const q = new URLSearchParams(location.search);
let on = q.has('settle') && q.get('settle') !== '0';
const MODE = q.get('settlemode') !== '0';

/// A new view: settle mode as the page asked.
export function attach(view) {
  if (view && !MODE) view.set_settle_mode(false);
}

/// Whether the settle map is the overlay (mode 3) when no heat map is pressed.
export function shown() {
  return on;
}

/// The map on or off; returns whether it is now on.
export function flip() {
  on = !on;
  return on;
}

/// The status line's piece: what the world's matter is doing and for how long since it was last disturbed.
export function text(view) {
  if (!view?.settle_counts) return '';
  const [full, settling, , awakeAge, settled, quiet] = view.settle_counts();
  const mode = MODE ? '' : ' (settle mode off)';
  if (settled) return `  settled${quiet > 0 ? ` (${quiet} quiet)` : ''}${mode}`;
  const s = awakeAge >= 0 ? ` ${awakeAge.toFixed(1)} s` : '';
  return full > 0 ? `  full sim${s}${mode}` : settling > 0 ? `  settling${s}${mode}` : '';
}

/// The numbers a check reads: regions full, settling, asleep, seconds since the youngest awake one was disturbed (-1
/// none), settled, awake but quiet, and seconds since anything was disturbed.
export function reading(view) {
  if (!view?.settle_counts) return null;
  const [full, settling, asleep, awakeAge, settled, quiet] = view.settle_counts();
  return { full, settling, asleep, awakeAge, settled: settled > 0, quiet, since: view.settle_since_s(), mode: MODE };
}
