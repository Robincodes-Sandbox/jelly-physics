# WORKSHOP-LIVE: merge the Workshop into master and prepare it for solarise.dev

Robin, 15 Dec 2026: *"let's get the workshop build merged in with master etc please and live. you can add feature
flags (leave everything on for now) also show an initial helpful 'dont show again' modal outlining the interesting
things people can do and an option to automatically load any given config related to each"*, *"also default
character pressure to full, make the max pressure 2x max and min pressure 4x min"*, *"have a couple of
spinning/motor levels as presets too, and a few other interesting presets"*.

The overseer (Claude) deploys to solarise.dev. You do not deploy anything.

## 1. Merge
- Merge `origin/master` (one README commit) into `controls`. Resolve anything, run the existing checks.
- Do not touch ~/Projects/pixel-game-4 (Robin's checkout of master has his own uncommitted files). Master moves
  on the remote only, at the end: `git push origin controls:master` as a fast-forward. Never force.

## 2. Feature flags
- One small module, `public/viewer/flags.js`: a named list of the Workshop's features (each a key and a one-line
  description), all ON by default. Override with `?flags=-name,-name` in the URL for testing. Each feature checks
  its flag where it mounts; turning one off hides it cleanly, with no errors in the console.
- List the flags in the receipt.

## 3. Character pressure
- Find the control for the jelly characters' pressure (Robin's word; the setting that makes a character firmer or
  softer). If you are not sure which control he means, say which one you chose and why in the receipt. The hose
  slider (`hose-strength`) is a different thing.
- The default is the top of the current range ("full").
- New maximum: twice the current maximum. New minimum: a quarter of the current minimum, so the range widens both
  ways. If the minimum is zero or the solver can't take it, say so and keep the closest safe value.
- Check the physics stays stable at both new ends: record a character at the new max and the new min for a few
  seconds and report from the numbers (no blow-ups, NaNs or tunnelling).

## 4. Presets
- At least six named presets, each a complete config that loads in one click into a clean world:
  - at least two spinning or motor levels (a wheel or rotor driving things, a machine with moving parts),
  - the rest whatever is most interesting to play with: things people would not find on their own.
- Store them as files in the repo (the existing setups format is fine) so they ship with the build; they must load
  on the static host with no PHP.
- Each preset has a name, one plain sentence saying what to try, and loads with the camera framed on the action.

## 5. Intro modal
- On first visit, a modal: what you can do here, each item in one plain line, each with a "Load this" button that
  loads its preset and closes the modal. A "Don't show again" checkbox (localStorage); a way to reopen it from the
  top bar. Reuse the existing intro (`modal.js`, `jp.intro.hide`) rather than adding a second one.
- Plain, factual copy: no emojis, no exclamation marks, no em dashes. Short headings that say what is under them.
- Works on a phone (390x844) and with the keyboard (focus trapped, Esc closes).

## Acceptance
- Every preset loads from the modal and from wherever presets are listed, on a static server with no PHP.
- Flags: all on by default; `?flags=-x` hides x with no console errors.
- Phone and desktop screenshots of the modal in docs/receipts/WORKSHOP-LIVE/.
- Commit and push each step. Receipt at docs/receipts/WORKSHOP-LIVE.md with the merge commit, the flags, the
  pressure numbers before and after, the preset list and the final commit to deploy. Stop.
