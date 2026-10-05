# rapier2d 0.35 (ADR 0017)

- User forces and torques persist until `reset_forces` and `reset_torques` (separately) are called. Reset both
  after every step or a push accumulates.
- `add_force_at_point` uses `world_com`, which is stale for a body added this tick. Take the torque about the mask's
  centre by hand.
- `length_unit` scales every tolerance and the speed cap: at 0.1 the cap was 40 m/s and the slop half a millimetre.
  Keep 1 (metres) and set the tolerances explicitly.
- The default contact springs (30 Hz, 60 Hz on fixed, damping ratio 10) are soft: a 20-stack of 12 cm rock boxes
  compressed 13 cm. The stiffest that holds is about a quarter of the substep rate.
- CCD: every fast body sweeps against fixed colliders. `ccd_enabled` (a "bullet") adds dynamic targets but never
  another bullet, so flagging every body disables body-on-body CCD. Flag per tick by speed.
- A body woken during a step does not have its resting contacts in that step's solve. A struck sleeping plank
  fell through its supports. Wake whatever a fast body may reach before the step.
- A CCD sweep that starts touching a target falls back to a small core circle (and to nothing on compound
  targets), so CCD does not stop a resting body being driven into its support. Only the solver does that.
