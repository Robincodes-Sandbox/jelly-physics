# 0177. Thermal wake in viscous liquids

17 December 2026 · #504 · proposed

## Evidence

The lab measures the physical surface from the highest particle in each 4 px strip. The WebGPU scene reproduced 3.086 px of late spread, 1.414 px of drift and 30.53% asleep while the count held at 1,166 after closure. The presentation-free Metal counterpart also failed, with 2.656 px spread, 1.016 px drift, 39.16% asleep and the same 1,149 parcels from closure to the end. Native and WebGPU have different live placement paths. Compare each with its own control.

The native no-port pool held level to 0.0004 px. Switching off thermal expansion for diagnosis only brought the disturbed pool to 100% asleep, 0.194 px strip drift and 1.712 px spread. Holding viscosity at the hot value also passed, at 53.92% asleep and 0.126 px drift. Simply slowing thermal time from the browser's 25× to 1× left 0.788 px of strip drift. The ordinary run formed 21 basalt particles by tick 660, the no-expansion case 11. The fixed sink, renderer and thermal rate alone do not explain the effect.

## Decision to test

ADR 0074 clears the sleeping flag whenever thermal density changes by 0.0002 times reference density. Cooling lava near its set point can trip this every 0.74 K, even though buoyancy cannot overcome viscous resistance at the scale of a sleep region. This repeatedly reprojects the disturbed surface while the turn indicator reports settled.

Keep the normal density update in active liquid. For sleeping liquid, accumulate the density change against its resting value until the estimated buoyant speed can exceed the existing stillness threshold. Use the standard Stokes momentum balance between viscous stress and buoyancy, μ U / L² = Δρ g. Take L as the 8 px sleep region, μ at the hot material reference and U as the existing still speed. This is an order of magnitude estimate at region scale. It omits wall drag, making wake easier than the fully developed channel estimate. Use the larger of the resulting relative density change and the existing quantisation step. At 37.5 mm, 2 px/s and gravity 9.81 this gives 0.0255 for lava at 300 Pa s. Water keeps 0.0002. Heat continues to evolve, phase changes still wake, as do pressure disturbances and edits. No material-name branches, thermal time changes or presentation changes.

Keep the separate equilibrium and motion checks. Test the unchanged WebGPU port script and native controls before accepting the implementation. If suppressing tiny thermal wakes alone traps a sloped surface, investigate the remaining force imbalance rather than broadening the thresholds.
