// The ray-traced picture (trace.rs; docs/ray-tracing.md). This file
// follows mesh.wgsl, look.wgsl and refract.wgsl, whose globals, colours,
// cuts, materials and lights it uses, so a traced picture shows what the
// live one shows.
//
// Each pixel sends out rays spread over it (Cook, Porter and Carpenter
// 1984, "Distributed ray tracing"). A ray is followed from surface to
// surface to the lit surround (Kajiya 1986, "The rendering equation"),
// from start to end within one shader call. Surfaces are found in a tree
// of boxes (bvh.rs) with a stack (Kay and Kajiya 1986, "Ray tracing
// complex scenes"), a triangle as Möller and Trumbore 1997 cut it
// ("Fast, minimum storage ray/triangle intersection").
//
// At an opaque surface the soft boxes and the sun are sampled directly
// and the next direction by the surface's own lobes, both weighted by
// how likely the other was to find the same light (Veach and Guibas
// 1995, "Optimally combining sampling techniques for Monte Carlo
// rendering"). The metal and the coat are the microfacets of Walter,
// Marschner, Li and Torrance 2007 ("Microfacet models for refraction
// through rough surfaces"), their normals drawn from those the
// eye sees (Heitz 2018); `table` holds how much of the light they return, which scales
// what lies below (Kelemen and Szirmay-Kalos 2001, "A microfacet based
// coupled specular-matte BRDF model with importance sampling") and gives
// back what a single bounce between facets loses. Clear bodies bend and
// mirror by Snell's and Fresnel's laws and take colour by Beer and
// Lambert's. Long paths end by chance without changing the mean (Arvo
// and Kirk 1990, "Particle transport and image synthesis"). The random
// numbers are plain ones: a permuted congruential generator (O'Neill
// 2014), no low-discrepancy sequence (docs/ray-tracing.md, Patents).

struct TraceNode {
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    count: u32,
};

// A shape: a triangle's corners, each with the index of its look in w; a
// sphere's centre, and its radius in b.x; a line's two ends, and half
// its width in pixels in c.x. The last two have a mark in a.w and their
// look in b.w.
struct Shape3 {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
};

// How a corner looks, packed (trace.rs, Look).
struct CornerLook {
    normal: u32,
    color_rg: u32,
    color_b_selection: u32,
    flags: u32,
    cell: f32,
    node: f32,
    inside: u32,
    spare: u32,
};

struct TraceRun {
    // the block's place in the render and its size
    block: vec4<u32>,
    // the part of the block this call does: its rows from y on (y, rows),
    // the sample and how many there will be
    part: vec4<u32>,
    // the render's place in the whole picture, the most surfaces a path
    // goes through, the flags (RUN_…)
    place: vec4<u32>,
    // x how far a ray starts from a surface, y how much nearer a result
    // on a surface counts, z the gap a liquid bridges to its wall for a
    // cell-made one, w for an SPH liquid's
    gaps: vec4<f32>,
    // x a pixel's size in the model: times the distance in perspective;
    // y the planes of the SPH liquid, z one more than its section's
    pixel: vec4<f32>,
    planes: array<vec4<f32>, 11>,
    // The light the facets return, by the cosine (32 across) and the
    // roughness (32 down): scale and bias of the reflectance, two to a
    // vector
    table: array<vec4<f32>, 512>,
};

@group(1) @binding(0) var<uniform> run: TraceRun;
@group(1) @binding(1) var<storage, read> nodes: array<TraceNode>;
@group(1) @binding(2) var<storage, read> shapes: array<Shape3>;
@group(1) @binding(3) var<storage, read> corner_looks: array<CornerLook>;
// Four vectors a pixel: the light, the picture's own colours (backdrop,
// fields) with how much the light counts for
// beside them, the ground's backdrop with the light that
// reaches it, and that light without the model, the cover, the ground's.
@group(1) @binding(4) var<storage, read_write> sums: array<vec4<f32>>;
// A sky of your own (murmel_engine::sky::Sky::cells), a row after the
// other: a vector with the running sum of the rows' weights in x, then
// the row's texels, w the running sum of the weights along it.
@group(1) @binding(5) var sky_cells: texture_2d<f32>;
// Flames, smoke and fog (gas.wgsl).
@group(1) @binding(6) var<uniform> gas: Gas;
@group(1) @binding(7) var gas_light: texture_3d<f32>;
@group(1) @binding(8) var gas_sent: texture_3d<f32>;
@group(1) @binding(9) var gas_sampler: sampler;

const SPHERE: u32 = 0xffffffffu;
const LINE: u32 = 0xfffffffeu;

// CornerLook.flags
const LOOK_VALUE: u32 = 1u;
const LOOK_UNCUT: u32 = 8u;
const LOOK_LIQUID: u32 = 16u;
const LOOK_SECTION: u32 = 32u;
const LOOK_PAINTED: u32 = 64u;
const LOOK_MESH: u32 = 128u;

const RUN_WHITE: u32 = 1u;
const RUN_FLOOR: u32 = 2u;
const RUN_GROUND: u32 = 4u;
const RUN_LINES: u32 = 8u;
const RUN_PLAIN: u32 = 16u;
const RUN_CUTS: u32 = 32u;

const PI: f32 = 3.14159265;
const FAR: f32 = 1e30;
// Below this width of its lobe a surface is a mirror.
const MIRROR: f32 = 0.002;
// The clear faces a shadow goes through.
const VEILS: u32 = 24u;
// The most surfaces of any path.
const LONGEST: u32 = 256u;

var<private> dice: u32;
// The first numbers of each use along a path lie evenly over the samples
// of a pixel (Cook, Porter and Carpenter 1984); which are still to be
// had, and where the order of each starts.
const CHOICE: u32 = 0u;
const FADE: u32 = 1u;
const WAY: u32 = 2u;
const LAMP: u32 = 3u;
const WHICH: u32 = 4u;
var<private> fresh: u32;
var<private> start: u32;
var<private> stack: array<u32, 56>;

fn roll() -> f32 {
    let s = dice;
    dice = s * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return f32(((w >> 22u) ^ w) >> 8u) / 16777216.0;
}

// The stratum of this sample for `use_of`: the samples in another order
// for each use, by a step that shares no factor with their number.
fn stratum(use_of: u32) -> u32 {
    var steps = array<u32, 5>(7919u, 15373u, 32771u, 52081u, 9473u);
    let from_here = mix_bits(start + use_of) % run.part.w;
    return (run.part.z * steps[use_of] + from_here) % run.part.w;
}

// A number for `use_of`, the path's first spread over the samples: so
// a faint mirror image is not left to luck.
fn even(use_of: u32) -> f32 {
    let u = roll();
    if ((fresh & (1u << use_of)) == 0u) {
        return u;
    }
    fresh = fresh & ~(1u << use_of);
    return (f32(stratum(use_of)) + u) / f32(run.part.w);
}

// Two such numbers, in the cells of a grid.
fn even_pair(use_of: u32) -> vec2<f32> {
    let u = vec2<f32>(roll(), roll());
    if ((fresh & (1u << use_of)) == 0u) {
        return u;
    }
    fresh = fresh & ~(1u << use_of);
    return in_cell(stratum(use_of), u);
}

// `u` in cell `k` of the samples' square grid; the samples past the
// square lie anywhere.
fn in_cell(k: u32, u: vec2<f32>) -> vec2<f32> {
    let side = u32(sqrt(f32(run.part.w)) + 0.001);
    if (k >= side * side) {
        return u;
    }
    return (vec2<f32>(f32(k % side), f32(k / side)) + u) / f32(side);
}

// How often a path follows the mirror image in a clear face that returns
// the share `f`: a lamp in it is many times brighter than what lies
// behind the face, so the first faces look at it more often than it
// weighs, and each look weighs less.
fn look_at_mirror(f: f32, deep: u32) -> f32 {
    if (deep > 4u) {
        return f;
    }
    return max(f, select(0.25, 0.5, deep == 1u));
}

fn mix_bits(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn has(f: u32) -> bool {
    return (run.place.w & f) != 0u;
}

struct Found {
    t: f32,
    shape: u32,
    u: f32,
    v: f32,
};

// Whether a plane or a cutout takes away the point `p` of a surface.
fn taken(p: vec3<f32>, flags: u32) -> bool {
    let kind = (flags >> 1u) & 3u;
    if ((flags & LOOK_LIQUID) != 0u) {
        for (var i = 0u; i < u32(run.pixel.y); i = i + 1u) {
            if ((flags & LOOK_SECTION) != 0u && i + 1u == u32(run.pixel.z)) {
                continue;
            }
            if (dot(run.planes[i].xyz, p) + run.planes[i].w > 0.0) {
                return true;
            }
        }
        return cut_out(p, kind);
    }
    if ((flags & LOOK_UNCUT) == 0u && cut_away(p, kind)) {
        return true;
    }
    return cut_out(p, kind);
}

// Where the ray enters a box, FAR when it misses it or only beyond `t`.
fn enters(n: TraceNode, o: vec3<f32>, inv: vec3<f32>, t: f32) -> f32 {
    let a = (n.lo - o) * inv;
    let b = (n.hi - o) * inv;
    let lo = min(a, b);
    let hi = max(a, b);
    let near = max(max(lo.x, lo.y), max(lo.z, 0.0));
    let far = min(min(hi.x, hi.y), hi.z);
    // a little wider, so that no ray slips between two boxes
    return select(FAR, near, near <= far * 1.0000004 && near <= t);
}

// Half a line's width where the ray has come `t` beyond `before`.
fn line_half(px: f32, t: f32) -> f32 {
    return px * run.pixel.x * select(t, 1.0, g.params.x > 0.5);
}

// The nearest surface along the unit direction `d` within `reach`. A
// result on a geometry wins over it, as in the live picture. `any`: stop
// at the first. `before`: the way the ray has come from the eye, for the
// lines' width; below 0 it sees no lines.
fn nearest(o: vec3<f32>, d: vec3<f32>, reach: f32, any: bool, before: f32) -> Found {
    var best: Found;
    best.t = reach;
    best.shape = SPHERE;
    var key = reach;
    let safe = select(d, vec3<f32>(1e-20), abs(d) < vec3<f32>(1e-20));
    let inv = vec3<f32>(1.0) / safe;
    let lines = before >= 0.0 && has(RUN_LINES);
    let cuts = has(RUN_CUTS);
    let bias = run.gaps.y;
    var depth = 0u;
    var at = 0u;
    if (enters(nodes[0], o, inv, reach) >= FAR) {
        return best;
    }
    loop {
        let n = nodes[at];
        if (n.count > 0u) {
            for (var i = n.first; i < n.first + n.count; i = i + 1u) {
                let s = shapes[i];
                let mark = bitcast<u32>(s.a.w);
                var t = 0.0;
                var u = 0.0;
                var v = 0.0;
                var look = mark;
                var k = 0.0;
                if (mark < LINE) {
                    let e1 = s.b.xyz - s.a.xyz;
                    let e2 = s.c.xyz - s.a.xyz;
                    let p = cross(d, e2);
                    let det = dot(e1, p);
                    if (det == 0.0) {
                        continue;
                    }
                    let f = 1.0 / det;
                    let q = o - s.a.xyz;
                    u = f * dot(q, p);
                    if (u < 0.0 || u > 1.0) {
                        continue;
                    }
                    let r = cross(q, e1);
                    v = f * dot(d, r);
                    if (v < 0.0 || u + v > 1.0) {
                        continue;
                    }
                    t = f * dot(e2, r);
                    k = t + f32(2u - min((corner_looks[look].flags >> 24u) & 3u, 2u)) * bias;
                } else if (mark == LINE) {
                    if (!lines) {
                        continue;
                    }
                    look = bitcast<u32>(s.b.w);
                    let e = s.b.xyz - s.a.xyz;
                    let w = o - s.a.xyz;
                    let b = dot(d, e);
                    let c = dot(e, e);
                    let dw = dot(d, w);
                    let den = c - b * b;
                    var x = 0.0;
                    if (den > 1e-12 * c) {
                        x = clamp((dot(e, w) - b * dw) / den, 0.0, 1.0);
                    }
                    t = x * b - dw;
                    let half = line_half(s.c.x, before + t);
                    let off = w + d * t - e * x;
                    if (dot(off, off) > half * half) {
                        continue;
                    }
                    u = x;
                    // as in front of the faces it joins
                    k = t - 3.0 * half - bias;
                } else {
                    look = bitcast<u32>(s.b.w);
                    let w = o - s.a.xyz;
                    let b = dot(w, d);
                    let off = w - d * b;
                    let h = s.b.x * s.b.x - dot(off, off);
                    if (h < 0.0) {
                        continue;
                    }
                    let r = sqrt(h);
                    t = -b - r;
                    if (t <= 0.0) {
                        t = -b + r;
                    }
                    k = t;
                }
                if (t <= 0.0 || t >= reach || k >= key) {
                    continue;
                }
                if (cuts) {
                    var p = o + d * t;
                    if (mark == SPHERE) {
                        p = s.a.xyz;
                    }
                    if (taken(p, corner_looks[look].flags)) {
                        continue;
                    }
                }
                key = k;
                best.t = t;
                best.shape = i;
                best.u = u;
                best.v = v;
                if (any) {
                    return best;
                }
            }
        } else {
            // what may still come before the best: a result just behind
            // a geometry, a line just behind a face
            var still = key + 2.0 * bias;
            if (lines) {
                still = still + 8.0 * line_half(g.field_mode.w, before + min(key, 1e20));
            }
            let a = enters(nodes[n.first], o, inv, still);
            let b = enters(nodes[n.first + 1u], o, inv, still);
            if (a < FAR || b < FAR) {
                let near_first = a <= b;
                if (a < FAR && b < FAR) {
                    stack[depth] = n.first + select(0u, 1u, near_first);
                    depth = depth + 1u;
                }
                at = n.first + select(1u, 0u, near_first);
                continue;
            }
        }
        if (depth == 0u) {
            break;
        }
        depth = depth - 1u;
        at = stack[depth];
    }
    return best;
}

fn corner_normal(v: u32) -> vec3<f32> {
    let p = unpack2x16snorm(v);
    var n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    if (n.z < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
        n = vec3<f32>((vec2<f32>(1.0) - abs(n.yx)) * s, n.z);
    }
    return normalize(n);
}

// A surface where a ray meets it.
struct Met {
    p: vec3<f32>,
    // the face's own normal, turned against the ray, and the blended one
    face: vec3<f32>,
    n: vec3<f32>,
    color: vec3<f32>,
    alpha: f32,
    slot: u32,
    // drawn in its own colour, which no light changes
    shown: bool,
    clear: bool,
    liquid: bool,
};

// The surface `h` of the ray `o`, `d`, which has come `before` from the
// eye.
fn met_at(h: Found, o: vec3<f32>, d: vec3<f32>, before: f32) -> Met {
    var m: Met;
    let s = shapes[h.shape];
    m.p = o + d * h.t;
    let mark = bitcast<u32>(s.a.w);
    if (mark == LINE) {
        let i = bitcast<u32>(s.b.w);
        let l = corner_looks[i];
        m.color = vec3<f32>(unpack2x16float(l.color_rg), unpack2x16float(l.color_b_selection).x);
        m.alpha = 1.0;
        m.shown = true;
        m.face = -d;
        m.n = -d;
        return m;
    }
    var l: CornerLook;
    var a: CornerLook;
    var b: CornerLook;
    var c: CornerLook;
    var front = true;
    var w = vec3<f32>(1.0, 0.0, 0.0);
    if (mark == SPHERE) {
        l = corner_looks[bitcast<u32>(s.b.w)];
        a = l;
        b = l;
        c = l;
        m.face = normalize(m.p - s.a.xyz);
        // from the centre, which is nearer the truth than the ray's way
        m.p = s.a.xyz + m.face * s.b.x;
        m.n = m.face;
    } else {
        a = corner_looks[mark];
        b = corner_looks[bitcast<u32>(s.b.w)];
        c = corner_looks[bitcast<u32>(s.c.w)];
        l = a;
        w = vec3<f32>(1.0 - h.u - h.v, h.u, h.v);
        m.p = s.a.xyz * w.x + s.b.xyz * w.y + s.c.xyz * w.z;
        m.face = normalize(cross(s.b.xyz - s.a.xyz, s.c.xyz - s.a.xyz));
        m.n = normalize(corner_normal(a.normal) * w.x + corner_normal(b.normal) * w.y
            + corner_normal(c.normal) * w.z + 1e-6 * m.face);
        front = dot(m.face, d) < 0.0;
    }
    if (dot(m.face, d) > 0.0) {
        m.face = -m.face;
    }
    if (dot(m.n, m.face) < 0.0) {
        m.n = -m.n;
    }
    // not past the eye near a silhouette
    let nv = -dot(m.n, d);
    if (nv < 0.02) {
        m.n = normalize(m.n - d * (0.02 - nv));
    }
    m.slot = (l.flags >> 16u) & 31u;
    m.liquid = (l.flags & LOOK_LIQUID) != 0u;
    let flags = l.flags;
    let abc = unpack2x16float(a.color_b_selection) * w.x + unpack2x16float(b.color_b_selection) * w.y
        + unpack2x16float(c.color_b_selection) * w.z;
    m.color = vec3<f32>(unpack2x16float(a.color_rg) * w.x + unpack2x16float(b.color_rg) * w.y
        + unpack2x16float(c.color_rg) * w.z, abc.x);
    let selected = abc.y;
    let mat = material_at(m.slot);
    m.alpha = 1.0 - f32((flags >> 8u) & 255u) / 255.0;
    if ((flags & LOOK_MESH) != 0u) {
        m.alpha = g.alpha.x;
    }
    m.alpha = m.alpha * select(mat.opacity, 1.0, mat.index > 0.0);
    if (has(RUN_WHITE)) {
        m.color = vec3<f32>(1.0);
        m.clear = mat.index > 0.0 && m.alpha >= 0.999;
        return m;
    }
    if ((flags & LOOK_PAINTED) != 0u) {
        m.shown = true;
        m.color = m.color * (0.32 + 0.68 * abs(dot(m.n, g.to_eye.xyz)));
        return m;
    }
    if (g.field_mode.x > 0.5 && (flags & LOOK_VALUE) != 0u) {
        m.shown = true;
        let span = max(g.field.y - g.field.x, 1e-30);
        let v = vec3<f32>(a.node, b.node, c.node);
        let steps = (g.field.w + 1.0) / span;
        let node = dot(v, w);
        // How fast the value changes from pixel to pixel: its slope
        // along the face, seen from the ray.
        let e1 = s.b.xyz - s.a.xyz;
        let e2 = s.c.xyz - s.a.xyz;
        let nn = cross(e1, e2);
        var slope = (cross(e2, nn) * (v.y - v.x) + cross(nn, e1) * (v.z - v.x)) / max(dot(nn, nn), 1e-38);
        slope = slope - m.face * (dot(slope, d) / min(dot(m.face, d), -0.02));
        let px = run.pixel.x * select(before + h.t, 1.0, g.params.x > 0.5);
        let rate = steps * px * (abs(dot(slope, g.cam_right.xyz)) + abs(dot(slope, g.cam_up.xyz)));
        let tn = (node - g.field.x) / span;
        let cell = a.cell * w.x + b.cell * w.y + c.cell * w.z;
        let color = field_color(cell, tn, tn * (g.field.w + 1.0), rate, selected);
        var lit = abs(dot(m.n, g.to_eye.xyz));
        if (g.look.w > 0.5) {
            lit = max(dot(m.n, g.to_eye.xyz), 0.0);
        }
        m.color = color * (0.32 + 0.68 * lit);
        return m;
    }
    if (mat.own) {
        m.color = mix(mat.base, g.selection.xyz, selected);
    }
    let inside = unpack4x8unorm(l.inside);
    if (inside.w > 0.25 && front == (inside.w < 0.75)) {
        m.color = linear_of(inside.xyz);
    }
    m.clear = mat.index > 0.0 && m.alpha >= 0.999;
    return m;
}

// The light of a clear body lost per length.
fn dye(slot: u32) -> vec3<f32> {
    let m = material_at(slot);
    if (!m.own || has(RUN_WHITE)) {
        return vec3<f32>(0.0);
    }
    return -log(max(m.base, vec3<f32>(1e-3))) * m.tint;
}

// The boxes of the surround along `d` (environment frame): the lights
// sampled on their own.
fn boxes_at(e: Lights, d: vec3<f32>) -> vec3<f32> {
    if (has(RUN_WHITE)) {
        return vec3<f32>(0.0);
    }
    if (own_sky()) {
        return sky_light(sky_turned(d));
    }
    var l = 0.0;
    var c = e.c;
    var h = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        l = l + c[i].w * box_at(d, c[i].xyz, h[i], 0.015);
    }
    return vec3<f32>(l);
}

fn sky(e: Lights, d: vec3<f32>) -> vec3<f32> {
    if (has(RUN_WHITE)) {
        return vec3<f32>(1.0);
    }
    if (own_sky()) {
        // (all of it counts as a light: boxes_at)
        return vec3<f32>(0.0);
    }
    return surround(e, d);
}

// A box's level and upright axes, as box_at takes them.
fn box_level(c: vec3<f32>) -> vec3<f32> {
    let x = cross(vec3<f32>(0.0, 1.0, 0.0), c);
    if (length(x) < 1e-4) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    return normalize(x);
}

// The width and the height of the sky's picture for rays.
fn sky_size() -> vec2<i32> {
    return vec2<i32>(textureDimensions(sky_cells)) - vec2<i32>(1, 0);
}

fn sky_cell(x: i32, y: i32) -> vec3<f32> {
    let n = sky_size();
    return textureLoad(sky_cells, vec2<i32>((x + n.x) % n.x + 1, clamp(y, 0, n.y - 1)), 0).xyz;
}

// The sky's light along `t` of its picture, mixed between the texels.
fn sky_light(t: vec3<f32>) -> vec3<f32> {
    let at = vec2<f32>(atan2(t.x, -t.z) / (2.0 * PI) + 0.5, acos(clamp(t.y, -1.0, 1.0)) / PI)
        * vec2<f32>(sky_size()) - 0.5;
    let k = vec2<i32>(floor(at));
    let f = at - floor(at);
    return mix(
        mix(sky_cell(k.x, k.y), sky_cell(k.x + 1, k.y), f.x),
        mix(sky_cell(k.x, k.y + 1), sky_cell(k.x + 1, k.y + 1), f.x),
        f.y,
    );
}

// The running sum of the weights up to row `y`, and along it up to `x`.
fn sky_rows(y: i32) -> f32 {
    return select(0.0, textureLoad(sky_cells, vec2<i32>(0, max(y, 0)), 0).x, y >= 0);
}

fn sky_along(x: i32, y: i32) -> f32 {
    return select(0.0, textureLoad(sky_cells, vec2<i32>(max(x, 0) + 1, y), 0).w, x >= 0);
}

// How likely `towards_sky` is to give the direction `t` of the sky's
// picture, per solid angle: the chance of its texel over the texel's
// size.
fn sky_chance(t: vec3<f32>) -> f32 {
    let n = sky_size();
    let x = clamp(i32((atan2(t.x, -t.z) / (2.0 * PI) + 0.5) * f32(n.x)), 0, n.x - 1);
    let y = clamp(i32(acos(clamp(t.y, -1.0, 1.0)) / PI * f32(n.y)), 0, n.y - 1);
    let chance = (sky_rows(y) - sky_rows(y - 1)) * (sky_along(x, y) - sky_along(x - 1, y));
    let level = sqrt(max(1.0 - t.y * t.y, 1e-12));
    return chance * f32(n.x) * f32(n.y) / (2.0 * PI * PI * level);
}

// A direction of the sky, a bright texel more often: its row by the
// rows' running sums, its place in the row by the row's, even over the
// texel (Pharr and Humphreys 2004).
fn towards_sky() -> vec3<f32> {
    let u = even_pair(LAMP);
    let n = sky_size();
    var lo = 0;
    var hi = n.y - 1;
    while (lo < hi) {
        let mid = (lo + hi) / 2;
        if (u.y < sky_rows(mid)) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let y = lo;
    lo = 0;
    hi = n.x - 1;
    while (lo < hi) {
        let mid = (lo + hi) / 2;
        if (u.x < sky_along(mid, y)) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let v = (vec2<f32>(f32(lo), f32(y)) + vec2<f32>(roll(), roll())) / vec2<f32>(n);
    let a = (v.x - 0.5) * 2.0 * PI;
    let b = v.y * PI;
    let t = vec3<f32>(sin(b) * sin(a), cos(b), -sin(b) * cos(a));
    // back from the sky's picture
    return vec3<f32>(t.x * g.sky.x + t.z * g.sky.y, t.y, t.z * g.sky.x - t.x * g.sky.y);
}

// How likely `towards_box` is to give the direction `d` (environment
// frame), per solid angle.
fn box_chance(e: Lights, d: vec3<f32>) -> f32 {
    if (own_sky()) {
        return sky_chance(sky_turned(d));
    }
    var all = 0.0;
    var p = 0.0;
    var c = e.c;
    var h = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        let power = c[i].w * h[i].x * h[i].y;
        all = all + power;
        let w = dot(d, c[i].xyz);
        if (w <= 1e-3) {
            continue;
        }
        let ex = box_level(c[i].xyz);
        let x = dot(d, ex) / w;
        let y = dot(d, cross(c[i].xyz, ex)) / w;
        let half = h[i] + 0.015;
        if (abs(atan(x)) <= half.x && abs(atan(y)) <= half.y) {
            p = p + power * pow(1.0 + x * x + y * y, 1.5)
                / ((1.0 + x * x) * (1.0 + y * y) * 4.0 * half.x * half.y);
        }
    }
    return p / max(all, 1e-20);
}

// A direction towards one of the boxes, a brighter and larger one more
// often, even over its two angles.
fn towards_box(e: Lights) -> vec3<f32> {
    if (own_sky()) {
        return towards_sky();
    }
    var c = e.c;
    var h = e.h;
    var all = 0.0;
    for (var i = 0u; i < e.n; i = i + 1u) {
        all = all + c[i].w * h[i].x * h[i].y;
    }
    var r = even(WHICH) * all;
    var k = 0u;
    for (var i = 0u; i + 1u < e.n; i = i + 1u) {
        let p = c[i].w * h[i].x * h[i].y;
        if (r < p) {
            break;
        }
        r = r - p;
        k = i + 1u;
    }
    let half = h[k] + 0.015;
    let u = 2.0 * even_pair(LAMP) - 1.0;
    let x = tan(u.x * half.x);
    let y = tan(u.y * half.y);
    let ex = box_level(c[k].xyz);
    return normalize(c[k].xyz + ex * x + cross(c[k].xyz, ex) * y);
}

fn across(n: vec3<f32>) -> vec3<f32> {
    let a = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.7);
    return normalize(cross(a, n));
}

fn cosine_way(n: vec3<f32>) -> vec3<f32> {
    let u = even_pair(WAY);
    let r = sqrt(u.x);
    let a = 2.0 * PI * u.y;
    let x = across(n);
    return normalize(x * (r * cos(a)) + cross(n, x) * (r * sin(a)) + n * sqrt(max(1.0 - u.x, 0.0)));
}

// A facet's normal round `n` for a lobe of width `a`, of those that can
// be seen from `v`: the facets made a half ball, a point of it picked as
// it shows from there, and the ball made facets again (Heitz 2018,
// "Sampling the GGX distribution of visible normals", JCGT 7 (4)).
fn facet(n: vec3<f32>, v: vec3<f32>, a: f32) -> vec3<f32> {
    let x = across(n);
    let y = cross(n, x);
    let w = normalize(vec3<f32>(a * dot(v, x), a * dot(v, y), max(dot(v, n), 1e-4)));
    // level with the surface, so that t points where the ball is hidden
    var s = vec3<f32>(-w.y, w.x, 0.0);
    if (dot(s, s) < 1e-12) {
        s = vec3<f32>(1.0, 0.0, 0.0);
    }
    s = normalize(s);
    let t = cross(w, s);
    let u = even_pair(WAY);
    let r = sqrt(u.x);
    let turn = 2.0 * PI * u.y;
    let p = r * cos(turn);
    let share = 0.5 * (1.0 + w.z);
    let q = mix(sqrt(max(1.0 - p * p, 0.0)), r * sin(turn), share);
    let m = s * p + t * q + w * sqrt(max(1.0 - p * p - q * q, 0.0));
    return normalize(x * (a * m.x) + y * (a * m.y) + n * max(m.z, 1e-6));
}

// How likely light is sent on by a facet drawn so.
fn facet_chance(nh: f32, nv: f32, a: f32) -> f32 {
    return spread_of(nh, a) / (2.0 * (nv + sqrt(a * a + (1.0 - a * a) * nv * nv)));
}

fn spread_of(nh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let k = nh * nh * (a2 - 1.0) + 1.0;
    return a2 / (PI * k * k);
}

// The facets' shadowing and masking over four times both cosines.
fn masked(nl: f32, nv: f32, a: f32) -> f32 {
    let a2 = a * a;
    return 0.5 / (nl * sqrt(a2 + (1.0 - a2) * nv * nv) + nv * sqrt(a2 + (1.0 - a2) * nl * nl));
}

fn table_at(i: u32, j: u32) -> vec2<f32> {
    let k = min(j, 31u) * 32u + min(i, 31u);
    let v = run.table[k / 2u];
    return select(v.xy, v.zw, (k & 1u) == 1u);
}

// How much of white light facets return to `nv`, as scale and bias of
// the reflectance at normal incidence.
fn returned(nv: f32, rough: f32, a: f32) -> vec2<f32> {
    if (a < MIRROR) {
        let f = pow(1.0 - clamp(nv, 0.0, 1.0), 5.0);
        return vec2<f32>(1.0 - f, f);
    }
    let x = sqrt(clamp(nv, 0.0, 1.0)) * 31.0;
    let y = clamp(rough, 0.0, 1.0) * 31.0;
    let i = u32(x);
    let j = u32(y);
    let low = mix(table_at(i, j), table_at(i + 1u, j), fract(x));
    let high = mix(table_at(i, j + 1u), table_at(i + 1u, j + 1u), fract(x));
    return mix(low, high, fract(y));
}

// An opaque surface's layers, seen from `v`: a coat, the facets of the
// metal or the plastic, the matte colour below.
struct Layers {
    n: vec3<f32>,
    v: vec3<f32>,
    nv: f32,
    coat_a: f32,
    coat: f32,
    a: f32,
    // The facets' reflectance at normal incidence, of the plastic's share
    // and of the metal's, each with what the light between facets gives
    // back (Turquin 2019, "Practical multiple scattering compensation for
    // microfacet models")
    plastic: f32,
    metal: vec3<f32>,
    f0: vec3<f32>,
    below: f32,
    matte: vec3<f32>,
    // the chance of each to give the next direction
    p_coat: f32,
    p_facet: f32,
};

// Set the facets and the matte colour below them of a surface of colour
// `base`, `metallic` and roughness `r`; what the facets return.
fn skinned(o: ptr<function, Layers>, base: vec3<f32>, metallic: f32, r: f32) -> vec3<f32> {
    let e = returned((*o).nv, r, r * r);
    let whole = max(e.x + e.y, 1e-3);
    let lost = (1.0 - whole) / whole;
    let plastic = (1.0 - metallic) * (1.0 + 0.04 * lost);
    let metal = metallic * (vec3<f32>(1.0) + base * lost);
    let skin = plastic * (0.04 * e.x + e.y);
    (*o).plastic = plastic;
    (*o).metal = metal;
    (*o).f0 = base;
    (*o).matte = base * (1.0 - metallic - skin);
    return vec3<f32>(skin) + metal * (base * e.x + vec3<f32>(e.y));
}

// The facets' reflectance where the light meets them at the cosine `c`.
fn skin_at(y: Layers, c: f32) -> vec3<f32> {
    return y.plastic * schlick(vec3<f32>(0.04), c) + y.metal * schlick(y.f0, c);
}

fn layers_of(m: Met, v: vec3<f32>) -> Layers {
    let mat = material_at(m.slot);
    var o: Layers;
    o.n = m.n;
    o.v = v;
    o.nv = clamp(dot(m.n, v), 1e-3, 1.0);
    let cr = clamp(mat.clearcoat_roughness, 0.0, 1.0);
    o.coat_a = cr * cr;
    let ec = returned(o.nv, cr, o.coat_a);
    o.coat = mat.clearcoat;
    let coat_light = mat.clearcoat * (0.04 * ec.x + ec.y);
    let r = clamp(mat.roughness, 0.0, 1.0);
    o.a = r * r;
    let skin = skinned(&o, m.color, mat.metallic, r);
    o.below = 1.0 - coat_light;
    let pf = o.below * max(skin.r, max(skin.g, skin.b));
    let pm = o.below * max(o.matte.r, max(o.matte.g, o.matte.b));
    let sum = max(coat_light + pf + pm, 1e-6);
    o.p_coat = coat_light / sum;
    o.p_facet = pf / sum;
    return o;
}

struct Sent {
    // the light sent on, times the cosine
    f: vec3<f32>,
    // how likely the direction was
    p: f32,
};

fn schlick(f0: vec3<f32>, c: f32) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - clamp(c, 0.0, 1.0), 5.0);
}

// What the layers that are no mirrors send from `l` to the eye.
fn sent(y: Layers, l: vec3<f32>) -> Sent {
    var o: Sent;
    let nl = dot(y.n, l);
    if (nl <= 0.0) {
        return o;
    }
    let h = normalize(l + y.v);
    let nh = clamp(dot(y.n, h), 0.0, 1.0);
    let vh = clamp(dot(y.v, h), 1e-4, 1.0);
    let pm = max(1.0 - y.p_coat - y.p_facet, 0.0);
    o.f = y.below * y.matte * (nl / PI);
    o.p = pm * nl / PI;
    if (y.a >= MIRROR) {
        let d = spread_of(nh, y.a);
        o.f = o.f + y.below * skin_at(y, vh) * (d * masked(nl, y.nv, y.a) * nl);
        o.p = o.p + y.p_facet * facet_chance(nh, y.nv, y.a);
    }
    if (y.coat > 0.0 && y.coat_a >= MIRROR) {
        let d = spread_of(nh, y.coat_a);
        o.f = o.f + y.coat * schlick(vec3<f32>(0.04), vh) * (d * masked(nl, y.nv, y.coat_a) * nl);
        o.p = o.p + y.p_coat * facet_chance(nh, y.nv, y.coat_a);
    }
    return o;
}

// What the gas lets through on the way from `p` to a light.
fn past_gas(p: vec3<f32>, l: vec3<f32>) -> f32 {
    if (!has_gas()) {
        return 1.0;
    }
    return gas_through(p, l, 48.0, roll());
}

// A direction a little off `d`, by the phase function of the mean cosine
// `a`, and how likely it is.
fn sent_on(d: vec3<f32>, a: f32) -> vec4<f32> {
    let u = even_pair(WAY);
    var c = 1.0 - 2.0 * u.x;
    if (a > 1e-3) {
        let k = (1.0 - a * a) / (1.0 - a + 2.0 * a * u.x);
        c = clamp((1.0 + a * a - k * k) / (2.0 * a), -1.0, 1.0);
    }
    let r = sqrt(max(1.0 - c * c, 0.0));
    let turn = 2.0 * PI * u.y;
    let x = across(d);
    let w = normalize(d * c + x * (r * cos(turn)) + cross(d, x) * (r * sin(turn)));
    return vec4<f32>(w, gas_phase(c, a));
}

// What a ray meets in the gas.
struct InGas {
    // whether the gas stops it, and where
    stopped: bool,
    t: f32,
    here: GasHere,
    // the light the gas gives along the way
    given: vec3<f32>,
};

// Follow the ray through the gas up to `reach`. It is stopped as often
// as the gas takes light away: a step as if the gas were as thick
// everywhere as where it is thickest, and a throw of the dice there
// whether it is (Woodcock et al. 1965; Raab, Seibert and Keller 2008,
// "Unbiased global illumination with participating media"). The gas's
// own light is summed up to there at even steps: what would come from
// behind is left out just as often as it would be taken away.
fn through_gas(o: vec3<f32>, d: vec3<f32>, reach: f32) -> InGas {
    var r: InGas;
    let s = gas_span(o, d, reach);
    r.t = s.y;
    if (s.y <= s.x) {
        return r;
    }
    let most = gas.size.w;
    if (most > 0.0) {
        var t = s.x;
        for (var i = 0u; i < 4096u; i = i + 1u) {
            t = t - log(max(1.0 - roll(), 1e-12)) / most;
            if (t >= s.y) {
                break;
            }
            let p = o + d * t;
            if (roll() * most < gas_light_at(p).w) {
                r.stopped = true;
                r.t = t;
                r.here = gas_at(p);
                break;
            }
        }
    }
    if (gas.lo.w > 0.0 && !has(RUN_WHITE)) {
        let long = r.t - s.x;
        let n = clamp(ceil(long / (1.5 * gas.how.y)), 1.0, 96.0);
        let step = long / n;
        let shift = roll();
        for (var i = 0.0; i < n; i = i + 1.0) {
            r.given = r.given + gas_light_at(o + d * (s.x + (i + shift) * step)).xyz * step;
        }
    }
    return r;
}

// Light from the boxes that the gas at `p` sends on along the ray `d`.
fn gas_lit(e: Lights, here: GasHere, p: vec3<f32>, d: vec3<f32>, inside: u32) -> vec3<f32> {
    let w = towards_box(e);
    let light = boxes_at(e, w);
    if (bright(light) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let l = env_world(w);
    let f = gas_phase(dot(d, l), here.ahead);
    let way = reaches(p, l, inside);
    let chance = box_chance(e, w);
    let share = select(chance / (chance + f), 1.0, way.w > 0.5);
    return way.xyz * light * (f * share / max(chance, 1e-20));
}

// How much of the light along `l` reaches `p`, going straight through
// clear bodies and losing what they mirror and colour; w 1 when it went
// through any. `inside`: one more than the slot of the body round `p`.
fn reaches(p: vec3<f32>, l: vec3<f32>, inside_of: u32) -> vec4<f32> {
    if (has(RUN_PLAIN)) {
        let h = nearest(p, l, FAR, true, -1.0);
        if (h.shape != SPHERE) {
            return vec4<f32>(0.0);
        }
        return vec4<f32>(vec3<f32>(past_gas(p, l)), 0.0);
    }
    var t = vec3<f32>(past_gas(p, l));
    var o = p;
    var inside = inside_of;
    var bent_by = 0.0;
    for (var i = 0u; i < VEILS; i = i + 1u) {
        let h = nearest(o, l, FAR, false, -1.0);
        if (h.shape == SPHERE) {
            return vec4<f32>(t, bent_by);
        }
        let m = met_at(h, o, l, 0.0);
        if (inside != 0u) {
            t = t * exp(-dye(inside - 1u) * h.t);
        }
        if (m.clear) {
            bent_by = 1.0;
            let index = max(material_at(m.slot).index, 1.0);
            let c = clamp(-dot(m.n, l), 0.0, 1.0);
            let at_wall = i == 0u && max(-dot(m.face, l), 0.15) * h.t < select(run.gaps.z, run.gaps.w, m.liquid);
            if (inside == m.slot + 1u) {
                inside = 0u;
                if (!at_wall) {
                    // straight on, as if from outside: no total mirror
                    t = t * (1.0 - fresnel(c, 1.0 / index));
                }
            } else {
                inside = m.slot + 1u;
                if (!at_wall) {
                    t = t * (1.0 - fresnel(c, 1.0 / index));
                }
            }
        } else {
            t = t * (1.0 - m.alpha);
        }
        if (max(t.r, max(t.g, t.b)) < 1e-3) {
            break;
        }
        o = m.p - m.face * run.gaps.x;
    }
    return vec4<f32>(0.0);
}

// Light from the boxes at `p` in a direction picked for them.
fn from_boxes(e: Lights, y: Layers, p: vec3<f32>, face: vec3<f32>, inside: u32) -> vec3<f32> {
    let d = towards_box(e);
    let l = env_world(d);
    if (dot(l, face) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let s = sent(y, l);
    let light = boxes_at(e, d);
    if (bright(light) <= 0.0 || max(s.f.r, max(s.f.g, s.f.b)) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let way = reaches(p + face * run.gaps.x, l, inside);
    let chance = box_chance(e, d);
    // straight through a clear body only these rays find the lights
    let share = select(chance / (chance + s.p), 1.0, way.w > 0.5);
    return way.xyz * s.f * (light * share / max(chance, 1e-20));
}

fn bright(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The light on the ground at `p`, with the model and without.
fn on_ground(e: Lights, p: vec3<f32>) -> vec2<f32> {
    let up = g.up.xyz;
    let at = p + up * run.gaps.x;
    var o = vec2<f32>(0.0);
    let d = towards_box(e);
    let l = env_world(d);
    if (dot(l, up) > 0.0) {
        let b = bright(boxes_at(e, d)) * dot(l, up) / (PI * max(box_chance(e, d), 1e-20));
        if (b > 0.0) {
            o = o + b * vec2<f32>(bright(reaches(at, l, 0u).xyz), 1.0);
        }
    }
    let c = cosine_way(up);
    let b = bright(sky(e, env_dir(c)));
    return o + b * vec2<f32>(bright(reaches(at, c, 0u).xyz), 1.0);
}

// The backdrop where light that goes along `d` in the end comes from,
// and how much of it the surround takes over off the picture, in w.
fn backdrop(pixel_at: vec2<f32>, d: vec3<f32>, bent_light: bool) -> vec4<f32> {
    if (!bent_light) {
        return vec4<f32>(bg_at(pixel_at), 0.0);
    }
    if (sky_behind()) {
        // (the sky is there off the picture too)
        return vec4<f32>(sky_shown(d), 0.0);
    }
    var q = vec2<f32>(9.0);
    let ahead = -dot(d, g.cam_back.xyz);
    if (ahead > 0.05) {
        if (g.params.x > 0.5) {
            let own = pixel_at / g.params.zw * 2.0 - 1.0;
            let side = vec2<f32>(dot(d, g.cam_right.xyz), dot(d, g.cam_up.xyz)) / ahead / PARALLEL_VIEW;
            q = vec2<f32>(own.x, -own.y) / g.tile.xy + g.tile.zw + side;
        } else {
            let c = g.view_proj * vec4<f32>(d, 0.0);
            q = c.xy / max(c.w, 1e-6) / g.tile.xy + g.tile.zw;
        }
    }
    let here = (q - g.tile.zw) * g.tile.xy;
    let frag = (vec2<f32>(here.x, -here.y) * 0.5 + 0.5) * g.params.zw;
    return vec4<f32>(bg_at(frag), smoothstep(0.9, 1.3, max(abs(q.x), abs(q.y))));
}

struct Sum {
    light: vec3<f32>,
    shown: vec3<f32>,
    // how much the sample's light counts for beside the picture's own
    // colours
    lit: f32,
    ground: vec3<f32>,
    reached: vec2<f32>,
    cover: f32,
    // the share of the ground's backdrop on a see-through picture
    dark: f32,
};

// Follow one ray from the eye through `pixel_at` (pixels of the render).
fn follow(pixel_at: vec2<f32>) -> Sum {
    var s: Sum;
    let e = lights();
    var o = place_at(pixel_at, 0.0);
    var d = -g.cam_back.xyz;
    if (g.params.x < 0.5) {
        o = g.eye.xyz;
        // from the camera's own axes: a point near the eye would be too
        // coarse a number
        let q = vec2<f32>(pixel_at.x, g.params.w - pixel_at.y) / g.params.zw * 2.0 - 1.0;
        let whole = (q / g.tile.xy + g.tile.zw) * g.tile.xy * g.params.zw * 0.5 * run.pixel.x;
        d = normalize(d + g.cam_right.xyz * whole.x + g.cam_up.xyz * whole.y);
    }
    let white = has(RUN_WHITE);
    let gain = exp2(g.look.y);
    var t = vec3<f32>(1.0);
    // whether the eye still looks through to here
    var seen = true;
    // what the sample counts for: the choices between ways on up to the
    // point the eye no longer looks through
    var counts = 1.0;
    var picture = false;
    var bent_light = false;
    // the last scatter: a mirror's or a bend's, and its chance
    var sharp = true;
    var chance = 0.0;
    // through a clear body since the last matte surface
    var through = false;
    var inside = 0u;
    var outside = 0u;
    var at_wall = false;
    var way = 0.0;
    var on_the_ground = 0.0;
    var deep = 0u;
    // what stays of the backdrop beside the light a gas before it gives
    var beside = 1.0;
    for (var i = 0u; i < LONGEST; i = i + 1u) {
        let h = nearest(o, d, FAR, false, select(-1.0, way, seen));
        let hit = h.shape != SPHERE;
        // the gas up to there, or up to the floor
        if (has_gas()) {
            var reach = h.t;
            if (has(RUN_FLOOR)) {
                let c = dot(d, g.up.xyz);
                let f = dot(g.floor_at.xyz - o, g.up.xyz) / select(c, 1e-20, abs(c) < 1e-20);
                if (f > run.gaps.x && f < reach && distance(o + d * f, g.floor_at.xyz) < 0.8 * g.floor_at.w) {
                    reach = f;
                }
            }
            let q = through_gas(o, d, reach);
            s.light = s.light + t * q.given;
            if (seen) {
                beside = beside * gas_leaves(t * q.given * gain);
            }
            if (q.stopped) {
                if (inside != 0u) {
                    t = t * exp(-dye(inside - 1u) * q.t);
                }
                if (!white) {
                    t = t * q.here.sends / max(q.here.loses, 1e-20);
                }
                o = o + d * q.t;
                if (!white) {
                    s.light = s.light + t * gas_lit(e, q.here, o, d, inside);
                }
                let n = sent_on(d, q.here.ahead);
                d = n.xyz;
                chance = n.w;
                sharp = false;
                seen = false;
                through = false;
                at_wall = false;
                deep = deep + 1u;
                if (!goes_on(&t, deep)) {
                    break;
                }
                continue;
            }
        }
        // the floor and the ground, which are in no tree
        if (has(RUN_FLOOR)) {
            let up = g.up.xyz;
            let c = dot(d, up);
            let f = dot(g.floor_at.xyz - o, up) / c;
            if (abs(c) > 1e-6 && f > run.gaps.x && f < h.t) {
                let p = o + d * f;
                let r = length(p - g.floor_at.xyz) / max(g.floor_at.w, 1e-6);
                let fm = material_of(g.floor_material[0], g.floor_material[1], g.floor_material[2]);
                var a = (1.0 - smoothstep(0.6, 1.0, r)) * fm.opacity;
                if (seen) {
                    a = a * g.floor_color.w;
                }
                if (even(FADE) < a) {
                    // matte, in its own colour: what its material
                    // mirrors is drawn as the coat is
                    if (inside != 0u) {
                        t = t * exp(-dye(inside - 1u) * f);
                    }
                    var m: Met;
                    m.p = p;
                    m.face = select(up, -up, c > 0.0);
                    m.n = m.face;
                    m.color = select(g.floor_color.xyz, fm.base, fm.own);
                    if (white) {
                        m.color = vec3<f32>(1.0);
                    }
                    var y = floor_layers(m, -d, fm);
                    s.light = s.light + t * lit_directly(e, y, m, inside);
                    let n = onwards(y, m);
                    t = t * n.f;
                    chance = n.p;
                    sharp = n.p < 0.0;
                    o = m.p + m.face * run.gaps.x;
                    d = n.d;
                    seen = false;
                    through = false;
                    at_wall = true;
                    deep = deep + 1u;
                    if (!goes_on(&t, deep)) {
                        break;
                    }
                    continue;
                }
            }
        }
        if (!hit) {
            if (seen) {
                if (has(RUN_GROUND)) {
                    let up = g.up.xyz;
                    let c = dot(d, up);
                    let f = dot(g.ground.xyz - o, up) / c;
                    if (abs(c) > 1e-6 && f > 0.0) {
                        let p = o + d * f;
                        let r = length(p - g.ground.xyz) / max(g.ground.w, 1e-6);
                        on_the_ground = (1.0 - smoothstep(0.45, 1.0, r)) * g.shadow_texel.w;
                        if (on_the_ground > 0.0) {
                            s.reached = on_ground(e, p);
                        }
                    }
                }
                let b = backdrop(pixel_at, d, bent_light);
                let ed = env_dir(d);
                let own = 1.0 - b.w;
                if (white) {
                    s.light = s.light + t;
                    s.cover = 1.0;
                    return s;
                }
                s.light = s.light + t * b.w * (sky(e, ed) + boxes_at(e, ed));
                let keeps = max(t.r, max(t.g, t.b)) * own * beside;
                s.lit = counts - keeps;
                if (g.view_kind.x > 0.5) {
                    s.cover = counts - keeps;
                    s.dark = keeps * on_the_ground;
                } else {
                    s.cover = 1.0;
                    s.shown = s.shown + t * b.xyz * (own * (1.0 - on_the_ground));
                    s.ground = t * b.xyz * (own * on_the_ground);
                }
                return s;
            }
            let ed = env_dir(d);
            var boxes = boxes_at(e, ed);
            if (!sharp) {
                if (through) {
                    boxes = vec3<f32>(0.0);
                } else if (bright(boxes) > 0.0) {
                    boxes = boxes * chance / (chance + box_chance(e, ed));
                }
            }
            s.light = s.light + t * (sky(e, ed) + boxes);
            break;
        }
        let m = met_at(h, o, d, way);
        way = way + h.t;
        if (inside != 0u) {
            t = t * exp(-dye(inside - 1u) * h.t);
        }
        if (m.alpha < 0.999 && roll() >= m.alpha) {
            o = m.p - m.face * run.gaps.x;
            continue;
        }
        if (m.shown) {
            if (seen) {
                s.shown = s.shown + t * m.color;
                picture = true;
                s.lit = counts - max(t.r, max(t.g, t.b)) * beside;
            } else {
                s.light = s.light + t * m.color / gain;
            }
            break;
        }
        deep = deep + 1u;
        if (m.clear) {
            let mat = material_at(m.slot);
            let leaves = inside == m.slot + 1u;
            let gap = select(run.gaps.z, run.gaps.w, m.liquid);
            let from_wall = at_wall && max(-dot(m.face, d), 0.15) * h.t < gap;
            at_wall = false;
            through = true;
            bent_light = true;
            if (outside == m.slot + 1u) {
                // a body inside another ends with it round it
                outside = 0u;
                o = m.p - m.face * run.gaps.x;
                continue;
            }
            let here = select(1.0, max(material_at(max(inside, 1u) - 1u).index, 1.0), inside != 0u);
            var there = max(mat.index, 1.0);
            if (leaves) {
                there = select(1.0, max(material_at(max(outside, 1u) - 1u).index, 1.0), outside != 0u);
            }
            var wet = from_wall;
            if (leaves && !wet) {
                // nothing but a sliver to an opaque surface: it is wet
                let next = nearest(m.p - m.face * run.gaps.x, d, FAR, false, -1.0);
                if (next.shape != SPHERE && max(-dot(m.face, d), 0.15) * next.t < gap) {
                    let w = met_at(next, m.p, d, 0.0);
                    wet = !w.clear;
                }
            }
            var go = d;
            if (!wet) {
                var n = m.n;
                let a = mat.roughness * mat.roughness;
                if (a >= MIRROR) {
                    n = facet(m.n, -d, a);
                    let c = -dot(d, n);
                    if (c <= 1e-3) {
                        n = m.n;
                    }
                }
                let c = clamp(-dot(d, n), 1e-4, 1.0);
                let f = fresnel(c, here / there);
                let p = look_at_mirror(f, deep);
                if (even(CHOICE) < p) {
                    t = t * f / p;
                    counts = select(counts, counts * f / p, seen);
                    d = reflect(d, n);
                    if (dot(d, m.face) < 0.0) {
                        d = normalize(d - 2.0 * dot(d, m.face) * m.face);
                    }
                    if (!leaves) {
                        seen = false;
                    }
                    o = m.p + m.face * run.gaps.x;
                    if (deep > run.place.z) {
                        break;
                    }
                    continue;
                }
                t = t * (1.0 - f) / max(1.0 - p, 1e-6);
                counts = select(counts, counts * (1.0 - f) / max(1.0 - p, 1e-6), seen);
                go = refract(d, n, here / there);
                if (dot(go, m.face) > 0.0) {
                    go = normalize(go - 2.0 * dot(go, m.face) * m.face);
                }
            }
            if (leaves) {
                inside = outside;
                outside = 0u;
            } else {
                outside = inside;
                inside = m.slot + 1u;
            }
            d = go;
            o = m.p - m.face * run.gaps.x;
            if (deep > run.place.z) {
                break;
            }
            continue;
        }
        let y = layers_of(m, -d);
        s.light = s.light + t * lit_directly(e, y, m, inside);
        let n = onwards(y, m);
        t = t * n.f;
        chance = n.p;
        sharp = n.p < 0.0;
        o = m.p + m.face * run.gaps.x;
        d = n.d;
        seen = false;
        through = false;
        at_wall = true;
        if (!goes_on(&t, deep)) {
            break;
        }
    }
    s.cover = counts;
    if (!picture) {
        s.lit = counts;
    }
    return s;
}

fn floor_layers(m: Met, v: vec3<f32>, mat: Mat) -> Layers {
    var o: Layers;
    o.n = m.n;
    o.v = v;
    o.nv = clamp(dot(m.n, v), 1e-3, 1.0);
    let r = clamp(mat.roughness, 0.0, 1.0);
    o.a = r * r;
    let light = skinned(&o, m.color, mat.metallic, r);
    o.below = 1.0;
    let pf = max(light.r, max(light.g, light.b));
    let pm = max(o.matte.r, max(o.matte.g, o.matte.b));
    o.p_facet = pf / max(pf + pm, 1e-6);
    return o;
}

fn lit_directly(e: Lights, y: Layers, m: Met, inside: u32) -> vec3<f32> {
    if (has(RUN_WHITE)) {
        return vec3<f32>(0.0);
    }
    return from_boxes(e, y, m.p, m.face, inside);
}

struct Next {
    d: vec3<f32>,
    // the share of the light that goes on
    f: vec3<f32>,
    // how likely the direction was, below 0 for a mirror
    p: f32,
};

// The direction the path goes on in from an opaque surface.
fn onwards(y: Layers, m: Met) -> Next {
    var o: Next;
    let r = even(CHOICE);
    var mirror = false;
    if (r < y.p_coat + y.p_facet) {
        let coat = r < y.p_coat;
        let a = select(y.a, y.coat_a, coat);
        if (a < MIRROR) {
            mirror = true;
            o.d = reflect(-y.v, y.n);
            o.p = -1.0;
            if (coat) {
                o.f = y.coat * schlick(vec3<f32>(0.04), y.nv) / y.p_coat;
            } else {
                o.f = y.below * skin_at(y, y.nv) / y.p_facet;
            }
        } else {
            o.d = reflect(-y.v, facet(y.n, y.v, a));
        }
    } else {
        o.d = cosine_way(y.n);
    }
    if (!mirror) {
        let s = sent(y, o.d);
        o.p = s.p;
        o.f = s.f / max(s.p, 1e-12);
        if (s.p <= 0.0) {
            o.f = vec3<f32>(0.0);
        }
    }
    // blended normals may send light under the face: back up with it
    let c = dot(o.d, m.face);
    if (c < 1e-4) {
        o.d = normalize(o.d + (1e-3 - 2.0 * min(c, 0.0)) * m.face);
    }
    return o;
}

// End a path by chance after a few surfaces, the dimmer the sooner.
fn goes_on(t: ptr<function, vec3<f32>>, deep: u32) -> bool {
    let c = *t;
    let most = max(c.r, max(c.g, c.b));
    if (most <= 0.0 || deep > run.place.z) {
        return false;
    }
    if (deep > 3u) {
        let p = min(most, 0.98);
        if (roll() >= p) {
            return false;
        }
        *t = c / p;
    }
    return true;
}

@compute @workgroup_size(8, 8)
fn trace_pixels(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = run.block.zw;
    let at = vec2<u32>(id.x, id.y + run.part.x);
    if (at.x >= size.x || at.y >= min(size.y, run.part.x + run.part.y)) {
        return;
    }
    let px = at + run.block.xy;
    let whole = px + run.place.xy;
    dice = mix_bits(whole.x + mix_bits(whole.y + mix_bits(run.part.z)));
    // The samples lie in the cells of a grid over the pixel's tent of
    // two pixels, each anywhere in its own (Cook 1986, "Stochastic
    // sampling in computer graphics").
    let u = in_cell(run.part.z, vec2<f32>(roll(), roll()));
    let tent = select(vec2<f32>(1.0) - sqrt(max(2.0 - 2.0 * u, vec2<f32>(0.0))), sqrt(2.0 * u) - 1.0, u < vec2<f32>(0.5));
    fresh = 31u;
    start = mix_bits(whole.y + mix_bits(whole.x + 77u));
    let s = follow(vec2<f32>(px) + 0.5 + tent);
    let k = 4u * (at.y * size.x + at.x);
    var sum = array<vec4<f32>, 4>(
        vec4<f32>(s.light, 0.0),
        vec4<f32>(s.shown, s.lit),
        vec4<f32>(s.ground, s.reached.x),
        vec4<f32>(s.reached.y, s.cover, s.dark, 1.0),
    );
    for (var i = 0u; i < 4u; i = i + 1u) {
        let v = sum[i];
        // a broken face must not spoil its pixel
        if (all(abs(v) < vec4<f32>(1e20))) {
            sums[k + i] = sums[k + i] + v;
        }
    }
}
