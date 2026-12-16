# 0160 · Preserve a buried foreground through relief

16 December 2026 · #481

The wet burial replay occasionally shows a single blue pore inside the
sand. The runner row resolves the dense foreground first. Both the
liquid ramp and the final horizontal fill can then replace its colour.
Protecting the ramp alone still failed on wet frames 80, 160 and 240.

Reserve bit 26 of the frame-local edge word above the six-bit pocket
material. Mark only pixels painted as opaque sand by the buried row.
Respect the bit in later foreground writes and when restoring a liquid
ramp. Keep the real material ids, water depth and the player's uncovered
pixels unchanged. Repeat the wet test and retain the dry, wading and
excavation checks.

## CPU backport

No equivalent foreground pass in the CPU viewer.
