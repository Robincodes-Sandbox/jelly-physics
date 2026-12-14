// Append only rows which can change a face. Same-colour rows never share writable faces, so their
// lane order is immaterial. Stiffness and the active set are invariant over all sweeps of this substep.
fn active_at(colour: u32) -> u32 {
    let start = 2u * P.ncell + nn() + 1u;
    let cells = (P.ncell + 1u) / 2u;
    let corners = (nn() + 1u) / 2u;
    return start + 2u * (min(colour, 2u) * cells + u32(colour == 3u) * corners);
}

fn queue_row(r: u32, st: f32) {
    let cell_row = r < P.ncell;
    let width = select(P.nx + 1u, P.nx, cell_row);
    let local = select(r - P.ncell, r, cell_row);
    let colour = select(2u, 0u, cell_row) + ((local % width + local / width) & 1u);
    let k = atomicAdd(&gsum[arrayLength(&gsum) - 4u + colour], 1);
    let at = active_at(colour) + 2u * u32(k);
    acc[at] = f32(r);
    acc[at + 1u] = st;
}
