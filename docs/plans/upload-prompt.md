# Jelly Physics: build the uploadable version

## What this is for

I'm Robin. Jelly Physics v4 is my 2D physics sandbox (`~/Projects/pixel-game-4`). I want a simpler version of its viewer that I can upload for other people to play with. The engine stays as it is. This job is the interface: fewer controls, a short introduction on load, the canvas filling the screen, a better right-click wheel, a clear pause sign and a proper phone layout.

When I say "get rid of" something, hide its interface. Leave the code in place.

## What I said, word for word

Two voice notes, dictated while I looked at the viewer, so read them for intent. "Model" means "modal". Where the second note disagrees with the first, the second wins.

First note. It stopped at three minutes, mid-sentence:

> okay, Pixel Game 4, I want to finalise this. we're going to make a version of this that we can upload to, so you can branch to a kind of uploadable version. it's going to be simpler. it's going to take away this size toggle. the only size will be x2.5 game. there will be a quality dropdown, but it'll have a label quality next to it. get rid of this, I don't know what this is. I don't know what that button is, get rid of it. don't have this dropdown. you can only have Hall, Mountain, Forest as three buttons. you can change the background for no good reason. get rid of heat and turret for now. when I say get rid, just hide the interface. when it loads, show a little model pixel style explaining velocity, direction, using the keys and size. see if there's any other better options for that. also, keep game controls. you can explain that in the model. also, use game controls. explain the basics on a joypad. I want this panel to be expanded to the right so there's more space. fill up the whole left panel. on a, let's see what it looks like on a. yeah, actually, no, keep it as is. actually, keep it as is. fill the whole screen with the canvas here because I've got these areas left and right, I want you to fill the whole screen mobile. I can't see mobile at the moment, I'm not on it. that wheel, make it better. just make it better. actually, right click should open up multiple layers, so there should be like three layers on the circle, and you just select them, make it easier. okay, bromine, that's cool. right, so if I'm looking at Pixel Game 4, I don't know what it is. basically, on mobile as well, I wanted to fill the whole screen. I want you to have a different interface. I want you to have a materials button. you click that and it opens a model that can view all of the materials and select one, and then that model closes and then you draw with that, obviously. so basically a simpler interface. for the draw and hose options, I don't know the best way to do it. on mobile, just have it as two icons at the top. so you have the materials, you have draw and hose. I want to change hose to... just add text to them. add text, tough hose, and draw. draw, the first time you select draw, it should come up with a little model and also standardize that pixel format for mobile. it's like, do you want to. what? no, no, no

Second note, seven minutes later. "Arrays" is most likely "erase". Its last two sentences were me asking for this prompt to be written:

> okay, so the mobile version of it is going to be single page, full page, it fills the whole screen. so at the top, you'll have the materials button. it's like a circle, you press it, and a big window opens up, and you can scroll down it. and then there's draw and hose and arrays with labels on them. size can be a. on mobile, use pinch to change size, maybe. no, don't actually. have a control that you tap, and it opens up a little control that lets you change size. strength, size, and strength, and direction. you drag it around a circle, there's a little drag handle, and you drag it around in a circle to change direction. and defaults to low on mobile, obviously. also, take away the temperature and the pressure and the HDR options on desktop and mobile. when you pause, have a big little sign in the middle of the screen saying pause. if it pauses because the simulation's crashed, say pause, and then simulation encountered, I don't know. a halt state or a simulation a simulation loop or whatever happens, and then you can unpause it and if it happens three times in a row say it looks like the simulation's kind of stuck. do you want to restart? okay, so like I was saying, when you click the draw button the first time it asks that static or fixed or falling, no, just a toggle will let you. and also do that on desktop when I click pencil, there's a toggle in the top left, or maybe not. actually, let's do there's pencil and then there's. so two separate buttons. one of them is to make material that falls, another is just to draw material in place. so I don't know, you figure out a good button for that because I think that's going to be a lot simpler. now when you're drawing material in place, you can only draw solid material, like water, you wouldn't be able to do that. so just change the list each time. I think that's probably it, actually. and if you click on a material, it always defaults to hose if it's a liquid or it can be sprayed, or draw in place if it's not. so, yeah, so update the prompt because the little chat that I mentioned to Gemini in or Google or whatever is. just update that prompt and finish up the prompt

The frames of my screen as I spoke are in `/Users/robin/Notes/voice/2026-12-07-202823/shots/` and `/Users/robin/Notes/voice/2026-12-07-203516/shots/`. The `note.md` beside each puts every sentence next to its frame. Open the frame just after any "this" or "that" to see what I was pointing at. They are deleted after a week.

## Where things stand

- The branch `upload` exists, cut from `master` at `e3e6bdf0`, in its own worktree: `~/Projects/pixel-game-4-upload`. The only commit on it so far adds this brief (`docs/plans/upload-prompt.md`). Work there, and leave `~/Projects/pixel-game-4` (master) alone.
- Caddy serves the worktree at https://pixel-game-4-upload.projects.localhost/ (it answered 200). Whether it sends the cross-origin isolation headers the threaded CPU build needs has not been checked. The WebGPU path does not need them.
- The ticket is pixel-game-4#326. Note progress on it: `tix note pixel-game-4#326 "text" --by gemini --model <your model>`.

## Read these first

- `CLAUDE.md` in the worktree: the commands table, the rules, "Verifying and showing Robin", the house rules and the Git section. Its "Fresh start" rule is absolute: never open `~/Projects/pixel-game`, `pixel-game-2` or `pixel-game-3`.
- `public/index.html`: all the markup and all the CSS (447 lines).
- `public/viewer/viewer.js` (1,269 lines), then `dropdown.js`, `radial.js`, `wheel.js`, `shapes.js`, `hose.js`, `gamepad.js`, `menu.js`, `phone.js`, `margin.js`, `backdrop.js`, `prefs.js`.

## What has already been found

Line numbers are from `e3e6bdf0`.

| What I pointed at | Where it is |
|---|---|
| Quality dropdown | `#res`, `index.html:293`. The starting value is `density` at `viewer.js:48`, then the saved one at 1120 |
| Size toggle | `#scl`, `index.html:301`. The scale is chosen in `viewer.js` around 1145: `?scale=`, then the saved setting, then `GAME_SCALE` (`'2.5'`) |
| "I don't know what this is" | `#smooth` (edge smoothing), `index.html:311`. My pointer is on it in frame `auto-2026-12-07-202845.jpg` |
| "That button, get rid of it" | The scenario list `#scn` (empty, turret, pool and so on), `index.html:312`, filled in `viewer.js` around 1094. It was open in frame `auto-2026-12-07-202847.jpg` as I said it |
| "This dropdown" | The backdrop list `#bkd`, `index.html:316`, open in frame `auto-2026-12-07-202850.jpg`: hall, mountain, forest, lodge, lodge isometric, purple sea. `pickBackdrop` is at `viewer.js:1107` |
| Heat and turret | `#m-heat` and `#m-gun`, `index.html:338`. `HEAT_TOOL` at `viewer.js:50`; the turret shows when `pane.guns` exists (`viewer.js:595` and `764`); the tool list is `TOOLS` at `viewer.js:630`; their keys H and X are at `viewer.js:856` |
| Temperature, pressure, HDR | `#map-temp`, `#map-pressure` and `#hdr` in the footer, `index.html:417`. Their toggles are at `viewer.js:810`, their keys T, P and Y at 861, and their rows in the controller's Start menu in `menuRows` around 675 |
| Pause | `setPaused` at `viewer.js:1203`. The guard that pauses the run by itself is at `viewer.js:998` to 1064: it sets the text "paused: frames took N ms" or "paused: runaway, N m/s" in `#notice` |
| Draw | `#m-draw`, key B. The pen is in `tools.js`; `shapes.js` adds circle, rectangle, polygon and SVG shapes and already has a setting for whether a shape drops or hangs |
| Tool follows material | `toolFor` at `viewer.js:726`. A solid is `jp.jp_material_family(pane.h, id) === 0`; a solid picked with the hose goes to draw, and anything else picked with the pen goes to the hose |
| Size, strength, direction | Size is `#brush` and `#size`. Hose pressure and aim are in `hose.js` (`press`, `level`, `point`, `aimRad`) |
| Keys hint, bottom right | `#hint-win #keys`, `index.html:371` |
| Controller help | The `#pad` list in the info panel, `index.html:399`; the controller's code is `gamepad.js` |
| Canvas size | `fit` in `viewer.js` around 512. The world is 408 pixels wide and comes from `jp.jp_create_scaled`; `margin.js` paints what is left over at the sides |
| Right-click wheel | `radial.js`, opened by `radial()` at `viewer.js:708`. The controller's material ring is `wheel.js`. The frames from 20:29:43 to 20:30:23 in the first note are where I talk about it |
| Phone layout | `phone.js` (it is on for a coarse pointer, a width up to 700px or a height up to 500px) and the `body.phone` rules in `index.html` from line 249 |
| The page's own dialog | `#ask`, `index.html:423`, called as `ask(text, label, fn)` |

A suggestion, yours to overrule: one small module holding a `SIMPLE` flag that adds a class to `body`, with `?full` in the address putting the whole interface back. Then hiding is mostly CSS, the old interface stays one parameter away, and saved settings from the full viewer (scale, scenario, backdrop, mode) can be ignored while the flag is on. `viewer.js` is already long, so new work goes in small modules of its own.

## The changes

Top and bottom bars, desktop and phone:

1. Remove the size toggle. The only size is x2.5 (game), whatever was saved before.
2. Keep the quality dropdown and put the label "quality" beside it. On a phone it starts on low.
3. Hide the smooth edges button.
4. Hide the scenario list. The sandbox always starts empty.
5. Backdrop becomes three buttons: Hall, Mountain, Forest. No other backdrops are offered.
6. Hide temperature, pressure and HDR: the buttons, their keys and their rows in the controller's Start menu.
7. The left panel stays the width it is. I asked for it wider and then took that back.

Tools, desktop and phone:

8. Hide heat and turret: their buttons, their keys, and their places in the right-click wheel and the controller's tool cycle.
9. Draw becomes two separate buttons. One draws material that falls. The other draws material in place. Choose the icons and the names and tell me what you chose. This replaces the first-time modal I started describing at the end of the first note.
10. Drawing in place takes solid materials only, so water is not offered there. The materials list changes with the tool and offers what that tool can use.
11. Picking a material sets the tool: the hose if it's a liquid or can be sprayed, draw in place if it isn't. `toolFor` already does part of this.
12. Steps 10 and 11 pull against each other: a list that follows the tool, and a tool that follows the material. Find the arrangement that feels simplest in the hand and tell me how you settled it.

Introduction and modals:

13. On load, show a small modal in the viewer's pixel style. It explains velocity and direction (the arrow keys or W A S D), size (the mouse wheel), and the basics on a controller. Keep the controller support as it is. Look at whether something other than a modal would do this better, and tell me what you chose and why.
14. One modal format for everything new here, on desktop and phone.

Pause:

15. When the run is paused, a large sign in the middle of the screen says so.
16. When the guard pauses it, the sign says paused and, under that, what happened in plain words. Unpausing works as it does now.
17. If the guard pauses it three times in a row, ask through the page's own dialog: it looks like the simulation is stuck, do you want to restart? Decide what counts as "in a row" and tell me. The guard is there to stop the GPU hanging the machine, so leave its thresholds alone.

Canvas:

18. The canvas fills the whole screen, with no painted areas left and right. The same on a phone. The world's width is fixed in the engine, so say how you got there (a wider world, or a crop) and what it cost.

Right-click wheel:

19. Make it better and easier to pick from. Right click opens rings in layers, about three of them on the circle, and you select straight from them.

Phone:

20. One page that fills the whole screen. The canvas is the page and the controls sit over it at the top. The current phone layout, with the scene on top and a strip of tools under it, goes.
21. A materials button, drawn as a circle. Pressing it opens a large window you can scroll, showing every material. Choosing one closes the window and you draw with that.
22. The tool buttons each carry an icon and their name as text: hose, the two draws, erase.
23. A control you tap opens a small panel for size, strength and direction. Direction is a handle you drag around a circle. No pinch gesture.

## How to check it

- Behaviour from the page's own data, in headless Chrome on Metal. Screenshots are only for judging the look. `node tools/viewer-check.mjs https://pixel-game-4-upload.projects.localhost/` must stay green, and so must the controller check (`tools/pad-check.mjs`), since the tool cycle changes.
- A desktop size, a short wide window (1720 by 660, what I had), and a phone in portrait and landscape with touch. In each, read the canvas's rectangle from the page and compare it with the viewport.
- For every material, read which tool picking it selects, and which materials each tool's list offers.
- The pause sign: paused by hand, paused by the guard, and the third guard pause in a row. Trip the guard through its own code path with a stubbed reading. Never stall the GPU to test it.
- No page errors, no console errors, no failed requests.
- I expect no wasm rebuild for most of this. Filling the screen may need one, and drawing in place may too. If either does, stop and tell me before you rebuild. Read the GPU warning in `CLAUDE.md` before any headless run.

## Limits

- Work only in `~/Projects/pixel-game-4-upload`, on `upload`. Never merge, never touch `master`.
- Commit each verified step with a plain descriptive message and no AI attribution of any kind. Push the `upload` branch only.
- No deploy. Nothing under `~/Work`, nothing on the server, no change to the copy hosted at https://solarise.dev/apps/jelly-physics/. I haven't said where this version will be uploaded.
- Name any install command before running it. Leave `~/.npmrc` alone.
- Stop only what you started: `pgrep -fl` the pattern first, then `kill <pid>`.
- UI text is terse and plain: sharp corners, no emoji, nothing that reads as generated.

## Before you start, and when you finish

If anything here contradicts what you find in the code, tell me before you build. Otherwise make the sensible choice and carry on; I'd sooner read a list of decisions than answer a list of questions.

When you finish, report with full links:

- what changed and where, and the commit for each step;
- the check output;
- anything you couldn't verify, stated plainly;
- anything in the simple version that only works on this machine or from the site root. The info panel has save, load, record and links to report, cases and compare pages, and I said nothing about those;
- the decisions that are mine to confirm. I expect at least these: the names and icons for the two draw buttons, how the materials list and the tool follow each other, what the introduction says, the wording on the pause sign and the restart question, how the canvas fills the screen, the wheel's layout, and whether the temperature slider in the tools panel stays.
