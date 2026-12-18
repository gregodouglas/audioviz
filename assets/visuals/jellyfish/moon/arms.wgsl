// A folding oral curtain. The spine follows the simulated chain, the lips
// billow independently. Keep enough rows to round even the small pleats.
const SECTORS: u32 = 128u;
const ARM_ROWS: u32 = 135u;
const ARM_ACROSS: u32 = 12u;
const ARM_CORNERS: u32 = ARMS * ARM_ROWS * ARM_ACROSS * 6u;

fn arms_vertex(j: u32, J: Jelly, cam: Camera, eye: vec3<f32>, l: u32, da: array<u32, 6>, db: array<u32, 6>, c6: u32) -> MeshVertex {
    let q = l / 6u;
    let a = q / (ARM_ROWS * ARM_ACROSS);
    let u = f32(q / ARM_ACROSS % ARM_ROWS + da[c6]) / f32(ARM_ROWS);
    let x = 2.0 * f32(q % ARM_ACROSS + db[c6]) / f32(ARM_ACROSS) - 1.0;
    let base = ARM0 + (j * ARMS + a) * ARM_SEG;
    let curve = chain_curve(base, ARM_SEG, u * f32(ARM_SEG - 1u));
    let t = groove_clock();
    let seed = creature_hash(f32(a), f32(j) + 39.0) * TAU;
    let twist = u * (0.68 * sin(4.0 * u + seed - 0.48 * t) + 0.94 * sin(seed));
    let az = TAU * f32(a) / f32(ARMS) + twist;
    let radial = dir_to_world(J, vec3<f32>(cos(az), 0.0, sin(az)));
    // Carry the radial direction by the shortest rotation from down the
    // bell axis to the spine. Projection alone can flip on a sideways arm.
    let down = -J.axis;
    // Ease into the chain from the oral disc. At the tip a little
    // torsion travels through the narrow lip as the animal turns.
    let dir = normalize(mix(down, curve.dir, 0.46 + 0.54 * smoothstep(0.0, 0.3, u)) + 1e-6);
    let out = radial - (dir + down) * dot(radial, dir) / max(1.0 + dot(down, dir), 0.001);
    let side = cross(dir, out);
    let edge = abs(x);
    let ph = seed + 1.81 * sign(x);
    let swell = sin(u * 10.0 + ph - 0.65 * t);
    let fold = 0.46 + 0.26 * swell + 0.19 * sin(u * 17.0 - t * 0.37 + seed);
    let wave = 35.0 * u + 2.1 * swell + ph + 1.6 * edge - t * 0.62;
    let fine = 92.0 * u + 1.22 * sin(wave) + seed + edge * 3.4;
    // Roll the fringe through a half-turn at the free edge. The fold
    // carries the ruffle back into the sheet, rounding it in silhouette.
    let lip = smoothstep(0.31, 0.9, edge);
    let roll = smoothstep(0.52, 1.0, edge) * (2.42 + 0.42 * cos(wave));
    let pleat = 0.155 * sin(wave) + 0.058 * sin(fine);
    let curl = edge * edge * 0.63 * fold + lip * pleat + 0.121 * (1.0 - cos(roll));
    let spread = sign(x) * (min(edge, 0.64) * (1.09 + 0.14 * cos(7.0 * u + seed))
        + 0.153 * sin(roll) + lip * (0.08 * cos(wave) + 0.036 * sin(fine)));
    let tip = sqrt(max(1.0 - u * u * u, 0.0)) * (1.0 - 0.24 * smoothstep(0.45, 1.0, u));
    let width = species_of(MOON).arm_w * params().arms * radius(J) * tip * (0.25 + smoothstep(0.0, 0.42, u));
    let offset = width * (side * spread + out * curl + dir * lip * (0.043 * cos(wave) + 0.026 * cos(fine)));
    // Against the underside the lips lie flat. Ease the folds out as
    // they fall away from the mouth.
    let up = dot(offset, J.axis);
    let wp = curve.pos + offset - J.axis * max(up, 0.0) * (1.0 - smoothstep(0.06, 0.51, u));
    // The slope of the crests in the two directions of the sheet.
    let slope = lip * tip * (1.23 * cos(wave) + 0.85 * cos(fine));
    let tilt = atan(1.26 * edge * fold) + roll;
    let normal = normalize(out * cos(tilt) - side * sign(x) * sin(tilt) - dir * slope + 1e-6);
    let ray = normalize(wp - eye + 1e-6);
    var v: MeshVertex;
    v.pos = clip_pos(cam, wp);
    v.data = vec4<f32>(dot(normal, ray), normal.y, dot(wp - J.pos, ray) / radius(J), f32(j) + PART_ARM + 0.5);
    v.colour = vec4<f32>(to_camera(cam, wp).z, u, x, seed);
    return v;
}

fn arm_paint(J: Jelly, k: u32, f: MeshFragment, fp: f32, fy: f32) -> vec4<f32> {
    let u = f.colour.y;
    let x = f.colour.z;
    let seed = f.colour.w;
    let uv = vec2<f32>(u * 22.0, x * 4.7) + seed;
    let veil = mottle(uv, 3);
    let detail = keep_detail(fy * 53.0 + fp * 3.0);
    let clump = mottle(vec2<f32>(u * 74.0 + veil * 2.0, x * 9.0 + seed), 2);
    let grain = mix(0.5, clump, detail);
    let edge = 1.0 - abs(x) - (grain - 0.5) * 0.16;
    let lip = smoothstep(0.42, 0.03, edge) * smoothstep(-0.05, 0.07, edge);
    let groove = thin_line(abs(x + 0.05 * (veil - 0.5)), 0.195, fp);
    let folds = fresnel(abs(f.data.x), 2.0);
    let light = (0.58 + 0.42 * abs(f.data.y)) * (1.0 - 0.58 * smoothstep(-0.25, 0.47, f.data.z));
    let tissue = (0.086 + 0.31 * folds) * (0.18 + 1.73 * veil) + groove * 0.19;
    let gathers = smoothstep(0.2, 0.92, abs(x)) * (0.4 + 0.6 * veil);
    let ruffles = smoothstep(0.25, 0.83, grain) * gathers;
    let lace = lip * (0.10 + 1.08 * grain * grain + 0.28 * folds);
    let hue = hue_of(J);
    let c = mix(tone(ARMS_C, hue), tone(LIGHT, hue), 0.52 * lip);
    let power = params().body * (0.96 + 0.48 * soft(J.glow)) * (1.0 - 0.22 * u);
    let tufts = smoothstep(-0.039, 0.112, edge - (veil - 0.46) * 0.29);
    let wisps = mix(0.5, tissue_noise(uv * vec2<f32>(6.4, 3.1) + veil * 3.0), keep_detail(fy * 114.0 + fp * 12.0));
    let energy = c * (tissue + lace + 0.235 * ruffles) * light * power * tufts * (0.6 + 0.8 * wisps);
    return vec4<f32>(diffuse(shown(L_ARMS, energy), 0.2, 1.0), 0.0);
}
