# 0146 Workshop release controls

15 December 2026, #449

Workshop switches apply at page load. Filter placement choices before copying the mobile controls.
Filter the same built-in catalogue for both direct links and menus. Custom saves retain their data.

There was no gas-pressure variable or pressure slider for a blob. Its existing bounce multipliers
range from 0.73 to 1.25 in data/entities.toml. Use those bounds as the reference for a relative
firmness adjustment. The slider runs from 18.25% to 250% with a 125% initial value. Keep each
personality and apply the adjustment to the varied spec of each new blob. No pressure in pascals
is implied. Do not retune either hose.

For the same mass, recovery frequency scales as the square root of stiffness. Scale restitution
with that rate, and compression and recovery time inversely. Retain the 0.9 rebound ceiling and
limit compression to 40% to keep a finite silhouette. Collision geometry, mass and the speed cap
are unchanged. A pre-slider recording omits the last argument and retains its original behaviour.

The contact model is in the shared CPU library. A CPU viewer with entities can apply the same
spec at spawn. No GPU shader or reference scene changes.
