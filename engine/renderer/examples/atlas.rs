//! Inspect actual live allocations at queue-idle boundaries. Run the
//! identical source on both revisions. On an unsupported driver a missing
//! allocation report is an error, never a successful zero measurement.
use inf_core::{Quat, V3, v3};
use inf_renderer::{
    Frame, Gpu, Layer, Look, Quality, Renderer,
    deep::Camera,
    space::{CHART, SpaceView},
    wgpu::{Backends, Instance, InstanceDescriptor, PollType},
};
use inf_universe::{galaxy::Galaxy, rules::Rules};

fn snapshot(r: &Renderer) -> [u64; 3] {
    r.gpu.device.poll(PollType::wait_indefinitely()).unwrap();
    let report = r
        .gpu
        .device
        .generate_allocator_report()
        .expect("Vulkan allocation reporting required");
    ["sky", "sky depth", "charts"].map(|name| {
        report
            .allocations
            .iter()
            .filter(|a| a.name == name)
            .map(|a| a.size)
            .sum()
    })
}

fn main() {
    let mut desc = InstanceDescriptor::new_without_display_handle();
    desc.backends = Backends::VULKAN;
    let gpu = pollster::block_on(Gpu::new(&Instance::new(desc), None, 128, 96)).unwrap();
    let font = include_bytes!("../../../assets/fonts/infinity.otf");
    let mut r = Renderer::new(gpu, font, Quality::LOW).unwrap();
    let canvas = r.gpu.canvas();
    let out = canvas.create_view(&Default::default());
    let tan = [0.56, 0.42];
    let view = SpaceView {
        cam: Camera {
            eye: V3::ZERO,
            axes: [V3::X, V3::Y, V3::Z],
            tan,
            time: 17.8,
        },
        near: 0.01,
        far: 80.,
        fade: 1.,
        balls: &[],
        suns: [None, None],
        hole: None,
        lines: &[],
        specks: &[],
        speck_size: 1.,
        sky: 0.,
        sky_turn: Quat::ID,
        stars: None,
        living: None,
        realm: 0.,
    };
    let frame = Frame {
        layers: &[Layer::Space(view)],
        mirror: false,
        look: Look {
            grain: 0.,
            tan: tan.map(|v| v as f32),
            ..Default::default()
        },
    };
    let blank = |r: &mut Renderer| {
        r.render_to(&frame, &out);
        r.gpu.read(&canvas)
    };
    let galaxy = Galaxy::new(1237, &Rules::home());
    let initial = blank(&mut r);
    assert_eq!(snapshot(&r), [0; 3]);
    println!("backend {} {}", r.gpu.caps.backend, r.gpu.caps.name);
    println!(
        "round,side,sky,depth,charts,trim_sky,trim_depth,trim_charts,idle_sky,idle_depth,idle_charts"
    );
    let picture = vec![[128, 196, 80, 245]; CHART * CHART / 2];
    for (round, side) in [256, 512, 1024, 512, 256, 1024, 1024, 256, 512]
        .into_iter()
        .enumerate()
    {
        r.space.add_chart(&r.gpu, &mut r.shared, 0, &picture);
        r.deep.add_galaxy(&r.gpu, galaxy.seed, &galaxy, 512);
        assert!(!r.space.paint_sky(
            &r.gpu,
            &mut r.shared,
            &mut r.deep,
            round as u64 + 71,
            galaxy.seed,
            v3(0.74, 0.02, 0.3),
            0.,
            1.,
            side,
            1
        ));
        assert!(
            initial == blank(&mut r),
            "invisible sky leaked into the empty frame"
        );
        let before = snapshot(&r);
        assert!(before.iter().all(|&bytes| bytes > 0));
        r.trim();
        let after = snapshot(&r);
        r.trim();
        assert_eq!(after, snapshot(&r));
        assert!(initial == blank(&mut r), "trim changed the empty frame");
        let next = snapshot(&r);
        print!("{round},{side}");
        for bytes in [before, after, next].into_iter().flatten() {
            print!(",{bytes}");
        }
        println!();
    }
}
