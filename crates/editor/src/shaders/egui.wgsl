// egui's triangles: positions in points from the top left, colours and
// textures in gamma-encoded sRGB with premultiplied alpha.

struct Screen {
    // The target's size in points.
    size: vec2<f32>,
    // 1 when the target stores linear values (an sRGB format), else 0.
    linear_target: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> screen: Screen;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> VertexOut {
    var out: VertexOut;
    out.position = vec4<f32>(
        2.0 * pos.x / screen.size.x - 1.0,
        1.0 - 2.0 * pos.y / screen.size.y,
        0.0,
        1.0,
    );
    out.uv = uv;
    out.color = color;
    return out;
}

// The sRGB transfer function, from gamma-encoded to linear.
fn linear_from_gamma(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let c = in.color * textureSample(image, image_sampler, in.uv);
    if screen.linear_target > 0.5 {
        return vec4<f32>(linear_from_gamma(c.rgb), c.a);
    }
    return c;
}
