//! Validate all shader entry points. Graphics shaders must also translate to GLSL ES 3.00
//! for phones without WebGPU. Optional compute passes have no GL pipeline.
use wgpu::naga::{back::glsl, front::wgsl, valid};

const COMMON: &str = include_str!("../../../shaders/common.wgsl");
const SWEEP: &str = include_str!("../../../shaders/spectrum.wgsl");

#[test]
fn compute_needs_no_optional_features() {
    let module = wgsl::parse_str(SWEEP).unwrap_or_else(|error| panic!("{}", error.emit_to_string(SWEEP)));
    valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(SWEEP)));
    let sweep = module.entry_points.iter().find(|p| p.name == "sweep").unwrap();
    assert_eq!(sweep.stage, wgpu::naga::ShaderStage::Compute);
    assert_eq!(sweep.workgroup_size, [8, 8, 1]);
}

const AIR: &str = include_str!("../../../shaders/air.wgsl");
const GROUND: &str = include_str!("../../../shaders/ground.wgsl");
const ALL: [(&str, &[&str]); 8] = [
    ("ui", &[include_str!("../../../shaders/ui.wgsl")]),
    ("post", &[include_str!("../../../shaders/post.wgsl")]),
    ("chamber", &[include_str!("../../../shaders/chamber.wgsl")]),
    ("deep", &[include_str!("../../../shaders/deep.wgsl")]),
    ("space", &[AIR, include_str!("../../../shaders/photon.wgsl"), include_str!("../../../shaders/space.wgsl")]),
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

/// Browsers read the language more strictly than the compiler we carry ourselves: `a || b && c`,
/// `a & b == c` and `a << b + c` are errors there, and whatever is drawn with that shader is missing.
#[test] fn mixed_operators_are_in_brackets() {
    /// What stands wrongly next to what, on one level of brackets.
    fn clash(ops: &[&str]) -> bool {
        let any = |v: &[&str]| ops.iter().any(|o| v.contains(o));
        let bits = ["&", "|", "^"].iter().filter(|b| ops.contains(b)).count();
        any(&["&&"]) && any(&["||"]) || bits > 1 || bits == 1 && ops.iter().any(|o| !["&", "|", "^"].contains(o)) || any(&["<<", ">>"]) && any(&["+", "-", "*", "/", "%"])
    }
    fn wrong(src: &str) -> Vec<String> {
        let (mut bad, mut line, mut level) = (vec![], String::new(), vec![vec![]]);
        let code: String = src.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join(" ").replace(['(', ')', '[', ']', ',', ';', '{', '}'], " \0").to_string();
        // Brackets are kept as words of their own.
        let mut words = vec![];
        for (part, c) in code.split('\0').zip(std::iter::once(' ').chain(src.lines().flat_map(|l| l.split("//").next().unwrap_or("").chars().collect::<Vec<_>>()).filter(|c| "()[],;{}".contains(*c)))) { words.push(c.to_string()); words.extend(part.split_whitespace().map(str::to_string)) }
        for w in &words {
            line.push_str(w);
            line.push(' ');
            match w.as_str() {
                "(" | "[" => level.push(vec![]),
                ")" | "]" | "," | ";" | "{" | "}" => {
                    if clash(&level.last().unwrap().iter().map(|s: &String| s.as_str()).collect::<Vec<_>>()) { bad.push(line.chars().rev().take(90).collect::<Vec<_>>().into_iter().rev().collect()) }
                    if w == ")" || w == "]" { if level.len() > 1 { level.pop(); } } else { level.last_mut().unwrap().clear() }
                    if w == ";" || w == "{" || w == "}" { level = vec![vec![]]; line.clear() }
                }
                "&&" | "||" | "&" | "|" | "^" | "<<" | ">>" | "+" | "-" | "*" | "/" | "%" | "==" | "!=" | "<" | ">" | "<=" | ">=" => level.last_mut().unwrap().push(w.clone()),
                // What is assigned starts anew.
                "=" => level.last_mut().unwrap().clear(),
                _ => {}
            }
        }
        bad
    }
    assert!(wrong(SWEEP).is_empty());
    // The check itself.
    for (s, n) in [("if (a || b && c) { }", 1), ("if (a || (b && c)) { }", 0), ("x = f(a || b, c && d);", 0), ("let q = a & b == c;", 1), ("let q = (a & b) == c;", 0), ("let q = a << b + 1u;", 1), ("let q = a >> (b + 1u);", 0), ("let v = array<vec4<f32>, 3>(a * b, c);", 0)] { assert_eq!(wrong(s).len(), n, "{s}: {:?}", wrong(s)) }
    let bad: Vec<String> = ALL.iter().flat_map(|(name, parts)| [COMMON].iter().chain(parts.iter()).flat_map(|p| wrong(p)).map(|w| format!("{name}: {w}")).collect::<Vec<_>>()).collect();
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}
