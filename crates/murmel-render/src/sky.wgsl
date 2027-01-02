// The light of a sky of your own (sky.rs; murmel_engine::sky says how
// each part is made). This file follows look.wgsl; directions are in the
// lights' frame (x right, y up, z towards the viewer) unless said.

@group(0) @binding(9) var sky_sharp: texture_2d<f32>;
@group(0) @binding(10) var sky_soft: texture_2d<f32>;
@group(0) @binding(11) var sky_sampler: sampler;

fn own_sky() -> bool {
    return g.look.x > 3.5;
}

// `d` in the sky's picture, which is turned round the up axis.
fn sky_turned(d: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(d.x * g.sky.x - d.z * g.sky.y, d.y, d.z * g.sky.x + d.x * g.sky.y);
}

fn sky_place(d: vec3<f32>) -> vec2<f32> {
    let t = sky_turned(d);
    return vec2<f32>(
        atan2(t.x, -t.z) / 6.28318531 + 0.5,
        acos(clamp(t.y, -1.0, 1.0)) / 3.14159265,
    );
}

// The sky along `d`, its sun included.
fn sky_seen(d: vec3<f32>) -> vec3<f32> {
    return textureSampleLevel(sky_sharp, sky_sampler, sky_place(d), 0.0).xyz;
}

// The sky's radiance along `d` as a lobe of width `alpha` blurs it: its
// sun times `sun`, the rest times `amb`.
fn sky_radiance(d: vec3<f32>, alpha: f32, sun: f32, amb: f32) -> vec3<f32> {
    let at = sky_place(d);
    // the copies are for the roughnesses 1/6, 2/6, ...; below the first
    // the picture itself, whose sun is in it
    let k = sqrt(max(alpha, 0.0)) * 6.0;
    let soft = textureSampleLevel(sky_soft, sky_sampler, at, max(k - 1.0, 0.0)).xyz;
    // the sun as a disc as large as the box its light is given for, its
    // edge softened and its light spread as box_at does
    let wide = 0.0339;
    let edge = 0.004 + 1.4 * alpha;
    let off = 2.0 * asin(min(0.5 * length(d - g.sun_env.xyz), 1.0));
    let disc = (1.0 - smoothstep(wide - edge, wide + edge, off)) * pow(wide / max(wide, edge), 2.0);
    let blurred = soft * amb + g.sky_sun.xyz * (disc * sun);
    if (k >= 1.0) {
        return blurred;
    }
    let sharp = textureSampleLevel(sky_sharp, sky_sampler, at, 0.0).xyz;
    return mix(sharp * amb, blurred, k);
}

// The light a matte surface facing `n` takes, as the radiance of a white
// one (Ramamoorthi and Hanrahan 2001).
fn sky_irradiance(n: vec3<f32>, sun: f32, amb: f32) -> vec3<f32> {
    let t = sky_turned(n);
    var c = g.sky_matte;
    let l = c[0].xyz + c[1].xyz * t.y + c[2].xyz * t.z + c[3].xyz * t.x + c[4].xyz * (t.x * t.y)
        + c[5].xyz * (t.y * t.z) + c[6].xyz * (3.0 * t.z * t.z - 1.0) + c[7].xyz * (t.x * t.z)
        + c[8].xyz * (t.x * t.x - t.y * t.y);
    let solid = 4.0 * 0.03 * 0.03;
    return max(l, vec3<f32>(0.0)) * amb
        + g.sky_sun.xyz * (sun * solid * max(dot(n, g.sun_env.xyz), 0.0) / 3.14159265);
}

// Whether the sky shows behind the model.
fn sky_behind() -> bool {
    return own_sky() && g.sky.z > 0.5;
}

// The sky behind the model along `d` in the model, on the screen.
fn sky_shown(d: vec3<f32>) -> vec3<f32> {
    return tone_neutral(sky_seen(env_dir(d)) * exp2(g.look.y));
}

// The sky behind the model where the picture's device coordinates are
// `q`. A parallel view looks one way everywhere; it shows the sky as an
// eye a little way off would see it.
fn sky_behind_at(q: vec2<f32>) -> vec3<f32> {
    if (g.params.x > 0.5) {
        let whole = q / g.tile.xy + g.tile.zw;
        let wide = g.params.z * g.tile.x / max(g.params.w * g.tile.y, 1.0);
        return sky_shown(normalize(
            0.4 * (g.cam_right.xyz * (whole.x * wide) + g.cam_up.xyz * whole.y) - g.cam_back.xyz,
        ));
    }
    let p = g.view_inverse * vec4<f32>(q, 0.5, 1.0);
    return sky_shown(normalize(p.xyz / p.w - g.eye.xyz));
}
