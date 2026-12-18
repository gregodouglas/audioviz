// The glass species' bells (the luminous model): light from the jelly
// itself, more where the eye looks through more of it (glass) and where the
// skin is seen edge on, shaped by the light from above and glowing when the
// eye looks up through it; the inner skin lights as the swimming muscle
// squeezes, the light rising from the crown to the margin with the stroke.
// On top, each species' own organs and light. The glass is clear: it covers
// nothing.

fn bell_shade(J: Jelly, k: u32, L: Look) -> vec4<f32> {
    return vec4<f32>(bell_look(J, k, L), 0.0);
}

// How deep the lappets cut into the margin (in s) where they are painted:
// a bell of sixteen or more, too many for the mesh's sectors to round.
const LAPPET_DEPTH: f32 = 0.05;

// The painted lappets of species k: how many round the margin, and how deep
// (0: none).
fn lappets(k: u32) -> vec2<f32> {
    let b = bell_of(k);
    return select(vec2<f32>(0.0), vec2<f32>(b.lobes, LAPPET_DEPTH), b.lobes >= 16.0);
}

fn bell_look(J: Jelly, k: u32, L: Look) -> vec3<f32> {
    let P = params();
    let sp = species_of(k);
    let b = bell_of(k);
    let hue = hue_of(J);
    // A little dimmer through the thick middle, brighter toward the rim.
    let body = body_colour(k, L, tone(BODY, hue) * mix(0.85, 1.05, smoothstep(0.2, 1.0, L.s)));
    let lit = 0.55 + 0.45 * L.top;
    let seed = vec2<f32>(J.hue * 13.0, J.hue * 7.0);
    // Lappets finer than the mesh can shape are cut here instead: rounded
    // scallops meeting in notches, the pixels beyond them left out (with
    // two or three sectors each the mesh drew them as saw teeth).
    var rim_s = 1.0;
    var cut = 1.0;
    let lp = lappets(k);
    if (lp.y > 0.0) {
        let x = fract(L.th * lp.x) * 2.0 - 1.0;
        rim_s = 1.0 - lp.y * (1.0 - sqrt(max(1.0 - x * x, 0.0)));
        cut = smoothstep(rim_s + L.fs, rim_s - L.fs, L.s);
    }
    var c = vec3<f32>(0.0);
    if (!L.inner) {
        // The jelly is not quite even: a soft mottling through it, and faint
        // fibres running out from the crown (noise of the direction out, so
        // it has no seam).
        let out = L.plan / max(L.s, 1e-3);
        let fibres = 0.9 + 0.15 * noise(out * 26.0 + vec2<f32>(L.s * 3.0, J.hue * 11.0)) * keep_detail(L.fp * 26.0 / max(L.s, 0.05));
        let tissue = (0.75 + 0.5 * fbm(L.plan * 6.0 + seed, 3)) * fibres;
        let rimzone = select(smoothstep(0.1, 0.7, L.s), 1.0, k == COMB);
        // The jelly scatters the light through it (more, and whiter, where
        // the eye looks through more of it); its wet skin, seen edge on,
        // mirrors the bright water above where the reflection looks up and
        // stays dark where it looks down.
        let edge = mix(body, vec3<f32>(1.0), 0.3 * L.sky) * sp.edge * fresnel(L.face, 4.0) * rimzone * (0.35 * lit + 0.9 * L.sky);
        // Pigment in the jelly: less of its light comes through there.
        let pigment = bell_pigment(J, k, L, b);
        c = shown(L_GLASS, body * sp.glass * scatter(L.face, bell_thickness(b, L.s), sp.density) * tissue * lit * pigment) + shown(L_EDGES, edge);
        // The light above on the wet skin: a glint sliding over the dome as it
        // turns, and the thin skin glowing when the eye looks up through it.
        c += shown(L_SHEEN, mix(body, vec3<f32>(1.0), 0.55) * L.sheen * 0.45);
        if (k != COMB) {
            // The thin margin glows, brightest on the lobes.
            let lobe = select(1.0, 0.5 - 0.5 * cos(fract(L.th * b.lobes) * TAU), b.lobes > 0.0);
            c += shown(L_EDGES, body * thin_line(abs(rim_s - L.s), 0.012, L.fs) * (0.5 + 0.5 * lobe) * 0.9);
        }
    } else {
        c = shown(L_INNER, body * (0.012 + 0.08 * fresnel(L.face, 2.5) + 0.012 * fbm(L.plan * 10.0 + seed, 3)) * lit);
        c += shown(L_SHEEN, mix(body, vec3<f32>(1.0), 0.4) * L.sheen * 0.06);
        // The stroke's light: the swimming muscle in the outer bell glows as it squeezes.
        let zone = smoothstep(0.3, 0.45, L.s) * smoothstep(0.97, 0.88, L.s);
        let stroke = shown(L_STROKE, tone(LIGHT, hue) * zone * pow(max(L.squeeze, 0.0), 1.5) * sp.stroke_light * 0.22);
        c += diffuse(stroke, STROKE_DIFFUSES, P.body);
    }
    var own = vec3<f32>(0.0);
    if (layer_on(select(L_MARKS, L_ORGANS, L.inner))) {
        own = own_light(J, k, L);
    }
    return (c * P.body + own * P.light) * cut;
}

fn body_colour(k: u32, L: Look, body: vec3<f32>) -> vec3<f32> {
    return body;
}

// A sea nettle's stripes are pigment in the jelly: darker bands where less
// of its golden light comes through; an atolla's pedalia are thicker jelly.
fn bell_pigment(J: Jelly, k: u32, L: Look, b: Bell) -> f32 {
    if (k == NETTLE) {
        return 1.0 - 0.65 * nettle_stripes(J, L);
    }
    if (k == ATOLLA) {
        return atolla_pedalia(L, b);
    }
    return 1.0;
}

fn own_light(J: Jelly, k: u32, L: Look) -> vec3<f32> {
    switch (k) {
        case 1u: { return nettle_light(J, L); }
        case 2u: { return crystal_light(J, L); }
        case 3u: { return atolla_light(J, L); }
        default: { return comb_light(J, L); }
    }
}

// Sea nettle's sixteen stripes, 0..1: radiating from the crown, widening
// toward the margin, wavering a little, faded to their average where they
// would be finer than a pixel.
fn nettle_stripes(J: Jelly, L: Look) -> f32 {
    let s = L.s;
    let a = L.th * TAU + 0.07 * (noise(vec2<f32>(s * 5.0, J.hue * 9.0 + L.th * 16.0)) - 0.5);
    let width = mix(0.6, 1.0, s);
    let stripes = pow(0.5 + 0.5 * cos(a * 16.0), 5.0 / width) * smoothstep(0.08, 0.35, s) * (0.6 + 0.4 * s);
    let aa = mix(1.0, 0.35, clamp(L.fp * 16.0 * 1.5, 0.0, 1.0));
    return mix(0.35, stripes, aa);
}

// Sea nettle. Outer skin: sixteen stripes of dark pigment radiating from
// the crown (bell_look darkens the jelly under them), which glow with the
// mids and flash on its onsets, and a speckle of photophores. Inner: four
// frilled gonads.
fn nettle_light(J: Jelly, L: Look) -> vec3<f32> {
    let hue = hue_of(J);
    let s = L.s;
    if (!L.inner) {
        var c = diffuse(tone(ORGANS, hue) * nettle_stripes(J, L) * (0.06 + 0.9 * J.glow + 1.2 * flash_of(J)), PATTERN_DIFFUSES, params().light);
        c += diffuse(tone(LIGHT, hue) * photophores(L.plan, 70.0, 0.3, V.time, L.fp) * 0.3 * (0.5 + J.glow), POINTS_DIFFUSE, params().light);
        return c;
    }
    var g = 0.0;
    for (var n = 0u; n < 4u; n++) {
        let a = (f32(n) + 0.5) * 1.5708;
        let off = L.plan - vec2<f32>(cos(a), sin(a)) * 0.34;
        let r = 0.13 + 0.03 * (noise(off * 18.0 + f32(n) * 5.0) - 0.5);
        g += smoothstep(r, r - 0.05, length(off));
    }
    return diffuse(tone(ORGANS, hue) * g * 0.15 * (0.5 + J.glow), ORGANS_DIFFUSE, params().light);
}

// Crystal jelly. Inner skin: a big round stomach in the middle, and from
// its rim a hundred hair-thin radial canals, each wavering its own way, a
// wavy whitish gonad along the outer half of each. Outer: a ring of tiny
// green photocytes, one at the end of each canal, faint at rest, flashing
// on strong low onsets, the flash running round.
fn crystal_light(J: Jelly, L: Look) -> vec3<f32> {
    let hue = hue_of(J);
    let s = L.s;
    let u = L.th * 96.0;
    let k = floor(u + 0.5);
    let along = (fract(u + 0.5) - 0.5) / 96.0 * TAU * s;
    if (L.inner) {
        let dx = abs(along + (noise(vec2<f32>(s * 6.0, k * 3.1)) - 0.5) * 0.006 * s);
        let canals = thin_line(dx, 0.0028, L.fp) * smoothstep(0.32, 0.38, s) * smoothstep(0.98, 0.94, s);
        // (Each gonad its own wave: one wave for all drew a fishbone moire.)
        let wave = 0.003 * (noise(vec2<f32>(s * 30.0, k * 5.7)) - 0.5) * 2.0;
        let thick = 0.006 * (0.5 + noise(vec2<f32>(s * 25.0, k * 2.3)));
        let gonads = thin_line(abs(dx + wave * smoothstep(0.5, 0.6, s)), thick, L.fp) * smoothstep(0.5, 0.6, s) * smoothstep(0.88, 0.8, s);
        let stomach = thin_line(abs(s - 0.33), 0.006, L.fs) * 0.6 + smoothstep(0.34, 0.25, s) * 0.06;
        return tone(ORGANS, hue) * (canals * 0.22 + stomach * 0.3) * (0.4 + J.glow) + diffuse(mix(tone(ORGANS, hue), vec3<f32>(1.0), 0.4) * gonads * 0.3 * (0.4 + J.glow), ORGANS_DIFFUSE, params().light);
    }
    let d = vec2<f32>(along, 1.0 - s - 0.025);
    let dots = exp(-dot(d, d) / (0.008 * 0.008));
    let ring = smoothstep(0.9, 0.97, s) * smoothstep(1.0, 0.98, s) * 0.06;
    let flash = flash_of(J);
    let run = exp(-fract(L.th - J.pa) * 6.0) * flash;
    return diffuse(tone(LIGHT, hue) * (dots + ring) * (1.2 + 2.0 * J.glow + 5.0 * flash + 4.0 * run), POINTS_DIFFUSE, params().light);
}

// Atolla's jelly below the coronal groove: a ring of thick pedalia, one
// to each lappet, ridges of thicker jelly with furrows between (a factor on
// the light through it), evened out where they would be finer than a pixel.
fn atolla_pedalia(L: Look, b: Bell) -> f32 {
    let zone = smoothstep(b.groove_at + 0.04, b.groove_at + 0.12, L.s);
    let x = fract(L.th * b.lobes) * 2.0 - 1.0;
    let ridge = 1.0 - x * x;
    let aa = keep_detail(L.fp * b.lobes);
    return mix(1.0, mix(0.85, 0.45 + 0.8 * ridge, aa), zone);
}

// Atolla. Outer skin: the coronal groove's edges and twenty lappet dots; on
// a drop the blue alarm pinwheel spins round the rim. Inner: the red cross
// of the stomach.
fn atolla_light(J: Jelly, L: Look) -> vec3<f32> {
    let hue = hue_of(J);
    let s = L.s;
    let b = bell_of(ATOLLA);
    if (L.inner) {
        let st = smoothstep(0.35, 0.1, s * (1.0 + 0.4 * cos(L.th * TAU * 4.0)));
        return diffuse(tone(ORGANS, hue) * st * 0.3 * (0.5 + J.glow), ORGANS_DIFFUSE, params().light);
    }
    let groove = thin_line(abs(abs(s - b.groove_at) - 0.04), 0.008, L.fs) * 0.4;
    let rim = smoothstep(0.88, 0.99, s);
    // Its lights are dark until it is stirred: a faint glimmer at rest.
    let dots = pow(0.5 + 0.5 * cos(L.th * TAU * 20.0), 8.0) * rim * 0.5 * (0.15 + 0.85 * J.glow);
    let wheel = exp(-fract(L.th - J.pa) * 8.0) * rim * flash_of(J) * 8.0;
    return tone(BODY, hue) * groove + diffuse(tone(LIGHT, hue) * (dots + wheel), POINTS_DIFFUSE, params().light);
}

// Comb jelly. Outer skin: eight comb rows from pole to pole, each a line
// of short plates of cilia across the row, faint and whitish; waves of
// beating run down each row (faster with the highs), and where the plates
// beat they break the light into a rainbow sliding along them; over it a
// faint thin-film shimmer of the whole body. Inner: the canal under each
// row, and the apical organ, a small bright statocyst at the top pole.
fn comb_light(J: Jelly, L: Look) -> vec3<f32> {
    let hue = hue_of(J);
    let s = L.s;
    let row = floor(L.th * 8.0 + 0.5);
    let dx = abs(fract(L.th * 8.0 + 0.5) - 0.5) / 8.0 * TAU * max(s, 0.05);
    let span = smoothstep(0.1, 0.18, s) * smoothstep(0.9, 0.82, s);
    if (L.inner) {
        let canal = thin_line(dx, 0.004, L.fp) * smoothstep(0.06, 0.14, s) * smoothstep(0.95, 0.88, s);
        let apical = exp(-s * s / (0.035 * 0.035));
        return tone(ORGANS, hue) * (fresnel(L.face, 2.0) * 0.05 + canal * 0.12) + mix(tone(LIGHT, hue), vec3<f32>(1.0), 0.6) * apical * 0.35;
    }
    let bar = thin_line(dx, 0.03, L.fp) * span;
    let cell = fract(s * 26.0);
    let plate = mix(smoothstep(0.0, 0.06, cell) * smoothstep(0.55, 0.4, cell), 0.4, clamp(L.fs * 26.0 * 1.5, 0.0, 1.0));
    let wave = pow(0.5 + 0.5 * cos(s * TAU * 2.5 - J.pa * TAU * 1.5 + row * 0.8), 2.0);
    let natural = params().colours > 0.5 && params().colours < 1.5;
    let irid = select(colour(hue + s - J.pa * 0.2), spectrum(s * 2.0 - J.pa * 0.5 + L.th + cell * 0.25) * 0.75 + 0.25 * thin_film(L.face, 2.0 + s * 3.0 + J.pa * 0.2), natural);
    let combs = (mix(tone(BODY, hue), vec3<f32>(1.0), 0.5) * 0.2 + irid * wave * (0.4 + J.glow * 3.2 + J.flash * 2.5)) * bar * plate;
    let base = thin_line(dx, 0.003, L.fp) * span * 0.06;
    let sheen = thin_film(L.face, 1.5 + s) * fresnel(L.face, 2.0) * 0.04;
    return diffuse(combs, COMBS_DIFFUSE, params().light) + (sheen + base) * tone(BODY, hue);
}
