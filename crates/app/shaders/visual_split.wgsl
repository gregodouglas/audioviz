// Appended to the shared-space triangle, picture and line shaders.
// Split each contribution at the first refracting surface. Comparing depth
// after the lights have added would leave holes wherever a nearer strand
// crosses the lens. Keep the glow together for the two broad blurs.
@group(1) @binding(1) var lens_map: texture_2d<f32>;

struct SplitOut {
    @location(0) behind: vec4<f32>,
    @location(1) light: vec4<f32>,
    @location(2) front: vec4<f32>,
};

fn split_light(o: SpaceOut, pixel: vec2<f32>, depth: f32) -> SplitOut {
    let z = textureLoad(lens_map, vec2<i32>(pixel), 0).z;
    // Leave the lens's own light in front. Allow for half precision
    // and fade as something moves across the surface.
    let near = select(0.0, 1.0 - smoothstep(1.0006, 1.004, depth / max(z, 1e-5)), z > 0.0 && depth > 0.0);
    let c = o.colour;
    // Both pictures inherit the same coverage, so their sum still
    // composites like the original, even for a part that covers.
    return SplitOut(vec4<f32>(c.rgb * (1.0 - near), c.a), o.light, vec4<f32>(c.rgb * near, c.a));
}
