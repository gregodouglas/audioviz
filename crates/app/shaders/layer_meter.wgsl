// Layer meter, stage 2: a 1x1 state texture per layer, ping-ponged.
//   r = levelling gain, slewed over ~1.5 s, so each layer arrives at the mix
//       at a comparable brightness and opacity is the actual mix ratio.
//   g = the measured lit-area mean, for diagnostics.
//   a = 1 once something lit has been measured. Until then (a layer still
//       building, a visual drawing nothing) the gain is not touched: on an
//       empty picture it would run up to its limit, and the first frames
//       that came in were blown out for seconds while it came back down.
// It brings an overbright layer down quickly (0.3 s, as an eye does) and
// lifts a dim one slowly (1.5 s), so the music's swells stay swells.
// The target is the mean over the *lit* part of the picture, not the whole
// frame: a sparse layer (a few dots, a thin trace) has a tiny frame mean and
// a mean-based gain would either blow it out or never reach it.
// The 1024 blocks are summed in two passes before this one, one thread a
// column (layer_meter_max.wgsl, layer_meter_sum.wgsl, ADR-0008): one thread
// over all of them cost about 0.34 ms a layer, all of it waiting on reads.
// Bindings: 0 = the column sums (32x1: r sum, g lit blocks), 3 = previous
// state.

@group(0) @binding(0) var cols: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> L: LayerParams;
@group(0) @binding(3) var prev_state: texture_2d<f32>;

const LIT_TARGET: f32 = 0.06;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> FsIn {
    return fullscreen_vertex(vi);
}

@fragment
fn fs_main(in: FsIn) -> @location(0) vec4<f32> {
    var sum = 0.0;
    var lit = 0.0;
    for (var c = 0; c < 32; c++) {
        let v = textureLoad(cols, vec2<i32>(c, 0), 0);
        sum += v.r;
        lit += v.g;
    }
    // Mean over lit blocks; a near-empty frame counts as a few blocks so the
    // gain does not run away on a single pixel.
    let mean = sum / max(lit, 4.0);
    let prev = textureSampleLevel(prev_state, samp, vec2<f32>(0.5), 0.0);
    if (sum <= 1e-6) {
        // Nothing lit: hold (and stay unmeasured until something is).
        return vec4<f32>(prev.r, 0.0, 0.0, prev.a);
    }
    let want = clamp(LIT_TARGET / max(mean, 1e-7), 0.05, 10000.0);
    let rate = 1.0 - exp(-L.dt / select(1.5, 0.3, want < prev.r));
    let gain = select(mix(prev.r, want, rate), want, prev.r <= 0.0 || prev.a < 0.5);
    return vec4<f32>(gain, mean, lit / 1024.0, 1.0);
}
