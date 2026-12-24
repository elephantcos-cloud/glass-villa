import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;

struct Water {
    info: vec4<f32>,
    tint: vec4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var reflection_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var reflection_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var ripple_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var ripple_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let time = water.info.x;
    let p = in.world_position.xz;
    // two ripple layers drifting across each other
    let a = textureSample(ripple_texture, ripple_sampler, p * 0.21 + vec2<f32>(time * 0.019, time * 0.012)).xy * 2.0 - 1.0;
    let b = textureSample(ripple_texture, ripple_sampler, p * 0.47 + vec2<f32>(-time * 0.023, time * 0.027)).xy * 2.0 - 1.0;
    let slope = a + b * 0.6;
    let normal = normalize(vec3<f32>(slope.x * 0.22, 1.0, slope.y * 0.22));

    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let fresnel = 0.03 + 0.97 * pow(1.0 - max(dot(normal, to_eye), 0.0), 4.0);
    let mirror = clamp(max(fresnel * 1.35, 0.27), 0.0, 1.0);

    let screen = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let reflected = textureSample(reflection_texture, reflection_sampler, screen + slope * 0.012).rgb;

    let halfway = normalize(to_eye + water.sun_dir.xyz);
    let glint = water.sun_color.rgb * pow(max(dot(normal, halfway), 0.0), 500.0) * 0.6;

    // premultiplied output: what is left of alpha shows the pool floor through
    let body = water.tint.a * (1.0 - mirror);
    let color = reflected * mirror + water.tint.rgb * body + glint;
    return vec4<f32>(color, mirror + body);
}
