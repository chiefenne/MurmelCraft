// The porous structure's preview (murmel_engine::porous; plan "Porous
// structures in a housing", stage 2, PS-36 to PS-39). This file follows
// mesh.wgsl and the WGSL that KoflCraft's crate mesh-porous generates
// for the zone shown (`porous_raw`, `struct Porous`, `porous_solid`), so
// the field drawn is the one KoflCraft meshes.
//
// The back faces of the box shown are drawn; each fragment's ray is
// carried into the lattice frame, cut to the box, and sphere traced
// through the solid field (Hart 1996, "Sphere tracing: a geometric
// method for the antialiased ray tracing of implicit surfaces"): steps of
// 0.6 of the field's value, which is close to the distance to the walls
// (the TPMS forms are normalised by their gradient, Taubin 1994; the
// honeycomb's is an exact distance), at most a tenth of the cell there
// (which a grading changes along the ray, so it is asked for again now
// and then), so thin walls are not jumped over. Where "in the walls" changes
// between two steps, eight bisections find the wall. A clip plane or a
// cutout that cuts geometries takes its side out of the walls, so the cut
// shows the wall's section; the box closes the walls where it cuts them.
// Shading is the iso preview's under the head light and the walls'
// material otherwise (look.wgsl), with ambient occlusion from five field
// samples along the normal (Evans 2006, "Fast approximations for global
// illumination on dynamic scenes", SIGGRAPH course notes).
//
// The field and its box are in the structure file's units, the scene in
// the viewer's: `pv.scale.x` file units are one unit of the scene. In a
// housing (stage 4) the box holds the housing, and a ray crosses what is
// empty by the distance to the nearest wall (`porous_free`).

struct PorousView {
    // xyz the box's low corner in the lattice frame, w the form (0 sheet
    // or honeycomb, 1 network, 2 surface: an open surface, no walls)
    lo: vec4<f32>,
    // xyz the high corner, w how many of `clips` are in use
    hi: vec4<f32>,
    // rgb the walls' linear colour
    color: vec4<f32>,
    clips: array<vec4<f32>, 8>,
    // the walls' material, as a slot of g.materials (look.wgsl)
    material: array<vec4<f32>, 2>,
    // file units in a unit of the scene, 1 in a housing
    scale: vec4<f32>,
};

@group(1) @binding(0) var<uniform> pz: Porous;
@group(1) @binding(1) var<uniform> pv: PorousView;

fn porous_local(p: vec3<f32>) -> vec3<f32> {
    let d = p - pz.origin.xyz;
    return vec3<f32>(dot(pz.ax.xyz, d), dot(pz.ay.xyz, d), dot(pz.az.xyz, d));
}

fn porous_cut(at: vec3<f32>) -> bool {
    let p = at / pv.scale.x;
    return clipped(p, pv.clips, u32(pv.hi.w)) || cut_out(p, GEOMETRY);
}

// Whether `p` lies in the walls drawn: in the solid, inside the box and
// not cut away. The surface form has no walls: its sign alone.
fn porous_in(p: vec3<f32>, s: f32) -> bool {
    if (u32(pv.lo.w + 0.5) == 2u) {
        return s < 0.0;
    }
    return s < 0.0 && !porous_cut(p);
}

// The cell at `p`: the shortest one, and of cells that go round an axis
// not less than a quarter of the shortest that counts.
fn porous_period(p: vec3<f32>) -> f32 {
    return max(porous_shortest(p, pz), 0.25 * pz.pitch.z);
}

fn porous_grad(p: vec3<f32>, h: f32) -> vec3<f32> {
    let ex = vec3<f32>(h, 0.0, 0.0);
    let ey = vec3<f32>(0.0, h, 0.0);
    let ez = vec3<f32>(0.0, 0.0, h);
    return vec3<f32>(
        porous_solid(p + ex, pz) - porous_solid(p - ex, pz),
        porous_solid(p + ey, pz) - porous_solid(p - ey, pz),
        porous_solid(p + ez, pz) - porous_solid(p - ez, pz),
    );
}

@fragment
fn fs_porous(f: BoxOut) -> IsoFrag {
    let size = max(pv.hi.xyz - pv.lo.xyz, vec3<f32>(1e-30));
    var o: vec3<f32>;
    var d: vec3<f32>;
    if (g.params.x > 0.5) {
        d = -normalize(g.to_eye.xyz);
        o = f.world - d * 4.0 * length(size) / pv.scale.x;
    } else {
        o = g.eye.xyz;
        d = normalize(f.world - o);
    }
    o = o * pv.scale.x;
    // The ray in the lattice frame: the box is axis-aligned there.
    let ol = porous_local(o);
    let dl = vec3<f32>(dot(pz.ax.xyz, d), dot(pz.ay.xyz, d), dot(pz.az.xyz, d));
    let big = vec3<f32>(1e30);
    let inv = select(1.0 / dl, big, abs(dl) < vec3<f32>(1e-12));
    let ta = (pv.lo.xyz - ol) * inv;
    let tb = (pv.hi.xyz - ol) * inv;
    let lo = min(ta, tb);
    let hi = max(ta, tb);
    let t_in = max(max(max(lo.x, lo.y), lo.z), 0.0);
    let t_out = min(min(hi.x, hi.y), hi.z);
    if (t_out <= t_in) {
        discard;
    }
    var max_step = 0.1 * porous_period(o + d * t_in);
    let housed = pv.scale.y > 0.5;
    let min_step = 2e-4 * pz.pitch.z;
    let open = u32(pv.lo.w + 0.5) == 2u;
    var t = t_in;
    var s = porous_solid(o + d * t, pz);
    // What the ray starts in; a change of it is a hit.
    var start = porous_in(o + d * t, s);
    var hit = -1.0;
    if (start && !open) {
        // In the walls where the ray enters the box: the box's cap.
        hit = t_in;
    } else {
        for (var i = 0u; i < 2048u; i = i + 1u) {
            if (i % 4u == 3u) {
                max_step = 0.1 * porous_period(o + d * t);
            }
            var step = clamp(0.6 * abs(s), min_step, max_step);
            // Clear of every wall the field is no distance, but how far
            // the walls are is known.
            if (housed && s > 0.0) {
                step = max(step, 0.9 * porous_free(o + d * t));
            }
            let tn = min(t + step, t_out);
            let sn = porous_solid(o + d * tn, pz);
            let now = porous_in(o + d * tn, sn);
            if (now != start) {
                var a = t;
                var b = tn;
                for (var k = 0u; k < 8u; k = k + 1u) {
                    let m = 0.5 * (a + b);
                    let pm = o + d * m;
                    if (porous_in(pm, porous_solid(pm, pz)) != start) {
                        b = m;
                    } else {
                        a = m;
                    }
                }
                // An open surface where it is cut away: march on.
                if (!open || !porous_cut(o + d * b)) {
                    hit = b;
                    break;
                }
                start = now;
            }
            if (tn >= t_out) {
                break;
            }
            t = tn;
            s = sn;
        }
    }
    if (hit < 0.0) {
        discard;
    }
    let p = o + d * hit;
    let period = porous_period(p);
    let h = 0.02 * period;
    let sp = porous_solid(p, pz);
    var nrm = -d;
    // On the wall the field's gradient; on a cap (the box, a clip plane,
    // a cutout) the ray's own direction, so a cap faces the eye.
    if (abs(sp) < 0.05 * period || open) {
        let gr = porous_grad(p, h);
        if (length(gr) > 1e-20) {
            nrm = normalize(gr);
        }
    }
    let shade = 0.32 + 0.68 * abs(dot(nrm, g.to_eye.xyz));
    // Ambient occlusion: how much nearer the walls are than the distance
    // walked out along the normal, on the fluid's side.
    let side = select(1.0, -1.0, dot(nrm, d) > 0.0);
    var occ = 0.0;
    var w = 0.5;
    for (var k = 1u; k <= 5u; k = k + 1u) {
        let dist = f32(k) * 0.04 * period;
        let q = p + side * nrm * dist;
        let sq = abs(porous_solid(q, pz));
        occ = occ + w * max(dist - sq, 0.0) / dist;
        w = w * 0.5;
    }
    let ao = clamp(1.0 - 0.9 * occ, 0.45, 1.0);
    var m: Mat;
    let ma = pv.material[0];
    let mb = pv.material[1];
    m.own = ma.x >= 0.0;
    m.base = max(ma.xyz, vec3<f32>(0.0));
    m.metallic = ma.w;
    m.roughness = mb.x;
    m.clearcoat = mb.y;
    m.clearcoat_roughness = mb.z;
    m.opacity = 1.0;
    let base = select(pv.color.rgb, m.base, m.own);
    var out: IsoFrag;
    if (look_physical()) {
        out.color = vec4<f32>(shade_pbr(base, m, nrm, p / pv.scale.x, ao, porous_sun(p, side * nrm, period)), 1.0);
    } else {
        out.color = vec4<f32>(base * shade * ao, 1.0);
    }
    let c = g.view_proj * vec4<f32>(p / pv.scale.x, 1.0);
    out.depth = clamp(c.z / c.w, 0.0, 1.0);
    return out;
}

// How much of the sun reaches `p` (on the fluid's side `n`) past the
// structure's own walls: a march towards the sun through the field to
// the box's edge, softened by how near the walls pass (Quilez's soft
// shadows of distance fields, 2010); 1 without the sun's shadows. The
// structure casts no shadow on the mesh: it is not in the shadow maps.
fn porous_sun(p: vec3<f32>, n: vec3<f32>, period: f32) -> f32 {
    if (g.shadow.x < 0.5) {
        return 1.0;
    }
    let l = g.sun.xyz;
    let o = p + n * (0.03 * period);
    let ol = porous_local(o);
    let dl = vec3<f32>(dot(pz.ax.xyz, l), dot(pz.ay.xyz, l), dot(pz.az.xyz, l));
    let big = vec3<f32>(1e30);
    let inv = select(1.0 / dl, big, abs(dl) < vec3<f32>(1e-12));
    let ta = (pv.lo.xyz - ol) * inv;
    let tb = (pv.hi.xyz - ol) * inv;
    let t_out = min(min(max(ta.x, tb.x), max(ta.y, tb.y)), max(ta.z, tb.z));
    let start = porous_in(o, porous_solid(o, pz));
    var t = 0.02 * period;
    var lit = 1.0;
    let k = 1.0 / max(4.0 * g.sun.w, 0.02);
    for (var i = 0u; i < 96u; i = i + 1u) {
        if (t >= t_out) {
            break;
        }
        let q = o + l * t;
        let sq = porous_solid(q, pz);
        if (porous_in(q, sq) != start) {
            return 0.0;
        }
        lit = min(lit, k * abs(sq) / t);
        t = t + clamp(0.6 * abs(sq), 2e-3 * period, 0.1 * period);
    }
    return clamp(lit, 0.0, 1.0);
}
