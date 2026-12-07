// Lightweight phone crash & hardware listener for local LAN testing.
// Active automatically on LAN phone loads (192.168.x.x / *.local) or with ?diag=1; silent on public/localhost hosts.
// Posts JSON events to /diag/report.php (-> ~/Projects/.jelly-diag/reports.jsonl), including a sessionStorage
// breadcrumb so even an iOS Safari WebContent process kill is reported on the next reload.

const ENDPOINT = '/diag/report.php';
const BREADCRUMB_KEY = 'jp.phone.alive';
const HEARTBEAT_MS = 5000;
const MAX_BEATS = 24;

let on = false;
let sid = '';
let getSnap = () => ({});
let sent = 0;
let beats = 0;

function isLanHost() {
  const h = location.hostname;
  return /^(192\.168\.|10\.|172\.(1[6-9]|2\d|3[01])\.)/.test(h) || h.endsWith('.local');
}

function post(kind, data, beacon = false) {
  if (!on || sent > 120) return;
  sent++;
  const payload = JSON.stringify({ sid, at: Math.round(performance.now()), kind, data });
  if (beacon && navigator.sendBeacon) {
    try {
      if (navigator.sendBeacon(ENDPOINT, new Blob([payload], { type: 'application/json' }))) return;
    } catch { /* fall through */ }
  }
  fetch(ENDPOINT, { method: 'POST', keepalive: true, headers: { 'content-type': 'application/json' }, body: payload }).catch(() => {});
}

export function report(kind, data = {}) {
  if (!on) return;
  post(`phone.${kind}`, { ...data, snap: getSnap() });
}

export function init({ phoneOn, snapshot }) {
  const force = new URLSearchParams(location.search).has('diag');
  if (!force && !(phoneOn && isLanHost())) return false;
  on = true;
  sid = Math.random().toString(36).slice(2, 8);
  getSnap = snapshot ?? (() => ({}));

  // If the previous page died without firing pagehide (e.g. iOS Safari WebContent OOM/GPU kill), report its last state.
  try {
    const prev = sessionStorage.getItem(BREADCRUMB_KEY);
    if (prev) post('phone.prev_crash', JSON.parse(prev));
  } catch { /* ignore */ }

  const saveBreadcrumb = (extra = null) => {
    try {
      sessionStorage.setItem(BREADCRUMB_KEY, JSON.stringify({ sid, t: new Date().toISOString(), ...(extra ? { lastAction: extra } : {}), ...getSnap() }));
    } catch { /* ignore */ }
  };
  saveBreadcrumb('init');
  for (const ev of ['pointerdown', 'resize']) {
    addEventListener(ev, (e) => {
      const target = e.target?.id || e.target?.tagName || ev;
      saveBreadcrumb(`${ev}:${target}`);
    }, { passive: true, capture: true });
  }

  // Startup hardware & WebGPU adapter report.
  (async () => {
    const info = {
      url: location.href,
      ua: navigator.userAgent,
      screen: [screen.width, screen.height],
      win: [innerWidth, innerHeight],
      dpr: devicePixelRatio,
      isolated: self.crossOriginIsolated,
      cores: navigator.hardwareConcurrency ?? null,
      gpuApi: 'gpu' in navigator,
    };
    if ('gpu' in navigator) {
      try {
        const a = await navigator.gpu.requestAdapter({ powerPreference: 'high-performance' });
        if (a) {
          const i = a.info ?? {};
          const L = a.limits;
          info.adapter = {
            vendor: i.vendor, architecture: i.architecture, device: i.device, description: i.description,
            fallback: i.isFallbackAdapter ?? a.isFallbackAdapter ?? false,
            limits: {
              maxStorageBuffersPerShaderStage: L.maxStorageBuffersPerShaderStage,
              maxStorageBufferBindingSize: L.maxStorageBufferBindingSize,
              maxTextureDimension2D: L.maxTextureDimension2D,
              maxComputeInvocationsPerWorkgroup: L.maxComputeInvocationsPerWorkgroup,
            },
          };
        } else info.adapter = null;
      } catch (e) {
        info.adapterError = String(e);
      }
    }
    post('phone.start', info);
  })();

  // Uncaught errors & unhandled promise rejections.
  addEventListener('error', (e) => {
    post('phone.error', {
      message: e.message,
      file: e.filename,
      line: e.lineno,
      col: e.colno,
      stack: e.error?.stack?.slice(0, 2000) ?? '',
      snap: getSnap(),
    });
  });
  addEventListener('unhandledrejection', (e) => {
    const r = e.reason;
    post('phone.rejection', {
      message: r instanceof Error ? r.message : String(r),
      stack: r instanceof Error ? (r.stack ?? '').slice(0, 2000) : '',
      snap: getSnap(),
    });
  });

  // Console errors and WebGPU validation warnings.
  const webgpuWarn = /While (validating|calling) \[|\[Invalid |exceeds the maximum|device lost/i;
  for (const lvl of ['error', 'warn']) {
    const orig = console[lvl].bind(console);
    console[lvl] = (...args) => {
      orig(...args);
      const text = args.map((x) => (x instanceof Error ? `${x.message}\n${x.stack}` : String(x))).join(' ').slice(0, 2000);
      if (lvl === 'error' || webgpuWarn.test(text)) post(`phone.console_${lvl}`, { text, snap: getSnap() });
    };
  }

  // Periodic performance & state heartbeat + breadcrumb update.
  const timer = setInterval(() => {
    saveBreadcrumb();
    if (document.hidden || beats >= MAX_BEATS) return;
    beats++;
    post('phone.perf', getSnap());
  }, HEARTBEAT_MS);

  // Clean exit clears the crash breadcrumb; send final state via sendBeacon.
  addEventListener('pagehide', () => {
    clearInterval(timer);
    try { sessionStorage.removeItem(BREADCRUMB_KEY); } catch { /* ignore */ }
    post('phone.exit', getSnap(), true);
  });

  return true;
}

export const active = () => on;
