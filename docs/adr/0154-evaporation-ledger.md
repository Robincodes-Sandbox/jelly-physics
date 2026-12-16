# 0154 · Exact vapour transfers

16 December 2026 · #468, #469

The LOW boiling-water trial first diverged by one air unit at tick 22.
A water parcel represents 20,764,120 units. Beyond 2^24, converting
an odd partial debit to f32 changes it by one. A rounded comparison can
then retire a parcel one unit early. Keep the heat calculation in f32.
Cap the transfer against the exact unsigned remainder, use that transfer
for the parcel debit, unscaled gas inbox and outgoing mass tally, and
retire on integer equality. The combustion column still has its own scale.

Measure the matter before the first tick and record the queued brush
rectangles. Each change of form carries an integer balance in the heat
pass. Check it separately from the particle count. For boiling, take
the liquid inventory less partial debits, the sum of steam cells,
the external gas source, and the vented mass after every tick. The
outgoing atomic can wrap at HIGH. Check it modulo 2^32 against the
independent cell sum and compare that sum in full with the matter
side. Nitrogen uses the steam channel and runs in its own experiment.
This test reads back existing buffers. It adds no readbacks in play.

For destructive reactions count rock on the ground and in bodies and
track each product ID separately. A change of rock into debris is
different from a change in the liquid. No counter proves the mass of
consumed reagent in the gas. Preserve that discrepancy and any
difference of onset or product ID against the open control.

## CPU backport

When adding the same gas ledger to the CPU viewer, use integer debits
and compare remainders before converting heat to floating point.
