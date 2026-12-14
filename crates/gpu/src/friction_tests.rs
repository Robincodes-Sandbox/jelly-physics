//! Production WGSL checks: Coulomb coordinates, dissipative pressure updates, and equilibrium-preserving full
//! stress warm starts. No Rust implementation stands in for the solver.
use crate::Params;
use crate::kernels::{Cfg, Dispatch, Op, device};

#[test]
fn normal_stress_obeys_its_new_yield_radius() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for friction law");
    let params = gpu.storage_uniform(&Params { dt: 1.0, h: 1.0, ..Params::default() });
    let source = format!("{}\n@compute @workgroup_size(1) fn probe() {{ vel[0] = project_normal(mats[0], acc[0], acc[1]); }}", crate::friction::SHADER);
    let module = gpu.module("normal stress law", &source, 10);
    let pipe = gpu.pipe(&module, "probe");
    let buffers: Vec<_> = (0..10).map(|_| gpu.storage("normal stress input", 2048)).collect();
    let refs: Vec<_> = buffers.iter().collect();
    let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
    // l = [sin(phi), c*cos(phi), pressure, weight]. Mean pressure is now solved jointly with friction, so a fixed
    // pressure leaves a true disc; the old weight surrogate must not alter its radius.
    type Case = ([f32; 4], f32, f32, Option<f32>);
    let cases: [Case; 7] = [
        ([0.5, 1.0, 0.0, 0.0], 10.0, 0.0, Some(1.0)),
        ([0.5, 1.0, 0.0, 0.0], -10.0, 0.0, Some(-1.0)),
        ([0.5, 1.0, 0.25, 0.0], -0.1, 1.125, Some(0.0)),
        ([0.5, 1.0, 0.25, 0.0], -0.2, 1.125, Some(0.0)),
        ([0.5, 1.0, 2.0, 1.0], 10.0, 0.6, None),
        ([0.8, 0.0, 2.0, 2.0], -100.0, 0.0, Some(-1.6)),
        ([1.0, 1.0, 0.0, 0.0], -10.0, 0.0, Some(-1.0)),
    ];
    for (l, tw, tau, expected) in cases {
        gpu.queue.write_buffer(&buffers[9], 0, bytemuck::cast_slice(&l));
        gpu.queue.write_buffer(&buffers[8], 0, bytemuck::cast_slice(&[tw, tau]));
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            gpu.encode(&mut pass, &[Op { pipe, bind, groups: Dispatch::Direct([1, 1]) }]);
        }
        gpu.queue.submit([enc.finish()]);
        let result: Vec<f32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[4], 4).unwrap());
        let s = result[0];
        let radius = l[0] * l[2].max(0.0) + l[1];
        assert!(s.hypot(tau) <= radius + 1e-5, "new s={s}, tau={tau}, radius={radius}");
        if let Some(expected) = expected {
            assert!((s - expected).abs() < 1e-5, "{s} != {expected}");
        }
    }
    let source = format!(
        "{}\n@compute @workgroup_size(1) fn probe_pressure() {{ vel[0] = pressure_trial(mats[0].x, acc[0], acc[1], mats[0].y); }}",
        crate::friction::SHADER
    );
    let module = gpu.module("coupled pressure law", &source, 10);
    let pipe = gpu.pipe(&module, "probe_pressure");
    let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
    let cases: [(f32, f32, f32, f32, f32); 4] =
        [(1.0, 1.0, 0.0, -4.0, -1.0), (3.0, 2.0, 0.0, 6.0, 3.0), (1.0, 2.0, 0.0, 0.0, 0.0), (1.0, 1.0, -0.25, -1.0, -1.0)];
    for (base, stiffness, previous, rate, expected) in cases {
        gpu.queue.write_buffer(&buffers[9], 0, bytemuck::cast_slice(&[base, stiffness, 0.0, 0.0]));
        gpu.queue.write_buffer(&buffers[8], 0, bytemuck::cast_slice(&[previous, rate]));
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            gpu.encode(&mut pass, &[Op { pipe, bind, groups: Dispatch::Direct([1, 1]) }]);
        }
        gpu.queue.submit([enc.finish()]);
        let result: Vec<f32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[4], 4).unwrap());
        assert!((result[0] - expected).abs() < 1e-5);
        assert!(base + result[0] >= 0.0);
        let dp = result[0] - previous;
        assert!(-dp * rate + 0.5 * stiffness * dp * dp <= 0.0, "pressure coordinate must not add kinetic energy");
    }
    // A confined static field with s=p_delta varying across x has zero horizontal traction and constant vertical
    // traction. Warm starting only s would kick every internal u face; starting the complete tensor leaves rest.
    let (nx, ny, nc, nn, nf) = (4usize, 4usize, 16usize, 25usize, 40usize);
    let params = gpu.storage_uniform(&Params { nx: nx as u32, ny: ny as u32, ncell: nc as u32, dt: 1.0, h: 1.0, ..Params::default() });
    let mut fr = vec![0.0f32; 512];
    for j in 0..ny {
        for i in 1..nx {
            fr[3 * nc + nn + j * (nx + 1) + i] = 0.001;
        }
    }
    for j in 1..ny {
        for i in 0..nx {
            fr[3 * nc + nn + (nx + 1) * ny + j * nx + i] = 0.001;
        }
    }
    let law_at = 3 * nc + nn + nf;
    let mut acc = vec![0.0f32; 512];
    acc[nc + nn] = 1.0;
    for c in 0..nc {
        let s = (c % nx + 1) as f32;
        acc[c] = s;
        acc[nc + nn + 1 + c] = s;
        fr[2 * nc + c] = 100.0;
        fr[law_at + 4 * c..law_at + 4 * c + 4].copy_from_slice(&[0.5, 5.0, 0.0, 10.0]);
    }
    gpu.queue.write_buffer(&buffers[1], 0, bytemuck::cast_slice(&vec![4u32; nc]));
    gpu.queue.write_buffer(&buffers[2], 0, bytemuck::cast_slice(&vec![1u32; nc]));
    gpu.queue.write_buffer(&buffers[4], 0, bytemuck::cast_slice(&vec![0.0f32; nf]));
    gpu.queue.write_buffer(&buffers[6], 0, bytemuck::cast_slice(&vec![4 * 1_048_576i32; nc]));
    gpu.queue.write_buffer(&buffers[7], 0, bytemuck::cast_slice(&fr));
    gpu.queue.write_buffer(&buffers[8], 0, bytemuck::cast_slice(&acc));
    gpu.queue.write_buffer(&buffers[9], 0, bytemuck::cast_slice(&[0.0f32, 0.0, 0.0, 1000.0]));
    let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
    let begin = gpu.pipe(&module, "begin");
    let apply = gpu.pipe(&module, "apply");
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        gpu.encode(&mut pass, &[Op { pipe: begin, bind, groups: Dispatch::Direct([1, 1]) }, Op { pipe: apply, bind, groups: Dispatch::Direct([1, 1]) }]);
    }
    gpu.queue.submit([enc.finish()]);
    let result: Vec<f32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[4], 4 * nf as u64).unwrap());
    assert!(result.iter().all(|&v| v == 0.0), "a full equilibrium stress warm start must leave rest: {result:?}");
}

#[test]
fn packed_colours_cover_every_row_once() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for colour coverage");
    let source = format!(
        "{}\n@compute @workgroup_size(256) fn probe_colour(@builtin(global_invocation_id) id: vec3<u32>) {{
            if (id.x < P.ncell + nn()) {{ queue_row(id.x, 1.0); }}
        }}",
        crate::friction::SHADER
    );
    let module = gpu.module("packed colour coverage", &source, 10);
    let pipe = gpu.pipe(&module, "probe_colour");
    let buffers: Vec<_> = (0..10).map(|_| gpu.storage("colour output", 8192)).collect();
    let refs: Vec<_> = buffers.iter().collect();
    for nx in [1u32, 2, 3, 4, 7, 8, 15, 16] {
        for ny in [1u32, 2, 3, 7, 16] {
            let (nc, nn) = (nx * ny, (nx + 1) * (ny + 1));
            let params = gpu.storage_uniform(&Params { nx, ny, ncell: nc, ..Params::default() });
            let bind = gpu.bind(&module, Cfg::default(), &params, &refs);
            gpu.queue.write_buffer(&buffers[6], 8192 - 16, &[0; 16]);
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                gpu.encode(&mut pass, &[Op { pipe, bind, groups: Dispatch::Direct([(nc + nn).div_ceil(256), 1]) }]);
            }
            gpu.queue.submit([enc.finish()]);
            let counts: Vec<u32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[6], 8192).unwrap());
            let rows: Vec<f32> = bytemuck::pod_collect_to_vec(&gpu.read(&buffers[8], 8192).unwrap());
            let mut start = 2 * nc + nn + 1;
            for (first, n, width) in [(0, nc, nx), (nc, nn, nx + 1)] {
                for parity in 0..2 {
                    let colour = if first == 0 { parity } else { parity + 2 };
                    let count = counts[counts.len() - 4 + colour as usize];
                    let mut actual: Vec<u32> = (0..count).map(|k| rows[(start + 2 * k) as usize] as u32).collect();
                    actual.sort_unstable();
                    let expected: Vec<u32> = (0..n).filter(|r| (r % width + r / width) % 2 == parity).map(|r| first + r).collect();
                    assert_eq!(actual, expected, "{nx}x{ny}, colour {colour}");
                    start += 2 * n.div_ceil(2);
                }
            }
        }
    }
}
