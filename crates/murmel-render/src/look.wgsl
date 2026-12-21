// Render settings (murmel_engine::look; the maintainer's cards of
// 2026-12-21). This file follows mesh.wgsl: the globals carry the light
// (g.look), the camera's axes and the material table.
//
// Surfaces are shaded physically, metal and roughness (Burley 2012,
// "Physically-based shading at Disney"; Karis 2013, "Real shading in
// Unreal Engine 4"): a Lambert part of the colour a dielectric keeps,
// and a specular part whose reflectance at normal incidence is 0.04 for
// a dielectric and the colour for a metal. The light is a lit surround,
// the environment: a gradient of sky and floor with soft boxes. Its
// light reflected is the split sum of Karis 2013, the pre-filtered
// radiance times the integral of the BRDF over the hemisphere, the latter
// by Karis's analytic fit ("Physically based shading on mobile", 2014).
// The surround is analytic, so it is pre-filtered in closed form: each
// box's edge softens over an angle that grows with the GGX lobe's width
// (alpha, the roughness squared), and the gradient blends to its mean.
// A clear coat adds a second, dielectric lobe and takes its share of the
// light from the layers below. Exposure scales the light in stops, and
// Khronos's PBR Neutral tone mapping (2024) brings it to the screen while
// keeping base colours as they are where they are not bright.
//
// The head light (environment 0) keeps the flat look: the caller shades
// as before. Results coloured by a field never come here (card 5).

struct Mat {
    base: vec3<f32>,
    own: bool,
    metallic: f32,
    roughness: f32,
    clearcoat: f32,
    clearcoat_roughness: f32,
    opacity: f32,
};

fn material_at(slot: u32) -> Mat {
    let k = min(slot, 15u);
    let a = g.materials[2u * k];
    let b = g.materials[2u * k + 1u];
    var m: Mat;
    m.own = a.x >= 0.0;
    m.base = max(a.xyz, vec3<f32>(0.0));
    m.metallic = a.w;
    m.roughness = b.x;
    m.clearcoat = b.y;
    m.clearcoat_roughness = b.z;
    m.opacity = b.w;
    return m;
}

fn look_physical() -> bool {
    return g.look.x > 0.5;
}

// The unit vector from `world` to the eye.
fn to_viewer(world: vec3<f32>) -> vec3<f32> {
    if (g.params.x > 0.5) {
        return g.cam_back.xyz;
    }
    return normalize(g.eye.xyz - world);
}

// A world direction in the environment's frame: x right, y up, z
// towards the viewer. Lights that follow the view keep their place on
// screen; else the model's +Z is up and its -Y faces the viewer.
fn env_dir(d: vec3<f32>) -> vec3<f32> {
    if (g.look.z > 0.5) {
        return vec3<f32>(dot(d, g.cam_right.xyz), dot(d, g.cam_up.xyz), dot(d, g.cam_back.xyz));
    }
    return vec3<f32>(d.x, d.z, -d.y);
}

// A soft box: centre direction `c` (in the environment's frame, unit),
// half sizes `h` in radians, radiance `l`. How much of its light a
// direction `d` sees with its edge softened over `soft` radians.
fn box_at(d: vec3<f32>, c: vec3<f32>, h: vec2<f32>, soft: f32) -> f32 {
    let w = dot(d, c);
    if (w <= -0.2) {
        return 0.0;
    }
    // the box's own axes: x level, y up its face
    var ex = cross(vec3<f32>(0.0, 1.0, 0.0), c);
    if (length(ex) < 1e-4) {
        ex = vec3<f32>(1.0, 0.0, 0.0);
    }
    ex = normalize(ex);
    let ey = cross(c, ex);
    let u = abs(atan2(dot(d, ex), w));
    let v = abs(atan2(dot(d, ey), w));
    let s = max(soft, 1e-3);
    let ku = 1.0 - smoothstep(h.x - s, h.x + s, u);
    let kv = 1.0 - smoothstep(h.y - s, h.y + s, v);
    // a box wider than its softening keeps its peak; a blur wider than
    // the box spreads the same light thinner
    let spread = (h.x * h.y) / max((max(h.x, s)) * (max(h.y, s)), 1e-6);
    return ku * kv * spread;
}

// The environment's lights: up to four boxes, each centre (xyz) with
// its radiance (w) and half sizes; `n` how many.
struct Lights {
    c: array<vec4<f32>, 4>,
    h: array<vec2<f32>, 4>,
    n: u32,
    // the surround: sky at the top, at the horizon, the floor
    top: vec3<f32>,
    horizon: vec3<f32>,
    floor: vec3<f32>,
};

fn lights() -> Lights {
    var o: Lights;
    let env = u32(g.look.x + 0.5);
    if (env == 2u) {
        // soft box: one large box above and in front, a small fill, a
        // light surround
        o.c[0] = vec4<f32>(normalize(vec3<f32>(0.0, 1.0, 0.35)), 3.2);
        o.h[0] = vec2<f32>(0.62, 0.5);
        o.c[1] = vec4<f32>(normalize(vec3<f32>(-0.3, 0.15, 1.0)), 1.0);
        o.h[1] = vec2<f32>(0.3, 0.25);
        o.n = 2u;
        o.top = vec3<f32>(0.42, 0.42, 0.43);
        o.horizon = vec3<f32>(0.34, 0.34, 0.35);
        o.floor = vec3<f32>(0.16, 0.16, 0.16);
    } else if (env == 3u) {
        // outdoor: the sun and a blue sky over a warm ground
        o.c[0] = vec4<f32>(normalize(vec3<f32>(-0.45, 0.75, 0.5)), 650.0);
        o.h[0] = vec2<f32>(0.03, 0.03);
        o.n = 1u;
        o.top = vec3<f32>(0.13, 0.24, 0.50);
        o.horizon = vec3<f32>(0.50, 0.55, 0.62);
        o.floor = vec3<f32>(0.17, 0.145, 0.11);
    } else {
        // studio: key, fill, rim and a strip light in a grey room
        o.c[0] = vec4<f32>(normalize(vec3<f32>(-0.62, 0.55, 0.58)), 2.6);
        o.h[0] = vec2<f32>(0.5, 0.36);
        o.c[1] = vec4<f32>(normalize(vec3<f32>(0.78, 0.18, 0.55)), 0.9);
        o.h[1] = vec2<f32>(0.6, 0.45);
        o.c[2] = vec4<f32>(normalize(vec3<f32>(0.25, 0.62, -0.75)), 3.0);
        o.h[2] = vec2<f32>(0.35, 0.3);
        o.c[3] = vec4<f32>(normalize(vec3<f32>(0.0, 0.3, 1.0)), 2.4);
        o.h[3] = vec2<f32>(1.4, 0.05);
        o.n = 4u;
        o.top = vec3<f32>(0.42, 0.42, 0.44);
        o.horizon = vec3<f32>(0.22, 0.22, 0.23);
        o.floor = vec3<f32>(0.07, 0.07, 0.07);
    }
    return o;
}

fn surround(e: Lights, d: vec3<f32>) -> vec3<f32> {
    if (d.y >= 0.0) {
        return mix(e.horizon, e.top, sqrt(d.y));
    }
    return mix(e.horizon, e.floor, min(1.0, -d.y * 4.0));
}

// The surround's radiance along `d` (environment frame) as seen by a
// GGX lobe of width `alpha`: its pre-filtered radiance.
fn env_radiance(e: Lights, d: vec3<f32>, alpha: f32) -> vec3<f32> {
    let mean = 0.25 * e.top + 0.5 * e.horizon + 0.25 * e.floor;
    var l = mix(surround(e, d), mean, clamp(alpha, 0.0, 1.0) * 0.8);
    let soft = 0.015 + 1.4 * alpha;
    var lc = e.c;
    var lh = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        l = l + vec3<f32>(lc[i].w * box_at(d, lc[i].xyz, lh[i], soft));
    }
    return l;
}

// The light a Lambert surface facing `n` (environment frame) takes, as
// the radiance of a white one: the cosine-weighted mean of the
// surround, and each box's light times its solid angle and cosine.
fn env_irradiance(e: Lights, n: vec3<f32>) -> vec3<f32> {
    let up = 0.5 + 0.5 * n.y;
    let sky = mix(e.horizon, e.top, 0.6);
    let low = mix(e.floor, e.horizon, 0.5);
    var l = mix(low, sky, up);
    var lc = e.c;
    var lh = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        let solid = 4.0 * lh[i].x * lh[i].y;
        l = l + vec3<f32>(lc[i].w * solid * max(dot(n, lc[i].xyz), 0.0) / 3.14159265);
    }
    return l;
}

// The hemispherical integral of the specular BRDF, as scale and bias
// of the reflectance at normal incidence (Karis 2014's fit).
fn env_brdf(f0: vec3<f32>, roughness: f32, nv: f32) -> vec3<f32> {
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + vec3<f32>(ab.y);
}

// Khronos PBR Neutral tone mapping: colours below its knee pass as they
// are; brighter ones are compressed towards white.
fn tone_neutral(c: vec3<f32>) -> vec3<f32> {
    let start = 0.8 - 0.04;
    let desat = 0.15;
    var col = c;
    let x = min(col.r, min(col.g, col.b));
    let offset = select(0.04, x - 6.25 * x * x, x < 0.08);
    col = col - vec3<f32>(offset);
    let peak = max(col.r, max(col.g, col.b));
    if (peak < start) {
        return col;
    }
    let d = 1.0 - start;
    let new_peak = 1.0 - d * d / (peak + d - start);
    col = col * (new_peak / peak);
    let gg = 1.0 - 1.0 / (desat * (peak - new_peak) + 1.0);
    return mix(col, vec3<f32>(new_peak), gg);
}

// The colour of a surface of colour `base` (linear) and material `m`
// with normal `n` at `world`, lit by the environment, times `ao` on the
// light from the surround.
fn shade_pbr(base: vec3<f32>, m: Mat, n_in: vec3<f32>, world: vec3<f32>, ao: f32) -> vec3<f32> {
    let v = to_viewer(world);
    var n = normalize(n_in);
    // two-sided: the side seen is lit
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let nv = clamp(dot(n, v), 1e-4, 1.0);
    let r = reflect(-v, n);
    let e = lights();
    let ne = env_dir(n);
    let re = env_dir(r);
    let rough = clamp(m.roughness, 0.02, 1.0);
    let alpha = rough * rough;
    let f0 = mix(vec3<f32>(0.04), base, m.metallic);
    let diffuse = base * (1.0 - m.metallic) * env_irradiance(e, ne);
    let spec = env_radiance(e, re, alpha) * env_brdf(f0, rough, nv);
    var c = (diffuse + spec) * ao;
    if (m.clearcoat > 0.0) {
        let cr = clamp(m.clearcoat_roughness, 0.02, 1.0);
        let fc = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let coat = env_radiance(e, re, cr * cr) * env_brdf(vec3<f32>(0.04), cr, nv);
        c = c * (1.0 - m.clearcoat * fc) + m.clearcoat * coat * ao;
    }
    c = c * exp2(g.look.y);
    return tone_neutral(c);
}
