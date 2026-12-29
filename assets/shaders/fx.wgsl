// Light, smoke and paint in the air: one quad for each record of the sheet, each drawn by one of
// the formulas below. See `Shape` and `Mote` in src/game/fx/mod.rs.
#import bevy_pbr::{mesh_view_bindings::globals, view_transformations::position_world_to_clip}
#import "shaders/stage.wgsl"::stage

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var sheet: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var grain_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var grain_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var books: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var books_sampler: sampler;

const TAU: f32 = 6.2831853;
// Half the width of the road (HALF_WIDTH in src/game/road_collision.rs): warnings end where nobody can stand.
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
    @location(6) aside: f32,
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
    var along = corner.x;
    // the outer edge of a turn is longer than the inner one
    if (out.shape == 6) { along *= 1.0 + out.how.w * corner.y; }
    let at_last = place.xyz + wide.xyz * along + high.xyz * corner.y;
    out.aside = abs(at_last.z);
    out.position = position_world_to_clip(at_last);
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

fn warning(inside: f32, rim: f32, filled: f32, edge: f32, flash: f32, stripe: f32) -> vec4<f32> {
    if (inside <= 0.0) { return vec4(0.0); }
    let red = vec3(0.95, 0.16, 0.05);
    let a = max(max(0.20 + 0.10 * stripe, filled * (0.40 + 0.14 * stripe)), max(rim * 0.95, edge * 0.9));
    var rgb = mix(red * 0.8, vec3(1.0, 0.42, 0.10), max(rim, filled * 0.3));
    rgb = mix(mix(rgb, vec3(1.0, 0.86, 0.55), edge), vec3(1.0, 0.46, 0.14), flash);
    return vec4(rgb, mix(a, 0.9, flash) * inside);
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
    if (in.shape >= 7 && in.shape <= 9 && in.aside > ROAD) { discard; }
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
        case 3: {
            let a = in.colour.a;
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
            out = burning(smoothstep(0.0, 0.8, v + (flow - 0.5) * 0.7) * (0.55 + 0.45 * v), in.colour.rgb);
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
            let rim = smoothstep(1.0 - how.y - line * 0.05, 1.0 - how.y, r);
            let edge = 1.0 - smoothstep(0.0, line * 0.10, abs(r - how.x));
            out = warning(step(r, 1.0), rim, step(r, how.x), edge, how.z, step(0.5, fract(atan2(p.y, p.x) / TAU * 24.0 + r * in.size.x * 0.35)));
            out = vec4(out.rgb * out.a, out.a);
        }
        case 8: {
            let line = 0.10 / in.size.y;
            let x = p.x * 0.5 + 0.5;
            let rim = max(smoothstep(1.0 - line * 1.2, 1.0 - line, abs(p.y)), smoothstep(1.0 - 0.12 / in.size.x, 1.0 - 0.10 / in.size.x, abs(p.x)));
            let edge = 1.0 - smoothstep(0.0, 0.06 / in.size.x, abs(x - how.x));
            out = warning(1.0, rim, step(x, how.x), edge, how.z, step(0.5, fract(x * how.y * 0.8 - abs(p.y) * 0.45)));
            out = vec4(out.rgb * out.a, out.a);
        }
        case 9: {
            let q = vec2(p.x * 0.5 + 0.5, p.y * 0.5 * in.size.y / in.size.x);
            let far = length(q);
            let turn = abs(atan2(q.y, q.x));
            let line = 0.10 / in.size.x * 0.5;
            let rim = max(smoothstep(1.0 - line * 1.6, 1.0 - line, far), smoothstep(line * 1.6, line, (how.y - turn) * far));
            let edge = 1.0 - smoothstep(0.0, line, abs(far - how.x));
            out = warning(step(far, 1.0) * step(turn, how.y), rim, step(far, how.x), edge, how.z, step(0.5, fract(far * in.size.x * 0.8)));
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
        default: {
            let a = pow(max(1.0 - r, 0.0), 0.8);
            out = vec4(in.colour.rgb * a, a);
        }
    }
    let a = in.colour.a;
    if (out.a * a < 0.004) { discard; }
    return vec4(out.rgb * a, out.a * a * in.cover);
}
