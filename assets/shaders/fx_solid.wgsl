// Stones, splinters, coins and arrows: small flat-faced bodies in the light of the stage.
// See `Chip` in src/game/fx/chips.rs.
#import bevy_pbr::view_transformations::position_world_to_clip
#import "shaders/stage.wgsl"::{stage, clouds, lamps, noise}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sheet: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) own: vec3<f32>,
};

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@vertex
fn vertex(@location(0) point: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) which: vec2<f32>) -> Out {
    var out: Out;
    let slot = i32(which.x + 0.5);
    let at = vec2((slot % 64) * 5, slot / 64);
    let place = textureLoad(sheet, at, 0);
    if (place.w < 0.5) {
        out.position = vec4(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    let turn = textureLoad(sheet, at + vec2(1, 0), 0);
    let size = textureLoad(sheet, at + vec2(2, 0), 0);
    out.world = place.xyz + turned(turn, point * size.xyz);
    out.normal = normalize(turned(turn, normal / max(size.xyz, vec3(1e-4))));
    out.colour = vec4(textureLoad(sheet, at + vec2(3, 0), 0).rgb, size.w);
    out.position = position_world_to_clip(out.world);
    out.own = point;
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let n = in.normal;
    let lit = smoothstep(-0.05, 0.25, dot(n, stage(0).xyz)) * clouds(in.world);
    let shade = mix(stage(3).rgb, stage(2).rgb, n.y * 0.5 + 0.5);
    let colour = in.colour.rgb * (shade + stage(1).rgb * stage(0).w * lit + lamps(in.world, n));
    if (in.colour.w > 1.0) {
        // a stone out of the fire: a black crust, and light in its cracks
        let p = in.own * 6.0;
        let vein = min(abs(noise(p.xy + p.z * 0.7) - 0.5), abs(noise(p.yz * 0.8 + 9.0 + p.x * 0.6) - 0.5));
        return vec4(colour + vec3(1.0, 0.26, 0.03) * in.colour.w * (1.0 - smoothstep(0.03, 0.11, vein)), 1.0);
    }
    return vec4(colour + in.colour.rgb * in.colour.w, 1.0);
}
