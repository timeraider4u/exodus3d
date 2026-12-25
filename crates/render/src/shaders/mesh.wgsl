// Meshes: textured, lit by up to 16 point lights each, with fog.
// Kept within WebGL2: uniform buffers only, no storage buffers.

const MAX_LIGHTS: u32 = 16u;
const MAX_JOINTS: u32 = 128u;

struct FrameData {
    view_proj: mat4x4<f32>,
    // xyz: camera position; w: exposure
    camera: vec4<f32>,
    // rgb: ambient light; w: gamma
    ambient: vec4<f32>,
    // rgb: fog colour; w: 1 when fog is on
    fog_color: vec4<f32>,
    // x: fog start, y: fog end, z: 1 when the output must be sRGB-encoded here
    params: vec4<f32>,
    // rgb: colour of sky surfaces
    sky: vec4<f32>,
}

struct MaterialData {
    base_color: vec4<f32>,
    emissive: vec4<f32>,
    // x: alpha cutoff, y: 1 masked, z: 1 sky surface
    params: vec4<f32>,
}

struct Light {
    // xyz: position, w: range
    position: vec4<f32>,
    // rgb: colour × intensity
    color: vec4<f32>,
}

struct DrawData {
    model: mat4x4<f32>,
    normal0: vec4<f32>,
    normal1: vec4<f32>,
    normal2: vec4<f32>,
    // x: number of lights
    counts: vec4<u32>,
    lights: array<Light, MAX_LIGHTS>,
}

struct Joints {
    matrices: array<mat4x4<f32>, MAX_JOINTS>,
}

@group(0) @binding(0) var<uniform> frame: FrameData;
@group(1) @binding(0) var<uniform> material: MaterialData;
@group(1) @binding(1) var base_texture: texture_2d<f32>;
@group(1) @binding(2) var base_sampler: sampler;
@group(2) @binding(0) var<uniform> draw: DrawData;
@group(2) @binding(1) var<uniform> joints: Joints;

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

fn finish(world: vec4<f32>, normal: vec3<f32>, uv: vec2<f32>) -> VertexOut {
    var out: VertexOut;
    out.clip = frame.view_proj * world;
    out.world = world.xyz;
    out.normal = normal;
    out.uv = uv;
    return out;
}

@vertex
fn vs_static(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> VertexOut {
    let normal_matrix = mat3x3<f32>(draw.normal0.xyz, draw.normal1.xyz, draw.normal2.xyz);
    return finish(draw.model * vec4<f32>(position, 1.0), normal_matrix * normal, uv);
}

@vertex
fn vs_skinned(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joint: vec4<u32>,
    @location(4) weight: vec4<f32>,
) -> VertexOut {
    // Joint matrices already hold the instance's placement.
    let skin = joints.matrices[min(joint.x, MAX_JOINTS - 1u)] * weight.x
        + joints.matrices[min(joint.y, MAX_JOINTS - 1u)] * weight.y
        + joints.matrices[min(joint.z, MAX_JOINTS - 1u)] * weight.z
        + joints.matrices[min(joint.w, MAX_JOINTS - 1u)] * weight.w;
    let world = skin * vec4<f32>(position, 1.0);
    let n = (skin * vec4<f32>(normal, 0.0)).xyz;
    return finish(world, n, uv);
}

fn srgb_encode(linear: vec3<f32>) -> vec3<f32> {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3<f32>(0.0031308));
}

fn display(color: vec3<f32>) -> vec3<f32> {
    let corrected = pow(max(color, vec3<f32>(0.0)), vec3<f32>(1.0 / max(frame.ambient.w, 0.01)));
    if frame.params.z > 0.5 {
        return srgb_encode(corrected);
    }
    return corrected;
}

@fragment
fn fs_main(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let albedo = textureSample(base_texture, base_sampler, in.uv) * material.base_color;
    if material.params.y > 0.5 && albedo.a < material.params.x {
        discard;
    }
    if material.params.z > 0.5 {
        return vec4<f32>(display(frame.sky.rgb), 1.0);
    }
    var n = normalize(in.normal);
    if !front {
        n = -n;
    }
    var light = vec3<f32>(0.0);
    let count = min(draw.counts.x, MAX_LIGHTS);
    for (var i = 0u; i < count; i++) {
        let l = draw.lights[i];
        let to_light = l.position.xyz - in.world;
        let d2 = max(dot(to_light, to_light), 1e-4);
        let ratio = d2 / (l.position.w * l.position.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        let lambert = max(dot(n, to_light * inverseSqrt(d2)), 0.0);
        light += l.color.rgb * (lambert * window * window / d2);
    }
    let lit = albedo.rgb * (frame.ambient.rgb + light) * frame.camera.w + material.emissive.rgb;
    var color = vec3<f32>(1.0) - exp(-lit);
    if frame.fog_color.w > 0.5 {
        let distance = length(in.world - frame.camera.xyz);
        let span = max(frame.params.y - frame.params.x, 1e-4);
        color = mix(color, frame.fog_color.rgb, clamp((distance - frame.params.x) / span, 0.0, 1.0));
    }
    return vec4<f32>(display(color), albedo.a);
}
