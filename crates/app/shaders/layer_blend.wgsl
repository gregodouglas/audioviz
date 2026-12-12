// Layer compositor (ADR-0008): one layer's picture meets the composite so
// far (`dst`) by its blend mode, over its coverage, through its matte.
//
//   c     the layer's light: picture x levelling gain (flag bit 0) x gain
//   cov   its coverage, 0..1: its Key (Light: levelled light through a
//         threshold and softness; Full: 1)
//   mm    its matte: another layer's light through a threshold and
//         softness (inverted for Inverse light), eased in by that layer's
//         fade level; 1 without one
//   mix   its opacity (with its fade)
//
// Add, Screen and Multiply keep their old arithmetic exactly when cov and
// mm are 1, so scenes made before keep their pixels. Normal is "over" with
// the light premultiplied: what is below is hidden by cov, the layer's
// light goes on top. The other modes are B(d, c) mixed in by cov x mm x
// mix. Contrast, invert and colour modes are defined on 0..1, so they work
// through a curve, x / (x + R) and back, scaled so a levelled layer's lit
// average sits at a third: they act the same at any exposure and never
// clip.
//
// Flags: bit 0 level this layer; bit 1 the first (meets black); bit 4 the
// matte layer is levelled (its gain is in `mstate`).

@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> L: LayerParams;
@group(0) @binding(3) var state: texture_2d<f32>;
@group(0) @binding(4) var dst: texture_2d<f32>;
@group(0) @binding(5) var mtex: texture_2d<f32>;
@group(0) @binding(6) var mstate: texture_2d<f32>;

// A levelled layer's lit average (layer_meter.wgsl's LIT_TARGET).
const LIT: f32 = 0.06;
// The curve's knee: the lit average maps to 1/3, twice it to 1/2.
const R: f32 = 0.12;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> FsIn {
    return fullscreen_vertex(vi);
}

fn max3(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn min3(c: vec3<f32>) -> f32 {
    return min(c.r, min(c.g, c.b));
}

// Coverage from light, in units of the lit average.
fn from_light(c: vec3<f32>, lo: f32, soft: f32) -> f32 {
    return clamp((max3(c) / LIT - lo) / max(soft, 1e-3), 0.0, 1.0);
}

fn fwd(x: vec3<f32>) -> vec3<f32> {
    let y = max(x, vec3<f32>(0.0));
    return y / (y + vec3<f32>(R));
}

fn inv(y: vec3<f32>) -> vec3<f32> {
    let z = clamp(y, vec3<f32>(0.0), vec3<f32>(0.999));
    return R * z / (vec3<f32>(1.0) - z);
}

// The non-separable modes (W3C compositing: SetLum, SetSat, ClipColor), on 0..1.
fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.3, 0.59, 0.11));
}

fn clip_colour(c: vec3<f32>) -> vec3<f32> {
    let l = lum(c);
    let n = min3(c);
    let x = max3(c);
    var r = c;
    if (n < 0.0) {
        r = vec3<f32>(l) + (r - vec3<f32>(l)) * l / max(l - n, 1e-5);
    }
    if (x > 1.0) {
        r = vec3<f32>(l) + (r - vec3<f32>(l)) * (1.0 - l) / max(x - l, 1e-5);
    }
    return r;
}

fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    return clip_colour(c + vec3<f32>(l - lum(c)));
}

fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let mx = max3(c);
    let mn = min3(c);
    if (mx - mn < 1e-5) {
        return vec3<f32>(0.0);
    }
    return (c - vec3<f32>(mn)) * s / (mx - mn);
}

fn overlay(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    let lo = 2.0 * a * b;
    let hi = vec3<f32>(1.0) - 2.0 * (vec3<f32>(1.0) - a) * (vec3<f32>(1.0) - b);
    return select(hi, lo, a < vec3<f32>(0.5));
}

// The Pegtop soft light: smooth, no seam at a half.
fn soft_light(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> {
    return (vec3<f32>(1.0) - 2.0 * b) * a * a + 2.0 * b * a;
}

// B(d, c) for the modes mixed in over coverage (4 and up).
fn blended(mode: u32, d: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    switch (mode) {
        case 4u: { return max(d, c); }
        case 5u: { return min(d, c); }
        case 10u: { return max(d - c, vec3<f32>(0.0)); }
        default: {}
    }
    let a = fwd(d);
    let b = fwd(c);
    var r: vec3<f32>;
    switch (mode) {
        case 6u: { r = overlay(a, b); }
        case 7u: { r = soft_light(a, b); }
        case 8u: { r = abs(a - b); }
        case 9u: { r = a + b - 2.0 * a * b; }
        case 11u: { r = set_lum(set_sat(b, max3(a) - min3(a)), lum(a)); }
        case 12u: { r = set_lum(b, lum(a)); }
        case 13u: { r = set_lum(a, lum(b)); }
        default: { r = a; }
    }
    return inv(r);
}

@fragment
fn fs_main(in: FsIn) -> @location(0) vec4<f32> {
    var lvl = 1.0;
    if ((L.flags & 1u) != 0u) {
        lvl = textureSampleLevel(state, samp, vec2<f32>(0.5), 0.0).r;
    }
    let raw = textureSample(tex, samp, in.uv).rgb;
    // The old product (opacity is mix x gain), kept for Add, Screen and
    // Multiply so their pixels do not move.
    let c_old = raw * lvl * L.opacity;
    let c = raw * lvl * L.gain;
    var d = vec3<f32>(0.0);
    if ((L.flags & 2u) == 0u) {
        d = textureSample(dst, samp, in.uv).rgb;
    }
    var mm = 1.0;
    if (L.matte != 0u) {
        var mg = 1.0;
        if ((L.flags & 16u) != 0u) {
            mg = textureSampleLevel(mstate, samp, vec2<f32>(0.5), 0.0).r;
        }
        var v = from_light(textureSample(mtex, samp, in.uv).rgb * mg, L.matte_lo, L.matte_soft);
        if (L.matte == 2u) {
            v = 1.0 - v;
        }
        mm = mix(1.0, v, clamp(L.matte_level, 0.0, 1.0));
    }
    var cov = 1.0;
    if (L.key == 1u) {
        cov = from_light(c, L.key_lo, L.key_soft);
    }
    let k = cov * mm;
    var out: vec3<f32>;
    switch (L.blend) {
        case 0u: {
            out = d + c_old * k;
        }
        case 1u: {
            out = c * L.mix * mm + d * (1.0 - clamp(cov * L.mix * mm, 0.0, 1.0));
        }
        case 2u: {
            out = d + c_old * k * clamp(vec3<f32>(1.0) - d, vec3<f32>(0.0), vec3<f32>(1.0));
        }
        case 3u: {
            let m = clamp(raw * lvl, vec3<f32>(0.0), vec3<f32>(1.0));
            out = d * mix(vec3<f32>(1.0), m, clamp(L.opacity * k, 0.0, 1.0));
        }
        default: {
            out = mix(d, blended(L.blend, d, c), clamp(L.mix * k, 0.0, 1.0));
        }
    }
    return vec4<f32>(max(out, vec3<f32>(0.0)), 1.0);
}
