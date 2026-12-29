// Whoever must never be lost: a flat shape of him where a wall, a giant or a crowd stands in front.
#import bevy_pbr::{mesh_functions::get_tag, mesh_view_bindings::view, view_transformations::position_world_to_clip}
#import "shaders/stage.wgsl"::rows
#import "shaders/figure_bones.wgsl"::bones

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
    @location(0) @interpolate(flat) row: i32,
};

@vertex
fn vertex(v: In) -> Out {
    var out: Out;
    out.row = i32(get_tag(v.instance));
    if (v.normal.w > 0.5) {
        out.position = vec4(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    let world = vec4(v.position, 1.0) * bones(out.row, v.joints, v.weights);
    out.position = position_world_to_clip(world);
    // it stands upright a step in front of him: his own body and his weapon are no cover
    let feet = textureLoad(rows, vec2(4, out.row), 0);
    let stand = vec3(feet.x, world.y, feet.z) + normalize(view.world_from_view[2].xyz) * 0.8;
    out.position.z = position_world_to_clip(stand).z;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let edge = textureLoad(rows, vec2(3, in.row), 0);
    let gone = textureLoad(rows, vec2(2, in.row), 0).x;
    return vec4(edge.rgb, 0.5 * (1.0 - gone));
}
