// Shaded with edges (UI spec, Display). Colours arrive linear; the target
// is sRGB. Lighting is a key light near the eye, two-sided, so face orientation never
// darkens a face.
//
// Colour mode field: each face vertex carries the cell value and the node
// value of the field (relative to the surface's value origin); the
// fragment maps one of them through the colour table `lut` over the range
// in `g.field`. Banded colouring takes the band's middle colour; contour
// lines are drawn where the node value crosses one of `lines` even steps,
// anti-aliased by the screen-space rate of change of the value (fwidth),
// so they stay about `g.field_mode.z` pixels wide at any zoom.

struct Globals {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    to_eye: vec4<f32>,
    // x: 1 for orthographic, y: width of wide lines in pixels, zw: the
    // size of the picture in pixels
    params: vec4<f32>,
    bg_top: vec4<f32>,
    bg_bottom: vec4<f32>,
    // x lo, y hi, z bands, w contour lines (0: none)
    field: vec4<f32>,
    // x mode (0 off, 1 flat, 2 smooth, 3 banded), y line mix, z line width
    // in pixels
    field_mode: vec4<f32>,
    contour: vec4<f32>,
    selection: vec4<f32>,
    // The clip planes of a preview (the window's clip drag), relative to
    // the surface's origin: xyz the normal, w the offset; a point p is cut
    // away where dot(n, p) + w > 0. clip_count.x of them are in use.
    clip_planes: array<vec4<f32>, 8>,
    clip_count: vec4<f32>,
    // x the opacity of the geometry's faces (1 unless see-through)
    alpha: vec4<f32>,
    // What each preview plane cuts: 1 the geometries, 2 the results, 3
    // both (four planes to a vector)
    clip_kinds: array<vec4<f32>, 2>,
    // The cutouts (murmel_engine::cutout), four vectors each: xyz the
    // centre, w the shape (1 box, 2 sphere, 3 cylinder) + 4 inverted + 8
    // cuts the geometries + 16 cuts the results; then the axes u, v and w
    // with the half sizes along them in w. cutout_count.x in use.
    cutouts: array<vec4<f32>, 32>,
    cutout_count: vec4<f32>,
    // The tile of a larger picture: xy its scale, zw its centre in the
    // whole picture's device coordinates; (1, 1, 0, 0) for all of it.
    tile: vec4<f32>,
    // The blocking's depth cues: x the background share of a hidden
    // edge, y the depth fade, z the dash of hidden edges in pixels (0
    // solid), w the halo in pixels on each side.
    blocks: vec4<f32>,
    // x, y the distances from the eye of the blocking's nearest and
    // farthest points, z how far a halo lies behind its edge.
    blocks_depth: vec4<f32>,
};

// The kind of what is drawn, as the planes' and cutouts' kinds count
// it: 1 a geometry, 2 a result.
const GEOMETRY: u32 = 1u;
const RESULT: u32 = 2u;

// Whether a preview plane that cuts `kind` cuts the point away.
fn cut_away(p: vec3<f32>, kind: u32) -> bool {
    let n = u32(g.clip_count.x);
    for (var i = 0u; i < n; i = i + 1u) {
        let c = g.clip_planes[i];
        let cuts = u32(g.clip_kinds[i / 4u][i % 4u]);
        if ((cuts & kind) != 0u && dot(c.xyz, p) + c.w > 0.0) {
            return true;
        }
    }
    return false;
}

// Whether a cutout that cuts `kind` takes the point away: it lies
// inside the shape (outside when inverted). An open cut: what the shape
// holds is dropped, with no cap.
fn cut_out(p: vec3<f32>, kind: u32) -> bool {
    let n = min(u32(g.cutout_count.x), 8u);
    for (var i = 0u; i < n; i = i + 1u) {
        let a = g.cutouts[4u * i];
        let flags = u32(a.w + 0.5);
        if ((flags >> 3u) & kind) == 0u {
            continue;
        }
        let u = g.cutouts[4u * i + 1u];
        let v = g.cutouts[4u * i + 2u];
        let w = g.cutouts[4u * i + 3u];
        let d = p - a.xyz;
        var inside = false;
        switch (flags & 3u) {
            case 2u: {
                inside = dot(d, d) <= u.w * u.w;
            }
            case 3u: {
                let along = dot(d, w.xyz);
                let across = dot(d, d) - along * along;
                inside = abs(along) <= w.w && across <= u.w * u.w;
            }
            default: {
                inside = abs(dot(d, u.xyz)) <= u.w
                    && abs(dot(d, v.xyz)) <= v.w
                    && abs(dot(d, w.xyz)) <= w.w;
            }
        }
        if (inside != ((flags & 4u) != 0u)) {
            return true;
        }
    }
    return false;
}

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var lut: texture_2d<f32>;
@group(0) @binding(2) var lut_sampler: sampler;

// The preview of a slice dragged in the window (murmel_engine's
// slice_preview): the field on a regular grid, per grid cell the cell
// value (x) and the value the cell's gradient predicts at the grid
// cell's centre (y), relative to the value origin; x above 1e38 outside
// the mesh, below -1e38 for a cell without a value.
struct SliceGrid {
    // xyz where grid cell (0, 0, 0) starts, relative to the surface's
    // origin; w 1 when the planes are coloured from the grid
    lo: vec4<f32>,
    side: vec4<f32>,
    // xyz the grid cells along each axis; w the clip planes in use
    dims: vec4<f32>,
    // The clip planes that cut the slices, as clip_planes.
    clips: array<vec4<f32>, 8>,
};

@group(0) @binding(3) var grid: texture_3d<f32>;
@group(0) @binding(4) var<uniform> sg: SliceGrid;

// The preview of an iso-surface whose value changed (murmel_engine's
// slice_preview::IsoDraw): its field on the grid as a share of the way
// from the grid's smallest to its largest value (x) and 1 inside the
// mesh (y), mixed between grid cells by the sampler.
struct IsoGrid {
    // xyz where the grid starts, relative to the surface's origin; w the
    // value, as the grid holds values
    lo: vec4<f32>,
    // xyz the grid's size; w 1 when coloured by the field shown (from
    // `grid`)
    size: vec4<f32>,
    // xyz the grid cells along each axis; w the clip planes in use
    dims: vec4<f32>,
    // rgb the surface's colour; w the selection mix
    color: vec4<f32>,
    // xyz the unit vector from the target to the eye (the rays of an
    // orthographic view)
    view: vec4<f32>,
    clips: array<vec4<f32>, 8>,
};

@group(0) @binding(5) var iso_grid: texture_3d<f32>;
@group(0) @binding(6) var<uniform> ig: IsoGrid;

struct FaceIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    // x cell value, y node value, z selection mix, w 1 with a value plus
    // twice the transparency in 255ths (a result's opacity, 0 when
    // opaque: murmel-render's face_pieces)
    @location(3) value: vec4<f32>,
};

struct FaceOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) value: vec4<f32>,
    // 1 for the thin layer of a clip drag (drawn as instance 1), which
    // the preview planes do not cut: it is built at their place.
    @location(4) @interpolate(flat) uncut: u32,
    // How opaque the face is: the geometry's (instances 0 and 1) or its
    // result's (the extras, instance 2).
    @location(5) @interpolate(flat) alpha: f32,
    // GEOMETRY or RESULT: the mesh's faces and the added geometries' (+
    // 512 in the values' w) are geometry.
    @location(6) @interpolate(flat) kind: u32,
};

@vertex
fn vs_face(v: FaceIn, @builtin(instance_index) inst: u32) -> FaceOut {
    var o: FaceOut;
    o.uncut = select(0u, 1u, inst == 1u);
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    o.world = v.pos;
    o.normal = v.normal;
    o.color = v.color;
    let geo = v.value.w >= 511.5;
    let vw = select(v.value.w, v.value.w - 512.0, geo);
    let q = floor(vw * 0.5);
    o.value = vec4<f32>(v.value.xyz, select(0.0, 1.0, vw - 2.0 * q > 0.5));
    o.alpha = select(g.alpha.x, 1.0 - q / 255.0, inst == 2u);
    o.kind = select(RESULT, GEOMETRY, inst != 2u || geo);
    return o;
}

// The opaque faces; see-through ones are left to fs_face_oit.
@fragment
fn fs_face(f: FaceOut) -> @location(0) vec4<f32> {
    let c = face_rgb(f);
    if (f.alpha < 0.999) {
        discard;
    }
    return vec4<f32>(c, 1.0);
}

// Weighted blended order-independent transparency (McGuire and Bavoil,
// JCGT 2013): each see-through face adds its colour, weighted by its
// opacity and nearness, to `accum` and multiplies `reveal` by its
// transparency; oit.wgsl then puts their mean over the opaque picture.
struct OitOut {
    @location(0) accum: vec4<f32>,
    @location(1) reveal: vec4<f32>,
};

@fragment
fn fs_face_oit(f: FaceOut) -> OitOut {
    let c = face_rgb(f);
    if (f.alpha >= 0.999) {
        discard;
    }
    let a = f.alpha;
    // The weight of the paper's equation 10 on the depth buffer's z,
    // which needs no scene scale.
    let z = f.clip.z;
    let w = clamp(a * max(1e-2, 3e3 * pow(1.0 - z, 3.0)), 1e-2, 3e3);
    var o: OitOut;
    o.accum = vec4<f32>(c * a, a) * w;
    o.reveal = vec4<f32>(a, 0.0, 0.0, 0.0);
    return o;
}

// The lit colour of a face, cut away by the preview planes.
fn face_rgb(f: FaceOut) -> vec3<f32> {
    // to_eye carries the key light direction (from the eye, a little above
    // and to the left), the same for both projections.
    let l = g.to_eye.xyz;
    let d = abs(dot(normalize(f.normal), l));
    let shade = 0.32 + 0.68 * d;
    // The node value in steps of the contour lines; its rate of change on
    // screen is taken here, before any branch, as derivatives need.
    let span = max(g.field.y - g.field.x, 1e-30);
    let tn = (f.value.y - g.field.x) / span;
    let lines = g.field.w;
    let x = tn * (lines + 1.0);
    let w = fwidth(x);
    if (f.uncut == 0u && cut_away(f.world, f.kind)) {
        discard;
    }
    if (cut_out(f.world, f.kind)) {
        discard;
    }
    var color = f.color;
    if (g.field_mode.x > 0.5 && f.value.w > 0.5) {
        color = field_color(f.value.x, tn, x, w, f.value.z);
    }
    return color * shade;
}

// The colour of a field value: the cell value `cell` (colour mode flat)
// or the node value in steps of the range `tn` (smooth and banded), with
// the contour lines (`x` the node value in steps of the lines, `w` its
// rate of change on screen) and `sel` of the selection colour mixed in.
fn field_color(cell: f32, tn: f32, x: f32, w: f32, sel: f32) -> vec3<f32> {
    let span = max(g.field.y - g.field.x, 1e-30);
    let lines = g.field.w;
    var t = tn;
    if (g.field_mode.x < 1.5) {
        t = (cell - g.field.x) / span;
    }
    t = clamp(t, 0.0, 1.0);
    if (g.field_mode.x > 2.5) {
        let n = max(g.field.z, 1.0);
        t = (min(floor(t * n), n - 1.0) + 0.5) / n;
    }
    let u = (t * 255.0 + 0.5) / 256.0;
    var c = textureSampleLevel(lut, lut_sampler, vec2<f32>(u, 0.5), 0.0).rgb;
    c = mix(c, g.selection.xyz, sel);
    if (lines > 0.5) {
        let k = round(x);
        let px = abs(x - k) / max(w, 1e-6);
        let half = 0.5 * g.field_mode.z;
        let a = 1.0 - smoothstep(half - 0.5, half + 0.5, px);
        if (k >= 1.0 && k <= lines) {
            c = mix(c, g.contour.xyz, a * g.field_mode.y);
        }
    }
    return c;
}

fn grid_at(i: vec3<i32>) -> vec2<f32> {
    return textureLoad(grid, i, 0).xy;
}

// The field shown at `p` from its grid: x the cell value of the grid
// cell `p` is in (colour mode flat), y the values between cells and nodes
// mixed between the eight nearest grid cell centres (smooth and banded),
// z 1 inside the mesh, w 1 with a value.
fn slice_value(p: vec3<f32>) -> vec4<f32> {
    let dims = max(vec3<i32>(sg.dims.xyz), vec3<i32>(1));
    let top = dims - vec3<i32>(1);
    let q = (p - sg.lo.xyz) / max(sg.side.xyz, vec3<f32>(1e-30));
    let here = grid_at(clamp(vec3<i32>(floor(q)), vec3<i32>(0), top));
    let t0 = q - vec3<f32>(0.5);
    let b = vec3<i32>(floor(t0));
    let fr = t0 - floor(t0);
    var sum = 0.0;
    var wsum = 0.0;
    for (var k = 0; k < 8; k = k + 1) {
        let o = vec3<i32>(k & 1, (k >> 1u) & 1, (k >> 2u) & 1);
        let t = grid_at(clamp(b + o, vec3<i32>(0), top));
        let wk = select(1.0 - fr.x, fr.x, o.x == 1)
            * select(1.0 - fr.y, fr.y, o.y == 1)
            * select(1.0 - fr.z, fr.z, o.z == 1);
        if (abs(t.x) < 1e38) {
            sum = sum + wk * t.y;
            wsum = wsum + wk;
        }
    }
    var v = here.y;
    if (wsum > 1e-6) {
        v = sum / wsum;
    }
    let inside = all(q >= vec3<f32>(0.0)) && all(q < vec3<f32>(dims)) && here.x < 1e38;
    return vec4<f32>(
        here.x,
        v,
        select(0.0, 1.0, inside),
        select(0.0, 1.0, here.x > -1e38),
    );
}

// A plane of a slice being dragged, coloured from the field's grid: the
// cell value of the grid cell the fragment is in (colour mode flat), or
// the predicted values mixed between the eight nearest grid cell centres
// (smooth and banded); nothing outside the mesh. Without the grid, the
// slice's own colour.
@fragment
fn fs_slice(f: FaceOut) -> @location(0) vec4<f32> {
    let l = g.to_eye.xyz;
    let d = abs(dot(normalize(f.normal), l));
    let shade = 0.32 + 0.68 * d;
    let sv = slice_value(f.world);
    let span = max(g.field.y - g.field.x, 1e-30);
    let tn = (sv.y - g.field.x) / span;
    let x = tn * (g.field.w + 1.0);
    let w = fwidth(x);
    let colored = sg.lo.w > 0.5;
    if (colored && sv.z < 0.5) {
        discard;
    }
    if (clipped(f.world, sg.clips, u32(sg.dims.w)) || cut_out(f.world, RESULT)) {
        discard;
    }
    var color = f.color;
    if (colored && g.field_mode.x > 0.5 && sv.w > 0.5) {
        color = field_color(sv.x, tn, x, w, f.value.z);
    }
    return vec4<f32>(color * shade, 1.0);
}

// Whether one of the first `n` of `planes` cuts `p` away.
fn clipped(p: vec3<f32>, planes: array<vec4<f32>, 8>, n: u32) -> bool {
    for (var i = 0u; i < min(n, 8u); i = i + 1u) {
        let c = planes[i];
        if (dot(c.xyz, p) + c.w > 0.0) {
            return true;
        }
    }
    return false;
}

struct BoxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

// The back faces of the grid's box, where the rays of the iso preview
// leave it.
@vertex
fn vs_box(@location(0) pos: vec3<f32>) -> BoxOut {
    var o: BoxOut;
    o.clip = g.view_proj * vec4<f32>(pos, 1.0);
    o.world = pos;
    return o;
}

struct IsoFrag {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn iso_at(p: vec3<f32>) -> vec2<f32> {
    let uvw = (p - ig.lo.xyz) / max(ig.size.xyz, vec3<f32>(1e-30));
    return textureSampleLevel(iso_grid, lut_sampler, uvw, 0.0).xy;
}

// The iso-surface preview: the ray from the eye through the fragment
// marched through the grid in steps of half a grid cell; where the value
// crosses the level between two samples inside the mesh (and not cut
// away), the crossing found between them, shaded by the grid's gradient
// there and put at its depth.
@fragment
fn fs_iso(f: BoxOut) -> IsoFrag {
    var o: vec3<f32>;
    var d: vec3<f32>;
    let size = max(ig.size.xyz, vec3<f32>(1e-30));
    if (g.params.x > 0.5) {
        d = -ig.view.xyz;
        o = f.world - d * 4.0 * length(size);
    } else {
        o = g.eye.xyz;
        d = normalize(f.world - o);
    }
    let big = vec3<f32>(1e30);
    let inv = select(1.0 / d, big, abs(d) < vec3<f32>(1e-12));
    let ta = (ig.lo.xyz - o) * inv;
    let tb = (ig.lo.xyz + size - o) * inv;
    let lo = min(ta, tb);
    let hi = max(ta, tb);
    let t_in = max(max(max(lo.x, lo.y), lo.z), 0.0);
    let t_out = min(min(hi.x, hi.y), hi.z);
    let cell = size / max(ig.dims.xyz, vec3<f32>(1.0));
    let step = 0.5 * min(min(cell.x, cell.y), cell.z);
    let n = min(u32(ceil(max(t_out - t_in, 0.0) / step)), 4096u);
    let level = ig.lo.w;
    var prev = iso_at(o + d * t_in);
    var pt = t_in;
    var hit = -1.0;
    for (var i = 1u; i <= n; i = i + 1u) {
        let t = min(t_in + f32(i) * step, t_out);
        let s = iso_at(o + d * t);
        if (prev.y > 0.5 && s.y > 0.5) {
            let a = prev.x - level;
            let b = s.x - level;
            if ((a <= 0.0) != (b <= 0.0)) {
                let th = pt + (t - pt) * a / (a - b);
                let at = o + d * th;
                if (!clipped(at, ig.clips, u32(ig.dims.w)) && !cut_out(at, RESULT)) {
                    hit = th;
                    break;
                }
            }
        }
        prev = s;
        pt = t;
    }
    if (hit < 0.0) {
        discard;
    }
    let p = o + d * hit;
    // The gradient over a grid cell and a half each way, so the shading
    // follows the surface and not the steps of the half floats.
    let ex = vec3<f32>(1.5 * cell.x, 0.0, 0.0);
    let ey = vec3<f32>(0.0, 1.5 * cell.y, 0.0);
    let ez = vec3<f32>(0.0, 0.0, 1.5 * cell.z);
    let grad = vec3<f32>(
        (iso_at(p + ex).x - iso_at(p - ex).x) / cell.x,
        (iso_at(p + ey).x - iso_at(p - ey).x) / cell.y,
        (iso_at(p + ez).x - iso_at(p - ez).x) / cell.z,
    );
    var nrm = -d;
    if (length(grad) > 1e-20) {
        nrm = normalize(grad);
    }
    let shade = 0.32 + 0.68 * abs(dot(nrm, g.to_eye.xyz));
    var color = ig.color.rgb;
    if (ig.size.w > 0.5 && g.field_mode.x > 0.5) {
        let sv = slice_value(p);
        if (sv.z > 0.5 && sv.w > 0.5) {
            let span = max(g.field.y - g.field.x, 1e-30);
            let tn = (sv.y - g.field.x) / span;
            color = field_color(sv.x, tn, tn * (g.field.w + 1.0), 1e-6, ig.color.w);
        }
    }
    var out: IsoFrag;
    out.color = vec4<f32>(color * shade, 1.0);
    let c = g.view_proj * vec4<f32>(p, 1.0);
    out.depth = clamp(c.z / c.w, 0.0, 1.0);
    return out;
}

struct LineIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
};

struct LineOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
    // 1 for the thin layer's edges (instance 1; see FaceOut.uncut).
    @location(2) @interpolate(flat) uncut: u32,
    // GEOMETRY or RESULT (a result's line comes with its red as
    // -(1 + red): murmel-render's line_pieces).
    @location(3) @interpolate(flat) kind: u32,
};

// A line vertex's colour and kind from its encoded colour.
fn line_color(c: vec3<f32>) -> vec4<f32> {
    if (c.r < -0.5) {
        return vec4<f32>(-c.r - 1.0, c.g, c.b, f32(RESULT));
    }
    return vec4<f32>(c, f32(GEOMETRY));
}

@vertex
fn vs_line(v: LineIn, @builtin(instance_index) inst: u32) -> LineOut {
    var o: LineOut;
    o.uncut = inst;
    o.clip = g.view_proj * vec4<f32>(v.pos, 1.0);
    let c = line_color(v.color);
    o.color = c.rgb;
    o.kind = u32(c.w);
    o.world = v.pos;
    return o;
}

// Lines wider than a pixel (exported pictures at a scale): each segment
// is an instance of six vertices, a quad around the segment on screen,
// `params.y` pixels wide and extended by half the width past both ends so
// joints close. The segment is first cut at the near plane (z = 0 in clip
// space) so a line through the camera still widens correctly.
struct WideIn {
    @location(0) p0: vec3<f32>,
    @location(1) c0: vec3<f32>,
    @location(2) p1: vec3<f32>,
    @location(3) c1: vec3<f32>,
};

@vertex
fn vs_wide(v: WideIn, @builtin(vertex_index) i: u32) -> LineOut {
    return widened(v, i, g.params.y);
}

// The thick lines (kept feature lines): `g.field_mode.w` pixels wide,
// whatever the width of the other lines.
@vertex
fn vs_thick(v: WideIn, @builtin(vertex_index) i: u32) -> LineOut {
    return widened(v, i, g.field_mode.w);
}

fn widened(v: WideIn, i: u32, width: f32) -> LineOut {
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    var a = g.view_proj * vec4<f32>(v.p0, 1.0);
    var b = g.view_proj * vec4<f32>(v.p1, 1.0);
    var o: LineOut;
    o.uncut = 0u;
    let c0 = line_color(v.c0);
    o.color = c0.rgb;
    o.kind = u32(c0.w);
    o.world = v.p0;
    if (a.z < 0.0 && b.z < 0.0) {
        // Wholly behind the camera: a degenerate triangle.
        o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    if (a.z < 0.0) {
        a = mix(a, b, a.z / (a.z - b.z));
    } else if (b.z < 0.0) {
        b = mix(b, a, b.z / (b.z - a.z));
    }
    let half_size = 0.5 * g.params.zw;
    let sa = a.xy / a.w * half_size;
    let sb = b.xy / b.w * half_size;
    let d0 = sb - sa;
    let len = length(d0);
    var d = vec2<f32>(1.0, 0.0);
    if (len > 1e-6) {
        d = d0 / len;
    }
    let n = vec2<f32>(-d.y, d.x);
    let half_width = 0.5 * width;
    let end = ends[i];
    var c = a;
    if (end > 0.5) {
        c = b;
        o.color = line_color(v.c1).rgb;
        o.world = v.p1;
    }
    let off = (n * sides[i] + d * (end * 2.0 - 1.0)) * half_width / half_size;
    o.clip = vec4<f32>(c.xy + off * c.w, c.z, c.w);
    return o;
}

@fragment
fn fs_line(f: LineOut) -> @location(0) vec4<f32> {
    if ((f.uncut == 0u && cut_away(f.world, f.kind)) || cut_out(f.world, f.kind)) {
        discard;
    }
    return vec4<f32>(f.color, 1.0);
}

struct BgOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) t: f32,
};

// One triangle that covers the viewport; t runs 0 at the top to 1 at the
// bottom, or along the gradient's direction turned clockwise by its angle
// (bg_top.w its sine, bg_bottom.w its cosine), scaled so the corners it
// points from and to take 0 and 1.
@vertex
fn vs_bg(@builtin(vertex_index) i: u32) -> BgOut {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    let s = g.bg_top.w;
    let c = g.bg_bottom.w;
    var o: BgOut;
    o.clip = vec4<f32>(x, y, 1.0, 1.0);
    // The gradient runs over the whole picture, not the tile.
    let xf = x / g.tile.x + g.tile.z;
    let yf = y / g.tile.y + g.tile.w;
    o.t = 0.5 + 0.5 * (xf * s - yf * c) / max(abs(s) + abs(c), 1e-6);
    return o;
}

@fragment
fn fs_bg(f: BgOut) -> @location(0) vec4<f32> {
    return vec4<f32>(mix(g.bg_top.xyz, g.bg_bottom.xyz, clamp(f.t, 0.0, 1.0)), 1.0);
}

// The background's colour at the pixel `frag` (its gradient as fs_bg
// draws it), for halos and for edges that fade into it.
fn bg_at(frag: vec2<f32>) -> vec3<f32> {
    let x = frag.x / max(g.params.z, 1.0) * 2.0 - 1.0;
    let y = 1.0 - frag.y / max(g.params.w, 1.0) * 2.0;
    let s = g.bg_top.w;
    let c = g.bg_bottom.w;
    let xf = x / g.tile.x + g.tile.z;
    let yf = y / g.tile.y + g.tile.w;
    let t = 0.5 + 0.5 * (xf * s - yf * c) / max(abs(s) + abs(c), 1e-6);
    return mix(g.bg_top.xyz, g.bg_bottom.xyz, clamp(t, 0.0, 1.0));
}

// The blocking of the Blocking editor: each segment an instance of six
// vertices as the wide lines are (c1 carries x the width in pixels, y
// the flags: 1 selected, 2 a corner mark, 4 x the mark's shape (0 a
// square, 1 a dot, 2 a diamond, 3 a triangle: free, on the wall, on a
// line, on a fixed point), 16 a hollow mark (a corner in no block)).
struct BlockOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) @interpolate(flat) flags: u32,
    // The segment's direction on screen (dashes run along it).
    @location(3) @interpolate(flat) dir: vec2<f32>,
    // A mark's centre on screen (pixels, y down) and its half size.
    @location(4) @interpolate(flat) centre: vec2<f32>,
    @location(5) @interpolate(flat) half: f32,
};

fn block_vertex(v: WideIn, i: u32, extra_px: f32, push: f32) -> BlockOut {
    var ends = array<f32, 6>(0.0, 1.0, 1.0, 0.0, 1.0, 0.0);
    var sides = array<f32, 6>(-1.0, -1.0, 1.0, -1.0, 1.0, 1.0);
    var o: BlockOut;
    o.flags = u32(v.c1.y + 0.5);
    o.color = v.c0;
    var p0 = v.p0;
    var p1 = v.p1;
    if (push > 0.0) {
        // A halo lies a little farther from the eye than its edge.
        p0 = p0 + normalize(p0 - g.eye.xyz) * push;
        p1 = p1 + normalize(p1 - g.eye.xyz) * push;
    }
    var a = g.view_proj * vec4<f32>(p0, 1.0);
    var b = g.view_proj * vec4<f32>(p1, 1.0);
    if (a.z < 0.0 && b.z < 0.0) {
        o.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    if (a.z < 0.0) {
        a = mix(a, b, a.z / (a.z - b.z));
    } else if (b.z < 0.0) {
        b = mix(b, a, b.z / (b.z - a.z));
    }
    let half_size = 0.5 * g.params.zw;
    let sa = a.xy / a.w * half_size;
    let sb = b.xy / b.w * half_size;
    let d0 = sb - sa;
    let len = length(d0);
    var d = vec2<f32>(1.0, 0.0);
    if (len > 1e-6) {
        d = d0 / len;
    }
    // y down on screen, as the fragment's position counts
    o.dir = vec2<f32>(d.x, -d.y);
    let n = vec2<f32>(-d.y, d.x);
    var width = v.c1.x;
    if ((o.flags & 2u) != 0u) {
        // Corner marks shrink with the distance from the eye (BE-52),
        // to 60 % at the blocking's farthest point.
        let dist = length(v.p0 - g.eye.xyz);
        let span = max(g.blocks_depth.y - g.blocks_depth.x, 1e-9);
        let k = clamp((dist - g.blocks_depth.x) / span, 0.0, 1.0);
        width = width * (1.0 - 0.4 * k);
    }
    let half_width = 0.5 * (width * g.params.y + 2.0 * extra_px);
    o.centre = vec2<f32>(sa.x + half_size.x, half_size.y - sa.y);
    o.half = half_width;
    let end = ends[i];
    var c = a;
    o.world = v.p0;
    if (end > 0.5) {
        c = b;
        o.world = v.p1;
    }
    let off = (n * sides[i] + d * (end * 2.0 - 1.0)) * half_width / half_size;
    o.clip = vec4<f32>(c.xy + off * c.w, c.z, c.w);
    return o;
}

@vertex
fn vs_block(v: WideIn, @builtin(vertex_index) i: u32) -> BlockOut {
    return block_vertex(v, i, 0.0, 0.0);
}

@vertex
fn vs_block_halo(v: WideIn, @builtin(vertex_index) i: u32) -> BlockOut {
    return block_vertex(v, i, g.blocks.w, g.blocks_depth.z);
}

// The colour faded towards the background with the distance from the
// eye (depth cueing), between the blocking's nearest and farthest points.
fn block_faded(c: vec3<f32>, f: BlockOut) -> vec3<f32> {
    let d = length(f.world - g.eye.xyz);
    let span = max(g.blocks_depth.y - g.blocks_depth.x, 1e-9);
    let k = clamp((d - g.blocks_depth.x) / span, 0.0, 1.0);
    return mix(c, bg_at(f.clip.xy), g.blocks.y * k);
}

// How a corner mark covers its fragment: a shade (1 at the centre,
// darker towards the rim, BE-52), or below zero outside the mark's
// shape or inside a hollow mark. `solid` ignores the hollow (the halo).
// Each shape's gauge (Minkowski) function: 1 on its outline.
fn mark_cover(f: BlockOut, solid: bool) -> f32 {
    if ((f.flags & 2u) == 0u) {
        return 1.0;
    }
    let q = (f.clip.xy - f.centre) / max(f.half, 1e-3);
    let shape = (f.flags >> 2u) & 3u;
    var d = max(abs(q.x), abs(q.y));
    if (shape == 1u) {
        d = length(q);
    } else if (shape == 2u) {
        d = abs(q.x) + abs(q.y);
    } else if (shape == 3u) {
        // apex up at (0, -1), base at y = 0.8 from x = -1 to 1
        d = max(q.y / 0.8, 1.8 * abs(q.x) - q.y);
    }
    if (d > 1.0) {
        return -1.0;
    }
    if (!solid && (f.flags & 16u) != 0u) {
        // hollow: a rim of 45 % of the half size, not shaded
        if (d < 0.55) {
            return -1.0;
        }
        return 1.0;
    }
    return 1.0 - 0.35 * d * d;
}

// The edges in front of the wall.
@fragment
fn fs_block_front(f: BlockOut) -> @location(0) vec4<f32> {
    let cover = mark_cover(f, false);
    if (cover < 0.0) {
        discard;
    }
    return vec4<f32>(block_faded(f.color * cover, f), 1.0);
}

// The edges behind the wall: dimmed towards the background and dashed;
// a corner mark is dimmed, not dashed.
@fragment
fn fs_block_hidden(f: BlockOut) -> @location(0) vec4<f32> {
    let dash = g.blocks.z;
    if (dash > 0.0 && (f.flags & 2u) == 0u) {
        let t = dot(f.clip.xy, f.dir) / dash;
        if (fract(0.5 * t) > 0.5) {
            discard;
        }
    }
    let cover = mark_cover(f, false);
    if (cover < 0.0) {
        discard;
    }
    let c = mix(f.color * cover, bg_at(f.clip.xy), g.blocks.x);
    return vec4<f32>(block_faded(c, f), 1.0);
}

// The halo: the background's colour about each edge in front, a little
// behind it, so an edge in front breaks those behind it.
@fragment
fn fs_block_halo(f: BlockOut) -> @location(0) vec4<f32> {
    if (mark_cover(f, true) < 0.0) {
        discard;
    }
    return vec4<f32>(bg_at(f.clip.xy), 1.0);
}

// The selection over everything, neither dimmed nor faded.
@fragment
fn fs_block_selected(f: BlockOut) -> @location(0) vec4<f32> {
    let cover = mark_cover(f, false);
    if ((f.flags & 1u) == 0u || cover < 0.0) {
        discard;
    }
    return vec4<f32>(f.color * cover, 1.0);
}

// The wall's depth alone: what the see-through pass would draw of the
// geometry, cut as it is cut.
@fragment
fn fs_wall_depth(f: FaceOut) -> @location(0) vec4<f32> {
    if (f.kind == RESULT || (f.uncut == 0u && cut_away(f.world, f.kind)) || cut_out(f.world, f.kind)) {
        discard;
    }
    return vec4<f32>(0.0);
}
