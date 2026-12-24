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

/// A power of a negative number is no number, and one such sample spreads over the picture as a
/// glowing band. So every base must be kept from going below zero where it is written.
#[test] fn no_power_of_what_may_be_negative() {
    // What cannot be negative for another reason, and that reason.
    const KNOWN: [(&str, &str); 10] = [
        ("s,", "chamber: a clamped cosine; space: a square root"), ("textureSampleLevel(t_screen", "colours in a texture"),
        ("t - 60.0", "temperatures above 66"), ("0.5 + 0.5 * cos(", "a cosine moved up"), ("m.rgb", "colours in a texture"),
        ("mu, 0.6", "clamped where it is made"), ("far,", "a length"), ("r,", "a length"), ("3.0 / r", "a length"),
        ("glyph", "a share between 0 and 1"),
    ];
    let mut bad = vec![];
    for (name, parts) in ALL {
        for (i, line) in [COMMON].iter().chain(parts).flat_map(|p| p.lines()).enumerate() {
            let mut rest = line.split("//").next().unwrap_or("");
            while let Some(k) = rest.find("pow(") {
                rest = &rest[k + 4..];
                let ok = ["sat(", "max(", "clamp(", "abs(", "fract(", "1.0 - sat("].iter().any(|s| rest.starts_with(s)) || rest.starts_with("a.col.rgb * a.tint.rgb") || KNOWN.iter().any(|(s, _)| rest.starts_with(s));
                if !ok { bad.push(format!("{name} {i}: pow({}", &rest[..rest.len().min(70)])) }
            }
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
