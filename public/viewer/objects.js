// Read the physical mask and pose; coupled masks are already in the GPU picture.
const BLINK_S = 0.09;

export function drawObjects(g, snapshot, rgb) {
  if (!snapshot) return;
  if (snapshot.version !== 1) throw new Error('object snapshot version');
  for (const o of snapshot.shapes) {
    g.save(); g.translate(o.x, o.y); g.rotate(o.angle);
    g.globalCompositeOperation = 'source-over';
    if (!o.coupled) {
      const occupied = (x, y) => x >= 0 && y >= 0 && x < o.w && y < o.h && o.cells[y * o.w + x] !== 0;
      g.beginPath();
      for (let y = 0; y < o.h; y++) for (let x = 0; x < o.w; x++) {
        const material = o.cells[y * o.w + x];
        if (!material) continue;
        g.fillStyle = `rgb(${(rgb[material] ?? [130, 145, 125]).join(',')})`;
        g.fillRect(x, y, 1, 1);
        if (!occupied(x - 1, y)) { g.moveTo(x, y); g.lineTo(x, y + 1); }
        if (!occupied(x + 1, y)) { g.moveTo(x + 1, y); g.lineTo(x + 1, y + 1); }
        if (!occupied(x, y - 1)) { g.moveTo(x, y); g.lineTo(x + 1, y); }
        if (!occupied(x, y + 1)) { g.moveTo(x, y + 1); g.lineTo(x + 1, y + 1); }
      }
      g.strokeStyle = '#d8d2b0'; g.lineWidth = 0.35;
      g.stroke();
    }
    const run = o.full_fuse - o.fuse;
    if (o.armed && o.full_fuse > 0 && run > 0.005 && run % (o.full_fuse / 3) < BLINK_S) {
      g.globalCompositeOperation = 'lighter';
      const x = o.w / 2, y = o.h / 2;
      const b = g.createRadialGradient(x, y, 0, x, y, 7);
      b.addColorStop(0, 'rgba(255,240,230,0.95)'); b.addColorStop(0.3, 'rgba(255,40,30,0.7)'); b.addColorStop(1, 'rgba(255,0,0,0)');
      g.fillStyle = b; g.fillRect(x - 7, y - 7, 14, 14);
    }
    g.restore();
  }
}
