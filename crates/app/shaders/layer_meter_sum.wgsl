// Layer meter, stage 2b (ADR-0008): each column of the 32x32 grid summed
// over its lit blocks, one thread a column, into a 32x1 texture: r = the
// sum of the lit blocks' brightness, g = how many are lit. "Lit" is as
// layer_meter.wgsl always counted it: above 1e-6, or with flag bit 2 above
// a share of the frame's brightest block (from the column maxima).
// Bindings: 0 = the 1/8 downsample, 3 = the column maxima (32x1).

@group(0) @binding(0) var small_tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> L: LayerParams;
@group(0) @binding(3) var col_max: texture_2d<f32>;

// As layer_meter.wgsl had them.
const BRIGHT_PART: f32 = 1.0 / 32.0;
const SPACE_PART: f32 = 1.0 / 8.0;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> FsIn {
    return fullscreen_vertex(vi);
}

fn block(x: i32, y: i32) -> f32 {
    let uv = (vec2<f32>(f32(x), f32(y)) + 0.5) / 32.0;
    let c = textureSampleLevel(small_tex, samp, uv, 0.0).rgb;
    return max(c.r, max(c.g, c.b));
}

@fragment
fn fs_main(in: FsIn) -> @location(0) vec4<f32> {
    let x = i32(in.pos.x);
    var floor_m = 1e-6;
    if ((L.flags & 4u) != 0u) {
        var top = 0.0;
        for (var c = 0; c < 32; c++) {
            top = max(top, textureLoad(col_max, vec2<i32>(c, 0), 0).r);
        }
        floor_m = max(top * select(BRIGHT_PART, SPACE_PART, (L.flags & 8u) != 0u), 1e-6);
    }
    var sum = 0.0;
    var lit = 0.0;
    for (var y = 0; y < 32; y++) {
        let m = block(x, y);
        let on = m > floor_m;
        sum += select(0.0, m, on);
        lit += select(0.0, 1.0, on);
    }
    return vec4<f32>(sum, lit, 0.0, 1.0);
}
