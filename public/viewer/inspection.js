// ADR 0157. The GPU does the neighbourhood checks. No readback or extra
// animation loop, and no preference stored in the player's saved scene.
const filters = {
  all: [31, 'All suspects', 'Possible defects. Real drops and thin jets can also light up.'],
  holes: [1, 'Pinholes', 'One empty pixel surrounded on four sides.'],
  seams: [2, 'Seams', 'A one-pixel air channel between parallel banks.'],
  strands: [4, 'Strands', 'A single line of material with air on both sides.'],
  specks: [8, 'Specks', 'A lone material pixel with eight empty neighbours.'],
  gaps: [16, 'Depth gaps', 'One unfilled pixel surrounded by foreground coverage.'],
  depth: [32, 'Depth outline', 'All foreground edges, including intentional ones.'],
};

export function pictureInspector(current) {
  const requested = new URLSearchParams(location.search).get('glitches');
  let open = Object.hasOwn(filters, requested);
  let choice = open ? requested : 'all';
  let host, select, compare, note;
  let hidden = false, map = 0;
  function update() {
    const pane = current();
    if (open && !host) create();
    if (!host) return;
    host.hidden = !open;
    showPause();
    const ready = !!pane?.view?.set_inspection && !map;
    note.textContent = !pane?.view?.set_inspection ? 'Requires the WebGPU viewer.' :
      map ? 'Return to the normal picture to see marks.' : filters[choice][2];
    compare.disabled = select.disabled = !ready;
    compare.textContent = hidden ? 'Show pink' : 'Hide pink';
    compare.setAttribute('aria-pressed', String(!hidden));
    pane?.view?.set_inspection?.(open && ready && !hidden ? filters[choice][0] : 0);
    pane?.presentNow();
  }
  function showPause() {
    const paused = document.getElementById('pause')?.getAttribute('aria-pressed') === 'true';
    host.shadowRoot.querySelector('small').textContent = paused ? 'Paused · K resume' : 'K pause · Shift G';
  }
  function toggle() {
    open = !open;
    hidden = false;
    update();
  }
  function create() {
    host = document.createElement('aside');
    host.id = 'picture-inspector';
    host.setAttribute('aria-label', 'Picture inspector');
    const root = host.attachShadow({ mode: 'open' });
    root.innerHTML = `<style>
      :host{position:fixed;right:12px;bottom:max(12px,env(safe-area-inset-bottom));z-index:800;
        box-sizing:border-box;width:min(324px,100vw - 24px);padding:12px;background:#12171ff5;
        color:#f6f8fb;border:1px solid #475060;border-radius:10px;font:13px/1.4 system-ui;
        box-shadow:0 6px 24px #0013;text-align:left}
      :host([hidden]){display:none}header,div{display:flex;align-items:center;gap:8px}
      header{margin-bottom:8px}b{flex:1}b:before{content:'';display:inline-block;width:16px;height:3px;
        background:#ff0091;vertical-align:middle;margin-right:7px}
      select,button{color:inherit;font:inherit;border:1px solid #566275;border-radius:5px;
        background:#263141;cursor:pointer;padding:6px 9px}select{flex:1;min-width:0}
      button:hover,select:hover{background:#384860}small{color:#b7c4d6;font-size:12px}
      p{margin:8px 0 0;color:#d0d8e3}header button{padding:2px 6px}
      @media(pointer:coarse){:host{bottom:auto;top:20%}}
    </style>
    <header><b>Picture inspector</b><small>K pause · Shift G</small><button aria-label="Close inspector">Close</button></header>
    <div><select aria-label="Highlight"></select><button></button></div><p aria-live="polite"></p>`;
    select = root.querySelector('select');
    for (const [key, [, label]] of Object.entries(filters)) select.add(new Option(label, key));
    select.value = choice;
    select.onchange = () => { choice = select.value; hidden = false; select.blur(); update(); };
    note = root.querySelector('p');
    compare = root.querySelector('div button');
    compare.onclick = () => { hidden = !hidden; update(); };
    root.querySelector('header button').onclick = toggle;
    host.addEventListener('keydown', e => {
      if (e.key === 'Escape') { e.stopPropagation(); toggle(); }
      else if (e.composedPath()[0] === select && !e.shiftKey) e.stopPropagation();
    });
    document.body.append(host);
    const pause = document.getElementById('pause');
    if (pause) new MutationObserver(showPause).observe(pause, {attributes:true, attributeFilter:['aria-pressed']});
  }
  return { toggle, attach(kind) { map = kind; update(); } };
}
