// The schlieren image along the line of sight (murmel_engine::sight):
// one triangle over the viewport; each pixel shows either the exact
// image's texel (made on the CPU, cell by cell) or, while the view moves,
// the deflection and Laplacian summed along a ray marched through the
// preview grid. Its looks are Shade::pixel's.

struct Sight {
    // xyz: the world point (relative to the grid's origin) at the top left
    // corner of the target; w: what is drawn (0 nothing, 1 the exact
    // image, 2 the grid preview).
    corner: vec4<f32>,
    // xyz: one pixel right; w: the look (0 exponential, 1 knife edge,
    // 2 colour, 3 shadowgraph).
    du: vec4<f32>,
    // xyz: one pixel down; w: the sensitivity k.
    dv: vec4<f32>,
    // xyz: the light's direction; w: the knife edge's angle (radians).
    light: vec4<f32>,
    // xyz: the image's right; w: the deflection's scale.
    right: vec4<f32>,
    // xyz: the image's up; w: the Laplacian's scale.
    up: vec4<f32>,
    // The grid's first corner and its size.
    lo: vec4<f32>,
    size: vec4<f32>,
    // The grid's cells along x, y, z; w: the most steps of a ray.
    dims: vec4<f32>,
    // The linear colour of a body's shadow.
    body: vec4<f32>,
    // xy: the exact image's size in pixels; zw: the target's.
    image: vec4<f32>,
};

@group(0) @binding(0) var<uniform> s: Sight;
@group(0) @binding(1) var exact: texture_2d<f32>;
@group(0) @binding(2) var grid_g: texture_3d<f32>;
@group(0) @binding(3) var grid_h: texture_3d<f32>;
@group(0) @binding(4) var grid_k: texture_3d<f32>;
@group(0) @binding(5) var grid_sampler: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn vs_sight(@builtin(vertex_index) i: u32) -> Out {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    var o: Out;
    o.clip = vec4<f32>(x, y, 1.0, 1.0);
    return o;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let lo = x / 12.92;
    let hi = pow((x + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, x <= vec3<f32>(0.04045));
}

fn hsv(h: f32, sat: f32, v: f32) -> vec3<f32> {
    let h6 = fract(h) * 6.0;
    let i = floor(h6);
    let f = h6 - i;
    let p = v * (1.0 - sat);
    let q = v * (1.0 - sat * f);
    let t = v * (1.0 - sat * (1.0 - f));
    switch i32(i) {
        case 0: { return vec3<f32>(v, t, p); }
        case 1: { return vec3<f32>(q, v, p); }
        case 2: { return vec3<f32>(p, v, t); }
        case 3: { return vec3<f32>(p, q, v); }
        case 4: { return vec3<f32>(t, p, v); }
        default: { return vec3<f32>(v, p, q); }
    }
}

// schlieren::hue_srgb: the direction of (a, b) as hue, its size as
// saturation and value.
fn hue_srgb(a: f32, b: f32) -> vec3<f32> {
    let size = min(length(vec2<f32>(a, b)), 1.0);
    let tau = 6.283185307179586;
    var h = 0.0;
    if size > 0.0 {
        h = atan2(b, a) / tau;
        if h < 0.0 {
            h = h + 1.0;
        }
    }
    return hsv(h, min(1.2 * size, 1.0), 0.15 + 0.85 * size);
}

// tanh without the overflow of exp for large arguments.
fn soft(x: f32) -> f32 {
    let c = clamp(x, -15.0, 15.0);
    let e = exp(2.0 * c);
    return (e - 1.0) / (e + 1.0);
}

// The look of deflection (a right, b up) and Laplacian l, each in the
// unit of its scale (Shade::pixel), as a linear colour.
fn look(a: f32, b: f32, l: f32) -> vec3<f32> {
    let k = s.dv.w;
    let er = max(s.right.w, 1e-30);
    let lr = max(s.up.w, 1e-30);
    let m = length(vec2<f32>(a, b));
    let kind = i32(s.du.w + 0.5);
    var c: vec3<f32>;
    if kind == 0 {
        c = vec3<f32>(exp(-k * m / er));
    } else if kind == 1 {
        let d = vec2<f32>(cos(s.light.w), sin(s.light.w));
        c = vec3<f32>(0.5 + 0.5 * soft(k * dot(vec2<f32>(a, b), d) / er));
    } else if kind == 2 {
        let bright = 1.0 - exp(-k * m / er);
        var x = 0.0;
        var y = 0.0;
        if m > 0.0 {
            x = a / m * bright;
            y = b / m * bright;
        }
        c = hue_srgb(x, y);
    } else {
        c = vec3<f32>(0.5 - 0.5 * soft(k * l / lr));
    }
    return to_linear(c);
}

// The deflection, Laplacian and what the ray met, marched through the
// preview grid: x, y the deflection (right, up), z the Laplacian, w 1 in
// the flow, 0 when it met no cell and -1 when a wall blocked it.
fn march(pixel: vec2<f32>) -> vec4<f32> {
    let o = s.corner.xyz + pixel.x * s.du.xyz + pixel.y * s.dv.xyz;
    let d = s.light.xyz;
    let lo = s.lo.xyz;
    let hi = s.lo.xyz + s.size.xyz;
    // The ray's span in the grid's box.
    var t0 = -3.0e38;
    var t1 = 3.0e38;
    for (var k = 0; k < 3; k++) {
        if abs(d[k]) < 1e-12 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return vec4<f32>(0.0);
            }
        } else {
            let a = (lo[k] - o[k]) / d[k];
            let b = (hi[k] - o[k]) / d[k];
            t0 = max(t0, min(a, b));
            t1 = min(t1, max(a, b));
        }
    }
    if t1 <= t0 {
        return vec4<f32>(0.0);
    }
    // Steps of about 0.7 of the smallest grid cell, at most dims.w.
    let side = s.size.xyz / max(s.dims.xyz, vec3<f32>(1.0));
    let step0 = 0.7 * min(side.x, min(side.y, side.z));
    let n = i32(clamp(ceil((t1 - t0) / max(step0, 1e-30)), 1.0, max(s.dims.w, 1.0)));
    let dt = (t1 - t0) / f32(n);
    let l = d;
    let r = s.right.xyz;
    let u = s.up.xyz;
    var eu = 0.0;
    var ev = 0.0;
    var lap = 0.0;
    var seen = false;
    var gap = false;
    var gap_wall = false;
    var last_wall = false;
    var blocked = false;
    for (var i = 0; i < n; i++) {
        let p = o + d * (t0 + (f32(i) + 0.5) * dt);
        let at = (p - lo) / s.size.xyz;
        let a = textureSampleLevel(grid_g, grid_sampler, at, 0.0);
        let c = textureSampleLevel(grid_k, grid_sampler, at, 0.0);
        let wall = c.z > 0.25;
        if a.w > 0.5 {
            if gap && (gap_wall || wall) {
                blocked = true;
            }
            gap = false;
            gap_wall = false;
            seen = true;
            last_wall = wall;
            let b = textureSampleLevel(grid_h, grid_sampler, at, 0.0);
            let w = 1.0 / a.w;
            let g = a.xyz * w;
            eu += dot(g, r) * dt;
            ev += dot(g, u) * dt;
            // The Laplacian across the light: trace H - L^T H L.
            let hxx = b.x * w;
            let hyy = b.y * w;
            let hzz = b.z * w;
            let hxy = b.w * w;
            let hxz = c.x * w;
            let hyz = c.y * w;
            let along = l.x * l.x * hxx + l.y * l.y * hyy + l.z * l.z * hzz
                + 2.0 * (l.x * l.y * hxy + l.x * l.z * hxz + l.y * l.z * hyz);
            lap += (hxx + hyy + hzz - along) * dt;
        } else if seen {
            if !gap {
                gap = true;
                gap_wall = last_wall || wall;
            } else {
                gap_wall = gap_wall || wall;
            }
        }
    }
    if !seen {
        return vec4<f32>(0.0);
    }
    if blocked {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(eu, ev, lap, 1.0);
}

@fragment
fn fs_sight(f: Out) -> @location(0) vec4<f32> {
    let mode = i32(s.corner.w + 0.5);
    var t = vec4<f32>(0.0);
    if mode == 1 {
        let size = max(s.image.xy, vec2<f32>(1.0));
        let scale = size / max(s.image.zw, vec2<f32>(1.0));
        let at = vec2<i32>(clamp(floor(f.clip.xy * scale), vec2<f32>(0.0), size - 1.0));
        t = textureLoad(exact, at, 0);
    } else if mode == 2 {
        t = march(f.clip.xy);
    }
    if t.w < -0.5 {
        return vec4<f32>(s.body.xyz, 1.0);
    }
    if t.w < 0.5 {
        discard;
    }
    return vec4<f32>(look(t.x, t.y, t.z), 1.0);
}
