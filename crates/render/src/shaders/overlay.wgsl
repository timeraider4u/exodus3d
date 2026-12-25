// The 2D overlay: textured, tinted quads placed in pixels.

struct OverlayData {
    // xy: target size in pixels; z: 1 when the output must be sRGB-encoded here
    screen: vec4<f32>,
}

@group(0) @binding(0) var<uniform> overlay: OverlayData;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vs_main(
    @location(0) pixel: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> VertexOut {
    var out: VertexOut;
    let size = max(overlay.screen.xy, vec2<f32>(1.0));
    out.clip = vec4<f32>(pixel.x / size.x * 2.0 - 1.0, 1.0 - pixel.y / size.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    out.color = color;
    return out;
}

fn srgb_encode(linear: vec3<f32>) -> vec3<f32> {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3<f32>(0.0031308));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = textureSample(image, image_sampler, in.uv) * in.color;
    if overlay.screen.z > 0.5 {
        return vec4<f32>(srgb_encode(texel.rgb), texel.a);
    }
    return texel;
}
