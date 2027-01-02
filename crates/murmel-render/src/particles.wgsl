// SPH particles (murmel_engine::particles). This file follows mesh.wgsl
// and look.wgsl.
//
// Each particle is one instance of a triangle that faces the eye and
// holds the sphere's outline (Gumhold 2003, "Splatting illuminated
// ellipsoids with depth correction", VMV; Sigg et al. 2006, "GPU-based
// ray-casting of quadratic surfaces", PBG). A fragment's ray is cut with
// the sphere, which gives the normal, the depth and how much of the
// pixel the outline covers. A particle smaller than about a pixel is
// drawn a pixel wide, so a fine run does not break up into noise.
//
// Shading is the head light's in every environment: a colour that stands
// for a value is not tinted by the lights (as the mesh's fields). The
// liquid's surface in one colour is drawn in its material.

struct ParticleView {
    // xyz added to the instances' places, w the radius
    shift: vec4<f32>,
    // x lo, y hi, z 1 when coloured by a field, w planes in use
    range: vec4<f32>,
    // w: one more than which plane is the section's, 0 without
    solid: vec4<f32>,
    none: vec4<f32>,
    // the colour of thin liquid, w 1 when it is told apart
    thin: vec4<f32>,
    // dot(n, p) + w > 0 is taken away
    planes: array<vec4<f32>, 11>,
};

@group(1) @binding(0) var<uniform> pv: ParticleView;
@group(1) @binding(1) var particle_lut: texture_2d<f32>;

// A value at or above this is none (murmel_mesh::particles::NO_VALUE).
const NO_VALUE: f32 = 3.0e38;
// The least radius drawn, in pixels.
const MIN_PX: f32 = 0.6;

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) centre: vec4<f32>,
    @location(2) @interpolate(flat) color: vec3<f32>,
};

fn particle_color(v: f32) -> vec3<f32> {
    if (pv.range.z < 0.5) {
        return pv.solid.rgb;
    }
    if (v >= NO_VALUE) {
        return pv.none.rgb;
    }
    let last = i32(textureDimensions(particle_lut).x) - 1;
    let t = clamp((v - pv.range.x) / (pv.range.y - pv.range.x), 0.0, 1.0) * f32(last);
    let i = i32(t);
    let a = textureLoad(particle_lut, vec2<i32>(i, 0), 0).rgb;
    let b = textureLoad(particle_lut, vec2<i32>(min(i + 1, last), 0), 0).rgb;
    return mix(a, b, fract(t));
}

@vertex
fn vs_particle(@builtin(vertex_index) k: u32, @location(0) at: vec4<f32>) -> ParticleOut {
    var o: ParticleOut;
    // outside the picture until it is known to be drawn
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    let c = at.xyz + pv.shift.xyz;
    for (var i = 0u; i < u32(pv.range.w); i = i + 1u) {
        if (dot(pv.planes[i].xyz, c) + pv.planes[i].w > 0.0) {
            return o;
        }
    }
    if (cut_out(c, RESULT)) {
        return o;
    }
    let mid = g.view_proj * vec4<f32>(c, 1.0);
    // pixels a unit across the view takes at the centre
    let up = g.view_proj * vec4<f32>(g.cam_up.xyz, 0.0);
    let px = 0.5 * length(up.xy * g.params.zw) / max(abs(mid.w), 1e-20);
    var r = max(pv.shift.w, MIN_PX / max(px, 1e-20));
    var to_eye = g.cam_back.xyz;
    // the outline a perspective eye sees in the plane of the centre
    var wide = r;
    if (g.params.x < 0.5) {
        let d = g.eye.xyz - c;
        let l = length(d);
        if (l <= 1.001 * r) {
            return o;
        }
        to_eye = d / l;
        wide = r * l / sqrt(l * l - r * r);
    }
    // half a pixel more for the outline's soft edge
    wide = wide + 0.75 / max(px, 1e-20);
    var side = cross(g.cam_up.xyz, to_eye);
    if (dot(side, side) < 1e-8) {
        side = g.cam_right.xyz;
    }
    side = normalize(side);
    let high = cross(to_eye, side);
    var corner = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 2.0), vec2<f32>(-1.7320508, -1.0), vec2<f32>(1.7320508, -1.0),
    );
    let q = corner[k] * wide;
    o.world = c + side * q.x + high * q.y;
    o.clip = g.view_proj * vec4<f32>(o.world, 1.0);
    o.centre = vec4<f32>(c, r);
    o.color = particle_color(at.w);
    return o;
}

struct Hit {
    p: vec3<f32>,
    n: vec3<f32>,
    // how much of the pixel the sphere covers, 0 to 1
    cover: f32,
};

fn particle_hit(f: ParticleOut) -> Hit {
    var d = -g.cam_back.xyz;
    if (g.params.x < 0.5) {
        d = normalize(f.world - g.eye.xyz);
    }
    let r = f.centre.w;
    let oc = f.world - f.centre.xyz;
    let b = dot(oc, d);
    let near = oc - b * d;
    let s = length(near) / r;
    var h: Hit;
    h.cover = clamp((1.0 - s) / max(fwidth(s), 1e-6) + 0.5, 0.0, 1.0);
    let depth = r * sqrt(max(1.0 - s * s, 0.0));
    h.n = normalize(near - depth * d);
    h.p = f.centre.xyz + near - depth * d;
    return h;
}

// The samples of the pixel covered, of the four.
fn cover_mask(cover: f32) -> u32 {
    return (1u << u32(cover * 4.0 + 0.5)) - 1u;
}

fn particle_shade(color: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(color * (0.32 + 0.68 * abs(dot(n, g.to_eye.xyz))), 1.0);
}

struct ParticleFrag {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
    @builtin(sample_mask) mask: u32,
};

// Spheres with their own depth, so they cut into one another and into
// the mesh as solid ones do.
@fragment
fn fs_particle(f: ParticleOut) -> ParticleFrag {
    let h = particle_hit(f);
    let mask = cover_mask(h.cover);
    if (mask == 0u) {
        discard;
    }
    var o: ParticleFrag;
    let c = g.view_proj * vec4<f32>(h.p, 1.0);
    o.depth = clamp(c.z / c.w, 0.0, 1.0);
    o.mask = mask;
    o.color = particle_shade(f.color, h.n);
    return o;
}

struct SmallFrag {
    @location(0) color: vec4<f32>,
    @builtin(sample_mask) mask: u32,
};

// Particles of a few pixels: flat discs in depth, which lets the GPU
// drop hidden ones before it shades them.
@fragment
fn fs_particle_small(f: ParticleOut) -> SmallFrag {
    let h = particle_hit(f);
    let mask = cover_mask(h.cover);
    if (mask == 0u) {
        discard;
    }
    var o: SmallFrag;
    o.mask = mask;
    o.color = particle_shade(f.color, h.n);
    return o;
}

// The liquid's surface and its section (murmel_mesh::liquid), cut by the
// planes fragment by fragment.
// Centroid: a triangle seen edge on would otherwise be shaded outside
// itself, where its place passes a cut and its value is off the scale.
struct SheetOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) normal: vec3<f32>,
    // the field's value, and how much of the vertices about have none
    @location(2) @interpolate(perspective, centroid) value: vec2<f32>,
    @location(3) @interpolate(flat) section: f32,
};

@vertex
fn vs_sheet(@location(0) at: vec4<f32>, @location(1) normal: vec4<f32>) -> SheetOut {
    var o: SheetOut;
    o.world = at.xyz + pv.shift.xyz;
    o.clip = g.view_proj * vec4<f32>(o.world, 1.0);
    o.normal = normal.xyz;
    o.section = normal.w;
    o.value = vec2<f32>(at.w, 0.0);
    if (at.w >= NO_VALUE) {
        o.value = vec2<f32>(0.0, 1.0);
    }
    return o;
}

// Whether the sheet's planes or a cutout take the fragment away.
fn sheet_cut(f: SheetOut) -> bool {
    for (var i = 0u; i < u32(pv.range.w); i = i + 1u) {
        if (f.section > 0.5 && i + 1u == u32(pv.solid.w)) {
            continue;
        }
        if (dot(pv.planes[i].xyz, f.world) + pv.planes[i].w > 0.0) {
            return true;
        }
    }
    return cut_out(f.world, RESULT);
}

// Whether the liquid is drawn in its material: not with the head light,
// not where its colour says something (a field's value, thin liquid) and
// not on a section.
fn sheet_made(f: SheetOut) -> bool {
    return look_physical() && pv.range.z < 0.5 && f.section < 0.5
        && !(pv.thin.w > 0.5 && f.section < -0.5);
}

fn sheet_clear(f: SheetOut) -> bool {
    return sheet_made(f) && clear_slot(PARTICLE_SLOT);
}

fn sheet_normal(f: SheetOut, gx: vec3<f32>, gy: vec3<f32>) -> vec3<f32> {
    return seen_normal(f.normal, gx, gy, f.world);
}

@fragment
fn fs_sheet_layer(f: SheetOut, @builtin(front_facing) facing: bool) -> @location(0) u32 {
    let n = sheet_normal(f, dpdx(f.world), dpdy(f.world));
    if (!sheet_clear(f) || sheet_cut(f)) {
        discard;
    }
    between(f.clip);
    return pack_face(n, PARTICLE_SLOT, facing);
}

@fragment
fn fs_sheet_clear_depth(f: SheetOut) {
    if (!sheet_clear(f) || sheet_cut(f)) {
        discard;
    }
}

@fragment
fn fs_sheet_clear(f: SheetOut) -> @location(0) vec4<f32> {
    let n = sheet_normal(f, dpdx(f.world), dpdy(f.world));
    if (!sheet_clear(f) || sheet_cut(f)) {
        discard;
    }
    return bent(f.world, n, PARTICLE_SLOT, vec2<i32>(f.clip.xy), true);
}

@fragment
fn fs_sheet(f: SheetOut) -> @location(0) vec4<f32> {
    let seen = sheet_normal(f, dpdx(f.world), dpdy(f.world));
    if (sheet_cut(f) || sheet_clear(f)) {
        discard;
    }
    if (sheet_made(f)) {
        let m = material_at(PARTICLE_SLOT);
        var base = pv.solid.rgb;
        if (m.own) {
            base = m.base;
        }
        return vec4<f32>(shade_pbr(base, m, seen, f.world, 1.0, 1.0), 1.0);
    }
    var v = f.value.x;
    if (f.value.y > 0.0) {
        v = NO_VALUE;
    }
    let n = normalize(f.normal);
    var own = particle_color(v);
    if (pv.thin.w > 0.5 && f.section < -0.5) {
        own = pv.thin.rgb;
    }
    var c = particle_shade(own, n);
    if (pv.range.z < 0.5) {
        // one colour stands for no value, so a shine may show the shape
        c = c + vec4<f32>(vec3<f32>(0.22 * pow(abs(dot(n, g.to_eye.xyz)), 48.0)), 0.0);
    }
    return c;
}
