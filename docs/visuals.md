# Visuals: the registry and how to add one

The reference. For a walk-through (a first visual, three worked examples, a performance budget, debugging and sharing), read [`docs/building-visuals.md`](building-visuals.md).

A **visual** is the generator inside a layer (see `docs/model.md`). Everything else a layer has belongs to the engine and applies to any visual without the visual knowing: the band it reacts to, its tint and palette, blend and opacity, the effect chain and its director, presets, scene files, levelling, and the Performance timings.

## The registry (`crates/app/src/visuals.rs`)

Every visual has a `VisualDef`:

| Field | What it is |
|---|---|
| `id` | Stable id: the layer's `"visual"`, the key of its parameter block, the presets folder name. Never changes once shipped. |
| `name`, `short`, `summary` | Visual list name, short name (bar, stack, breadcrumb), one-line tooltip. |
| `source` | Where it comes from: `Source::Loaded`, its manifest and code (below). |
| `band_waveform` | The visual draws the waveform itself, so a layer band filters the waveform (only the scope). |

`visuals::all()` lists them in Visual-list order; `get`, `name`, `short`, `summary` and `make` look one up, and `VisualDef::params` gives a visual's full parameters as JSON from whatever a layer stores (defaults filled in). A layer whose visual is not installed keeps its id and settings and draws the scope until the visual comes back.

**Every visual is loaded from a folder** (since the Sigil's port, 2026-10-19). The compiled-in path (`scenes/`, `Source::Native`, typed parameter structs) is gone; `Source` keeps its shape, so another kind of visual would be a second variant. Adding a shipped visual is a folder in `assets/visuals/`, a factory scene in `assets/scenes/` and, when it follows someone's work, a credit in `docs/INSPIRATION.md`.

## Parameters

A layer stores each visual's parameters as a JSON block under the visual's id (`Layer.params`, flattened, so a file reads `"visual": "wheel", "wheel": { ... }`). The manifest says what each value is; the panel is built from it and writes the block back. A block is kept when the layer switches to another visual, so switching back loses nothing; scene files keep only the active visual's block.

`FrameCtx` gives the engine everything a visual may read each frame: the band-limited audio features and waveform, time and size, the layer's slewed tint, its baked palette with the shift and amount, the album art and photos folder. `shader_visual.rs` turns it into the API below.

## Visuals loaded from a folder

A visual can also be two files in a folder, no Rust and no rebuild:

```
%APPDATA%\audioviz\visuals\<folder>\visual.json
%APPDATA%\audioviz\visuals\<folder>\visual.wgsl
```

The app reads the folder at start and lists each visual with the shipped ones, yours marked "Yours"; a folder added while it runs is picked up within a few seconds (`visuals::refresh`, while the Visual tab is open), and the Visual tab's **Your own visuals** group makes one from a starter (`assets/visual-template/`), opens the folder, and restores the factory ones. It is an ordinary layer from then on: band, tint, palette, blend, effects and their director, presets, scenes and the Performance timings all apply. Save either file while it runs and it reloads; a shader that does not compile shows its error (with the line in `visual.wgsl`) in the Visual tab while the last good version keeps drawing. Shaders run inside wgpu's validation and can only draw (no files, no network), so a folder is safe to share. Factory ones ship from `assets/visuals/` and are written into the folder on first run, like presets and scenes; a copy you never edited is brought up to date when a newer app ships a changed version (the app recognises it by a fingerprint list of every version that ever shipped, `assets/factory-history.txt`; rewrite it with `cargo test -p audioviz rewrite_factory_history -- --ignored` after changing a factory file, and a test fails until you do), while an edited one is left alone; a dev run reads the repo's folder (debug builds, with live reload) or the embedded copies, and never writes. **Eclipse** is one (`assets/visuals/eclipse/`): it replaced the compiled-in Eclipse under the same id and parameter names, so existing layers, scenes and presets carry over.

### visual.json

```json
{
  "id": "eclipse",
  "name": "Eclipse",
  "short": "Eclipse",
  "summary": "One line for tooltips.",
  "credit": "Who the idea or code comes from, and its licence.",
  "hint": "The panel's closing explanation.",
  "feedback": false,
  "params": [
    { "id": "count", "label": "Dots", "type": "integer", "group": "Ring", "min": 4, "max": 64, "default": 16 },
    { "id": "radius", "label": "Radius", "group": "Ring", "min": 0.1, "max": 1.2, "default": 0.5, "help": "Tooltip." },
    { "id": "mirror", "label": "Mirror the spectrum", "type": "toggle", "default": true },
    { "id": "print", "label": "Print", "type": "choice", "options": ["Contours", "Dots", "Grid"], "default": "contours" },
    { "id": "gain", "label": "Gain", "min": 0.1, "max": 4, "default": 1, "log": true, "unit": "x" }
  ]
}
```

- `id`: lowercase letters, digits, `-` or `_`; what files point at, so it never changes. An id already taken (a built-in) is skipped.
- Up to 32 `params`. A param id that WGSL reserves (Loop's `smooth`) is `P.<id>_` in the shader; files keep the id. `type` is `slider` (the default), `integer`, `toggle`, `choice` (three options or fewer show as a segmented control, more as a dropdown) or `button` (not saved; the shader sees how many times it was pressed since the visual was picked, so a change is an event: the Sigil's New arrangement). An integer may have `"zero": "By track"`: 0 is then a setting of its own shown by that name, and values between 0 and `min` snap to `min` (the Sigil's seed overrides). `"decimals": n` fixes how many decimals a slider's value shows. Param ids are lowercase identifiers, not WGSL words. `group` gathers controls under a heading, in order of first use. Values are saved in the layer as `"<id>": { "radius": 0.5, ... }`.
- `feedback: true` keeps last frame's picture for `prev(uv)`.
- `uses: [...]` puts shared libraries (`crates/app/shaders/library/`) between the API and the code. Libraries are opt-in so their names never collide with a visual that does not ask for them; an unknown name is refused, and a library brings the ones it needs. There are three:
  - `"creatures"`, things that move in 3D: a camera into a tank (`drifting_camera`, `to_camera`, `camera_dir`, `project`, `clip_pos`, `camera_position`, `facing`, `depth_fade`; set `look` to aim it somewhere other than the middle), a water `current`, a swim `stroke` and a springier `elastic_stroke`, `chain_link` for tentacles, hair and arms (no momentum), `turn_toward`, `perpendicular`, `keep_apart`, `creature_hash`, `wander_point`.
  - `"luminous"`, how translucent, light-giving things look (everything is emission): `glass` (light by how much jelly the eye looks through), `scatter` (the same as Beer-Lambert scattering per colour: it saturates with the path, thin jelly faintly blue, thick jelly whitening), `fresnel` (edge glow), `sky_reflection` (what wet skin mirrors of the water above: bright where the reflection looks up), `key_light`, `glint` and `sheen` (the light above: shape, the wet highlight, the glow of thin skin seen toward it; `glint_cos` and `glint_at` split the glint so a mesh can hand the smooth cosine to paint and sharpen it there, `through_light` the glow from a ray alone), `water` (dimmer and bluer with distance), `halo`, `spectrum` and `thin_film` (iridescence), `thin_line` (anti-aliased fine lines), `photophores`, and procedural textures: `fbm`, `cells` (Voronoi) and `keep_detail` (fade texture finer than a pixel).
  - `"jelly"` (brings both): bells that swim. A `Bell` describes a profile (its turn at rest, how a stroke curls it, the lagging margin's flare, the jelly's thickness, lobes, notches, a groove); `bell_node` integrates it into a profile node per prepare item each frame, `bell_point` builds the two skins from the nodes, `bell_tangent`, `bell_thickness`, `bell_lobes`, `bell_drive`.
- `parts: ["species.wgsl", ...]` (up to 16): more code files in the visual's folder, read after `visual.wgsl` in order (one module: anything in one file can call anything in another). An error names the file and its line; saving any of them reloads the visual. Jellyfish has seven shared files plus one set of parts per variant.
- `antialias: true` (with `triangles`) draws the picture and the triangles 4x multisampled in one pass and resolves it into the output: smooth silhouettes on meshes for about the cost of the resolve (the Jellyfish's bells cost less than they did without it, since the composite pass went). Not with `trail` yet.
- `space: true`: the visual can join a shared space (ADR-0002). In a scene saved with `"space": "shared"` its layer draws into the space's one multisampled picture with the other members (its picture added, its triangles premultiplied over, its line added, all 4x multisampled), through the space's camera; it is levelled once with the whole space and its effects and blend mode are bypassed. `in_space()` says whether it is in one now and `scene_camera()` gives that camera; `Camera` is in the API (the `creatures` helpers take it). A visual that defines `fn camera() -> Camera` can lead: the top member that does hands its camera to the space each frame (a generated one-thread pass, `cs_camera`), before the other members' prepare steps, so the space follows its drift and its Close-up. The engine applies the layer's opacity inside the draws (`V.space.y`; 1 when stacked). Not with `feedback` or `trail`. The Jellyfish is the first: `the_camera()` is the space's camera when shared, its own `camera()` otherwise. In a space, `write_glow(c)` in `paint` adds light that **diffuses**: the space blurs it at two sizes (close round where it was written) and adds it to the picture, on top of what `paint` returns, which stays sharp; outside a space it is not drawn, so a visual that moves light into the glow keeps it in its colour there (the Jellyfish's `diffuse()`). The engine uses depth to separate light in front of a refracting surface from light behind it. Triangles supply their view depth, lines use `LinePoint.depth` (0 means far), and `shade` can call `write_depth(z)` (default `LIGHT_FAR`). Glow from `shade` is still masked.
- `lens_triangles` (with `space`, at most `triangles`) enables refraction. Supply `fn lens_vertex(i: u32) -> MeshVertex` for the refracting triangles and `fn lens(f: MeshFragment) -> vec3<f32>`. Return a sample offset in pixels (x right, y down) and the fraction absorbed (0 to 1). Return all zeroes to skip the surface. The engine scales both by layer level. Only the nearest lens bends the sharp light behind it. The front stays sharp and glow diffuses as usual. Stacked layers skip the pass. `lens_by` names the control that scales the bending: while it is at zero the space skips refraction for that layer, and with no lens left it drops the extra targets.
- `covers: true` (with triangles and `space`; a variant may set it): its triangles **cover** what is behind them in a shared space (ADR-0005). The space has a depth target (4x, reversed Z: a point at view depth d is at `SPACE_NEAR / d`, the far plane at 0); every member's triangles and line and `shade` test against it, and nothing writes it but a cover pass. A covering visual's triangles draw twice: first in the cover pass, before anything else in the space, with `covering()` true, where a fragment `paint` returns with alpha from 0.5 up is drawn solid and writes depth (so whatever is behind it, drawn later, is left out) and the rest is dropped; then with everything else, `covering()` false, as light. `cover_pass()` says whether the cover pass runs (in a shared space, with "covers"), so stacked a visual draws its solid parts with its light. The Jellyfish's lion's mane is the first: its bell's middle and its mass cover, and its hair behind them is hidden.
- `layers: ["Glass", "Edges", ...]` (up to 16) names the visual's **design layers**: parts of its look the code asks for with `layer_on(i)` (i the name's place in the list), which is always true in the app. The lab (`audioviz-lab --layers`, Tab in its window) shows them alone or together, so a design can be worked on one part at a time (ADR-0003). The Jellyfish names twelve: glass, edges, sheen, inner skin, stroke, organs, canals, marks, arms, tentacles, glow, tank.
- `variants: {"by": "<choice id>", "list": ["<folder>", ...]}` gives the visual **variants** (ADR-0005): builds of itself, each in a subfolder with a `variant.json` and its own `.wgsl` files, picked by the value of one of its choice controls. It stays one visual everywhere (the picker, the panel, scenes, presets); a layer's program is the variant its values pick.
  - `variant.json`: `"when"` (the `by` control's values it serves; a value no variant serves picks the first), `"parts"` (its own files, after the visual's code and parts), its own budget (`"items"`, `"line"`, `"line_count"`, `"triangles"`, `"lens_triangles"`, `"lens_by"`, each replacing the visual's), `"layers"` (its design layers, replacing the visual's), and `"params"` (controls only it has, after the visual's).
  - Each variant is checked and compiled as a visual of its own: the visual's manifest with the variant's put in, and its code. So the code they share calls what each variant defines (WGSL declarations come in any order), and each program holds only its own variant's code.
  - The panel shows the picked variant's controls. A layer keeps every variant's values, so switching back finds them as they were. Changing the `by` control swaps programs the way changing a visual does: the old one draws until the new one is built.
  - Prewarm builds every variant of the scenes' visuals, the lab picks the variant from `--set <by>=<value>` and shows its design layers, and a save to any variant's file reloads it.
  - Up to 8 variants; a variant's controls count with the visual's toward the 32 a program may have.
- `motion`: `"still"`, `"gentle"`, `"groove"` (the default) or `"wild"`: how much the visual suits moving with the music, for a layer that does not choose its own Motion (ADR-0007). The panel marks it "(suits it)"; `motion()` gives the layer's amount.
- `levelling: "bright"`: the layer's levelling measures only the bright part of the picture (blocks over 1/32 of the brightest), so faint fill over the frame (plankton, glow in the water) does not count as lit and lift the bright things until they bleach. The default, `"lit"`, counts every lit block.
- `trail: true` gives `shade` a second picture that persists and is not drawn: `write_trail(c)` stores this pixel's trail, `trail(uv)` reads last frame's (black where nothing was written). Add it to what `shade` returns. The Sigil keeps its afterimages there (`max(trail(uv) * keep, fresh)`), so rays and the pen linger while the glyph itself stays sharp, which feedback (the whole picture) cannot do. Needs `fn shade`.
- `pictures: { "from": "<choice id>", "dwell": "<number id>" }` turns on the picture feed: the album art, or (when the choice is on its second option and the photos folder is set) a shuffled slideshow of the photos folder, a new photo every `dwell` seconds. `picture(uv)` is the current picture and `picture_prev(uv)` the one before (0..1 across, y down, mirrored outside, linear colour); `V.picture_fade` (eased 0..1 over 1.5 s), `V.picture_aspect`, `V.picture_prev_aspect` and `V.picture_count` go with them. The panel shows the photos folder field when the choice picks photos.
- `triangles: N` (up to 1048576) draws N triangles from `fn vertex(i: u32) -> MeshVertex` (corner i, three per triangle, in order): `pos` in centred units with a perspective `w` (`(x, y, 0, 1)` when flat), `colour` premultiplied with coverage in `a` (0 adds light, 1 covers), four free `data` values. An optional `fn paint(f: MeshFragment) -> vec4<f32>` colours each pixel from the interpolated `colour`, `data` and its `pixel` position (derivatives such as `fwidth` work there); without it the interpolated colour is drawn. Order per frame: `shade` (when present), the triangles, the line; the first clears. Required with a `vertex` function and refused without one.
- `line_style: "beam"` draws the line as a phosphor beam (the scope's): `width` is the Gaussian sigma in pixels and each segment's brightness falls with its length, so a lingering beam is bright and a racing one dim. The default is `"line"`.
- `band_waveform: true`: when the layer reacts to a band, the waveform itself is band-filtered (the scope), not only the levels and spectrum.
- A choice may list `"values"`, one per option: what it saves, when that differs from the option's name (the scope's "Key and speed" saves `"key"`).
- `line_count: "<param id>"` draws only as many of the line's points as that number control says (Spiral's Points); `point(i)` is called for those only.
- A visual with a line may leave out `fn shade`: the line is then the whole picture and the full-screen pass is skipped (Harmonograph 0.19 → 0.05 ms).
- `line: N` (2 to 65536) draws a line through the N points that `fn point(i: u32) -> LinePoint` gives (`pos` centred, `width` in pixels with 0 breaking the line, `colour`), added over `shade`'s picture. `LINE_POINTS` is N. Required with a `point` function and refused without one.
- `items: N` (up to 262144) runs `fn prepare(i: u32) -> vec4<f32>` from `visual.wgsl` once a frame for each `i < N`, before `shade`; `shade` reads the results with `item(i)`. Inside `prepare`, `item(i)` is last frame's value, so items can keep state. `ITEMS` is N in the shader. Required with a `prepare` function and refused without one.

### visual.wgsl

One function, called for every pixel:

```wgsl
fn shade(uv: vec2<f32>) -> vec3<f32> {
    let P = params();               // the manifest's params by name: P.radius, P.mirror (0 or 1), P.print (option index)
    let p = centred(uv);            // short side's half-extent 1, y up
    let ring = abs(length(p) - P.radius) - 2.0 * pixel();
    return colour(V.flow * 0.1) * smoothstep(pixel(), 0.0, ring) * (0.4 + band_at(0.1));
}
```

The colour is linear HDR light (values above 1 are fine; levelling, effects and the Picture do the rest; NaN pixels are dropped). Available, from `shaders/visual_api.wgsl`:

| | |
|---|---|
| `V.time`, `V.dt`, `V.resolution` | seconds, frame time, pixels |
| `V.flow` | a music clock: 0.5 to ~1.7 s per second with the energy (eased over half a second); use it for motion |
| `V.energy`, `V.bass`, `V.mid`, `V.treble` | levels against their own averages (~1 typical) |
| `V.beat`, `V.beat_phase`, `V.beat_count`, `V.bpm` | beat pulse 0..1, phase through the beat, count |
| `V.onset`, `V.onsets` | onset pulses (all; low, mid, high, all) |
| `V.hits`, `V.strengths` | 1 on the frame an onset is detected, and the onset strength now (low, mid, high, all) |
| `V.confidence`, `V.silent` | how sure the beat clock is (0..1); 1 when nothing is playing |
| `build()`, `bass_presence()`, `contrast()`, `novelty()` | context over seconds (ADR-0006 step 4): build intensity, sub and bass over the last seconds, how unlike the last minute (0..1); novelty against its usual (0..1.5, about 1 at a change) |
| `energy_trend()`, `brightness_trend()`, `density_trend()` | -1 falling .. 1 rising over seconds |
| `drop_pulse()`, `drop_sure()`, `change_pulse()`, `drop_count()`, `change_count()` | 1 at a drop, fading over ~0.6 s (known at once), and how sure; 1 at a change (a transition, known ~1.5 s after); how many of each so far in the track |
| `section()`, `seen_before()`, `bars_in_section()`, `bars_to_change()`, `change_sure()`, `phrase_phase()` | the track's sections from its own history: the label (0 = A ...; one that sounds like an earlier section gets its label), how much it sounds like an earlier one (0..1), whole bars into it, bars to the next expected change (an earlier section's length when it matches one, else the next eight-bar phrase) and how sure; 0..1 through the eight-bar phrase. Labels are approximate |
| `bar_phase()`, `beat_in_bar()`, `first_beat()`, `bar_sure()`, `pulse_steady()` | 0..1 through the bar of four beats; which beat (0 = the first); the beat pulse on the first beat only; how sure of the bar's first beat (the chords changing find it, kicks alone cannot tell 1 from 3); how steady the pulse has been over ~8 s |
| `section_seed(salt)`, `ease(last, want, rise, fall)` | a 0..1 value per section label in this track (a returning section gets its value back); a value eased one frame toward another (keep it in a prepare item) |
| `loudness()`, `stereo_width()` | 0..1: momentary loudness from -40 to -5 LUFS, not against an average; mono to wide |
| `V.bar`, `V.context`, `V.trends`, `V.moments`, `V.section`, `V.extra` | the packed values behind the functions above; read them through the functions, the packing may change |
| `V.swell` | bass above its average plus low onsets, fast attack, slow release |
| `motion()`, `kick()`, `bar_kick()`, `since_beat()`, `kick_shape(since, decay)`, `pace()`, `bass_soft()`, `onset_soft()` | movement (ADR-0007): the layer's Motion amount (Still 0, Gentle 0.35, Groove 1, Wild 1.7), to multiply every motion reaction by; the beat as a kick rising over 40 ms (on the bar's first beat; seconds since it; its shape for your own events); the music's pace eased and scaled by Motion; bass and onsets eased. Move with these, light with the raw ones |
| `V.key`, `V.quiet` | dominant pitch class (C = 0), 1 in a quiet passage |
| `band(i)`, `band_raw(i)`, `band_at(t)` | 32 bands low to high, each against its own recent best (so every band moves whatever the mix), smoothed (30 ms in, 200 ms out) or as the analysis gives them (10 ms in, 90 ms out); `band_at` interpolates t 0..1. The bands come from a gammatone filterbank, even on ln(1 + f / 100 Hz) from 30 Hz to 16 kHz: four under 140 Hz, logarithmic above a few hundred hertz (ADR-0006) |
| `spectrum_row(i)`, `spectrum_row_raw(i)`, `spectrum_hz(hz)`, `spectrum_log(t)`, `spectrum_peak(lo_hz, hi_hz)`, `SPECTRUM_ROWS`, `SPECTRUM_HZ` | the fine spectrum (binding 12): 512 rows from 0 to 24 kHz, 0..1 from -80 dB, smoothed or raw; at a frequency, on a log axis, or the loudest in a range (once per bar, in prepare). The layer's band fades the rows outside it |
| `level(i)`, `level_at(t)` | band i on one scale for all bands: 0..1 over the 42 dB under the track's loud level, so bands keep their balance and a quiet passage reads quiet; interpolated at t 0..1 |
| `attack(i)`, `attack_at(t)` | (each signal's delay after a kick: the guide's "How late each signal is") how far band i rose in the last ~30 ms, 0..1, fading over ~80 ms: its punch (5 to 15 ms after a kick); a held note gives none |
| `V.noisiness`, `V.balance`, `V.activity`, `V.brightness`, `V.width` | 0 tonal .. 1 noise-like (spectral flatness); -1 left .. 1 right; how busy, 0..1 (onsets a second over the last couple of seconds, 1 = eight or more); where the weight sits, 0..1 (200 Hz to 8 kHz, log) |
| `broad(k)`, `broad_rel(k)`, `broad_attack(k)` | six broad bands `SUB` (30-60 Hz), `BASS` (60-250), `LOW_MID` (250-500), `MID` (500-2k), `PRESENCE` (2-6k), `AIR` (6-16k): level on the bands' scale, against their own average (1 typical), attack |
| `chroma(i)`, `chroma_slow(i)` | 12 pitch classes, C first; the slow profile (the chord over seconds) |
| `wave(t)`, `wave_mono(t)` | the last 1024 samples (t 0 oldest .. 1 newest), auto-gained |
| `MeshVertex`, `MeshFragment` | a triangle corner from `vertex(i)`, and what `paint` gets per pixel |
| `V.track` | 0..1, a hash of the playing track: a seed that changes with the track |
| `V.instance` | 0..1, random per layer, so two layers of one visual (Deep field's two Ribbons) do not move alike |
| `sample(i)`, `V.wave_new`, `V.auto_gain`, `V.sample_rate` | sample i of the last 4096, newest first; how many arrived since last frame (a trace draws exactly those); the gain already applied; samples per second |
| `colour(t)` | the layer's palette at t (moving with its cycle) over its tint |
| `prev(uv)` | last frame (with `feedback`) |
| `trail(uv)`, `write_trail(c)` | last frame's trail and this frame's (with `trail`) |
| `LinePoint`, `LINE_POINTS` | a point of the line (`pos`, `width` px, `colour`, `depth` in a shared space) and how many there are |
| `layer_on(i)` | whether design layer i (the manifest's `"layers"`) is shown: always in the app, picked in the lab |
| `steady()` | multiply light that should hold still on screen by it (a backdrop): it undoes the swings of the layer's levelling and the Picture's auto exposure over the last ~8 s (the bright things flashing pump them), leaving the slow drift; 1 when neither applies. The engine works it out before the visual draws (`layer_seen.wgsl`, binding 11). The Jellyfish's water |
| `covering()`, `cover_pass()`, `SPACE_NEAR` | with "covers": whether this is the cover pass, whether a cover pass runs this frame; the near plane of a space's depth |
| `write_glow(c)`, `write_depth(z)`, `LIGHT_FAR` | in a shared space: light from `paint` that diffuses through the space; `shade`'s light depth for refraction, the far plane |
| `art(uv)`, `V.has_art` | the playing track's album art (512 x 512, linear colour, y down; black and 0 without art) |
| `item(i)`, `ITEMS` | the prepare step's item `i` (this frame's in `shade`, last frame's in `prepare`), and how many |
| `centred(uv)`, `uncentred(p)`, `pixel()`, `TAU` | coordinates (short side's half-extent 1, y up) and back to uv, one pixel in them |
| `rotate(p, a)`, `noise(p)` | turn a point by `a` radians; smooth value noise 0..1 |
| `hash21`, `hash22`, `ign` | hashes and interleaved gradient noise from the shared prelude |

A loaded visual sees only the shared `params.wgsl` prelude and this API, not the built-in visuals' own helpers, so their names never collide with yours. `cargo test -p audioviz factory_visuals_compile` compiles every factory visual the way the engine does.

## The factory visuals

Factory examples, each a worked example in the guide.

### Polygon (`assets/visuals/polygon/`)

A still shape.

### Pulse (`assets/visuals/pulse/`)

Bands, beats, onsets, the music clock.

### Comet (`assets/visuals/comet/`)

A picture kept in `trail`: tails moved, blurred and faded.

### Eclipse (`assets/visuals/eclipse/`)

A prepare step.

### Harmonograph (`assets/visuals/harmonograph/`)

A line, with state in a prepare step.

### Jellyfish (`assets/visuals/jellyfish/`)

Jellyfish was the first creature visual and the first to use variants (0.4.22, ADR-0005). Seven files are shared. See `visual.wgsl` for the item map, then `species`, `swim`, `body`, `mesh`, `looks` and `tank`. Species picks one of three variants.

- `moon/` draws the moon jelly. Its two skins meet at the margin. The shader fits arcs to the moving profile to estimate the length of the view ray through the jelly. Four tubes follow the underside to form the horseshoe gonads. They brighten with the bass. The oral arms have rolled lips and 135 rows of folds. Each tentacle gets 31 samples along its curve and one break. Its light fades with its projected width below one pixel.
- `glass/` draws the sea nettle, crystal jelly, atolla and comb jelly. The nettle and crystal have V-folded oral arms with three rows per link.
- `lion/` draws the lion's mane. Its central mass covers by depth. Its strands guide up to 1,024 hairs per animal.

The moon jelly's Refraction slider (0 to 2, default 1) controls both bending and absorption in a shared space. Both skins take part so the lens works from below as well. At zero the refraction passes are skipped. The factory scenes Jellyfish and Giants keep it at zero: at tank distance it does not show, and it costs about 0.7 ms at 2560x1440.

Each variant defines `SECTORS`, `ARM_CORNERS`, `CORNERS_J` and the functions the shared files call (`arms_vertex`, `extra_vertex`, `arm_paint`, `extra_paint`, `bell_shade` and `point`).

One species per layer (moon jelly, sea nettle, crystal jelly, atolla, comb jelly, lion's mane) in a 3D tank as wide and tall as the picture, seen slightly from below by a slowly drifting camera, or in a close-up that follows one jelly.

Each jelly uses five prepare items for its state and light. Its bell has 25 profile nodes and two skins of 24 rings each, with 128 sectors for the moon and 64 for the others. Up to 160 strands and four oral arms follow chains of 16 links. The glow in the water is a sprite. It lights four layers of marine snow.

Every light answers its own part of the sound, smoothed and bounded, scaled by the layer's Motion (ADR-0007; it was the Jellyfish's own Music setting: Natural, Reactive or Performance); without music they still swim and glow on their own.

Cost: 0.5 to 0.7 ms for four of a species at 1600x1000, about 1.5 for six moon jellies at 2560x1440 with snow; a close-up (one bell filling the screen) about 2.4.

### Sigil (`assets/visuals/sigil/`)

The twelfth port and the last: with it no visual is compiled in.

- Its CPU state is 81 prepare items: the rebuild (lit, going out, the pending seed, last track, the New arrangement count), the slews and turns, six grouped bands, the arrangement (13 items, built on a rebuild from a seed out of `V.track`), this frame's trace points, 24 ray slots and 16 drips of two items.
- Every item works out the frame's events (rebuild, ray strike and which slots it takes, drip spawn) from last frame's items the same way; item 7 also says which rays and drips are live, as bits, so `shade` visits only those.
- Afterimages are the new `trail`; the format also gained `button`, `zero` and `decimals` controls, 24 params, and `V.hits`, `V.strengths`, `V.confidence`, `V.silent`, `chroma_slow()`.
- The arrangement comes from a different random sequence, so a track's glyph differs from the compiled-in one's; for the A/B the old build was patched to the same sequence and drew the same glyph.
- Cost: 2.7 ms at 2560x1440 against 2.8 (after replacing a runtime vector index in the ring loop, which had cost 0.8 ms).
- Building it takes about 1.4 s on D3D (FXC, then the driver); a first version took 2.8 s, from a struct of arrays copied about and the ray picking inlined twice (see the guide's budget).

### Kaleidoscope (`assets/visuals/kaleido/`)

The eleventh, on the new picture feed: each picture's window (angle, drift phase, turn direction) is a prepare item, the outgoing one handed over when `V.picture_count` changes; 0.11 ms compiled in, 0.17 loaded.

### Flow-field ribbons (`assets/visuals/ribbons/`)

The tenth: up to 65536 particles, two prepare items each (position and last position; age, life, seed, pitch class), advected through the curl-noise field and the twelve chroma vortices in the prepare step, each drawn as a quad round its last step (131072 triangles, Gaussian stroke in `paint`), trails by feedback; 0.17 ms at 12000 particles and about 0.41 at 65536, as before.

Since 0.4.70 it has two variants picked by Path: `free/` (the above, unchanged) and `fall/`.

`fall/` (after vizz.fm's Light Fall; it serves Path Fall and, since 0.4.71, Whirlpools, where the column is two spirals in the back wall, the left clockwise and the right against, each letting its strands go downward in the middle): up to 2048 strands, one prepare item each (head's place along the path, place across it, pitch class and seed), bound to a path in 3D (a column from high above, an arc of radius Bend, a floor running toward the camera and past it, fanning out and flattening), the curl noise their Meander; each strand is a strip of 64 segments built in `vertex` from the path (projected through its own look-at camera: Front, Side or Inside), its width by perspective and depth of field (wider and dimmer away from the focus, keeping its light), plus up to 2048 dust streaks on a shared clock (266240 triangles). `paint` scales by what Persistence lets build up, so a still strand looks the same at any Persistence. The shared file holds the noise, `stroke_colour` and the trail.

- Cost: 0.55 ms for the default 320 strands at 1600x1000, 1.55 at 2048 with full dust; at 2560x1440 the factory scenes' visual is 0.25 (Whirlpools) to 0.81 ms (Inside the fall).
- A triangle that `vertex` leaves out must be left out by all three corners: a corner dropped alone lands at the middle of the screen and the triangle becomes a sliver to there (0.4.70 dropped the corners at a strand's dark tips this way).

### Bug eyed (`assets/visuals/eyes/`)

Two variants since 0.4.72, picked by Style: `cartoon/` (the original, unchanged) and `real/`, eyes traced per pixel like real ones (`eye.wgsl` the tracing, items and gaze, `iris.wgsl`, `light.wgsl` the room, the white and the cornea). Design layers White, Veins, Iris, Cornea, Reflections, Lids, Lashes.

- **0.4.72.** The eyeball a sphere, the cornea a smaller one bulging from it to the limbus (real proportions, in eyeball radii), a ray on the cornea split by Fresnel into the room it mirrors (a softbox above left, a strip light right) and the light refracted onto the iris; the iris procedural (fibres in four sizes and bundles, collarette, crypts, furrows, limbal ring, ruff, freckles; five pigments), measured from the pupil's edge so a wide pupil bunches it; the white wet and translucent, with ten wandering, tapering, branching vessels and capillaries.
- **0.4.73.** `lids.wgsl` put each eye under a skin shell 1.13 eyeball radii wide (clear of the cornea) opened in an almond in the head's frame (the upper lid riding with the gaze's height, blinks shut in about 80 ms and open in about 200), the margins rolled, pink and wet, a line of tears on the lower one, the caruncle in the inner corner, the lids' shadow on the eye, upper lashes in three curved pieces (clumped, fanning, thicker at the root) and a sparser lower row, the skin's crease, brow and under-eye, fading into the dark round each eye; Dark lays the eyes out in pairs 5.25 eyeball radii apart, inner corners facing, a pair sharing one iris colour; Loose is the bare eyeballs.
- **0.4.74.** The lids are real geometry: a signed distance field marched per pixel (a shell 1.015 to 1.115 eyeball radii, rising into the brow, folding at the crease, rolling under the lower lid, swelling into the cheek, cut open in an almond with rounded edges: the margins), lit from its own normals with soft shadows toward the key light and occlusion, the lids' shadow and the lashes' on the eye; the room the eye mirrors has a small bright softbox, a four-paned window and dim walls, so the cornea shows real catchlights; the iris is lit by its own relief.
- **0.4.75.** A face carries on round the eye (`face_z`: the brow forward, the nose's bridge rising on the inner side, the temple falling away, the cheek, a socket the eye sits in; joined to the lids with a smooth min, the opening cut through both only near the eye), lit by a soft fall-off from the eye instead of an oval spot, with an eyebrow of hairs in Macro (`brow_cover`).
- **0.4.76.** The skin has pores on a jittered cellular grid (`pores_at`), crossing micro-lines, a two-lobe sheen (oilier in patches), the upper lid's crease drawn as its own arch with the fold's shadow, and a tear line that catches the softbox; `"levelling": "bright"` so the auto exposure does not lift the dark round the eyes into glowing skin. Factory scenes Macro eye and Eyes in the dark.

### Crystal (`assets/visuals/crystal/`)

The ninth: the CPU's shard poses (quaternions, scales, opacity, colour, ease), tumble and eased group tilt are 84 prepare items, a beat re-poses the shard a hash of the beat count picks (so every item agrees); `vertex` builds each shard's corners with quaternion maths, sorts solid shards far to near, and draws 64 faces then 96 edge quads (256 triangles), glass with alpha 0, solid with coverage; 0.07 ms both ways.

### Waves (`assets/visuals/waves/`)

The eighth: up to 160 rows of 256 points in 10402 prepare items (Loop's clock and packing; the smoothing holds the end columns, so it runs pass by pass in a shrinking window), drawn as 163200 triangles, each row a black fill (alpha 1) then its line quads (premultiplied coverage), far rows first; 0.20 ms both ways.

### Ripples (`assets/visuals/ripples/`)

The seventh and the first in triangles: a 160 x 160 grid (51200 triangles) whose corners `vertex` places by the old projection, far row first so near hills cover far ones, printed per pixel in `paint` (contours, dots or grid by `fwidth`); flow, swell and four beat rings (seeded by `V.track`) are prepare items. 0.26 ms both ways.

### Black hole (`assets/visuals/blackhole/`)

Id `starfield`. The sixth: the 380-line ray march carried over almost unchanged (generated from the old `starfield.wgsl`: its uniform became a private struct `P` that `shade` fills per pixel from `params()`, `V` and one prepare item holding the slewed bass, slewed energy, disk phase and camera azimuth; its `band()` became `hole_band()`), 4.0 ms compiled in and 4.15 loaded.

### Loop (`assets/visuals/loop/`)

The fifth: up to 120 waveform rings of 256 points kept in 7802 prepare items (a ring clock every item works out the same way, four columns per item, one level per ring from last frame's values), the repeated smoothing passes folded into one precomputed kernel per pass count, and every ring drawn as one line broken between rings (0.09 ms compiled in, 0.13 loaded).

### Phosphor scope (`assets/visuals/scope/`)

The fourth: feedback for the phosphor, a beam-style line through exactly the samples that arrived this frame (from last frame's final one, so the trace is continuous), Frequency colouring from zero crossings in the shader (0.11 ms either mode; the compiled-in one did the crossings on the CPU).

Shipped visuals whose folder is missing or broken load from the copies inside the app, so the scope, every missing visual's stand-in, is always there.

### Spiral (`assets/visuals/spiral/`)

The third port, a line visual with its drift, turn and beat kick in one prepare item (0.26 ms compiled in, 0.20 loaded).

### Spectrum wheel (`assets/visuals/wheel/`)

The second port of a compiled-in visual: its CPU state (turn, beat jumps, the walking band offset, smoothed wedge levels) lives in a prepare step, item 0 for the wheel and one item per wedge holding its finished colour.

How a visual is built: on a worker thread (`shader_visual::Shared`), so the render thread never waits on FXC or the driver. A layer whose pipelines have not arrived reports `Scene::ready() == false`; the director then holds the slot dark, keeps the visual it replaced drawing in its outgoing seat (its fade paused), and remembers a scene switch's fade timing for when the new one is ready. Builds are kept by a hash of the composed source and flags, so a visual is compiled once a run and every layer showing it shares the pipelines (the bind group layouts are shared for that), and restoring an edited file reuses the earlier build. At startup `prewarm` queues every visual the scenes use and then the rest of the list, behind anything a layer is waiting for (a waiting layer's job jumps the queue). All 18 factory visuals build in about 6 s in the background; through four scene switches during and after it, the longest frame was 12 ms (2560x1440, release), where building on the render thread had stalled up to 2.7 s.

How the prepare step runs: a compute pass (`cs_main`, generated after the visual's code, 64 per workgroup) writes one of two item buffers while reading the other through `item()`; the fragment pass then reads the one just written. Eclipse moved its dot levels, positions and colours there: 1.1 → 0.69 ms at 16 dots and 4.5 → 2.7 at 64 (2560x1440, release), under the old compiled-in Eclipse's 0.8 and 3.5.

The album art is resampled on the CPU to 512 x 512 once per track (`image`'s triangle filter) and written into an sRGB texture each loaded visual owns; `has_art` took the uniform's old pad slot, so the layout did not move.

How the line runs: a compute pass (`cs_line`, after `cs_main`) writes each `point(i)` as two vec4 into a storage buffer; the engine's own `visual_lines.wgsl` draws instance i as the quad from point i to i + 1 (soft edge, round caps at half strength so joins do not double, colour and width blended along it), additively into the visual's output after the `shade` pass. Factory example: **Harmonograph** (6000 points, 0.19 ms).

What a loaded visual cannot do yet (a shared space is the start of the first): a depth test, pictures of its own (only the album art and the photos folder), state that survives a restart. Each is a possible extension of the format; the guide's "Current limits" has the list.
