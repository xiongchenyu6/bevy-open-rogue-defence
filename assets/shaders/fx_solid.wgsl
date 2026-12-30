// Stones, splinters, coins, arrows and swords: small flat-faced bodies in the light of the stage; and
// waves and whirlwinds. See `Chip` in src/game/fx/chips.rs.
#import bevy_pbr::view_transformations::position_world_to_clip
#import bevy_pbr::mesh_view_bindings::globals
#import "shaders/stage.wgsl"::{stage, clouds, lamps, noise}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sheet: texture_2d<f32>;

const TAU: f32 = 6.2831853;
/// Nothing rolls through the walls beside the road.
const ROAD: f32 = 4.75;
const TO_VIEWER: vec3<f32> = vec3(0.3716, 0.6691, 0.6436);

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    // where on the body; of a cloth: how far across, and metres along
    @location(3) own: vec3<f32>,
    // cloths only
    @location(4) round: vec3<f32>,
    // how it is painted, and how much of its life has gone
    @location(5) @interpolate(flat) what: vec2<f32>,
};

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// The end view of a breaker that rolls to the right: its back, its crest, the lip that falls over, the
// hollow below it and the foot that runs ahead.
fn corner(i: i32) -> vec2<f32> {
    var points = array<vec2<f32>, 12>(vec2(-2.7, -0.03), vec2(-1.75, 0.13), vec2(-1.05, 0.40), vec2(-0.48, 0.76), vec2(0.0, 0.98), vec2(0.40, 0.95),
        vec2(0.66, 0.70), vec2(0.42, 0.62), vec2(0.20, 0.40), vec2(0.24, 0.16), vec2(0.55, 0.04), vec2(1.0, -0.03));
    return points[clamp(i, 0, 11)];
}

fn outline(part: f32) -> vec2<f32> {
    let at = part * 11.0;
    let i = i32(floor(at));
    let t = at - floor(at);
    let a = corner(i - 1); let b = corner(i); let c = corner(i + 1); let d = corner(i + 2);
    return 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
}

// `part` goes from 0 at its back to 1 at its foot, `along` from -0.5 to 0.5; metres.
fn breaker(part: f32, along: f32, size: vec3<f32>, seed: f32) -> vec3<f32> {
    let p = outline(part);
    let far = along * size.z;
    let ends = sqrt(max(1.0 - pow(abs(along) * 2.0, 4.0), 0.0));
    let swell = noise(vec2(far * 0.55 + seed, globals.time * 1.6)) * 0.45 + noise(vec2(far * 1.5 - globals.time * 1.3, seed)) * 0.2;
    let high = (0.68 + swell) * ends;
    // where it is higher, its lip hangs further over
    return vec3((p.x * mix(0.8, 1.15, swell) - (1.0 - ends) * 0.9) * size.x, p.y * high * size.y, far);
}

fn swell(part: f32, along: f32, size: vec3<f32>, seed: f32) -> vec3<f32> {
    let p = outline(part);
    let way = vec2(cos(along * TAU), sin(along * TAU));
    let lump = noise(way * size.z * 0.8 + seed) * 0.6 + noise(way * size.z * 2.1 - seed) * 0.4;
    let far = max(size.z + p.x * size.x * mix(0.7, 1.3, lump), 0.0);
    return vec3(way.x * far, p.y * size.y * mix(0.45, 1.35, lump), way.y * far);
}

// `part` goes from its foot to its top.
fn funnel(part: f32, along: f32, size: vec3<f32>, seed: f32) -> vec3<f32> {
    let now = globals.time + seed;
    let way = vec2(cos(along * TAU), sin(along * TAU));
    let far = size.x * (0.14 + 0.86 * pow(part, 1.6)) * (0.88 + 0.24 * noise(way * 1.3 + vec2(part * 6.0 - now * 2.0, now)));
    let bend = vec2(cos(now * 1.5 + part * 2.4), sin(now * 1.5 + part * 2.4)) * size.z * part;
    return vec3(way.x * far + bend.x, part * size.y, way.y * far + bend.y);
}

fn cloth(kind: i32, part: f32, along: f32, size: vec3<f32>, seed: f32) -> vec3<f32> {
    if (kind == 1) { return breaker(part, along, size, seed); }
    if (kind == 2) { return swell(part, along, size, seed); }
    return funnel(part, along, size, seed);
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
    let kind = i32(paint.w + 0.5);
    var body = point * size.xyz;
    out.own = point;
    if (kind >= 1 && kind <= 3) {
        let seed = which.x * 7.3;
        body = cloth(kind, point.x, point.z, size.xyz, seed);
        let on = cloth(kind, point.x + 0.02, point.z, size.xyz, seed) - cloth(kind, point.x - 0.02, point.z, size.xyz, seed);
        let aside = cloth(kind, point.x, point.z + 0.01, size.xyz, seed) - cloth(kind, point.x, point.z - 0.01, size.xyz, seed);
        out.round = normalize(turned(turn, cross(aside, on)));
        // the pattern of a ring is mirrored: it has no seam
        out.own.y = seed;
        out.own.z = select(select(point.z * TAU, abs(point.z) * TAU * size.z, kind == 2), body.z + seed, kind == 1);
    }
    out.world = place.xyz + turned(turn, body);
    out.normal = normalize(turned(turn, normal / max(size.xyz, vec3(1e-4))));
    out.colour = vec4(paint.rgb, size.w);
    out.what = vec2(paint.w, textureLoad(sheet, at + vec2(4, 0), 0).x);
    out.position = position_world_to_clip(out.world);
    return out;
}

fn daylight(at: vec3<f32>, n: vec3<f32>, lit: f32) -> vec3<f32> {
    let shade = mix(stage(3).rgb, stage(2).rgb, n.y * 0.5 + 0.5);
    return shade + stage(1).rgb * stage(0).w * lit * clouds(at) + lamps(at, n);
}

// Paint gets no brighter than paint.
fn dry(colour: vec3<f32>) -> vec3<f32> {
    return min(colour, vec3(0.55)) + 0.40 * (1.0 - exp(-max(colour - 0.55, vec3(0.0)) / 0.40));
}

// Deep below, bright where the light comes through its crest, white where it breaks.
fn water(in: Out) -> vec4<f32> {
    let n = normalize(in.round);
    let part = in.own.x;
    let far = in.own.z;
    let now = globals.time;
    let lumps = noise(vec2(far * 2.0, part * 14.0 - now * 3.0)) * 0.6 + noise(vec2(far * 5.0, part * 30.0 - now * 5.0)) * 0.4;
    let above = noise(vec2(far * 2.0 + 0.22, part * 14.0 - now * 3.0 - 0.45)) * 0.6 + noise(vec2(far * 5.0 + 0.5, part * 30.0 - now * 5.0 - 0.9)) * 0.4;
    // its ends on the ground are torn, and in the end it breaks up
    let end = max(smoothstep(0.90, 1.0, part), 1.0 - smoothstep(0.0, 0.16, part));
    if (max(end, in.what.y * in.what.y) > lumps * 1.25) { discard; }
    let lip = smoothstep(0.34, 0.46, part) * (1.0 - smoothstep(0.52, 0.62, part));
    let foot = smoothstep(0.80, 0.93, part);
    // threads of foam that are drawn up the front and lie on the back
    let threads = noise(vec2(far * 2.6 + noise(vec2(far, part * 9.0)) * 1.6, part * 8.0 - now * 2.0));
    let net = 1.0 - smoothstep(0.03, 0.10, abs(threads - 0.5));
    let foam = smoothstep(0.50, 0.60, lumps * 0.8 + max(lip * 0.46, foot * 0.44));
    let sea = in.colour.rgb;
    let light = smoothstep(-0.2, 0.8, dot(n, stage(0).xyz));
    let through = 1.0 - smoothstep(0.0, 0.17, abs(part - 0.37));
    // three tones with brushed borders
    let tone = light * 0.55 + through * 0.5 + (lumps - 0.5) * 0.45;
    var paint = mix(sea * vec3(0.10, 0.13, 0.26), sea * vec3(0.20, 0.34, 0.48), smoothstep(0.20, 0.30, tone));
    paint = mix(paint, sea * vec3(0.9, 0.72, 0.76) + 0.02, smoothstep(0.62, 0.74, tone));
    paint = mix(paint, sea * 0.45 + 0.14, net * 0.55 * (1.0 - foam));
    let relief = clamp(0.72 + (lumps - above) * 2.6, 0.35, 1.0);
    paint = mix(paint, mix(vec3(0.20, 0.36, 0.46), vec3(0.62, 0.70, 0.74), relief), foam);
    let shine = pow(max(dot(normalize(stage(0).xyz + TO_VIEWER), n), 0.0), 36.0) * (1.0 - foam);
    return vec4(dry(paint * daylight(in.world, n, light)) + stage(1).rgb * shine * 0.35, 1.0);
}

// Bands of wind around an empty middle; through their gaps one sees the bands behind.
fn wind(in: Out) -> vec4<f32> {
    var n = normalize(in.round);
    let inside = step(dot(n, TO_VIEWER), 0.0);
    n = mix(n, -n, inside);
    let up = in.own.x;
    let spun = in.own.z + up * 5.0 - (globals.time + in.own.y) * 6.5;
    let way = vec2(cos(spun), sin(spun));
    let body = noise(way * 1.5 + vec2(up * 9.0, up * -6.0)) * 0.62 + noise(way * 3.6 + vec2(up * -23.0, up * 17.0)) * 0.38;
    let holes = mix(0.30, 0.46, smoothstep(0.1, 0.9, up)) + (1.0 - smoothstep(0.0, 0.05, up)) * 0.25 + smoothstep(0.88, 1.0, up) * 0.4;
    if (body < holes) { discard; }
    let light = smoothstep(-0.3, 0.8, dot(n, stage(0).xyz));
    var paint = in.colour.rgb * mix(0.36, 0.85, smoothstep(0.02, 0.24, body - holes));
    // torn edges catch the light
    paint = mix(paint, vec3(0.74, 0.76, 0.84), (1.0 - smoothstep(0.012, 0.035, body - holes)) * 0.7);
    return vec4(dry(paint * mix(1.0, 0.42, inside) * daylight(in.world, n, light)), 1.0);
}

// Ice and gems: every face has its own tone, and the light sits in the edges and the tip.
fn crystal(in: Out) -> vec3<f32> {
    let n = in.normal;
    let hue = in.colour.rgb;
    let long = in.own.z;
    let wide = max(select((long + 0.5) / 0.3, (0.8 - long), long > -0.2), 0.02);
    let edge = min(abs(in.own.x) / (0.26 * wide), abs(in.own.y) / (0.20 * wide));
    let face = 0.5 + 0.5 * dot(n, normalize(vec3(-0.62, 0.45, 0.35)));
    var paint = mix(hue * hue * 0.22 + hue * 0.06, hue * 0.85, smoothstep(0.25, 0.80, face));
    paint = mix(paint, mix(hue, vec3(1.0), 0.6), smoothstep(0.25, 0.75, long) * 0.55);
    let light = smoothstep(-0.05, 0.5, dot(n, stage(0).xyz));
    let line = 1.0 - smoothstep(0.05, 0.13, edge);
    return dry(paint * daylight(in.world, n, light)) + paint * in.colour.w + mix(hue, vec3(1.0), 0.6) * line * 0.45;
}

fn steel(in: Out) -> vec3<f32> {
    let n = in.normal;
    let grip = step(in.own.z, -0.234);
    let hue = mix(in.colour.rgb, vec3(0.60, 0.36, 0.10), grip);
    let face = 0.5 + 0.5 * dot(n, normalize(vec3(-0.62, 0.45, 0.35)));
    let edge = smoothstep(0.62, 0.95, abs(in.own.x) / 0.05) * (1.0 - grip);
    let light = smoothstep(-0.05, 0.5, dot(n, stage(0).xyz));
    let paint = mix(hue * mix(0.22, 0.85, smoothstep(0.3, 0.75, face)), mix(hue, vec3(1.0), 0.5), edge * 0.7);
    return dry(paint * daylight(in.world, n, light)) + hue * in.colour.w * (1.0 - grip) * (0.35 + 0.65 * face);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let kind = i32(in.what.x + 0.5);
    if (kind >= 1 && kind <= 3) {
        if (kind < 3 && abs(in.world.z) > ROAD) { discard; }
        if (kind == 3) { return wind(in); }
        return water(in);
    }
    if (kind == 4) { return vec4(steel(in), 1.0); }
    if (kind == 5) { return vec4(crystal(in), 1.0); }
    let n = in.normal;
    let colour = in.colour.rgb * daylight(in.world, n, smoothstep(-0.05, 0.25, dot(n, stage(0).xyz)));
    if (in.colour.w > 1.0) {
        // a stone out of the fire: a black crust, and light in its cracks
        let p = in.own * 6.0;
        let vein = min(abs(noise(p.xy + p.z * 0.7) - 0.5), abs(noise(p.yz * 0.8 + 9.0 + p.x * 0.6) - 0.5));
        return vec4(colour + vec3(1.0, 0.26, 0.03) * in.colour.w * (1.0 - smoothstep(0.03, 0.11, vein)), 1.0);
    }
    return vec4(colour + in.colour.rgb * in.colour.w, 1.0);
}
