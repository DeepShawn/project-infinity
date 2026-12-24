//! Every shader must parse, validate, and translate to GLSL ES 3.00, which is what phones without
//! WebGPU will get.
use wgpu::naga::{back::glsl, front::wgsl, valid};

const COMMON: &str = include_str!("../../../shaders/common.wgsl");
const AIR: &str = include_str!("../../../shaders/air.wgsl");
const GROUND: &str = include_str!("../../../shaders/ground.wgsl");
const ALL: [(&str, &[&str]); 8] = [
    ("ui", &[include_str!("../../../shaders/ui.wgsl")]),
    ("post", &[include_str!("../../../shaders/post.wgsl")]),
    ("chamber", &[include_str!("../../../shaders/chamber.wgsl")]),
    ("deep", &[include_str!("../../../shaders/deep.wgsl")]),
    ("space", &[AIR, include_str!("../../../shaders/space.wgsl")]),
    ("land", &[AIR, GROUND, include_str!("../../../shaders/land.wgsl")]),
    ("wild", &[AIR, GROUND, include_str!("../../../shaders/wild.wgsl")]),
    ("micro", &[include_str!("../../../shaders/micro.wgsl")]),
];

#[test] fn shaders_are_valid_everywhere() {
    let mut bad = vec![];
    for (name, parts) in ALL {
        let src = [COMMON, &parts.concat()].concat();
        let m = match wgsl::parse_str(&src) { Ok(m) => m, Err(e) => { bad.push(format!("{name}: {}", e.emit_to_string(&src))); continue } };
        let info = match valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&m) { Ok(i) => i, Err(e) => { bad.push(format!("{name}: {}", e.emit_to_string(&src))); continue } };
        for p in &m.entry_points {
            let o = glsl::Options { version: glsl::Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
            let po = glsl::PipelineOptions { shader_stage: p.stage, entry_point: p.name.clone(), multiview: None };
            let mut s = String::new();
            let r = glsl::Writer::new(&mut s, &m, &info, &o, &po, Default::default()).and_then(|mut w| w.write());
            if let Err(e) = r { bad.push(format!("{name}/{}: {e}", p.name)) }
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
