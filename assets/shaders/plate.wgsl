// The painted battlefield. One quad; every pixel knows its height, so the painting takes shadows and
// spell light and hides figures that stand behind its walls.
#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, lights, globals},
    shadows::fetch_directional_shadow,
    view_transformations::position_world_to_clip,
}
#import "shaders/stage.wgsl"::{stage, noise, fbm, clouds, lamps}

struct Plate {
    centre: vec4<f32>,
    right: vec4<f32>,  // w: metres the picture is wide
    up: vec4<f32>,     // w: metres it is high
    look: vec4<f32>,   // into the picture
    corner: vec4<f32>, // the part around the gate: left, top, right, bottom of the picture
    gate: vec4<f32>,   // state before, state now (0 whole), how far between them, number of states
    slots: array<vec4<f32>, 2>, // where the heights of three states lie, in pixels
};

@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> m: Plate;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var paint_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var smooth_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var gate_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var height_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var aux_map: texture_2d<f32>;

struct Pixel { @location(0) colour: vec4<f32>, @builtin(frag_depth) depth: f32 };

fn slot(state: i32) -> vec2<f32> {
    if (state == 1) { return m.slots[0].xy; }
    if (state == 2) { return m.slots[0].zw; }
    return m.slots[1].xy;
}

// 0 outside of the part that changes with the gate, otherwise the position in it
fn in_corner(uv: vec2<f32>) -> vec3<f32> {
    let q = (uv - m.corner.xy) / (m.corner.zw - m.corner.xy);
    return vec3(q, f32(all(q > vec2(0.0)) && all(q < vec2(1.0))));
}

// height above -16 m and surface of the picture at uv
fn stored(uv: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    var at = vec2<i32>(clamp(uv, vec2(0.0), vec2(0.9999)) * size);
    let q = in_corner(uv);
    let state = i32(m.gate.y);
    if (q.z > 0.5 && state > 0) { at = vec2<i32>(slot(state) + q.xy * (m.corner.zw - m.corner.xy) * size); }
    let t = textureLoad(height_map, at, 0);
    return vec2((t.r * 65280.0 + t.g * 255.0) * 0.001 - 16.0, t.b);
}

fn picture(uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let whole = textureSampleGrad(paint_map, smooth_sampler, uv, dx, dy).rgb;
    let q = in_corner(uv);
    if (q.z < 0.5 || (m.gate.x < 0.5 && m.gate.y < 0.5)) { return whole; }
    let k = m.gate.w;
    let grow = 1.0 / (m.corner.zw - m.corner.xy) / vec2(1.0, k);
    var colour = array<vec3<f32>, 2>(whole, whole);
    for (var i = 0; i < 2; i++) {
        let state = select(m.gate.x, m.gate.y, i == 1);
        if (state > 0.5) { colour[i] = textureSampleGrad(gate_map, smooth_sampler, vec2(q.x, (state - 1.0 + clamp(q.y, 0.002, 0.998)) / k), dx * grow, dy * grow).rgb; }
    }
    return mix(colour[0], colour[1], m.gate.z);
}

@fragment
fn fragment(in: VertexOutput) -> Pixel {
    let t = globals.time;
    let size = vec2(m.right.w, m.up.w);
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let page = vec2<f32>(textureDimensions(paint_map)) * 0.5;
    var uv = in.uv;
    let aux = textureSampleLevel(aux_map, smooth_sampler, uv, 0.0);
    let plane = uv * size;
    // leaves and cloth
    let gust = 0.5 + 0.5 * sin(dot(plane, vec2(0.33, 0.21)) - t * 0.8) * sin(dot(plane, vec2(-0.12, 0.37)) - t * 0.47);
    let bough = sin(plane.x * 1.7 + plane.y * 0.9 + t * 1.6);
    let leaf = sin(plane.x * 7.3 + t * 3.9) * sin(plane.y * 6.1 - t * 3.1);
    uv += vec2(bough * (0.4 + gust) * 0.030 + gust * 0.026 + leaf * 0.009, leaf * 0.008 + bough * 0.005) * aux.b * stage(2).w / size;
    let here = stored(in.uv, page);
    let base = m.centre.xyz + m.right.xyz * ((in.uv.x - 0.5) * size.x) + m.up.xyz * ((0.5 - in.uv.y) * size.y);
    let world = base + m.look.xyz * ((here.x - base.y) / m.look.y);
    var glint = 0.0;
    if (here.y > 0.7) {
        // falling water: streaks run down
        let run = noise(vec2(plane.x * 9.0, plane.y * 1.3 - t * 3.6)) * 0.6 + noise(vec2(plane.x * 21.0, plane.y * 2.6 - t * 6.5)) * 0.4;
        glint = smoothstep(0.50, 0.85, run) * 0.55 - 0.10;
    } else if (here.y > 0.4) {
        let ripple = vec2(noise(world.xz * 2.1 + vec2(t * 0.5, t * 0.3)), noise(world.xz * 2.3 - vec2(t * 0.4, t * 0.6))) - 0.5;
        uv += ripple * 0.10 / size;
        glint = smoothstep(0.80, 0.97, noise(world.xz * 3.7 + ripple * 2.0 + vec2(t * 0.35, -t * 0.22)) + ripple.x * 0.3) * 0.45;
    }
    var colour = picture(uv, dx, dy);
    colour += colour * glint + vec3(0.05, 0.09, 0.10) * max(glint, 0.0);
    let lean = aux.rg * 2.0 - 1.0;
    let n = vec3(lean.x, sqrt(max(0.0, 1.0 - dot(lean, lean))), lean.y);
    // clouds and, deeper, the shadows of figures take the key light away where the painting has it
    colour *= mix(vec3(1.0), stage(5).rgb, (1.0 - clouds(world)) * aux.a);
    if (lights.n_directional_lights > 0u) {
        let depth = (view.view_from_world * vec4(world, 1.0)).z;
        let clear = fetch_directional_shadow(0u, vec4(world, 1.0), n, depth, in.position.xy);
        colour *= mix(vec3(1.0), stage(5).rgb * 0.72, (1.0 - clear) * aux.a);
    }
    // spells and fires on it
    let glow = lamps(world, n);
    colour += (colour * 1.9 + 0.018) * glow;
    // haze drifts through the valley
    let deep = smoothstep(-1.8, -9.0, world.y);
    let haze = fbm(world.xz * vec2(0.10, 0.16) + vec2(t * 0.030, t * 0.012)) - 0.45;
    colour = mix(colour, stage(7).rgb, clamp(deep * haze * 1.9, 0.0, 0.7) * stage(7).w);
    var out: Pixel;
    out.colour = vec4(colour, 1.0);
    out.depth = position_world_to_clip(world).z;
    return out;
}
