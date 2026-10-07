// The CPU reference in wasm, for the viewer and the side-by-side page. Threads need a cross-origin isolated page
// (COOP and COEP headers) for shared memory: then the threaded build (ADR 0024), its pool of web workers sized by
// `want` (natively four beat ten, ADR 0021). Otherwise, or with one thread wanted, the single-threaded jp.wasm,
// instantiated from bytes so a server without the application/wasm type still works. Both run the same bits.
// Resolves to [exports, threads].
export async function load(want) {
  if (self.crossOriginIsolated && want > 1) {
    try {
      const mt = await import('./mt/jp_web.js');
      const exports = await mt.default({ module_or_path: new URL('mt/jp_web_bg.wasm', import.meta.url) });
      await mt.initThreadPool(want);
      return [exports, want];
    } catch (e) {
      console.warn('threaded build failed, falling back:', e);
    }
  }
  const res = await fetch(new URL('jp.wasm', import.meta.url));
  if (!res.ok || res.headers.get('content-type')?.startsWith('text/html')) throw new Error('viewer/jp.wasm missing: build the web crate');
  const { instance } = await WebAssembly.instantiate(await res.arrayBuffer(), {});
  return [instance.exports, 1];
}

// A name the wasm wrote into its memory.
export function text(jp, ptr, len) {
  return new TextDecoder().decode(new Uint8Array(jp.memory.buffer, ptr, len).slice());
}
