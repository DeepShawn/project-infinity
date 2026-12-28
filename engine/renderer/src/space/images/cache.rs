//! Regression tests for scene copies and stale shared uniform bindings.
use super::{Frame, Look, Renderer};

fn same(context: &str, expected: &[u8], actual: &[u8]) {
    assert_eq!(expected.len(), actual.len(), "{context}");
    let changed = expected.iter().zip(actual).filter(|(a, b)| a != b).count();
    assert_eq!(changed, 0, "{context}");
}

pub(super) fn compare(
    r: &mut Renderer,
    frame: &Frame<'_>,
    canvas: &wgpu::Texture,
    out: &wgpu::TextureView,
    actual: &[u8],
) {
    // Force a full-sized reference with the same exact texel copy.
    // Sampling a normalized coordinate from different texture sizes can
    // round to adjacent output values even at the same physical texel.
    let original_quality = r.quality();
    let window = r.window;
    for (id, (scale, width, height)) in [
        (0.5, 1.0, 1.0),
        (0.625, 1.0, 1.0),
        (0.7, 1.0, 1.0),
        (0.82, 1.0, 1.0),
        (0.95, 1.0, 1.0),
        (0.51, 1.0, 1.0),
        (0.30, 1.0, 1.0),
        (1.0, 0.74, 0.53),
        (0.91, 0.52, 0.71),
        (1.0, 1.0, 1.0),
    ]
    .into_iter()
    .enumerate()
    {
        r.window = [0.0, 0.0, width, height];
        r.set_quality(crate::Quality {
            scale,
            ..original_quality
        });
        let used = r.scene_size();
        let full = (r.targets.w, r.targets.h);
        r.render_sized(frame, out, used, full);
        let reference = r.gpu.read(canvas);
        assert_eq!(r.lens_size(), full);
        r.render_to(frame, out);
        let shot = r.gpu.read(canvas);
        let size = r.lens_size();
        let expected = crate::copy_extent(full, used, full);
        assert_eq!(size, expected);
        let bpp = r.gpu.caps.hdr.block_copy_size(None).unwrap();
        let bytes = u64::from(size.0 * size.1 * bpp);
        assert_eq!(r.lens_copy(), (bytes, 0));
        if scale <= 0.5 {
            assert!(bytes * 2 < u64::from(full.0 * full.1 * bpp));
        }
        assert_eq!(shot.len(), reference.len());
        let mut changed = 0;
        let mut error = 0;
        for (a, b) in shot.iter().zip(&reference) {
            changed += usize::from(a != b);
            error = error.max(a.abs_diff(*b));
        }
        println!("lens crop {id}, scene {used:?}, copy {size:?}, {bytes} bytes, different channels {changed}, maximum {error}");
        assert!(error <= 1 && changed * 1000 <= shot.len());
        // Reuse rather than replacing the cropped texture every frame.
        let epoch = r.epoch;
        r.render_to(frame, out);
        assert_eq!(epoch, r.epoch);
        same("reuse crop", &shot, &r.gpu.read(canvas));
    }
    r.window = window;
    r.set_quality(original_quality);
    r.render_to(frame, out);
    same("restore full viewport", actual, &r.gpu.read(canvas));

    // Force a uniform-buffer replacement outside the main frame.
    // Sky and auxiliary passes can flush the shared stream too.
    // The old buffer holds a noticeably different exposure.
    let dim = Frame {
        layers: frame.layers,
        mirror: false,
        look: Look {
            exposure: 0.16,
            ..frame.look
        },
    };
    r.render_to(&dim, out);
    let faded = r.gpu.read(canvas);
    assert!(faded != actual);
    let capacity = r.shared.uni.capacity();
    r.shared.uni.cpu.resize(capacity, 0);
    r.shared.flush(&r.gpu);
    assert!(r.shared.uni.capacity() > capacity);
    r.render_to(frame, out);
    let grown = r.gpu.read(canvas);
    assert_eq!(grown.len(), actual.len());
    let changed = actual
        .chunks_exact(4)
        .zip(grown.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    let bytes = |r: &Renderer| {
        let bpp = r.gpu.caps.hdr.block_copy_size(None).unwrap();
        let size = r.targets.w * r.targets.h * bpp;
        if r.targets.back.is_some() { size } else { 0 }
    };
    let memory = |r: &Renderer| {
        r.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        r.gpu.device.generate_allocator_report().map(|report| {
            let copies = report
                .allocations
                .iter()
                .filter(|a| a.name == "scene copy")
                .map(|a| a.size)
                .sum::<u64>();
            (report.total_allocated_bytes, copies)
        })
    };
    let held = bytes(r);
    assert_eq!(r.lens_copy(), (u64::from(held), 0));
    let before = memory(r);
    r.trim();
    let left = bytes(r);
    assert_eq!(r.lens_copy(), (0, 0));
    let after = memory(r);
    println!(
        "lens cache, auxiliary flush changed {changed}, payload {held} -> {left}, lens binding {}, uniform {} -> {}, driver {before:?} -> {after:?}",
        r.space.bind.is_some(),
        capacity,
        r.shared.uni.capacity()
    );
    assert!(held > 0);
    assert_eq!(changed, 0);
    assert_eq!(left, 0);
    assert!(r.space.bind.is_none());
    r.render_to(frame, out);
    same("trim", actual, &r.gpu.read(canvas));
    assert_eq!(bytes(r), held);
    assert!(r.shared.uni.capacity() <= capacity);

    // Submit through the renderer: a short occlusion followed by a
    // visible frame must reset the clock and preserve the same allocation.
    let blank = Frame {
        layers: &[],
        mirror: false,
        look: frame.look,
    };
    let row = |r: &mut Renderer, n: usize| {
        for i in 1..=n {
            r.render_to(&blank, out);
            if i.is_multiple_of(24) {
                r.gpu
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
            }
            assert_eq!(r.lens_copy(), (u64::from(held), i as u8));
            assert_eq!(bytes(r), held);
        }
    };
    row(r, 119);
    r.render_to(frame, out);
    assert_eq!(r.idle_lens, 0);
    assert_eq!(bytes(r), held);
    same("119 then visible", actual, &r.gpu.read(canvas));
    row(r, 119);
    r.render_to(&blank, out);
    assert!(r.targets.back.is_none() && r.space.bind.is_none());
    assert_eq!(r.idle_lens, 0);
    let idle = memory(r);
    r.render_to(frame, out);
    same("120 then visible", actual, &r.gpu.read(canvas));
    println!("lens idle frames 119, reset, 120, driver {idle:?}");

    // LOW still allows up to 960 pixels. Force a real resolution change
    // even on the 256x192 offscreen surface used by the test.
    let (w, h) = (canvas.width(), canvas.height());
    let q = r.quality();
    for round in 0..4 {
        r.set_quality(crate::Quality {
            pixels: w.max(h) / 2,
            ..q
        });
        assert!(r.targets.back.is_none() && r.space.bind.is_none());
        assert_eq!((r.targets.w, r.targets.h), (w / 2, h / 2));
        r.render_to(frame, out);
        assert_eq!(bytes(r), held / 4);
        assert_eq!(r.lens_copy(), (u64::from(held / 4), 0));
        let low = r.gpu.read(canvas);
        assert_eq!(low.len(), actual.len());
        assert!(low != actual);
        r.set_quality(q);
        assert!(r.targets.back.is_none() && r.space.bind.is_none());
        // Swap width and height. The output canvas must also change.
        r.resize(h, w);
        let portrait = r.gpu.canvas();
        let upright = portrait.create_view(&Default::default());
        r.render_to(frame, &upright);
        assert_eq!((r.targets.w, r.targets.h), (h, w));
        assert_eq!(bytes(r), held);
        assert_eq!(r.gpu.read(&portrait).len(), actual.len());
        r.resize(w, h);
        assert!(r.targets.back.is_none() && r.space.bind.is_none());
        r.render_to(frame, out);
        same("rotation", actual, &r.gpu.read(canvas));
        let restored = memory(r);
        r.trim();
        r.trim();
        assert_eq!(bytes(r), 0);
        assert!(r.space.bind.is_none());
        let trimmed = memory(r);
        println!(
            "lens rotation {round}, payload {} -> {held} -> 0, driver {restored:?} -> {trimmed:?}",
            held / 4
        );
        r.render_to(frame, out);
        same("after repeated trim", actual, &r.gpu.read(canvas));
    }
    println!("lens reentry after trim and after idle, byte differences 0");
}
