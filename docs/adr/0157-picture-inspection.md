# 0157 · Inspect the material picture

16 December 2026 · #477

Mark possible discontinuities on demand. Look in the final one-flat
material image, after the foreground depth pass, before antialiasing,
exposure and UI. Sample direct world neighbours on the GPU. Leave the
simulation, saved pixels, reference captures and light meter untouched.
Disable on diagnostic maps and the multi-flat view. No frame readback.

Use pink for the selected class. Distinguish an enclosed air pixel,
a one-pixel crack with parallel banks, a one-pixel thread of material
and an isolated fleck. Ignore the image border, translucent smoke
and registered solids as candidates. Require continuing banks on seams
so a broad intentional void does not light up. A spray droplet or thin
jet can be real. Treat these as leads. Let the player switch each class
on its own and compare the same paused frame with all marking hidden.
Check the depth pass independently. Its foreground bit records a
borrowed pixel. Highlight a single missing sample surrounded by four
borrowed samples, or trace every borrowed boundary in a separate
mode. Only the former belongs in the combined suspect view. Make the
normal pause sign a status inside the panel while inspecting. Keep the
guard pause visible.

Default off. Expose a shortcut and a reproducible URL.

## CPU backport

Viewer-only GPU diagnostic. A CPU port could use the same neighbourhood
on the unscaled picture with a separate solid mask.
