// Add the light behind the nearest lens to the foreground. Its map
// holds the displacement in pixels, view depth and fraction absorbed.
@group(0) @binding(0) var behind: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(3) var lenses: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> FsIn {
    return fullscreen_vertex(vi);
}

@fragment
fn fs_main(in: FsIn) -> @location(0) vec4<f32> {
    let p = vec2<i32>(in.pos.xy);
    let l = textureLoad(lenses, p, 0);
    if (l.z == 0.0) {
        return vec4<f32>(textureLoad(behind, p, 0).rgb, 0.0);
    }
    let size = vec2<f32>(textureDimensions(behind));
    let q = in.pos.xy + l.xy;
    // Fade to the straight ray where the displaced sample would leave
    // the frame or cross a silhouette into a different depth partition.
    let dist = min(q, size - q);
    let border = smoothstep(0.5, 3.0, min(dist.x, dist.y));
    let z = textureSampleLevel(lenses, samp, q / size, 0.0).z;
    let same = 1.0 - smoothstep(0.04, 0.12, abs(z / l.z - 1.0));
    let uv = (in.pos.xy + l.xy * (same * border)) / size;
    let c = textureSampleLevel(behind, samp, uv, 0.0).rgb;
    return vec4<f32>(c * (1.0 - l.w), 0.0);
}
