// Where the bodies sit in the friction rows (ADR 0121, `matter.body_friction`), for friction.wgsl and grip.wgsl; each
// says where its region starts, `grip_at()` in fr and `grip_sums()` in gsum (friction.rs `grip_at`).
// fr: per face its body's slot plus 1, 0 for none | per body (centre x, y m, velocity x, y m/s, spin rad/s, h^2 s / M
// m3/kg, h^2 s / I, most spin rad/s) | two copies, three a body, of the rows' j dp folded so far, impulse units.
// gsum: two copies, three a body, of one colour's j dp at GFX | per body its faces against matter.
const GRIP_BODIES: u32 = 256u;
// Fixed point of a colour's j dp sums, units per impulse unit (kg/(m2 s), m with the spin's lever).
const GFX: f32 = 256.0;

fn grip_rec(b: u32) -> u32 { return grip_at() + nu() + nv() + 8u * b; }
fn grip_c(k: u32, b: u32) -> u32 { return grip_rec(GRIP_BODIES) + 3u * (k * GRIP_BODIES + b); }
fn grip_d(k: u32, b: u32) -> u32 { return grip_sums() + 3u * (k * GRIP_BODIES + b); }
fn grip_n(b: u32) -> u32 { return grip_sums() + 6u * GRIP_BODIES + b; }

// What a body's velocity and spin do to face f's velocity, the body's centre at `com`: (1, 0, -r.y) on a u face,
// (0, 1, r.x) on a v face, r from the centre to the face's middle.
fn grip_g(f: u32, com: vec2<f32>) -> vec3<f32> {
    if (f < nu()) {
        let j = f / (P.nx + 1u);
        return vec3<f32>(1.0, 0.0, com.y - P.oy - (f32(j) + 0.5) * P.h);
    }
    let e = f - nu();
    return vec3<f32>(0.0, 1.0, P.ox + (f32(e % P.nx) + 0.5) * P.h - com.x);
}
