// Light, smoke and paint in the air: one quad for each record of the sheet, each drawn by one of
// the formulas below. See `Shape` and `Mote` in src/game/fx/mod.rs.
#import bevy_pbr::{mesh_view_bindings::{view, globals}, view_transformations::position_world_to_clip}
#import "shaders/stage.wgsl"::{stage, room, noise}

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sheet: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var grain_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var grain_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var books: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var books_sampler: sampler;

const TAU: f32 = 6.2831853;
// Half the width of the road (HALF_WIDTH in src/game/road_collision.rs): what is drawn on it ends where nobody can stand.
const ROAD: f32 = 4.9;
// The films of tools/fx/books.py: where on the sheet, frames, pixels.
const FILMS = array<vec4<f32>, 6>(
    vec4(0.0, 0.0, 32.0, 256.0),
    vec4(0.0, 1024.0, 32.0, 256.0),
    vec4(0.0, 2048.0, 16.0, 256.0),
    vec4(0.0, 2560.0, 32.0, 128.0),
    vec4(1024.0, 2560.0, 32.0, 128.0),
    vec4(0.0, 3072.0, 32.0, 128.0),
);

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) p: vec2<f32>,
    @location(1) @interpolate(flat) shape: i32,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    @location(3) @interpolate(flat) how: vec4<f32>,
    @location(4) @interpolate(flat) cover: f32,
    @location(5) @interpolate(flat) size: vec2<f32>,
    @location(6) world: vec3<f32>,
    @location(7) @interpolate(flat) lies: f32, // on the road
    @location(8) @interpolate(flat) age: f32, // share of its life
};

@vertex
fn vertex(@location(0) corner: vec3<f32>) -> Out {
    var out: Out;
    let slot = i32(corner.z + 0.5);
    let at = vec2((slot % 64) * 5, slot / 64);
    let colour = textureLoad(sheet, at + vec2(3, 0), 0);
    if (colour.w <= 0.0) {
        out.position = vec4(0.0, 0.0, 2.0, 1.0);
        return out;
    }
    let place = textureLoad(sheet, at, 0);
    let wide = textureLoad(sheet, at + vec2(1, 0), 0);
    let high = textureLoad(sheet, at + vec2(2, 0), 0);
    out.how = textureLoad(sheet, at + vec2(4, 0), 0);
    out.shape = i32(place.w + 0.5);
    out.colour = colour;
    out.cover = high.w;
    out.size = vec2(length(wide.xyz), length(high.xyz));
    out.p = corner.xy;
    out.age = wide.w;
    var along = corner.x;
    // the outer edge of a turn is longer than the inner one
    if (out.shape == 6) { along *= 1.0 + out.how.w * corner.y; }
    out.world = place.xyz + wide.xyz * along + high.xyz * corner.y;
    out.lies = f32(abs(wide.y) + abs(high.y) < 0.01 && place.y < 0.4 && abs(place.z) < ROAD + 0.3);
    out.position = position_world_to_clip(out.world);
    return out;
}

fn grain(p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(grain_map, grain_sampler, p, 0.0); }

// Clear colour at the rim, white hot in the middle, soft towards nothing.
fn burning(heat: f32, colour: vec3<f32>) -> vec4<f32> {
    let a = smoothstep(0.0, 0.42, heat);
    let hot = mix(colour, vec3(max(colour.r, max(colour.g, colour.b))), 0.75) * 1.5 + 0.12;
    let deep = colour * colour * 0.55 + colour * 0.15;
    var rgb = mix(deep, colour, smoothstep(0.10, 0.50, heat));
    rgb = mix(rgb, hot, smoothstep(0.52, 0.92, heat));
    return vec4(rgb * a, a);
}

fn picture(p: vec2<f32>, film: vec4<f32>, frame: f32) -> vec4<f32> {
    let i = clamp(frame, 0.0, film.z - 1.0);
    let cell = vec2(i - 8.0 * floor(i / 8.0), floor(i / 8.0));
    let inside = clamp(vec2(p.x, -p.y) * 0.5 + 0.5, vec2(0.75 / film.w), vec2(1.0 - 0.75 / film.w));
    let texel = textureSampleLevel(books, books_sampler, (film.xy + (cell + inside) * film.w) / vec2<f32>(textureDimensions(books)), 0.0);
    return vec4(texel.rgb * texel.rgb, 1.0) * texel.a;
}

// One of the films at the moment `t` of 0..1: solid parts in the light of the place, hot parts in their own.
fn book(p: vec2<f32>, which: i32, t: f32, colour: vec3<f32>, cover: f32) -> vec4<f32> {
    var films = FILMS;
    let film = films[which];
    let looped = which == 4;
    let at = select(clamp(t, 0.0, 1.0) * (film.z - 1.0), fract(t) * film.z, looped);
    let next = select(floor(at) + 1.0, (floor(at) + 1.0) % film.z, looped);
    let px = mix(picture(p, film, floor(at)), picture(p, film, next), fract(at));
    if (which >= 4) {
        let fire = burning(px.b, colour);
        return vec4(fire.rgb, px.a * smoothstep(0.0, 0.2, px.b) * cover);
    }
    let light = stage(1).rgb * stage(0).w * px.r + stage(2).rgb * px.g;
    let skin = select(colour, colour * 0.10 + 0.09, which == 0);
    let fire = burning(px.b, colour);
    return vec4(light * skin * (1.0 - fire.a) + fire.rgb * 1.2, px.a * cover);
}

fn ring(p: vec2<f32>, how: vec4<f32>) -> f32 {
    let r = length(p);
    let turn = fract(atan2(p.y, p.x) / TAU - how.z);
    let arc = how.w;
    let along = turn / arc;
    if (along > 1.0) { return 0.0; }
    // a brush stroke swells and runs out
    let taper = select(sqrt(max(sin(along * 3.14159), 0.0)), 1.0, arc > 0.999);
    let thick = max((1.0 - how.x) * taper, 0.001);
    let v = (r - (1.0 - thick)) / thick;
    if (v < 0.0 || v > 1.0) { return 0.0; }
    let hair = grain(vec2(turn * 1.6, v * 0.35 + how.z)).g;
    let body = smoothstep(0.0, 0.75, v) * smoothstep(1.0, 0.86, v);
    return body * smoothstep(how.y - 0.35, how.y + 0.15, hair + v * 0.25 + 0.05);
}

// A cut runs along its arc: brightest where the blade is, and its beginning is gone before its end.
fn cut(p: vec2<f32>, how: vec4<f32>, age: f32) -> f32 {
    let along = fract(atan2(p.y, p.x) / TAU - how.z) / how.w;
    let head = min(age / 0.45, 1.0);
    let tail = smoothstep(0.30, 1.0, age);
    if (along > head || along < tail) { return 0.0; }
    let fresh = (along - tail) / max(head - tail, 0.001);
    let thick = max((1.0 - how.x) * pow(fresh, 0.7) * smoothstep(1.0, 0.90, fresh), 0.001);
    let v = (length(p) - (1.0 - thick)) / thick;
    if (v < 0.0 || v > 1.0) { return 0.0; }
    let hair = grain(vec2(along * 0.7 + how.y, v * 0.40 + how.y)).g;
    let body = smoothstep(0.0, 0.85, v) * smoothstep(1.0, 0.92, v);
    return body * (0.30 + 0.70 * fresh) * smoothstep(age * 1.1 - 0.45, age * 1.1 + 0.05, hair + v * 0.3);
}

// distance to a star or polygon with n corners
fn corners(p: vec2<f32>, n: f32, skip: f32) -> f32 {
    let a = TAU / n;
    let turn = atan2(p.y, p.x);
    let k = round(turn / a) * a;
    let q = abs(length(p) * vec2(cos(turn - k), sin(turn - k)));
    let edge = a * 0.5 * skip;
    return dot(q, vec2(cos(edge), sin(edge))) - cos(edge);
}

fn rune(p: vec2<f32>, how: vec4<f32>) -> f32 {
    let r = length(p);
    let turn = fract(atan2(p.y, p.x) / TAU + 0.5);
    let spun = fract(turn + how.x);
    let fine = 0.016;
    var line = max(1.0 - abs(r - 0.955) / (fine * 1.6), 0.0);
    line = max(line, 1.0 - abs(r - 0.74) / fine);
    // signs between the two circles
    let cells = 22.0;
    let cell = floor(spun * cells);
    let q = vec2(fract(spun * cells) - 0.5, (r - 0.85) / 0.085);
    let pick = fract(sin(cell * 91.7) * 4375.5);
    let bar = max(1.0 - abs(q.x) / 0.12, 0.0) * step(abs(q.y), 0.75);
    let dash = max(1.0 - abs(q.y - (pick * 1.2 - 0.6)) / 0.22, 0.0) * step(abs(q.x), 0.34);
    let dot_ = max(1.0 - length(q * vec2(1.6, 1.0)) / 0.42, 0.0);
    line = max(line, select(select(dot_, dash, pick > 0.3), max(bar, dash), pick > 0.6) * step(abs(r - 0.85), 0.085));
    let back = vec2(cos(how.x * -TAU), sin(how.x * -TAU));
    let s = vec2(p.x * back.x - p.y * back.y, p.x * back.y + p.y * back.x) / 0.74;
    line = max(line, 1.0 - abs(corners(s, how.z, select(1.0, 2.0, how.z > 4.5))) / (fine * 1.4));
    line = max(line, 1.0 - abs(r - 0.30) / fine);
    // it is written from the start round to the end
    return clamp(line, 0.0, 1.0) * smoothstep(how.y + 0.02, how.y - 0.02, turn);
}

// Danger has one look and nothing else has it: blood on the ground, a black edge with a white line
// in it, and a white line that runs towards the edge.
fn warning(inside: f32, rim: f32, seam: f32, filled: f32, edge: f32, flash: f32, stripe: f32) -> vec4<f32> {
    if (inside <= 0.0) { return vec4(0.0); }
    var rgb = mix(vec3(0.16, 0.0, 0.012), vec3(0.42, 0.002, 0.014), filled * (0.75 + 0.25 * stripe));
    var a = mix(0.50 + 0.10 * stripe, 0.80, filled);
    rgb = mix(rgb, vec3(0.012, 0.0, 0.002), rim);
    a = max(a, rim * 0.92);
    let line = max(edge, seam * 0.8);
    rgb = mix(mix(rgb, vec3(1.0, 0.94, 0.90), line), vec3(1.0, 0.80, 0.74), flash);
    return vec4(rgb, mix(max(a, line * 0.96), 0.9, flash) * inside);
}

/// One figure of a number, with a dark outline.
fn digit(p: vec2<f32>, which: f32, colour: vec3<f32>) -> vec4<f32> {
    let cell = vec2(1024.0 + round(which) * 64.0, 3072.0);
    let uv = (cell + clamp(vec2(p.x, -p.y) * 32.0 + 32.0, vec2(0.5), vec2(63.5))) / vec2(2048.0, 3584.0);
    let s = textureSampleLevel(books, books_sampler, uv, 0.0);
    let ink = vec3(0.030, 0.018, 0.034);
    let face = colour * mix(0.82, 1.12, p.y * 0.5 + 0.5);
    return vec4(mix(ink * s.a, face, s.r * s.r), s.a);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let p = in.p;
    let how = in.how;
    let r = length(p);
    let t = globals.time;
    var out = vec4(0.0);
    if (in.lies > 0.5 && abs(in.world.z) > ROAD && ((in.shape >= 7 && in.shape <= 10) || in.shape == 2)) { discard; }
    switch (in.shape) {
        case 0: {
            let ball = pow(max(1.0 - r, 0.0), mix(2.6, 0.7, how.x));
            out = vec4(in.colour.rgb * ball, ball);
        }
        case 1: {
            let x = p.x * 0.5 + 0.5;
            let width = smoothstep(0.0, 0.8, x) * sqrt(max(1.0 - smoothstep(0.82, 1.0, x), 0.0));
            out = burning(max(1.0 - abs(p.y) / max(width, 0.001), 0.0) * (0.35 + 0.65 * x), in.colour.rgb);
        }
        case 2: { out = burning(ring(p, how) * 0.62, in.colour.rgb); }
        case 19: { out = burning(cut(p, how, in.age) * 0.85, in.colour.rgb); }
        case 3: {
            let a = in.colour.a * mix(0.16, 1.0, room(in.world, normalize(view.world_from_view[2].xyz)));
            out = book(p, i32(how.y + 0.5), how.x, in.colour.rgb, in.cover);
            if (out.a * a < 0.004 && out.r + out.g + out.b < 0.004) { discard; }
            return out * a;
        }
        case 4: {
            let u = mix(how.x, how.y, p.x * 0.5 + 0.5);
            let bend = (grain(vec2(u * 0.9 + how.z, how.z * 3.1)).g - 0.5) * 0.7 * sin(clamp(u, 0.0, 1.0) * 3.14159);
            let y = abs(p.y + bend);
            let core = exp(-y * y / 0.006);
            let halo = pow(max(1.0 - y, 0.0), 3.0) * 0.42;
            out = burning(core + halo, in.colour.rgb);
        }
        case 5: {
            let flow = grain(vec2(p.x * how.x * 0.12 - t * how.y * 0.2, p.y * 0.22 + how.z)).g;
            let v = 1.0 - abs(p.y);
            // a ray has no end that one could see
            let ends = smoothstep(1.0, 0.62, abs(p.x));
            out = burning(smoothstep(0.0, 0.8, v + (flow - 0.5) * 0.7) * (0.55 + 0.45 * v), in.colour.rgb) * ends;
        }
        case 6: {
            let age = mix(how.x, how.y, p.x * 0.5 + 0.5);
            let v = p.y * 0.5 + 0.5;
            let hair = grain(vec2(age * 0.45 + how.z, v * 0.55)).g;
            let body = smoothstep(0.0, 0.9, v) * smoothstep(1.0, 0.94, v) * (1.0 - age);
            out = burning(body * smoothstep(age * 1.15 - 0.3, age * 1.15 + 0.2, hair + v * 0.3), in.colour.rgb);
        }
        case 7: {
            let line = 1.0 / in.size.x;
            let rim = smoothstep(1.0 - line * 0.17, 1.0 - line * 0.13, r);
            let seam = 1.0 - smoothstep(0.0, line * 0.03, abs(r - 1.0 + line * 0.075));
            let edge = (1.0 - smoothstep(line * 0.03, line * 0.08, abs(r - how.x))) * how.y;
            out = warning(step(r, 1.0), rim, seam, step(r, how.x), edge, how.z, step(0.5, fract(atan2(p.y, p.x) / TAU * 24.0 + r * in.size.x * 0.35)));
            out = vec4(out.rgb * out.a, out.a);
        }
        case 8: {
            let x = p.x * 0.5 + 0.5;
            let deep = min((1.0 - abs(p.y)) * in.size.y, (1.0 - abs(p.x)) * in.size.x);
            let rim = 1.0 - smoothstep(0.13, 0.17, deep);
            let seam = 1.0 - smoothstep(0.0, 0.03, abs(deep - 0.075));
            let edge = 1.0 - smoothstep(0.015, 0.04, abs(x - how.x) * in.size.x);
            out = warning(1.0, rim, seam, step(x, how.x), edge, how.z, step(0.5, fract(x * how.y * 0.8 - abs(p.y) * 0.45)));
            out = vec4(out.rgb * out.a, out.a);
        }
        case 9: {
            let q = vec2(p.x * 0.5 + 0.5, p.y * 0.5 * in.size.y / in.size.x);
            let far = length(q);
            let turn = abs(atan2(q.y, q.x));
            let reach = in.size.x * 2.0;
            let deep = min(1.0 - far, (how.y - turn) * far) * reach;
            let rim = 1.0 - smoothstep(0.13, 0.17, deep);
            let seam = 1.0 - smoothstep(0.0, 0.03, abs(deep - 0.075));
            let edge = 1.0 - smoothstep(0.03, 0.08, abs(far - how.x) * reach);
            out = warning(step(far, 1.0) * step(turn, how.y), rim, seam, step(far, how.x), edge, how.z, step(0.5, fract(far * in.size.x * 0.8)));
            out = vec4(out.rgb * out.a, out.a);
        }
        case 10: { out = burning(rune(p, how), in.colour.rgb); }
        case 11: {
            let q = pow(abs(p) + 1e-4, vec2(0.62));
            out = burning(clamp((1.0 - q.x - q.y) * 2.2, 0.0, 1.0), in.colour.rgb);
        }
        case 12: {
            let x = p.x;
            let width = (1.0 - x * x) * (0.42 + 0.12 * x);
            let y = p.y + how.x * 0.25 * (1.0 - x * x);
            let a = smoothstep(0.0, 0.06, width - abs(y));
            let tone = select(0.72, 1.0, y > 0.0) * mix(0.7, 1.0, smoothstep(0.0, 0.05, abs(y))) * (0.85 + how.y * 0.3);
            out = vec4(in.colour.rgb * tone * a, a);
        }
        case 13: {
            // needles of light, longer along the blow
            var heat = exp(-r * r * 22.0) * clamp(1.4 - how.z * 2.2, 0.0, 1.0) * 1.25;
            for (var i = 0; i < 9; i++) {
                if (f32(i) >= how.x) { break; }
                let dice = fract(sin(vec3(12.9, 78.2, 37.7) * (how.y * 7.3 + f32(i) + 0.5)) * 43758.5453);
                let turn = (f32(i) + dice.x * 0.9) / how.x * TAU;
                let way = vec2(cos(turn), sin(turn));
                let long = (0.30 + 0.45 * dice.y) * (1.0 + how.w * way.x * 0.6);
                let along = dot(p, way) / long;
                let start = how.z * 0.9;
                if (along <= start || along >= 1.0) { continue; }
                let u = (along - start) / (1.0 - start);
                let width = (0.030 + 0.030 * dice.z) * (1.0 - u) * smoothstep(0.0, 0.25, u + 0.12);
                let off = abs(p.x * -way.y + p.y * way.x);
                heat = max(heat, (1.0 - off / max(width, 0.0005)) * (1.0 - u * 0.35));
            }
            out = burning(clamp(heat, 0.0, 1.0), in.colour.rgb);
        }
        case 14: { out = digit(p, how.x, in.colour.rgb); }
        case 16: {
            // a wall of water with a torn crest: how.x 0 its front, 1 its back; how.y the clock
            let far = p.x * in.size.x;
            let up = p.y * 0.5 + 0.5;
            let swell = noise(vec2(far * 0.55 + how.z, how.y * 1.7)) * 0.6 + noise(vec2(far * 1.7 - how.y * 1.1, how.y * 2.6 + how.z)) * 0.4;
            let crest = mix(0.62 + 0.38 * swell, 1.0, how.x);
            let ends = smoothstep(1.0, 0.86, abs(p.x));
            let streak = grain(vec2(far * 0.16 + how.z, up * 0.35 - how.y * 0.55)).g;
            let deep = in.colour.rgb * in.colour.rgb * 0.30;
            var water = mix(deep, in.colour.rgb, smoothstep(0.1, 0.95, up / crest + (streak - 0.5) * 0.5));
            let lace = smoothstep(0.52, 0.70, grain(vec2(far * 0.30 - how.y * 0.2, up * 0.8 + how.y * 0.35)).g + smoothstep(0.55, 1.0, up / crest) * 0.45 - 0.20);
            water = mix(water, stage(1).rgb * 0.45 + stage(2).rgb * 0.55 + 0.08, lace);
            let a = smoothstep(crest, crest - 0.10, up + (streak - 0.5) * 0.10) * ends * mix(0.94, smoothstep(0.0, 0.7, up) * 0.85, how.x);
            out = vec4(water * a, a);
        }
        case 17: {
            // a small shield over somebody's head; how.x its sign, see `Crest` in src/game/fx/mod.rs
            let q = abs(p);
            let edge = q.x * 0.72 + q.y * 0.72;
            let body = smoothstep(0.98, 0.92, edge);
            let face = smoothstep(0.76, 0.70, edge);
            var mark = 0.0;
            let kind = i32(how.x + 0.5);
            if (kind == 0) { mark = step(q.x, 0.34 - (p.y + 0.30) * 0.55) * step(-0.30, p.y); }
            else if (kind == 1) { mark = step(q.x, 0.34 - (0.30 - p.y) * 0.55) * step(p.y, 0.30); }
            else if (kind == 2) { mark = max(step(q.x, 0.10) * step(q.y, 0.40), step(q.y, 0.10) * step(q.x, 0.40)); }
            else if (kind == 3) { mark = step(abs(r - 0.28), 0.09); }
            else if (kind == 4) { mark = step(abs(q.x - 0.17), 0.08) * step(q.y, 0.34); }
            else { mark = step(q.x * q.y, 0.014) * step(max(q.x, q.y), 0.46); }
            let ink = vec3(0.020, 0.010, 0.016);
            out = vec4(mix(ink, mix(in.colour.rgb, ink, mark), face) * body, body);
        }
        case 18: {
            // what somebody has left: how.x now, how.y a moment ago
            let x = p.x * 0.5 + 0.5;
            let deep = min((1.0 - abs(p.x)) * in.size.x, (1.0 - abs(p.y)) * in.size.y);
            let ink = vec3(0.020, 0.010, 0.016);
            let full = select(select(vec3(0.075, 0.045, 0.055), vec3(1.0, 0.82, 0.62), x < how.y), in.colour.rgb * (0.86 + 0.28 * step(0.0, p.y)), x < how.x);
            out = vec4(mix(ink, full, step(0.028, deep)), 1.0);
        }
        default: {
            let a = pow(max(1.0 - r, 0.0), 0.8);
            out = vec4(in.colour.rgb * a, a);
        }
    }
    var a = in.colour.a;
    // our own signs on the road are a thin cool light: red ground must be the first thing seen
    if (in.lies > 0.5 && (in.shape == 2 || in.shape == 10)) {
        let grey = dot(out.rgb, vec3(0.30, 0.59, 0.11));
        out = vec4(mix(out.rgb, vec3(0.80, 0.95, 1.10) * grey, 0.45), out.a);
        a *= 0.38;
    }
    if (out.a * a < 0.004) { discard; }
    // the brighter the ground, the more light has to be laid on like paint, or it is lost in white
    return vec4(out.rgb * a, out.a * a * mix(in.cover, 1.0, 0.25 + 0.6 * stage(5).w));
}
