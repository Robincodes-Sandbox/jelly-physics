# 0161 · Check excavation down to bedrock

16 December 2026 · #480

Keep the existing open crater and undercut in the volume test. Repeat
the cut under a roof until it reaches rock and score every tick. Test
the entire bed below the moving surface, including the bottom row. Save
the first, second and settling frames with their particle counts. An
open channel between separate banks must remain open.

Treat the foreground as an optical surface only. A roofed hole between
matching banks should keep its cover if the last grain at its base
is removed. Do not span a different material or a body, fill an open
shaft to rock, or change what the erase tool removes.

## CPU backport

The CPU viewer has no matching optical reconstruction.

## Findings

At tick 23 a second erase removes the last sand above rock. There
is no longer a grain floor to start the section. An exposed static floor
can borrow a packed grain roof within the existing 64 px reach. Sparse
grains may precede that roof. Stop the writable region at the first
occupied cell and reject mixed columns. The horizontal pass still needs
matching banks. When the roof is removed the shaft stays open.

After settling, a binary two-bank check could switch the full relief
on and off across adjacent columns. Limit the stronger projection to
1.5 times the weaker tapered height. This keeps at least two thirds
of the lift supported from either side. Equal lift left an excavation
too deep and 1.15 left holes under its lip. At 2.0 a thin spike
remained on LOW. Check for a reversal greater than three play pixels
on both sides of a single sample, separately from a real bank edge.

The dry burial control exposed a one-cell notch above the helmet in
five of five repeats. At (136,76) the floor was one pixel below and
the fractional lift truncated to zero. Round the grain height at cell
centres. Keep the existing liquid quantization. The same burial and
both excavations then passed with the original coverage bounds.
