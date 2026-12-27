struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@group(0) @binding(0) var<uniform> seconds: f32;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return VertexOutput(vec4f(uv * 2.0 - 1.0, 0.0, 1.0), uv);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    let uv = input.uv;
    let drift = vec2f(cos(seconds * 0.73), sin(seconds * 0.91));
    let center = vec2f(0.5) + drift * 0.26;
    let glow = 1.0 - smoothstep(0.04, 0.80, distance(uv, center));
    let wave = 0.5 + 0.5 * sin(uv.x * 8.0 - uv.y * 5.0 + seconds * 1.6);
    let base = mix(vec3f(0.012, 0.024, 0.096), vec3f(0.078, 0.032, 0.22), wave);
    let light = mix(vec3f(0.04, 0.56, 0.63), vec3f(0.70, 0.15, 0.36), wave);
    return vec4f(base + glow * glow * light, 1.0);
}
