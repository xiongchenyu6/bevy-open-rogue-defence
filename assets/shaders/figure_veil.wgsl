// Whoever must never be lost: he shows through a wall, a giant or a crowd that stands in front of him.
#import bevy_pbr::{mesh_functions::get_tag, mesh_view_bindings::view, view_transformations::position_world_to_clip}
#import "shaders/stage.wgsl"::{rows, stage}
#import "shaders/figure_bones.wgsl"::bones

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var skin_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var skin_sampler: sampler;

struct In {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) row: i32,
};

@vertex
fn vertex(v: In) -> Out {
    var out: Out;
    out.row = i32(get_tag(v.instance));
    if (v.normal.w > 0.5) {
        out.position = vec4(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    let m = bones(out.row, v.joints, v.weights);
    let world = vec4(v.position, 1.0) * m;
    out.normal = normalize(vec4(v.normal.xyz, 0.0) * m);
    out.uv = v.uv;
    out.position = position_world_to_clip(world);
    // He is painted on a sheet that stands upright a step in front of him: his own body and his weapon
    // are no cover. Only what lies deeper than all before it is drawn, so his nearest parts lie deepest.
    let to_viewer = normalize(view.world_from_view[2].xyz);
    let level = normalize(vec3(to_viewer.x, 0.0, to_viewer.z));
    let from_feet = world - textureLoad(rows, vec2(4, out.row), 0).xyz;
    let to_sheet = (0.6 - dot(from_feet, level)) / dot(to_viewer, level);
    out.position.z = position_world_to_clip(world + to_viewer * (to_sheet - 0.04 * dot(from_feet, to_viewer))).z;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let gone = textureLoad(rows, vec2(2, in.row), 0).x;
    let edge = textureLoad(rows, vec2(3, in.row), 0).rgb;
    let n = normalize(in.normal);
    let key = stage(0);
    let light = mix(stage(3).rgb, stage(2).rgb, n.y * 0.5 + 0.5) * 0.72 + stage(1).rgb * key.w * smoothstep(-0.02, 0.20, dot(n, key.xyz)) * 0.85;
    let aside = 1.0 - clamp(dot(n, normalize(view.world_from_view[2].xyz)), 0.0, 1.0);
    let colour = mix(min(textureSample(skin_map, skin_sampler, in.uv).rgb * light, vec3(1.0)), edge, smoothstep(0.55, 0.85, aside) * 0.8);
    return vec4(colour, 0.85 * (1.0 - gone));
}
