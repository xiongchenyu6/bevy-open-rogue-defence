// The shadows of figures.
#import bevy_pbr::{mesh_functions::get_tag, prepass_io::VertexOutput, view_transformations::position_world_to_clip}
#import "shaders/figure_bones.wgsl"::bones

struct In {
    @builtin(instance_index) instance: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

@vertex
fn vertex(v: In) -> VertexOutput {
    var out: VertexOutput;
    let m = bones(i32(get_tag(v.instance)), v.joints, v.weights);
    out.world_position = vec4(vec4(v.position, 1.0) * m, 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance;
#endif
    return out;
}
