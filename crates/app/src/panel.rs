//! The settings panel: a right-docked sheet with an icon rail, one section at
//! a time. Sections: Scenes (compositions), Layers (the stack plus an
//! inspector for one layer: Visual / Colour / Effects tabs, a modifier's page
//! opening in place), Picture (post stack and scene tint), Sync, Display,
//! Meters (developer), About.

use audioviz_analysis::FeatureFrame;
use audioviz_audio::CaptureMode;
use egui::{Align2, Color32, Rect, Sense, pos2, vec2};

use crate::overlays::CalibrationView;
use crate::scene::Scene;
use crate::preset_store::PresetDef;
use crate::scene_store::SceneDef;
use crate::color;
use crate::settings::{AudioBand, AudioSourceKind, Blend, Key, Levelling, Matte, MatteMode, Motion, ChromaSplit, DirectorMode, Edge, EdgeColour, Feedback, Fold, FoldMode, Fractal, FractalMode, Grade, Halftone, HalftoneShape, Lines, Mirror, MirrorSide, Warp, LayerTab, Look, Luminescence, MAX_LAYERS, MAX_MODS, Mask, MaskShape, Modifier, PaletteSel, Polar, PostSettings, Ripple, Section, Settings, Space, TintMode, Glow, Vignette, Colorify};
use crate::theme::{self, ACCENT, BAR_H, ERROR, HAIRLINE, PANEL_W, RAIL_W, TEXT, TEXT_2, TEXT_3, WARN as WARN_C};
use crate::widgets::{self, dropdown, dropdown_help, dropdown_marked, ghost_button, group, group_help, hint, icon_choice, inspector_header, motion_icon, section_header, segmented, slider_def, slider_row, small_caps, small_caps_help, toggle_row};

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub hz: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate(String),
    Available {
        tag: String,
        url: String,
    },
    Failed(String),
}

/// Casting flow, as the panel sees it.
#[derive(Clone, Debug, PartialEq)]
pub enum CastView {
    /// The Windows cast panel was opened; waiting for a new display.
    Waiting { secs: u32 },
    /// A display appeared after casting began: its monitor index.
    Found { monitor: usize },
    /// Opening the cast panel failed.
    Failed(String),
}

/// Measured cost of the frame, for the Performance section and the inline readouts.
#[derive(Default, Clone)]
pub struct GpuView {
    /// GPU timestamps work on this adapter.
    pub timing: bool,
    pub frame_ms: f32,
    pub cpu_ms: f32,
    /// Prepare, scene, panel, submit.
    pub cpu_phase: [f32; 4],
    pub parts: std::collections::BTreeMap<crate::gpu_timer::Part, f32>,
    /// Utilization from the Windows GPU counters.
    pub usage: Option<crate::platform::Usage>,
    /// The render size, pixels.
    pub size: (u32, u32),
}

impl GpuView {
    fn part(&self, p: crate::gpu_timer::Part) -> Option<f32> {
        self.parts.get(&p).copied()
    }

    fn layer(&self, slot: usize) -> f32 {
        use crate::gpu_timer::Part;
        let s = slot as u8;
        self.parts.iter().filter(|(p, _)| matches!(p, Part::Visual(k) | Part::Effect(k, _) | Part::Blend(k) if *k == s)).map(|(_, v)| v).sum()
    }
}

/// "0.42 ms", or "<0.01 ms".
fn ms(v: f32) -> String {
    if v < 0.01 { "<0.01 ms".into() } else { format!("{v:.2} ms") }
}

pub struct Stats {
    pub fps: f32,
    pub gpu: GpuView,
    pub points_per_sec: f32,
    pub capture: CaptureMode,
    pub shader_error: Option<String>,
    pub sample_rate: u32,
    pub monitors: Vec<MonitorInfo>,
    pub fullscreen: bool,
    pub settings_path: String,
    pub fading: bool,
    pub last_cue: &'static str,
    pub calibration: Option<CalibrationView>,
    pub scenes: Vec<SceneDef>,
    pub presets: Vec<PresetDef>,
    pub update: UpdateStatus,
    pub diagnostics: String,
    pub on_battery: Option<bool>,
    pub cast: Option<CastView>,
}

#[derive(Default)]
pub struct Actions {
    pub toggle_fullscreen: bool,
    pub select_layer: Option<usize>,
    /// Drag-reorder: move layer `.0` to position `.1`.
    pub move_layer: Option<(usize, usize)>,
    /// A new layer under the others (ADR-0008: up to `MAX_LAYERS`).
    pub add_layer: bool,
    pub remove_layer: Option<usize>,
    /// (layer, from, to): a modifier was dragged within its chain.
    pub move_modifier: Option<(usize, usize, usize)>,
    /// (layer, index): a modifier was removed.
    pub remove_modifier: Option<(usize, usize)>,
    pub apply_scene: Option<String>,
    pub save_scene: Option<String>,
    /// (layer, preset name) to apply; (layer, name) to save the layer's visual parameters as.
    pub apply_preset: Option<(usize, String)>,
    pub save_preset: Option<(usize, String)>,
    pub restore_presets: Option<String>,
    pub restore_scenes: bool,
    pub delete_scene: Option<String>,
    /// (old, new) name of a saved scene.
    pub rename_scene: Option<(String, String)>,
    /// Save a copy of this scene under a free name.
    pub duplicate_scene: Option<String>,
    /// Write this one factory scene back.
    pub restore_scene: Option<String>,
    pub calibrate_toggle: bool,
    pub calibrate_apply: bool,
    /// Open or close the director view (D).
    pub audio_view_toggle: bool,
    pub open_url: Option<String>,
    pub open_scenes_folder: bool,
    /// Authoring: open the visuals folder, make a new visual from the
    /// starter on (layer, name), write the factory visuals back.
    pub open_visuals_folder: bool,
    pub new_visual: Option<(usize, String)>,
    pub restore_visuals: bool,
    pub check_updates: bool,
    pub copy_diagnostics: bool,
    pub launch_spotify: bool,
    pub set_target: Option<String>,
    pub set_source: Option<AudioSourceKind>,
    pub show_shortcuts: bool,
    pub rerun_first_run: bool,
    pub hide_ui: bool,
    /// Open the Windows cast panel and watch for a new display.
    pub cast: bool,
    pub cast_cancel: bool,
    /// Go fullscreen on this monitor (the TV that just appeared).
    pub fullscreen_on: Option<usize>,
}

/// Scratch UI state that is not a setting.
#[derive(Default)]
pub struct PanelState {
    pub scene_name: String,
    /// Scenes section: the Save as field is open; a scene whose row is
    /// being renamed (and the new name); a delete waiting for its confirm.
    pub save_as: bool,
    pub renaming: Option<(String, String)>,
    pub confirm_delete: Option<String>,
    pub preset_name: String,
    /// The preset name field is open (Save current as… was picked).
    pub preset_saving: bool,
    pub visual_name: String,
    /// Which modifier of the edited layer shows its controls, and whether
    /// its page is open in place of the layer tabs.
    pub editing_mod: usize,
    pub mod_open: bool,
    pub mod_layer: usize,
    pub target_edit: String,
    pub target_editing: bool,
}

pub fn draw(ctx: &egui::Context, settings: &mut Settings, state: &mut PanelState, f: &FeatureFrame, stats: &Stats, layers: &mut [Box<dyn Scene>], t: f32) -> Actions {
    let mut a = Actions::default();
    if t <= 0.001 {
        return a;
    }
    let screen = ctx.content_rect();
    let x = screen.max.x - PANEL_W * t;
    // The panel slides in at full width (clipped at the screen edge) rather
    // than growing: widgets never see a width below what they need.
    let rect = Rect::from_min_max(pos2(x, screen.min.y + BAR_H), pos2(x + PANEL_W, screen.max.y));

    egui::Area::new(egui::Id::unique("panel")).fixed_pos(rect.min).order(egui::Order::Middle).show(ctx, |ui| {
        ui.set_min_size(rect.size());
        ui.set_clip_rect(rect.intersect(screen));
        let p = ui.painter().clone();
        p.rect_filled(rect, 0.0, theme::panel_fill());
        p.vline(rect.min.x + 0.5, rect.y_range(), egui::Stroke::new(1.0, HAIRLINE));
        p.vline(rect.min.x + RAIL_W + 0.5, rect.y_range(), egui::Stroke::new(1.0, HAIRLINE));
        ui.interact(rect, egui::Id::unique("panel-bg"), Sense::click_and_drag());

        // Rail.
        let mut y = rect.min.y + 28.0;
        for s in Section::ALL {
            if s == Section::Meters && !settings.developer {
                continue;
            }
            let r = Rect::from_center_size(pos2(rect.min.x + RAIL_W * 0.5, y), vec2(RAIL_W, 36.0));
            let resp = ui.interact(r, egui::Id::unique(("rail", s.name())), Sense::click()).on_hover_text(s.name());
            let active = settings.section == s;
            let color = if active { ACCENT } else if resp.hovered() { TEXT_2 } else { TEXT_3 };
            if active {
                p.rect_filled(Rect::from_min_size(pos2(rect.min.x, y - 12.0), vec2(2.0, 24.0)), 0.0, ACCENT);
            }
            widgets::rail_icon(&p, r.center(), s, color);
            if resp.clicked() {
                settings.section = s;
            }
            y += 40.0;
        }

        // Content.
        let content = Rect::from_min_max(pos2(rect.min.x + RAIL_W + 20.0, rect.min.y + 20.0), pos2(rect.max.x - 20.0, rect.max.y - 48.0));
        let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        widgets::groups_load(&settings.ui_open);
        if settings.section == Section::Layers {
            // The stack and the inspector header stay put; only the tab body scrolls.
            cui.set_width(content.width() - 8.0);
            layers_section(&mut cui, settings, state, stats, layers, &mut a);
        } else {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut cui, |ui| {
                ui.set_width(content.width() - 8.0);
                match settings.section {
                    Section::Scenes => scenes_section(ui, settings, state, stats, &mut a),
                    Section::Layers => {}
                    Section::Picture => picture_section(ui, settings),
                    Section::Sync => sync_section(ui, settings, state, stats, &mut a),
                    Section::Display => display_section(ui, settings, stats, &mut a),
                    Section::Performance => performance_section(ui, settings, stats),
                    Section::Meters => meters_section(ui, f, stats),
                    Section::About => about_section(ui, stats, &mut a),
                }
            });
        }
        widgets::groups_store(&mut settings.ui_open);

        // Footer.
        let fy = rect.max.y - 44.0;
        p.hline((rect.min.x + RAIL_W + 20.0)..=(rect.max.x - 20.0), fy, egui::Stroke::new(1.0, HAIRLINE));
        p.text(pos2(rect.min.x + RAIL_W + 20.0, fy + 14.0), Align2::LEFT_CENTER, "H Hide all   N Now playing   ? Keys", theme::mono(10.5), TEXT_3);
        p.text(pos2(rect.min.x + RAIL_W + 20.0, fy + 30.0), Align2::LEFT_CENTER, "1-8 Layer   Space Scene", theme::mono(10.5), TEXT_3);
        p.text(pos2(rect.max.x - 20.0, fy + 30.0), Align2::RIGHT_CENTER, crate::VERSION, theme::mono(10.0), TEXT_3);
        let sc = ui.interact(Rect::from_min_size(pos2(rect.min.x + RAIL_W + 20.0, fy + 6.0), vec2(220.0, 16.0)), egui::Id::unique("footer-shortcuts"), Sense::click());
        if sc.clicked() {
            a.show_shortcuts = true;
        }
    });
    a
}

/// A scene row: marker dot, name, full width; the current scene is accented.
fn scenes_section(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, a: &mut Actions) {
    if section_header(ui, "Scenes", None, Some("Hide UI (H)")) {
        a.hide_ui = true;
    }
    now_showing(ui, settings, state, stats, a);
    ui.add_space(10.0);
    small_caps_help(ui, "Director (A)", "Auto changes scene on a track change, a drop, a long quiet passage, or after six minutes, choosing among the ticked scenes below. Space goes to the next scene by hand.");
    if let Some(i) = segmented(ui, &["Manual", "Auto"], settings.auto_scenes as usize) {
        settings.auto_scenes = i == 1;
    }
    let last = if stats.fading { format!("{} · fading", stats.last_cue) } else { stats.last_cue.to_string() };
    if settings.auto_scenes {
        hint(ui, &format!("Last change: {last}."));
    }
    ui.add_space(8.0);
    // Yours first, then the shipped ones.
    let mut order: Vec<&SceneDef> = stats.scenes.iter().filter(|s| !s.factory).collect();
    order.extend(stats.scenes.iter().filter(|s| s.factory));
    small_caps(ui, "All scenes");
    for def in order {
        scene_list_row(ui, settings, state, def, a);
    }
    hint(ui, "Tick a scene to keep it in Auto's rotation. The dots at the end of a row duplicate, rename or delete it.");
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ghost_button(ui, "Open scenes folder", false).on_hover_text("Each scene is a JSON file: copy one to share it, drop one in to add it").clicked() {
            a.open_scenes_folder = true;
        }
        if stats.scenes.iter().any(|s| s.edited) && ghost_button(ui, "Restore factory", false).on_hover_text("Write the shipped scenes back over the ones you changed; your own scenes are kept").clicked() {
            a.restore_scenes = true;
        }
    });
}

/// The visuals of a scene's enabled layers, top first ("Crystal · Wheel").
fn scene_visuals(s: &Settings) -> String {
    let names: Vec<&str> = s.layers.iter().take(MAX_LAYERS).filter(|l| l.enabled && l.opacity > 0.0).map(|l| crate::visuals::short(&l.visual)).collect();
    if names.is_empty() { "Nothing on".into() } else { names.join(" · ") }
}

/// The card at the top: the scene that is showing, its layers, whether it
/// has changed since it was loaded, and saving.
fn now_showing(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, a: &mut Actions) {
    let saved = stats.scenes.iter().find(|s| s.name == settings.scene_name);
    let changed = saved.is_some_and(|d| crate::scene_store::changed(settings, &d.settings));
    egui::Frame::new().fill(theme::with_alpha(TEXT, 8)).stroke(egui::Stroke::new(1.0, HAIRLINE)).corner_radius(6.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        small_caps(ui, "Now showing");
        ui.horizontal(|ui| {
            let name = if settings.scene_name.is_empty() { "Unsaved scene" } else { settings.scene_name.as_str() };
            ui.label(egui::RichText::new(name).font(theme::bold(15.0)).color(TEXT));
            if changed || saved.is_none() {
                ui.label(egui::RichText::new(if saved.is_none() { "not saved" } else { "• changed" }).size(11.5).color(WARN_C));
            }
        });
        // One chip per layer that is on, in its hue (wrapping, so eight never
        // widen the panel); a dash when none is.
        ui.horizontal_wrapped(|ui| {
            let on: Vec<usize> = (0..settings.layer_count()).filter(|&i| { let l = settings.layer(i); l.enabled && l.opacity > 0.0 }).collect();
            if on.is_empty() {
                ui.label(egui::RichText::new("—").size(11.5).color(TEXT_3));
            }
            for i in on {
                let l = settings.layer(i);
                let g = ui.painter().layout_no_wrap(crate::visuals::short(&l.visual).to_string(), theme::sans(11.5), TEXT);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 10.0, 18.0), Sense::hover());
                ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(0.0, 2.0), vec2(3.0, 14.0)), 1.0, theme::layer_hue(i));
                ui.painter().galley(pos2(r.min.x + 7.0, r.center().y - g.size().y * 0.5), g, TEXT);
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let factory = saved.is_some_and(|d| d.factory);
            if let Some(d) = saved.filter(|_| changed) {
                let r = ghost_button(ui, "Save", true).on_hover_text(if factory { "Saves your copy of this shipped scene; Restore brings the shipped one back" } else { "Save the changes into this scene" });
                if r.clicked() {
                    a.save_scene = Some(d.name.clone());
                }
            }
            if ghost_button(ui, "Save as…", saved.is_none()).clicked() {
                state.save_as = !state.save_as;
                if state.save_as && state.scene_name.is_empty() && !settings.scene_name.is_empty() {
                    let taken: Vec<&str> = stats.scenes.iter().map(|s| s.name.as_str()).collect();
                    state.scene_name = crate::scene_store::copy_name(&settings.scene_name, &taken);
                }
            }
            if changed && ghost_button(ui, "Revert", false).on_hover_text("Go back to the scene as it was saved").clicked() {
                a.apply_scene = Some(settings.scene_name.clone());
            }
        });
        if state.save_as {
            ui.horizontal(|ui| {
                ui.set_max_width(ui.available_width());
                let w = (ui.available_width() - 64.0).max(60.0);
                let r = ui.add(egui::TextEdit::singleline(&mut state.scene_name).desired_width(w).hint_text("Name"));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ghost_button(ui, "Save", true).clicked() || enter) && !state.scene_name.trim().is_empty() {
                    a.save_scene = Some(state.scene_name.trim().to_string());
                    state.save_as = false;
                }
            });
            if stats.scenes.iter().any(|s| s.name.eq_ignore_ascii_case(state.scene_name.trim())) {
                hint(ui, "A scene with that name exists; saving replaces it.");
            }
        }
    });
}

/// One row of the scene list: Auto tick, name (a dot when edited), its
/// visuals, and a ⋯ menu. Rename and delete happen in the row.
fn scene_list_row(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, def: &SceneDef, a: &mut Actions) {
    let active = settings.scene_name == def.name;
    // Renaming: the row becomes a text field.
    if let Some((old, new)) = &mut state.renaming {
        if *old == def.name {
            let mut done = None;
            ui.horizontal(|ui| {
                ui.set_max_width(ui.available_width());
                let w = (ui.available_width() - 120.0).max(60.0);
                let r = ui.add(egui::TextEdit::singleline(new).desired_width(w));
                r.request_focus();
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ghost_button(ui, "Rename", true).clicked() || enter {
                    done = Some(true);
                }
                if ghost_button(ui, "Cancel", false).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    done = Some(false);
                }
            });
            match done {
                Some(true) if !new.trim().is_empty() => {
                    a.rename_scene = Some((old.clone(), new.trim().to_string()));
                    state.renaming = None;
                }
                Some(_) => state.renaming = None,
                None => {}
            }
            return;
        }
    }
    if state.confirm_delete.as_deref() == Some(def.name.as_str()) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Delete '{}'?", def.name)).size(12.0).color(WARN_C));
            if ghost_button(ui, "Delete", false).clicked() {
                a.delete_scene = Some(def.name.clone());
                state.confirm_delete = None;
            }
            if ghost_button(ui, "Keep", false).clicked() {
                state.confirm_delete = None;
            }
        });
        return;
    }
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if active || hovered {
        p.rect_filled(rect, 4.0, theme::with_alpha(ACCENT, if active { 26 } else { 12 }));
    }
    // Auto tick.
    let in_auto = !settings.auto_skip.iter().any(|s| *s == def.name);
    let tick = Rect::from_center_size(pos2(rect.min.x + 12.0, rect.center().y), vec2(12.0, 12.0));
    let tick_resp = ui.interact(tick.expand(4.0), ui.scope_id().with(("auto", &def.name)), Sense::click());
    let p = ui.painter();
    p.rect_stroke(tick, 2.0, egui::Stroke::new(1.0, if tick_resp.hovered() { TEXT } else { TEXT_3 }), egui::StrokeKind::Inside);
    if in_auto {
        p.rect_filled(tick.shrink(3.0), 1.0, if settings.auto_scenes { ACCENT } else { TEXT_2 });
    }
    if tick_resp.clicked() {
        if in_auto {
            settings.auto_skip.push(def.name.clone());
        } else {
            settings.auto_skip.retain(|s| *s != def.name);
        }
    }
    let tick_resp = tick_resp.on_hover_text(if in_auto { "In Auto's rotation: click to leave it out" } else { "Left out of Auto: click to add it" });
    // Name, an edited dot, and the visuals, dimmer, cut to the room left.
    let name_col = if active { ACCENT } else if hovered { TEXT } else { TEXT_2 };
    let p = ui.painter();
    let nr = p.text(pos2(rect.min.x + 26.0, rect.center().y), Align2::LEFT_CENTER, &def.name, if active { theme::bold(12.5) } else { theme::sans(12.5) }, name_col);
    let mut x = nr.max.x + 6.0;
    if def.edited {
        p.circle_filled(pos2(x + 2.0, rect.center().y), 2.5, WARN_C);
        x += 10.0;
    }
    let menu_w = 24.0;
    let room = rect.max.x - menu_w - x - 4.0;
    if room > 30.0 {
        let mut job = egui::text::LayoutJob::single_section(scene_visuals(&def.settings), egui::TextFormat { font_id: theme::sans(11.0), color: TEXT_3, ..Default::default() });
        job.wrap = egui::text::TextWrapping { max_width: room, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(pos2(x + 4.0, rect.center().y - g.size().y * 0.5), g, TEXT_3);
    }
    // The menu: three painted dots (the bundled font has no ellipsis glyph).
    let mrect = Rect::from_min_size(pos2(rect.max.x - menu_w, rect.min.y), vec2(menu_w, rect.height()));
    let mresp = ui.interact(mrect, ui.scope_id().with(("scene menu", &def.name)), Sense::click());
    for k in 0..3 {
        ui.painter().circle_filled(pos2(mrect.center().x + (k as f32 - 1.0) * 4.5, rect.center().y), 1.5, if mresp.hovered() { TEXT } else { TEXT_3 });
    }
    let menu_open = mresp.clicked();
    egui::Popup::menu(&mresp).show(|ui| {
        ui.set_min_width(170.0);
        if ui.button("Duplicate").clicked() {
            a.duplicate_scene = Some(def.name.clone());
        }
        if !def.factory {
            if ui.button("Rename").clicked() {
                state.renaming = Some((def.name.clone(), def.name.clone()));
            }
            if ui.button("Delete…").clicked() {
                state.confirm_delete = Some(def.name.clone());
            }
        } else if def.edited && ui.button("Restore the shipped version").clicked() {
            a.restore_scene = Some(def.name.clone());
        }
    });
    let mresp = mresp.on_hover_text("Duplicate, rename or delete");
    if resp.clicked() && !tick_resp.clicked() && !menu_open && !mresp.clicked() {
        a.apply_scene = Some(def.name.clone());
    }
    resp.on_hover_text(scene_visuals(&def.settings)).on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// Payload type for dragging a modifier row (distinct from the layer rows).
#[derive(Clone, Copy)]
struct ModDrag(usize);

fn mini_switch(ui: &mut egui::Ui, on: &mut bool) {
    let (sw, resp) = ui.allocate_exact_size(vec2(24.0, 14.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, theme::ANIM_S);
    ui.painter().rect_filled(sw, 7.0, widgets::lerp_color(HAIRLINE, ACCENT, t));
    ui.painter().circle_filled(pos2(sw.min.x + 7.0 + 10.0 * t, sw.center().y), 5.0, widgets::lerp_color(TEXT_2, theme::BG, t));
}

/// A small triangle button; returns true when clicked. Dimmed when `enabled` is false.
fn arrow_button(ui: &mut egui::Ui, up: bool, enabled: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(16.0, 16.0), if enabled { Sense::click() } else { Sense::hover() });
    let c = if !enabled { theme::with_alpha(TEXT_3, 90) } else if resp.hovered() { TEXT } else { TEXT_3 };
    let cx = r.center().x;
    let (y0, y1) = if up { (r.max.y - 5.0, r.min.y + 5.0) } else { (r.min.y + 5.0, r.max.y - 5.0) };
    ui.painter().add(egui::Shape::convex_polygon(vec![pos2(cx - 4.0, y0), pos2(cx + 4.0, y0), pos2(cx, y1)], c, egui::Stroke::NONE));
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// Drop target over a whole item (its row plus anything drawn under it, the
/// full content width): draws the insertion line and returns the dragged
/// payload when the pointer is released over it.
fn drop_zone<T: Clone + Send + Sync + 'static>(ui: &mut egui::Ui, top: f32, bottom: f32) -> Option<T> {
    let x = ui.max_rect().x_range();
    let rect = Rect::from_x_y_ranges(x, top..=bottom);
    let hover = ui.ctx().pointer_hover_pos().is_some_and(|p| rect.contains(p));
    if !hover {
        return None;
    }
    ui.painter().rect_filled(rect, 4.0, theme::with_alpha(ACCENT, 18));
    ui.painter().hline(x, top - 1.0, egui::Stroke::new(2.0, ACCENT));
    if ui.input(|i| i.pointer.any_released()) {
        return egui::DragAndDrop::take_payload::<T>(ui.ctx()).map(|a| (*a).clone());
    }
    None
}

fn drag_handle(ui: &mut egui::Ui, id: egui::Id, payload: ModDrag) {
    ui.dnd_drag_source(id, payload, |ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(14.0, 16.0), Sense::hover());
        let c = if resp.hovered() || resp.dragged() { TEXT } else { TEXT_3 };
        for k in 0..3 {
            let y = r.min.y + 4.0 + 4.0 * k as f32;
            ui.painter().line_segment([pos2(r.min.x + 2.0, y), pos2(r.max.x - 2.0, y)], egui::Stroke::new(1.0, c));
        }
        resp.on_hover_cursor(egui::CursorIcon::Grab);
    });
}

/// Paint a palette as a horizontal strip.
fn palette_strip(ui: &mut egui::Ui, stops: &[color::Stop], cyclic: bool, height: f32) {
    let table = color::bake(stops, cyclic);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let n = table.len() as f32;
    for (i, e) in table.iter().enumerate() {
        let x0 = rect.min.x + rect.width() * i as f32 / n;
        let x1 = rect.min.x + rect.width() * (i as f32 + 1.0) / n;
        let c = Color32::from_rgb((e[0].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8, (e[1].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8, (e[2].clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8);
        ui.painter().rect_filled(Rect::from_min_max(pos2(x0, rect.min.y), pos2(x1 + 0.5, rect.max.y)), 0.0, c);
    }
    ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, HAIRLINE), egui::StrokeKind::Outside);
}

fn palette_section(ui: &mut egui::Ui, settings: &mut Settings, editing: usize) {
    let l = settings.layer_mut(editing);
    let ps = &mut l.palette;
    if !ps.active() {
        hint(ui, "No palette: pick one above.");
        return;
    }
    let stops = ps.stops();
    palette_strip(ui, &stops, ps.cyclic, 14.0);
    ui.add_space(6.0);
    let d = PaletteSel::default();
    slider_def(ui, "Amount", &mut ps.amount, Some(d.amount), 0.0..=1.0, |v| format!("{v:.2}"), false);
    slider_def(ui, "Cycle", &mut ps.cycle, Some(d.cycle), -1.0..=1.0, |v| format!("{v:.2} /s"), false).on_hover_text("Moves the colours along the palette, faster with the energy, a step on each beat.");
    slider_def(ui, "Reacts", &mut ps.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
    toggle_row(ui, "Wrap around (seamless cycling)", &mut ps.cyclic);
    if ps.name == "custom" {
        let n = ps.custom.len();
        group(ui, "palette.stops", "Custom stops", true, n, |ui| {
            let mut remove: Option<usize> = None;
            for (i, st) in ps.custom.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.color_edit_button_rgb(&mut st.rgb);
                    ui.spacing_mut().slider_width = ui.available_width() - 28.0;
                    ui.add(egui::Slider::new(&mut st.t, 0.0..=1.0).show_value(false));
                    if n > 2 && ui.add(egui::Button::new(egui::RichText::new("×").color(TEXT_3)).frame(false)).clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                ps.custom.remove(i);
            }
            ui.horizontal_wrapped(|ui| {
                if n < 8 && ui.add(egui::Button::new(egui::RichText::new("Add stop").size(11.0)).frame(false)).clicked() {
                    let t = ps.custom.iter().map(|s| s.t).fold(0.0f32, f32::max);
                    ps.custom.push(color::Stop { t: (t + 0.2).min(1.0), rgb: [1.0, 1.0, 1.0] });
                }
                let names: Vec<String> = color::PRESETS.iter().map(|p| widgets::title(p.name)).collect();
                let names_ref: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
                if let Some(i) = dropdown(ui, "Start from", &names_ref, None) {
                    ps.custom = color::PRESETS[i].stops.to_vec();
                }
            });
        });
    }
}

fn effects_tab(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, editing: usize, a: &mut Actions) {
    if settings.space == Space::Shared && crate::shader_visual::can_join_space(&settings.layer(editing).visual) {
        hint(ui, "This layer is in the shared space, which is one picture: its effects are kept but not drawn. Effects work on flat layers.");
        ui.add_space(4.0);
    }
    let l = settings.layer_mut(editing);
    let n = l.modifiers.len();
    if n == 0 {
        hint(ui, "Effects are passes over this layer's picture, run in order.");
        ui.add_space(4.0);
    }
    let dragging = egui::DragAndDrop::has_payload_of_type::<ModDrag>(ui.ctx());
    let mut remove: Option<usize> = None;
    let mut moved: Option<(usize, usize)> = None;
    for j in 0..n {
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            drag_handle(ui, ui.scope_id().with(("mod drag", editing, j)), ModDrag(j));
            let m = &mut l.modifiers[j];
            mini_switch(ui, m.enabled_mut());
            let label = egui::RichText::new(m.name()).color(if m.enabled() { TEXT } else { TEXT_2 });
            if ui.add(egui::Button::new(label).frame(false)).on_hover_text(format!("{} Click to open its controls.", m.summary())).clicked() {
                state.editing_mod = j;
                state.mod_open = true;
            }
            if m.pinned() && l.director.mode != DirectorMode::Manual {
                ui.label(egui::RichText::new("always").size(10.0).color(TEXT_3));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new("×").color(TEXT_3)).frame(false)).on_hover_text("Remove").clicked() {
                    remove = Some(j);
                }
                if arrow_button(ui, false, j + 1 < n) {
                    moved = Some((j, j + 1));
                }
                if arrow_button(ui, true, j > 0) {
                    moved = Some((j, j - 1));
                }
                if ui.add(egui::Button::new(egui::RichText::new("›").color(TEXT_2)).frame(false)).clicked() {
                    state.editing_mod = j;
                    state.mod_open = true;
                }
                let t = stats.gpu.part(crate::gpu_timer::Part::Effect(editing as u8, j as u8));
                let text = t.map_or(String::new(), |t| if t < 0.01 { "<.01".into() } else { format!("{t:.2}") });
                ui.add_sized(vec2(34.0, 18.0), egui::Label::new(egui::RichText::new(text).font(theme::mono(10.0)).color(TEXT_3))).on_hover_text("GPU milliseconds this effect takes each frame (blank while it rests). The Performance section has the whole scene.");
            });
        });
        if dragging {
            let bottom = ui.cursor().top();
            if let Some(from) = drop_zone::<ModDrag>(ui, top, bottom) {
                if from.0 != j {
                    moved = Some((from.0, j));
                }
            }
        }
    }
    if let Some((from, to)) = moved {
        let m = l.modifiers.remove(from);
        l.modifiers.insert(to, m);
        state.editing_mod = to;
        a.move_modifier = Some((editing, from, to));
    }
    if let Some(j) = remove {
        l.modifiers.remove(j);
        a.remove_modifier = Some((editing, j));
    }
    if l.modifiers.len() < MAX_MODS {
        ui.add_space(6.0);
        if let Some(i) = effect_picker(ui) {
            l.modifiers.push((Modifier::KINDS[i].1)());
            state.editing_mod = l.modifiers.len() - 1;
            state.mod_open = true;
        }
    } else {
        hint(ui, "Eight modifiers is the most a layer runs.");
    }
    if n > 0 {
        ui.add_space(8.0);
        let d = &mut l.director;
        let dd = crate::settings::EffectsDirector::default();
        group_help(ui, "layer.director", "Effects director", Some("Auto picks which effects are live every few beats and fades the rest; Always on effects stay out of its pool."), true, 5, |ui| {
            if let Some(i) = segmented(ui, &["Manual", "Auto"], (d.mode == DirectorMode::Auto) as usize) {
                d.mode = if i == 1 { DirectorMode::Auto } else { DirectorMode::Manual };
            }
            if d.mode == DirectorMode::Auto {
                slider_def(ui, "Roll every", &mut d.every, Some(dd.every), 1..=32, |v| if v < 1.5 { "1 beat".into() } else { format!("{v:.0} beats") }, false);
                slider_def(ui, "Live at once", &mut d.live, Some(dd.live), 1..=MAX_MODS as u32, |v| format!("{v:.0}"), false);
                slider_def(ui, "Sits out", &mut d.rest, Some(dd.rest), 0.0..=1.0, |v| format!("{:.0}%", v * 100.0), false);
                slider_def(ui, "Fade", &mut d.fade_s, Some(dd.fade_s), 0.05..=4.0, |v| format!("{v:.2} s"), true);
            }
        });
    }
}

/// Which effect a linkable slider belongs to (see `links::fx_owner`).
#[derive(Clone, Copy)]
struct FxAt {
    owner: u64,
}

/// An effect's slider that can follow the music, as a visual's sliders do:
/// the link button on its rail, and while linked the live value, its range
/// marked, and the link's editor under it. `id` is the field's name (what
/// the link stores).
#[allow(clippy::too_many_arguments)]
fn fx_slider(ui: &mut egui::Ui, at: FxAt, links: &mut crate::links::FxLinks, id: &str, label: &str, value: &mut f32, default: Option<f32>, range: std::ops::RangeInclusive<f32>, fmt: impl Fn(f64) -> String, log: bool) {
    let mut all = links.get();
    let was = all.iter().any(|l| l.param == id);
    let mut linked = was;
    let follows = all.iter().find(|l| l.param == id).map(|l| (l.low as f64, l.high as f64));
    let mut x = if was { crate::links::fx_live(at.owner, id).unwrap_or(*value) } else { *value };
    let (lo, hi) = (*range.start(), *range.end());
    let r = crate::widgets::slider_link(ui, label, &mut x, default, range, &mut linked, follows, fmt, log);
    if was {
        r.on_hover_text("Following the music: set its range with At nothing and At full below");
    } else {
        *value = x;
    }
    if linked && !was {
        if all.len() < crate::links::FX_LINKS {
            // A new link moves the value from where it is up to its top.
            all.push(crate::links::Link::new(id, *value, if (hi - *value).abs() > 1e-6 { hi } else { lo }));
        }
    } else if !linked && was {
        all.retain(|l| l.param != id);
        crate::links::fx_forget(at.owner, id);
    }
    if let Some(l) = all.iter_mut().find(|l| l.param == id) {
        let mut test = crate::links::fx_test(at.owner, id).unwrap_or(-1.0);
        crate::shader_visual::link_editor(ui, label, l, (lo, hi), &mut test);
        crate::links::fx_set_test(at.owner, id, test);
        crate::links::focus(at.owner, l, label);
    }
    links.set(&all);
}

/// One modifier's controls, opened in place of the layer tabs.
fn modifier_page(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, editing: usize, a: &mut Actions) {
    let l = settings.layer_mut(editing);
    let j = state.editing_mod;
    let Some(m) = l.modifiers.get_mut(j) else {
        state.mod_open = false;
        return;
    };
    toggle_row(ui, "On", m.enabled_mut());
    let at = FxAt { owner: crate::links::fx_owner(editing, j) };
    {
        let (mix, links) = m.mix_and_links_mut();
        fx_slider(ui, at, links, "mix", "Mix", mix, Some(1.0), 0.0..=1.0, |v| format!("{:.0}%", v * 100.0), false);
    }
    modifier_band(ui, m.band_mut());
    toggle_row(ui, "Always on", m.pinned_mut()).on_hover_text("Kept out of the effects director's pool");
    ui.add_space(4.0);
    modifier_controls(ui, m, at);
    ui.add_space(10.0);
    let (mut do_reset, mut do_remove) = (false, false);
    ui.horizontal(|ui| {
        do_reset = ghost_button(ui, "Reset", false).clicked();
        do_remove = ghost_button(ui, "Remove", false).clicked();
        if ghost_button(ui, "‹ Back to effects", false).clicked() {
            state.mod_open = false;
        }
    });
    if do_reset {
        m.reset();
    }
    if do_remove {
        l.modifiers.remove(j);
        a.remove_modifier = Some((editing, j));
        state.mod_open = false;
    }
}

/// Which part of the music a modifier follows: the layer's own band (the
/// default), the full mix, a preset band or a custom range.
fn modifier_band(ui: &mut egui::Ui, band: &mut Option<AudioBand>) {
    let mut items: Vec<&str> = vec!["This layer's band", "Full mix"];
    items.extend(AudioBand::PRESETS.iter().map(|(n, _, _)| *n));
    items.push("Custom range");
    let custom = items.len() - 1;
    let sel = match band {
        None => 0,
        Some(b) if !b.enabled => 1,
        Some(b) => AudioBand::PRESETS.iter().position(|(_, lo, hi)| (b.lo_hz - lo).abs() < 1.0 && (b.hi_hz - hi).abs() < 1.0).map(|p| p + 2).unwrap_or(custom),
    };
    let first = 2;
    if let Some(i) = dropdown_help(ui, "Reacts to", &items, Some(sel), |i| if i >= first && i < first + AudioBand::PRESETS.len() { let (_, lo, hi) = AudioBand::PRESETS[i - first]; Some(format!("{lo:.0} to {hi:.0} Hz")) } else { None }) {
        if i == 0 {
            *band = None;
        } else if i == 1 {
            *band = Some(AudioBand { enabled: false, ..band.unwrap_or_default() });
        } else if i == custom {
            *band = Some(AudioBand { enabled: true, ..band.unwrap_or_default() });
        } else {
            let (_, lo, hi) = AudioBand::PRESETS[i - 2];
            *band = Some(AudioBand { enabled: true, lo_hz: lo, hi_hz: hi });
        }
    }
    if let Some(b) = band {
        if b.enabled && sel == custom {
            slider_row(ui, "Low cut", &mut b.lo_hz, 20.0..=16000.0, |v| format!("{v:.0} Hz"), true);
            slider_row(ui, "High cut", &mut b.hi_hz, 20.0..=16000.0, |v| format!("{v:.0} Hz"), true);
            if b.hi_hz < b.lo_hz * 1.2 {
                b.hi_hz = b.lo_hz * 1.2;
            }
        }
    }
}

/// The Add effect picker's groups, by what an effect does.
const FX_GROUPS: [(&str, &[&str]); 3] = [
    ("Shape", &["Kaleidoscope", "Mirror", "Fractal", "Polar", "Warp", "Ripple", "Mask"]),
    ("Colour", &["Palette", "Colorify", "Halftone", "Edge", "Chroma split"]),
    ("Light and time", &["Glow", "Luminescence", "Feedback", "Scanlines", "Vignette"]),
];

/// A full-width "Add effect" button opening every effect at once, grouped
/// and in two columns, each with its summary on hover. Returns the index
/// into `Modifier::KINDS` of the one picked.
fn effect_picker(ui: &mut egui::Ui) -> Option<usize> {
    let resp = ui.add_sized(egui::vec2(ui.available_width(), 28.0), egui::Button::new(egui::RichText::new("+  Add effect").color(TEXT)));
    // Dev: AUDIOVIZ_OPEN_MENU="Add effect" holds it open for screenshots.
    if std::env::var("AUDIOVIZ_OPEN_MENU").is_ok_and(|v| v.eq_ignore_ascii_case("add effect")) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&resp));
    }
    let mut picked = None;
    let w = resp.rect.width();
    egui::Popup::menu(&resp).width(w).show(|ui| {
        ui.set_min_width(w - 12.0);
        let col = ((w - 24.0) / 2.0).floor();
        for (title, names) in FX_GROUPS {
            small_caps(ui, title);
            egui::Grid::new(("fx picker", title)).num_columns(2).spacing(egui::vec2(4.0, 2.0)).show(ui, |ui| {
                for (n, name) in names.iter().enumerate() {
                    if let Some(i) = Modifier::KINDS.iter().position(|(k, _)| k == name) {
                        let summary = (Modifier::KINDS[i].1)().summary();
                        let b = egui::Button::selectable(false, egui::RichText::new(*name).size(13.5).color(TEXT)).min_size(egui::vec2(col, 26.0));
                        if ui.add(b).on_hover_text(summary).clicked() {
                            picked = Some(i);
                        }
                    }
                    if n % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(4.0);
        }
    });
    picked
}

fn modifier_controls(ui: &mut egui::Ui, m: &mut Modifier, at: FxAt) {
    match m {
        Modifier::Fold(k) => {
            let d = Fold::default();
            small_caps(ui, "Mirrors");
            let modes = [FoldMode::Radial, FoldMode::Pinwheel, FoldMode::Tiled];
            if let Some(i) = segmented(ui, &["Radial", "Pinwheel", "Tiled"], modes.iter().position(|m| *m == k.mode).unwrap_or(0)) {
                k.mode = modes[i];
            }
            if k.mode != FoldMode::Tiled {
                slider_def(ui, "Segments", &mut k.segments, Some(d.segments), 1..=24, |v| format!("{v:.0}"), false);
                slider_def(ui, "Step on beats", &mut k.step_beats, Some(d.step_beats), 0..=16, |v| if v < 0.5 { "off".into() } else { format!("every {v:.0}") }, false);
            }
            fx_slider(ui, at, &mut k.links, "speed", "Spin", &mut k.speed, Some(d.speed), -2.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "zoom", "Zoom", &mut k.zoom, Some(d.zoom), 0.2..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "offset", "Apex offset", &mut k.offset, Some(d.offset), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "wander", "Wander", &mut k.wander, Some(d.wander), 0.0..=4.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Spin follows energy and onsets; zoom breathes with the bass. The apex off-centre is what makes real kaleidoscopes rich.");
        }
        Modifier::Feedback(k) => {
            let d = Feedback::default();
            fx_slider(ui, at, &mut k.links, "decay", "Decay", &mut k.decay, Some(d.decay), 0.0..=0.985, |v| format!("{v:.3}"), false);
            fx_slider(ui, at, &mut k.links, "zoom", "Zoom", &mut k.zoom, Some(d.zoom), -1.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "spin", "Spin", &mut k.spin, Some(d.spin), -1.5..=1.5, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Last frame echoes under this one, zooming and turning. One feedback per layer keeps its own history.");
        }
        Modifier::Polar(k) => {
            let d = Polar::default();
            small_caps(ui, "Direction");
            if let Some(i) = segmented(ui, &["Wrap", "Unwrap"], k.unwrap as usize) {
                k.unwrap = i == 1;
            }
            fx_slider(ui, at, &mut k.links, "radius", "Radius", &mut k.radius, Some(d.radius), 0.2..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "spin", "Spin", &mut k.spin, Some(d.spin), -2.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Wrap turns left-to-right into around-the-centre: a scope becomes a ring.");
        }
        Modifier::Ripple(k) => {
            let d = Ripple::default();
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=0.2, |v| format!("{v:.3}"), false);
            fx_slider(ui, at, &mut k.links, "wavelength", "Wavelength", &mut k.wavelength, Some(d.wavelength), 0.02..=0.6, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "speed", "Speed", &mut k.speed, Some(d.speed), 0.1..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "sine", "Standing wave", &mut k.sine, Some(d.sine), 0.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Beats launch rings from the centre. Above 1.5 reacts, onsets launch them too.");
        }
        Modifier::Edge(k) => {
            let d = Edge::default();
            fx_slider(ui, at, &mut k.links, "strength", "Strength", &mut k.strength, Some(d.strength), 0.0..=5.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "keep", "Keep original", &mut k.keep, Some(d.keep), 0.0..=1.0, |v| format!("{v:.2}"), false);
            small_caps(ui, "Colour");
            let names: Vec<&str> = EdgeColour::ALL.iter().map(|c| c.name()).collect();
            if let Some(i) = segmented(ui, &names, EdgeColour::ALL.iter().position(|c| *c == k.colour).unwrap_or(0)) {
                k.colour = EdgeColour::ALL[i];
            }
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Palette colours each edge by its direction, so a curve runs through the palette and the palette's cycle turns it with the music.");
        }
        Modifier::Chroma(k) => {
            let d = ChromaSplit::default();
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=0.08, |v| format!("{v:.3}"), false);
            toggle_row(ui, "Radial from the centre", &mut k.radial);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Pulses with treble and onsets.");
        }
        Modifier::Fractal(k) => {
            let d = Fractal::default();
            small_caps(ui, "Recursion");
            if let Some(i) = segmented(ui, &["Kaleidoscopic IFS", "Julia"], (k.mode == FractalMode::Julia) as usize) {
                k.mode = if i == 1 { FractalMode::Julia } else { FractalMode::Kifs };
            }
            slider_def(ui, "Depth", &mut k.iterations, Some(d.iterations), 1..=8, |v| format!("{v:.0}"), false);
            if k.mode == FractalMode::Kifs {
                fx_slider(ui, at, &mut k.links, "scale", "Scale per level", &mut k.scale, Some(d.scale), 1.1..=3.0, |v| format!("{v:.2}"), false);
                fx_slider(ui, at, &mut k.links, "angle", "Twist", &mut k.angle, Some(d.angle), -2.0..=2.0, |v| format!("{v:.2}"), false);
                fx_slider(ui, at, &mut k.links, "offset", "Shift", &mut k.offset, Some(d.offset), 0.0..=2.0, |v| format!("{v:.2}"), false);
            } else {
                fx_slider(ui, at, &mut k.links, "angle", "Orbit speed", &mut k.angle, Some(d.angle), -2.0..=2.0, |v| format!("{v:.2}"), false);
                fx_slider(ui, at, &mut k.links, "offset", "Orbit size", &mut k.offset, Some(d.offset), 0.0..=1.0, |v| format!("{v:.2}"), false);
            }
            fx_slider(ui, at, &mut k.links, "zoom", "Zoom", &mut k.zoom, Some(d.zoom), 0.2..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "falloff", "Deeper levels", &mut k.falloff, Some(d.falloff), 0.1..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "IFS folds, turns, scales and shifts the picture at every level so it recurs at every size. Julia pulls it into z² + c filaments; the twist and scale breathe with the music.");
        }
        Modifier::Lumi(k) => {
            let d = Luminescence::default();
            fx_slider(ui, at, &mut k.links, "fresh_gain", "Fresh glow", &mut k.fresh_gain, Some(d.fresh_gain), 0.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "fresh_s", "Fresh release", &mut k.fresh_s, Some(d.fresh_s), 0.05..=2.0, |v| format!("{v:.2} s"), false);
            fx_slider(ui, at, &mut k.links, "afterglow_gain", "Afterglow", &mut k.afterglow_gain, Some(d.afterglow_gain), 0.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "afterglow_s", "Afterglow release", &mut k.afterglow_s, Some(d.afterglow_s), 0.5..=20.0, |v| format!("{v:.1} s"), true);
            fx_slider(ui, at, &mut k.links, "hue_shift", "Afterglow hue", &mut k.hue_shift, Some(d.hue_shift), -180.0..=180.0, |v| format!("{v:.0}°"), false);
            toggle_row(ui, "Glow in the picture's colours", &mut k.own_colour);
            fx_slider(ui, at, &mut k.links, "uv", "UV saturation", &mut k.uv, Some(d.uv), 0.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "excite", "Excite on onsets", &mut k.excite, Some(d.excite), 0.0..=4.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "sparkle", "Sparkle", &mut k.sparkle, Some(d.sparkle), 0.0..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "A dual phosphor: the picture flashes and leaves a long afterglow in a shifted hue; charged areas sparkle on transients like plankton. In the picture's colours a palette carries straight through; off, it glows in the layer tint.");
        }
        Modifier::Grade(k) => {
            let d = Grade::default();
            small_caps(ui, "Map");
            if let Some(i) = segmented(ui, &["By brightness", "By hue"], k.by_hue as usize) {
                k.by_hue = i == 1;
            }
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Recolours this layer's picture through its palette (choose one above; none = phosphor). By brightness is a gradient map: dark to the first colours, bright to the last.");
        }
        Modifier::Halftone(k) => {
            let d = Halftone::default();
            small_caps(ui, "Marks");
            let names: Vec<&str> = HalftoneShape::ALL.iter().map(|s| s.name()).collect();
            if let Some(i) = segmented(ui, &names, HalftoneShape::ALL.iter().position(|s| *s == k.shape).unwrap_or(0)) {
                k.shape = HalftoneShape::ALL[i];
            }
            fx_slider(ui, at, &mut k.links, "cell", "Cell", &mut k.cell, Some(d.cell), 3.0..=40.0, |v| format!("{v:.0} px"), false);
            fx_slider(ui, at, &mut k.links, "angle", "Angle", &mut k.angle, Some(d.angle), -90.0..=90.0, |v| format!("{v:.0}°"), false);
            fx_slider(ui, at, &mut k.links, "gamma", "Gamma", &mut k.gamma, Some(d.gamma), 0.3..=4.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "mono", "One ink", &mut k.mono, Some(d.mono), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "drift", "Drift", &mut k.drift, Some(d.drift), 0.0..=1.0, |v| format!("{v:.2}"), false);
            toggle_row(ui, "Ink from the palette", &mut k.palette);
            toggle_row(ui, "Invert", &mut k.invert);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "A print screen: each cell's mark grows with the brightness under it. One ink prints in the tint or the palette; drift lets it wander between the picture's colours and one ink, and onsets push it there. After the halftone in Felix Turner's Uberviz.");
        }
        Modifier::Warp(k) => {
            let d = Warp::default();
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=200.0, |v| format!("{v:.0} px"), true);
            fx_slider(ui, at, &mut k.links, "scale", "Scale", &mut k.scale, Some(d.scale), 0.3..=20.0, |v| format!("{v:.1}"), true);
            fx_slider(ui, at, &mut k.links, "speed", "Speed", &mut k.speed, Some(d.speed), 0.0..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "twist", "Twist", &mut k.twist, Some(d.twist), 0.0..=2.0, |v| format!("{v:.2}"), false);
            slider_def(ui, "Detail", &mut k.octaves, Some(d.octaves), 1..=5, |v| format!("{v:.0}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Pulls the picture through a flowing field: small amounts are heat haze, large ones liquid. The bass swells it; onsets kick the flow.");
        }
        Modifier::Lines(k) => {
            let d = Lines::default();
            fx_slider(ui, at, &mut k.links, "pitch", "Pitch", &mut k.pitch, Some(d.pitch), 1.0..=24.0, |v| format!("{v:.1} px"), false);
            fx_slider(ui, at, &mut k.links, "angle", "Angle", &mut k.angle, Some(d.angle), -90.0..=90.0, |v| format!("{v:.0}°"), false);
            fx_slider(ui, at, &mut k.links, "cut", "Cut", &mut k.cut, Some(d.cut), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "glow", "Glow", &mut k.glow, Some(d.glow), 0.0..=0.5, |v| format!("{v:.3}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Fine stripes over the picture: cut darkens, glow adds a faint stripe in the tint even over black. They crawl with the music.");
        }
        Modifier::Mirror(k) => {
            let d = Mirror::default();
            let names: Vec<&str> = MirrorSide::ALL.iter().map(|s| s.name()).collect();
            if let Some(i) = dropdown(ui, "Keep", &names, Some(MirrorSide::ALL.iter().position(|s| *s == k.side).unwrap_or(0))) {
                k.side = MirrorSide::ALL[i];
            }
            toggle_row(ui, "Add the reflection", &mut k.additive);
            fx_slider(ui, at, &mut k.links, "flip", "Flip on beats", &mut k.flip, Some(d.flip), 0.0..=1.0, |v| format!("{:.0}%", v * 100.0), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "One side reflected across the middle: instant symmetry on anything. Add keeps both sides and lays the reflection over them.");
        }
        Modifier::Glow(k) => {
            let d = Glow::default();
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=4.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "size", "Size", &mut k.size, Some(d.size), 0.1..=3.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "threshold", "Threshold", &mut k.threshold, Some(d.threshold), 0.0..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "The bright parts blurred wide and added back, in their own colours. Threshold picks what glows (measured after levelling, so it means the same on any layer); energy and onsets swell it. After the glow in Felix Turner's Uberviz.");
        }
        Modifier::Vignette(k) => {
            let d = Vignette::default();
            fx_slider(ui, at, &mut k.links, "amount", "Amount", &mut k.amount, Some(d.amount), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "softness", "Softness", &mut k.softness, Some(d.softness), 0.02..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "roundness", "Roundness", &mut k.roundness, Some(d.roundness), 0.0..=1.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Darkens the edges of this layer: 0 roundness follows the frame, 1 is a circle. The frame opens a little on the bass. On the bottom layer, or on every layer, it frames the whole picture.");
        }
        Modifier::Colorify(k) => {
            let d = Colorify::default();
            fx_slider(ui, at, &mut k.links, "strength", "Strength", &mut k.strength, Some(d.strength), 0.0..=1.0, |v| format!("{v:.2}"), false);
            toggle_row(ui, "Ink from the palette", &mut k.palette);
            fx_slider(ui, at, &mut k.links, "speed", "Hue drift", &mut k.speed, Some(d.speed), -90.0..=90.0, |v| format!("{v:.0}°/s"), false);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Reprints the picture in one ink, keeping its brightness: the layer tint turning round the colour wheel, or the palette by brightness drifting along it. Put it in the effects director's pool to flip between colour and one ink. After the colorify in Felix Turner's Uberviz.");
        }
        Modifier::Mask(k) => {
            let d = Mask::default();
            small_caps(ui, "Shape");
            let shapes = [MaskShape::Circle, MaskShape::Band, MaskShape::Hex];
            if let Some(i) = segmented(ui, &["Circle", "Band", "Hex"], shapes.iter().position(|m| *m == k.shape).unwrap_or(0)) {
                k.shape = shapes[i];
            }
            fx_slider(ui, at, &mut k.links, "radius", "Size", &mut k.radius, Some(d.radius), 0.05..=2.0, |v| format!("{v:.2}"), false);
            fx_slider(ui, at, &mut k.links, "soft", "Softness", &mut k.soft, Some(d.soft), 0.0..=0.5, |v| format!("{v:.2}"), false);
            toggle_row(ui, "Keep the outside instead", &mut k.invert);
            fx_slider(ui, at, &mut k.links, "react", "Reacts", &mut k.react, Some(d.react), 0.0..=3.0, |v| format!("{v:.2}"), false);
            hint(ui, "Lets two layers share the frame by place, not only by adding. Size breathes with the bass.");
        }
    }
}

fn layers_section(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, layers: &mut [Box<dyn Scene>], a: &mut Actions) {
    if section_header(ui, "Layers", None, Some("Hide UI (H)")) {
        a.hide_ui = true;
    }
    ui.add_space(4.0);
    let editing = settings.editing.min(settings.layer_count() - 1);
    if state.mod_layer != editing {
        state.mod_layer = editing;
        state.mod_open = false;
    }
    stack(ui, settings, state, a, editing);
    ui.add_space(4.0);
    let mut shared = settings.space == Space::Shared;
    if toggle_row(ui, "Shared space", &mut shared).on_hover_text("Layers whose visual can (the Jellyfish) live in one space: one camera, one exposure, their light together. The others stay flat pictures in slot order, below or above it.").changed() {
        settings.space = if shared { Space::Shared } else { Space::Stacked };
    }
    ui.add_space(6.0);

    let hue = theme::layer_hue(editing);
    let kind = settings.layer(editing).visual.clone();
    let crumb = format!("Layer {} · {}", editing + 1, crate::visuals::short(&kind));
    let n_mods = settings.layer(editing).modifiers.len();
    state.editing_mod = state.editing_mod.min(n_mods.saturating_sub(1));
    let mod_open = state.mod_open && n_mods > 0;
    if mod_open {
        let m = &settings.layer(editing).modifiers[state.editing_mod];
        let (name, summary) = (m.name(), m.summary());
        if inspector_header(ui, hue, &[&crumb, name], Some(summary), Some("‹ back")) {
            state.mod_open = false;
        }
    } else {
        inspector_header(ui, hue, &[&crumb], Some(crate::visuals::summary(&kind)), None);
        layer_block(ui, settings, stats, editing);
        ui.add_space(6.0);
        let sel = LayerTab::ALL.iter().position(|t| *t == settings.layer_tab).unwrap_or(0);
        let tabs: Vec<&str> = LayerTab::ALL.iter().map(|t| t.name()).collect();
        if let Some(i) = segmented(ui, &tabs, sel) {
            settings.layer_tab = LayerTab::ALL[i];
        }
        ui.add_space(4.0);
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.set_width(ui.available_width() - 8.0);
        if mod_open {
            modifier_page(ui, settings, state, editing, a);
        } else {
            match settings.layer_tab {
                LayerTab::Visual => visual_tab(ui, settings, state, stats, layers, editing, a),
                LayerTab::Mix => mix_tab(ui, settings, editing),
                LayerTab::Colour => colour_tab(ui, settings, editing),
                LayerTab::Effects => effects_tab(ui, settings, state, stats, editing, a),
            }
        }
        ui.add_space(12.0);
    });
    let _ = stats;
}

/// The mixer (ADR-0008): one line per layer, every layer at once. A hue
/// grip to drag (reorder), its switch, number and visual, the blend tag,
/// the opacity fader filling the rest, and marks for a matte, an effects
/// chain and solo. Clicking the name focuses the layer; right-click moves
/// or removes it.
fn stack(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, a: &mut Actions, editing: usize) {
    let dragging = egui::DragAndDrop::has_payload_of_type::<usize>(ui.ctx());
    let count = settings.layer_count();
    let mut open_tab = None;
    // The matte and effects columns are there only while some layer has one,
    // so the faders keep the room otherwise.
    let any_matte = (0..count).any(|i| settings.layer(i).matte.is_some());
    let any_fx = (0..count).any(|i| !settings.layer(i).modifiers.is_empty());
    // Which layers the music moves (links or a swap), and whose opacity.
    let swapped: Vec<usize> = (0..count).filter_map(|i| settings.layer(i).swap.map(|s| (i, s.with))).flat_map(|(i, w)| [i, w.wrapping_sub(1)]).collect();
    let moves = |i: usize| !settings.layer(i).mix_links.is_empty() || swapped.contains(&i);
    let any_moves = (0..count).any(moves);
    let moved: Vec<bool> = (0..count).map(moves).collect();
    for i in 0..count {
        let focused = i == editing;
        let hue = theme::layer_hue(i);
        let top = ui.cursor().top();
        if focused {
            let r = Rect::from_min_size(pos2(ui.max_rect().min.x - 4.0, top - 2.0), vec2(ui.available_width() + 8.0, 30.0));
            ui.painter().rect_filled(r, 5.0, theme::with_alpha(hue, 14));
        }
        let solo = settings.solo == Some(i);
        let mut solo_click = false;
        ui.horizontal(|ui| {
            ui.set_height(26.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            let drag_id = ui.scope_id().with(("layer drag", i));
            let enabled = settings.layer(i).enabled;
            ui.dnd_drag_source(drag_id, i, |ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(8.0, 22.0), Sense::hover());
                let c = if enabled || focused { hue } else { theme::with_alpha(hue, 80) };
                ui.painter().rect_filled(Rect::from_min_size(pos2(r.min.x, r.min.y + 2.0), vec2(3.0, 18.0)), 1.5, c);
                resp.on_hover_text("Drag to move this layer up or down").on_hover_cursor(egui::CursorIcon::Grab);
            });
            let matte_of = settings.layer(i).matte.map(|m| (m.layer, crate::visuals::short(&settings.layer(m.layer.saturating_sub(1)).visual).to_string()));
            let l = settings.layer_mut(i);
            mini_switch(ui, &mut l.enabled);
            // Number and visual, a fixed width so the faders line up.
            let name = format!("{}  {}", i + 1, crate::visuals::short(&l.visual));
            let text = egui::RichText::new(name).font(if focused { theme::bold(12.5) } else { theme::sans(12.5) }).color(if focused { TEXT } else if l.enabled { TEXT_2 } else { TEXT_3 });
            let r = ui.allocate_ui_with_layout(vec2(78.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(78.0);
                ui.add(egui::Label::new(text).truncate().sense(Sense::click()))
            }).inner;
            let band = if l.band.enabled { format!(" Reacts to {}.", l.band.label()) } else { String::new() };
            let r = r.on_hover_text(format!("{}.{band} Click to edit this layer; right-click to move or remove it.", crate::visuals::short(&l.visual))).on_hover_cursor(egui::CursorIcon::PointingHand);
            if r.clicked() {
                a.select_layer = Some(i);
            }
            r.context_menu(|ui| {
                if ui.add_enabled(i > 0, egui::Button::new("Move up")).clicked() {
                    a.move_layer = Some((i, i - 1));
                    ui.close();
                }
                if ui.add_enabled(i + 1 < count, egui::Button::new("Move down")).clicked() {
                    a.move_layer = Some((i, i + 1));
                    ui.close();
                }
                if ui.add_enabled(count > 1, egui::Button::new("Remove layer")).clicked() {
                    a.remove_layer = Some(i);
                    ui.close();
                }
            });
            // The blend tag: click for the Mix tab.
            let tag_c = if l.blend == Blend::Add { TEXT_3 } else { hue };
            if row_mark(ui, 32.0, Some(l.blend.tag()), tag_c).is_some_and(|r| r.on_hover_text(format!("{}: {} Click for the Mix tab.", l.blend.name(), l.blend.summary())).clicked()) {
                open_tab = Some((i, LayerTab::Mix));
            }
            // The fader takes what the marks leave.
            let gap = ui.spacing().item_spacing.x;
            let marks = 16.0 + gap + if any_matte { 16.0 + gap } else { 0.0 } + if any_fx { 24.0 + gap } else { 0.0 } + if any_moves { 16.0 + gap } else { 0.0 };
            let w = (ui.available_width() - marks).max(24.0);
            // While the music drives the opacity the fader shows it and does not take a drag.
            let driven = l.mix_links.get().iter().any(|k| k.param == "opacity") || swapped.contains(&i);
            if driven {
                let mut v = crate::links::fx_live(crate::links::layer_owner(i), "mix.opacity").unwrap_or(l.opacity);
                widgets::fader(ui, &mut v, 1.0, vec2(w, 18.0), hue, !l.enabled || !l.show).on_hover_text("Opacity, following the music (a link or a swap): set it on the Mix tab.");
            } else {
                let tip = if l.show { "Opacity: how much of this layer goes into the mix. Drag or click; double-click for 1. Its Brightness is on the Mix tab." } else { "Opacity. Show is off: this layer is only a matte for another." };
                widgets::fader(ui, &mut l.opacity, 1.0, vec2(w, 18.0), hue, !l.enabled || !l.show).on_hover_text(tip);
            }
            if let Some(r) = row_mark(ui, if any_moves { 16.0 } else { 0.0 }, moved[i].then_some("L"), ACCENT) {
                if r.on_hover_text("The music moves this layer's mix (links or a swap). Click for the Mix tab.").clicked() {
                    open_tab = Some((i, LayerTab::Mix));
                }
            }
            if let Some(r) = row_mark(ui, if any_matte { 16.0 } else { 0.0 }, matte_of.as_ref().map(|_| "M"), hue) {
                let (n, v) = matte_of.clone().unwrap_or_default();
                if r.on_hover_text(format!("Matte: shown through layer {n} ({v}). Click for the Mix tab.")).clicked() {
                    open_tab = Some((i, LayerTab::Mix));
                }
            }
            let n = l.modifiers.len();
            let fx = (n > 0).then(|| format!("Fx{n}"));
            if let Some(r) = row_mark(ui, if any_fx { 24.0 } else { 0.0 }, fx.as_deref(), if l.modifiers.iter().any(|m| m.enabled()) { hue } else { TEXT_3 }) {
                let names: Vec<&str> = l.modifiers.iter().map(|m| m.name()).collect();
                if r.on_hover_text(format!("Effects: {}. Click for the Effects tab.", names.join(", "))).clicked() {
                    open_tab = Some((i, LayerTab::Effects));
                }
            }
            if row_mark(ui, 16.0, Some("S"), if solo { WARN_C } else { TEXT_3 }).is_some_and(|r| r.on_hover_text("Solo: show only this layer while tuning").clicked()) {
                solo_click = true;
            }
        });
        if solo_click {
            settings.solo = if solo { None } else { Some(i) };
        }
        if dragging {
            let bottom = ui.cursor().top();
            if let Some(from) = drop_zone::<usize>(ui, top, bottom) {
                if from != i {
                    a.move_layer = Some((from, i));
                }
            }
        }
        ui.add_space(2.0);
    }
    if let Some((i, tab)) = open_tab {
        a.select_layer = Some(i);
        state.mod_open = false;
        settings.layer_tab = tab;
    }
    if count < MAX_LAYERS {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            if ui.add(egui::Button::new(egui::RichText::new("+ Add layer").size(11.5).color(TEXT_2)).frame(false)).on_hover_text(format!("A new layer under the others; up to {MAX_LAYERS}. Each layer that is on costs its visual's GPU time")).clicked() {
                a.add_layer = true;
            }
        });
    }
    if settings.solo.is_some() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Solo on: only that layer is drawn").size(11.0).color(WARN_C));
            if ui.add(egui::Button::new(egui::RichText::new("Clear").size(11.0).color(TEXT_2)).frame(false)).clicked() {
                settings.solo = None;
            }
        });
    }
}

/// A mark in a mixer row: a fixed width, so the rows line up, with a chip in
/// it when there is something to mark. The chip's response, when drawn.
fn row_mark(ui: &mut egui::Ui, w: f32, text: Option<&str>, color: Color32) -> Option<egui::Response> {
    if w <= 0.0 {
        return None;
    }
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 16.0), if text.is_some() { Sense::click() } else { Sense::hover() });
    let text = text?;
    let fill = if resp.hovered() { theme::with_alpha(color, 50) } else { theme::with_alpha(color, 22) };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::mono(10.5), color);
    Some(resp.on_hover_cursor(egui::CursorIcon::PointingHand))
}

fn visual_tab(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, layers: &mut [Box<dyn Scene>], editing: usize, a: &mut Actions) {
    let l = settings.layer_mut(editing);
    // Visual presets: built in and saved, for this visual only.
    {
        let kind = l.visual.clone();
        let mine: Vec<&PresetDef> = stats.presets.iter().filter(|p| p.visual == kind).collect();
        let mut items: Vec<String> = mine.iter().map(|p| if p.edited { format!("{} (edited)", p.name) } else if p.factory { p.name.clone() } else { format!("{} (mine)", p.name) }).collect();
        items.push("Defaults".into());
        items.push("Save current as…".into());
        let refs: Vec<&str> = items.iter().map(String::as_str).collect();
        let tip = |i: usize| Some(if i == refs.len() - 1 { "Save this visual's controls as a preset of your own" } else if i == refs.len() - 2 { "Every control back to the visual's own" } else { "This visual's controls only: palette, band, blend and effects stay" });
        if let Some(i) = dropdown_help(ui, "Preset", &refs, None, tip) {
            if i == refs.len() - 1 {
                state.preset_saving = true;
            } else {
                a.apply_preset = Some((editing, if i < mine.len() { mine[i].name.clone() } else { String::new() }));
            }
        }
        if state.preset_saving {
            ui.horizontal(|ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(108.0);
                let w = (ui.available_width() - 104.0).max(60.0);
                let r = ui.add(egui::TextEdit::singleline(&mut state.preset_name).desired_width(w).hint_text("Name"));
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ghost_button(ui, "Save", true).clicked() || enter) && !state.preset_name.trim().is_empty() {
                    a.save_preset = Some((editing, state.preset_name.trim().to_string()));
                    state.preset_saving = false;
                }
                if ghost_button(ui, "×", false).on_hover_text("Cancel").clicked() {
                    state.preset_saving = false;
                }
            });
        }
        if mine.iter().any(|p| p.edited) && ghost_button(ui, "Restore factory presets", false).on_hover_text("Write the shipped versions back over the ones you changed").clicked() {
            a.restore_presets = Some(kind);
        }
    }
    ui.add_space(4.0);
    let kind = l.visual.clone();
    if crate::visuals::get(&kind).is_none() {
        hint(ui, &format!("The visual \"{kind}\" is not installed; this layer draws the scope until it comes back. Its settings are kept."));
    } else if let Some(scene) = layers.get_mut(editing) {
        if scene.id() == kind {
            scene.ui(ui, l);
        } else {
            hint(ui, "Switching visual…");
        }
    }
    if crate::shader_visual::wants_photos(&kind, &settings.layer(editing)) {
        ui.add_space(4.0);
        ui.label("Photos folder");
        ui.add(egui::TextEdit::singleline(&mut settings.photos_folder).desired_width(f32::INFINITY).hint_text(r"C:\Users\you\Pictures"));
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(egui::RichText::new("Use my Pictures").size(11.0)).frame(false)).clicked() {
                if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
                    settings.photos_folder = std::path::Path::new(&home).join("Pictures").display().to_string();
                }
            }
            let n = std::fs::read_dir(settings.photos_folder.trim()).map(|rd| rd.filter_map(|e| e.ok()).filter(|e| e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))).count()).ok();
            let msg = match n {
                Some(0) => "No JPG or PNG files there".to_string(),
                Some(n) => format!("{n} pictures"),
                None => "Folder not found".to_string(),
            };
            ui.label(egui::RichText::new(msg).size(11.0).color(TEXT_3));
        });
        hint(ui, "JPEG and PNG, shown in a shuffled order. The folder is not read until this picture source is picked.");
    }
    // Making visuals: a folder with visual.json and visual.wgsl.
    ui.add_space(8.0);
    group(ui, "visual.authoring", "Your own visuals", false, 4, |ui| {
        ui.horizontal(|ui| {
            ui.set_max_width(ui.available_width());
            let w = (ui.available_width() - 92.0).max(60.0);
            ui.add(egui::TextEdit::singleline(&mut state.visual_name).desired_width(w).hint_text("Name"));
            if ghost_button(ui, "New visual", true).on_hover_text("Copy a starter into a new folder, put it on this layer and open the folder").clicked() {
                a.new_visual = Some((editing, state.visual_name.trim().to_string()));
            }
        });
        ui.add_space(4.0);
        if ghost_button(ui, "Open visuals folder", false).clicked() {
            a.open_visuals_folder = true;
        }
        if ghost_button(ui, "Restore factory visuals", false).on_hover_text("Write the shipped visuals back over your changes to them; your own folders are kept").clicked() {
            a.restore_visuals = true;
        }
        if ghost_button(ui, "Building visuals guide", false).on_hover_text(GUIDE_URL).clicked() {
            a.open_url = Some(GUIDE_URL.into());
        }
        hint(ui, "A visual can be two files in a folder: visual.json (its name and controls) and visual.wgsl (one shader function). Save either while it runs and it reloads. A folder added by hand appears here within a few seconds.");
    });
}

/// The controls every layer has, in the same place whatever its visual and
/// whichever tab is open: which visual, how it moves, what it reacts to and
/// its palette. How it mixes is on the Mix tab.
fn layer_block(ui: &mut egui::Ui, settings: &mut Settings, stats: &Stats, editing: usize) {
    let cost = stats.gpu.part(crate::gpu_timer::Part::Visual(editing as u8)).map(|t| format!(" {} of GPU a frame; the whole layer {}.", ms(t), ms(stats.gpu.layer(editing)))).unwrap_or_default();
    let l = settings.layer_mut(editing);
    // Folders added while running show up without a restart.
    crate::visuals::refresh();
    let all = crate::visuals::all();
    let names: Vec<&str> = all.iter().map(|d| d.name).collect();
    let now = all.iter().position(|d| d.id == l.visual);
    // Every visual is a folder; the mark picks out the ones that did not ship.
    let yours = |i: usize| !crate::shader_visual::is_factory(all[i].id);
    let help = |i: usize| {
        let mine = if yours(i) { " One of your own visuals, from your visuals folder." } else { "" };
        Some(format!("{}{mine}{}", all[i].summary, if Some(i) == now { cost.as_str() } else { "" }))
    };
    if let Some(i) = dropdown_marked(ui, "Visual", &names, now, help, |i| yours(i).then_some("Yours")) {
        l.visual = all[i].id.to_string();
        // The kaleidoscope is its picture plus the fold: add the mirrors with it.
        if all[i].id == "kaleido" && !l.has_fold() {
            l.modifiers.insert(0, Modifier::Fold(Default::default()));
        }
    }
    // Motion: four icons, the dot under the one the visual suits; choosing
    // that one again leaves the layer following the visual.
    let suits = crate::shader_visual::default_motion(&l.visual);
    let tips: Vec<String> = Motion::ALL.iter().map(|m| format!("{}{}: {} Light and colour answer the music whatever this says.", m.name(), if *m == suits { " (suits it)" } else { "" }, m.summary())).collect();
    let tips: Vec<&str> = tips.iter().map(String::as_str).collect();
    let moving = l.motion.unwrap_or(suits);
    if let Some(i) = icon_choice(ui, "Motion", &tips, Motion::ALL.iter().position(|m| *m == moving).unwrap_or(2), Motion::ALL.iter().position(|m| *m == suits), None, motion_icon) {
        l.motion = (Motion::ALL[i] != suits).then_some(Motion::ALL[i]);
    }
    // Audio band: full mix, a preset, or a custom range.
    let mut items: Vec<&str> = vec!["Full mix"];
    items.extend(AudioBand::PRESETS.iter().map(|(n, _, _)| *n));
    items.push("Custom range");
    let custom = items.len() - 1;
    let sel = if !l.band.enabled { 0 } else { AudioBand::PRESETS.iter().position(|(_, lo, hi)| (l.band.lo_hz - lo).abs() < 1.0 && (l.band.hi_hz - hi).abs() < 1.0).map(|p| p + 1).unwrap_or(custom) };
    let first = 1;
    if let Some(i) = dropdown_help(ui, "Reacts to", &items, Some(sel), |i| if i >= first && i < first + AudioBand::PRESETS.len() { let (_, lo, hi) = AudioBand::PRESETS[i - first]; Some(format!("{lo:.0} to {hi:.0} Hz")) } else { None }) {
        if i == 0 {
            l.band.enabled = false;
        } else if i == custom {
            l.band.enabled = true;
        } else {
            let (_, lo, hi) = AudioBand::PRESETS[i - 1];
            l.band = AudioBand { enabled: true, lo_hz: lo, hi_hz: hi };
        }
    }
    if l.band.enabled && sel == custom {
        slider_row(ui, "Low cut", &mut l.band.lo_hz, 20.0..=16000.0, |v| format!("{v:.0} Hz"), true);
        slider_row(ui, "High cut", &mut l.band.hi_hz, 20.0..=16000.0, |v| format!("{v:.0} Hz"), true);
        if l.band.hi_hz < l.band.lo_hz * 1.2 {
            l.band.hi_hz = l.band.lo_hz * 1.2;
        }
    }
    // The palette: its name and a thin strip of it; the rest is on the Colour tab.
    let ps = &mut l.palette;
    let mut items: Vec<&str> = vec!["none"];
    items.extend(color::PRESETS.iter().map(|p| p.name));
    items.push("custom");
    let shown: Vec<String> = items.iter().map(|n| widgets::title(n)).collect();
    let shown_ref: Vec<&str> = shown.iter().map(|s| s.as_str()).collect();
    let sel = items.iter().position(|n| *n == ps.name);
    if let Some(i) = dropdown_help(ui, "Palette", &shown_ref, sel, |i| (i == 0).then_some("No palette: the visual colours itself.")) {
        ps.name = items[i].into();
    }
    if ps.active() {
        let stops = ps.stops();
        ui.horizontal(|ui| {
            ui.add_space(108.0);
            palette_strip(ui, &stops, ps.cyclic, 4.0);
        });
        ui.add_space(2.0);
    }
}

/// The Mix tab (ADR-0008): how the focused layer meets the ones below it.
fn mix_tab(ui: &mut egui::Ui, settings: &mut Settings, editing: usize) {
    let shared = settings.space == Space::Shared;
    // The other layers, for the matte list: (index, "2 · Ribbons").
    let others: Vec<(usize, String)> = (0..settings.layer_count()).filter(|&i| i != editing).map(|i| (i, format!("{} · {}", i + 1, crate::visuals::short(&settings.layer(i).visual)))).collect();
    // A swap another layer holds with this one.
    let swapped_by: Option<(usize, crate::settings::Swap)> = (0..settings.layer_count()).filter(|&i| i != editing).find_map(|i| settings.layer(i).swap.filter(|s| s.with == editing + 1).map(|s| (i, s)));
    let at = FxAt { owner: crate::links::layer_owner(editing) };
    let l = settings.layer_mut(editing);
    if shared && crate::shader_visual::can_join_space(&l.visual) {
        hint(ui, "In the shared space the layers' light joins as one picture: the space blends by its top layer's Blend, Key and Matte. Brightness balances this layer against the others.");
        ui.add_space(4.0);
    }
    let names: Vec<String> = Blend::ALL.iter().map(|b| format!("{} · {}", b.group(), b.name())).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    if let Some(i) = dropdown_help(ui, "Blend", &names, Blend::ALL.iter().position(|b| *b == l.blend), |i| Some(Blend::ALL[i].summary())) {
        l.blend = Blend::ALL[i];
    }
    fx_slider(ui, at, &mut l.mix_links, "opacity", "Opacity", &mut l.opacity, Some(1.0), 0.0..=1.0, |v| format!("{v:.2}"), false);
    fx_slider(ui, at, &mut l.mix_links, "brightness", "Brightness", &mut l.brightness, Some(0.0), -3.0..=3.0, |v| if v.abs() < 0.05 { "0 EV".into() } else { format!("{v:+.1} EV") }, false);
    let mut levelled = l.levelling == Levelling::Auto;
    if toggle_row(ui, "Levelled", &mut levelled).on_hover_text("Brought to the same brightness as the other layers, so opacity is the mix. Off: as the visual draws it, darks stay dark (good for a matte or a multiply).").changed() {
        l.levelling = if levelled { Levelling::Auto } else { Levelling::Off };
    }
    toggle_row(ui, "Show", &mut l.show).on_hover_text("Off draws nothing of this layer itself, while another layer can still use it as a matte.");

    small_caps_help(ui, "Coverage", "Where this layer acts on the ones below. Light: where it is lit, from the threshold up, over the softness. Full: everywhere. Auto picks Light for Normal and Full for the rest.");
    let auto = l.blend.auto_key();
    let keys: Vec<String> = Key::ALL.iter().map(|k| if *k == Key::Auto { format!("Auto ({})", auto.name()) } else { k.name().to_string() }).collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    if let Some(i) = dropdown_help(ui, "Key", &keys, Key::ALL.iter().position(|k| *k == l.key.mode), |i| Some(Key::ALL[i].summary())) {
        l.key.mode = Key::ALL[i];
    }
    if (if l.key.mode == Key::Auto { auto } else { l.key.mode }) == Key::Light {
        link_dials(ui, at, &mut l.mix_links, "key_threshold", "Key threshold", &mut l.key.threshold, &mut l.key.softness, "How bright it must be to cover, in its lit average: 1 covers from as bright as its lit parts are on average.", "How gradually it goes from showing through to covering.");
    }

    small_caps_help(ui, "Matte", "Show this layer only through another layer's light (or its dark). Turn that layer's Show off to use it only as a matte.");
    let mut items: Vec<&str> = vec!["None"];
    items.extend(others.iter().map(|(_, n)| n.as_str()));
    let sel = match l.matte {
        None => Some(0),
        Some(m) => others.iter().position(|(i, _)| *i + 1 == m.layer).map(|p| p + 1),
    };
    if let Some(i) = dropdown_help(ui, "Through", &items, sel, |i| Some(if i == 0 { "Shown everywhere.".to_string() } else { "Shown only through that layer's light (or its dark, inverted).".to_string() })) {
        l.matte = if i == 0 { None } else { Some(Matte { layer: others[i - 1].0 + 1, ..l.matte.unwrap_or_default() }) };
    }
    if let Some(m) = l.matte.as_mut() {
        let modes: Vec<&str> = MatteMode::ALL.iter().map(|m| m.name()).collect();
        if let Some(i) = dropdown(ui, "By", &modes, MatteMode::ALL.iter().position(|x| *x == m.mode)) {
            m.mode = MatteMode::ALL[i];
        }
        link_dials(ui, at, &mut l.mix_links, "matte_threshold", "Matte threshold", &mut m.threshold, &mut m.softness, "How bright that layer must be to let this one through, in its lit average.", "How gradually it lets this layer through.");
    }

    small_caps_help(ui, "Swap", "Trade places with another layer on the music: every so many bars (or beats, phrases, section changes, drops) the two trade their opacity and brightness, crossfading. Set each layer's own opacity and brightness for its turn in front and behind.");
    if let Some((i, s)) = swapped_by {
        hint(ui, &format!("Layer {} swaps with this one every {} {}: set it there.", i + 1, s.every, s.on.name().to_lowercase()));
    } else {
        let mut items: Vec<&str> = vec!["None"];
        items.extend(others.iter().map(|(_, n)| n.as_str()));
        let sel = match l.swap {
            None => Some(0),
            Some(s) => others.iter().position(|(i, _)| *i + 1 == s.with).map(|p| p + 1),
        };
        if let Some(i) = dropdown_help(ui, "With", &items, sel, |i| Some(if i == 0 { "No swap." } else { "Trade opacity and brightness with that layer on the music." })) {
            l.swap = if i == 0 { None } else { Some(crate::settings::Swap { with: others[i - 1].0 + 1, ..l.swap.unwrap_or_default() }) };
        }
        if let Some(s) = l.swap.as_mut() {
            use crate::settings::SwapOn;
            let ons: Vec<&str> = SwapOn::ALL.iter().map(|o| o.name()).collect();
            if let Some(i) = dropdown_help(ui, "Counting", &ons, SwapOn::ALL.iter().position(|o| *o == s.on), |i| Some(SwapOn::ALL[i].summary())) {
                s.on = SwapOn::ALL[i];
            }
            slider_def(ui, "Every", &mut s.every, Some(4), 1..=16, |v| format!("{v:.0}"), false).on_hover_text("How many of them between trades.");
            slider_def(ui, "Crossfade", &mut s.fade_s, Some(1.0), 0.0..=8.0, |v| if v < 0.005 { "cut".into() } else { format!("{v:.1} s") }, false).on_hover_text("How long a trade takes. At 0 it cuts on the count.");
        }
    }
}

/// A threshold and its softness on dials (ADR-0008), the threshold linkable
/// to the music as `fx_slider`'s values are: while linked the dial shows the
/// live value and the link's editor opens under the pair.
#[allow(clippy::too_many_arguments)]
fn link_dials(ui: &mut egui::Ui, at: FxAt, links: &mut crate::links::FxLinks, id: &str, label: &str, threshold: &mut f32, softness: &mut f32, help_t: &str, help_s: &str) {
    let (lo, hi) = (0.0, 4.0);
    let mut all = links.get();
    let was = all.iter().any(|l| l.param == id);
    let mut linked = was;
    let mut x = if was { crate::links::fx_live(at.owner, id).unwrap_or(*threshold) } else { *threshold };
    widgets::dial_pair(ui, "Edge",
        widgets::Dial { name: "Threshold", value: &mut x, default: 0.0, range: lo..=hi, help: if was { "Following the music: set its range with At nothing and At full below." } else { help_t }, linked: Some(&mut linked) },
        widgets::Dial { name: "Softness", value: softness, default: 1.0, range: 0.05..=4.0, help: help_s, linked: None });
    if !was {
        *threshold = x;
    }
    if linked && !was {
        if all.len() < crate::links::FX_LINKS {
            all.push(crate::links::Link::new(id, *threshold, if (hi - *threshold).abs() > 1e-6 { hi.min(*threshold + 1.0) } else { lo }));
        }
    } else if !linked && was {
        all.retain(|l| l.param != id);
        crate::links::fx_forget(at.owner, id);
    }
    if let Some(l) = all.iter_mut().find(|l| l.param == id) {
        let mut test = crate::links::fx_test(at.owner, id).unwrap_or(-1.0);
        crate::shader_visual::link_editor(ui, label, l, (lo, hi), &mut test);
        crate::links::fx_set_test(at.owner, id, test);
        crate::links::focus(at.owner, l, label);
    }
    links.set(&all);
}

/// The guide to making visuals (docs/building-visuals.md).
const GUIDE_URL: &str = "https://github.com/gregodouglas/audioviz/blob/main/docs/building-visuals.md";

fn colour_tab(ui: &mut egui::Ui, settings: &mut Settings, editing: usize) {
    let l = settings.layer_mut(editing);
    small_caps(ui, "Tint");
    let modes = [TintMode::Scene, TintMode::Art, TintMode::Custom];
    if let Some(i) = segmented(ui, &["Scene tint", "Album art", "Own colour"], modes.iter().position(|m| *m == l.tint.mode).unwrap_or(0)) {
        l.tint.mode = modes[i];
    }
    if l.tint.mode == TintMode::Custom {
        ui.horizontal(|ui| {
            ui.color_edit_button_rgb(&mut l.tint.color);
            for (name, tint) in [("Green", [0.40, 1.0, 0.55]), ("White", [0.85, 0.9, 1.0]), ("Amber", [1.0, 0.65, 0.2]), ("Ice", [0.55, 0.8, 1.0]), ("Violet", [0.55, 0.35, 1.0])] {
                if ui.add(egui::Button::new(egui::RichText::new(name).size(11.0)).frame(false)).clicked() {
                    l.tint.color = tint;
                }
            }
        });
    }
    ui.add_space(8.0);
    small_caps(ui, "Palette");
    palette_section(ui, settings, editing);
}

fn picture_section(ui: &mut egui::Ui, settings: &mut Settings) {
    if section_header(ui, "Picture", Some("· saved with the scene"), Some("Reset")) {
        settings.reset_post();
    }
    let d = PostSettings::default();
    let p = &mut settings.post;
    let at = FxAt { owner: crate::links::PICTURE_OWNER };
    fx_slider(ui, at, &mut p.links, "exposure", "Exposure", &mut p.exposure, Some(d.exposure), 0.1..=10.0, |v| format!("{v:.2}"), true);
    toggle_row(ui, "Auto exposure", &mut p.auto_exposure);
    ui.add_space(6.0);
    fx_slider(ui, at, &mut p.links, "bloom", "Bloom", &mut p.bloom, Some(d.bloom), 0.0..=3.0, |v| format!("{v:.2}"), false);
    fx_slider(ui, at, &mut p.links, "grain", "Grain", &mut p.grain, Some(d.grain), 0.0..=1.0, |v| format!("{v:.2}"), false);
    ui.add_space(8.0);
    small_caps_help(ui, "Look", "Film: bright colours roll off toward white, like a camera. Neon: hue and saturation survive brightness; only the hottest cores whiten, like a tube.");
    if let Some(i) = segmented(ui, &["Film", "Neon"], (p.look == Look::Neon) as usize) {
        p.look = if i == 1 { Look::Neon } else { Look::Film };
    }
    fx_slider(ui, at, &mut p.links, "saturation", "Saturation", &mut p.saturation, Some(d.saturation), 0.0..=2.0, |v| format!("{v:.2}"), false);
    ui.add_space(8.0);
    small_caps_help(ui, "Scene tint", "The base colour every layer starts from, unless a layer picks the album art or its own colour (Layers › Colour).");
    ui.horizontal(|ui| {
        ui.color_edit_button_rgb(&mut settings.tint);
        for (name, tint) in [("Green", [0.40, 1.0, 0.55]), ("White", [0.85, 0.9, 1.0]), ("Amber", [1.0, 0.65, 0.2]), ("Ice", [0.55, 0.8, 1.0]), ("Violet", [0.55, 0.35, 1.0])] {
            if ui.add(egui::Button::new(egui::RichText::new(name).size(11.0)).frame(false)).clicked() {
                settings.tint = tint;
            }
        }
    });
    toggle_row(ui, "Tint from album art", &mut settings.tint_from_art);
}

fn sync_section(ui: &mut egui::Ui, settings: &mut Settings, state: &mut PanelState, stats: &Stats, a: &mut Actions) {
    section_header(ui, "Sync", None, None);
    slider_row(ui, "Audio delay", &mut settings.audio_delay_ms, 0.0..=1000.0, |v| format!("{v:.0} ms"), false).on_hover_text("Loopback hears the music before you do. Raise this until the picture lands on the beat, or calibrate by tapping. Bluetooth is 100–250 ms, a cast TV 100–300 ms more.");
    ui.add_space(6.0);
    match &stats.calibration {
        None => {
            if ghost_button(ui, "Calibrate by tapping (C)", true).clicked() {
                a.calibrate_toggle = true;
            }
        }
        Some(c) => {
            ui.label(egui::RichText::new("Tap Space on each beat you hear.").color(theme::WARN));
            ui.label(egui::RichText::new(crate::overlays::calibration_status(c)).font(theme::mono(12.0)));
            ui.horizontal(|ui| {
                if ui.add_enabled(c.offset_ms.is_some(), egui::Button::new("Apply (Enter)")).clicked() {
                    a.calibrate_apply = true;
                }
                if ghost_button(ui, "Cancel (C)", false).clicked() {
                    a.calibrate_toggle = true;
                }
            });
        }
    }

    ui.add_space(12.0);
    small_caps_help(ui, "Director view", "What the engine hears, for making visuals: a live spectrogram, the bands' levels and attacks, onsets against their thresholds, the beat grid. F freezes it, a drag scrolls back over the last five minutes, the wheel zooms. The spectrogram is linear (the highs in detail) or log (L, or click the scale's name); the wheel over its frequency labels zooms the range, a drag there moves it, a double click resets it. Drag the view's top edge to make it taller, and the line under the spectrogram to give it more room. S saves the last two minutes of sound as a session (a WAV and the track names beside it, in the sessions folder of your audioviz folder): send one when the music and what the engine made of it disagree.");
    ui.add_space(4.0);
    if ghost_button(ui, "Open or close the director view (D)", false).clicked() {
        a.audio_view_toggle = true;
    }

    ui.add_space(12.0);
    small_caps_help(ui, "Source", "Listen to: the process name of the player. Falls back to the whole system output when it is not running.");
    let names: Vec<&str> = AudioSourceKind::ALL.iter().map(|s| s.name()).collect();
    if let Some(i) = segmented(ui, &names, AudioSourceKind::ALL.iter().position(|s| *s == settings.source).unwrap_or(0)) {
        a.set_source = Some(AudioSourceKind::ALL[i]);
    }
    let cap = match &stats.capture {
        CaptureMode::Starting => ("Starting…".to_string(), TEXT_3),
        CaptureMode::Process { name, pid } => (format!("{name} (pid {pid})"), ACCENT),
        CaptureMode::Endpoint { device } => (format!("{} not running · listening to '{device}'", settings.target_process), TEXT_2),
        CaptureMode::Microphone { device } => (format!("Listening to the room through '{device}'"), ACCENT),
        CaptureMode::Failed(e) => (format!("no audio: {e}"), ERROR),
    };
    ui.label(egui::RichText::new(cap.0).color(cap.1).font(theme::mono(11.5)));
    ui.add_space(4.0);
    if settings.source == AudioSourceKind::Microphone {
        hint(ui, "For music that plays somewhere else: a TV, a Sonos, a hi-fi. The mic hears it when you do, so the delay above wants 0 unless you calibrate. Bass and beat tracking are only as good as the microphone.");
        hint(ui, &format!("{} Hz", stats.sample_rate));
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Listen to");
        if !state.target_editing {
            state.target_edit = settings.target_process.clone();
        }
        let r = ui.add(egui::TextEdit::singleline(&mut state.target_edit).desired_width(120.0).font(theme::mono(12.0)));
        state.target_editing = r.has_focus();
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && state.target_edit.trim() != settings.target_process {
            a.set_target = Some(state.target_edit.trim().to_string());
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (label, app) in [("Spotify", "Spotify.exe"), ("Chrome", "chrome.exe"), ("Edge", "msedge.exe"), ("VLC", "vlc.exe"), ("foobar2000", "foobar2000.exe")] {
            if ui.add(egui::Button::new(egui::RichText::new(label).size(11.0)).frame(false)).on_hover_text(app).clicked() {
                a.set_target = Some(app.to_string());
            }
        }
    });
    if matches!(stats.capture, CaptureMode::Endpoint { .. }) && settings.target_process.to_lowercase().contains("spotify") && ghost_button(ui, "Open Spotify", false).clicked() {
        a.launch_spotify = true;
    }
    hint(ui, &format!("{} Hz", stats.sample_rate));
}

/// Small diagram of the monitors; click to select. Returns true on change.
pub fn monitor_diagram(ui: &mut egui::Ui, monitors: &[MonitorInfo], selected: &mut usize) -> bool {
    if monitors.is_empty() {
        hint(ui, "No monitors reported.");
        return false;
    }
    let (minx, miny, maxx, maxy) = monitors.iter().fold((i32::MAX, i32::MAX, i32::MIN, i32::MIN), |acc, m| (acc.0.min(m.x), acc.1.min(m.y), acc.2.max(m.x + m.w as i32), acc.3.max(m.y + m.h as i32)));
    let span = vec2((maxx - minx).max(1) as f32, (maxy - miny).max(1) as f32);
    let avail = vec2(ui.available_width().min(260.0), 110.0);
    let scale = (avail.x / span.x).min(avail.y / span.y);
    let (area, _) = ui.allocate_exact_size(vec2(span.x * scale, span.y * scale), Sense::hover());
    let p = ui.painter();
    let mut changed = false;
    for (i, m) in monitors.iter().enumerate() {
        let r = Rect::from_min_size(pos2(area.min.x + (m.x - minx) as f32 * scale, area.min.y + (m.y - miny) as f32 * scale), vec2(m.w as f32 * scale, m.h as f32 * scale)).shrink(2.0);
        let resp = ui.interact(r, egui::Id::unique(("mon", i)), Sense::click()).on_hover_text(format!("{} · {}x{}{}", m.name, m.w, m.h, m.hz.map(|h| format!(" @ {h} Hz")).unwrap_or_default()));
        let active = i == *selected;
        p.rect_filled(r, 3.0, if active { theme::with_alpha(ACCENT, 40) } else if resp.hovered() { theme::RAISED } else { theme::with_alpha(HAIRLINE, 120) });
        p.rect_stroke(r, 3.0, egui::Stroke::new(1.0, if active { ACCENT } else { TEXT_3 }), egui::StrokeKind::Inside);
        p.text(r.center(), Align2::CENTER_CENTER, format!("{}", i + 1), theme::mono(12.0), if active { ACCENT } else { TEXT_2 });
        if resp.clicked() && !active {
            *selected = i;
            changed = true;
        }
    }
    changed
}

fn display_section(ui: &mut egui::Ui, settings: &mut Settings, stats: &Stats, a: &mut Actions) {
    section_header(ui, "Display", None, None);
    small_caps(ui, "Monitor");
    let mut sel = settings.monitor;
    if monitor_diagram(ui, &stats.monitors, &mut sel) {
        settings.monitor = sel;
    }
    if let Some(m) = stats.monitors.get(settings.monitor) {
        hint(ui, &format!("{}: {} · {}x{}{}", settings.monitor + 1, m.name, m.w, m.h, m.hz.map(|h| format!(" @ {h} Hz")).unwrap_or_default()));
    }
    ui.horizontal(|ui| {
        if ghost_button(ui, if stats.fullscreen { "Exit fullscreen (F11)" } else { "Fullscreen there (F11)" }, false).clicked() {
            a.toggle_fullscreen = true;
        }
    });
    toggle_row(ui, "Start fullscreen on it", &mut settings.start_fullscreen);

    ui.add_space(8.0);
    small_caps_help(ui, "Cast to a TV · experimental", "Mirrors this PC to a Roku or any Miracast TV through Windows (Win+K). Play Spotify on this PC, not with Spotify Connect: the sound travels with the picture, and a soundbar on the TV gets it too.");
    match &stats.cast {
        None => {
            if ghost_button(ui, "Cast to a TV…", false).clicked() {
                a.cast = true;
            }
        }
        Some(CastView::Waiting { secs }) => {
            ui.label(egui::RichText::new("Pick the TV in the Windows panel…").color(theme::WARN));
            hint(ui, "If the TV shows the same picture as this screen, press Win+P and choose Extend so it becomes its own display. It will appear in the monitor list above.");
            ui.horizontal(|ui| {
                if ghost_button(ui, "Open the panel again", false).clicked() {
                    a.cast = true;
                }
                if ui.add(egui::Button::new(egui::RichText::new(format!("Stop waiting ({secs} s)")).size(11.0).color(TEXT_2)).frame(false)).clicked() {
                    a.cast_cancel = true;
                }
            });
        }
        Some(CastView::Found { monitor }) => {
            let name = stats.monitors.get(*monitor).map(|m| format!("{} · {}x{}", m.name, m.w, m.h)).unwrap_or_default();
            ui.label(egui::RichText::new(format!("TV connected as display {}", monitor + 1)).color(ACCENT));
            hint(ui, &name);
            ui.horizontal(|ui| {
                if ghost_button(ui, "Fullscreen on the TV", true).clicked() {
                    a.fullscreen_on = Some(*monitor);
                }
                if ui.add(egui::Button::new(egui::RichText::new("Done").size(11.0).color(TEXT_2)).frame(false)).clicked() {
                    a.cast_cancel = true;
                }
            });
            hint(ui, "Wireless displays run 100–300 ms behind. If the beat lands late on the TV, raise Audio delay in Sync.");
        }
        Some(CastView::Failed(e)) => {
            ui.label(egui::RichText::new("Could not open the Windows cast panel").color(ERROR));
            hint(ui, &format!("{e}. Press Win+K instead, then pick the TV."));
            if ghost_button(ui, "Try again", false).clicked() {
                a.cast = true;
            }
        }
    }

    ui.add_space(8.0);
    small_caps(ui, "Frames");
    slider_row(ui, "Frame cap", &mut settings.fps_cap, 0..=240, |v| if v == 0.0 { "VSync".into() } else { format!("{v:.0} fps") }, false);
    toggle_row(ui, "Low power when hidden / on battery", &mut settings.low_power);
    if let Some(true) = stats.on_battery {
        hint(ui, "On battery now.");
    }
    toggle_row(ui, "Reduce flashing", &mut settings.reduce_flashing);
    if settings.reduce_flashing {
        slider_row(ui, "Brighten limit", &mut settings.flash_rise, 0.5..=8.0, |v| format!("{v:.1}×/s"), false).on_hover_text("How fast the picture may brighten between frames. For photosensitive viewers; on by default.");
    }

    ui.add_space(8.0);
    small_caps(ui, "Chrome");
    toggle_row(ui, "Auto-hide bar and strip (3 s)", &mut settings.chrome_autohide);
    toggle_row(ui, "Show what's playing (N)", &mut settings.show_now_playing);
    if settings.show_now_playing {
        toggle_row(ui, "Track-change toast", &mut settings.toast);
    }
    ui.add_space(8.0);
    small_caps(ui, "Developer");
    toggle_row(ui, "Show meters", &mut settings.developer);
    if ghost_button(ui, "Run the welcome steps again", false).clicked() {
        a.rerun_first_run = true;
    }
    hint(ui, &format!("settings: {}", stats.settings_path));
}

/// What the scene costs, measured: GPU time per layer, visual and effect
/// (timestamps), CPU time per frame and per phase, and the machine's load
/// (Windows counters). For designing scenes that run on one ordinary PC.
fn performance_section(ui: &mut egui::Ui, settings: &Settings, stats: &Stats) {
    use crate::gpu_timer::Part;
    section_header(ui, "Performance", None, None);
    let g = &stats.gpu;
    // A label left, a value right, a faint fill behind for a share of a total.
    let row = |ui: &mut egui::Ui, indent: f32, label: &str, value: String, share: Option<f32>, colour: Color32, help: Option<&str>| {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
        let p = ui.painter();
        if let Some(f) = share {
            let w = (rect.width() - indent) * f.clamp(0.0, 1.0);
            p.rect_filled(Rect::from_min_size(pos2(rect.min.x + indent - 4.0, rect.min.y + 1.0), vec2(w.max(2.0), rect.height() - 2.0)), 3.0, theme::with_alpha(colour, 38));
        }
        p.text(pos2(rect.min.x + indent, rect.center().y), Align2::LEFT_CENTER, label, theme::sans(12.5), if indent > 0.0 { TEXT_2 } else { TEXT });
        p.text(pos2(rect.max.x - 2.0, rect.center().y), Align2::RIGHT_CENTER, value, theme::mono(11.5), TEXT);
        if let Some(h) = help {
            resp.on_hover_text(h);
        }
    };
    let pct = |v: f32, total: f32| if total > 0.0 { format!("{}  {:>3.0}%", ms(v), v / total * 100.0) } else { ms(v) };

    small_caps(ui, "Machine");
    row(ui, 0.0, "Frame rate", format!("{:.0} fps", stats.fps), None, TEXT_3, Some("Frames drawn per second, capped by the display's refresh (vsync) or the frame cap in Display."));
    match g.usage {
        Some(u) => {
            row(ui, 0.0, "GPU, this app", format!("{:.0}%", u.gpu_app), Some(u.gpu_app / 100.0), ACCENT, Some("Share of the GPU's busiest engine this app uses, as Task Manager counts it. The GPU fans follow this."));
            row(ui, 0.0, "GPU, everything", format!("{:.0}%", u.gpu_all), Some(u.gpu_all / 100.0), TEXT_3, Some("The whole GPU, every program included."));
            row(ui, 0.0, "CPU, this app", format!("{:.2} of {} cores", u.cpu_cores, u.cores), Some(u.cpu_cores / u.cores.max(1) as f32), ACCENT, Some("CPU time this app uses per second, every thread included (audio capture, analysis, drawing). 1.00 is one core flat out."));
        }
        None => hint(ui, "Machine load appears a second after start (Windows performance counters)."),
    }
    ui.add_space(8.0);
    small_caps(ui, "One frame");
    if g.timing {
        let headroom = if g.frame_ms > 0.05 { format!("{}   (alone: {:.0} fps)", ms(g.frame_ms), 1000.0 / g.frame_ms) } else { ms(g.frame_ms) };
        row(ui, 0.0, "GPU", headroom, None, TEXT_3, Some("Time the GPU spends drawing one frame, measured with timestamps; in brackets the frame rate the GPU alone would allow."));
    }
    let cpu_total = g.cpu_ms.max(1e-3);
    let alone = if g.cpu_ms > 0.05 { format!("{}   (alone: {:.0} fps)", ms(g.cpu_ms), 1000.0 / g.cpu_ms) } else { ms(g.cpu_ms) };
    row(ui, 0.0, "CPU, main thread", alone, None, TEXT_3, Some("Time the main thread spends on one frame, not counting the wait for the display. Whichever of GPU and CPU is larger sets the frame rate."));
    for (k, (label, help)) in [
        ("Prepare", "Audio and analysis results, track changes, tray and window events."),
        ("Scene", "Updating every layer's visual and effects and recording their GPU work (particles, sorting, uploads)."),
        ("Panel and bar", "Laying out and drawing the interface; zero while it is hidden (H)."),
        ("Submit", "Handing the frame to the GPU driver."),
    ]
    .iter()
    .enumerate()
    {
        row(ui, 14.0, label, pct(g.cpu_phase[k], cpu_total), Some(g.cpu_phase[k] / cpu_total), theme::layer_hue(1), Some(help));
    }
    if !g.timing {
        hint(ui, "This GPU cannot time its passes, so the per-layer breakdown is not available.");
        return;
    }
    ui.add_space(8.0);
    small_caps(ui, "Where the GPU time goes");
    let total = g.frame_ms.max(1e-3);
    for i in 0..settings.layer_count() {
        let t = g.layer(i);
        if t <= 0.0 {
            continue;
        }
        let l = settings.layer(i);
        let hue = theme::layer_hue(i);
        row(ui, 0.0, &format!("Layer {} · {}", i + 1, crate::visuals::short(&l.visual)), pct(t, total), Some(t / total), hue, None);
        if let Some(v) = g.part(Part::Visual(i as u8)) {
            row(ui, 14.0, crate::visuals::short(&l.visual), pct(v, total), Some(v / total), hue, Some(crate::visuals::summary(&l.visual)));
        }
        for (j, m) in l.modifiers.iter().enumerate() {
            if let Some(v) = g.part(Part::Effect(i as u8, j as u8)) {
                row(ui, 14.0, m.name(), pct(v, total), Some(v / total), hue, Some(m.summary()));
            }
        }
        if let Some(v) = g.part(Part::Blend(i as u8)) {
            row(ui, 14.0, "Levelling and blend", pct(v, total), Some(v / total), hue, Some("Measuring the layer's brightness and laying it onto the layers below."));
        }
    }
    for (part, label) in [(Part::Diffusion, "Diffusion"), (Part::Composite, "Composite"), (Part::Picture, "Picture"), (Part::Interface, "Panel and bar")] {
        if let Some(v) = g.part(part) {
            row(ui, 0.0, label, pct(v, total), Some(v / total), TEXT_3, None);
        }
    }
    hint(ui, &format!("Measured every frame and smoothed over about a second, at {}x{} ({:.1} megapixels). Every GPU pass costs in proportion to the pixels it covers, so fullscreen on a bigger display costs more. Effects resting in the director's pool cost nothing until they are live. Usually the heaviest: Fractal, the Black hole, Ribbons with many particles.", g.size.0, g.size.1, g.size.0 as f32 * g.size.1 as f32 / 1e6));
}

fn meters_section(ui: &mut egui::Ui, f: &FeatureFrame, stats: &Stats) {
    section_header(ui, "Meters", None, None);
    hint(ui, &format!("{:.0} fps · {:.0}k pts/s · {} Hz · t={:.0}s", stats.fps, stats.points_per_sec / 1000.0, stats.sample_rate, f.time_s));
    ui.horizontal(|ui| {
        light(ui, f.beat_pulse, Color32::from_rgb(255, 220, 90));
        ui.label(egui::RichText::new(format!("{:.1} BPM · Beat {}", f.bpm, f.beat_count)).font(theme::mono(12.0)));
    });
    meter(ui, "Confidence", f.beat_confidence);
    meter(ui, "Phase", f.beat_phase);
    ui.horizontal(|ui| {
        ui.label("Onsets");
        for (g, name) in ["Low", "Mid", "High", "All"].iter().enumerate() {
            light(ui, f.onset_pulse[g], Color32::from_rgb(120, 200, 255));
            ui.small(*name);
        }
    });
    ui.add_space(8.0);
    ui.label(egui::RichText::new(format!("{:.1} LUFS-M · {:.1} LUFS-S{}{}", f.lufs_m, f.lufs_s, if f.quiet { " · Quiet" } else { "" }, if f.silent { " · Silent" } else { "" })).font(theme::mono(12.0)));
    meter(ui, "RMS", f.rms * 4.0);
    meter(ui, "Bass", f.bass * 0.5);
    meter(ui, "Mid", f.mid * 0.5);
    meter(ui, "Treble", f.treb * 0.5);
    meter(ui, "Width", f.stereo_width);
    meter(ui, "Trend", f.energy_trend * 0.5 + 0.5);
    ui.label(egui::RichText::new(format!("Centroid {:.0} Hz · Peak {:.2}", f.centroid_hz, f.peak)).font(theme::mono(12.0)));
    bars(ui, &f.bands, 40.0, Color32::from_rgb(110, 220, 150), None);
    ui.add_space(8.0);
    ui.label(egui::RichText::new(format!("dominant {}", NOTE_NAMES[f.key_class as usize % 12])).font(theme::mono(12.0)));
    bars(ui, &f.chroma, 40.0, Color32::from_rgb(230, 150, 255), Some(&NOTE_NAMES));
}

fn about_section(ui: &mut egui::Ui, stats: &Stats, a: &mut Actions) {
    section_header(ui, "About", None, None);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        widgets::mark(ui.painter(), r.center(), 15.0, ACCENT, true);
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(format!("audioviz {}", crate::VERSION)).font(theme::bold(15.0)));
            ui.label(egui::RichText::new("MIT · © 2026 Gregory Douglas").color(TEXT_2).size(11.5));
        });
    });
    ui.add_space(8.0);
    ui.label(egui::RichText::new("No telemetry. No network, except the button below when you press it.").color(TEXT_2).size(12.0));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let busy = stats.update == UpdateStatus::Checking;
        if ui.add_enabled(!busy, egui::Button::new(if busy { "Checking…" } else { "Check for updates" })).clicked() {
            a.check_updates = true;
        }
        match &stats.update {
            UpdateStatus::Idle | UpdateStatus::Checking => {}
            UpdateStatus::UpToDate(tag) => {
                ui.label(egui::RichText::new(format!("up to date ({tag})")).color(TEXT_2).size(12.0));
            }
            UpdateStatus::Available { tag, url } => {
                if ui.add(egui::Button::new(egui::RichText::new(format!("{tag} available · open")).color(ACCENT)).frame(false)).clicked() {
                    a.open_url = Some(url.clone());
                }
            }
            UpdateStatus::Failed(e) => {
                ui.label(egui::RichText::new(e).color(theme::WARN).size(11.5));
            }
        }
    });
    hint(ui, "Fetches the latest release tag from GitHub, once, when pressed.");
    ui.add_space(10.0);
    small_caps(ui, "Links");
    for (label, url) in [("Releases", "https://github.com/gregodouglas/audioviz/releases"), ("Privacy", "https://github.com/gregodouglas/audioviz/blob/main/PRIVACY.md"), ("Report a problem", "https://github.com/gregodouglas/audioviz/issues")] {
        if ui.add(egui::Button::new(egui::RichText::new(label).color(TEXT)).frame(false)).clicked() {
            a.open_url = Some(url.into());
        }
    }
    ui.add_space(10.0);
    small_caps(ui, "Diagnostics");
    ui.label(egui::RichText::new(&stats.diagnostics).font(theme::mono(10.5)).color(TEXT_2));
    if ghost_button(ui, "Copy diagnostics", false).clicked() {
        a.copy_diagnostics = true;
    }
    hint(ui, "Paste this into a bug report.");
    if let Some(err) = &stats.shader_error {
        ui.add_space(8.0);
        ui.colored_label(ERROR, format!("shader error:\n{err}"));
    }
    ui.add_space(10.0);
    small_caps(ui, "Shortcuts");
    for (k, d) in crate::overlays::SHORTCUTS {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(*k).font(theme::mono(11.0)).color(TEXT));
            ui.label(egui::RichText::new(*d).color(TEXT_2).size(11.5));
        });
    }
}

fn meter(ui: &mut egui::Ui, label: &str, v: f32) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("{label:>10}")).font(theme::mono(11.0)).color(TEXT_2));
        ui.add(egui::ProgressBar::new(v.clamp(0.0, 1.0)).desired_width(180.0).desired_height(6.0));
    });
}

fn light(ui: &mut egui::Ui, v: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let a = (v.clamp(0.0, 1.0) * 255.0) as u8;
    ui.painter().circle_filled(rect.center(), 6.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a.max(25)));
}

fn bars(ui: &mut egui::Ui, values: &[f32], height: f32, color: Color32, labels: Option<&[&str; 12]>) {
    let n = values.len().max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height + if labels.is_some() { 12.0 } else { 0.0 }), Sense::hover());
    let painter = ui.painter_at(rect);
    let w = rect.width() / n;
    let bottom = rect.top() + height;
    for (i, b) in values.iter().enumerate() {
        let h = b.clamp(0.0, 1.0) * height;
        let x0 = rect.left() + i as f32 * w;
        painter.rect_filled(Rect::from_min_max(pos2(x0 + 1.0, bottom - h), pos2(x0 + w - 1.0, bottom)), 0.0, color);
        if let Some(l) = labels {
            painter.text(pos2(x0 + w * 0.5, bottom + 6.0), Align2::CENTER_CENTER, l[i % 12], egui::FontId::proportional(9.0), TEXT_2);
        }
    }
}

#[cfg(test)]
mod picker_tests {
    use super::*;

    #[test]
    fn every_effect_is_in_exactly_one_picker_group() {
        for (name, _) in Modifier::KINDS.iter() {
            let n = FX_GROUPS.iter().flat_map(|(_, names)| names.iter()).filter(|k| *k == name).count();
            assert_eq!(n, 1, "{name}");
        }
        let total: usize = FX_GROUPS.iter().map(|(_, n)| n.len()).sum();
        assert_eq!(total, Modifier::KINDS.len());
    }
}
