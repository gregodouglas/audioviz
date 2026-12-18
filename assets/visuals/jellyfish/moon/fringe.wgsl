// Two samples per link plus the tip and a break (32 points per strand).
// Lines have a one-pixel floor. Conserve the light of a finer filament
// by scaling its radiance by the fraction of that pixel it occupies.
fn point(i: u32) -> LinePoint {
    let per = SEG * 2u;
    let j = i / (per * STRANDS);
    let s = i / per % STRANDS;
    let k = i % per;
    let J = jelly_at(j);
    let n = strand_count();
    var q: LinePoint;
    if (j >= jelly_count() || s >= n || k == per - 1u || J.age < 2.5) {
        return q;
    }
    let cam = the_camera();
    let base = STRAND0 + (j * STRANDS + s) * SEG;
    let curve = chain_curve(base, SEG, 0.5 * f32(k));
    let root = to_world(J, strand_root(j, s, n).pos);
    let pos = curve.pos + (root - item(base).xyz) * (1.0 - smoothstep(0.0, 5.0, f32(k)));
    let pr = project(cam, pos);
    let u = f32(k) / f32(per - 2u);
    let r = creature_hash(f32(s), 26.0 + f32(j));
    let px = pr.z * radius(J) * 0.5 * min(V.resolution.x, V.resolution.y);
    let bulb = exp(-u * 24.0);
    let width = px * (0.00071 + 0.00123 * r) * (1.0 - 0.86 * u + 1.34 * bulb);
    q.pos = pr.xy;
    q.depth = to_camera(cam, pos).z;
    q.width = width;
    let near = smoothstep(-0.8, 0.65, (to_camera(cam, J.pos).z - q.depth) / radius(J));
    let grain = mix(1.0, 0.55 + tissue_noise(vec2<f32>(u * 19.0, r * 50.0)), smoothstep(130.0, 460.0, px));
    let light = (0.32 + 0.68 * near) * (0.32 + 0.68 * r) * (0.5 + 0.5 * abs(curve.dir.y));
    let wave = mix(exp(-pow(abs(u - J.prev * 1.4) / 0.17, 2.0)),
                   exp(-pow(abs(u - J.since * 1.4) / 0.17, 2.0)), stroke_handover(J));
    let hue = hue_of(J);
    let c = tone(STRANDS_C, hue) * (0.145 + 0.14 * soft(J.glow) + 0.39 * bulb) + tone(LIGHT, hue) * wave * 0.25;
    let fade = min(width, 1.0) * (1.0 - 0.86 * u) * (0.55 + 0.45 * r);
    q.colour = shown(L_TENTACLES, water(c * grain * light * fade * params().glow, q.depth, cam.dist - 1.0, natural_bodies()));
    return q;
}
