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

// The shadows' depth maps (shadow.rs): the sun's, and one layer per
// direction of the ambient occlusion.
@group(0) @binding(7) var sun_map: texture_depth_2d;
@group(0) @binding(8) var ao_map: texture_depth_2d_array;

struct Mat {
    base: vec3<f32>,
    own: bool,
    metallic: f32,
    roughness: f32,
    clearcoat: f32,
    clearcoat_roughness: f32,
    opacity: f32,
    // the index of refraction of a clear body, 0 without; one over the
    // depth of its colour (refract.wgsl)
    index: f32,
    tint: f32,
};

// The slot of the object in front of a ride, after the items' own.
const RIDER_SLOT: u32 = 16u;
// The slot of the SPH liquid.
const PARTICLE_SLOT: u32 = 17u;

fn material_at(slot: u32) -> Mat {
    if (slot == RIDER_SLOT) {
        return material_of(g.rider_material[0], g.rider_material[1], g.rider_material[2]);
    }
    if (slot == PARTICLE_SLOT) {
        return material_of(g.particle_material[0], g.particle_material[1], g.particle_material[2]);
    }
    let k = min(slot, 15u);
    return material_of(g.materials[3u * k], g.materials[3u * k + 1u], g.materials[3u * k + 2u]);
}

// A material from its three vectors (look.rs, Material::uniform).
fn material_of(a: vec4<f32>, b: vec4<f32>, c: vec4<f32>) -> Mat {
    var m: Mat;
    m.own = a.x >= 0.0;
    m.base = max(a.xyz, vec3<f32>(0.0));
    m.metallic = a.w;
    m.roughness = b.x;
    m.clearcoat = b.y;
    m.clearcoat_roughness = b.z;
    m.opacity = b.w;
    m.index = c.x;
    m.tint = c.y;
    return m;
}

// Whether the light is bent through what has the material `slot`.
fn clear_slot(slot: u32) -> bool {
    return look_physical() && material_at(slot).index > 0.0;
}

// The opacity a material gives its faces: a clear body's is the head
// light's alone.
fn solid_opacity(m: Mat) -> f32 {
    return select(m.opacity, 1.0, look_physical() && m.index > 0.0);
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
// screen; else they stay with the model, its up direction up (with Z
// up, its -Y faces the viewer).
fn env_dir(d: vec3<f32>) -> vec3<f32> {
    if (g.look.z > 0.5) {
        return vec3<f32>(dot(d, g.cam_right.xyz), dot(d, g.cam_up.xyz), dot(d, g.cam_back.xyz));
    }
    let right = g.up_right.xyz;
    return vec3<f32>(dot(d, right), dot(d, g.up.xyz), dot(d, cross(right, g.up.xyz)));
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
// its radiance (w) and half sizes; `n` how many. The first is the sun
// (the studio's key light, the soft box, the sun outdoors): its place
// is the look's (murmel_engine::look::Shadows), and it alone casts
// shadows.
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
        o.c[0] = vec4<f32>(g.sun_env.xyz, 3.2);
        o.h[0] = vec2<f32>(0.62, 0.5);
        o.c[1] = vec4<f32>(normalize(vec3<f32>(-0.3, 0.15, 1.0)), 1.0);
        o.h[1] = vec2<f32>(0.3, 0.25);
        o.n = 2u;
        o.top = vec3<f32>(0.42, 0.42, 0.43);
        o.horizon = vec3<f32>(0.34, 0.34, 0.35);
        o.floor = vec3<f32>(0.16, 0.16, 0.16);
    } else if (env == 3u) {
        // outdoor: the sun and a blue sky over a warm ground
        o.c[0] = vec4<f32>(g.sun_env.xyz, 650.0);
        o.h[0] = vec2<f32>(0.03, 0.03);
        o.n = 1u;
        o.top = vec3<f32>(0.13, 0.24, 0.50);
        o.horizon = vec3<f32>(0.50, 0.55, 0.62);
        o.floor = vec3<f32>(0.17, 0.145, 0.11);
    } else {
        // studio: key, fill, rim and a strip light in a grey room
        o.c[0] = vec4<f32>(g.sun_env.xyz, 2.6);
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
// GGX lobe of width `alpha`: its pre-filtered radiance, the sun's part
// times `sun` and the rest times `amb` (shadow and occlusion).
fn env_radiance(e: Lights, d: vec3<f32>, alpha: f32, sun: f32, amb: f32) -> vec3<f32> {
    if (own_sky()) {
        return sky_radiance(d, alpha, sun, amb);
    }
    let mean = 0.25 * e.top + 0.5 * e.horizon + 0.25 * e.floor;
    var l = mix(surround(e, d), mean, clamp(alpha, 0.0, 1.0) * 0.8) * amb;
    let soft = 0.015 + 1.4 * alpha;
    var lc = e.c;
    var lh = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        let k = select(amb, sun, i == 0u);
        l = l + vec3<f32>(k * lc[i].w * box_at(d, lc[i].xyz, lh[i], soft));
    }
    return l;
}

// The light a Lambert surface facing `n` (environment frame) takes, as
// the radiance of a white one: the cosine-weighted mean of the
// surround, and each box's light times its solid angle and cosine.
fn env_irradiance(e: Lights, n: vec3<f32>, sun: f32, amb: f32) -> vec3<f32> {
    if (own_sky()) {
        return sky_irradiance(n, sun, amb);
    }
    let up = 0.5 + 0.5 * n.y;
    let sky = mix(e.horizon, e.top, 0.6);
    let low = mix(e.floor, e.horizon, 0.5);
    var l = mix(low, sky, up) * amb;
    var lc = e.c;
    var lh = e.h;
    for (var i = 0u; i < e.n; i = i + 1u) {
        let solid = 4.0 * lh[i].x * lh[i].y;
        let k = select(amb, sun, i == 0u);
        l = l + vec3<f32>(k * lc[i].w * solid * max(dot(n, lc[i].xyz), 0.0) / 3.14159265);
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

// The tone mapping of a picture with a gas that gives light: below its
// knee as above; brighter, each colour fills up by itself, as film and a
// camera's sensor do, so a bright flame turns yellow and then white
// where the one above makes it pink.
fn tone_film(c: vec3<f32>) -> vec3<f32> {
    let start = 0.6;
    let x = min(c.r, min(c.g, c.b));
    let col = c - vec3<f32>(select(0.04, x - 6.25 * x * x, x < 0.08));
    let over = max(col - vec3<f32>(start), vec3<f32>(0.0)) / (1.0 - start);
    return min(col, vec3<f32>(start)) + (1.0 - start) * (vec3<f32>(1.0) - exp(-over));
}

// The direction `d` of the lights' frame in the model: env_dir's way
// back.
fn env_world(d: vec3<f32>) -> vec3<f32> {
    if (g.look.z > 0.5) {
        return g.cam_right.xyz * d.x + g.cam_up.xyz * d.y + g.cam_back.xyz * d.z;
    }
    let right = g.up_right.xyz;
    return right * d.x + g.up.xyz * d.y + cross(right, g.up.xyz) * d.z;
}

// A small rotation per pixel (Jimenez 2014's interleaved gradient
// noise), so the filters' few taps do not band.
fn pixel_noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Sixteen points of a Poisson disc in the unit circle.
fn disc(i: u32) -> vec2<f32> {
    var d = array<vec2<f32>, 16>(
        vec2<f32>(-0.942, -0.399), vec2<f32>(0.946, -0.769), vec2<f32>(-0.094, -0.929),
        vec2<f32>(0.345, 0.294), vec2<f32>(-0.916, 0.458), vec2<f32>(-0.815, -0.879),
        vec2<f32>(-0.383, 0.277), vec2<f32>(0.975, 0.756), vec2<f32>(0.443, -0.975),
        vec2<f32>(0.537, -0.474), vec2<f32>(-0.265, -0.419), vec2<f32>(0.792, 0.191),
        vec2<f32>(-0.242, 0.997), vec2<f32>(-0.814, 0.914), vec2<f32>(0.200, 0.786),
        vec2<f32>(0.144, -0.141),
    );
    return d[i] * 0.72;
}

// Where `p` falls in the depth map of matrix `m`: texel coordinates
// (xy) and its depth (z); z above 1 outside the map.
fn map_at(m: mat4x4<f32>, p: vec3<f32>, side: f32) -> vec3<f32> {
    let c = m * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return vec3<f32>(0.0, 0.0, 2.0);
    }
    return vec3<f32>(uv * side, c.z);
}

fn sun_depth(t: vec2<f32>) -> f32 {
    let side = i32(textureDimensions(sun_map).x);
    let i = clamp(vec2<i32>(floor(t)), vec2<i32>(0), vec2<i32>(side - 1));
    return textureLoad(sun_map, i, 0);
}

// How much of the sun reaches `p` on a surface facing `n` (both in the
// model): percentage-closer soft shadows (Fernando 2005) on the sun's
// map, 1 without shadows.
fn sun_visible(p: vec3<f32>, n: vec3<f32>, pix: vec2<f32>) -> f32 {
    if (g.shadow.x < 0.5) {
        return 1.0;
    }
    let texel = g.shadow_texel.x;
    let l = g.sun.xyz;
    // a normal offset (and a little towards the light) against acne
    let q = p + n * (1.5 * texel) + l * texel;
    let side = f32(textureDimensions(sun_map).x);
    let at = map_at(g.sun_proj, q, side);
    if (at.z > 1.0) {
        return 1.0;
    }
    let range = 3.0 * max(g.shadow.w, 1e-6);
    let a = 6.2831853 * pixel_noise(pix);
    let rot = mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a));
    // the blockers: their mean depth within the light's reach
    let reach = clamp(at.z * range * g.sun.w / texel, 2.0, 40.0);
    var blockers = 0.0;
    var depth = 0.0;
    for (var i = 0u; i < 16u; i = i + 1u) {
        let d = sun_depth(at.xy + rot * disc(i) * reach);
        if (d < at.z) {
            blockers = blockers + 1.0;
            depth = depth + d;
        }
    }
    if (blockers < 0.5) {
        return 1.0;
    }
    depth = depth / blockers;
    // the penumbra the light's size throws over that distance
    let width = clamp((at.z - depth) * range * g.sun.w / texel, 1.0, 40.0);
    var lit = 0.0;
    for (var i = 0u; i < 16u; i = i + 1u) {
        let d = sun_depth(at.xy + rot * disc(i) * width);
        lit = lit + select(0.0, 1.0, d >= at.z);
    }
    return lit / 16.0;
}

// How much of the surround `p` facing `n` sees: the cosine-weighted
// share of the occlusion maps' directions it is not hidden from, then
// the look's strength; 1 without occlusion.
fn ao_visible(p: vec3<f32>, n: vec3<f32>, pix: vec2<f32>) -> f32 {
    if (g.shadow.y <= 0.0) {
        return 1.0;
    }
    let texel = g.shadow_texel.y;
    let side = f32(textureDimensions(ao_map).x);
    let last = i32(side) - 1;
    // What hides fades with its distance (Zhukov, Iones and Kronin
    // 1998, "An ambient light illumination model"), so only what is near
    // darkens. A map's depth 0 to 1 spans three radii of the scene.
    let reach = max(g.shadow_texel.z, 4.0 * texel);
    let range = 3.0 * max(g.shadow.w, 1e-6);
    // Each map is read over a disc as wide as the gap between the 24
    // directions, turned from pixel to pixel, so their shadows run into
    // one another instead of standing as 24 sharp copies.
    let spread = clamp(0.12 * reach / texel, 1.0, 24.0);
    let turn = 6.2831853 * pixel_noise(pix);
    var seen = 0.0;
    var total = 0.0;
    for (var k = 0u; k < 24u; k = k + 1u) {
        let d = g.ao_dir[k].xyz;
        let w = dot(n, d);
        if (w <= 0.05) {
            continue;
        }
        let q = p + n * (1.5 * texel) + d * texel;
        let m = g.ao_proj[k];
        let at = map_at(m, q, side);
        total = total + w;
        if (at.z > 1.0) {
            seen = seen + w;
            continue;
        }
        // The receiver's own depth per texel (the receiver plane bias of
        // Isidoro 2006), so the disc does not take it for what hides.
        let sx = normalize(vec3<f32>(m[0][0], m[1][0], m[2][0]));
        let sy = normalize(vec3<f32>(m[0][1], m[1][1], m[2][1]));
        let most = 6.0 * texel / range;
        let slope = clamp(vec2<f32>(dot(n, sx), -dot(n, sy)) * (texel / (w * range)), vec2<f32>(-most), vec2<f32>(most));
        let z = at.z - 0.5 * (abs(slope.x) + abs(slope.y));
        let a = turn + 2.3999632 * f32(k);
        let rot = mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a));
        var lit = 0.0;
        for (var j = 0u; j < 4u; j = j + 1u) {
            let off = rot * disc(4u * j + 1u) * spread;
            let t = clamp(vec2<i32>(floor(at.xy + off)), vec2<i32>(0), vec2<i32>(last));
            let near = textureLoad(ao_map, t, k, 0);
            let mine = z + dot(slope, off);
            if (near >= mine) {
                lit = lit + 1.0;
            } else {
                lit = lit + smoothstep(0.35 * reach, reach, (mine - near) * range);
            }
        }
        seen = seen + w * 0.25 * lit;
    }
    let share = seen / max(total, 1e-4);
    // the open half of the sphere a flat surface sees is all it can
    let open = clamp(share * 1.15, 0.0, 1.0);
    return mix(1.0, open, g.shadow.y);
}

// The ground's darkening at `p`: the sun's shadow (where the sun is
// above it) and the occlusion of the open sky.
fn ground_shadow(p: vec3<f32>) -> f32 {
    let up = g.up.xyz;
    // where the point lies across the plane, for the pattern of the
    // filters
    let across = vec2<f32>(dot(p, g.up_right.xyz), dot(p, cross(up, g.up_right.xyz))) * 997.0;
    var dark = 0.0;
    let high = dot(g.sun.xyz, up);
    if (high > 0.02) {
        dark = 0.55 * (1.0 - sun_visible(p, up, across)) * smoothstep(0.02, 0.25, high);
    }
    let open = ao_visible(p, up, across);
    return 1.0 - (1.0 - dark) * (1.0 - 0.75 * (1.0 - open));
}

// The colour of a surface of colour `base` (linear) and material `m`
// with normal `n` at `world`, lit by the environment, its sun times
// `sun` and its surround times `ao` beside the shadows' own maps.
fn shade_pbr(base: vec3<f32>, m: Mat, n_in: vec3<f32>, world: vec3<f32>, ao_in: f32, sun_in: f32) -> vec3<f32> {
    let v = to_viewer(world);
    var n = normalize(n_in);
    // two-sided: the side seen is lit
    if (dot(n, v) < 0.0) {
        n = -n;
    }
    let cp = g.view_proj * vec4<f32>(world, 1.0);
    let pix = (cp.xy / max(abs(cp.w), 1e-9) * 0.5 + 0.5) * g.params.zw;
    let sun = sun_in * sun_visible(world, n, pix);
    let ao = ao_in * ao_visible(world, n, pix);
    let nv = clamp(dot(n, v), 1e-4, 1.0);
    let r = reflect(-v, n);
    let e = lights();
    let ne = env_dir(n);
    let re = env_dir(r);
    let rough = clamp(m.roughness, 0.02, 1.0);
    let alpha = rough * rough;
    let f0 = mix(vec3<f32>(0.04), base, m.metallic);
    let diffuse = base * (1.0 - m.metallic) * env_irradiance(e, ne, sun, ao);
    let spec = env_radiance(e, re, alpha, sun, ao) * env_brdf(f0, rough, nv);
    var c = diffuse + spec;
    if (m.clearcoat > 0.0) {
        let cr = clamp(m.clearcoat_roughness, 0.02, 1.0);
        let fc = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let coat = env_radiance(e, re, cr * cr, sun, ao) * env_brdf(vec3<f32>(0.04), cr, nv);
        c = c * (1.0 - m.clearcoat * fc) + m.clearcoat * coat;
    }
    c = c * exp2(g.look.y);
    return tone_neutral(c);
}
