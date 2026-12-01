// The composite of weighted blended order-independent transparency
// (McGuire and Bavoil, JCGT 2013): the see-through faces' weighted mean
// colour (accum.rgb / accum.a) over the opaque picture, covering it by
// one minus what they reveal of it. Drawn onto the resolved picture with
// the blend src-alpha, one-minus-src-alpha.

@group(0) @binding(0) var accum: texture_2d<f32>;
@group(0) @binding(1) var reveal: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_composite(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(p.xy);
    let r = textureLoad(reveal, at, 0).r;
    if (r >= 0.999) {
        discard;
    }
    let a = textureLoad(accum, at, 0);
    return vec4<f32>(a.rgb / max(a.a, 1e-5), 1.0 - r);
}
