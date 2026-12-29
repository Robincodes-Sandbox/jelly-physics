# 0171 The passes follow the matter in the box

2026-12-29, steady, #515.

## Problem

The friction and the viscosity each run over the whole grid, once a flag says the box holds a grain or a viscous
liquid. A birth set the flag and nothing on the live path cleared it short of a Clear or a load. Two faults followed.

- Erase the last grain of sand from a pool and its friction ran on: 773 dispatches a substep where the water alone
  takes 543. Honey left 580.
- A material that heat makes was never counted. Lava that set to rock in a box without sand kept the liquid passes
  only, so the rock had no friction. Rock that melts had no viscosity.

## Decision

`g2p` visits every particle on every substep. It now also marks the ids it sees, in the two words of the `stat` buffer
that were spare: one word pair a workgroup, then one atomic each to the buffer. The live path reads them with the
fastest speed it already reads back (`live/census.rs`). An id present turns its family's pass on. Fifteen readings in a
row without a family turn its pass off, and leaving the friction clears its impulses and grain sums, which its next
start and the slip would otherwise read.

A reading taken before a birth cannot turn a pass off, because the birth is not in it.

The heat's pass is left as it was: warm air outlives the matter that warmed it.

## Checks

`jp bench materials spent`: water with sand, then honey, erased; and lava placed at 20 C. Without the census all three
are WRONG (773 to 773, 580 to 580, and rock without friction). With it, 773 to 543 and 580 to 543 within a second, and
the rock's friction is on within five ticks.

## What a visitor sees

Rock that sets from lava now piles and holds a slope in a box that never had sand in it. Nothing else changes.

## CPU backport

None needed: the CPU path reads its particles directly.
