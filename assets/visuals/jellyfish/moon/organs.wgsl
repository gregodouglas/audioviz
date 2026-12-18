// Four horseshoes set into the subumbrella. Each one is a rippled tube.
// Its arc follows the live underside, dipping below it at the centre.
const ARC_ROWS: u32 = 64u;
const ARC_SIDES: u32 = 10u;
const CORNERS_J: u32 = EXTRA_AT + 4u * ARC_ROWS * ARC_SIDES * 6u;

fn extra_vertex(j: u32, J: Jelly, cam: Camera, l: u32, da: array<u32, 6>, db: array<u32, 6>, c6: u32) -> MeshVertex {
    let q = l / 6u;
    let n = q / (ARC_ROWS * ARC_SIDES);
    let u = f32(q / ARC_SIDES % ARC_ROWS + da[c6]) / f32(ARC_ROWS);
    let ring = TAU * f32(q % ARC_SIDES + db[c6]) / f32(ARC_SIDES);
    let seed = creature_hash(f32(n), 41.0 + f32(j)) * TAU;
    let a = (f32(n) + 0.5) * TAU * 0.25 + 0.054 * sin(seed);
    let radial = vec2<f32>(cos(a), sin(a));
    let side = vec2<f32>(-radial.y, radial.x);
    let angle = (u - 0.5) * (5.1 + 0.34 * cos(seed)) + 0.12 * sin(seed);
    let d = radial * cos(angle) + side * sin(angle);
    let lump = sin(24.0 * u + seed) + 0.47 * sin(58.0 * u + seed * 2.0);
    let scale = 1.0 + 0.073 * sin(seed) + 0.026 * lump;
    let centre = radial * (0.25 + 0.013 * sin(seed)) + (d * 0.126 + radial * 0.021 * cos(angle)) * scale;
    let tip = sqrt(smoothstep(0.0, 0.085, min(u, 1.0 - u)));
    let w = (0.022 + 0.003 * lump + 0.0025 * sin(108.0 * u + seed)) * tip;
    let xy = centre + d * (cos(ring) * w);
    let s = length(centre);
    let link = s * f32(RINGS);
    let node = mix(profile(j, u32(link)), profile(j, u32(link) + 1u), fract(link));
    let h = node.y - bell_thickness(bell_of(MOON), s) + 0.006 + 0.003 * lump;
    let wp = to_world(J, vec3<f32>(xy.x, h + w * sin(ring) * 0.86, xy.y));
    let normal = dir_to_world(J, vec3<f32>(d.x * cos(ring), sin(ring), d.y * cos(ring)));
    let view = normalize(wp - camera_position(cam) + 1e-6);
    var v: MeshVertex;
    v.pos = clip_pos(cam, wp);
    v.colour = vec4<f32>(to_camera(cam, wp).z, u, ring, seed);
    v.data = vec4<f32>(dot(view, normal), normal.y, dot(wp - J.pos, view) / radius(J), PART_EXTRA + f32(j) + 0.5);
    return v;
}

fn extra_paint(f: MeshFragment) -> vec4<f32> {
    let J = jelly_at(u32(f.data.w) % 16u);
    let u = f.colour.y;
    let ring = f.colour.z;
    let seed = f.colour.w;
    let uv = vec2<f32>(u * 37.0, 2.0 * cos(ring)) + seed;
    let filaments = tissue_noise(uv + 0.72 * sin(ring));
    let grain = mix(0.5, filaments, keep_detail(fwidth(u) * 37.0));
    let hue = hue_of(J);
    let tissue = mix(tone(ORGANS, hue), tone(ARMS_C, hue), 0.36 + 0.42 * grain);
    // Folds and granular gastric filaments along the inside edge.
    let inner = smoothstep(0.3, -0.87, cos(ring));
    let fold = tissue_noise(vec2<f32>(u * 87.0 + grain * 3.0, sin(ring) * 2.0 + seed));
    let lace = 1.0 + inner * (fold - 0.5) * 1.76 * keep_detail(fwidth(u) * 71.0);
    let key = 0.68 + 0.32 * f.data.y;
    let path = 0.065 + 0.935 * smoothstep(0.0, 0.84, abs(f.data.x));
    let shade = 1.0 - 0.58 * smoothstep(-0.15, 0.4, f.data.z);
    let glow = 0.74 + soft(J.glow) * 1.57;
    let c = shown(L_ORGANS, tissue * key * path * shade * (0.07 + 0.9 * grain) * glow * lace);
    let light = water(c * params().light * params().glow, f.colour.x, eye_near(), natural_bodies());
    let sharp = diffuse(light, 0.32, 1.0);
    write_glow(diffused);
    return vec4<f32>(sharp, 0.0);
}
