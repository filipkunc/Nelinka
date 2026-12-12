//! Emit standalone, versioned article inputs including a WebGL 2 translation
//! of the game's WGSL. No game code depends on a website checkout.
use naga::{
    back::glsl,
    valid::{Capabilities, ValidationFlags, Validator},
};
use nelinka::animation::rig;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::Path::new("target/lamp");
    fs::create_dir_all(dir)?;
    let source = format!(
        "{}\n{}",
        rig::SHADER,
        r#"
@group(1) @binding(0) var art: texture_2d<f32>;
@group(1) @binding(1) var linear: sampler;
@group(0) @binding(0) var<uniform> frame: vec4f;
@fragment fn fs(@location(0) uv: vec2f) -> @location(0) vec4f {
    return puppy(uv, u32(frame.x));
}
"#
    );
    let module = naga::front::wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::default()).validate(&module)?;
    let mut fragment = String::new();
    let options = glsl::Options {
        version: glsl::Version::new_gles(300),
        ..Default::default()
    };
    let pipeline = glsl::PipelineOptions {
        shader_stage: naga::ShaderStage::Fragment,
        entry_point: "fs".into(),
        multiview: None,
    };
    glsl::Writer::new(
        &mut fragment,
        &module,
        &info,
        &options,
        &pipeline,
        Default::default(),
    )?
    .write()?;
    fs::write(dir.join("puppy.frag"), fragment)?;
    fs::write(dir.join("puppy.wgsl"), rig::SHADER)?;
    fs::write(dir.join("nelinka-parts.png"), rig::PARTS)?;
    let palette: Vec<u8> = rig::palette()
        .into_iter()
        .flatten()
        .flat_map(f32::to_le_bytes)
        .collect();
    fs::write(dir.join("puppy.bin"), palette)?;
    Ok(())
}
