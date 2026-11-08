// The friction's hooks for bodies (friction_grip.wgsl, ADR 0121) with `matter.body_friction` off: nothing, so the
// compiler drops them and the rows cost what they did before. A uniform test on cfg.b left them costing 0.5 ms a
// frame on sand (jp budget, docs/plans/bodyfriction.md).

fn grip_body(f: u32) -> u32 { return 0u; }
fn grip_velf(f: u32, b: u32) -> f32 { return 0.0; }
fn grip_row(o: Row) -> u32 { return 0u; }
fn grip_stiff(o: Row, b: u32, p: bool) -> f32 { return 0.0; }
fn grip_add(o: Row, b: u32, p: bool, dp: f32, k: u32) {}
fn grip_fold(b: u32) {}
