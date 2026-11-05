// Stability of settled matter (pixel-game-4#140): a pile of a material (poured for 3 s from a 32 px tap, or a 150 x 60 block with MODE=block) on the sandbox floor at 1.5 cm,
// on the live GPU path, stepped one tick per capture (the native harness, the same solver and picture kernels the
// viewer runs, so the sim is paused between ticks by construction and every frame is recorded, with every
// particle's position, velocity and sleep bit). After the settle time an 8 px tap drops the same material on the
// middle for half a second (the disturbance test), then it runs on. The analysis is tools/jitter-analyse.py.
// node tools/jitter.mjs [material ...]   env: SETTLE (20) AFTER (20) MODE (pour|block) POUR (3 s) RAW (/tmp/jitter) OUT (~/Movies/jelly-jitter)
// Wait for the GPU first (the gpuwait function of the working notes); this process's name is in its pattern.
import { execFileSync } from 'node:child_process';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const mats = process.argv.slice(2);
if (!mats.length) mats.push('sand');
const { SETTLE = '20', AFTER = '20', MODE = 'pour', POUR = '3', RAW = '/tmp/jitter', OUT = join(homedir(), 'Movies/jelly-jitter') } = process.env;
const env = { ...process.env, PATH: `/opt/homebrew/opt/rustup/bin:${homedir()}/.cargo/bin:/opt/homebrew/bin:${process.env.PATH}` };
for (const m of mats) {
  const raw = join(RAW, m);
  console.log(`== ${m}`);
  if (!process.env.SKIP_RUN) execFileSync(join(root, 'target/release/examples/jitter'), [raw, SETTLE, AFTER, m, MODE, POUR], { stdio: 'inherit', cwd: root, env });
  execFileSync('python3', [join(root, 'tools/jitter-analyse.py'), raw, join(OUT, m)], { stdio: 'inherit', cwd: root, env });
}
