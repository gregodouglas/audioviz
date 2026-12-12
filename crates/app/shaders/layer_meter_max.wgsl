// Layer meter, stage 2a (ADR-0008): the brightest block of each column of
// the 32x32 grid the meter reads (layer_meter.wgsl), one thread a column,
// into a 32x1 texture. Only levelling by the bright part (flag bit 2) reads
// it, for the frame's top; the meter was one thread over all 1024 blocks
// (twice for the bright part), about 0.34 ms a layer in latency alone.
// Bindings: 0 = the 1/8 downsample.

@group(0) @binding(0) var small_tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> L: LayerParams;
@group(0) @binding(3) var unused_tex: texture_2d<f32>;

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
    var top = 0.0;
    if ((L.flags & 4u) != 0u) {
        for (var y = 0; y < 32; y++) {
            top = max(top, block(x, y));
        }
    }
    return vec4<f32>(top, 0.0, 0.0, 1.0);
}
