// Clear bodies: water, oil, glass (murmel_engine::look::Material's
// index of refraction; docs/liquid.md). This file follows mesh.wgsl and
// look.wgsl.
//
// Light is bent where it enters a body and again where it leaves, both
// found in the picture: after Wyman 2005, "An approximate image-space
// approach for interactive refraction" (SIGGRAPH), and Oliveira and
// Brauwers 2007, "Real-time refraction through deformable objects"
// (I3D), which step the bent ray against the depth of the back faces;
// what lies beyond is found as in Wyman 2005, "Interactive image-space
// refraction of nearby geometry" (GRAPHITE). A layer is a surface light
// goes in by and the one behind it, where it comes out. Those of the
// nearest body are the nearest faces wound either way, by two ordinary
// depth tests: the nearer one is the way in, so a file that winds its
// faces the other way round is drawn as well. The bodies behind it are
// taken from the farthest on, each pass keeping the farthest face before
// the last one (Mammen 1989, "Transparency and antialiasing algorithms
// implemented with the virtual pixel maps technique", IEEE Computer
// Graphics and Applications 9 (4)). Keep it so, and never take them from
// the nearest on: docs/liquid.md, Patents.
//
// The steps (refract.rs): the opaque depth copied to one sample; the
// nearest layer; the others, from the farthest; the layers' pictures, in
// that order and the nearest last, each over the one before; then the
// nearest layer once more on the real faces with all samples, so
// outlines are as smooth as any other.
//
// The physics: Snell's law, Fresnel's equations for light without
// polarization, and Beer and Lambert's law for the colour, with total
// reflection inside. Light that leaves the picture, and what a surface
// mirrors, is the lit surround (look.wgsl). Not drawn: light gathered
// by a body onto others (caustics), and a second reflection inside.

// Faces are kept behind the first and before the others, where there is
// a last one (its face is not 0).
@group(2) @binding(0) var behind_near: texture_depth_2d;
@group(2) @binding(1) var layer_solid: texture_depth_2d;
@group(2) @binding(2) var last_depth: texture_depth_2d;
@group(2) @binding(3) var last_face: texture_2d<u32>;

// The layer shaded: where light goes in and comes out, as depth and
// packed normal and slot (pack_face).
@group(3) @binding(0) var front_depth: texture_depth_2d;
@group(3) @binding(1) var front_face: texture_2d<u32>;
@group(3) @binding(2) var back_depth: texture_depth_2d;
@group(3) @binding(3) var back_face: texture_2d<u32>;
// Where the next body begins, and the opaque surfaces.
@group(3) @binding(4) var next_depth: texture_depth_2d;
@group(3) @binding(5) var solid_depth: texture_depth_2d;
// The picture of everything behind this layer, and of everything.
@group(3) @binding(6) var behind: texture_2d<f32>;
@group(3) @binding(7) var whole: texture_2d<f32>;
// The farthest see-through face before the opaque ones, 0 without any.
@group(3) @binding(8) var veil_depth: texture_depth_2d;

// Steps to where the light comes out, to what lies beyond, and halvings
// of the last of those.
const OUT_STEPS: u32 = 10u;
// How far each step to the back goes of the way it finds: less than all
// of it, so that it settles where the back is steep.
const PULL: f32 = 0.8;
const FAR_STEPS: u32 = 64u;
const HALVINGS: u32 = 6u;
// The tangent of half the angle of view a parallel projection is taken
// to have, for light that misses everything.
const PARALLEL_VIEW: f32 = 0.4;

// A face in 32 bits: its unit normal turned to the eye on an octahedron
// (Cigolle et al. 2014, "A survey of efficient representations for
// independent unit vectors"), twelve bits each way, one more than its
// material's slot, and whether it is wound to face the eye.
fn pack_face(n: vec3<f32>, slot: u32, facing: bool) -> u32 {
    var p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if (n.z < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
        p = (vec2<f32>(1.0) - abs(p.yx)) * s;
    }
    let q = vec2<u32>(round(clamp(p * 0.5 + 0.5, vec2<f32>(0.0), vec2<f32>(1.0)) * 4095.0));
    return q.x | (q.y << 12u) | ((slot + 1u) << 24u) | select(0u, 1u << 31u, facing);
}

fn face_normal(f: u32) -> vec3<f32> {
    let q = vec2<f32>(f32(f & 4095u), f32((f >> 12u) & 4095u));
    let p = q / 4095.0 * 2.0 - 1.0;
    var n = vec3<f32>(p, 1.0 - abs(p.x) - abs(p.y));
    if (n.z < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
        n = vec3<f32>((vec2<f32>(1.0) - abs(n.yx)) * s, n.z);
    }
    return normalize(n);
}

// Whether a face is a clear body's: not with the head light, not
// coloured by a field, not see-through by an opacity of its own.
fn is_clear(f: FaceOut) -> bool {
    return clear_slot(f.slot) && f.alpha >= 0.999
        && !(g.field_mode.x > 0.5 && f.value.w > 0.5);
}

@vertex
fn vs_clear(v: FaceIn, @builtin(instance_index) inst: u32) -> FaceOut {
    var o: FaceOut;
    if (inst == 3u) {
        o = rider_out(v);
    } else {
        o = face_out(v, inst);
    }
    if (!is_clear(o)) {
        // to a point: nothing is drawn of it
        o.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return o;
}

// Keep a fragment only behind the nearest body, before the opaque and
// before the last face kept.
fn between(at: vec4<f32>) {
    let p = vec2<i32>(at.xy);
    let b = min(p, vec2<i32>(textureDimensions(behind_near)) - 1);
    let l = min(p, vec2<i32>(textureDimensions(last_depth)) - 1);
    if (at.z <= textureLoad(behind_near, b, 0) || at.z >= textureLoad(layer_solid, p, 0)
        || textureLoad(last_face, l, 0).x == 0u || at.z >= textureLoad(last_depth, l, 0)) {
        discard;
    }
}

fn cut_face(f: FaceOut) -> bool {
    return (f.uncut == 0u && cut_away(f.world, f.kind)) || cut_out(f.world, f.kind);
}

@fragment
fn fs_layer(f: FaceOut, @builtin(front_facing) facing: bool) -> @location(0) u32 {
    let n = seen_normal(f.normal, dpdx(f.world), dpdy(f.world), f.world);
    if (cut_face(f)) {
        discard;
    }
    between(f.clip);
    return pack_face(n, f.slot, facing);
}

@fragment
fn fs_clear_depth(f: FaceOut) {
    if (cut_face(f)) {
        discard;
    }
}

// The see-through faces, whose farthest light beyond a body meets.
@vertex
fn vs_veil(v: FaceIn, @builtin(instance_index) inst: u32) -> FaceOut {
    var o: FaceOut;
    if (inst == 3u) {
        o = rider_out(v);
    } else {
        o = face_out(v, inst);
    }
    if (o.alpha >= 0.999) {
        o.clip = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return o;
}

@fragment
fn fs_veil(f: FaceOut) {
    if (cut_face(f) || f.clip.z >= textureLoad(layer_solid, vec2<i32>(f.clip.xy), 0)) {
        discard;
    }
}

// The nearest layer on its faces, every sample of an outline its own.
@fragment
fn fs_clear(f: FaceOut) -> @location(0) vec4<f32> {
    let n = seen_normal(f.normal, dpdx(f.world), dpdy(f.world), f.world);
    if (cut_face(f)) {
        discard;
    }
    let c = bent(f.world, n, f.slot, vec2<i32>(f.clip.xy), true);
    return vec4<f32>(mix(c.rgb, g.selection.xyz, 0.5 * f.value.z), max(c.a, 0.5 * f.value.z));
}

@vertex
fn vs_all(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

// A layer over the picture behind it.
@fragment
fn fs_over(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let f = textureLoad(front_face, p, 0).x;
    if (f == 0u) {
        return textureLoad(behind, p, 0);
    }
    let w = place(p, textureLoad(front_depth, p, 0));
    return bent(w, face_normal(f), ((f >> 24u) & 127u) - 1u, p, false);
}

// The picture of everything, under the nearest layer's own faces.
@fragment
fn fs_under(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(behind, vec2<i32>(at.xy), 0);
}

// Where the pixel `p` at depth `z` lies in the model.
fn place(p: vec2<i32>, z: f32) -> vec3<f32> {
    return place_at(vec2<f32>(p) + 0.5, z);
}

fn place_at(p: vec2<f32>, z: f32) -> vec3<f32> {
    let q = p / g.params.zw * 2.0 - 1.0;
    let w = g.view_inverse * vec4<f32>(q.x, -q.y, z, 1.0);
    return w.xyz / w.w;
}

// Where a point falls: pixels and depth.
fn pixel(p: vec3<f32>) -> vec3<f32> {
    let c = g.view_proj * vec4<f32>(p, 1.0);
    let q = c.xyz / c.w;
    return vec3<f32>((vec2<f32>(q.x, -q.y) * 0.5 + 0.5) * g.params.zw, q.z);
}

fn inside_picture(q: vec2<f32>) -> bool {
    return all(q >= vec2<f32>(0.0)) && all(q < g.params.zw);
}

// How much of the light a surface between two clear media throws back:
// `c` the cosine of the angle it comes in by, `k` the index on this side
// over the one beyond; 1 where it cannot get out.
fn fresnel(c: f32, k: f32) -> f32 {
    let s2 = k * k * (1.0 - c * c);
    if (s2 >= 1.0) {
        return 1.0;
    }
    let t = sqrt(1.0 - s2);
    let a = (k * c - t) / (k * c + t);
    let b = (c - k * t) / (c + k * t);
    return 0.5 * (a * a + b * b);
}

// The lit surround along `d` in the model, as the screen shows it.
fn surround_seen(d: vec3<f32>, alpha: f32) -> vec3<f32> {
    return tone_neutral(env_radiance(lights(), env_dir(d), alpha, 1.0, 1.0) * exp2(g.look.y));
}

struct Beyond {
    color: vec4<f32>,
    // how far what was found lies, below 0 without
    dist: f32,
};

// What a ray from `p` along `d` meets: what the picture shows there, its
// background, or the surround where the ray leaves the picture.
fn beyond(p: vec3<f32>, d: vec3<f32>, from_pixel: vec2<i32>, near: bool) -> Beyond {
    let fwd = -g.cam_back.xyz;
    let z0 = pixel(p).z;
    let reach = 4.0 * max(g.shadow.w, 1e-6);
    let size = vec2<i32>(g.params.zw);
    var o: Beyond;
    o.dist = -1.0;
    var prev = 0.0;
    var prev_z = z0;
    var prev_hit = 1.0;
    for (var i = 1u; i <= FAR_STEPS; i = i + 1u) {
        let u = f32(i) / f32(FAR_STEPS);
        let s = reach * u * u;
        let q = pixel(p + d * s);
        if (!inside_picture(q.xy) || q.z <= 0.0) {
            break;
        }
        let hit = behind_at(vec2<i32>(q.xy), z0, near).x;
        // The ray goes through what is drawn at one of the step's ends
        // when that lies between their depths; one behind it already
        // passed it by.
        let met = crossed(hit, prev_z, q.z) || crossed(prev_hit, prev_z, q.z);
        var a = prev;
        var b = s;
        var za = prev_z;
        var zb = q.z;
        prev = s;
        prev_z = q.z;
        prev_hit = hit;
        if (!met) {
            continue;
        }
        for (var j = 0u; j < HALVINGS; j = j + 1u) {
            let m = 0.5 * (a + b);
            let r = pixel(p + d * m);
            let h = behind_at(vec2<i32>(r.xy), z0, near).x;
            if (h < 1.0 && r.z >= h) {
                b = m;
                zb = r.z;
            } else {
                a = m;
                za = r.z;
            }
        }
        let r = pixel(p + d * b);
        let at = clamp(vec2<i32>(r.xy), vec2<i32>(0), size - 1);
        let h = behind_at(at, z0, near);
        // a gap it went through, not what is round it
        let slack = zb - za + steep(at, h.x, z0, near);
        if (h.x < za - slack || h.x > zb + slack || h.x >= 1.0) {
            continue;
        }
        let t = dot(place(at, h.x) - p, fwd) / max(dot(d, fwd), 1e-4);
        if (abs(t - b) < 2.0 * (b - a)) {
            b = t;
        }
        let e = pixel(p + d * b).xy / g.params.zw;
        o.dist = b;
        if (h.y > 0.5) {
            o.color = textureSampleLevel(whole, lut_sampler, e, 0.0);
        } else {
            o.color = textureSampleLevel(behind, lut_sampler, e, 0.0);
        }
        return o;
    }
    // Nothing: the background where the ray goes, in the whole picture's
    // coordinates.
    var q = vec2<f32>(9.0);
    let ahead = dot(d, fwd);
    if (ahead > 0.05) {
        if (g.params.x > 0.5) {
            let own = (vec2<f32>(from_pixel) + 0.5) / g.params.zw * 2.0 - 1.0;
            let side = vec2<f32>(dot(d, g.cam_right.xyz), dot(d, g.cam_up.xyz)) / ahead / PARALLEL_VIEW;
            q = vec2<f32>(own.x, -own.y) / g.tile.xy + g.tile.zw + side;
        } else {
            let c = g.view_proj * vec4<f32>(d, 0.0);
            q = c.xy / max(c.w, 1e-6) / g.tile.xy + g.tile.zw;
        }
    }
    let here = (q - g.tile.zw) * g.tile.xy;
    let frag = (vec2<f32>(here.x, -here.y) * 0.5 + 0.5) * g.params.zw;
    var back = vec4<f32>(bg_at(frag), 1.0);
    if (sky_behind()) {
        // (the sky is there off the picture too)
        back = vec4<f32>(sky_shown(d), 1.0);
    }
    if (g.view_kind.x > 0.5) {
        back = vec4<f32>(0.0);
    }
    if (g.shadow.z > 0.5 && inside_picture(frag)) {
        // with the ground's shadow on it, a pixel away from any outline,
        // whose colour is not the background's alone
        var clear = true;
        for (var i = 0; i < 9; i = i + 1) {
            let at = clamp(vec2<i32>(frag) + vec2<i32>(i % 3, i / 3) - 1, vec2<i32>(0), size - 1);
            clear = clear && behind_at(at, 0.0, false).x >= 1.0;
        }
        if (clear) {
            back = textureLoad(behind, vec2<i32>(frag), 0);
        }
    }
    let out = smoothstep(0.9, 1.3, max(abs(q.x), abs(q.y)));
    o.color = mix(back, vec4<f32>(surround_seen(d, 0.02), 1.0), out);
    return o;
}

// How much the depth of what is drawn changes over a pixel at `at`,
// where it is `h`: on the side it goes on, not across an outline.
fn steep(at: vec2<i32>, h: f32, z0: f32, near: bool) -> f32 {
    let last = vec2<i32>(g.params.zw) - 1;
    var s = 0.0;
    for (var k = 0; k < 2; k = k + 1) {
        let d = vec2<i32>(1 - k, k);
        let a = abs(h - behind_at(max(at - d, vec2<i32>(0)), z0, near).x);
        let b = abs(h - behind_at(min(at + d, last), z0, near).x);
        s = s + min(a, b);
    }
    return s;
}

// Whether something drawn at depth `h` lies between two depths of a ray.
fn crossed(h: f32, a: f32, b: f32) -> bool {
    return h < 1.0 && h >= a && h <= b;
}

// The depth of the back at `q` (pixels), blended from the four pixels
// round it that belong to the surface of the nearest, which a plane is
// exactly; 1 without any. `front` is the depth of the way in.
fn back_at(q: vec2<f32>, front: f32) -> f32 {
    let own = textureLoad(back_depth, vec2<i32>(q), 0);
    if (own >= 1.0) {
        return 1.0;
    }
    let c = q - 0.5;
    let base = vec2<i32>(floor(c));
    let w = c - floor(c);
    let last = vec2<i32>(g.params.zw) - 1;
    let slack = 0.3 * abs(own - front) + 1e-7;
    var z = 0.0;
    var all = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let k = vec2<i32>(i & 1, i >> 1u);
        let b = textureLoad(back_depth, clamp(base + k, vec2<i32>(0), last), 0);
        let s = mix(vec2<f32>(1.0) - w, w, vec2<f32>(k));
        if (abs(b - own) < slack) {
            z = z + s.x * s.y * b;
            all = all + s.x * s.y;
        }
    }
    return z / max(all, 1e-6);
}

// The normal of the back where a ray comes out at `q` (pixels), blended
// from the four pixels round it that have one of the same surface.
fn back_normal(q: vec2<f32>, at: vec2<i32>) -> vec3<f32> {
    let own = face_normal(textureLoad(back_face, at, 0).x);
    let c = q - 0.5;
    let base = vec2<i32>(floor(c));
    let w = c - floor(c);
    let last = vec2<i32>(g.params.zw) - 1;
    var n = vec3<f32>(0.0);
    for (var i = 0; i < 4; i = i + 1) {
        let k = vec2<i32>(i & 1, i >> 1u);
        let f = textureLoad(back_face, clamp(base + k, vec2<i32>(0), last), 0).x;
        if (f == 0u) {
            continue;
        }
        let m = face_normal(f);
        let s = mix(vec2<f32>(1.0) - w, w, vec2<f32>(k));
        if (dot(m, own) > 0.9) {
            n = n + s.x * s.y * m;
        }
    }
    if (dot(n, n) < 1e-6) {
        return own;
    }
    return normalize(n);
}

// The depth of what lies behind this layer at a pixel (x), and whether
// it is another body of the nearest layer, which `whole` shows (y 1).
fn behind_at(at: vec2<i32>, z0: f32, near: bool) -> vec2<f32> {
    if (near) {
        let f = textureLoad(front_depth, at, 0);
        if (f > z0 && f < 1.0) {
            return vec2<f32>(f, 1.0);
        }
    }
    var h = min(textureLoad(next_depth, at, 0), textureLoad(solid_depth, at, 0));
    let veil = textureLoad(veil_depth, at, 0);
    if (veil > z0 && veil < h) {
        h = veil;
    }
    return vec2<f32>(h, 0.0);
}

// Whether a body wets what it stands on or in: nothing but a sliver
// lies between where the light comes out at `q` (pixels), at depth `z`
// on a surface of normal `n`, and the opaque behind. A liquid touches
// its wall where the computation leaves half a cell or particle.
fn wets(q: vec2<i32>, z: f32, n: vec3<f32>, slot: u32) -> bool {
    let h = textureLoad(solid_depth, q, 0);
    if (h >= 1.0) {
        return false;
    }
    let a = place(q, z);
    let b = place(q, h);
    let gap = length(b - a) * abs(dot(n, to_viewer(a)));
    return gap < max(2e-3 * g.shadow.w, select(0.0, g.view_kind.y, slot == PARTICLE_SLOT));
}

// The light a clear body of material `slot` sends to the eye from
// `world` on its surface, whose normal `n` faces the eye.
fn bent(world: vec3<f32>, n: vec3<f32>, slot: u32, at: vec2<i32>, near: bool) -> vec4<f32> {
    let m = material_at(slot);
    let index = max(m.index, 1.0);
    let d = -to_viewer(world);
    let fwd = -g.cam_back.xyz;
    let ci = clamp(-dot(d, n), 1e-4, 1.0);
    let back1 = fresnel(ci, 1.0 / index);
    let rough = clamp(m.roughness, 0.02, 1.0);
    let mirrored = surround_seen(reflect(d, n), rough * rough);
    let t = refract(d, n, 1.0 / index);
    var tint = vec3<f32>(0.0);
    if (m.own) {
        tint = -log(max(m.base, vec3<f32>(1e-3))) * m.tint;
    }

    let ahead = max(dot(t, fwd), 1e-3);
    let z = dot(world, fwd);
    var through: vec4<f32>;
    var inner = vec3<f32>(0.0);
    var back2 = 0.0;
    var path = 0.0;
    let zb = textureLoad(back_depth, at, 0);
    var b: Beyond;
    b.dist = -1.0;
    if (zb >= 1.0 || wets(at, zb, face_normal(textureLoad(back_face, at, 0).x), slot)) {
        // No way out was drawn: a body open at the bottom of its tank,
        // or a single sheet. Or it wets what lies there, so that no air
        // is between to bend the light. The light is inside all the way,
        // below the body's own faces farther off.
        b = beyond(world, t, at, false);
        if (zb >= 1.0 && b.dist < 0.0 && near) {
            b = beyond(world, t, at, true);
        }
    }
    if (zb >= 1.0 || b.dist >= 0.0) {
        through = b.color;
        path = max(b.dist, 0.0);
    } else {
        // Where the bent ray meets the back: from the length along the
        // view, each step takes the depth of the back at the pixel the
        // ray has come to.
        path = max((dot(place(at, zb), fwd) - z) / ahead, 0.0);
        var out_at = at;
        let front = pixel(world).z;
        for (var i = 0u; i < OUT_STEPS; i = i + 1u) {
            let q = pixel(world + t * path);
            var l = -1.0;
            if (inside_picture(q.xy)) {
                var e = back_at(q.xy, front);
                if (e >= 1.0 && textureLoad(front_face, vec2<i32>(q.xy), 0).x != 0u) {
                    // the body goes on into the opaque there
                    e = textureLoad(solid_depth, vec2<i32>(q.xy), 0);
                }
                if (e < 1.0) {
                    l = (dot(place_at(q.xy, e), fwd) - z) / ahead;
                }
            }
            if (l <= 0.0) {
                path = 0.7 * path;
                continue;
            }
            path = mix(path, l, PULL);
            out_at = vec2<i32>(q.xy);
        }
        let e = textureLoad(back_depth, out_at, 0);
        if (e >= 1.0 || wets(out_at, e, face_normal(textureLoad(back_face, out_at, 0).x), slot)) {
            b = beyond(world, t, at, false);
        }
        // the normal there, along the light
        var n2 = -back_normal(pixel(world + t * path).xy, out_at);
        var co = dot(t, n2);
        if (co < 0.02) {
            n2 = normalize(n2 + t * (0.02 - co));
            co = dot(t, n2);
        }
        back2 = fresnel(min(co, 1.0), index);
        if (b.dist >= 0.0) {
            through = b.color;
            path = b.dist;
            back2 = 0.0;
        } else if (back2 < 1.0) {
            let away = refract(t, -n2, index);
            through = beyond(world + t * path, away, at, near).color;
        }
        inner = surround_seen(reflect(t, n2), 0.05);
    }
    let kept = exp(-tint * path);
    let rest = (1.0 - back1) * kept;
    let rgb = back1 * mirrored + rest * ((1.0 - back2) * through.rgb + back2 * inner);
    let open = (1.0 - back1) * (1.0 - back2) * max(kept.r, max(kept.g, kept.b)) * (1.0 - through.a);
    return vec4<f32>(rgb, 1.0 - open);
}
