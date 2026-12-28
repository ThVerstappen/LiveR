struct Params {
    crop: vec4f,
    chroma: vec4f,
    y_scale: f32,
    y_offset: f32,
    srgb_target: f32,
    nv12: f32,
    chroma_scale: vec2f,
    chroma_offset: vec2f,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var filtering: sampler;
@group(0) @binding(2) var image: texture_2d<f32>;
@group(0) @binding(3) var chroma: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    let pos = uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return VertexOutput(vec4f(pos, 0.0, 1.0), params.crop.xy + uv * params.crop.zw);
}

fn over_black(pos: vec2i, last: vec2i) -> vec3f {
    let p = textureLoad(image, clamp(pos, vec2i(0), last), 0);
    return p.rgb * p.a;
}

fn gif_color(uv: vec2f, sample: vec4f) -> vec3f {
    if sample.a == 0.0 || sample.a == 1.0 {
        return sample.rgb * sample.a;
    }
    // Only at transparent edges, composite before filtering to avoid palette bleed.
    let size = vec2i(textureDimensions(image));
    let last = size - 1;
    let pos = uv * vec2f(size) - 0.5;
    let p = vec2i(floor(pos));
    let t = fract(pos);
    let top = mix(over_black(p, last), over_black(p + vec2i(1, 0), last), t.x);
    let bottom = mix(over_black(p + vec2i(0, 1), last), over_black(p + 1, last), t.x);
    return mix(top, bottom, t.y);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4f {
    let sample = textureSample(image, filtering, input.uv);
    if params.nv12 == 0.0 {
        let rgb = gif_color(input.uv, sample);
        if params.srgb_target != 0.0 {
            return vec4f(rgb, 1.0);
        }
        let high = 1.055 * pow(rgb, vec3f(1.0 / 2.4)) - 0.055;
        return vec4f(select(high, 12.92 * rgb, rgb <= vec3f(0.0031308)), 1.0);
    }

    let y = (sample.r - params.y_offset) * params.y_scale;
    let chroma_uv = input.uv * params.chroma_scale + params.chroma_offset;
    let uv = textureSample(chroma, filtering, chroma_uv).rg - 128.0 / 255.0;
    let k = params.chroma;
    let rgb = saturate(vec3f(y) + vec3f(k.x * uv.y, dot(k.yz, uv), k.w * uv.x));
    // Y'CbCr yields encoded RGB. Undo the sRGB attachment's automatic encoding.
    if params.srgb_target != 0.0 {
        let high = pow((rgb + 0.055) / 1.055, vec3f(2.4));
        return vec4f(select(high, rgb / 12.92, rgb <= vec3f(0.04045)), 1.0);
    }
    return vec4f(rgb, 1.0);
}
