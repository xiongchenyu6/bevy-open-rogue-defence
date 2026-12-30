// Stones, splinters, coins and arrows: small flat-faced bodies in the light of the stage; and waves.
// See `Chip` in src/game/fx/chips.rs.
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::globals
#import "shaders/stage.wgsl"::{stage, clouds, lamps, noise}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sheet: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) own: vec3<f32>,
    // waves only
    @location(4) round: vec3<f32>,
};

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// The end view of a breaker that rolls to the right: its back, its crest, the lip that falls over, the
// hollow below it and the foot that runs ahead.
fn outline(i: i32) -> vec2<f32> {
    var points = array<vec2<f32>, 12>(vec2(-2.7, -0.03), vec2(-1.75, 0.13), vec2(-1.05, 0.40), vec2(-0.48, 0.76), vec2(0.0, 0.98), vec2(0.40, 0.95),
        vec2(0.66, 0.70), vec2(0.42, 0.62), vec2(0.20, 0.40), vec2(0.24, 0.16), vec2(0.55, 0.04), vec2(1.0, -0.03));
    return points[clamp(i, 0, 11)];
}

// `part` goes from 0 at its back to 1 at its foot, `along` from -0.5 to 0.5; metres.
fn breaker(part: f32, along: f32, size: vec3<f32>, seed: f32) -> vec3<f32> {
    let at = part * 11.0;
    let i = i32(floor(at));
    let t = at - floor(at);
    let a = outline(i - 1); let b = outline(i); let c = outline(i + 1); let d = outline(i + 2);
    let p = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
    let far = along * size.z;
    let ends = sqrt(max(1.0 - pow(abs(along) * 2.0, 4.0), 0.0));
    let swell = noise(vec2(far * 0.55 + seed, globals.time * 1.6)) * 0.45 + noise(vec2(far * 1.5 - globals.time * 1.3, seed)) * 0.2;
    let high = (0.68 + swell) * ends;
    // where it is higher, its lip hangs further over
    return vec3((p.x * mix(0.8, 1.15, swell) - (1.0 - ends) * 0.9) * size.x, p.y * high * size.y, far);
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
    let paint = textureLoad(sheet, at + vec2(3, 0), 0);
    var body = point * size.xyz;
    out.own = point;
    if (paint.w > 0.5) {
        let seed = which.x * 7.3;
        body = breaker(point.x, point.z, size.xyz, seed);
        let on = breaker(point.x + 0.02, point.z, size.xyz, seed) - breaker(point.x - 0.02, point.z, size.xyz, seed);
        let aside = breaker(point.x, point.z + 0.01, size.xyz, seed) - breaker(point.x, point.z - 0.01, size.xyz, seed);
        out.round = normalize(turned(turn, cross(aside, on)));
        out.own.z = body.z + seed;
    }
    out.world = place.xyz + turned(turn, body);
    out.normal = normalize(turned(turn, normal / max(size.xyz, vec3(1e-4))));
    out.colour = vec4(paint.rgb, select(size.w, -1.0, paint.w > 0.5));
    out.position = position_world_to_clip(out.world);
    return out;
}

// Deep below, bright where the light comes through its crest, white where it breaks.
fn water(in: Out) -> vec4<f32> {
    let n = normalize(in.round);
    let part = in.own.x;
    let far = in.own.z;
    let now = globals.time;
    // threads of foam that are drawn up the front and lie on the back
    let threads = noise(vec2(far * 2.6 + noise(vec2(far, part * 9.0)) * 1.3, part * 9.0 - now * 2.2));
    let lumps = noise(vec2(far * 2.0, part * 14.0 - now * 3.0)) * 0.6 + noise(vec2(far * 5.0, part * 30.0 - now * 5.0)) * 0.4;
    let lip = smoothstep(0.32, 0.44, part) * (1.0 - smoothstep(0.55, 0.62, part));
    let foot = smoothstep(0.80, 0.93, part);
    let back = 1.0 - smoothstep(0.0, 0.34, part);
    // its ends on the ground are torn
    if (max(smoothstep(0.93, 1.0, part), 1.0 - smoothstep(0.0, 0.10, part)) > lumps * 1.25) { discard; }
    var foam = smoothstep(0.42, 0.56, lumps * 0.75 + max(lip * 0.52, foot * 0.50));
    foam = max(foam, smoothstep(0.62, 0.74, threads) * (0.45 + 0.4 * back));
    let through = (1.0 - smoothstep(0.0, 0.20, abs(part - 0.40)));
    var paint = mix(in.colour.rgb * 0.42, in.colour.rgb, smoothstep(0.05, 0.9, n.y * 0.5 + 0.5));
    paint += in.colour.rgb * vec3(0.7, 1.0, 0.85) * through * 0.55;
    paint = mix(paint, vec3(0.86, 0.95, 0.98), foam);
    let lit = smoothstep(-0.15, 0.75, dot(n, stage(0).xyz)) * clouds(in.world);
    let shade = mix(stage(3).rgb, stage(2).rgb, n.y * 0.5 + 0.5);
    let shine = pow(max(dot(normalize(stage(0).xyz + vec3(0.3716, 0.6691, 0.6436)), n), 0.0), 40.0) * (1.0 - foam);
    return vec4(paint * (shade + stage(1).rgb * stage(0).w * lit * 0.85 + lamps(in.world, n)) + stage(1).rgb * shine * 0.7, 1.0);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    if (in.colour.w < 0.0) { return water(in); }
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
