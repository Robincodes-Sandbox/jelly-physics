# 0158 · Check continuity of foreground sand

16 December 2026 · #479, #477

Use the same sand pulse, tick and viewing scale for source, foreground and
final colour. Keep quantities and trajectories in the solver independent
from coverage. First isolate the pass that makes the grid by removing
individual drawing contributions on a diagnostic replay.

Repeat the W3 matrix at both densities. For each scored frame draw the
ordinary image and the inspector's seam and strand bits together on the
same tick. Score only new pink pixels. A transparent centre is a seam
and an occupied centre a strand. Exclude small detached drops by requiring
a connected component of at least 16 play pixels of area (a 4 by 4 patch)
on each supporting bank or on the strand. Keep raw counts too. The lake
uses the original five-tick sampling. Viewer routes test UI and have no
comparable play-pixel grid. Preserve the original W3 verdicts separately.

Keep the chamber, excavation and sealed-vessel controls. A patch must not
fill the intentionally hollow square or remove valid material from a bank.

## CPU backport

The reference renderer has no foreground relief. Keep it unchanged.

## Finding and change

On the left-going pulse, removing the silhouette bridge leaves the grid.
Removing hollow reconstruction alone removes it. The solver's downstream
gain is unchanged at 394 LOW and 1626 HIGH. A tall bank could lift every
short column on one side. The row pass intersected those columns with
rows containing even one airborne grain on the other side. That produces
the crosshatch. The moving sand stream at HIGH exists in the source too.

Require the sloped envelopes of both banks to reach the floor. Limit
lift to the lesser filtered peak, retaining the original taper from the
stronger bank inside that bound. Using the lesser *taper* cut a real
excavation too deeply (12.5 px HIGH, limit 12). Keep roofed recesses,
terrain stops, silhouette projection and liquid relief independent.

A negative control in the sweep caught another path. In the kernel
pulse to the right at frame 32 the grain bridge could use the far wall
as the opposite bank. Check its existing four-pixel contact allowance
between each exterior lip and the bank. Stop on clear air beyond that
reach. Leave the air between the two walls of one vessel alone.
