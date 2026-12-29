// Heroes, summons and monsters: painted skin in two-tone light, an ink line around them.
#import bevy_pbr::{
    mesh_functions::get_tag,
    mesh_view_bindings::{view, lights, globals},
    shadows::fetch_directional_shadow,
    view_transformations::position_world_to_clip,
}
#import "shaders/stage.wgsl"::{rows, stage, key_direction, noise, clouds, lamps}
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
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) line: f32,
    @location(4) @interpolate(flat) row: i32,
};

@vertex
fn vertex(v: In) -> Out {
    var out: Out;
    out.row = i32(get_tag(v.instance));
    let m = bones(out.row, v.joints, v.weights);
    out.world = vec4(v.position, 1.0) * m;
    out.normal = normalize(vec4(v.normal.xyz, 0.0) * m);
    out.uv = v.uv;
    out.line = v.normal.w;
    if (v.normal.w > 0.5) {
        // a brush line swells and thins; it lies behind the body, so that only the outline is seen
        let tall = textureLoad(rows, vec2(4, out.row), 0).w;
        let edge = textureLoad(rows, vec2(3, out.row), 0).w;
        out.world += out.normal * (0.012 + 0.005 * tall) * (0.75 + 0.5 * noise(v.position.xy * 2.6 + v.position.z * 2.0)) * (1.0 + edge * 0.5);
        out.world -= normalize(view.world_from_view[2].xyz) * 0.10 * tall;
    }
    out.position = position_world_to_clip(out.world);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let flash = textureLoad(rows, vec2(0, in.row), 0);
    let tint = textureLoad(rows, vec2(1, in.row), 0);
    let state = textureLoad(rows, vec2(2, in.row), 0);
    let edge = textureLoad(rows, vec2(3, in.row), 0);
    let place = textureLoad(rows, vec2(6, in.row), 0);
    var skin = textureSample(skin_map, skin_sampler, in.uv);
    // paint has no gloss: no speck is much brighter than what is around it
    skin = vec4(min(skin.rgb, textureSampleBias(skin_map, skin_sampler, in.uv, 3.0).rgb * 1.45 + 0.015), skin.a);
    // kin of somebody else: the same painting in other colours
    let dye = textureLoad(rows, vec2(5, in.row), 0);
    skin = vec4(mix(skin.rgb, dye.rgb * sqrt(dot(skin.rgb, vec3(0.30, 0.59, 0.11))) * 0.9, dye.w), skin.a);
    let burn = noise(in.world.xy * 7.0 + state.w * 31.0) * 0.65 + noise(in.world.zy * 19.0) * 0.35;
    if (burn < state.x * 1.05) { discard; }
    if (state.y > 0.0) {
        let cell = vec2<u32>(in.position.xy) & vec2(3u);
        var pattern = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
        if ((pattern[cell.y * 4u + cell.x] + 0.5) / 16.0 < state.y) { discard; }
    }
    let hot = 1.0 - smoothstep(0.0, 0.12, burn - state.x * 1.05);
    if (in.line > 0.5) {
        let ink = skin.rgb * skin.rgb * 0.10 + stage(2).rgb * 0.02;
        var colour = mix(ink, edge.rgb, edge.w);
        colour = mix(colour, flash.rgb, flash.w * 0.7);
        return vec4(colour + vec3(2.4, 0.7, 0.12) * hot * step(0.001, state.x), 1.0);
    }
    let n = normalize(in.normal);
    let key = stage(0);
    let brush = (noise(in.uv * 90.0) - 0.5) * 0.12;
    var clear = 1.0;
    if (lights.n_directional_lights > 0u) {
        let depth = (view.view_from_world * vec4(in.world, 1.0)).z;
        clear = fetch_directional_shadow(0u, vec4(in.world, 1.0), n, depth, in.position.xy);
    }
    // who stands where the painting is in the shade is in the shade, and takes its colour
    let sun = place.x;
    let lit = smoothstep(-0.02, 0.20, dot(n, key.xyz) + brush) * clear * clouds(in.world) * sun;
    let shade = mix(stage(3).rgb, stage(2).rgb, n.y * 0.5 + 0.5) * mix(stage(5).rgb * 1.35, vec3(1.0), 0.35 + 0.65 * sun);
    let sheen = mix(skin.rgb, tint.rgb, tint.w);
    let feet = textureLoad(rows, vec2(4, in.row), 0);
    // the eye goes to head and hands: the legs stay darker
    let high = mix(0.70, 1.0, smoothstep(0.0, 0.55, (in.world.y - feet.y) / feet.w));
    var colour = sheen * high * (shade * 0.72 + stage(1).rgb * key.w * lit * 0.85 + lamps(in.world, n));
    // paint gets no brighter than paint
    colour = min(colour, vec3(0.62)) + 0.38 * (1.0 - exp(-max(colour - 0.62, vec3(0.0)) / 0.38));
    // light from behind lifts them off the ground
    let to_viewer = normalize(view.world_from_view[2].xyz);
    let rim = pow(1.0 - clamp(dot(n, to_viewer), 0.0, 1.0), 2.4) * smoothstep(-0.2, 0.7, dot(n, normalize(vec3(-0.55, 0.75, -0.35))));
    colour += stage(4).rgb * (0.12 + skin.rgb) * rim * stage(4).w * (0.35 + 0.65 * clear * sun);
    // what glows by itself
    colour += skin.rgb * (1.0 - skin.a) * state.z * (2.0 + 0.5 * sin(globals.time * 3.1 + state.w * 40.0));
    colour = mix(colour, flash.rgb, flash.w);
    return vec4(colour + vec3(3.0, 0.9, 0.15) * hot * step(0.001, state.x), 1.0);
}
