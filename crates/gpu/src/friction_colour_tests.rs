use crate::Params;
use crate::kernels::{Cfg, Dispatch, Op, device};

#[test]
fn packed_colours_cover_every_row_once() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for colour coverage");
    let params = gpu.storage_uniform(&Params::default());
    let source = format!(
        "{}\n@compute @workgroup_size(256) fn probe_colour(@builtin(global_invocation_id) id: vec3<u32>) {{ kind[id.x] = colour_row(id.x, cfg.nx, cfg.ny, cfg.a); }}",
        include_str!("shaders/friction.wgsl")
    );
    let module = gpu.module("packed colour coverage", &source, 10);
    let pipe = gpu.pipe(&module, "probe_colour");
    let buffers: Vec<_> = (0..10).map(|_| gpu.storage("colour output", 1024)).collect();
    let refs: Vec<_> = buffers.iter().collect();
    for width in [1u32, 2, 3, 4, 7, 8, 15, 16] {
        for height in [1u32, 2, 3, 7, 16] {
            let mut all = Vec::new();
            for colour in 0..2 {
                let bind = gpu.bind(&module, Cfg { nx: width, ny: height, a: colour, ..Cfg::default() }, &params, &refs);
                let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                {
                    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                    gpu.encode(&mut pass, &[Op { pipe, bind, groups: Dispatch::Direct([1, 1]) }]);
                }
                gpu.queue.submit([enc.finish()]);
                let rows: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[2], 1024).unwrap());
                let actual: Vec<u32> = rows.into_iter().filter(|&r| r != u32::MAX).collect();
                let expected: Vec<u32> = (0..width * height).filter(|r| (r % width + r / width) % 2 == colour).collect();
                assert_eq!(actual, expected, "{width}x{height}, colour {colour}");
                all.extend(actual);
            }
            all.sort_unstable();
            assert_eq!(all, (0..width * height).collect::<Vec<_>>());
        }
    }
}
