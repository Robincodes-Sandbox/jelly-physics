# 0123 Growth and root cohesion

2026-12-09, feat/growth, #339.

Trees and grass are living structures in the GPU sandbox. Plant on exposed soil or turf. The initial collar and four successive growth stages use play-pixel silhouettes and a 0.6 s simulated interval. Trees have a wood trunk and canopy, and grass uses a small tuft. Growth uses stationary driven masks during life so particles move around the structure and planting preserves the bed's particle count. A damaged mask becomes a free rigid body at the next structure check. Erasing the collar or striking the plant with the Spark or Fire brush removes its reinforcement. Direct ignition starts a timed burn. Grass and trees require exposed soil when planted. Automatic spread, water uptake and anchor pullout are outside the prototype.

A pillar is a rock mask with a base and capital. It uses the existing free-body coupling, so it can fall and settle. Its resting behaviour on loose ground inherits the current bearing model.

Roots change the apparent cohesion of the grain friction law. The footprint grows with the plant and tapers down and out from the collar. A mature tree adds up to 6 kPa and grass up to 3 kPa. Overlap takes the maximum. These values set sandbox feel. Real root reinforcement varies with root density, geometry and tension. [US Forest Service root reinforcement study](https://research.fs.usda.gov/treesearch/7677)

The GPU adds one float per two-by-two-pixel matter cell to the existing friction buffer. The field is consulted in the existing Mohr–Coulomb cohesion read. Plant changes upload only their affected rows and wake local settled matter. There is no additional GPU dispatch and no ongoing particle readback for planted structures. A plant request on loose soil uses the normal asynchronous particle copy. Stage transitions and ignition use simulation ticks. Named setups retain growth and burn state in an optional GRW1 section appended to JPS1.

Run `node tools/growth-check.mjs` for planting, maturation, loose particle conservation, resting pillars, erase, ignition, reset and setup reload. Run `cargo run --release -p jp-harness --example soil_impact` for the controlled tar trial.

## CPU backport

The growth timing, bitmap and root-strength profile are shared in jp-sim. A CPU port needs placement and lifetime state in its shell, its existing driven body API, and the root contribution in the granular stress bound. The CPU viewer and oracle keep their current behaviour.
