# 0096 World objects: one material mask, components and mounts, two motion owners

Status: accepted design, 5 November 2026; implementation pending. #184, #186, #189–192.
Implementation order and measurement ledger: `docs/plans/objects.md`.

## Constraint

ADR 0017 gives bodies pixel masks, mass properties and rapier contact. ADR 0042 couples each free body to matter
inside the pressure solve. A fast body there raises every particle's substeps. The high-quality calm boundary is
7.2 m/s in blastperf's step 0. Grenades/rockets currently fly as points and seat at a prescribed depth; machines
cannot yet use joints between two moving bodies without fighting the GPU's within-tick motion.

## Decision

1. An object owns one material mask and pose, with named functional cell regions (components), local mounts and
   optional native controller. Components do not add mass. Matter units/occupied volume and material density
   determine mass, centre of mass and inertia. Extend the mask's volume representation when a real round's mass
   cannot be represented by the existing slab convention; never override rigid mass independently of its pixels.
2. Fast munitions are integrated outside the GPU, with pose, spin and real forces, sweeping the mask against
   matter. Impact uses impact.rs's Poncelet law and energy/momentum account with the presented shape. Transfer
   only calm reaction to matter. Below `Matter::calm_m_s()`, including angular rim speed and the next tick's
   acceleration, transfer sole ownership to the existing body/contact/pressure system. A burning motor stays
   ballistic. No duplicate dynamic body, no fast pressure stamp, no changed solver cap.
3. `slow` is an explicit game time mapping. RPG forces use a consistently slowed physical clock, including
   gravity; there is no weight-holding thrust. Real velocity and momentum enter impact. Clock transitions are
   recorded; conservation compares real units. Launcher legacy full-gravity slowdown remains a labelled choice
   until its slice replaces it. Fuzes declare their clock; the RPG delay is 0.010 physical seconds by choice.
4. Fuze type, arming, motor, aero, component thresholds and mount limits are registered data. Superquick hits at
   the surface; delay continues penetration for its actual duration. Keep the launcher's contact countdown as an
   explicit game choice. Thermal cook-off tests filler temperature, with an explicit simplified thermal network.
5. First build deterministic mask edits and four-neighbour splitting in jp-bodies. Removed pixels remain owned
   until their exact integer matter units transfer to debris/products. Recompute mass, inertia, collider and
   stamp once per batch. Surviving pieces inherit rigid point velocity and spin; components follow their anchors.
6. Weapons resolve a mount pose and apply opposite recoil there. The cursor is the externally supported mount
   with no body. The first tank is a single hull with track traction regions; turret aim is a mount angle.
   Track reactions act on contacted ground, limited by friction, torque and power. No airborne traction.
7. Damage is a target adapter around the shared impact/heat mechanisms, not a steel/wood special-case weapon
   system. Material resistance decides fracture; remaining component units select100/75/50/25/0% functional steps in1g. Heat transfers
   energy and matter through the material phase rules. Tanks, munitions and future machines use the same path.
8. Device events become native intent once per tick. Renderers read object snapshots; they do not drive or break
   objects. New bindings use typed versioned records. All sweeps, edits, fragments and queues have counted limits.

## Trade-offs and growth seam

A coarse mask cannot resolve smooth 40 mm rolling exactly. Test the ideal contact law separately and publish the
actual mask's facets and rest variation. The initial RPG's coefficients, motor timing/impulse where unavailable,
short ignition delay, guidance and thermal trigger are labelled game choices with units; they are not newly
measured real-round data. Exact physical values and initial choices are in the plan's source tables.

M3 adds jointly coupled moving parts behind the component/mount contract: replace a track region or turret angle
with a child body and constraint handle, preserving controller intent and weapon calls. Do not create rapier-only
moving joints now. A 2D side view cannot represent left/right yaw. Soil sinkage models, finite fuel/lava tanks,
armour jets and crew are outside this first framework.

## CPU backport

The material-mask, splitting, flight and controller rules are native/shared Rust. New matter coupling and thermal
adapters land on the GPU path only. A later CPU backport implements the same object query/events and stamps in
its pressure solve; it does not port JS logic. Add the backport ledger row with the first implementation slice.

## Acceptance

No measured claims at design time. The plan lists law tests, three-seed recordings, frame-cost comparison, visual
evidence and the three playable merge slices. Each slice updates that ledger before committing and pushing.
