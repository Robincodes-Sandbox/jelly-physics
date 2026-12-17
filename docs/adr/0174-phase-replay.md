# 0174. Stable phase retirement

17 December 2026 · #502, #500 · decision

## Evidence

At 37.5 mm, two equal 64 × 64 parcels of molten glass placed cold and frozen in one tick retain the correct 3,850 particles. Reversing the order of the columns changes 223 surviving pixels. The native regression in `gpu_phase_replay.rs` failed before any solver edit. This reproduces the scheduling dependency without relying on a particular race. In the full mixed sweep, the first heat divergence occurs in the two molten-glass chambers that freeze together.

## Decision

Use the existing material-specific fixed point ledger, including its half-particle initial credit and 1/65536-particle units. Keep all temperature, mass, enthalpy and phase equations. For changes to denser phases only, dispatch a GPU pass between hand-back and dissolution. Gather just the changing particles into 256 hash buckets per material by their physical coordinates. One workgroup per material establishes a stable order within each bucket using bottom-up merge sort, then a prefix sum gives the rank of each candidate. The balance at that rank determines whether the particle stays. The bucket hash scatters retirement across the surface. Grid coordinates alone would tend to leave stripes. A changing input array index cannot determine a survivor.

This follows the existing unordered gather / ordered allocation in ADR 0109. The scratch space is one link per particle plus a fixed table of bucket heads. No new GPU bindings, CPU synchronization, readback or presentation option. The phase pass runs only with heat active. An empty bucket does no particle work. The number of candidates can reach capacity, so the sort must remain bounded above by O(n log n). No quadratic pair scans or unbounded spin locks.

## Checks

Run the reversed 4,096-particle test, existing heat and phase tests, and two full 360-tick matrix replays with sorted Part + State snapshots. Compare matched workloads with and without the fix and report the timings separately from the phase stress. Retain the original matrix for comparison. Reopen the diagnosis if the mixed run still diverges.
