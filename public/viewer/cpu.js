// The CPU reference in wasm, for the viewer and the side-by-side page. Threads need a cross-origin isolated page
// (COOP and COEP headers) for shared memory: then the threaded build (ADR 0024), its pool of web workers sized by
// `want` (natively four beat ten, ADR 0021). Otherwise, or with one thread wanted, the single-threaded jp.wasm,
// instantiated from bytes so a server without the application/wasm type still works. Both run the same bits.
// Resolves to [exports, threads].
// The page asks for the engine before the scripts are in (index.html, jpEarly); that answer is taken when it is the
// file wanted and arrived well.
const early = (file) => { const e = globalThis.jpEarly?.cpu; return e?.file === file ? e.got.then((r) => (r.ok ? r : Promise.reject(r))) : Promise.reject(); };
export async function load(want) {
  const v = await version();
  if (self.crossOriginIsolated && want > 1) {
    try {
      const mt = await import(`./mt/jp_web.js${v}`);
      const exports = await mt.default({ module_or_path: early('mt/jp_web_bg.wasm').catch(() => fetch(new URL(`mt/jp_web_bg.wasm${v}`, import.meta.url))) });
      await mt.initThreadPool(want);
      return [exports, want];
    } catch (e) {
      console.warn('threaded build failed, falling back:', e);
    }
  }
  const res = await early('jp.wasm').catch(() => fetch(new URL(`jp.wasm${v}`, import.meta.url)));
  if (!res.ok || res.headers.get('content-type')?.startsWith('text/html')) throw new Error('viewer/jp.wasm missing: build the web crate');
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  return [instance.exports, 1];
}

// A name the wasm wrote into its memory.
export function text(jp, ptr, len) {
  return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, len).slice());
}

// The build's stamp as a query for the wasm and its glue. The server sends no cache headers, so without it a browser
// may run a build from before the last one beside pages that expect the new exports.
let stamp = null;
export async function version() {
  stamp ??= fetch(new URL('build.txt', import.meta.url), { cache: 'no-store' })
    .then((r) => (r.ok && !r.headers.get('content-type')?.startsWith('text/html') ? r.text() : ''))
    .catch(() => '')
    .then((t) => (t.trim() ? `?v=${encodeURIComponent(t.trim().split(' ').pop())}` : ''));
  return stamp;
}
