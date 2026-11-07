// The name card (pixel-game-4#212): a material picked by click, key or the radial menu shows its name over the
// bottom left of the play area in a heavy serif, held for a moment, then faded. Picking again starts it over. Under
// prefers-reduced-motion it shows and goes without the fade. It never takes the pointer. Off until `enable()`; the
// Twin Peaks mode switches it on (Robin, 6 Nov: "when selecting a material (twin peaks branch for now) show it in
// strong bold serif bottom left then fades").
// POTENTIAL: could become the normal game's too, one `enable()` in viewer.js.

const HOLD_MS = 1200, FADE_MS = 1500;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
let on = false, el = null, anim = null;

export function enable(v = true) { on = v; if (!v) el?.remove(); }

function make() {
  el = document.createElement('div');
  el.className = 'namecard';
  el.setAttribute('aria-hidden', 'true');
  const s = el.style;
  s.position = 'absolute';
  s.left = '0';
  s.bottom = '0';
  s.zIndex = '3';
  s.pointerEvents = 'none';
  s.userSelect = 'none';
  s.whiteSpace = 'nowrap';
  // System serifs only, the heaviest cut each has: Charter Black and Bodoni on macOS, Georgia elsewhere.
  s.font = "900 40px/1 Charter, 'Bitstream Charter', 'Bodoni 72', 'Iowan Old Style', Georgia, 'Times New Roman', serif";
  s.letterSpacing = '-0.01em';
  s.color = '#f4ead4';
  s.textShadow = '0 2px 0 #000, 0 0 18px #000c';
  s.opacity = '0';
}

// `host` is the play area's box (the pane's .view); the card sits in it, sized to its width.
export function show(name, host) {
  if (!on || !name || !host) return;
  if (!el) make();
  if (el.parentNode !== host) host.append(el);
  const w = host.getBoundingClientRect().width;
  const px = Math.round(Math.min(64, Math.max(24, w * 0.055)));
  el.style.fontSize = `${px}px`;
  el.style.padding = `0 0 ${Math.round(px * 0.45)}px ${Math.round(px * 0.5)}px`;
  el.textContent = name;
  anim?.cancel();
  anim = reduced.matches
    ? el.animate([{ opacity: 1 }, { opacity: 0 }], { duration: HOLD_MS + FADE_MS / 2, easing: 'steps(1, jump-end)', fill: 'forwards' })
    : el.animate([{ opacity: 1 }, { opacity: 1, offset: HOLD_MS / (HOLD_MS + FADE_MS), easing: 'ease-in' }, { opacity: 0 }], { duration: HOLD_MS + FADE_MS, fill: 'forwards' });
}
