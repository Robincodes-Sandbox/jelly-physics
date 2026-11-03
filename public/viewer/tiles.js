// The palette's tiles: each material's own pixels, as the CPU renderer draws them. A throwaway sandbox gets a block of
// every material, one tick to place them, one render; the middle of each block becomes that material's tile, kept
// for the page's life. The world goes at the next restart's jp_reset.

const SCENE = 3, SIZE_M = 0.015, BLOCK = 30, PITCH = 40, TILE = 18;
let cache = null;

// A canvas of TILE x TILE world pixels for every material id in `ids`, from the wasm module `jp`.
export function tiles(jp, ids) {
  if (cache && ids.every((id) => cache.has(id))) return cache;
  cache = new Map();
  const h = jp.jp_create(SCENE, SIZE_M);
  if (h === 0xffffffff) return cache;
  jp.jp_render(h);
  const w = jp.jp_width(h), ht = jp.jp_height(h), vx = jp.jp_view_x0(h), vy = jp.jp_view_y0(h);
  const per = Math.floor(w / PITCH);
  // Blocks from the top of the box down, y up in the world.
  const at = (i) => [5 + (i % per) * PITCH, ht - 5 - BLOCK - Math.floor(i / per) * PITCH];
  ids.forEach((id, i) => {
    const [x, y] = at(i);
    jp.jp_erase(h, vx + x, vy + y, vx + x + BLOCK, vy + y + BLOCK);
    jp.jp_fill(h, id, vx + x, vy + y, vx + x + BLOCK, vy + y + BLOCK);
  });
  jp.jp_step(h);
  // Render first: it can grow the memory, which detaches an older view of it.
  const ptr = jp.jp_render(h);
  const px = new Uint8ClampedArray(jp.memory.buffer, ptr, w * ht * 4);
  const all = new ImageData(new Uint8ClampedArray(px), w, ht);
  const off = (BLOCK - TILE) >> 1;
  ids.forEach((id, i) => {
    const [x, y] = at(i);
    const c = document.createElement('canvas');
    c.width = c.height = TILE;
    // Rows top first in the picture: the block's top row is ht - (y + BLOCK).
    c.getContext('2d').putImageData(all, -(x + off), -(ht - y - BLOCK + off), x + off, ht - y - BLOCK + off, TILE, TILE);
    cache.set(id, c);
  });
  return cache;
}
