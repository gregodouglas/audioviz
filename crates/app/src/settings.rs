//! User settings: everything the panel can change, persisted as JSON
//! (`config.rs`). New fields must have a serde default so old files load;
//! removed or renamed fields must be migrated in `config::migrate`, never
//! dropped.
//!
//! Model: a **visual** is a renderer (scope, ribbons, starfield); a **layer**
//! is one instance of a visual with its own parameters, opacity and audio
//! band; a **scene** is the composition of up to `MAX_LAYERS` layers plus the
//! post settings, saved by name (`scene_store.rs`).

use serde::{Deserialize, Serialize};

pub const MAX_LAYERS: usize = 8;

/// Mirror geometry of a kaleidoscope fold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoldMode {
    /// Two mirrors: N-fold symmetry around the apex.
    Radial,
    /// Three mirrors at 60 degrees: a triangular tiling of one cell.
    Tiled,
    /// Rotation only, no mirror: spinning blades.
    Pinwheel,
}

/// Kaleidoscope fold modifier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fold {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub mode: FoldMode,
    pub segments: u32,
    /// Rotation, radians per second at average energy.
    pub speed: f32,
    pub zoom: f32,
    /// Apex offset from the source's centre (image half-heights).
    pub offset: f32,
    /// How fast the apex wanders.
    pub wander: f32,
    /// 0 = fixed segments; N = step to a new count every N beats.
    pub step_beats: u32,
    /// How much energy, onsets and bass move it.
    pub react: f32,
}

impl Default for Fold {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), mode: FoldMode::Radial, segments: 8, speed: 0.15, zoom: 1.0, offset: 0.25, wander: 1.0, step_beats: 0, react: 1.0 }
    }
}

/// The pre-chain `fold` field (one build, 2026-10-17); read for migration only.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegacyFold {
    pub enabled: bool,
    pub mode: FoldMode,
    pub segments: u32,
    pub speed: f32,
    pub zoom: f32,
    pub react: f32,
}

impl Default for LegacyFold {
    fn default() -> Self {
        Self { enabled: false, mode: FoldMode::Radial, segments: 8, speed: 0.15, zoom: 1.0, react: 1.0 }
    }
}

/// Feedback / echo modifier: last frame's result zoomed, spun and faded under this one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feedback {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub decay: f32,
    /// Zoom rate per second (positive = outward).
    pub zoom: f32,
    /// Spin, radians per second.
    pub spin: f32,
    pub react: f32,
}

impl Default for Feedback {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), decay: 0.9, zoom: 0.25, spin: 0.1, react: 1.0 }
    }
}

/// Polar wrap modifier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Polar {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// false = wrap (x becomes angle), true = unwrap (the inverse).
    pub unwrap: bool,
    pub radius: f32,
    pub spin: f32,
    pub react: f32,
}

impl Default for Polar {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), unwrap: false, radius: 1.0, spin: 0.1, react: 1.0 }
    }
}

/// Ripple modifier: rings on beats, plus a standing sine warp.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ripple {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub amount: f32,
    pub wavelength: f32,
    pub speed: f32,
    pub sine: f32,
    pub react: f32,
}

impl Default for Ripple {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), amount: 0.04, wavelength: 0.15, speed: 0.8, sine: 0.0, react: 1.0 }
    }
}

/// What colours an edge outline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EdgeColour {
    /// The picture's own hue under the edge.
    #[default]
    Picture,
    /// The layer tint.
    Tint,
    /// The layer's palette, by the edge's direction; the palette's cycle turns it.
    Palette,
}

impl EdgeColour {
    pub const ALL: [EdgeColour; 3] = [EdgeColour::Picture, EdgeColour::Tint, EdgeColour::Palette];
    pub fn name(self) -> &'static str {
        match self {
            EdgeColour::Picture => "Picture",
            EdgeColour::Tint => "Tint",
            EdgeColour::Palette => "Palette",
        }
    }
}

/// Edge (Sobel outline) modifier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edge {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub strength: f32,
    /// Share of the original kept underneath.
    pub keep: f32,
    pub colour: EdgeColour,
    /// Pre-`colour` flag (one build, 2026-10-17); read for migration only.
    #[serde(skip_serializing)]
    pub tinted: bool,
    pub react: f32,
}

impl Default for Edge {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), strength: 1.5, keep: 0.0, colour: EdgeColour::Picture, tinted: false, react: 1.0 }
    }
}

/// Chromatic split modifier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChromaSplit {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub amount: f32,
    pub radial: bool,
    pub react: f32,
}

impl Default for ChromaSplit {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), amount: 0.012, radial: true, react: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaskShape {
    Circle,
    Band,
    Hex,
}

/// Mask modifier: keep the picture inside (or outside) a soft shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mask {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub shape: MaskShape,
    pub radius: f32,
    pub soft: f32,
    pub invert: bool,
    pub react: f32,
}

impl Default for Mask {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), shape: MaskShape::Circle, radius: 0.7, soft: 0.1, invert: false, react: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FractalMode {
    /// Kaleidoscopic IFS: fold, rotate, scale, shift; the cell recurs at every scale.
    Kifs,
    /// z^2 + c warp: the picture pulled into Julia-set filaments.
    Julia,
}

/// Fractal modifier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fractal {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub mode: FractalMode,
    pub iterations: u32,
    /// KIFS scale per step (>1 shrinks the cell each level).
    pub scale: f32,
    /// KIFS rotation per step, radians; Julia: speed of c's orbit.
    pub angle: f32,
    /// KIFS shift per step; Julia: radius of c's orbit.
    pub offset: f32,
    pub zoom: f32,
    /// Weight of each deeper level relative to the one above.
    pub falloff: f32,
    pub react: f32,
}

impl Default for Fractal {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), mode: FractalMode::Kifs, iterations: 4, scale: 1.9, angle: 0.35, offset: 0.8, zoom: 1.0, falloff: 0.8, react: 1.0 }
    }
}

/// Luminescence modifier: fresh glow, hue-shifted afterglow, UV saturation, sparkle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Luminescence {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// Fast pool release, seconds.
    pub fresh_s: f32,
    /// Slow pool release, seconds (the afterglow).
    pub afterglow_s: f32,
    pub fresh_gain: f32,
    pub afterglow_gain: f32,
    /// Afterglow hue, degrees away from the glow colour.
    pub hue_shift: f32,
    /// Glow in the picture's own colours (so a palette carries through)
    /// instead of the layer tint.
    pub own_colour: bool,
    /// Extra excitation on onsets.
    pub excite: f32,
    /// Fluorescent saturation of the excited picture.
    pub uv: f32,
    pub sparkle: f32,
    pub react: f32,
}

impl Default for Luminescence {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), fresh_s: 0.35, afterglow_s: 4.0, fresh_gain: 0.6, afterglow_gain: 0.5, hue_shift: -140.0, own_colour: true, excite: 1.5, uv: 0.6, sparkle: 1.0, react: 1.0 }
    }
}

/// Palette grade modifier: recolour the picture through the layer's palette.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grade {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// false = by brightness (gradient map), true = by the picture's hue.
    pub by_hue: bool,
    pub amount: f32,
    pub react: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), by_hue: false, amount: 1.0, react: 1.0 }
    }
}

/// A layer's palette: a preset by name, or its own stops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaletteSel {
    /// "none" = the layer colours itself as before; a preset name; or "custom".
    pub name: String,
    pub custom: Vec<crate::color::Stop>,
    /// How far visuals lean on the palette instead of their own colouring.
    pub amount: f32,
    /// Cycles per second the palette shifts along itself (0 = still).
    pub cycle: f32,
    pub cyclic: bool,
    pub react: f32,
}

impl Default for PaletteSel {
    fn default() -> Self {
        Self { name: "none".into(), custom: crate::color::default_custom(), amount: 1.0, cycle: 0.0, cyclic: true, react: 1.0 }
    }
}

impl PaletteSel {
    pub fn active(&self) -> bool {
        self.name != "none"
    }
    /// The stops this selection means (a preset's, or the custom list).
    pub fn stops(&self) -> Vec<crate::color::Stop> {
        if self.name == "custom" {
            self.custom.clone()
        } else {
            crate::color::preset(&self.name).map(|p| p.stops.to_vec()).unwrap_or_else(|| crate::color::preset("phosphor").unwrap().stops.to_vec())
        }
    }
}

/// A modifier: one full-screen pass over a layer's picture before the mix.
/// A layer runs an ordered chain of up to `MAX_MODS`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Modifier {
    Fold(Fold),
    Feedback(Feedback),
    Polar(Polar),
    Ripple(Ripple),
    Edge(Edge),
    Chroma(ChromaSplit),
    Mask(Mask),
    Fractal(Fractal),
    Lumi(Luminescence),
    Grade(Grade),
    Halftone(Halftone),
    Warp(Warp),
    Lines(Lines),
    Mirror(Mirror),
    Glow(Glow),
    Vignette(Vignette),
    Colorify(Colorify),
}

pub const MAX_MODS: usize = 8;

impl Modifier {
    /// Every kind with a constructor, in the order the panel offers them.
    pub const KINDS: [(&'static str, fn() -> Modifier); 17] = [
        ("Palette", || Modifier::Grade(Grade::default())),
        ("Kaleidoscope", || Modifier::Fold(Fold::default())),
        ("Fractal", || Modifier::Fractal(Fractal::default())),
        ("Luminescence", || Modifier::Lumi(Luminescence::default())),
        ("Feedback", || Modifier::Feedback(Feedback::default())),
        ("Polar", || Modifier::Polar(Polar::default())),
        ("Ripple", || Modifier::Ripple(Ripple::default())),
        ("Edge", || Modifier::Edge(Edge::default())),
        ("Chroma split", || Modifier::Chroma(ChromaSplit::default())),
        ("Mask", || Modifier::Mask(Mask::default())),
        ("Halftone", || Modifier::Halftone(Halftone::default())),
        ("Warp", || Modifier::Warp(Warp::default())),
        ("Scanlines", || Modifier::Lines(Lines::default())),
        ("Mirror", || Modifier::Mirror(Mirror::default())),
        ("Glow", || Modifier::Glow(Glow::default())),
        ("Vignette", || Modifier::Vignette(Vignette::default())),
        ("Colorify", || Modifier::Colorify(Colorify::default())),
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Modifier::Fold(_) => "Kaleidoscope",
            Modifier::Feedback(_) => "Feedback",
            Modifier::Polar(_) => "Polar",
            Modifier::Ripple(_) => "Ripple",
            Modifier::Edge(_) => "Edge",
            Modifier::Chroma(_) => "Chroma split",
            Modifier::Mask(_) => "Mask",
            Modifier::Fractal(_) => "Fractal",
            Modifier::Lumi(_) => "Luminescence",
            Modifier::Grade(_) => "Palette",
            Modifier::Halftone(_) => "Halftone",
            Modifier::Warp(_) => "Warp",
            Modifier::Lines(_) => "Scanlines",
            Modifier::Mirror(_) => "Mirror",
            Modifier::Glow(_) => "Glow",
            Modifier::Vignette(_) => "Vignette",
            Modifier::Colorify(_) => "Colorify",
        }
    }

    /// One line for a tooltip: what the effect does to the layer's picture.
    pub fn summary(&self) -> &'static str {
        match self {
            Modifier::Fold(_) => "Mirrors the picture into radial, pinwheel or tiled segments that turn with the music.",
            Modifier::Feedback(_) => "Last frame echoed under this one, zooming and turning: trails and tunnels.",
            Modifier::Polar(_) => "Wraps left-to-right around the centre (a scope becomes a ring), or unwraps it.",
            Modifier::Ripple(_) => "Water rings launched from the centre on beats, plus a standing wave.",
            Modifier::Edge(_) => "Keeps only the outlines, coloured by the picture, the tint or the palette.",
            Modifier::Chroma(_) => "Splits red, green and blue apart, pulsing with treble and onsets.",
            Modifier::Mask(_) => "Cuts the layer to a circle, band or hexagon so layers can share the frame.",
            Modifier::Fractal(_) => "Repeats the picture inside itself at every scale (folded IFS or Julia). The heaviest effect.",
            Modifier::Lumi(_) => "Dual phosphor: a fresh glow plus a long afterglow in a shifted hue, sparkling on transients.",
            Modifier::Grade(_) => "Recolours the picture through the layer's palette, by brightness or by hue.",
            Modifier::Halftone(_) => "Reprints the picture as a screen of dots, lines or crosses, drifting toward one ink.",
            Modifier::Warp(_) => "Pulls the picture through a flowing noise field: heat haze to liquid.",
            Modifier::Lines(_) => "Fine stripes over the picture, the broadcast texture; they crawl with the music.",
            Modifier::Mirror(_) => "One side reflected across the middle; can flip sides on beats.",
            Modifier::Glow(_) => "The bright parts blurred wide and added back in their own colours.",
            Modifier::Vignette(_) => "Darkens the edges of the frame, from its rectangle to a circle.",
            Modifier::Colorify(_) => "Reprints the picture in one ink (the tint, or the palette by brightness), drifting in hue.",
        }
    }

    pub fn enabled(&self) -> bool {
        *self.enabled_ref()
    }

    pub fn mix(&self) -> f32 {
        match self {
            Modifier::Fold(k) => k.mix,
            Modifier::Feedback(k) => k.mix,
            Modifier::Polar(k) => k.mix,
            Modifier::Ripple(k) => k.mix,
            Modifier::Edge(k) => k.mix,
            Modifier::Chroma(k) => k.mix,
            Modifier::Mask(k) => k.mix,
            Modifier::Fractal(k) => k.mix,
            Modifier::Lumi(k) => k.mix,
            Modifier::Grade(k) => k.mix,
            Modifier::Halftone(k) => k.mix,
            Modifier::Warp(k) => k.mix,
            Modifier::Lines(k) => k.mix,
            Modifier::Mirror(k) => k.mix,
            Modifier::Glow(k) => k.mix,
            Modifier::Vignette(k) => k.mix,
            Modifier::Colorify(k) => k.mix,
        }
    }

    /// The band this modifier follows (`None` = the layer's own).
    pub fn band(&self) -> Option<AudioBand> {
        match self {
            Modifier::Fold(k) => k.band,
            Modifier::Feedback(k) => k.band,
            Modifier::Polar(k) => k.band,
            Modifier::Ripple(k) => k.band,
            Modifier::Edge(k) => k.band,
            Modifier::Chroma(k) => k.band,
            Modifier::Mask(k) => k.band,
            Modifier::Fractal(k) => k.band,
            Modifier::Lumi(k) => k.band,
            Modifier::Grade(k) => k.band,
            Modifier::Halftone(k) => k.band,
            Modifier::Warp(k) => k.band,
            Modifier::Lines(k) => k.band,
            Modifier::Mirror(k) => k.band,
            Modifier::Glow(k) => k.band,
            Modifier::Vignette(k) => k.band,
            Modifier::Colorify(k) => k.band,
        }
    }

    pub fn band_mut(&mut self) -> &mut Option<AudioBand> {
        match self {
            Modifier::Fold(k) => &mut k.band,
            Modifier::Feedback(k) => &mut k.band,
            Modifier::Polar(k) => &mut k.band,
            Modifier::Ripple(k) => &mut k.band,
            Modifier::Edge(k) => &mut k.band,
            Modifier::Chroma(k) => &mut k.band,
            Modifier::Mask(k) => &mut k.band,
            Modifier::Fractal(k) => &mut k.band,
            Modifier::Lumi(k) => &mut k.band,
            Modifier::Grade(k) => &mut k.band,
            Modifier::Halftone(k) => &mut k.band,
            Modifier::Warp(k) => &mut k.band,
            Modifier::Lines(k) => &mut k.band,
            Modifier::Mirror(k) => &mut k.band,
            Modifier::Glow(k) => &mut k.band,
            Modifier::Vignette(k) => &mut k.band,
            Modifier::Colorify(k) => &mut k.band,
        }
    }

    /// The sliders following the music.
    pub fn links(&self) -> &crate::links::FxLinks {
        match self {
            Modifier::Fold(k) => &k.links,
            Modifier::Feedback(k) => &k.links,
            Modifier::Polar(k) => &k.links,
            Modifier::Ripple(k) => &k.links,
            Modifier::Edge(k) => &k.links,
            Modifier::Chroma(k) => &k.links,
            Modifier::Mask(k) => &k.links,
            Modifier::Fractal(k) => &k.links,
            Modifier::Lumi(k) => &k.links,
            Modifier::Grade(k) => &k.links,
            Modifier::Halftone(k) => &k.links,
            Modifier::Warp(k) => &k.links,
            Modifier::Lines(k) => &k.links,
            Modifier::Mirror(k) => &k.links,
            Modifier::Glow(k) => &k.links,
            Modifier::Vignette(k) => &k.links,
            Modifier::Colorify(k) => &k.links,
        }
    }

    /// The wet/dry mix and the links together (two fields, borrowed at once).
    pub fn mix_and_links_mut(&mut self) -> (&mut f32, &mut crate::links::FxLinks) {
        match self {
            Modifier::Fold(k) => (&mut k.mix, &mut k.links),
            Modifier::Feedback(k) => (&mut k.mix, &mut k.links),
            Modifier::Polar(k) => (&mut k.mix, &mut k.links),
            Modifier::Ripple(k) => (&mut k.mix, &mut k.links),
            Modifier::Edge(k) => (&mut k.mix, &mut k.links),
            Modifier::Chroma(k) => (&mut k.mix, &mut k.links),
            Modifier::Mask(k) => (&mut k.mix, &mut k.links),
            Modifier::Fractal(k) => (&mut k.mix, &mut k.links),
            Modifier::Lumi(k) => (&mut k.mix, &mut k.links),
            Modifier::Grade(k) => (&mut k.mix, &mut k.links),
            Modifier::Halftone(k) => (&mut k.mix, &mut k.links),
            Modifier::Warp(k) => (&mut k.mix, &mut k.links),
            Modifier::Lines(k) => (&mut k.mix, &mut k.links),
            Modifier::Mirror(k) => (&mut k.mix, &mut k.links),
            Modifier::Glow(k) => (&mut k.mix, &mut k.links),
            Modifier::Vignette(k) => (&mut k.mix, &mut k.links),
            Modifier::Colorify(k) => (&mut k.mix, &mut k.links),
        }
    }

    /// A slider's value by its field's name (what a link stores), for the
    /// sliders that can follow the music: "mix" and the effect's own.
    pub fn number_mut(&mut self, name: &str) -> Option<&mut f32> {
        match self {
            Modifier::Fold(k) => match name {
                "mix" => Some(&mut k.mix),
                "speed" => Some(&mut k.speed), "zoom" => Some(&mut k.zoom), "offset" => Some(&mut k.offset), "wander" => Some(&mut k.wander), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Feedback(k) => match name {
                "mix" => Some(&mut k.mix),
                "decay" => Some(&mut k.decay), "zoom" => Some(&mut k.zoom), "spin" => Some(&mut k.spin), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Polar(k) => match name {
                "mix" => Some(&mut k.mix),
                "radius" => Some(&mut k.radius), "spin" => Some(&mut k.spin), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Ripple(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "wavelength" => Some(&mut k.wavelength), "speed" => Some(&mut k.speed), "sine" => Some(&mut k.sine), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Edge(k) => match name {
                "mix" => Some(&mut k.mix),
                "strength" => Some(&mut k.strength), "keep" => Some(&mut k.keep), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Chroma(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Mask(k) => match name {
                "mix" => Some(&mut k.mix),
                "radius" => Some(&mut k.radius), "soft" => Some(&mut k.soft), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Fractal(k) => match name {
                "mix" => Some(&mut k.mix),
                "scale" => Some(&mut k.scale), "angle" => Some(&mut k.angle), "offset" => Some(&mut k.offset), "zoom" => Some(&mut k.zoom), "falloff" => Some(&mut k.falloff), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Lumi(k) => match name {
                "mix" => Some(&mut k.mix),
                "fresh_gain" => Some(&mut k.fresh_gain), "fresh_s" => Some(&mut k.fresh_s), "afterglow_gain" => Some(&mut k.afterglow_gain), "afterglow_s" => Some(&mut k.afterglow_s), "hue_shift" => Some(&mut k.hue_shift), "uv" => Some(&mut k.uv), "excite" => Some(&mut k.excite), "sparkle" => Some(&mut k.sparkle), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Grade(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Halftone(k) => match name {
                "mix" => Some(&mut k.mix),
                "cell" => Some(&mut k.cell), "angle" => Some(&mut k.angle), "gamma" => Some(&mut k.gamma), "mono" => Some(&mut k.mono), "drift" => Some(&mut k.drift), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Warp(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "scale" => Some(&mut k.scale), "speed" => Some(&mut k.speed), "twist" => Some(&mut k.twist), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Lines(k) => match name {
                "mix" => Some(&mut k.mix),
                "pitch" => Some(&mut k.pitch), "angle" => Some(&mut k.angle), "cut" => Some(&mut k.cut), "glow" => Some(&mut k.glow), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Mirror(k) => match name {
                "mix" => Some(&mut k.mix),
                "flip" => Some(&mut k.flip), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Glow(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "size" => Some(&mut k.size), "threshold" => Some(&mut k.threshold), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Vignette(k) => match name {
                "mix" => Some(&mut k.mix),
                "amount" => Some(&mut k.amount), "softness" => Some(&mut k.softness), "roundness" => Some(&mut k.roundness), "react" => Some(&mut k.react),
                _ => None,
            },
            Modifier::Colorify(k) => match name {
                "mix" => Some(&mut k.mix),
                "strength" => Some(&mut k.strength), "speed" => Some(&mut k.speed), "react" => Some(&mut k.react),
                _ => None,
            },
        }
    }

    /// Always on (not in the effects director's pool).
    pub fn pinned(&self) -> bool {
        match self {
            Modifier::Fold(k) => k.pinned,
            Modifier::Feedback(k) => k.pinned,
            Modifier::Polar(k) => k.pinned,
            Modifier::Ripple(k) => k.pinned,
            Modifier::Edge(k) => k.pinned,
            Modifier::Chroma(k) => k.pinned,
            Modifier::Mask(k) => k.pinned,
            Modifier::Fractal(k) => k.pinned,
            Modifier::Lumi(k) => k.pinned,
            Modifier::Grade(k) => k.pinned,
            Modifier::Halftone(k) => k.pinned,
            Modifier::Warp(k) => k.pinned,
            Modifier::Lines(k) => k.pinned,
            Modifier::Mirror(k) => k.pinned,
            Modifier::Glow(k) => k.pinned,
            Modifier::Vignette(k) => k.pinned,
            Modifier::Colorify(k) => k.pinned,
        }
    }

    pub fn pinned_mut(&mut self) -> &mut bool {
        match self {
            Modifier::Fold(k) => &mut k.pinned,
            Modifier::Feedback(k) => &mut k.pinned,
            Modifier::Polar(k) => &mut k.pinned,
            Modifier::Ripple(k) => &mut k.pinned,
            Modifier::Edge(k) => &mut k.pinned,
            Modifier::Chroma(k) => &mut k.pinned,
            Modifier::Mask(k) => &mut k.pinned,
            Modifier::Fractal(k) => &mut k.pinned,
            Modifier::Lumi(k) => &mut k.pinned,
            Modifier::Grade(k) => &mut k.pinned,
            Modifier::Halftone(k) => &mut k.pinned,
            Modifier::Warp(k) => &mut k.pinned,
            Modifier::Lines(k) => &mut k.pinned,
            Modifier::Mirror(k) => &mut k.pinned,
            Modifier::Glow(k) => &mut k.pinned,
            Modifier::Vignette(k) => &mut k.pinned,
            Modifier::Colorify(k) => &mut k.pinned,
        }
    }

    /// Bring a loaded modifier up to date (old fields into their successors).
    pub fn normalize(&mut self) {
        if let Modifier::Edge(k) = self {
            if k.tinted {
                k.colour = EdgeColour::Tint;
                k.tinted = false;
            }
        }
    }

    pub fn mix_mut(&mut self) -> &mut f32 {
        match self {
            Modifier::Fold(k) => &mut k.mix,
            Modifier::Feedback(k) => &mut k.mix,
            Modifier::Polar(k) => &mut k.mix,
            Modifier::Ripple(k) => &mut k.mix,
            Modifier::Edge(k) => &mut k.mix,
            Modifier::Chroma(k) => &mut k.mix,
            Modifier::Mask(k) => &mut k.mix,
            Modifier::Fractal(k) => &mut k.mix,
            Modifier::Lumi(k) => &mut k.mix,
            Modifier::Grade(k) => &mut k.mix,
            Modifier::Halftone(k) => &mut k.mix,
            Modifier::Warp(k) => &mut k.mix,
            Modifier::Lines(k) => &mut k.mix,
            Modifier::Mirror(k) => &mut k.mix,
            Modifier::Glow(k) => &mut k.mix,
            Modifier::Vignette(k) => &mut k.mix,
            Modifier::Colorify(k) => &mut k.mix,
        }
    }

    /// Fresh defaults of the same kind.
    pub fn reset(&mut self) {
        let enabled = self.enabled();
        *self = match self {
            Modifier::Fold(_) => Modifier::Fold(Fold::default()),
            Modifier::Feedback(_) => Modifier::Feedback(Feedback::default()),
            Modifier::Polar(_) => Modifier::Polar(Polar::default()),
            Modifier::Ripple(_) => Modifier::Ripple(Ripple::default()),
            Modifier::Edge(_) => Modifier::Edge(Edge::default()),
            Modifier::Chroma(_) => Modifier::Chroma(ChromaSplit::default()),
            Modifier::Mask(_) => Modifier::Mask(Mask::default()),
            Modifier::Fractal(_) => Modifier::Fractal(Fractal::default()),
            Modifier::Lumi(_) => Modifier::Lumi(Luminescence::default()),
            Modifier::Grade(_) => Modifier::Grade(Grade::default()),
            Modifier::Halftone(_) => Modifier::Halftone(Halftone::default()),
            Modifier::Warp(_) => Modifier::Warp(Warp::default()),
            Modifier::Lines(_) => Modifier::Lines(Lines::default()),
            Modifier::Mirror(_) => Modifier::Mirror(Mirror::default()),
            Modifier::Glow(_) => Modifier::Glow(Glow::default()),
            Modifier::Vignette(_) => Modifier::Vignette(Vignette::default()),
            Modifier::Colorify(_) => Modifier::Colorify(Colorify::default()),
        };
        *self.enabled_mut() = enabled;
    }

    fn enabled_ref(&self) -> &bool {
        match self {
            Modifier::Fold(m) => &m.enabled,
            Modifier::Feedback(m) => &m.enabled,
            Modifier::Polar(m) => &m.enabled,
            Modifier::Ripple(m) => &m.enabled,
            Modifier::Edge(m) => &m.enabled,
            Modifier::Chroma(m) => &m.enabled,
            Modifier::Mask(m) => &m.enabled,
            Modifier::Fractal(m) => &m.enabled,
            Modifier::Lumi(m) => &m.enabled,
            Modifier::Grade(m) => &m.enabled,
            Modifier::Halftone(m) => &m.enabled,
            Modifier::Warp(m) => &m.enabled,
            Modifier::Lines(m) => &m.enabled,
            Modifier::Mirror(m) => &m.enabled,
            Modifier::Glow(m) => &m.enabled,
            Modifier::Vignette(m) => &m.enabled,
            Modifier::Colorify(m) => &m.enabled,
        }
    }

    pub fn enabled_mut(&mut self) -> &mut bool {
        match self {
            Modifier::Fold(m) => &mut m.enabled,
            Modifier::Feedback(m) => &mut m.enabled,
            Modifier::Polar(m) => &mut m.enabled,
            Modifier::Ripple(m) => &mut m.enabled,
            Modifier::Edge(m) => &mut m.enabled,
            Modifier::Chroma(m) => &mut m.enabled,
            Modifier::Mask(m) => &mut m.enabled,
            Modifier::Fractal(m) => &mut m.enabled,
            Modifier::Lumi(m) => &mut m.enabled,
            Modifier::Grade(m) => &mut m.enabled,
            Modifier::Halftone(m) => &mut m.enabled,
            Modifier::Warp(m) => &mut m.enabled,
            Modifier::Lines(m) => &mut m.enabled,
            Modifier::Mirror(m) => &mut m.enabled,
            Modifier::Glow(m) => &mut m.enabled,
            Modifier::Vignette(m) => &mut m.enabled,
            Modifier::Colorify(m) => &mut m.enabled,
        }
    }
}

/// Mark shape of the halftone screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HalftoneShape {
    #[default]
    Dot,
    Line,
    Cross,
}

impl HalftoneShape {
    pub const ALL: [HalftoneShape; 3] = [HalftoneShape::Dot, HalftoneShape::Line, HalftoneShape::Cross];
    pub fn name(self) -> &'static str {
        match self {
            HalftoneShape::Dot => "Dots",
            HalftoneShape::Line => "Lines",
            HalftoneShape::Cross => "Crosses",
        }
    }
}

/// Halftone modifier: the picture re-printed as a screen of marks on a
/// rotated grid, in its own colours or one ink, drifting between the two.
/// Inspired by the halftone pass in Felix Turner's Uberviz.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Halftone {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub shape: HalftoneShape,
    /// Screen cell size, pixels.
    pub cell: f32,
    /// Screen angle, degrees.
    pub angle: f32,
    /// 0 = the picture's colours, 1 = one ink (the tint, or the palette by brightness).
    pub mono: f32,
    /// How far `mono` wanders on its own and with the music.
    pub drift: f32,
    /// Brightness curve into the mark size.
    pub gamma: f32,
    /// Use the layer palette as the ink.
    pub palette: bool,
    pub invert: bool,
    /// Cells breathe with the bass; onsets flash toward one ink.
    pub react: f32,
}

impl Default for Halftone {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), shape: HalftoneShape::Dot, cell: 9.0, angle: 15.0, mono: 0.5, drift: 0.6, gamma: 1.4, palette: true, invert: false, react: 1.0 }
    }
}

/// Warp modifier: the picture pulled through a flowing field of smooth noise.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Warp {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// Displacement at rest, pixels.
    pub amount: f32,
    /// Field detail: noise cycles across the screen.
    pub scale: f32,
    /// How fast the field flows.
    pub speed: f32,
    /// How much the field turns on itself.
    pub twist: f32,
    /// Noise octaves (1 = soft swells, 4 = churn).
    pub octaves: u32,
    /// Bass swells the displacement; onsets kick the flow.
    pub react: f32,
}

impl Default for Warp {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), amount: 24.0, scale: 3.0, speed: 0.25, twist: 0.5, octaves: 2, react: 1.0 }
    }
}

/// Scanlines modifier: fine stripes over the picture, the broadcast / print
/// texture, inspired by Uberviz's "Lines" pass.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lines {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// Stripe pitch, pixels.
    pub pitch: f32,
    /// Stripe angle, degrees (0 = horizontal lines).
    pub angle: f32,
    /// How much the stripes darken the picture.
    pub cut: f32,
    /// Faint stripes added over everything, including black, in the tint.
    pub glow: f32,
    /// Stripes crawl with the music.
    pub react: f32,
}

impl Default for Lines {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), pitch: 3.0, angle: 45.0, cut: 0.35, glow: 0.04, react: 0.5 }
    }
}

/// Which half of the picture a mirror keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MirrorSide {
    /// The left half, reflected to the right.
    #[default]
    Left,
    Right,
    Top,
    Bottom,
    /// The top-left quarter, reflected both ways.
    Quad,
}

impl MirrorSide {
    pub const ALL: [MirrorSide; 5] = [MirrorSide::Left, MirrorSide::Right, MirrorSide::Top, MirrorSide::Bottom, MirrorSide::Quad];
    pub fn name(self) -> &'static str {
        match self {
            MirrorSide::Left => "Left",
            MirrorSide::Right => "Right",
            MirrorSide::Top => "Top",
            MirrorSide::Bottom => "Bottom",
            MirrorSide::Quad => "Quad",
        }
    }
}

/// Mirror modifier: one side of the picture reflected across the middle (a
/// plain axis mirror; the kaleidoscope is the angular one). Optionally the
/// reflection adds to the picture instead of replacing the other side, and
/// beats can flip which side is kept.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mirror {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    pub side: MirrorSide,
    /// Add the reflection to the picture instead of replacing the far side.
    pub additive: bool,
    /// Chance that a beat flips the kept side.
    pub flip: f32,
    pub react: f32,
}

impl Default for Mirror {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), side: MirrorSide::Left, additive: false, flip: 0.0, react: 1.0 }
    }
}

/// Glow modifier: the bright parts of the picture blurred wide and added back
/// over it, the heavy halo frame of Uberviz's Lantern. A soft threshold picks
/// what glows; the blur runs at quarter resolution, separably.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glow {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// How much of the blur is added back.
    pub amount: f32,
    /// Blur width, 1 = about 40 px at 1440p.
    pub size: f32,
    /// Brightness below which nothing glows (soft knee).
    pub threshold: f32,
    /// The glow swells with the energy and onsets.
    pub react: f32,
}

impl Default for Glow {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), amount: 0.8, size: 1.0, threshold: 0.2, react: 0.5 }
    }
}

/// Vignette modifier: the edges of the frame darkened toward black.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vignette {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// How dark the corners go.
    pub amount: f32,
    /// Width of the fall-off.
    pub softness: f32,
    /// 0 follows the frame's rectangle, 1 is a circle.
    pub roundness: f32,
    /// The frame opens a little on the bass.
    pub react: f32,
}

impl Default for Vignette {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), amount: 0.6, softness: 0.5, roundness: 0.6, react: 0.3 }
    }
}

/// Colorify modifier: the picture reprinted in one ink by its luminance, the
/// ink being the tint or a place on the palette, drifting in hue. The other
/// half of Uberviz's colour / monochrome look.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colorify {
    pub enabled: bool,
    /// Wet/dry: 1 = the pass's full effect, 0 = the picture untouched.
    pub mix: f32,
    /// Audio band this effect follows; none = the layer's own.
    pub band: Option<AudioBand>,
    /// Always on: kept out of the effects director's pool.
    pub pinned: bool,
    /// Sliders following the music (ADR-0006 step 5), as a visual's links.
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
    /// 1 = one ink, 0 = the picture's own colours.
    pub strength: f32,
    /// Ink from the palette (by luminance) instead of the tint.
    pub palette: bool,
    /// Hue drift, degrees per second (in palette mode, a turn is the whole palette).
    pub speed: f32,
    /// Energy speeds the drift, onsets kick it.
    pub react: f32,
}

impl Default for Colorify {
    fn default() -> Self {
        Self { enabled: true, mix: 1.0, band: None, pinned: false, links: crate::links::FxLinks::default(), strength: 1.0, palette: false, speed: 12.0, react: 0.5 }
    }
}

/// How a director runs: by hand, by the system, or by a saved sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DirectorMode {
    /// Off: nothing moves unless you move it.
    #[default]
    Manual,
    /// The system decides, on beats and cues.
    Auto,
    /// A saved sequence for one song (comes with the studio timeline).
    Cue,
}

impl DirectorMode {
    pub fn name(self) -> &'static str {
        match self {
            DirectorMode::Manual => "Manual",
            DirectorMode::Auto => "Auto",
            DirectorMode::Cue => "Cue",
        }
    }
}

/// The effects director of one layer: on a cadence of beats it picks which
/// of the layer's pool effects are live and fades the others out, so the
/// look of the layer changes through a song. Pinned effects stay on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectsDirector {
    pub mode: DirectorMode,
    /// Roll every this many beats.
    pub every: u32,
    /// How many pool effects are live at once.
    pub live: u32,
    /// Chance a roll changes nothing.
    pub rest: f32,
    /// Seconds an effect takes to fade in or out.
    pub fade_s: f32,
}

impl Default for EffectsDirector {
    fn default() -> Self {
        Self { mode: DirectorMode::Manual, every: 4, live: 1, rest: 0.5, fade_s: 0.6 }
    }
}

/// Where a layer takes its colour from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TintMode {
    /// The scene tint (which itself may follow the album art).
    Scene,
    /// The album art's dominant colour, whatever the scene tint does.
    Art,
    /// This layer's own colour.
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerTint {
    pub mode: TintMode,
    pub color: [f32; 3],
}

impl Default for LayerTint {
    fn default() -> Self {
        Self { mode: TintMode::Scene, color: [0.40, 1.0, 0.55] }
    }
}

/// How a scene's layers meet (ADR-0002). Stacked: each layer is its own
/// picture, levelled, put through its effects and blended over the ones
/// below. Shared: layers whose visual can (`"space": true`) draw into one
/// space with one camera, levelled as one picture; the rest stay flat
/// pictures in slot order around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    #[default]
    Stacked,
    Shared,
}

impl Space {
    pub fn is_stacked(&self) -> bool {
        *self == Space::Stacked
    }
}

/// Layer blend mode (ADR-0008): how a layer meets the ones below it. The
/// number is what the compositor reads (`layer_blend.wgsl`), so it never
/// changes for a mode; the list order is `ALL`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    #[default]
    Add = 0,
    /// Covers what is below by the layer's coverage (its Key); its light on top.
    #[serde(alias = "over")]
    Normal = 1,
    Screen = 2,
    Multiply = 3,
    Lighten = 4,
    Darken = 5,
    Overlay = 6,
    SoftLight = 7,
    Difference = 8,
    Exclusion = 9,
    Subtract = 10,
    Hue = 11,
    Colour = 12,
    Luminosity = 13,
}

impl Blend {
    /// In the order the list shows them, by group.
    pub const ALL: [Blend; 14] = [Blend::Add, Blend::Screen, Blend::Lighten, Blend::Normal, Blend::Multiply, Blend::Darken, Blend::Overlay, Blend::SoftLight, Blend::Difference, Blend::Exclusion, Blend::Subtract, Blend::Hue, Blend::Colour, Blend::Luminosity];
    /// The group it is listed under.
    pub fn group(self) -> &'static str {
        match self {
            Blend::Add | Blend::Screen | Blend::Lighten => "Light",
            Blend::Normal => "Cover",
            Blend::Multiply | Blend::Darken => "Dark",
            Blend::Overlay | Blend::SoftLight => "Contrast",
            Blend::Difference | Blend::Exclusion | Blend::Subtract => "Invert",
            Blend::Hue | Blend::Colour | Blend::Luminosity => "Colour",
        }
    }
    /// One line for a tooltip.
    pub fn summary(self) -> &'static str {
        match self {
            Blend::Add => "Adds its light to the layers below; order does not matter.",
            Blend::Screen => "Lightens without blowing out: softer than add.",
            Blend::Lighten => "Keeps whichever is brighter, this layer or the ones below.",
            Blend::Normal => "Covers the layers below where it covers (its Key), its own light on top.",
            Blend::Multiply => "Darkens: the layers below show only through this one's light.",
            Blend::Darken => "Keeps whichever is darker, this layer or the ones below.",
            Blend::Overlay => "Deepens the contrast of the layers below by this one's light and dark.",
            Blend::SoftLight => "A gentler overlay: this layer lightens and darkens the ones below a little.",
            Blend::Difference => "Inverts the layers below where this one is bright; black changes nothing.",
            Blend::Exclusion => "A softer difference, greyer where both are bright.",
            Blend::Subtract => "Takes this layer's light away from the layers below.",
            Blend::Hue => "The layers below take this one's hues, keeping their brightness and saturation.",
            Blend::Colour => "The layers below take this one's colour, keeping their brightness.",
            Blend::Luminosity => "The layers below keep their colour and take this one's brightness.",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Blend::Add => "Add",
            Blend::Screen => "Screen",
            Blend::Lighten => "Lighten",
            Blend::Normal => "Normal",
            Blend::Multiply => "Multiply",
            Blend::Darken => "Darken",
            Blend::Overlay => "Overlay",
            Blend::SoftLight => "Soft light",
            Blend::Difference => "Difference",
            Blend::Exclusion => "Exclusion",
            Blend::Subtract => "Subtract",
            Blend::Hue => "Hue",
            Blend::Colour => "Colour",
            Blend::Luminosity => "Luminosity",
        }
    }
    /// Four letters at most, for the tag in a mixer row.
    pub fn tag(self) -> &'static str {
        match self {
            Blend::Add => "Add",
            Blend::Screen => "Scrn",
            Blend::Lighten => "Ltn",
            Blend::Normal => "Norm",
            Blend::Multiply => "Mult",
            Blend::Darken => "Dark",
            Blend::Overlay => "Ovly",
            Blend::SoftLight => "Soft",
            Blend::Difference => "Diff",
            Blend::Exclusion => "Excl",
            Blend::Subtract => "Sub",
            Blend::Hue => "Hue",
            Blend::Colour => "Col",
            Blend::Luminosity => "Lum",
        }
    }
    /// The coverage the Auto key gives: Normal covers by its light, the
    /// others apply over the whole frame.
    pub fn auto_key(self) -> Key {
        if self == Blend::Normal { Key::Light } else { Key::Full }
    }
}

/// Where a layer's coverage comes from (ADR-0008): how much of the frame it
/// applies to, 0 to 1 per pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Key {
    /// What suits the blend: Light for Normal, Full for the others.
    #[default]
    Auto,
    /// Its levelled light, through a threshold and a softness.
    Light,
    /// The whole frame.
    Full,
}

impl Key {
    pub const ALL: [Key; 3] = [Key::Auto, Key::Light, Key::Full];
    pub fn name(self) -> &'static str {
        match self {
            Key::Auto => "Auto",
            Key::Light => "Light",
            Key::Full => "Full",
        }
    }
    pub fn summary(self) -> &'static str {
        match self {
            Key::Auto => "What suits the blend: Light for Normal, Full for the others.",
            Key::Light => "It covers where it is lit, through Threshold and Softness.",
            Key::Full => "It covers the whole frame, dark parts too.",
        }
    }
}

/// A coverage from light: `threshold` and `softness` are in units of a
/// levelled layer's lit average (1 = as bright as its lit parts are on
/// average), so they mean the same on any layer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayerKey {
    pub mode: Key,
    pub threshold: f32,
    pub softness: f32,
}

impl Default for LayerKey {
    fn default() -> Self {
        Self { mode: Key::Auto, threshold: 0.0, softness: 1.0 }
    }
}

impl LayerKey {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether a layer is levelled to the others before it blends (ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Levelling {
    /// Brought to the common lit brightness, so opacity is the mix.
    #[default]
    Auto,
    /// As the visual draws it, times Brightness: darks stay dark (a matte,
    /// a multiply).
    Off,
}

impl Levelling {
    fn is_auto(&self) -> bool {
        *self == Levelling::Auto
    }
}

/// How a matte reads the layer it is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MatteMode {
    /// Shows where that layer is lit.
    #[default]
    Light,
    /// Shows where that layer is dark.
    InverseLight,
}

impl MatteMode {
    pub const ALL: [MatteMode; 2] = [MatteMode::Light, MatteMode::InverseLight];
    pub fn name(self) -> &'static str {
        match self {
            MatteMode::Light => "Light",
            MatteMode::InverseLight => "Inverse light",
        }
    }
}

/// A layer shown only through another layer's light, or its dark (ADR-0008).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Matte {
    /// The layer it is taken from, counted from 1 as the panel shows them.
    pub layer: usize,
    pub mode: MatteMode,
    /// In units of a levelled layer's lit average, as the Key's.
    pub threshold: f32,
    pub softness: f32,
}

impl Default for Matte {
    fn default() -> Self {
        Self { layer: 1, mode: MatteMode::Light, threshold: 0.0, softness: 1.0 }
    }
}

/// What a swap counts (ADR-0008): beats, bars, eight-bar phrases, section
/// changes or drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SwapOn {
    Beats,
    #[default]
    Bars,
    Phrases,
    Changes,
    Drops,
}

impl SwapOn {
    pub const ALL: [SwapOn; 5] = [SwapOn::Beats, SwapOn::Bars, SwapOn::Phrases, SwapOn::Changes, SwapOn::Drops];
    pub fn name(self) -> &'static str {
        match self {
            SwapOn::Beats => "Beats",
            SwapOn::Bars => "Bars",
            SwapOn::Phrases => "Phrases",
            SwapOn::Changes => "Section changes",
            SwapOn::Drops => "Drops",
        }
    }
    pub fn summary(self) -> &'static str {
        match self {
            SwapOn::Beats => "Counts beats, when the beat is found.",
            SwapOn::Bars => "Counts bars, on their first beat.",
            SwapOn::Phrases => "Counts eight-bar phrases.",
            SwapOn::Changes => "Counts changes in the music: a new section, a new sound.",
            SwapOn::Drops => "Counts drops after a build.",
        }
    }
}

/// Two layers trading places in the mix (ADR-0008): every so many beats,
/// bars, phrases, changes or drops, this layer and the one it names trade
/// their opacity and brightness, crossfading over `fade_s` seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Swap {
    /// The other layer, counted from 1 as the panel shows them.
    pub with: usize,
    pub on: SwapOn,
    pub every: u32,
    pub fade_s: f32,
}

impl Default for Swap {
    fn default() -> Self {
        Self { with: 2, on: SwapOn::Bars, every: 4, fade_s: 1.0 }
    }
}

/// Which part of the spectrum a layer reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioBand {
    /// false = the full mix (what every layer did before bands existed).
    pub enabled: bool,
    pub lo_hz: f32,
    pub hi_hz: f32,
}

impl Default for AudioBand {
    fn default() -> Self {
        Self { enabled: false, lo_hz: 20.0, hi_hz: 400.0 }
    }
}

impl AudioBand {
    /// Named presets: (label, lo, hi).
    pub const PRESETS: [(&'static str, f32, f32); 6] = [("Sub", 20.0, 60.0), ("Bass", 60.0, 250.0), ("Low mid", 250.0, 500.0), ("Mid", 500.0, 2000.0), ("Presence", 2000.0, 4000.0), ("Air", 4000.0, 16000.0)];
    pub fn label(&self) -> String {
        if !self.enabled {
            return "Full mix".into();
        }
        for (name, lo, hi) in Self::PRESETS {
            if (self.lo_hz - lo).abs() < 1.0 && (self.hi_hz - hi).abs() < 1.0 {
                return name.into();
            }
        }
        format!("{:.0}-{:.0} Hz", self.lo_hz, self.hi_hz)
    }
}

/// How much a layer's visual moves with the music: its sways, kicks, warps
/// and surges of speed. Its light, colour and line width answer the music
/// whatever this says. The visual says which suits it (`"motion"` in its
/// visual.json); a layer may choose another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// It moves at its own pace; the music only lights and colours it.
    Still,
    /// Small, slow answers to the music.
    Gentle,
    /// As the visual was made to move.
    #[default]
    Groove,
    /// Bigger and harder.
    Wild,
}

impl Motion {
    pub const ALL: [Motion; 4] = [Motion::Still, Motion::Gentle, Motion::Groove, Motion::Wild];
    pub fn name(self) -> &'static str {
        match self {
            Motion::Still => "Still",
            Motion::Gentle => "Gentle",
            Motion::Groove => "Groove",
            Motion::Wild => "Wild",
        }
    }
    /// One line for a tooltip.
    pub fn summary(self) -> &'static str {
        match self {
            Motion::Still => "Moves at its own pace; the music only lights and colours it.",
            Motion::Gentle => "Small, slow answers to the beat and the groove.",
            Motion::Groove => "Moves with the music as the visual was made to.",
            Motion::Wild => "Bigger, harder moves on the beat.",
        }
    }
    /// What the visual's movement reactions are multiplied by (`motion()`).
    pub fn amount(self) -> f32 {
        match self {
            Motion::Still => 0.0,
            Motion::Gentle => 0.35,
            Motion::Groove => 1.0,
            Motion::Wild => 1.7,
        }
    }
    /// From a visual.json value ("" is Groove).
    pub fn from_id(s: &str) -> Option<Motion> {
        match s {
            "" | "groove" => Some(Motion::Groove),
            "still" => Some(Motion::Still),
            "gentle" => Some(Motion::Gentle),
            "wild" => Some(Motion::Wild),
            _ => None,
        }
    }
}

/// One instance of a visual in the scene. All three parameter sets are kept
/// so switching the visual back and forth loses nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    /// Registry id of the visual (`visuals::get`), e.g. "scope".
    pub visual: String,
    pub enabled: bool,
    /// How much of the layer's blend applies: 0 = none, 1 = all of it
    /// (ADR-0008). The gain is `brightness`; older files' opacity above 1
    /// moves there on load.
    pub opacity: f32,
    /// Light after levelling, in stops (0 = as levelled, +1 doubles). In a
    /// shared space, which has one exposure, it balances the layers.
    #[serde(skip_serializing_if = "is_zero")]
    pub brightness: f32,
    /// How this layer meets the ones below it (layer 1 is on top).
    pub blend: Blend,
    /// Where its coverage comes from (ADR-0008).
    #[serde(skip_serializing_if = "LayerKey::is_default")]
    pub key: LayerKey,
    #[serde(skip_serializing_if = "Levelling::is_auto")]
    pub levelling: Levelling,
    /// Shown only through another layer's light (ADR-0008).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matte: Option<Matte>,
    /// Whether it is drawn itself; off for a layer that is only a matte.
    #[serde(skip_serializing_if = "is_true")]
    pub show: bool,
    /// The mix's links to the music (ADR-0008): Opacity, Brightness and the
    /// key's and matte's thresholds, by `"param"`: `opacity`, `brightness`,
    /// `key_threshold`, `matte_threshold`. Kept when the visual changes.
    #[serde(skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub mix_links: crate::links::FxLinks,
    /// Trading places with another layer on the music.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swap: Option<Swap>,
    /// How much it moves with the music; none = what its visual suits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    pub band: AudioBand,
    pub tint: LayerTint,
    /// Colour palette the visual and the palette modifier draw from.
    pub palette: PaletteSel,
    /// Ordered chain of modifiers run over the visual's output.
    pub modifiers: Vec<Modifier>,
    /// Which of them are live when: the layer's effects director.
    pub director: EffectsDirector,
    /// Pre-chain field, migrated into `modifiers` on load; never written.
    #[serde(skip_serializing)]
    pub fold: LegacyFold,
    /// Each visual's parameters as JSON, keyed by its id. Flattened, so a
    /// layer reads `"visual": "wheel", "wheel": { ... }` as it always has; a
    /// visual's block is kept when the layer switches away, so switching
    /// back loses nothing. Visuals read their own with `get`.
    #[serde(flatten)]
    pub params: serde_json::Map<String, serde_json::Value>,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_true(v: &bool) -> bool {
    *v
}

impl Default for Layer {
    fn default() -> Self {
        Self { visual: "scope".into(), enabled: false, opacity: 1.0, brightness: 0.0, blend: Blend::Add, key: LayerKey::default(), levelling: Levelling::Auto, matte: None, show: true, mix_links: crate::links::FxLinks::default(), swap: None, motion: None, band: AudioBand::default(), tint: LayerTint::default(), palette: PaletteSel::default(), modifiers: Vec::new(), director: EffectsDirector::default(), fold: LegacyFold::default(), params: serde_json::Map::new() }
    }
}

impl Layer {
    pub fn new(visual: &str, enabled: bool, opacity: f32) -> Self {
        Self { visual: visual.into(), enabled, opacity, ..Self::default() }
    }

    /// Bring a loaded layer up to date: the one-build `fold` field becomes the
    /// first modifier; chains are capped.
    pub fn normalize(&mut self) {
        // ADR-0008: opacity is the mix, 0 to 1; what was above 1 was gain.
        if self.opacity > 1.0 {
            self.brightness = (self.brightness + self.opacity.log2()).min(3.0);
            self.opacity = 1.0;
        }
        if self.fold.enabled {
            let f = self.fold;
            self.modifiers.insert(0, Modifier::Fold(Fold { enabled: true, mode: f.mode, segments: f.segments, speed: f.speed, zoom: f.zoom, react: f.react, ..Fold::default() }));
            self.fold.enabled = false;
        }
        self.modifiers.truncate(MAX_MODS);
        for m in &mut self.modifiers {
            m.normalize();
        }
    }

    pub fn has_fold(&self) -> bool {
        self.modifiers.iter().any(|m| matches!(m, Modifier::Fold(_)))
    }
}

/// Post-stack settings for the whole picture.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PostSettings {
    pub exposure: f32,
    pub auto_exposure: bool,
    pub bloom: f32,
    pub grain: f32,
    /// Tonemapper: film (AgX, bright colours roll to white) or neon (hue kept,
    /// only brightness compresses, so saturated colours stay saturated).
    pub look: Look,
    /// Colour saturation before the tonemapper (1 = as rendered).
    pub saturation: f32,
    /// Sliders following the music (ADR-0006 step 5).
    #[serde(default, skip_serializing_if = "crate::links::FxLinks::is_empty")]
    pub links: crate::links::FxLinks,
}

impl Default for PostSettings {
    fn default() -> Self {
        Self { exposure: 1.0, auto_exposure: true, bloom: 0.3, grain: 0.15, look: Look::Film, saturation: 1.0, links: crate::links::FxLinks::default() }
    }
}

impl PostSettings {
    /// A slider's value by its field's name, for the sliders a link can drive.
    pub fn number_mut(&mut self, name: &str) -> Option<&mut f32> {
        match name {
            "exposure" => Some(&mut self.exposure),
            "bloom" => Some(&mut self.bloom),
            "grain" => Some(&mut self.grain),
            "saturation" => Some(&mut self.saturation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    Film,
    Neon,
}

/// Panel sections, in rail order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    Scenes,
    Layers,
    /// The whole picture: post stack and scene tint (was "Post").
    #[serde(alias = "Post")]
    Picture,
    Sync,
    Display,
    /// GPU and CPU cost of the scene, per layer and effect.
    Performance,
    Meters,
    About,
}

impl Section {
    pub const ALL: [Section; 8] = [Section::Scenes, Section::Layers, Section::Picture, Section::Sync, Section::Display, Section::Performance, Section::Meters, Section::About];
    pub fn name(self) -> &'static str {
        match self {
            Section::Scenes => "Scenes",
            Section::Layers => "Layers",
            Section::Picture => "Picture",
            Section::Sync => "Sync",
            Section::Display => "Display",
            Section::Performance => "Performance",
            Section::Meters => "Meters",
            Section::About => "About",
        }
    }
}

/// The director view's layout and its spectrogram's scale (ADR-0006), kept
/// between runs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectorView {
    /// The spectrogram's frequency axis: linear (every hertz the same
    /// height, the highs in detail) or logarithmic (every octave the same).
    pub linear: bool,
    /// The frequency range shown on each scale, Hz.
    pub lin_lo_hz: f32,
    pub lin_hi_hz: f32,
    pub log_lo_hz: f32,
    pub log_hi_hz: f32,
    /// The view's height as a share of the window, and the spectrogram's
    /// share of the lanes.
    pub height: f32,
    pub spec_share: f32,
}

impl Default for DirectorView {
    fn default() -> Self {
        Self { linear: true, lin_lo_hz: 0.0, lin_hi_hz: 20_000.0, log_lo_hz: 30.0, log_hi_hz: 16_000.0, height: 0.5, spec_share: 0.29 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // ---- the scene (saved by scene_store) ----
    pub layers: Vec<Layer>,
    /// Which layer the panel and keys 1-3 edit.
    pub editing: usize,
    /// Solo: render only this layer while tuning it (never saved).
    #[serde(skip)]
    pub solo: Option<usize>,
    /// Name of the active scene ("" = unsaved).
    pub scene_name: String,
    /// Whether the layers share one space (a scene setting).
    pub space: Space,
    pub post: PostSettings,
    /// Base colour for every visual.
    pub tint: [f32; 3],
    /// Scene accent follows the album art's dominant colour.
    pub tint_from_art: bool,
    /// Show what is playing: toast and track identity on the strip.
    pub show_now_playing: bool,
    /// Folder of photos for the kaleidoscope's "my photos" picture source.
    pub photos_folder: String,
    // ---- director ----
    pub auto_scenes: bool,
    /// Scenes the Auto director leaves out (Space still reaches them).
    pub auto_skip: Vec<String>,
    // ---- accessibility ----
    pub reduce_flashing: bool,
    pub flash_rise: f32,
    /// The director view's layout and spectrogram scale.
    pub director_view: DirectorView,
    // ---- audio ----
    pub audio_delay_ms: f32,
    /// What the visualizer listens to: a player on this PC or the room.
    pub source: AudioSourceKind,
    pub target_process: String,
    // ---- display ----
    pub fps_cap: u32,
    pub monitor: usize,
    pub start_fullscreen: bool,
    pub low_power: bool,
    pub toast: bool,
    pub chrome_autohide: bool,
    // ---- panel ----
    pub show_ui: bool,
    pub section: Section,
    /// Which tab of the layer inspector is open.
    pub layer_tab: LayerTab,
    /// Open state of collapsible control groups, by key ("sigil.look").
    pub ui_open: std::collections::BTreeMap<String, bool>,
    pub developer: bool,
    pub onboarded: bool,
}

/// What the visualizer listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AudioSourceKind {
    /// A player on this PC (`target_process`), by loopback.
    #[default]
    Player,
    /// The room, through the default microphone.
    Microphone,
}

impl AudioSourceKind {
    pub const ALL: [AudioSourceKind; 2] = [AudioSourceKind::Player, AudioSourceKind::Microphone];
    pub fn name(self) -> &'static str {
        match self {
            AudioSourceKind::Player => "A player on this PC",
            AudioSourceKind::Microphone => "The room",
        }
    }
}

/// Tabs of the layer inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayerTab {
    #[default]
    Visual,
    /// How the layer meets the ones below it (ADR-0008).
    Mix,
    Colour,
    Effects,
}

impl LayerTab {
    pub const ALL: [LayerTab; 4] = [LayerTab::Visual, LayerTab::Mix, LayerTab::Colour, LayerTab::Effects];
    pub fn name(self) -> &'static str {
        match self {
            LayerTab::Visual => "Visual",
            LayerTab::Mix => "Mix",
            LayerTab::Colour => "Colour",
            LayerTab::Effects => "Effects",
        }
    }
}

impl Settings {
    pub fn layer(&self, i: usize) -> Layer {
        self.layers.get(i).cloned().unwrap_or_default()
    }
    pub fn layer_mut(&mut self, i: usize) -> &mut Layer {
        while self.layers.len() <= i {
            self.layers.push(Layer::default());
        }
        &mut self.layers[i]
    }
    /// Mattes name layers by number: after layers move, `to(old)` gives
    /// where layer `old` (0-based) went, or None when it was removed (the
    /// matte goes with it).
    pub fn renumber_layer_refs(&mut self, to: impl Fn(usize) -> Option<usize>) {
        for l in &mut self.layers {
            if let Some(m) = l.matte {
                l.matte = m.layer.checked_sub(1).and_then(&to).map(|k| Matte { layer: k + 1, ..m });
            }
            if let Some(s) = l.swap {
                l.swap = s.with.checked_sub(1).and_then(&to).map(|k| Swap { with: k + 1, ..s });
            }
        }
    }
    /// How many layers the scene has (1 to `MAX_LAYERS`); the panel and
    /// the strip show this many.
    pub fn layer_count(&self) -> usize {
        self.layers.len().clamp(1, MAX_LAYERS)
    }
    /// Post-load fix-ups for every layer (see `Layer::normalize`).
    pub fn normalize(&mut self) {
        self.layers.truncate(MAX_LAYERS);
        for l in &mut self.layers {
            l.normalize();
        }
        self.editing = self.editing.min(self.layer_count() - 1);
    }
    pub fn reset_post(&mut self) {
        self.post = PostSettings::default();
    }

    /// Take the scene part of `other` (layers, post, tint, overlay) and keep
    /// everything about this machine and window.
    pub fn apply_scene(&mut self, other: &Settings) {
        self.layers = other.layers.clone();
        self.editing = other.editing.min(other.layer_count() - 1);
        self.post = other.post;
        self.space = other.space;
        self.tint = other.tint;
        self.tint_from_art = other.tint_from_art;
        self.scene_name = other.scene_name.clone();
    }
}

/// Where position `k` ends up when the layer at `from` moves to `to`.
pub fn moved_to(k: usize, from: usize, to: usize) -> usize {
    if k == from {
        to
    } else if from < to && k > from && k <= to {
        k - 1
    } else if from > to && k >= to && k < from {
        k + 1
    } else {
        k
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layers: vec![Layer::new("scope", true, 1.0), Layer::new("ribbons", false, 0.5), Layer::new("starfield", false, 0.5)],
            solo: None,
            editing: 0,
            scene_name: String::new(),
            space: Space::Stacked,
            post: PostSettings::default(),
            tint: [0.40, 1.0, 0.55],
            tint_from_art: false,
            show_now_playing: false,
            photos_folder: String::new(),
            auto_scenes: false,
            auto_skip: Vec::new(),
            reduce_flashing: true,
            flash_rise: 2.0,
            director_view: DirectorView::default(),
            audio_delay_ms: 0.0,
            source: AudioSourceKind::Player,
            target_process: "Spotify.exe".into(),
            fps_cap: 60,
            monitor: 0,
            start_fullscreen: false,
            low_power: true,
            toast: true,
            chrome_autohide: true,
            show_ui: false,
            section: Section::Scenes,
            layer_tab: LayerTab::default(),
            ui_open: Default::default(),
            developer: false,
            onboarded: false,
        }
    }
}
