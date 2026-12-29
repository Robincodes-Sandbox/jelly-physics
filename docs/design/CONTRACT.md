# Design contract: the public sandbox

App kind: instrument or toy. The first act is touch anything and see it answer in under 100 ms.
Scope: the public page (no `?full`). The workbench at `?full` keeps its old interface.

- **User and job.** Someone who searched "falling sand game" or "physics sandbox", on a phone more often than not, with
  ten seconds of patience. They want to pour something and watch what it does.
- **First read.** A scene filling the screen, running and calm, waiting to be poured into. Second: the pot of materials. Third: the page's name.
- **First act.** Press anywhere on the world. Something pours from under the finger within 100 ms, whatever was open.
- **Most frequent loop.** Pick a material, pour, watch, pick another. One tap between pours.
- **Rare but risky.** Clearing the world. One tap, and one tap brings it back; no question asked first.
- **Object model.** A world; a brush with three properties (action, material, size); scenes to start from.
- **Density.** The toy has at least 80 percent of the first screen on a desktop and a phone on its side, and at least
  70 percent on a phone upright (29 December 2026: Hose and Draw are Robin's own request and take a second row of
  buttons there, so they earn the space). Controls are few and large.
- **Hierarchy.** World, brush, materials, scenes, words.
- **Teaching by design.** The cursor is the lesson: it shows the material, the width and the action at true size
  where it will land. The opening scene runs, settled, its water moving a
  little and its wheels hanging loose, until the first press. Nothing pours by itself. Its material is in hand and one
  line over it says what to do.
- **Disclosure.** First screen: actions, a short row of materials, size, undo, scenes. One press away: every material.
  Out of sight: characters, vehicles, weapons, creatures, game modes, engine readouts.
- **Responsive priority.** Phone upright first, then phone on its side, tablet, desktop. Everything needed for the loop
  is in thumb reach at the bottom, or at the side in landscape.
- **Material and light.** The simulation supplies the colour. Chrome is flat, dark, quiet; colour only from matter.
- **Motion.** The chrome moves only in answer to a hand. The world never stops, and nothing in it is set going until a press.
- **References.** See `docs/research/2026-12-28-sandbox-toys-controls.md`.
- **Banned.** Tooltips or hint bubbles as teaching, tours and coach marks, a dialog over the toy on arrival,
  instructions on the working surface beyond the scene's one line, icons without a word for anything that matters, labels under 12 px, sliders
  thinner than a thumb, monospace, emoji, gradients or glass for decoration, "are you sure" for anything undo covers.
- **Finish evidence.** `tools/front/check.mjs` green at the four sizes on touch and mouse; targets at least 44 px on
  touch; the first press pours at every size; frame times no worse than the live page on the same scene; every persona
  in the walkthrough reaches the goal without reading; a hostile review by someone who did not build it.
