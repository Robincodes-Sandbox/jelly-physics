# Integrate: every mergeable branch into master

Robin, 4 Nov 2026: "everything mergable to main plz". Branch `integrate` (worktree `~/Projects/pixel-game-4-integrate`),
from origin/master 0554081. Each branch merged with `git merge --no-ff origin/<branch>`, committed and pushed after
its build and tests. When the gate and browser checks are green, master fast-forwards to integrate.

Order: stability, smoothing, pockets, flour (carries new-materials), melting, steam-detail, guns. Out: backdrops
(unfinished) and every older branch.

Rules for conflicts: built wasm takes either side and is rebuilt once at the end (`tools/build-web.sh`);
docs/branches.md, STATE.md, docs/backport.md keep both sides; code keeps both features. Material ids follow flour's
6-bit scheme. A branch that turns the gate red without a small merge fix is reverted (`git revert -m 1`) with the
failing case's numbers here. Bands are never widened.

## Merged

- stability (a57e865) at 6a480b9: clean merge; build ok, jp-play, jp-render, jp-gpu tests ok. Tickets #140, #141 (no
  branches.md section on the branch; from its commits).
- smoothing (9600c45) at d4e8507: build ok, jp-play, jp-render, jp-gpu, jp-webgpu tests ok. Ticket #157.
- pockets (08a4d9a) at e4164e7: clean merge; build ok, jp-play, jp-materials, jp-character, jp-gpu, jp-harness tests
  ok. Tickets #160, #161. Robin accepted its three flats regressions (gravel-summit, water-on-sleeping-island,
  cross-grain-sub: grains at full bulk density, so liquid inside them is extra volume until pore water stage 1;
  flats are parked, ADR 0062); ROBIN-TODO item 13 taken out. Basalt has no palette tile yet (#173).

## Conflicts and resolutions

- smoothing: public/viewer/gpu/jp_webgpu.js and jp_webgpu_bg.wasm, took the branch's (rebuilt at the end).

## Gate and checks

## Next

1. merge flour
