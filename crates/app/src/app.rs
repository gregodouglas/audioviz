use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use audioviz_audio::{CaptureMode, CaptureTarget};
use audioviz_metadata::MetadataHandle;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::chrome::{Chrome, ChromeInput};
use crate::config;
use crate::director::{Director, FADE_AUTO, FADE_MANUAL};
use crate::engine::Engine;
use crate::gpu::Gpu;
use crate::hittest;
use crate::overlays::{self, CALIBRATION_MIN_TAPS, CalibrationView, FirstRun};
use crate::panel::{self, CastView, MonitorInfo, PanelState, Stats, UpdateStatus};
use crate::platform;
use crate::post::{Post, PostParams};
use crate::preset_store::{self, PresetDef};
use crate::scene_store::{self, SceneDef};
/// Most waveform samples kept for one frame.
const MAX_POINTS: usize = 32_768;
use crate::settings::{AudioSourceKind, Layer, LayerTab, MAX_LAYERS, Section, Settings, moved_to};
use crate::shaders::ShaderSet;
use crate::strip::Strip;
use crate::theme::{self, PANEL_W, STRIP_H};
use crate::tray::{Tray, TrayAction};

const NOTICE_SECONDS: f32 = 10.0;
const TOAST_SECONDS: f32 = 4.0;
const REPO: &str = "gregodouglas/audioviz";

/// Tap-along audio-delay calibration. The user taps Space on beats they hear;
/// each tap is matched to the nearest onset the analyzer detected (after the
/// current delay line), and the median residual is the correction to apply.
struct Calibration {
    pending: Vec<Instant>,
    /// Matched residuals, ms (positive = tap after onset = visuals lead the ear).
    residuals: Vec<f32>,
    history: Vec<bool>,
    taps: usize,
}

impl Calibration {
    const MATCH_WINDOW_MS: f32 = 180.0;
    const SETTLE_MS: u64 = 250;

    fn new() -> Self {
        Self { pending: Vec::new(), residuals: Vec::new(), history: Vec::new(), taps: 0 }
    }

    fn tap(&mut self) {
        self.taps += 1;
        self.pending.push(Instant::now());
    }

    fn resolve(&mut self, onsets: &[Instant]) {
        let now = Instant::now();
        let settle = Duration::from_millis(Self::SETTLE_MS);
        let mut i = 0;
        while i < self.pending.len() {
            let tap = self.pending[i];
            if now.duration_since(tap) < settle {
                i += 1;
                continue;
            }
            let best = onsets.iter().map(|o| signed_ms(tap, *o)).filter(|d| d.abs() <= Self::MATCH_WINDOW_MS).min_by(|a, b| a.abs().total_cmp(&b.abs()));
            match best {
                Some(d) => {
                    self.residuals.push(d);
                    self.history.push(true);
                }
                None => self.history.push(false),
            }
            self.pending.swap_remove(i);
        }
    }

    fn view(&self) -> CalibrationView {
        let mut sorted = self.residuals.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median = |v: &[f32]| if v.is_empty() { 0.0 } else { v[v.len() / 2] };
        let offset = median(&sorted);
        let mut dev: Vec<f32> = sorted.iter().map(|r| (r - offset).abs()).collect();
        dev.sort_by(|a, b| a.total_cmp(b));
        CalibrationView {
            taps: self.taps,
            matched: self.residuals.len(),
            history: self.history.clone(),
            offset_ms: (self.residuals.len() >= CALIBRATION_MIN_TAPS).then_some(offset),
            spread_ms: median(&dev),
        }
    }
}

fn signed_ms(a: Instant, b: Instant) -> f32 {
    if a >= b { a.duration_since(b).as_secs_f32() * 1000.0 } else { -(b.duration_since(a).as_secs_f32() * 1000.0) }
}

struct Running {
    gpu: Gpu,
    director: Director,
    timer: crate::gpu_timer::GpuTimer,
    /// Smoothed CPU milliseconds per frame, from the frame's start to its
    /// submit without the vsync wait, and per phase (prepare, scene, panel, submit).
    cpu_ms: f32,
    cpu_phase: [f32; 4],
    post: Post,
    shaders: ShaderSet,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    chrome: Chrome,
    strip: Strip,
    panel_state: PanelState,

    engine: Engine,
    metadata: MetadataHandle,
    pending_points: Vec<[f32; 2]>,

    settings: Settings,
    last_saved: Settings,
    last_save_check: Instant,
    sent_delay_ms: f32,
    applied_monitor: usize,
    start: Instant,
    last_frame: Instant,
    /// The engine's recent past and the director view over it (ADR-0006).
    history: crate::audio_view::History,
    /// A session being written (ADR-0006 step 1b), answered on this channel.
    session_rx: Option<crossbeam_channel::Receiver<Result<std::path::PathBuf, String>>>,
    audio_view: crate::audio_view::ViewState,
    /// Onset counts at the last frame: new ones become this frame's hits.
    onset_count: [u32; 4],
    fps: f32,
    /// The longest frame since the last debug line, ms (stalls show here, not in fps).
    worst_ms: f32,
    points_per_sec: f32,
    auto_gain_value: f32,
    post_error: Option<String>,
    /// The Picture's links' running state, by field.
    picture_links: std::collections::BTreeMap<String, crate::links::LinkRun>,

    calibration: Option<Calibration>,
    calibration_result: Option<(String, Instant)>,
    last_capture: CaptureMode,
    capture_notice: Option<(String, Instant, bool)>,
    first_run: Option<FirstRun>,
    show_shortcuts: bool,
    last_track: Option<u64>,
    toast: Option<(String, String, Instant)>,
    scenes: Vec<SceneDef>,
    presets: Vec<PresetDef>,
    update: Arc<Mutex<UpdateStatus>>,
    /// Smoothed effective tint (follows the art when enabled).
    tint_current: [f32; 3],
    art_tint: Option<[f32; 3]>,
    occluded: bool,
    battery: Option<bool>,
    last_battery_check: Instant,
    /// Casting: when the Windows cast panel was opened, how many displays
    /// there were, and the display that appeared since (if any).
    cast: Option<CastWatch>,
    spotify_installed: bool,
    quit: bool,
    tray: Option<Tray>,
    /// "Let the visuals work": every UI element hidden until H / Tab.
    zen: bool,
    /// Whether the panel was open when H hid everything.
    zen_had_panel: bool,
    cursor_hidden: bool,
}

fn time_floor(t: f32) -> i32 {
    t.floor() as i32
}

/// The taskbar / title-bar icon, embedded from `assets/icon-256.png`.
fn window_icon() -> Option<winit::window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../assets/icon-256.png");
    let img = image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    winit::window::Icon::from_rgba(img.into_raw(), w, h).ok()
}

pub struct App {
    state: Option<Running>,
    start_in_tray: bool,
}

impl App {
    pub fn new(start_in_tray: bool) -> Self {
        Self { state: None, start_in_tray }
    }
}

/// Seconds to watch for a cast display before giving up.
const CAST_WAIT_S: u32 = 120;

struct CastWatch {
    started: Instant,
    before: usize,
    found: Option<usize>,
    last_poll: Instant,
    error: Option<String>,
}

impl Running {
    fn new(window: Arc<Window>, start_in_tray: bool) -> anyhow::Result<Self> {
        let mut settings = config::load();
        // Dev overrides for screenshots: AUDIOVIZ_PANEL=<section> opens the panel
        // on that section and skips the welcome sheet; AUDIOVIZ_CHROME=1 pins the bar.
        if let Ok(sec) = std::env::var("AUDIOVIZ_PANEL") {
            settings.show_ui = true;
            settings.onboarded = true;
            settings.developer = true;
            if let Some(s) = Section::ALL.iter().find(|s| s.name().eq_ignore_ascii_case(&sec)) {
                settings.section = *s;
            }
        }
        // AUDIOVIZ_MOD=n opens modifier n of the edited layer in the panel (dev).
        let dev_mod = std::env::var("AUDIOVIZ_MOD").ok().and_then(|v| v.parse::<usize>().ok());
        // AUDIOVIZ_SETTINGS='{"layer_mode":true}' merges JSON fields (dev, never saved).
        if let Ok(json) = std::env::var("AUDIOVIZ_SETTINGS") {
            if let (Ok(mut base), Ok(serde_json::Value::Object(patch))) = (serde_json::to_value(&settings), serde_json::from_str::<serde_json::Value>(&json)) {
                if let Some(obj) = base.as_object_mut() {
                    for (k, v) in patch {
                        obj.insert(k, v);
                    }
                }
                if let Ok(mut s) = serde_json::from_value::<Settings>(base) {
                    s.normalize();
                    settings = s;
                }
            }
        }
        if std::env::var_os("AUDIOVIZ_CHROME").is_some() {
            settings.chrome_autohide = false;
            settings.onboarded = true;
            settings.show_now_playing = true;
        }
        let gpu = Gpu::new(window.clone())?;
        let shaders = ShaderSet::load();
        let (w, h) = (gpu.config.width, gpu.config.height);
        // AUDIOVIZ_SCENE=n starts on built-in scene n (dev).
        if let Some(n) = std::env::var("AUDIOVIZ_SCENE").ok().and_then(|v| v.parse::<usize>().ok()) {
            if let Some(def) = scene_store::builtin().get(n) {
                settings.apply_scene(&def.settings);
            }
        }
        let timer = crate::gpu_timer::GpuTimer::new(&gpu.device, &gpu.queue);
        let director = Director::new(&gpu.device, &shaders, w, h, &settings).map_err(|e| anyhow::anyhow!("director: {e}"))?;
        // Compile in the background what is likely to be picked: the visuals
        // of every scene, then the rest of the list (the layers on screen are
        // already queued ahead of these).
        let scenes = scene_store::all();
        let mut warm: Vec<String> = scenes.iter().flat_map(|s| (0..MAX_LAYERS).map(|i| s.settings.layer(i)).filter(|l| l.enabled).map(|l| l.visual)).collect();
        warm.extend(crate::visuals::all().iter().map(|d| d.id.to_string()));
        crate::shader_visual::prewarm(&gpu.device, &shaders, warm.iter().map(String::as_str));
        let post = Post::new(&gpu.device, gpu.config.format, w, h, &shaders).map_err(|e| anyhow::anyhow!("post: {e}"))?;

        let egui_ctx = egui::Context::default();
        theme::install(&egui_ctx);
        let egui_state = egui_winit::State::new(egui_ctx.clone(), egui::ViewportId::ROOT, &*window, Some(window.scale_factor() as f32), window.theme(), Some(gpu.device.limits().max_texture_dimension_2d as usize));
        let egui_renderer = egui_wgpu::Renderer::new(&gpu.device, gpu.ui_format, egui_wgpu::RendererOptions::default());

        let engine = Engine::start(capture_target(&settings))?;
        if settings.audio_delay_ms > 0.0 {
            engine.set_delay_ms(settings.audio_delay_ms);
        }
        let app_filter = settings.target_process.trim_end_matches(".exe").to_lowercase();
        let metadata = audioviz_metadata::default_source().start(&app_filter)?;
        for (i, m) in window.available_monitors().enumerate() {
            let (size, pos) = (m.size(), m.position());
            tracing::info!("monitor {i}: {} {}x{} at ({}, {}){}", m.name().unwrap_or_else(|| "Display".into()), size.width, size.height, pos.x, pos.y, m.refresh_rate_millihertz().map(|r| format!(" @ {} Hz", r / 1000)).unwrap_or_default());
        }
        hittest::install_on(&window);

        let first_run = (!settings.onboarded).then(FirstRun::default);
        let director_view = settings.director_view;
        let mut running = Self {
            gpu,
            director,
            timer,
            cpu_ms: 0.0,
            cpu_phase: [0.0; 4],
            post,
            shaders,
            egui_ctx,
            egui_state,
            egui_renderer,
            chrome: Chrome::new(),
            strip: Strip::new(),
            panel_state: PanelState { mod_open: dev_mod.is_some(), editing_mod: dev_mod.unwrap_or(0), mod_layer: settings.editing, ..PanelState::default() },
            engine,
            metadata,
            pending_points: Vec::with_capacity(MAX_POINTS),
            sent_delay_ms: settings.audio_delay_ms,
            applied_monitor: settings.monitor,
            last_saved: settings.clone(),
            last_save_check: Instant::now(),
            tint_current: settings.tint,
            settings,
            start: Instant::now(),
            last_frame: Instant::now(),
            onset_count: [0; 4],
            history: crate::audio_view::History::new(),
            session_rx: None,
            audio_view: crate::audio_view::ViewState::new(director_view),
            fps: 0.0,
            worst_ms: 0.0,
            points_per_sec: 0.0,
            auto_gain_value: 1.0,
            post_error: None,
            picture_links: Default::default(),
            calibration: None,
            calibration_result: None,
            last_capture: CaptureMode::Starting,
            capture_notice: None,
            first_run,
            show_shortcuts: false,
            last_track: None,
            toast: None,
            scenes,
            presets: preset_store::all(),
            update: Arc::new(Mutex::new(UpdateStatus::Idle)),
            art_tint: None,
            occluded: false,
            battery: platform::on_battery(),
            last_battery_check: Instant::now(),
            cast: None,
            spotify_installed: platform::spotify_installed(),
            quit: false,
            tray: None,
            zen: false,
            zen_had_panel: false,
            cursor_hidden: false,
        };
        let scene_names: Vec<&str> = running.scenes.iter().map(|s| s.name.as_str()).collect();
        let monitors = running.monitors();
        match Tray::new(&scene_names, &monitors, running.settings.auto_scenes) {
            Ok(t) => running.tray = Some(t),
            Err(e) => tracing::warn!("tray icon unavailable: {e:#}"),
        }
        if running.settings.start_fullscreen && !start_in_tray {
            running.set_fullscreen(true);
        }
        if start_in_tray {
            running.gpu.window.set_visible(false);
            running.occluded = true;
        }
        Ok(running)
    }

    /// Open the Windows cast panel and remember how many displays there are,
    /// so the TV can be recognised when it appears.
    fn start_cast(&mut self) {
        let before = self.gpu.window.available_monitors().count();
        let error = platform::open_cast_picker().err().map(|e| e.to_string());
        if let Some(e) = &error {
            tracing::warn!("cast panel: {e}");
        }
        self.cast = Some(CastWatch { started: Instant::now(), before, found: None, last_poll: Instant::now(), error });
    }

    /// While waiting for a cast, look for a new display once a second; give
    /// up quietly after CAST_WAIT_S.
    fn poll_cast(&mut self) {
        let Some(c) = &mut self.cast else { return };
        if c.found.is_some() || c.error.is_some() {
            return;
        }
        if c.started.elapsed().as_secs() as u32 >= CAST_WAIT_S {
            self.cast = None;
            return;
        }
        if c.last_poll.elapsed() < Duration::from_secs(1) {
            return;
        }
        c.last_poll = Instant::now();
        let n = self.gpu.window.available_monitors().count();
        if n > c.before {
            // The new display is the one not matching the window's current monitor; take the last.
            c.found = Some(n - 1);
            tracing::info!("cast: a new display appeared ({} -> {})", c.before, n);
        }
    }

    fn monitors(&self) -> Vec<MonitorInfo> {
        self.gpu
            .window
            .available_monitors()
            .map(|m| {
                let size = m.size();
                let pos = m.position();
                MonitorInfo { name: m.name().unwrap_or_else(|| "Display".into()), x: pos.x, y: pos.y, w: size.width, h: size.height, hz: m.refresh_rate_millihertz().map(|r| r / 1000) }
            })
            .collect()
    }

    fn set_fullscreen(&mut self, on: bool) {
        let w = &self.gpu.window;
        if on {
            // From a maximized window the client area keeps the maximized
            // size inside the fullscreen window; restore first.
            if w.is_maximized() {
                w.set_maximized(false);
            }
            let monitor = w.available_monitors().nth(self.settings.monitor);
            w.set_fullscreen(Some(Fullscreen::Borderless(monitor)));
            self.applied_monitor = self.settings.monitor;
        } else {
            w.set_fullscreen(None);
        }
    }

    /// F11 / bar button: fullscreen on the monitor the window is on right now.
    fn toggle_fullscreen(&mut self) {
        if self.gpu.window.fullscreen().is_some() {
            self.set_fullscreen(false);
            return;
        }
        let w = &self.gpu.window;
        let current = w.current_monitor();
        if let Some(m) = &current {
            if let Some(i) = w.available_monitors().position(|x| x == *m) {
                self.settings.monitor = i;
                self.applied_monitor = i;
            }
        }
        w.set_fullscreen(Some(Fullscreen::Borderless(current)));
    }

    fn show_window(&mut self) {
        let w = &self.gpu.window;
        w.set_visible(true);
        w.set_minimized(false);
        w.focus_window();
        self.occluded = false;
    }

    fn effective_fps_cap(&self) -> u32 {
        let cap = self.settings.fps_cap;
        if self.settings.low_power && (self.occluded || self.battery == Some(true)) {
            return if cap == 0 { 30 } else { cap.min(30) };
        }
        cap
    }

    fn frame_period(&self) -> Option<Duration> {
        let cap = self.effective_fps_cap();
        (cap > 0).then(|| Duration::from_secs_f64(1.0 / cap as f64))
    }

    fn maybe_save(&mut self, force: bool) {
        if force || self.last_save_check.elapsed() > Duration::from_secs(1) {
            self.last_save_check = Instant::now();
            if self.settings != self.last_saved {
                config::save(&self.settings);
                self.last_saved = self.settings.clone();
            }
        }
    }

    fn reload_shaders(&mut self) {
        self.director.reload_shaders(&self.gpu.device, &self.shaders);
        self.post_error = self.post.reload_shaders(&self.gpu.device, &self.shaders).err();
        if self.director.last_error.is_none() && self.post_error.is_none() {
            tracing::info!("shaders reloaded");
        }
    }

    fn diagnostics(&self) -> String {
        format!(
            "audioviz {}\n{}\nGPU: {}\ncapture: {:?}\n{:.0} fps · {}x{} · monitor {} · cap {}\nsettings: {}",
            crate::VERSION,
            platform::diagnostics_header(),
            self.gpu.adapter_name,
            self.engine.capture_mode(),
            self.fps,
            self.gpu.config.width,
            self.gpu.config.height,
            self.settings.monitor + 1,
            self.effective_fps_cap(),
            config::path().map(|p| p.display().to_string()).unwrap_or_default()
        )
    }

    fn set_target(&mut self, target: String) {
        if target.is_empty() || target == self.settings.target_process {
            return;
        }
        self.settings.target_process = target.clone();
        if self.restart_capture() {
            let filter = target.trim_end_matches(".exe").to_lowercase();
            if let Ok(m) = audioviz_metadata::default_source().start(&filter) {
                self.metadata = m;
            }
        }
    }

    /// Player or the room. The now-playing metadata keeps following the
    /// player either way (Spotify still reports what it plays elsewhere).
    fn set_source(&mut self, source: AudioSourceKind) {
        if source == self.settings.source {
            return;
        }
        self.settings.source = source;
        self.restart_capture();
    }

    /// Start a new engine on the settings' source; on failure keep the old
    /// one running and say so.
    fn restart_capture(&mut self) -> bool {
        match Engine::start(capture_target(&self.settings)) {
            Ok(engine) => {
                engine.set_delay_ms(self.settings.audio_delay_ms);
                self.engine = engine;
                self.last_capture = CaptureMode::Starting;
                true
            }
            Err(e) => {
                self.capture_notice = Some((format!("Could not switch capture: {e}"), Instant::now(), false));
                false
            }
        }
    }

    fn apply_scene_named(&mut self, name: &str, fade: (f32, f32)) {
        let Some(def) = self.scenes.iter().find(|d| d.name == name).cloned() else { return };
        self.settings.apply_scene(&def.settings);
        self.director.begin_fade(fade);
        self.calibration_result = Some((format!("Scene: {}", def.name), Instant::now()));
    }

    /// Space / the director: the next scene in the list after the current
    /// one. The Auto director skips the scenes left out of its rotation
    /// (unless that is all of them).
    fn next_scene(&mut self, fade: (f32, f32), auto: bool) {
        if self.scenes.is_empty() {
            return;
        }
        let n = self.scenes.len();
        let skip = |name: &str| auto && self.settings.auto_skip.iter().any(|s| s == name);
        let from = self.scenes.iter().position(|d| d.name == self.settings.scene_name).unwrap_or(n - 1);
        let pick = (1..=n).map(|k| (from + k) % n).find(|&i| !skip(&self.scenes[i].name)).unwrap_or((from + 1) % n);
        let name = self.scenes[pick].name.clone();
        self.apply_scene_named(&name, fade);
    }

    /// Reorder layers (settings and live director state together); the edited
    /// layer follows the move.
    fn move_layer(&mut self, from: usize, to: usize) {
        let n = self.settings.layers.len().min(MAX_LAYERS);
        if from >= n || to >= n || from == to {
            return;
        }
        let l = self.settings.layers.remove(from);
        self.settings.layers.insert(to, l);
        self.director.move_layer(from, to);
        self.settings.editing = moved_to(self.settings.editing, from, to);
        self.settings.renumber_layer_refs(|k| Some(moved_to(k, from, to)));
    }

    fn select_layer(&mut self, i: usize) {
        if i < self.settings.layer_count() {
            self.settings.editing = i;
        }
    }

    /// A new layer under the others, in focus on its Visual tab.
    fn add_layer(&mut self) {
        let n = self.settings.layers.len();
        if n >= MAX_LAYERS {
            return;
        }
        self.settings.layers.push(Layer::new("ribbons", true, 0.5));
        self.settings.editing = n;
        self.settings.layer_tab = LayerTab::Visual;
    }

    /// Take layer `i` out of the scene. Its slot moves to the bottom and
    /// fades out there; the layers under it move up with their live state.
    fn remove_layer(&mut self, i: usize) {
        let n = self.settings.layers.len();
        if n <= 1 || i >= n {
            return;
        }
        self.director.move_layer(i, MAX_LAYERS - 1);
        self.settings.layers.remove(i);
        // A matte from the removed layer goes with it.
        self.settings.renumber_layer_refs(|k| if k == i { None } else if k > i { Some(k - 1) } else { Some(k) });
        let e = self.settings.editing;
        self.settings.editing = if e > i { e - 1 } else { e.min(n - 2) };
        self.settings.solo = match self.settings.solo {
            Some(s) if s == i => None,
            Some(s) if s > i => Some(s - 1),
            s => s,
        };
    }

    fn check_updates(&mut self) {
        let status = self.update.clone();
        if let Ok(mut s) = status.lock() {
            if *s == UpdateStatus::Checking {
                return;
            }
            *s = UpdateStatus::Checking;
        }
        std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || {
                let result = match platform::latest_release(REPO) {
                    Ok(r) => {
                        if platform::is_newer(&r.tag, crate::VERSION) {
                            UpdateStatus::Available { tag: r.tag, url: r.url }
                        } else {
                            UpdateStatus::UpToDate(r.tag)
                        }
                    }
                    Err(e) => UpdateStatus::Failed(format!("{e:#}")),
                };
                if let Ok(mut s) = status.lock() {
                    *s = result;
                }
            })
            .ok();
    }

    fn render(&mut self) {
        if self.shaders.poll() {
            self.reload_shaders();
        }
        if (self.settings.audio_delay_ms - self.sent_delay_ms).abs() > 0.01 {
            self.sent_delay_ms = self.settings.audio_delay_ms;
            self.engine.set_delay_ms(self.sent_delay_ms);
        }
        if self.settings.monitor != self.applied_monitor && self.gpu.window.fullscreen().is_some() {
            self.set_fullscreen(true);
        }
        self.director.sync(&self.gpu.device, &self.shaders, &self.settings);
        self.director.poll(&self.gpu.device, &self.shaders, &self.settings);
        self.maybe_save(false);
        if self.last_battery_check.elapsed() > Duration::from_secs(30) {
            self.last_battery_check = Instant::now();
            self.battery = platform::on_battery();
        }
        self.poll_cast();

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(1e-4, 0.25);
        self.worst_ms = self.worst_ms.max((now - self.last_frame).as_secs_f32() * 1000.0);
        self.last_frame = now;
        self.fps = self.fps * 0.95 + (1.0 / dt) * 0.05;

        // Pull audio and metadata.
        self.engine.drain_points(&mut self.pending_points);
        if self.pending_points.len() > MAX_POINTS - 1 {
            let drop = self.pending_points.len() - (MAX_POINTS - 1);
            self.pending_points.drain(..drop);
        }
        let mut features = self.engine.features();
        self.history.extend(self.engine.drain_records());
        // The director view's layout and scale are saved with the settings.
        if self.settings.director_view != self.audio_view.prefs {
            self.settings.director_view = self.audio_view.prefs;
        }
        if let Some(r) = self.session_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.session_rx = None;
            let text = match r {
                Ok(p) => format!("Saved {}", p.display()),
                Err(e) => format!("Session not saved: {e}"),
            };
            tracing::info!("{text}");
            self.audio_view.notice = Some((text, Instant::now()));
        }
        // A hit lasts one analysis hop (10.7 ms), shorter than a frame: count
        // them instead, so every onset is a hit on exactly one frame.
        for g in 0..4 {
            features.onset_hit[g] = features.onset_count[g] != self.onset_count[g];
        }
        self.onset_count = features.onset_count;
        let now_playing = self.metadata.latest();
        if tracing::enabled!(tracing::Level::DEBUG) && (time_floor(self.start.elapsed().as_secs_f32()) != time_floor(self.start.elapsed().as_secs_f32() - dt)) {
            tracing::debug!("peak {:.3} rms {:.3} auto_gain {:.2} points {} silent {} fps {:.0} worst {:.1} ms cpu {:.2} ms gpu {:.2} ms {:?} {:?}", features.peak, features.rms, self.auto_gain_value, self.pending_points.len(), features.silent, self.fps, self.worst_ms, self.cpu_ms, self.timer.frame_ms, crate::platform::usage(), self.timer.ms.iter().map(|(p, v)| format!("{p:?}={v:.2}")).collect::<Vec<_>>());
            let h = self.engine.capture_health();
            tracing::debug!("capture {:.1} s real {:.1} s made up, glitches {} late {} clipped {} reopens {} device changes {} dropped {}", h.frames as f64 / 48_000.0, h.synthetic_frames as f64 / 48_000.0, h.discontinuities, h.late_packets, h.clipped_samples, h.reopens, h.device_changes, h.dropped_chunks);
            self.worst_ms = 0.0;
        }
        let target = if features.peak > 0.0005 { (0.9 / features.peak).clamp(0.3, 200.0) } else { self.auto_gain_value };
        self.auto_gain_value += (target - self.auto_gain_value) * (1.0 - (-dt / 1.5).exp());
        if self.director.consider(&features, now_playing.as_ref().map(|n| n.track_id), dt, self.settings.auto_scenes).is_some() {
            self.next_scene(FADE_AUTO, true);
        }

        // Track change: toast and art tint.
        let track_id = now_playing.as_ref().map(|n| n.track_id);
        if track_id != self.last_track {
            // The beat clock starts afresh on each track (and remembers the last one's tempo).
            self.engine.new_track(track_id);
            if let Some(np) = now_playing.as_ref().filter(|n| !n.title.is_empty()) {
                self.history.mark(format!("{} · {}", np.artist, np.title));
            }
            if let (Some(_), Some(np)) = (self.last_track, now_playing.as_ref()) {
                if !np.title.is_empty() {
                    self.toast = Some((np.title.clone(), np.artist.clone(), Instant::now()));
                }
            }
            self.last_track = track_id;
            self.art_tint = now_playing.as_ref().and_then(|n| n.art.as_ref()).map(|a| a.dominant_color());
        }
        let tint_target = match (self.settings.tint_from_art, self.art_tint) {
            (true, Some(t)) => t,
            _ => self.settings.tint,
        };
        let k = 1.0 - (-dt / 0.8).exp();
        for i in 0..3 {
            self.tint_current[i] += (tint_target[i] - self.tint_current[i]) * k;
        }

        // Capture fallback / failure notice (failures stay).
        let capture = self.engine.capture_mode();
        if capture != self.last_capture {
            self.capture_notice = match &capture {
                CaptureMode::Failed(e) => Some((format!("No audio: {e}"), Instant::now(), true)),
                _ => None,
            };
            self.last_capture = capture.clone();
        }
        if let Some(c) = &mut self.calibration {
            c.resolve(&self.engine.recent_onsets());
        }
        // Tray menu.
        let tray_actions = self.tray.as_ref().map(|t| t.poll()).unwrap_or_default();
        for a in tray_actions {
            match a {
                TrayAction::Show => self.show_window(),
                TrayAction::Scene(name) => {
                    self.show_window();
                    self.apply_scene_named(&name, FADE_MANUAL);
                }
                TrayAction::ToggleAuto => self.settings.auto_scenes = !self.settings.auto_scenes,
                TrayAction::Fullscreen(i) => {
                    self.show_window();
                    self.settings.monitor = i;
                    self.set_fullscreen(true);
                }
                TrayAction::Quit => self.quit = true,
            }
        }
        if let Some(t) = &self.tray {
            t.set_auto(self.settings.auto_scenes);
        }
        let native = hittest::take_events();
        self.chrome.max_hover = native.max_hover;
        if native.toggle_maximize {
            let w = &self.gpu.window;
            w.set_maximized(!w.is_maximized());
        }

        let acquire = Instant::now();
        let t_prep = now.elapsed();
        let frame = match self.gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.gpu.reconfigure();
                return;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.gpu.recreate_surface();
                return;
            }
            wgpu::CurrentSurfaceTexture::Validation => panic!("surface validation error"),
        };
        // Waiting for the swapchain is vsync, not work: keep it out of the CPU time.
        let waited = acquire.elapsed();
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.timer.begin(&self.gpu.device);
        let t_scene0 = Instant::now();

        // --- scenes → composite → post ---
        let time = self.start.elapsed().as_secs_f32();
        self.director.render(&self.gpu.device, &self.gpu.queue, &mut encoder, &self.settings, &features, &self.pending_points, self.engine.sample_rate, self.tint_current, self.art_tint, now_playing.as_ref().and_then(|n| n.art.as_deref()), now_playing.as_ref().map(|n| n.track_id).unwrap_or(0), dt, time, self.auto_gain_value, self.post.input(), self.post.exposure(), &mut self.timer);
        self.points_per_sec = self.points_per_sec * 0.98 + (self.pending_points.len() as f32 / dt) * 0.02;
        self.pending_points.clear();
        // The Picture's sliders linked to the music take this frame's values (on a copy).
        let post = crate::links::apply_picture(&self.settings.post, &features, &mut self.picture_links, dt);
        let mut flags = 0u32;
        if post.auto_exposure {
            flags |= 1;
        }
        if self.settings.reduce_flashing {
            flags |= 2;
        }
        self.timer.mark(&mut encoder, crate::gpu_timer::Part::Picture);
        self.post.render(&self.gpu.queue, &mut encoder, &view, PostParams { exposure: post.exposure, bloom: post.bloom, grain: post.grain, time, dt, flags, flash_rise: self.settings.flash_rise, dark: self.director.screen_dark(), saturation: post.saturation, look: (post.look == crate::settings::Look::Neon) as u32, ..Default::default() });

        let t_scene = t_scene0.elapsed();
        let t_ui0 = Instant::now();
        // --- egui: overlays, chrome, strip, panel ---
        let fullscreen = self.gpu.window.fullscreen().is_some();
        let maximized = self.gpu.window.is_maximized();
        let calibrating = self.calibration.is_some();
        // (Not under the WAV test bench, which reports itself as an endpoint.)
        let empty = matches!(capture, CaptureMode::Endpoint { .. }) && self.first_run.is_none() && !calibrating && std::env::var_os("AUDIOVIZ_WAV").is_none();
        let ui_view = frame.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(self.gpu.ui_format), ..Default::default() });
        let raw_input = self.egui_state.take_egui_input(&self.gpu.window);
        let shader_error = match (&self.director.last_error, &self.post_error) {
            (None, None) => None,
            (a, b) => Some([a.clone(), b.clone()].into_iter().flatten().collect::<Vec<_>>().join("\n")),
        };
        let stats = Stats {
            fps: self.fps,
            gpu: crate::panel::GpuView { timing: self.timer.available(), frame_ms: self.timer.frame_ms, cpu_ms: self.cpu_ms, cpu_phase: self.cpu_phase, parts: self.timer.ms.clone(), usage: crate::platform::usage(), size: (self.gpu.config.width, self.gpu.config.height) },
            points_per_sec: self.points_per_sec,
            capture: capture.clone(),
            shader_error,
            sample_rate: self.engine.sample_rate,
            monitors: self.monitors(),
            cast: self.cast.as_ref().map(|c| match (&c.error, c.found) {
                (Some(e), _) => CastView::Failed(e.clone()),
                (None, Some(m)) => CastView::Found { monitor: m },
                (None, None) => CastView::Waiting { secs: CAST_WAIT_S.saturating_sub(c.started.elapsed().as_secs() as u32) },
            }),
            fullscreen,
            settings_path: config::path().map(|p| p.display().to_string()).unwrap_or_default(),
            fading: self.director.is_fading(),
            last_cue: self.director.last_cue,
            calibration: self.calibration.as_ref().map(|c| c.view()),
            scenes: self.scenes.clone(),
            presets: self.presets.clone(),
            update: self.update.lock().map(|u| u.clone()).unwrap_or_default(),
            diagnostics: self.diagnostics(),
            on_battery: self.battery,
        };
        let notices = self.notices();
        // The director view pins the bar and the strip: hiding them as the
        // mouse rests moved the view up and down (it sits on the strip).
        let pinned = self.settings.show_ui || calibrating || self.first_run.is_some() || self.show_shortcuts || self.audio_view.open || self.start.elapsed().as_secs_f32() < 5.0;
        let chrome_wanted = !self.zen && self.chrome.wants_visible(&self.egui_ctx, fullscreen, self.settings.chrome_autohide, pinned);
        // Cursor: gone in fullscreen once everything is hidden and the mouse rests.
        let want_cursor_hidden = fullscreen && !chrome_wanted && !self.settings.show_ui && self.first_run.is_none() && !calibrating && self.chrome.last_mouse.elapsed().as_secs_f32() > theme::AUTOHIDE_S;
        if want_cursor_hidden != self.cursor_hidden {
            self.cursor_hidden = want_cursor_hidden;
            self.gpu.window.set_cursor_visible(!want_cursor_hidden);
        }
        let toast_on = !self.zen && self.settings.show_now_playing && self.settings.toast && self.toast.as_ref().is_some_and(|(_, _, t)| t.elapsed().as_secs_f32() < TOAST_SECONDS);
        let accent = crate::chrome::accent(self.tint_current);
        let target_short = crate::widgets::title(&self.settings.target_process.trim_end_matches(".exe").to_lowercase());

        let mut chrome_actions = crate::chrome::ChromeActions::default();
        let mut panel_actions = panel::Actions::default();
        let mut strip_actions = crate::strip::StripActions::default();
        let mut empty_actions = overlays::EmptyActions::default();
        let mut cal_actions = overlays::CalActions::default();
        let mut fr_actions = overlays::FirstRunActions::default();
        let mut close_shortcuts = false;
        let mut regions = hittest::Regions::default();

        let settings = &mut self.settings;
        let director = &mut self.director;
        let chrome = &mut self.chrome;
        let strip = &mut self.strip;
        let panel_state = &mut self.panel_state;
        let first_run = &mut self.first_run;
        let show_shortcuts = self.show_shortcuts;
        let toast = self.toast.clone();
        let calibration_view = stats.calibration.clone();
        let current_delay = settings.audio_delay_ms;
        let spotify_installed = self.spotify_installed;
        let beat = features.beat_pulse;
        let history = &self.history;
        let audio_view = &mut self.audio_view;
        let capture_health = self.engine.capture_health();
        let egui::FullOutput { platform_output, mut textures_delta, shapes, pixels_per_point, .. } = self.egui_ctx.run_pass(raw_input, |ctx| {
            let t_chrome = ctx.animate_bool_with_time(egui::Id::unique("t-chrome"), chrome_wanted, theme::ANIM_S);
            let t_panel = ctx.animate_bool_with_time(egui::Id::unique("t-panel"), settings.show_ui, theme::ANIM_S);
            let t_strip = ctx.animate_bool_with_time(egui::Id::unique("t-strip"), chrome_wanted && !empty && now_playing.is_some(), theme::ANIM_S);
            let t_toast = ctx.animate_bool_with_time(egui::Id::unique("t-toast"), toast_on, theme::ANIM_S * 2.0);
            let bottom = STRIP_H * t_strip;
            let right = PANEL_W * t_panel;

            if let Some((title, artist, _)) = &toast {
                let art = strip.art_texture(ctx, now_playing.as_ref());
                overlays::toast(ctx, art, title, artist, t_toast, bottom);
            }
            if empty {
                let device = match &capture {
                    CaptureMode::Endpoint { device } | CaptureMode::Microphone { device } => device.clone(),
                    _ => String::new(),
                };
                empty_actions = overlays::empty_state(ctx, &settings.target_process, &device, spotify_installed);
            }
            strip_actions = strip.draw(ctx, now_playing.as_ref(), &mut settings.tint_from_art, settings.show_now_playing, accent, t_strip, right);
            panel_actions = panel::draw(ctx, settings, panel_state, &features, &stats, &mut director.layers, t_panel);
            let input = ChromeInput {
                layers: (0..settings.layer_count()).map(|i| { let l = settings.layer(i); (crate::visuals::short(&l.visual).to_string(), l.enabled && l.opacity > 0.0) }).collect(),
                editing: settings.editing.min(settings.layer_count() - 1),
                scene_name: &settings.scene_name,
                auto: settings.auto_scenes,
                capture: &capture,
                target_short: &target_short,
                sync_ms: settings.audio_delay_ms,
                monitor_index: settings.monitor,
                gpu_pct: crate::platform::usage().map(|u| u.gpu_app),
                fps: stats.fps,
                maximized,
                accent,
            };
            chrome_actions = chrome.draw(ctx, &input, t_chrome);
            if let Some(view) = &calibration_view {
                cal_actions = overlays::calibration(ctx, view, current_delay, beat);
            }
            if show_shortcuts {
                close_shortcuts = overlays::shortcuts(ctx);
            }
            if let Some(fr) = first_run {
                let names: Vec<String> = stats.scenes.iter().map(|d| d.name.clone()).collect();
                fr_actions = overlays::first_run(ctx, fr, &stats.monitors, settings.monitor, settings.start_fullscreen, &names, &settings.scene_name);
            }
            if audio_view.open {
                audio_view.draw(ctx, history, &capture_health, right, bottom);
            }
            overlays::notices(ctx, &notices, bottom);

            // Native hit regions for this frame.
            let ppp = ctx.pixels_per_point();
            regions = hittest::Regions {
                enabled: !fullscreen && t_chrome > 0.5,
                resizable: !fullscreen,
                bar: hittest::rect_px(chrome.regions.bar, ppp),
                interactive: chrome.regions.interactive.iter().map(|r| hittest::rect_px(*r, ppp)).collect(),
                max_button: hittest::rect_px(chrome.regions.max_button, ppp),
                border: (6.0 * ppp) as i32,
            };
        });
        hittest::publish(regions);
        self.egui_state.handle_platform_output(&self.gpu.window, platform_output);
        let primitives = self.egui_ctx.tessellate(shapes, pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [self.gpu.config.width, self.gpu.config.height], pixels_per_point };
        for (id, deltas) in textures_delta.set.drain() {
            for delta in deltas.iter() {
                self.egui_renderer.update_texture(&self.gpu.device, &self.gpu.queue, id, delta);
            }
        }
        self.timer.mark(&mut encoder, crate::gpu_timer::Part::Interface);
        let extra = self.egui_renderer.update_buffers(&self.gpu.device, &self.gpu.queue, &mut encoder, &primitives, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &ui_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let mut pass = pass.forget_lifetime();
            self.egui_renderer.render(&mut pass, &primitives, &screen);
        }
        for id in textures_delta.free.drain() {
            self.egui_renderer.free_texture(&id);
        }
        self.timer.finish(&mut encoder);
        let t_ui = t_ui0.elapsed();
        let t_submit0 = Instant::now();
        self.gpu.queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
        self.timer.after_submit();
        let cpu = now.elapsed().saturating_sub(waited).as_secs_f32() * 1000.0;
        self.cpu_ms = if self.cpu_ms <= 0.0 { cpu } else { self.cpu_ms + (cpu - self.cpu_ms) * 0.06 };
        for (s, d) in self.cpu_phase.iter_mut().zip([t_prep, t_scene, t_ui, t_submit0.elapsed()]) {
            *s += (d.as_secs_f32() * 1000.0 - *s) * 0.06;
        }
        self.gpu.window.pre_present_notify();
        self.gpu.queue.present(frame);

        // --- actions ---
        if chrome_actions.start_drag {
            let _ = self.gpu.window.drag_window();
        }
        if chrome_actions.minimize {
            self.gpu.window.set_minimized(true);
        }
        if chrome_actions.toggle_maximize {
            let w = &self.gpu.window;
            w.set_maximized(!w.is_maximized());
        }
        if chrome_actions.close {
            self.quit = true;
        }
        if chrome_actions.toggle_auto {
            self.settings.auto_scenes = !self.settings.auto_scenes;
        }
        if chrome_actions.hide_ui || panel_actions.hide_ui {
            self.set_zen(true);
        }
        if let Some(s) = chrome_actions.open_section {
            self.settings.section = s;
            self.settings.show_ui = true;
        }
        if chrome_actions.open_scenes {
            self.settings.section = Section::Scenes;
            self.settings.show_ui = true;
        }
        if let Some((from, to)) = panel_actions.move_layer {
            self.move_layer(from, to);
        }
        if panel_actions.add_layer {
            self.add_layer();
        }
        if let Some(i) = panel_actions.remove_layer {
            self.remove_layer(i);
        }
        if let Some((layer, from, to)) = panel_actions.move_modifier {
            self.director.move_modifier(layer, from, to);
        }
        if let Some((layer, at)) = panel_actions.remove_modifier {
            self.director.remove_modifier(layer, at);
        }
        if let Some(i) = chrome_actions.select_layer.or(panel_actions.select_layer) {
            self.select_layer(i);
            if self.settings.show_ui && chrome_actions.select_layer.is_some() {
                self.settings.section = Section::Layers;
            }
        }
        if panel_actions.toggle_fullscreen {
            self.toggle_fullscreen();
        }
        if panel_actions.audio_view_toggle {
            self.audio_view.open = !self.audio_view.open;
        }
        if panel_actions.calibrate_toggle || cal_actions.cancel {
            self.toggle_calibration();
        }
        if panel_actions.calibrate_apply || cal_actions.apply {
            self.apply_calibration();
        }
        if let Some(name) = panel_actions.apply_scene {
            self.apply_scene_named(&name, FADE_MANUAL);
        }
        if let Some((i, name)) = panel_actions.apply_preset {
            if name.is_empty() {
                // "Defaults": the visual's own defaults, the layer otherwise untouched.
                let def = preset_store::defaults(&self.settings.layer(i).visual);
                let _ = preset_store::apply(self.settings.layer_mut(i), &def);
            } else if let Some(p) = self.presets.iter().find(|p| p.name == name && p.visual == self.settings.layer(i).visual).cloned() {
                if let Err(e) = preset_store::apply(self.settings.layer_mut(i), &p) {
                    self.calibration_result = Some((format!("Could not apply preset: {e}"), Instant::now()));
                }
            }
        }
        if let Some((i, name)) = panel_actions.save_preset {
            match preset_store::save(&name, &self.settings.layer(i)) {
                Ok(n) => {
                    self.panel_state.preset_name.clear();
                    self.presets = preset_store::all();
                    self.calibration_result = Some((format!("Preset saved: {n}"), Instant::now()));
                }
                Err(e) => self.calibration_result = Some((format!("Could not save preset: {e}"), Instant::now())),
            }
        }
        if let Some(kind) = panel_actions.restore_presets {
            match preset_store::restore_factory(&kind) {
                Ok(n) => {
                    self.presets = preset_store::all();
                    self.calibration_result = Some((format!("Restored {n} factory preset{}", if n == 1 { "" } else { "s" }), Instant::now()));
                }
                Err(e) => self.calibration_result = Some((format!("Could not restore presets: {e}"), Instant::now())),
            }
        }
        if panel_actions.restore_scenes {
            match scene_store::restore_factory() {
                Ok(n) => {
                    self.scenes = scene_store::all();
                    self.calibration_result = Some((format!("Restored {n} factory scene{}", if n == 1 { "" } else { "s" }), Instant::now()));
                }
                Err(e) => self.calibration_result = Some((format!("Could not restore scenes: {e}"), Instant::now())),
            }
        }
        if let Some(name) = panel_actions.save_scene {
            match scene_store::save(&name, &self.settings) {
                Ok(n) => {
                    self.settings.scene_name = n;
                    self.panel_state.scene_name.clear();
                    self.scenes = scene_store::all();
                }
                Err(e) => self.calibration_result = Some((format!("Could not save scene: {e}"), Instant::now())),
            }
        }
        if let Some(name) = panel_actions.delete_scene {
            if let Err(e) = scene_store::delete(&name) {
                tracing::warn!("delete scene: {e}");
            }
            self.settings.auto_skip.retain(|s| *s != name);
            self.scenes = scene_store::all();
        }
        if let Some((old, new)) = panel_actions.rename_scene {
            let def = self.scenes.iter().find(|d| d.name == old).cloned();
            match def.map_or_else(|| Err(anyhow::anyhow!("no scene called '{old}'")), |d| scene_store::rename(&old, &new, &d.settings)) {
                Ok(n) => {
                    if self.settings.scene_name == old {
                        self.settings.scene_name = n.clone();
                    }
                    for s in &mut self.settings.auto_skip {
                        if *s == old {
                            *s = n.clone();
                        }
                    }
                    self.scenes = scene_store::all();
                }
                Err(e) => self.calibration_result = Some((format!("Could not rename: {e}"), Instant::now())),
            }
        }
        if let Some(name) = panel_actions.duplicate_scene {
            if let Some(def) = self.scenes.iter().find(|d| d.name == name).cloned() {
                let taken: Vec<&str> = self.scenes.iter().map(|d| d.name.as_str()).collect();
                let copy = scene_store::copy_name(&name, &taken);
                match scene_store::save(&copy, &def.settings) {
                    Ok(n) => {
                        self.scenes = scene_store::all();
                        self.calibration_result = Some((format!("Saved a copy: {n}"), Instant::now()));
                    }
                    Err(e) => self.calibration_result = Some((format!("Could not copy the scene: {e}"), Instant::now())),
                }
            }
        }
        if let Some(name) = panel_actions.restore_scene {
            match scene_store::restore_one(&name) {
                Ok(_) => {
                    self.scenes = scene_store::all();
                    self.calibration_result = Some((format!("Restored the shipped {name}"), Instant::now()));
                }
                Err(e) => self.calibration_result = Some((format!("Could not restore: {e}"), Instant::now())),
            }
        }
        if panel_actions.cast {
            self.start_cast();
        }
        if panel_actions.cast_cancel {
            self.cast = None;
        }
        if let Some(i) = panel_actions.fullscreen_on {
            self.settings.monitor = i;
            self.set_fullscreen(true);
            self.cast = None;
        }
        if let Some(url) = panel_actions.open_url {
            if let Err(e) = platform::open_url(&url) {
                tracing::warn!("open url: {e}");
            }
        }
        if panel_actions.open_scenes_folder {
            if let Some(d) = scene_store::dir() {
                let _ = std::fs::create_dir_all(&d);
                if let Err(e) = platform::open_folder(&d) {
                    self.calibration_result = Some((format!("Could not open the folder: {e}"), Instant::now()));
                }
            }
        }
        if panel_actions.open_visuals_folder {
            let msg = match crate::shader_visual::authoring_folder() {
                Some(d) => std::fs::create_dir_all(&d).map_err(anyhow::Error::from).and_then(|_| platform::open_folder(&d)).err().map(|e| format!("Could not open the visuals folder: {e}")),
                None => Some("This run has no visuals folder (a dev run reads the copies inside the app).".into()),
            };
            if let Some(m) = msg {
                self.calibration_result = Some((m, Instant::now()));
            }
        }
        if let Some((i, name)) = panel_actions.new_visual {
            match crate::shader_visual::create(&name, |id| crate::visuals::get(id).is_some()) {
                Ok(def) => {
                    let dir = def.dir.clone();
                    match crate::visuals::add_loaded(def) {
                        Some(v) => {
                            self.settings.layer_mut(i).visual = v.id.to_string();
                            self.panel_state.visual_name.clear();
                            self.calibration_result = Some((format!("New visual: {}", v.name), Instant::now()));
                            if let Some(d) = dir {
                                let _ = platform::open_folder(&d);
                            }
                        }
                        None => self.calibration_result = Some(("Could not add the new visual: its id is taken".into(), Instant::now())),
                    }
                }
                Err(e) => self.calibration_result = Some((format!("Could not make a new visual: {e}"), Instant::now())),
            }
        }
        if panel_actions.restore_visuals {
            match crate::shader_visual::restore_factory() {
                Ok(n) => {
                    crate::visuals::refresh();
                    self.calibration_result = Some((format!("Restored the factory visuals ({n} files)"), Instant::now()));
                }
                Err(e) => self.calibration_result = Some((format!("Could not restore visuals: {e}"), Instant::now())),
            }
        }
        if panel_actions.check_updates {
            self.check_updates();
        }
        if panel_actions.copy_diagnostics {
            self.egui_ctx.copy_text(self.diagnostics());
            self.calibration_result = Some(("Diagnostics copied.".into(), Instant::now()));
        }
        if panel_actions.launch_spotify || empty_actions.open_spotify {
            if let Err(e) = platform::launch_spotify() {
                self.capture_notice = Some((format!("Could not open Spotify: {e}"), Instant::now(), false));
            }
        }
        if empty_actions.pick_app {
            self.settings.section = Section::Sync;
            self.settings.show_ui = true;
        }
        if let Some(t) = panel_actions.set_target {
            self.set_target(t);
        }
        if let Some(s) = panel_actions.set_source {
            self.set_source(s);
        }
        if panel_actions.show_shortcuts || strip_actions.shortcuts {
            self.show_shortcuts = true;
        }
        if close_shortcuts {
            self.show_shortcuts = false;
        }
        if panel_actions.rerun_first_run {
            self.first_run = Some(FirstRun::default());
        }
        if let Some(cmd) = strip_actions.command {
            self.metadata.control(cmd);
        }
        if let Some(m) = fr_actions.monitor {
            self.settings.monitor = m;
        }
        if let Some(sf) = fr_actions.start_fullscreen {
            self.settings.start_fullscreen = sf;
        }
        if let Some(name) = fr_actions.scene {
            self.apply_scene_named(&name, FADE_MANUAL);
        }
        if fr_actions.calibrate {
            self.first_run = None;
            self.settings.onboarded = true;
            if self.calibration.is_none() {
                self.toggle_calibration();
            }
        }
        if fr_actions.done {
            self.first_run = None;
            self.settings.onboarded = true;
        }
    }

    /// Bottom-left one-liners: capture failure, calibration result, look name.
    fn notices(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some((msg, since, persistent)) = &self.capture_notice {
            if *persistent || since.elapsed().as_secs_f32() < NOTICE_SECONDS {
                out.push(msg.clone());
            }
        }
        if let Some((msg, since)) = &self.calibration_result {
            if since.elapsed().as_secs_f32() < NOTICE_SECONDS {
                out.push(msg.clone());
            }
        }
        out
    }

    /// Hide (or show) every UI element. Hiding also closes the panel.
    /// Hide everything (H). Unhiding brings back what was hidden: the panel if
    /// it was open, and the bar and strip for one auto-hide period.
    fn set_zen(&mut self, on: bool) {
        if on == self.zen {
            return;
        }
        self.zen = on;
        if on {
            self.zen_had_panel = self.settings.show_ui;
            self.settings.show_ui = false;
            self.show_shortcuts = false;
            self.calibration_result = Some(("UI hidden · H or Tab shows it again".into(), Instant::now() - Duration::from_secs_f32(NOTICE_SECONDS - 2.5)));
        } else {
            self.settings.show_ui = self.zen_had_panel;
            self.chrome.note_mouse();
        }
    }

    fn toggle_calibration(&mut self) {
        self.calibration = match self.calibration {
            Some(_) => None,
            None => Some(Calibration::new()),
        };
    }

    fn apply_calibration(&mut self) {
        let Some(c) = &self.calibration else { return };
        let view = c.view();
        let Some(offset) = view.offset_ms else { return };
        let before = self.settings.audio_delay_ms;
        self.settings.audio_delay_ms = (before + offset).clamp(0.0, 300.0);
        self.calibration_result = Some((format!("Audio delay {:.0} → {:.0} ms ({} taps, ±{:.0} ms)", before, self.settings.audio_delay_ms, view.matched, view.spread_ms), Instant::now()));
        tracing::info!("calibration applied: delay {:.1} -> {:.1} ms from {} matched taps (spread {:.1} ms)", before, self.settings.audio_delay_ms, view.matched, view.spread_ms);
        self.calibration = None;
    }

    fn key(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) {
        match code {
            // Esc steps outward: sheet → panel → fullscreen → quit.
            KeyCode::Escape => {
                if self.show_shortcuts {
                    self.show_shortcuts = false;
                } else if self.audio_view.open {
                    self.audio_view.open = false;
                } else if self.calibration.is_some() {
                    self.calibration = None;
                } else if self.first_run.is_some() {
                    self.first_run = None;
                    self.settings.onboarded = true;
                } else if self.settings.show_ui && self.panel_state.mod_open {
                    self.panel_state.mod_open = false;
                } else if self.settings.show_ui {
                    self.settings.show_ui = false;
                } else if self.gpu.window.fullscreen().is_some() {
                    self.set_fullscreen(false);
                } else {
                    event_loop.exit();
                }
            }
            KeyCode::F11 => self.toggle_fullscreen(),
            KeyCode::Tab => {
                if self.zen {
                    self.zen_had_panel = true;
                    self.set_zen(false);
                } else {
                    self.settings.show_ui = !self.settings.show_ui;
                }
                self.chrome.note_mouse();
            }
            KeyCode::KeyH => self.set_zen(!self.zen),
            KeyCode::F5 => {
                self.shaders = ShaderSet::load();
                self.reload_shaders();
            }
            KeyCode::Space => match &mut self.calibration {
                Some(c) => c.tap(),
                None => self.next_scene(FADE_MANUAL, false),
            },
            KeyCode::Enter | KeyCode::NumpadEnter => self.apply_calibration(),
            KeyCode::KeyC => self.toggle_calibration(),
            KeyCode::KeyA => self.settings.auto_scenes = !self.settings.auto_scenes,
            KeyCode::KeyN => self.settings.show_now_playing = !self.settings.show_now_playing,
            KeyCode::KeyD => self.audio_view.open = !self.audio_view.open,
            KeyCode::KeyF if self.audio_view.open => self.audio_view.toggle_freeze(&self.history),
            KeyCode::KeyL if self.audio_view.open => self.audio_view.prefs.linear = !self.audio_view.prefs.linear,
            KeyCode::KeyS if self.audio_view.open && self.session_rx.is_none() => {
                // Dev runs keep sessions in the checkout's tmp; the app in its own folder.
                let dir = if crate::factory::embedded_only() { std::env::current_dir().ok().map(|d| d.join("tmp").join("sessions")) } else { crate::factory::root().map(|d| d.join("sessions")) };
                if let Some(dir) = dir {
                    self.audio_view.notice = Some(("Saving the last two minutes...".into(), Instant::now()));
                    self.session_rx = Some(self.engine.save_session(dir, self.history.marks()));
                }
            }
            KeyCode::Slash | KeyCode::F1 => self.show_shortcuts = !self.show_shortcuts,
            KeyCode::Digit1 => self.select_layer(0),
            KeyCode::Digit2 => self.select_layer(1),
            KeyCode::Digit3 => self.select_layer(2),
            KeyCode::Digit4 => self.select_layer(3),
            KeyCode::Digit5 => self.select_layer(4),
            KeyCode::Digit6 => self.select_layer(5),
            KeyCode::Digit7 => self.select_layer(6),
            KeyCode::Digit8 => self.select_layer(7),
            _ => {}
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }
        let (w, h) = std::env::var("AUDIOVIZ_SIZE").ok().and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))).unwrap_or((1280.0, 800.0));
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes()
            .with_title("audioviz")
            .with_inner_size(winit::dpi::PhysicalSize::new(w, h))
            .with_min_inner_size(winit::dpi::LogicalSize::new(640.0, 400.0))
            .with_decorations(false)
            .with_window_icon(window_icon());
        #[cfg(windows)]
        {
            use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
            attrs = attrs.with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round);
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));
        match Running::new(window, self.start_in_tray) {
            Ok(r) => self.state = Some(r),
            Err(e) => {
                tracing::error!("startup failed: {e:#}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(st) = self.state.as_mut() else { return };

        let resp = st.egui_state.on_window_event(&st.gpu.window, &event);
        if matches!(event, WindowEvent::CursorMoved { .. }) {
            st.chrome.note_mouse();
        }
        // Keys go to the app unless egui really has a text field focused. egui-winit
        // reports Tab as consumed unconditionally (focus traversal), so it is not
        // consulted for keys.
        if let WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(code), state: ElementState::Pressed, repeat: false, .. }, .. } = &event {
            // Hotkeys work unless a text field is being edited. (`wants_keyboard_input`
            // is true whenever any widget has focus, e.g. a button that was clicked,
            // which used to swallow H and Tab after any panel interaction.)
            let text_focus = st.egui_ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(&st.egui_ctx, id).is_some());
            if !text_focus {
                if *code == KeyCode::Tab {
                    // Keep Tab from egui's focus traversal: it is the panel toggle.
                    st.egui_state.egui_input_mut().events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::Tab, .. }));
                }
                st.key(*code, event_loop);
            }
            return;
        }
        if resp.consumed && !matches!(event, WindowEvent::RedrawRequested | WindowEvent::Resized(_) | WindowEvent::CloseRequested | WindowEvent::Occluded(_)) {
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Occluded(o) => st.occluded = o,
            WindowEvent::Resized(size) => {
                st.gpu.resize(size.width, size.height);
                let (w, h) = (st.gpu.config.width, st.gpu.config.height);
                st.director.resize(&st.gpu.device, w, h);
                st.post.resize(&st.gpu.device, w, h);
            }
            WindowEvent::RedrawRequested => {
                st.render();
                if st.quit {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(st) = &self.state else { return };
        match st.frame_period() {
            None => {
                event_loop.set_control_flow(ControlFlow::Poll);
                st.gpu.window.request_redraw();
            }
            Some(period) => {
                let next = st.last_frame + period;
                if Instant::now() >= next {
                    st.gpu.window.request_redraw();
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            }
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(st) = self.state.as_mut() {
            st.maybe_save(true);
        }
    }
}

/// What the engine captures for these settings.
fn capture_target(settings: &Settings) -> CaptureTarget {
    match settings.source {
        AudioSourceKind::Player => CaptureTarget::Process(settings.target_process.clone()),
        AudioSourceKind::Microphone => CaptureTarget::Microphone,
    }
}
