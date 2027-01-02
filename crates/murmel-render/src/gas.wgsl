// Flames, smoke and fog (gas.rs, murmel_engine::gas), for the live
// picture (gas_live.wgsl) and the traced one (trace.wgsl): what the gas
// does at a place, and how far a ray goes through it. Each of the two
// binds `gas`, `gas_light`, `gas_sent` and `gas_sampler` itself.

struct Gas {
    // where its grid starts; w the most light given per length
    lo: vec4<f32>,
    // the grid's size; w the most light lost per length
    size: vec4<f32>,
    // x 1 when there is gas, y the shortest side of a grid cell, z how
    // many planes cut it
    how: vec4<f32>,
    planes: array<vec4<f32>, 8>,
};

// What the gas does with light at a place, per length.
struct GasHere {
    gives: vec3<f32>,
    loses: f32,
    // what it sends on, and the mean cosine of the angle it does so by
    sends: vec3<f32>,
    ahead: f32,
};

fn has_gas() -> bool {
    return gas.how.x > 0.5;
}

// The stretch of the ray that may hold gas, up to `reach`; empty when y
// is not above x. The planes cut it exactly.
fn gas_span(o: vec3<f32>, d: vec3<f32>, reach: f32) -> vec2<f32> {
    let safe = select(d, vec3<f32>(1e-20), abs(d) < vec3<f32>(1e-20));
    let a = (gas.lo.xyz - o) / safe;
    let b = (gas.lo.xyz + gas.size.xyz - o) / safe;
    let lo = min(a, b);
    let hi = max(a, b);
    var s = vec2<f32>(max(max(lo.x, lo.y), max(lo.z, 0.0)), min(min(hi.x, hi.y), min(hi.z, reach)));
    for (var i = 0u; i < u32(gas.how.z); i = i + 1u) {
        let c = dot(gas.planes[i].xyz, d);
        let h = dot(gas.planes[i].xyz, o) + gas.planes[i].w;
        if (abs(c) < 1e-12) {
            if (h > 0.0) {
                return vec2<f32>(0.0);
            }
        } else if (c > 0.0) {
            s.y = min(s.y, -h / c);
        } else {
            s.x = max(s.x, -h / c);
        }
    }
    return s;
}

fn gas_place(p: vec3<f32>) -> vec3<f32> {
    return (p - gas.lo.xyz) / gas.size.xyz;
}

// The gas at `p`: `gives` and `loses`.
fn gas_light_at(p: vec3<f32>) -> vec4<f32> {
    if (g.cutout_count.x > 0.0 && cut_out(p, RESULT)) {
        return vec4<f32>(0.0);
    }
    let v = textureSampleLevel(gas_light, gas_sampler, gas_place(p), 0.0);
    return v * vec4<f32>(vec3<f32>(gas.lo.w), gas.size.w);
}

fn gas_at(p: vec3<f32>) -> GasHere {
    var o: GasHere;
    let v = gas_light_at(p);
    o.gives = v.xyz;
    o.loses = v.w;
    if (v.w > 0.0) {
        let s = textureSampleLevel(gas_sent, gas_sampler, gas_place(p), 0.0);
        o.sends = s.xyz * gas.size.w;
        o.ahead = clamp(3.0 * s.w / max(s.x + s.y + s.z, 1e-9), 0.0, 0.95);
    }
    return o;
}

// The share of light the gas lets through along `d` from `o`, summed at
// even steps that start at `shift` (0 to 1) of one.
fn gas_through(o: vec3<f32>, d: vec3<f32>, most: f32, shift: f32) -> f32 {
    if (gas.size.w <= 0.0) {
        return 1.0;
    }
    let s = gas_span(o, d, 1e30);
    let long = s.y - s.x;
    if (long <= 0.0) {
        return 1.0;
    }
    let n = clamp(ceil(long / (1.5 * gas.how.y)), 1.0, most);
    let step = long / n;
    var sum = 0.0;
    for (var i = 0.0; i < n; i = i + 1.0) {
        sum = sum + gas_light_at(o + d * (s.x + (i + shift) * step)).w;
    }
    return exp(-sum * step);
}

// The share of light a gas with the mean cosine `a` sends on by an angle
// of the cosine `c`, per solid angle (Henyey and Greenstein 1941).
fn gas_phase(c: f32, a: f32) -> f32 {
    let k = 1.0 + a * a - 2.0 * a * c;
    return (1.0 - a * a) / (12.5663706 * k * sqrt(k));
}

// What stays of the backdrop beside the light `v` a gas gives, where the
// two are brought to the screen: twice the light at first, so that faint
// light stays below the knee of the tone mapping and is shown as it is.
fn gas_leaves(v: vec3<f32>) -> f32 {
    return exp(-2.0 * max(v.r, max(v.g, v.b)));
}
