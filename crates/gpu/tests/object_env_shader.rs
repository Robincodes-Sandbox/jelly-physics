//! Validate the new exchange shader without acquiring the GPU; runtime energy checks live in aabench_objects_env.
#[test]
fn object_environment_shader_parses_and_validates() {
    let source = format!("{}\n{}", include_str!("../src/shaders/common.wgsl"), include_str!("../src/shaders/object_env.wgsl"));
    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all()).validate(&module).unwrap();
}
