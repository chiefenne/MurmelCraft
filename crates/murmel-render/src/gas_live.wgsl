// The live picture of flames, smoke and fog: a triangle over the whole
// picture, each pixel a ray from where the gas begins to the nearest
// surface, in even steps (Kajiya and Von Herzen 1984, "Ray tracing volume
// densities"; Perlin and Hoffert 1989, "Hypertexture"). The gas gives its
// own light and takes some away (Max 1995, "Optical models for direct
// volume rendering"); of the lights it sends on what comes to it
// straight, once. Light sent on more often, and the flames' light on what
// stands round them, are in the traced picture only.

@group(1) @binding(0) var<uniform> gas: Gas;
@group(1) @binding(1) var gas_light: texture_3d<f32>;
@group(1) @binding(2) var gas_sent: texture_3d<f32>;
@group(1) @binding(3) var gas_sampler: sampler;
@group(1) @binding(4) var gas_depth: texture_depth_multisampled_2d;

@vertex
fn vs_gas(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// Whether the main light comes past the model to `p`.
fn gas_sun(p: vec3<f32>) -> f32 {
    if (g.shadow.x < 0.5) {
        return 1.0;
    }
    let side = f32(textureDimensions(sun_map).x);
    let at = map_at(g.sun_proj, p + g.sun.xyz * (2.0 * g.shadow_texel.x), side);
    return select(0.0, 1.0, at.z > 1.0 || sun_depth(at.xy) >= at.z);
}

@fragment
fn fs_gas(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    var z = 1.0;
    for (var i = 0; i < i32(textureNumSamples(gas_depth)); i = i + 1) {
        z = min(z, textureLoad(gas_depth, px, i));
    }
    let near = place_at(at.xy, 0.0);
    let far = place_at(at.xy, z);
    var o = near;
    if (g.params.x < 0.5) {
        o = g.eye.xyz;
    }
    let d = normalize(far - near);
    let s = gas_span(o, d, max(dot(far - o, d), 0.0));
    let long = s.y - s.x;
    if (long <= 0.0) {
        discard;
    }
    let sends = gas.size.w > 0.0;
    let n = clamp(ceil(long / (0.8 * gas.how.y)), 1.0, 320.0);
    let step = long / n;
    let shift = pixel_noise(at.xy);
    // the lights, each as if it came from its middle
    let e = lights();
    var way: array<vec3<f32>, 4>;
    var light: array<vec3<f32>, 4>;
    var count = 1u;
    var all_round = 0.25 * e.top + 0.5 * e.horizon + 0.25 * e.floor;
    if (own_sky()) {
        all_round = max(g.sky_matte[0].xyz, vec3<f32>(0.0));
        way[0] = env_world(g.sun_env.xyz);
        light[0] = g.sky_sun.xyz * (4.0 * 0.03 * 0.03);
    } else {
        count = e.n;
        var c = e.c;
        var h = e.h;
        for (var i = 0u; i < count; i = i + 1u) {
            way[i] = env_world(c[i].xyz);
            light[i] = vec3<f32>(c[i].w * 4.0 * h[i].x * h[i].y);
        }
    }
    let up = env_world(vec3<f32>(0.0, 1.0, 0.0));
    var left = 1.0;
    var sum = vec3<f32>(0.0);
    var given = vec3<f32>(0.0);
    for (var i = 0.0; i < n; i = i + 1.0) {
        let p = o + d * (s.x + (i + shift) * step);
        let m = gas_at(p);
        var add = m.gives;
        given = given + left * m.gives * step;
        if (sends && m.loses > 1e-4 * gas.size.w) {
            var here = all_round * (0.35 + 0.65 * gas_through(p, up, 6.0, 0.5));
            for (var k = 0u; k < count; k = k + 1u) {
                var seen = gas_through(p, way[k], 10.0, shift);
                if (k == 0u) {
                    seen = seen * gas_sun(p);
                }
                here = here + light[k] * (seen * gas_phase(dot(d, way[k]), m.ahead));
            }
            add = add + m.sends * here;
        }
        // the light given along the step, less what the step itself takes
        let t = exp(-m.loses * step);
        sum = sum + left * add * select(step, (1.0 - t) / max(m.loses, 1e-20), m.loses * step > 1e-3);
        left = left * t;
        if (left < 0.003) {
            left = 0.0;
            break;
        }
    }
    let gain = exp2(g.look.y);
    let share = 1.0 - left * gas_leaves(given * gain);
    if (share < 1e-4) {
        discard;
    }
    let shown = sum * gain / share;
    let c = select(tone_neutral(shown), tone_film(shown), any(given > vec3<f32>(0.0))) * share;
    return vec4<f32>(max(c, vec3<f32>(0.0)), select(1.0 - left, share, g.view_kind.x > 0.5));
}
