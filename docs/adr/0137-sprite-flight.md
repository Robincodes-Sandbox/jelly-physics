# 0137 Sprite grip and flight

Accepted 14 December 2026. Pixel-game-4 #381. Updates ADR 0134.

## One tick owner

The sprite uses the existing jp-play Flight and game rows for all three slots. A separate Flight instance advances inside the sandbox tick. Optional vehicle controls call their own tick from JavaScript and can sleep for an entire frame. Sharing that call would skip shots or advance them twice. Both flights share the world's impact memory, material table and seeded draws. A separate object ID range routes thermal replies.

Each pose has a shoulder anchor. A half-cell march stops at the first solid or other mask. Both the launch and the drawn attachment use this tip. The slung sprite and glove poses are visual. They add no rigid mass to the character. The pointer controls facing, including while moving backwards. The 180 ms recovery animation runs on simulation time. The slot underline uses the actual remaining interval.

## Motion and contact

Each active projectile has an ID, integer mass, world position, velocity and elapsed time. It inherits the sprite velocity. The sprite takes the opposite relative momentum of the objects actually admitted, subject to its existing motion bound. The sandbox uses a game speed scale per slot so multiple steps of each trajectory fit on the small board. This is an animation choice. Gravity, liquid exchange, material resistance and individual paths use the game rules. The cap on new launches is 36 objects, with secondary fragments handled by the existing Flight capacity.

A projectile that crosses loose matter and then a mask waits at the last open substep for body contact. A flying grenade also samples body masks. Relative motion and rotational inertia at the point of contact determine the rebound. The body reaction uses the viewer speed guard. Low-speed motion transfers to the coupled solver. Coupled transient objects stay out of setup body indices.

Flight debits fragments and steps the first crater tick. The viewer takes the remaining heave, shares the C4 material row and bounded blast impulse, and calls the same finishing routine for the hot air, light, breakage, granular compression, splashes, shock propagation and particles. Only one flash and one crater are produced per burst. Counters distinguish the source from any subsequent material bursts.

## Verification

- `cargo test --release -p jp-play` covers native rules including source mass, inherited motion and blocked launches.
- `node tools/workshop-check.mjs URL sidearm scatter wet wet-face wall face burst chain dense-shot` reads actual per-tick states. The cases check separate IDs, mass totals, launch and reversal, submerged trails, protected geometry, fragments and secondary blasts. Each tick drains the GPU queue with the usual substep, speed and timeout guards.
- `node tools/carried-check.mjs URL` drives the Workshop through the pointer and keyboard. Its optional second argument is the filename prefix for the grip filmstrip.

## CPU backport

The launch and collision rules already run in native tests. The CPU viewer would step a Flight on the sandbox clock, enable mask sweeps with bounded reactions and supply the same finishing effects. The CPU reference remains frozen.
