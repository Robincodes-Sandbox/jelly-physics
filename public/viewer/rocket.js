// The rocket as the page draws it (pixel-game-4#112); its flight, motor and fuze are the engine's (jp-play's rocket.rs).

// A rocket as drawn, world pixels at 1.5 cm: a third of the RPG-7's (a game choice, #178, its row in data/guns.toml),
// 0.32 m long, the 28 mm warhead in front of a 13 mm tube; its flame, and the glow at the nozzle.
const ROCKET_PX = { len: 21, head: 6, head_w: 1.9, tube_w: 0.9, fin: 1.3, flame: 23, glow: 3 };

// A rocket along its heading: the tube and fins, the warhead at the nose (x, y), and while the motor burns a flame
// behind it. The smoke is the engine's, from the exhaust's soot in the air.
export function drawRocket(g, n) {
  const R = ROCKET_PX;
  g.save();
  g.translate(n.x, n.y); g.rotate(n.aim);
  g.globalCompositeOperation = 'source-over';
  g.fillStyle = '#3a3f2c';
  g.fillRect(-R.len, -R.tube_w / 2, R.len - R.head, R.tube_w);
  g.fillRect(-R.len, -R.head_w / 2, R.fin, R.head_w);
  g.fillStyle = '#4b5236';
  g.beginPath(); g.moveTo(0, 0); g.lineTo(-R.head * 0.45, -R.head_w / 2); g.lineTo(-R.head, -R.head_w / 2); g.lineTo(-R.head, R.head_w / 2); g.lineTo(-R.head * 0.45, R.head_w / 2); g.closePath(); g.fill();
  if (n.burning) {
    g.globalCompositeOperation = 'lighter';
    const f = g.createLinearGradient(-R.len, 0, -R.len - R.flame, 0);
    f.addColorStop(0, 'rgba(255,250,220,0.95)'); f.addColorStop(0.25, 'rgba(255,170,60,0.7)'); f.addColorStop(1, 'rgba(255,60,10,0)');
    g.fillStyle = f;
    g.beginPath(); g.moveTo(-R.len, -R.tube_w); g.lineTo(-R.len - R.flame, 0); g.lineTo(-R.len, R.tube_w); g.closePath(); g.fill();
    const b = g.createRadialGradient(-R.len, 0, 0, -R.len, 0, R.glow);
    b.addColorStop(0, 'rgba(255,240,200,0.8)'); b.addColorStop(1, 'rgba(255,90,20,0)');
    g.fillStyle = b; g.fillRect(-R.len - R.glow, -R.glow, 2 * R.glow, 2 * R.glow);
  }
  g.restore();
}
