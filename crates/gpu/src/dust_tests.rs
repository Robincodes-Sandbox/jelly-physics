//! End-to-end production air/dust law checks, including the ownership transfer and a solid barrier.
use crate::air::{Air, Bufs};
use crate::kernels::{Cfg, device};
use crate::{Params, Part};
use jp_materials::Settings;

#[test]
fn mineral_dust_transfers_exact_mass_settles_and_stays_above_a_wall() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let (mut gpu, _, _) = pollster::block_on(device(&instance, None)).expect("GPU for mineral dust");
    let mut settings = Settings::parse(jp_materials::SETTINGS_TOML).unwrap();
    settings.pixel_size_m = 0.015;
    settings.air.cell = 1;
    settings.air.mixing_m2_s = 0.0;
    settings.air.confinement = 0.0;
    settings.air.entrain_per_s = 0.0;
    settings.air.entrain_alpha = 0.0;
    let params = gpu.storage_uniform(&Params { nx: 32, ny: 32, ncell: 1024, np: 1, h: 0.03, s: 0.015, top: 0.96, ..Params::default() });
    let kind = gpu.storage("dust wall", 4096);
    let parts = gpu.storage("one dust-bearing parcel", 48);
    let state = gpu.storage("ambient dust enthalpy", 16);
    let tool = gpu.storage("inactive air tools", 1024);
    let cfg = Cfg { nx: 32, ny: 32, ..Cfg::default() };
    let nominal = Part { x: [0.487, 0.637], d: 0.8, m: 1, r: 6, ..Part::default() };
    let mass_units = ((1.0 + nominal.d) * crate::granular::GRID_MASS_UNITS).round() as u64;
    for wall in [false, true] {
        let mut kinds = vec![0u32; 1024];
        if wall {
            kinds[19 * 32..20 * 32].fill(2);
        }
        gpu.queue.write_buffer(&kind, 0, bytemuck::cast_slice(&kinds));
        gpu.queue.write_buffer(&parts, 0, bytemuck::bytes_of(&nominal));
        let mut air = Air::new(
            &mut gpu,
            cfg,
            Bufs { params: &params, kind: &kind, tool: &tool, parts: &parts, state: &state, capacity: 1, reference_density: 1000.0 },
            &settings,
            1.0,
            -100.0,
            1000.0,
        );
        let mut out = 0u64;
        let mut initial_y = None;
        let mut final_y = 0.0;
        for tick in 0..51 {
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                air.encode(&gpu, &mut pass, 1.0);
            }
            gpu.queue.submit([enc.finish()]);
            let reading = air.read(&gpu, 1.0, 20.0).unwrap();
            out += reading.dust_out_units;
            assert_eq!(reading.dust_units + reading.dust_deposited_units + out, mass_units, "tick{tick}, wall{wall}");
            assert_eq!(reading.dust_injected_units, if tick == 0 { mass_units } else { 0 });
            assert_eq!(reading.dust_refused, 0);
            let bytes = gpu.read(&parts, 48).unwrap();
            let p: Part = bytemuck::pod_read_unaligned(&bytes);
            assert_eq!(p.x[1], -1.0, "the air owns the parcel's mass once it is injected");
            let bytes = gpu.read(&air.q, 4 * 9 * 1024).unwrap();
            let q: &[i32] = bytemuck::cast_slice(&bytes);
            if wall {
                assert!(q[5 * 1024..5 * 1024 + 19 * 32].iter().all(|&x| x == 0), "no dust through the wall");
                if tick == 50 {
                    assert!(reading.dust_deposited_units > 0);
                }
            } else {
                let moment: f64 = q[5 * 1024..6 * 1024].iter().enumerate().map(|(i, &m)| f64::from(m) * (i / 32) as f64 * 0.03).sum();
                final_y = moment / reading.dust_units as f64;
                if tick == 0 {
                    initial_y = Some(final_y);
                }
            }
        }
        if !wall {
            let drop = initial_y.unwrap() - final_y;
            let expected = f64::from(crate::granular::dust_settle_m_s(settings.gravity_m_s2, settings.air.density_kg_m3)) * 50.0;
            assert!((drop / expected - 1.0).abs() < 0.03, "Stokes drop{drop} vs{expected}");
        }
    }
    // Refusing a full inbox leaves the source mass intact. A bean's r is a rest coordinate, never spray flags.
    for bean in [false, true] {
        let original = Part { b: u32::from(bean), ..nominal };
        gpu.queue.write_buffer(&parts, 0, bytemuck::bytes_of(&original));
        let mut air = Air::new(
            &mut gpu,
            cfg,
            Bufs { params: &params, kind: &kind, tool: &tool, parts: &parts, state: &state, capacity: 1, reference_density: 1000.0 },
            &settings,
            1.0,
            -100.0,
            1000.0,
        );
        if !bean {
            gpu.queue.write_buffer(&air.q, 4 * (5 * 1024 + 21 * 32 + 16), bytemuck::bytes_of(&268435456i32));
        }
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            air.encode(&gpu, &mut pass, 1.0);
        }
        gpu.queue.submit([enc.finish()]);
        let reading = air.read(&gpu, 1.0, 20.0).unwrap();
        assert_eq!(reading.dust_injected_units, 0);
        assert_eq!(reading.dust_refused, u32::from(!bean));
        let bytes = gpu.read(&parts, 48).unwrap();
        let retained: Part = bytemuck::pod_read_unaligned(&bytes);
        assert_eq!(retained.x, original.x);
        assert_eq!(retained.r, original.r);
        let expected = if bean { 0 } else { 268435456 };
        assert_eq!(reading.dust_units + reading.dust_deposited_units + reading.dust_out_units, expected);
    }
    // Instant Stokes relaxation gives the air the parcel's kinetic energy as drag heat.
    let energetic = Part { v: [2.0, 0.0], ..nominal };
    gpu.queue.write_buffer(&parts, 0, bytemuck::bytes_of(&energetic));
    gpu.queue.write_buffer(&kind, 0, bytemuck::cast_slice(&vec![0u32; 1024]));
    let heat_unit = 1e-4;
    let mut air = Air::new(
        &mut gpu,
        cfg,
        Bufs { params: &params, kind: &kind, tool: &tool, parts: &parts, state: &state, capacity: 1, reference_density: 1000.0 },
        &settings,
        heat_unit,
        -100.0,
        1000.0,
    );
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        air.encode(&gpu, &mut pass, 1.0);
    }
    gpu.queue.submit([enc.finish()]);
    let reading = air.read(&gpu, heat_unit, 20.0).unwrap();
    let expected_j = mass_units as f64 * reading.dust_unit_kg * 2.0;
    let accounted = reading.heat_j + reading.out_j + reading.clamped_j + reading.radiated_j;
    assert!((accounted - expected_j).abs() <= f64::from(heat_unit), "drag heat{accounted} vs{expected_j}");
}
