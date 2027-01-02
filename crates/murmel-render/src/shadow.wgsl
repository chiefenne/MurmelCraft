// The depth maps of the shadows (shadow.rs; the maintainer's card of
// 2026-12-21, "also real shadows"). This file follows mesh.wgsl and
// look.wgsl in a module of its own: the faces are drawn as the view
// draws them (face_out), seen from the sun (pass 0) or from one of the
// directions of the ambient occlusion (pass 1 on), into a depth map.
// What the view cuts away or draws see-through or clear casts no
// shadow.

struct ShadowPass {
    // x: the pass (0 the sun, k > 0 occlusion direction k - 1)
    index: vec4<u32>,
};

@group(1) @binding(0) var<uniform> sp: ShadowPass;

@vertex
fn vs_shadow(v: FaceIn, @builtin(instance_index) inst: u32) -> FaceOut {
    var o = face_out(v, inst);
    let k = sp.index.x;
    if (k == 0u) {
        o.clip = g.sun_proj * vec4<f32>(v.pos, 1.0);
    } else {
        o.clip = g.ao_proj[k - 1u] * vec4<f32>(v.pos, 1.0);
    }
    return o;
}

@fragment
fn fs_shadow(f: FaceOut) {
    if (f.uncut == 0u && cut_away(f.world, f.kind)) {
        discard;
    }
    if (cut_out(f.world, f.kind)) {
        discard;
    }
    if (f.alpha < 0.999 || is_clear(f)) {
        discard;
    }
}
