# Workshop play checks

The reference builds are 2464e0c3 (S1), d8c7c522 (S2), and ea2ae48d (F2). F3 is the movement and terrain pass on controls. The [C1 results](data/S1-check.txt) and [C2 results](data/S2-check.txt) keep positive controls, including the bank approaches that already worked. See [F3 results](data/F3-result.txt) and [the receipt](../receipts/F3.json) for the new observations.

## Reach

Run right from the middle of the bridge. When the cube is about 50 world pixels from the player's centre, tap jump while steering into it. A short jump alone rises 27.84 pixels. Catching a reachable edge supplies one extra push with collision checks throughout the ascent. Holding jump instead rises 60.2 pixels in free space.

The authored Workshop starts with an intact bridge. The two banks and bridge share one deck height. The desktop right bank also contains the cube and a strip of rock on its far side. The compact room has no cube. The hammer swings over the left bank. The route test runs the actual setup with patrols active. It checks the player's feet against the changing top of the cube and requires sustained support. A single collision on the side does not count. A broken bridge is a different level geometry.

| Route | F2 above, F3 below |
| --- | --- |
| Desktop banks | [Left](shots/F3-desktop-left-sheet.png) and [right](shots/F3-desktop-right-sheet.png) |
| Compact banks | [Left](shots/F3-phone-left-sheet.png) and [right](shots/F3-phone-right-sheet.png) |
| Cube | [Tap](shots/F3-desktop-tap-sheet.png) and [hold](shots/F3-desktop-full-sheet.png) |
| Far shelf and return | [Crossing](shots/F3-desktop-return-sheet.png) |

## Visibility

[Compare all four phone captures at 1:1](shots/F3-phone-size.png). Read left to right as C2 default, F3 default, C2 hose and F3 hose. The helmet, visor, boots, tool and both banks remain visible in the new captures. The player loses 13.21 CSS pixels of height normally and 18.42 with the hose. The room keeps the same number of simulated cells. It fits between the controls and leaves unused strips at the sides. Help and equipment choices intentionally pause the world and can cover the room.

| 390 × 844 | C2 | F3 | F3 with hose |
| --- | ---: | ---: | ---: |
| Standing sprite height in CSS px | 92.37 | 79.16 | 73.95 |
| CSS px per source pixel | 2.57 | 2.20 | 2.05 |
| Visible room width in CSS px | 390 | 334.20 | 312.23 |
| Visible room height in CSS px | 844 | 730 | 682 |

The sprite spans all 36 rows of the standing frame. Use the full displayed canvas height divided by the source height of 332 to obtain the scale. The old canvas extended beyond the screen. The HUD metric clips to visible pixels and takes the union of control rectangles, counting overlaps only once. Handset shots use Chromium touch emulation. Two-finger release order remains unverified on a real handset.

## Reproduce

Use a server with COOP and COEP. Set URL to the root serving the current build and BEFORE to the corresponding F2 root, both ending in a slash. The full comparison checks each frame against the corresponding input series at the shipped 37.5 mm scale. Use a fresh tag for new evidence. Validation of item 25 requires the handset disclosure in the matching receipt.

```sh
node tools/controls/layout.mjs "$URL" F3
node tools/controls/contact.mjs "$URL" F3
node tools/controls/trace.mjs "$URL" F3 .0375
node tools/controls/trace.mjs "$URL" F3 .0375 extra
node tools/controls/reach.mjs "$URL" F3
node tools/controls/touch.mjs "$URL" F3
node tools/controls/capture.mjs "$URL" F3
node tools/controls/report.mjs F3
node tools/controls/plot.mjs F3
node tools/controls/motion-film.mjs "$BEFORE" "$URL" F2 F3
bash tools/controls/comparison.sh F3
bash tools/controls/sheet.sh F3
node tools/controls/check.mjs F3 FIX
```
