// Shared prelude, prepended to every shader by shaders.rs.

struct FsIn {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// Fullscreen triangle.
fn fullscreen_vertex(vi: u32) -> FsIn {
    var out: FsIn;
    let x = f32(i32(vi & 1u) * 4 - 1);
    let y = f32(i32(vi >> 1u) * 4 - 1);
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x, -y) * 0.5 + 0.5;
    return out;
}

// Interleaved gradient noise (Jimenez 2014): cheap, well distributed.
fn ign(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(0.06711056 * p.x + 0.00583715 * p.y));
}

// Hash helpers.
fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let h = hash21(p);
    return vec2<f32>(h, hash21(p + h + 7.13));
}

// Post / tonemap params (post.rs::PostParams).
struct PostParams {
    exposure: f32,
    bloom: f32,
    grain: f32,
    time: f32,
    dt: f32,
    flags: u32,       // bit0 (1): auto exposure, bit1 (2): reduce flashing
    flash_rise: f32,  // reduce flashing: max brightness rise factor per second is 1 + flash_rise
    dark: f32,        // the finished picture dimmed toward black, 0..1 (a scene arriving)
    saturation: f32,  // before the tonemapper, 1 = as rendered
    look: u32,        // 0 film (AgX), 1 neon (hue-preserving)
    _pad1a: u32,
    _pad1b: u32,
};

// Layer compositor / meter params (director.rs::LayerParams).
struct LayerParams {
    opacity: f32,     // mix x gain (the product Add, Screen and Multiply use)
    dt: f32,
    flags: u32,       // bit0 (1): apply the layer's levelling gain; bit1 (2): first layer (nothing beneath); bit2 (4): level by the bright part only; bit3 (8): a shared space; bit4 (16): the matte layer is levelled
    blend: u32,       // settings::Blend as u32 (0 add, 1 normal, 2 screen, 3 multiply, 4.. ADR-0008)
    gain: f32,        // 2^brightness (with a space's weight)
    mix: f32,         // opacity with its fade
    key: u32,         // 0 full, 1 light
    key_lo: f32,      // the light key's threshold and softness, in lit averages
    key_soft: f32,
    matte: u32,       // 0 none, 1 light, 2 inverse light
    matte_lo: f32,
    matte_soft: f32,
    matte_level: f32, // the matte layer's fade level
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

// Layer modifier params (director.rs::ModParams, 80 bytes). Each modifier
// shader documents what it reads from p0..p3.
struct ModParams {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    p0: vec4<f32>,
    p1: vec4<f32>,
    p2: vec4<f32>,
    p3: vec4<f32>,
};
