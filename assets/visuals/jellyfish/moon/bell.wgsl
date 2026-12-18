// Interpolate integer-hashed lattice values. The same corner must be
// identical from all four cells, even when the driver fuses a multiply
// and add on one path through the fragment shader.
fn lattice(p: vec2<u32>) -> f32 {
    var h = p.x * 0x9e3779b9u + p.y * 0x85ebca6bu;
    // lowbias32 by Chris Wellons (Hash Function Prospector, Unlicense).
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32(h ^ (h >> 16u)) / 4294967296.0;
}

fn tissue_noise(p: vec2<f32>) -> f32 {
    let i = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
    let u = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    let a = mix(lattice(i), lattice(i + vec2<u32>(1u, 0u)), u.x);
    let b = mix(lattice(i + vec2<u32>(0u, 1u)), lattice(i + vec2<u32>(1u)), u.x);
    return mix(a, b, u.y);
}

fn mottle(p: vec2<f32>, octaves: u32) -> f32 {
    let turn = mat2x2<f32>(vec2<f32>(1.6, -1.3), vec2<f32>(1.3, 1.6));
    let q = turn * p + 13.0;
    let n = 2.0 * tissue_noise(p) + tissue_noise(q);
    if (octaves == 2u) {
        return n / 3.0;
    }
    return (n + 0.5 * tissue_noise(turn * q)) / 3.5;
}

// The line of sight through a curved wall. Fit concentric arcs to the
// two skins locally. A grazing ray misses the inner skin entirely. Each
// outer hit contributes half of the chord, less the clear space inside.
// Smooth the transition over the variation in thickness across the ray.
fn jelly_path(L: Look, h: f32) -> f32 {
    // Limit the local fit on flat or flaring parts of the skirt.
    let r = 1.0 / clamp(abs(L.curvature), 0.45, 6.0);
    let half = r * L.face;
    let gap = max(2.0 * r - h, 0.0) * h;
    let d = half * half - gap;
    let inner = sqrt(max(0.5 * (d + sqrt(d * d + 0.08 * gap * gap)), 0.0));
    return max(half - inner, 0.0);
}

fn bell_shade(J: Jelly, k: u32, L: Look) -> vec4<f32> {
    let P = params();
    let hue = hue_of(J);
    let body = tone(BODY, hue);
    let ice = tone(LIGHT, hue);
    let s = L.s;
    let seed = J.size * 23.0;
    let fibres = mix(0.5, tissue_noise(L.plan * 98.0 + seed), keep_detail(85.0 * L.fp));
    let mottling = mottle(L.plan * 8.0 + seed, 3);
    let tissue = mix(0.5, mottling, keep_detail(L.fp * 13.0)) + 0.23 * (fibres - 0.5);
    let front = smoothstep(-0.62, 0.62, L.near);
    let light = 0.43 + 0.78 * L.top;
    let thickness = bell_thickness(bell_of(MOON), s);
    var c = vec3<f32>(0.0);
    if (!L.inner) {
        let path = jelly_path(L, thickness * (0.66 + 0.67 * tissue));
        let scatter_ = 1.0 - exp(-path * 2.5);
        let blue = mix(body, ice, 0.18 * L.top * scatter_);
        let lit = (0.21 + 1.46 * tissue) * light * (0.49 + 0.93 * front);
        c = shown(L_GLASS, blue * scatter_ * 0.198 * lit);
        // The key is broad overhead, broken into streaks of sky on the
        // wet skin. The translucent edge only flares where it catches it.
        let r = L.reflection;
        let streak = r.x + 0.3 * r.z + 0.09 * (fibres - 0.5);
        let stripe = exp(-19.0 * abs(streak - 0.27)) + 0.68 * exp(-13.0 * abs(streak + 0.55));
        let sky = L.sky * (0.32 + stripe * 1.45 + 0.46 * tissue);
        let edge = fresnel(L.face, 2.8) * (0.082 + 0.62 * sky);
        let margin = smoothstep(0.81, 1.0, s);
        let seam = thin_line(abs(0.991 - s + (fibres - 0.5) * 0.02), 0.021, L.fs);
        let skirt = (margin * 0.055 + seam * 1.23) * (0.06 + tissue + fibres * fibres * 1.84)
            * (0.24 + 0.7 * front + sky);
        let fade = smoothstep(1.0, 0.993, s);
        c += shown(L_EDGES, mix(body, ice, 0.57) * (edge + skirt) * fade);
        c += shown(L_SHEEN, mix(ice, tone(ARMS_C, hue), 0.6) * (L.sheen * 0.62 + sky * 0.22 * front));
    } else {
        let zone = smoothstep(0.28, 0.8, s) * smoothstep(1.0, 0.94, s);
        let clear = smoothstep(0.0, 0.44, L.face);
        // Small fluctuations of the water light focused under the
        // dome, strongest where it turns down towards the skirt.
        let ripple = mottle(L.plan * 4.5 + seed, 3);
        let focus = exp(-27.0 * abs(s - 0.68 + 0.42 * (ripple - 0.5)));
        c = shown(L_INNER, ice * focus * clear * (0.012 + 0.13 * L.sky) + body * (0.005 + 0.03 * tissue) * light * zone * clear);
        let stroke = shown(L_STROKE, ice * zone * pow(max(L.squeeze, 0.0), 1.5) * 0.081 * clear);
        c += diffuse(stroke, STROKE_DIFFUSES, P.body);
    }
    return vec4<f32>(c * P.body + moon_light(J, L) * P.light, 0.0);
}

// Moon jelly. Outer skin: warts (clusters of stinging cells) and the eight
// rhopalia, bright beads in the notches that sparkle on the hi-hats. Inner
// skin, what shows through the glass: the stomach, sixteen radial canals (the
// eight under the rhopalia forking three times on the way out) joining the
// ring canal, and the fine striation of the swimming muscle.
fn moon_light(J: Jelly, L: Look) -> vec3<f32> {
    let hue = hue_of(J);
    let body = tone(BODY, hue);
    let seed = vec2<f32>(J.hue * 13.0, J.size * 17.0);
    let s = L.s;
    let ang = L.th * TAU;
    // Luminescence swells and ebbs: loud music brightens it less and less.
    let glow = soft(J.glow);
    let flash = soft(flash_of(J));
    if (!L.inner) {
        // The warts (clusters of stinging cells): tiny, uneven in size and
        // light, few near the crown and thicker toward the margin.
        let w = cells(L.plan * 70.0 + seed, 1.0, 0.0);
        let size = 0.098 + 0.098 * fract(w.z * 7.3);
        let many = mix(0.85, 0.35, smoothstep(0.2, 0.9, s));
        let wart = smoothstep(size, size * 0.3, w.x) * step(many, w.z) * (0.4 + 0.6 * fract(w.z * 13.1)) * keep_detail(L.fp * 70.0);
        var c = shown(L_MARKS, mix(body, vec3<f32>(1.0), 0.3) * wart * 0.14);
        let x = fract(L.th * 8.0);
        let d = vec2<f32>(min(x, 1.0 - x) / 8.0 * TAU * s, 1.0 - s - 0.02);
        let rh = max(exp(-dot(d, d) / (0.012 * 0.012)) - 0.02, 0.0);
        // Each rhopalium's pigment spot (warm, small) and the hood of jelly
        // over its notch, a faint arc just inside it.
        let spot = exp(-dot(d - vec2<f32>(0.0, 0.006), d - vec2<f32>(0.0, 0.006)) / (0.004 * 0.004));
        // (Its own warm pigment on a natural body; the palette's light otherwise.)
        let pigment = select(tone(LIGHT, hue), vec3<f32>(1.0, 0.55, 0.25), natural_bodies() > 0.5);
        c += shown(L_MARKS, pigment * spot * 0.25 * (1.0 + glow));
        c += shown(L_MARKS, body * thin_line(abs(length(d) - 0.03), 0.003, L.fp) * smoothstep(0.0, 0.01, d.y + 0.01) * 0.12);
        c += diffuse(shown(L_MARKS, mix(tone(LIGHT, hue), vec3<f32>(1.0), 0.5) * rh * (1.0 + 1.2 * glow + 2.5 * flash)), POINTS_DIFFUSE, params().light);
        return c;
    }
    let gon = tone(ORGANS, hue);
    let canal = mix(body, tone(ARMS_C, hue), 0.4);
    let q = L.plan;
    let fq = L.fp;
    var c = vec3<f32>(0.0);
    // The stomach in the middle: four lobes (the gastric pouches) reaching
    // toward the gonads, a faint milky fill inside a clearer outline.
    let lobe = 0.13 * (1.0 + 0.35 * cos(ang * 4.0 - 3.14159));
    let lace = mottle(q * 43.0 + seed, 2);
    let sd = s - lobe - 0.047 * (lace - 0.5);
    c += shown(L_ORGANS, mix(body, gon, 0.4) * (smoothstep(0.0, -0.06, sd) * 0.14 + thin_line(abs(sd), 0.034, fq) * 0.17));
    // Milky gastric pouches behind the raised gonads, a clearer pit in
    // each. Only the nearest quarter can reach this pixel.
    let off = abs(q) - vec2<f32>(0.177);
    let irregular = (tissue_noise(q * 28.0 + seed) - 0.5) * 0.036;
    let pouch = length(off) + irregular;
    let haze = exp(-170.0 * (pouch - 0.122) * (pouch - 0.122));
    c += shown(L_ORGANS, mix(canal, gon, 0.15) * haze * (0.076 + 0.069 * glow + 0.15 * lace * lace));
    // Sixteen radial canals from the stomach out to the ring canal. The
    // eight under the rhopalia and between them (per- and interradial)
    // branch again and again on the way out, each branch wandering its own
    // way, into a fan of fine twigs that join the ring canal; the eight
    // between those (adradial) run out unbranched.
    let span = smoothstep(0.22, 0.41, s) * smoothstep(0.99, 0.94, s);
    // Let each successive fork fan out in angle. Spread slowly past
    // the fork so there is no seam between the parent and its branches.
    let u8 = L.th * 8.0;
    let k8 = floor(u8 + 0.5);
    let id = (k8 % 8.0) * 7.0 + J.size * 19.0;
    let ripple = (mottle(q * 32.0 + seed, 2) - 0.5) * keep_detail(31.0 * fq);
    let wander = (tissue_noise(vec2<f32>(s * 8.0, id)) - 0.5) * 0.052 + ripple * 0.021;
    var x = (u8 - k8) * TAU / 8.0 + wander;
    var w = 0.014;
    var branch = 0.0;
    for (var lvl = 0u; lvl < 3u; lvl++) {
        let r = lattice(vec2<u32>(u32(id * 64.0) + u32(branch), lvl));
        let start = 0.28 + 0.16 * f32(lvl) + 0.083 * r;
        let grow = smoothstep(start, start + 0.24, s);
        branch = branch * 2.0 + select(0.0, 1.0, x > 0.0);
        let bend = tissue_noise(vec2<f32>(s * 9.0, branch * 3.1 + id)) - 0.5;
        x = abs(x) - (0.164 + r * 0.023) * exp2(-f32(lvl)) * grow + bend * 0.021 * grow;
        w *= mix(1.0, 0.79, grow);
    }
    let xa = (fract(u8) - 0.5) * TAU / 8.0 + ripple * 0.024
        + (tissue_noise(vec2<f32>(s * 8.0, floor(u8) + seed.x)) - 0.5) * 0.045;
    let dist = min(abs(xa), abs(x)) * s;
    let twigs = thin_line(dist, w, fq) + 0.4 * thin_line(dist, w * 2.7, fq);
    let ring = thin_line(abs(s - 0.973 - ripple * 0.01), 0.019, L.fs);
    let veins = (0.1 + 0.055 * glow + ripple * 0.11) * (0.52 + 0.69 * tissue_noise(q * 15.0 + seed));
    c += shown(L_CANALS, canal * (twigs * span * veins + 0.12 * ring));
    // Fine stinging-cell clusters just inside the ring canal.
    let bx = abs(fract(L.th * 160.0 + 0.5) - 0.5) / 160.0 * TAU * s;
    let bulbs = thin_line(length(vec2<f32>(bx, 1.0 - s - 0.012)), 0.006, fq);
    c += shown(L_MARKS, tone(STRANDS_C, hue) * bulbs * 0.47 * (0.4 + 0.6 * hash21(vec2<f32>(floor(L.th * 160.0 + 0.5), J.hue * 3.0))));
    // The swimming muscle: a fine, broken striation in the outer bell, its
    // fibres short and wavering, so it reads as tissue, not as rings. It
    // brightens only a little on the squeeze (the stroke's light is the
    // soft glow in bell_shade); lit hoops looked like a grid.
    let freq = 68.0;
    let warp = (tissue_noise(vec2<f32>(L.th * 40.0, s * 6.0) + seed) - 0.5) * 0.012;
    let fibres = smoothstep(0.35, 0.75, tissue_noise(vec2<f32>(L.th * 260.0, s * 30.0) + seed));
    let even = 0.4 + 1.2 * mottle(vec2<f32>(s * 25.0, L.th * 9.0) + seed, 2);
    let bands = mix(pow(0.5 + 0.5 * cos((s + warp) * TAU * freq), 6.0) * even * fibres, 0.12, clamp(L.fs * freq * 1.5, 0.0, 1.0));
    let zone = smoothstep(0.4, 0.5, s) * smoothstep(0.92, 0.85, s);
    c += shown(L_STROKE, body * bands * zone * (0.024 + 0.045 * max(L.squeeze, 0.0)));
    return c;
}
