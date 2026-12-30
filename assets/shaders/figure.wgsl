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
    @location(5) rest: vec3<f32>,
};

@vertex
fn vertex(v: In) -> Out {
    var out: Out;
    out.row = i32(get_tag(v.instance));
    let m = bones(out.row, v.joints, v.weights);
    out.world = vec4(v.position, 1.0) * m;
    out.normal = normalize(vec4(v.normal.xyz, 0.0) * m);
    out.uv = v.uv;
    out.rest = v.position;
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

// What the rules did to a body. It changes the paint a little, and shines at the edges; the
// painting under it stays whole, or a horde under a storm of spells would be a row of clay lumps.
struct Marked {
    paint: vec3<f32>,
    light: vec3<f32>,
};

const RIME: vec3<f32> = vec3(0.78, 0.92, 1.0);
const COLD: vec3<f32> = vec3(0.16, 0.52, 1.0);
const EMBER: vec3<f32> = vec3(1.0, 0.34, 0.05);
const VENOM: vec3<f32> = vec3(0.30, 0.95, 0.06);
const WATER: vec3<f32> = vec3(0.30, 0.74, 0.90);

// `at` lies on the body at rest, in metres; `up` runs from its feet to its crown; `rim` is 1 where
// the body turns away from the viewer.
fn marked(paint: vec3<f32>, marks: vec4<f32>, at: vec3<f32>, n: vec3<f32>, up: f32, rim: f32) -> Marked {
    var out = Marked(paint, vec3(0.0));
    let bright = dot(paint, vec3(0.30, 0.59, 0.11));
    let time = globals.time;
    let line = pow(rim, 4.0);
    if (marks.w > 0.01) {
        out.paint *= mix(vec3(1.0), vec3(0.60, 0.74, 0.82), marks.w);
        let runs = noise(vec2((at.x + at.z) * 13.0, at.y * 3.0 + time * 1.6));
        out.light += WATER * marks.w * (smoothstep(0.76, 0.94, runs) * 0.22 + line * 0.35);
    }
    if (marks.y > 0.01) {
        // the flames below light the body up, sparks eat into it here and there
        let lick = noise(vec2((at.x - at.z) * 6.0, at.y * 5.0 - time * 2.2)) * 0.6 + noise(vec2((at.x + at.z) * 15.0, at.y * 11.0 - time * 4.1)) * 0.4;
        let low = 1.0 - smoothstep(0.10, 0.90, up);
        out.paint *= 1.0 - 0.35 * marks.y * low;
        out.light += EMBER * marks.y * ((out.paint + 0.02) * low * (0.6 + 1.6 * lick) + smoothstep(0.74, 0.88, lick + low * 0.08) * 0.7 + line * (0.25 + 0.75 * low) * (0.4 + lick));
    }
    if (marks.z > 0.01) {
        let vein = 1.0 - smoothstep(0.0, 0.05, abs(noise(at.xy * 5.5 + at.z * 4.5) - 0.5));
        let beat = 0.65 + 0.35 * sin(time * 3.2 - up * 6.0);
        out.paint = mix(out.paint, vec3(0.66, 1.0, 0.40) * bright, 0.28 * marks.z);
        out.light += VENOM * marks.z * (vein * 0.24 + line * 0.50) * beat;
    }
    if (marks.x > 0.01) {
        let grain = noise(at.xy * 8.0 + at.z * 6.5) * 0.6 + noise(at.zy * 21.0 + at.x * 15.0) * 0.4;
        let here = 1.0 - smoothstep(marks.x * 1.35 - 0.45, marks.x * 1.35 - 0.05, up + (grain - 0.5) * 0.3);
        let rime = here * smoothstep(0.58, 0.78, rim * 0.50 + max(n.y, 0.0) * 0.28 + grain * 0.52);
        out.paint = mix(out.paint, vec3(0.62, 0.84, 1.12) * bright, 0.42 * here);
        out.paint = mix(out.paint, RIME * (0.42 + 0.35 * grain), rime * 0.80);
        // a fire under ice is out, and poison shows faintly through it
        out.light = out.light * (1.0 - 0.6 * here) + COLD * here * line * 0.60;
    }
    return out;
}

// The line around a body takes the colour of what holds it: it is seen in a crowd, and hides nothing.
fn line_of(ink: vec3<f32>, marks: vec4<f32>) -> vec3<f32> {
    var line = mix(ink, WATER * 0.30, marks.w * 0.6);
    line = mix(line, EMBER * 0.85, marks.y * 0.75);
    line = mix(line, VENOM * 0.55, marks.z * 0.75);
    return mix(line, COLD * 0.85, min(marks.x * 1.4, 1.0) * 0.85);
}

// Kin of somebody else: the same painting in other colours, deep in its hollows and pale on its heights.
fn dyed(paint: vec3<f32>, dye: vec3<f32>) -> vec3<f32> {
    let bright = dot(paint, vec3(0.30, 0.59, 0.11));
    let low = mix(dye * dye * 0.10, dye * 0.50, smoothstep(0.0, 0.14, bright));
    let high = mix(low, mix(dye, vec3(1.0), 0.45), smoothstep(0.12, 0.55, bright));
    // what was warm stays a little warmer
    return high * mix(vec3(1.0), paint / max(bright, 0.02), 0.22);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let flash = textureLoad(rows, vec2(0, in.row), 0);
    let marks = textureLoad(rows, vec2(1, in.row), 0);
    let state = textureLoad(rows, vec2(2, in.row), 0);
    let edge = textureLoad(rows, vec2(3, in.row), 0);
    let place = textureLoad(rows, vec2(6, in.row), 0);
    var skin = textureSample(skin_map, skin_sampler, in.uv);
    // paint has no gloss: no speck is much brighter than what is around it
    skin = vec4(min(skin.rgb, textureSampleBias(skin_map, skin_sampler, in.uv, 3.0).rgb * 1.45 + 0.015), skin.a);
    let dye = textureLoad(rows, vec2(5, in.row), 0);
    skin = vec4(mix(skin.rgb, dyed(skin.rgb, dye.rgb), dye.w), skin.a);
    let burn = noise(in.world.xy * 7.0 + state.w * 31.0) * 0.65 + noise(in.world.zy * 19.0) * 0.35;
    if (burn < state.x * 1.05) { discard; }
    if (state.y > 0.0) {
        let cell = vec2<u32>(in.position.xy) & vec2(3u);
        var pattern = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
        if ((pattern[cell.y * 4u + cell.x] + 0.5) / 16.0 < state.y) { discard; }
    }
    let hot = 1.0 - smoothstep(0.0, 0.12, burn - state.x * 1.05);
    if (in.line > 0.5) {
        let ink = line_of(skin.rgb * skin.rgb * 0.10 + stage(2).rgb * 0.02, marks);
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
    let feet = textureLoad(rows, vec2(4, in.row), 0);
    let up = (in.world.y - feet.y) / feet.w;
    let to_viewer = normalize(view.world_from_view[2].xyz);
    let aside = 1.0 - clamp(dot(n, to_viewer), 0.0, 1.0);
    let sight = marked(skin.rgb, marks, in.rest, n, up, aside);
    // the eye goes to head and hands: the legs stay darker
    let high = mix(0.70, 1.0, smoothstep(0.0, 0.55, up));
    var colour = sight.paint * high * (shade * 0.72 + stage(1).rgb * key.w * lit * 0.85 + lamps(in.world, n));
    // paint gets no brighter than paint
    colour = min(colour, vec3(0.62)) + 0.38 * (1.0 - exp(-max(colour - 0.62, vec3(0.0)) / 0.38));
    // light from behind lifts them off the ground
    let rim = pow(aside, 2.4) * smoothstep(-0.2, 0.7, dot(n, normalize(vec3(-0.55, 0.75, -0.35))));
    colour += stage(4).rgb * (0.12 + skin.rgb) * rim * stage(4).w * (0.35 + 0.65 * clear * sun);
    // what glows by itself
    colour += skin.rgb * (1.0 - skin.a) * state.z * (2.0 + 0.5 * sin(globals.time * 3.1 + state.w * 40.0));
    // a blow lights up the painting, it does not paint it over
    colour += sight.light + flash.rgb * flash.w * (0.12 + skin.rgb * 0.9 + pow(aside, 1.6) * 0.8);
    return vec4(colour + vec3(3.0, 0.9, 0.15) * hot * step(0.001, state.x), 1.0);
}
