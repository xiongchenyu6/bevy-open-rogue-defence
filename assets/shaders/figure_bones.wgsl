// Skinning from the rows texture: three texels per bone behind the eight of the state.
#import "shaders/stage.wgsl"::rows

fn bone(row: i32, i: u32) -> mat3x4<f32> {
    let x = 8 + i32(i) * 3;
    return mat3x4(textureLoad(rows, vec2(x, row), 0), textureLoad(rows, vec2(x + 1, row), 0), textureLoad(rows, vec2(x + 2, row), 0));
}

// multiply as `vec4(position, 1) * bones(...)`
fn bones(row: i32, joints: vec4<u32>, weights: vec4<f32>) -> mat3x4<f32> {
    var m = bone(row, joints.x) * weights.x;
    if (weights.y > 0.0) { m += bone(row, joints.y) * weights.y; }
    if (weights.z > 0.0) { m += bone(row, joints.z) * weights.z; }
    if (weights.w > 0.0) { m += bone(row, joints.w) * weights.w; }
    return m;
}
