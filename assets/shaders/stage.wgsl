// The light of the battlefield, shared by the painting and everything standing in it.
// Row 0 of the rows texture: see `Stage` in src/game/stage.rs.
#import bevy_pbr::mesh_view_bindings::globals

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var rows: texture_2d<f32>;

fn stage(i: i32) -> vec4<f32> { return textureLoad(rows, vec2(i, 0), 0); }
fn key_direction() -> vec3<f32> { return stage(0).xyz; }

fn hash1(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash1(i), hash1(i + vec2(1.0, 0.0)), u.x), mix(hash1(i + vec2(0.0, 1.0)), hash1(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 { return noise(p) * 0.55 + noise(p * 2.03 + 17.0) * 0.28 + noise(p * 4.1 + 5.0) * 0.17; }

// How much of the key light the drifting clouds let through at a place.
fn clouds(at: vec3<f32>) -> f32 {
    let p = at.xz - stage(0).xz * (at.y / max(stage(0).y, 0.2));
    let c = fbm(p * 0.075 + vec2(globals.time * 0.022, globals.time * 0.013));
    return 1.0 - stage(3).w * smoothstep(0.42, 0.72, c);
}

// Fires and spells near a place; n of zero length lights all sides alike.
fn lamps(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    let count = i32(stage(6).x);
    for (var i = 0; i < count; i++) {
        let lamp = stage(8 + i * 2);
        let to = lamp.xyz - at;
        let d = length(to);
        if (d >= lamp.w) { continue; }
        let fall = (1.0 - d / lamp.w) * (1.0 - d / lamp.w);
        sum += stage(9 + i * 2).rgb * fall * (dot(n, to / max(d, 0.01)) * 0.5 + 0.5);
    }
    return sum;
}

// Smoke makes room for the hero and for a boss, or a fire would hide those who matter most.
fn room(at: vec3<f32>, to_viewer: vec3<f32>) -> f32 {
    var smoke = 1.0;
    for (var i = 36; i < 38; i++) {
        let who = stage(i);
        if (who.w <= 0.0) { continue; }
        let d = at - who.xyz;
        smoke = min(smoke, smoothstep(0.55, 1.2, length(d - to_viewer * dot(d, to_viewer)) / who.w));
    }
    return smoke;
}
