struct Camera {
    center_scale: vec4<f32>,
    time_padding: vec4<f32>,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var art: texture_2d<f32>;
@group(1) @binding(1) var linear: sampler;

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) origin: vec2<f32>,
    @location(3) axis_x: vec2<f32>,
    @location(4) axis_y: vec2<f32>,
    @location(5) uv_origin: vec2<f32>,
    @location(6) uv_x: vec2<f32>,
    @location(7) uv_y: vec2<f32>,
    @location(8) region: vec4<f32>,
    @location(9) tint: vec4<f32>,
    @location(10) animation: vec4<f32>,
}
struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) @interpolate(flat) region: vec4<f32>,
    @location(3) @interpolate(flat) mirrored: f32,
}

@vertex fn vs_main(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    let sway = sin(camera.time_padding.x * 1.7 + v.animation.y)
        * v.animation.x * (1.0 - v.position.y);
    let axis = v.axis_x / max(length(v.axis_x), 0.0001);
    let normal = v.axis_y / max(length(v.axis_y), 0.0001);
    let bend = sin(v.position.x * 3.14159265359) * v.animation.w * (1.0 - v.position.y);
    let world = v.origin + v.axis_x * v.position.x + v.axis_y * v.position.y + axis * sway + normal * bend;
    out.position = vec4<f32>((world - camera.center_scale.xy) * camera.center_scale.zw, 0.0, 1.0);
    out.uv = v.uv_origin + v.uv_x * v.position.x + v.uv_y * v.position.y;
    out.tint = vec4<f32>(v.tint.rgb, v.tint.a * v.alpha);
    out.region = v.region;
    out.mirrored = v.animation.z;
    return out;
}

@fragment fn fs_main(v: VertexOut) -> @location(0) vec4<f32> {
    // Mirrored repeat inside an atlas region, including negative world coordinates.
    // The atlas has no mipmaps; the half-pixel inset prevents neighboring regions bleeding.
    let mirrored_uv = 1.0 - abs(1.0 - (v.uv - 2.0 * floor(v.uv * 0.5)));
    let uv = select(v.uv, mirrored_uv, v.mirrored > 0.5);
    return textureSample(art, linear, v.region.xy + uv * v.region.zw) * v.tint;
}

@fragment fn fs_pose(v: VertexOut) -> @location(0) vec4f {
    let color = puppy(v.uv, u32(v.region.x));
    return vec4f(pow(color.rgb,vec3f(2.2)),color.a);
}
