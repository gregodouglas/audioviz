//! The mix that moves (ADR-0008, decision 6): each layer's mix links and
//! the swaps between layers, stepped once a frame into the values the
//! director draws. The settings stay as set; only the drawing follows.

use std::collections::BTreeMap;

use audioviz_analysis::FeatureFrame;

use crate::links::{LinkRun, layer_owner, run_links, set_live};
use crate::settings::{Layer, MAX_LAYERS, Settings, SwapOn};

/// What the music sets for one layer this frame; `None` leaves the
/// setting as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveMix {
    /// Set while a link or a swap drives the opacity (0 to 1).
    pub opacity: Option<f32>,
    pub brightness: Option<f32>,
    pub key_threshold: Option<f32>,
    pub matte_threshold: Option<f32>,
}

impl LiveMix {
    /// Layer `i` of `settings` with this frame's brightness and thresholds
    /// (the opacity goes to the fade; see `director::target_of`).
    pub fn layer(&self, settings: &Settings, i: usize) -> Layer {
        let mut l = settings.layer(i);
        if let Some(b) = self.brightness {
            l.brightness = b;
        }
        if let Some(t) = self.key_threshold {
            l.key.threshold = t.max(0.0);
        }
        if let (Some(t), Some(m)) = (self.matte_threshold, l.matte.as_mut()) {
            m.threshold = t.max(0.0);
        }
        l
    }
}

/// The musical events since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Events {
    pub beat: bool,
    pub bar: bool,
    pub phrase: bool,
    pub change: bool,
    pub drop: bool,
}

impl Events {
    pub fn has(&self, on: SwapOn) -> bool {
        match on {
            SwapOn::Beats => self.beat,
            SwapOn::Bars => self.bar,
            SwapOn::Phrases => self.phrase,
            SwapOn::Changes => self.change,
            SwapOn::Drops => self.drop,
        }
    }
}

/// The analysis's counters at the last frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Marks {
    beat: u32,
    transitions: u32,
    drops: u32,
    phrase: f32,
}

fn events(last: Option<Marks>, f: &FeatureFrame) -> (Events, Marks) {
    let now = Marks { beat: f.beat_count, transitions: f.transition_count, drops: f.drop_count, phrase: f.phrase_phase };
    let Some(l) = last else { return (Events::default(), now) };
    let beat = now.beat != l.beat;
    let ev = Events {
        beat,
        bar: beat && f.beat_in_bar == 0,
        // The phrase's phase runs 0 to 1 and starts again.
        phrase: now.phrase + 0.5 < l.phrase,
        change: now.transitions != l.transitions,
        drop: now.drops != l.drops && f.drop_confidence > 0.3,
    };
    (ev, now)
}

/// One pair's running state.
#[derive(Clone, Copy, Debug, Default)]
struct SwapRun {
    /// The two slots, the one holding the swap first.
    pair: (usize, usize),
    count: u32,
    swapped: bool,
    /// 0 as set, 1 traded; eased.
    t: f32,
}

#[derive(Default)]
pub struct Mixer {
    runs: Vec<BTreeMap<String, LinkRun>>,
    swaps: Vec<SwapRun>,
    last: Option<Marks>,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Mixer {
    /// One frame: each layer's links, then the swaps (which trade what the
    /// links set). Also keeps each driven opacity for the mixer's faders.
    pub fn step(&mut self, settings: &Settings, f: &FeatureFrame, dt: f32) -> [LiveMix; MAX_LAYERS] {
        let (ev, marks) = events(self.last, f);
        self.last = Some(marks);
        self.runs.resize_with(MAX_LAYERS, Default::default);
        let n = settings.layers.len().min(MAX_LAYERS);
        let mut out = [LiveMix::default(); MAX_LAYERS];
        let mut opacity = [0.0f32; MAX_LAYERS];
        let mut bright = [0.0f32; MAX_LAYERS];
        for i in 0..MAX_LAYERS {
            let Some(l) = settings.layers.get(i).filter(|_| i < n) else {
                self.runs[i].clear();
                continue;
            };
            opacity[i] = l.opacity;
            bright[i] = l.brightness;
            if l.mix_links.is_empty() {
                self.runs[i].clear();
                continue;
            }
            let o = &mut out[i];
            run_links(&l.mix_links, f, &mut self.runs[i], dt, layer_owner(i), |name, v| match name {
                "opacity" => {
                    o.opacity = Some(v.clamp(0.0, 1.0));
                    opacity[i] = v.clamp(0.0, 1.0);
                }
                "brightness" => {
                    o.brightness = Some(v);
                    bright[i] = v;
                }
                "key_threshold" => o.key_threshold = Some(v),
                "matte_threshold" => o.matte_threshold = Some(v),
                _ => {}
            });
        }
        // Pairs: a layer's swap names another; a layer is in one pair at most
        // (the first that names it, from the top).
        let mut used = [false; MAX_LAYERS];
        let mut runs = Vec::new();
        for a in 0..n {
            let Some(s) = settings.layers[a].swap else { continue };
            let Some(b) = s.with.checked_sub(1).filter(|&b| b < n && b != a) else { continue };
            if used[a] || used[b] {
                continue;
            }
            used[a] = true;
            used[b] = true;
            let mut run = self.swaps.iter().copied().find(|r| r.pair == (a, b)).unwrap_or(SwapRun { pair: (a, b), ..Default::default() });
            if ev.has(s.on) {
                run.count += 1;
                if run.count >= s.every.max(1) {
                    run.count = 0;
                    run.swapped = !run.swapped;
                }
            }
            let target = if run.swapped { 1.0 } else { 0.0 };
            run.t = if s.fade_s <= 0.0 {
                target
            } else if run.t < target {
                (run.t + dt / s.fade_s).min(target)
            } else {
                (run.t - dt / s.fade_s).max(target)
            };
            let e = smooth(run.t);
            let lerp = |x: f32, y: f32| x + (y - x) * e;
            out[a].opacity = Some(lerp(opacity[a], opacity[b]));
            out[b].opacity = Some(lerp(opacity[b], opacity[a]));
            out[a].brightness = Some(lerp(bright[a], bright[b]));
            out[b].brightness = Some(lerp(bright[b], bright[a]));
            runs.push(run);
        }
        self.swaps = runs;
        for (i, m) in out.iter().enumerate() {
            if let Some(v) = m.opacity {
                set_live(layer_owner(i), "mix.opacity", v);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::links::Link;
    use crate::settings::Swap;

    fn two(swap: Option<Swap>) -> Settings {
        let mut s = Settings::default();
        s.layers = vec![Layer::new("ribbons", true, 1.0), Layer::new("wheel", true, 0.2)];
        s.layers[0].swap = swap;
        s
    }

    fn beat(count: u32, in_bar: u32) -> FeatureFrame {
        let mut f = FeatureFrame::default();
        f.beat_count = count;
        f.beat_in_bar = in_bar;
        f
    }

    #[test]
    fn nothing_moves_without_links_or_swaps() {
        let mut m = Mixer::default();
        let live = m.step(&two(None), &beat(0, 0), 0.016);
        assert!(live.iter().all(|l| *l == LiveMix::default()));
    }

    #[test]
    fn a_swap_trades_opacity_on_its_count_and_crossfades() {
        let s = two(Some(Swap { with: 2, on: SwapOn::Bars, every: 2, fade_s: 1.0 }));
        let mut m = Mixer::default();
        let mut count = 0;
        let mut go = |m: &mut Mixer, in_bar: u32, dt: f32| {
            count += 1;
            m.step(&s, &beat(count, in_bar), dt)
        };
        go(&mut m, 1, 0.0);
        // One bar: not yet.
        let l = go(&mut m, 0, 0.0);
        assert_eq!((l[0].opacity, l[1].opacity), (Some(1.0), Some(0.2)));
        // Beats inside the bar do not count.
        go(&mut m, 1, 0.0);
        // The second bar: the trade starts, halfway after half the fade.
        go(&mut m, 0, 0.5);
        let l = go(&mut m, 1, 0.0);
        let a = l[0].opacity.unwrap();
        assert!((a - 0.6).abs() < 1e-4, "{a}");
        let l = go(&mut m, 2, 0.6);
        assert!((l[0].opacity.unwrap() - 0.2).abs() < 1e-5 && (l[1].opacity.unwrap() - 1.0).abs() < 1e-5, "{l:?}");
    }

    #[test]
    fn links_set_the_live_values() {
        let mut s = two(None);
        s.layers[1].mix_links.set(&[Link { release_ms: 0.0, ..Link::new("opacity", 0.0, 1.0) }, Link { release_ms: 0.0, ..Link::new("key_threshold", 0.5, 2.0) }]);
        let mut f = FeatureFrame::default();
        f.broad_level[1] = 1.0;
        let live = Mixer::default().step(&s, &f, 0.016);
        assert_eq!(live[1].opacity, Some(1.0));
        assert_eq!(live[1].key_threshold, Some(2.0));
        assert_eq!(live[0], LiveMix::default());
        assert!((live[1].layer(&s, 1).key.threshold - 2.0).abs() < 1e-6);
    }
}
