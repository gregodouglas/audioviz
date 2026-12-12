# ADR-0008 — Layers and mixing: coverage, blends, mattes, a mix that moves, a mixer

- **Status:** Accepted 2026-12-11 (Greg: "go ahead"). Increment 1 done in 0.4.80; increment 2 (the compositor, without the Drawn key) in 0.4.81; increment 3 (the mixer, the Mix tab, dials) in 0.4.82; increment 4 (layer links, Swap) in 0.4.83. Proposed the same day (Greg: "improve the layering and layer blends ... we can get really good mixed visuals this way, but I think the layers have been built in a way that limits them and the actual interface can be improved in regards to controls and dials". All four limits below bother him; full ADR in increments; raise the cap to 6 or more).
- **Context:** A scene is up to three layers (`MAX_LAYERS = 3`). Each is drawn, levelled to one brightness, put through its effects and blended onto the ones below (`layer_blend.wgsl`). What limits the mixes:
  1. **No coverage.** Visuals write light only: `shade` returns alpha 1, and the layer's alpha is thrown away at the blend. *Over* fakes coverage from brightness, so nothing dark can block what is below it, and there are no cutouts or silhouettes.
  2. **Four blends, one used.** Add, Over, Screen, Multiply. Every one of the 127 layers in the 43 factory scenes is Add, so every mix is light piled on light.
  3. **No mattes.** One layer cannot show only through another's shapes.
  4. **Levelling everywhere.** Every layer is lifted to the same mean. That is right for Add. It fights Multiply and would fight a matte, whose darks must stay dark.
  5. **The mix does not move.** Links (ADR-0006 step 5) reach a visual's own parameters only. Opacity, brightness and the blend cannot follow the beat, a build or a drop.
  6. **Every layer is full frame and centred.**
  7. **Three layers**, all allocated even when off: about 60 to 120 MB a slot at 1440p (the output, a 4x MSAA target for antialiased visuals, three chain textures).
  8. **Scattered controls.** Opacity is a 56 px slider in the stack row (0 to 2, so it is also a gain), Blend an icon row in one layer's Visual tab, Brightness at the bottom of the layer block. Nowhere shows how all the layers meet.
- **Reads:** ADR-0002 (the shared space, levelling, effects bypassed in a space), ADR-0004 and ADR-0007 (motion: entrain, nothing jumps), ADR-0006 (links), `director.rs` (`render`, `render_layer`, `Slot`, `Chain`), `layer_blend.wgsl`, `panel.rs` (`stack`, `layer_block`).

## Decisions

### 1. Every layer has a coverage

The compositor gets, per layer, a **coverage** (0 to 1) beside its light. Its source, per layer, the **Key**:

- **Auto** (the default): Light for Normal, Full for every other mode (a Multiply or a Difference keyed by its own light would do nothing where it is dark, which is where it should act). *Added in increment 2.*
- **Light**: coverage from the layer's levelled brightness through a threshold and a softness, in units of a levelled layer's lit average (`LIT_TARGET`, 0.06), so it means the same on any layer: threshold 0 and softness 1 cover fully from the lit average up. Computed at the composite from the finished picture, so effects that move pixels (fold, mirror, kaleidoscope) move it with them.
- **Drawn**: the visual's own alpha, for visuals that say they cover (`"covers": true`, mesh `paint` alpha, a new `write_coverage(a)` in `shade`). This needs the effects chain to carry alpha; effects that cannot keep it fall back to Light. Second step of increment 2.
- **Full**: the whole frame covers (a background, a picture).

Add's Auto key is Full, so every scene today looks as it does.

### 2. Blend modes, grouped

| Group | Modes |
|---|---|
| Light | Add, Screen, Lighten |
| Cover | Normal (over, by coverage) |
| Dark | Multiply, Darken |
| Contrast | Overlay, Soft light |
| Invert | Difference, Exclusion, Subtract |
| Colour | Hue, Colour, Luminosity |

Fourteen modes. The composite is HDR and levelled, its lit parts near 0.06. Modes defined on 0 to 1 (Overlay, Soft light, Difference, Exclusion and the Colour group) work through a reversible curve, `x / (x + R)` and back with R = 0.12, so a levelled layer's lit average sits at a third: they behave the same at any exposure and never clip. Lighten, Darken and Subtract work on the light directly. Normal premultiplies: what is below is hidden by the coverage, and the layer's light goes on top. Add, Screen and Multiply keep their old arithmetic exactly when the coverage and matte are 1, so old scenes keep their pixels. Each mode keeps a one-line tooltip. *Over* loads as Normal (`"over"` is an alias); it covered by its absolute brightness, so at the levelled 0.06 it hardly covered at all, and Normal's Light key now covers from the lit average.

### 3. Opacity is the mix; Brightness is the gain

**Opacity** runs 0 to 1 and is how much of the blend applies, as in any editor. The gain moves to **Brightness** (stops). Migration: an opacity above 1 becomes 1, and `log2(opacity)` is added to Brightness. For Add it is the same picture.

### 4. Mattes

A layer may take a **Matte** from another layer, by number: what it adds (its light and its coverage) is multiplied by the matte's **Light** or **Inverse light**, with a threshold and softness in the Key's units; **Coverage** and **Inverse coverage** come with the Drawn key. The matte layer's **Show** toggle says whether it is also drawn itself (off is the usual track matte). A layer may be a matte to more than one layer. Every entry's picture is rendered before any blends (two phases a frame), so a matte reads the matte layer's picture after its effects and before its blend wherever it sits in the stack, and two layers matting each other is fine: there is no cycle to refuse. A matte eases in with its layer's fade (the fade's progress, not its opacity); a matte from a layer that is not drawn does nothing; a member of a shared space is matted by the space's picture. Moving a layer renumbers the mattes that name it, and removing one removes them.

### 5. Levelling per layer

**Levelling**: Auto (today) or Off (as drawn, times Brightness). A matte source and a Multiply layer suggest Off in their hint; nothing switches it for you.

### 6. The mix moves with the music

- **Layer links:** Opacity, Brightness, the key's threshold, the matte's threshold, and the transform (7) take links, with the same gate, threshold, curve and attack and release as a visual's (`links.rs`). They live in the layer's own `"links"`, not in a visual's block, so they stay when the visual changes.
- **Swap:** two layers can be paired to trade places in the mix on a beat count, bar, phrase, section change or drop, crossfading over a set time (eased, ADR-0004: no one-frame cuts unless the fade is set to 0).
- Blend modes themselves do not switch on the music in this ADR. A blend roll (like the effects director's) is a later idea.

### 7. A transform per layer

Position, scale, rotation, and edges (black, tile, mirror), applied where the compositor samples the layer: one transformed read, no extra pass. Linkable (6), so a layer can drift, breathe or turn with the music, within ADR-0007's rule that nothing jolts.

### 8. Eight layers, allocated when used

`MAX_LAYERS` becomes 8. A slot's targets are made when its layer is on or fading, and dropped a few seconds after it is off. Older scene files load with their three. The stagger of a scene switch is per layer in use, not per slot. Each layer costs its visual plus one composite pass (about 0.1 ms at 1440p); the Performance section already shows it per layer.

### 9. Mix effects

One effects chain over the finished mix (the layers and the shared space together), reusing `Chain` and the same effects and director. It also answers ROADMAP's "effects in a shared space".

### 10. The mixer

The Layers section becomes a **mixer**:

- **One compact row per layer**, every layer at once: hue grip (drag to reorder), switch, number and visual, a blend tag (`Add`, `Diff`, `Over`…), a full-height opacity fader filling the rest of the row, and marks for Matte, Link (music-driven) and Solo. Clicking the row focuses the layer (one object in focus). Rows stay one line, so eight fit and nothing widens the column.
- **A Mix tab** beside Visual, Colour and Effects, for the focused layer: Blend (a grouped list with a tooltip each), Opacity, Brightness, Levelling, Key, Matte, Transform, Swap. Every slider there has the link button the effects already have.
- **Dials:** a compact knob widget for paired values (threshold and softness, position x and y, scale and rotation), so a group fits on one line. Drag up and down, double-click resets, a typed value works as on sliders.
- **Mix effects** get a row of their own under the layers, opening the same effect pages.

### 11. The lab renders the whole mix

`audioviz-lab --scene <name> --mix` renders every layer of a scene through the real compositor, still and off-screen, with `--set 2.blend=difference` style overrides per layer. Mixes are designed there like visuals are, with `--run` and `--groove` for the mix's motion.

## Increments

Each ends in a commit, a log entry in `docs/phase6-ui.md` and this ADR's status.

1. **Ground work:** the lab's `--mix`; slots allocated on use; `MAX_LAYERS` 8; Opacity and Brightness split, with migration. Every factory scene renders the same as before (lab sheets of all 43, before and after).
2. **Compositor:** coverage (Light and Full keys), the blend modes, Levelling Off, mattes. *Done in 0.4.81, with the meter made parallel (levelling was 0.34 ms a layer, now about 0.15).* Then the Drawn key.
3. **The mixer and the Mix tab**, with the dial widget. *Done in 0.4.82. The row lost its order arrows (right-click moves) and the chain chips (an `Fx` mark opens the Effects tab); the matte and effects columns show only while some layer uses them, as the panel's content is 292 px wide.*
4. **The mix moves:** layer links, Swap. *Done in 0.4.83. Swap trades opacity and brightness (not the stack order); a driven opacity multiplies the fade instead of going through the slider's ramp. The transform's links come with increment 5, which needs more than an effect's four.*
5. **Transforms.**
6. **Mix effects.**
7. **Factory scenes** that use all of it (at least six new ones: a matte, Difference, a swap on sections, a transform that breathes), docs (`docs/visuals.md`, `docs/model.md`), and the hand-test list for Greg's pass.

## Consequences

- Scene files gain fields; every one has a serde default, so old files load and look the same. Opacity values change on load (3).
- The composite does more per layer (coverage, mode, matte, transform): one pass still, a few more texture reads. Measure at increment 2 with eight layers on.
- Turning layers off frees memory, so three layers cost what they do now or less.
- The ROADMAP items "effects in a shared space" and "links: choices, toggles" are partly answered (9, 6).

## Open questions

- In a shared space, members still join as one picture; the space as a whole gets the blend, key and matte of its top member. Good enough, or should each member keep its own?
- Should Swap generalise to a mix director (any number of layers taking turns), like the effects director?
