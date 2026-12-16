use crate::profiles::{self, Profile};
use crate::protocol::*;
use crate::update::{format_version, Release};
use crate::updater;
use eframe::egui::{
    self, ecolor::Hsva, vec2, Align, Color32, Layout, Rect, RichText, Rounding,
    Sense, Stroke,
};
use std::sync::{Arc, Mutex};

// ---------- Palette ----------
const BG: Color32 = Color32::from_rgb(13, 14, 19);
const PANEL: Color32 = Color32::from_rgb(21, 23, 31);
const CARD: Color32 = Color32::from_rgb(28, 31, 42);
const CARD_HOVER: Color32 = Color32::from_rgb(36, 40, 54);
const BORDER: Color32 = Color32::from_rgb(45, 49, 66);
const ACCENT: Color32 = Color32::from_rgb(132, 94, 255);
const TEXT_DIM: Color32 = Color32::from_rgb(140, 146, 168);
const OK: Color32 = Color32::from_rgb(64, 214, 140);
const BAD: Color32 = Color32::from_rgb(255, 92, 112);
const KEY_OFF: Color32 = Color32::from_rgb(30, 33, 44);

pub fn run() -> anyhow::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([900.0, 720.0])
        .with_min_inner_size([720.0, 640.0])
        .with_title("REM83 LED");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "REM83 LED",
        options,
        Box::new(|cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.extreme_bg_color = PANEL;
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = ACCENT;
    let r = Rounding::same(8.0);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = r;
    }
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.hovered.weak_bg_fill = CARD_HOVER;
    v.widgets.hovered.bg_fill = CARD_HOVER;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals = v;
    style.spacing.item_spacing = vec2(8.0, 8.0);
    style.spacing.button_padding = vec2(12.0, 6.0);
    ctx.set_style(style);
}

// ---------- Effect simulation for the preview ----------

fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

/// Approximate color of a key. `x`, `y` normalized 0..1, `t` in seconds.
fn effect_color(mode: u8, p: ModeParams, x: f32, y: f32, key: u32, t: f32) -> Color32 {
    if mode == 0 || p.brightness == 0 {
        return KEY_OFF;
    }
    let sp = 0.25 + p.speed as f32 * 0.35;
    let tt = t * sp;
    let fixed = COLORS.get(p.color as usize).map(|(_, [r, g, b])| Hsva::from(Color32::from_rgb(*r, *g, *b)));
    let base_hue = |h: f32| -> (f32, f32) {
        match fixed {
            Some(c) => (c.h, c.s),
            None => (h.rem_euclid(1.0), 0.85),
        }
    };
    let dx = x - 0.5;
    let dy = (y - 0.5) * 0.4;
    let dist = (dx * dx + dy * dy).sqrt();

    let (hue, sat, val) = match mode {
        1 => { let (h, s) = base_hue(x * 0.9); (h, s, 1.0) }
        2 => { let (h, s) = base_hue(tt * 0.15); (h, s, 0.15 + 0.85 * (0.5 + 0.5 * (tt * 2.5).sin())) }
        3 | 0x0B => { let (h, s) = base_hue(x - tt * 0.5); (h, s, 1.0) }
        6 | 0x0F | 0x12 => {
            let ang = dy.atan2(dx) / std::f32::consts::TAU;
            let (h, s) = base_hue(ang + tt * 0.4 + if mode == 0x12 { dist } else { 0.0 });
            (h, s, 1.0)
        }
        0x10 => { let (h, s) = base_hue(y * 0.6 - tt * 0.5); (h, s, 1.0) }
        5 | 8 | 0x0C => {
            let slot = (tt * 3.0) as u32;
            let phase = (tt * 3.0).fract();
            let lit = hash(key, slot) > 0.82;
            let (h, s) = base_hue(hash(key, slot + 7));
            (h, s, if lit { 1.0 - phase } else { 0.06 })
        }
        7 | 0x11 | 0x13 => {
            let w = (dist * 14.0 - tt * 6.0).sin() * 0.5 + 0.5;
            let (h, s) = base_hue(dist * 1.5 - tt * 0.3);
            (h, s, w.powf(2.0))
        }
        0x0D => { let (h, s) = base_hue(x - tt * 0.3); (h, s, 0.5 + 0.5 * (x * 12.0 - tt * 5.0).sin()) }
        4 | 9 | 0x0A | 0x0E => {
            let pos = (tt * 0.6).rem_euclid(1.3) - 0.15;
            let d = (x - pos).abs();
            let (h, s) = base_hue(x + tt * 0.2);
            (h, s, (1.0 - d * 6.0).clamp(0.05, 1.0))
        }
        _ => { let (h, s) = base_hue(x + y * 0.3 - tt * 0.4); (h, s, 1.0) }
    };
    let bright = p.brightness as f32 / 4.0;
    let c = Color32::from(Hsva::new(hue, sat, (val * bright).clamp(0.0, 1.0), 1.0));
    lerp(KEY_OFF, c, (val * bright).clamp(0.0, 1.0).max(0.25))
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// 75% layout (widths in key units; 16 per row).
const LAYOUT: &[&[f32]] = &[
    &[1.0; 16],
    &[1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 2., 1.],
    &[1.5, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.5, 1.],
    &[1.75, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 2.25, 1.],
    &[2.25, 1., 1., 1., 1., 1., 1., 1., 1., 1., 1., 1.75, 1., 1.],
    &[1.25, 1.25, 1.25, 6.25, 1., 1., 1., 1., 1., 1.],
];

fn draw_keyboard(ui: &mut egui::Ui, mode: u8, p: ModeParams, t: f32, height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(16.0), PANEL);
    painter.rect_stroke(rect, Rounding::same(16.0), Stroke::new(1.0_f32, BORDER));

    let pad = 18.0;
    let inner = rect.shrink(pad);
    let unit = (inner.width() / 16.0).min(inner.height() / 6.0);
    let kb_w = unit * 16.0;
    let kb_h = unit * 6.0;
    let origin = inner.center() - vec2(kb_w, kb_h) / 2.0;
    let gap = (unit * 0.1).max(2.0);

    // Soft glow around the keyboard + dark case
    let case = Rect::from_min_size(origin, vec2(kb_w, kb_h)).expand(8.0);
    if mode != 0 && p.brightness > 0 {
        let glow = effect_color(mode, p, 0.5, 0.5, 999, t);
        for i in 1..=4 {
            let a = 0.05 / i as f32;
            painter.rect_filled(case.expand(i as f32 * 5.0), Rounding::same(14.0 + i as f32 * 5.0), glow.gamma_multiply(a));
        }
    }
    painter.text(
        rect.left_bottom() + vec2(14.0, -10.0),
        egui::Align2::LEFT_BOTTOM,
        "Approximate preview",
        egui::FontId::proportional(11.0),
        TEXT_DIM,
    );
    painter.rect_filled(case, Rounding::same(12.0), Color32::from_rgb(17, 18, 24));
    painter.rect_stroke(case, Rounding::same(12.0), Stroke::new(1.0_f32, BORDER));

    let mut key = 0u32;
    for (row, widths) in LAYOUT.iter().enumerate() {
        let mut x = 0.0;
        for w in *widths {
            let r = Rect::from_min_size(
                origin + vec2(x * unit, row as f32 * unit),
                vec2(w * unit, unit),
            )
            .shrink(gap / 2.0);
            let nx = (x + w / 2.0) / 16.0;
            let ny = (row as f32 + 0.5) / 6.0;
            let c = effect_color(mode, p, nx, ny, key, t);
            painter.rect_filled(r, Rounding::same(unit * 0.16), c);
            painter.rect_filled(
                r.shrink(unit * 0.12).translate(vec2(0.0, -unit * 0.04)),
                Rounding::same(unit * 0.12),
                lerp(c, Color32::BLACK, 0.18),
            );
            x += w;
            key += 1;
        }
    }
}

// ---------- App ----------

struct App {
    kb: Option<Keyboard>,
    cfg: Option<LightingConfig>,
    mode: u8,
    params: ModeParams,
    applied: (u8, ModeParams),
    backed_up: bool,
    status: (String, bool),
    update: Arc<Mutex<UpdateState>>,
    /// Status messages from the update thread, shown in the status bar.
    update_msg: Arc<Mutex<Option<(String, bool)>>>,
    auto_check: bool,
    profiles: Vec<Profile>,
    /// Why `profiles.txt` could not be read. Saving is then disabled, so the file is not overwritten.
    profiles_error: Option<String>,
    /// Name typed for a new profile.
    new_profile: String,
    /// The name field is shown: `Some(true)` on the frame it appears (to focus it).
    naming: Option<bool>,
    /// Height of the apply button and its note, from the last frame.
    footer_height: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum UpdateState {
    Idle,
    Checking,
    Available(Release),
    Installing(Release),
}

impl App {
    fn new() -> Self {
        let p = ModeParams { brightness: 4, speed: 2, color: RAINBOW };
        let mut app = Self {
            kb: None,
            cfg: None,
            mode: 3,
            params: p,
            applied: (3, p),
            backed_up: false,
            status: (String::new(), true),
            update: Arc::new(Mutex::new(UpdateState::Idle)),
            update_msg: Arc::new(Mutex::new(None)),
            auto_check: updater::auto_check(),
            profiles: Vec::new(),
            profiles_error: None,
            new_profile: String::new(),
            naming: None,
            footer_height: 0.0,
        };
        match profiles::load() {
            Ok(list) => app.profiles = list,
            Err(e) => app.profiles_error = Some(format!("{e:#}")),
        }
        app.connect();
        if app.auto_check {
            app.check_updates(false);
        }
        app
    }

    /// Looks for a newer release in the background. `manual` reports "up to date" and errors
    /// too; the automatic check at start-up stays quiet unless there is something new.
    fn check_updates(&self, manual: bool) {
        let (state, msg) = (self.update.clone(), self.update_msg.clone());
        {
            let mut s = state.lock().unwrap();
            if matches!(*s, UpdateState::Checking | UpdateState::Installing(_)) {
                return;
            }
            *s = UpdateState::Checking;
        }
        std::thread::spawn(move || {
            let result = updater::check();
            let next = match &result {
                Ok(Some(r)) => UpdateState::Available(r.clone()),
                _ => UpdateState::Idle,
            };
            *state.lock().unwrap() = next;
            let report = match result {
                Ok(Some(r)) => Some((format!("Version {} is available", format_version(r.version)), true)),
                Ok(None) if manual => Some((format!("REM83 LED {} is up to date", env!("CARGO_PKG_VERSION")), true)),
                Err(e) if manual => Some((format!("Could not check for updates: {e}"), false)),
                _ => None,
            };
            if report.is_some() {
                *msg.lock().unwrap() = report;
            }
        });
    }

    fn install_update(&self, r: Release) {
        let (state, msg) = (self.update.clone(), self.update_msg.clone());
        *state.lock().unwrap() = UpdateState::Installing(r.clone());
        std::thread::spawn(move || match updater::install(&r) {
            // The installer or the new exe takes over from here.
            Ok(()) => std::process::exit(0),
            Err(e) => {
                *state.lock().unwrap() = UpdateState::Available(r);
                *msg.lock().unwrap() = Some((format!("Update failed: {e}"), false));
            }
        });
    }

    fn update_badge(&mut self, ui: &mut egui::Ui) {
        let state = self.update.lock().unwrap().clone();
        match state {
            UpdateState::Available(r) => {
                let label = format!("⬆  Update to {}", format_version(r.version));
                let btn = egui::Button::new(RichText::new(label).strong().color(Color32::WHITE)).fill(ACCENT);
                let how = if updater::installed() { "runs the installer" } else { "replaces this exe" };
                if ui.add(btn).on_hover_text(format!("Downloads the release, checks its checksum, {how} and restarts")).clicked() {
                    self.install_update(r.clone());
                }
                ui.hyperlink_to("What's new", r.page_url());
            }
            UpdateState::Installing(r) => {
                ui.spinner();
                ui.label(RichText::new(format!("Updating to {}…", format_version(r.version))).color(TEXT_DIM));
            }
            UpdateState::Idle | UpdateState::Checking => {}
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, ok: bool) {
        self.status = (msg.into(), ok);
    }

    fn connect(&mut self) {
        self.cfg = None;
        let result = Keyboard::open().and_then(|kb| {
            let cfg = kb.read_lighting()?;
            cfg.validate()?;
            Ok((kb, cfg))
        });
        match result {
            Ok((kb, cfg)) => {
                self.mode = cfg.mode();
                if let Some(p) = cfg.params(self.mode) {
                    self.params = p;
                }
                self.applied = (self.mode, self.params);
                self.set_status(format!("Keyboard ready · current effect: {}", mode_name(self.mode)), true);
                self.kb = Some(kb);
                self.cfg = Some(cfg);
            }
            Err(e) => {
                self.kb = None;
                self.set_status(format!("{e:#}"), false);
            }
        }
    }

    fn apply(&mut self) {
        let Some(kb) = &self.kb else { return };
        // Read the block again right before writing: the effect may have been changed on the
        // keyboard itself (Fn shortcuts) since we connected, and that must not be reverted.
        let mut cfg = match kb.read_lighting().and_then(|c| c.validate().map(|()| c)) {
            Ok(c) => c,
            Err(e) => {
                self.set_status(format!("Could not read the keyboard; nothing was written: {e:#}"), false);
                return;
            }
        };
        if !self.backed_up {
            if let Err(e) = save_backup(&cfg) {
                self.set_status(format!("Could not save the backup; nothing was written: {e}"), false);
                return;
            }
            self.backed_up = true;
        }
        cfg.set_mode(self.mode);
        cfg.set_params(self.mode, self.params);
        let result = kb.write_lighting(&cfg);
        self.cfg = Some(cfg);
        match result {
            Ok(()) => {
                self.applied = (self.mode, self.params);
                self.set_status(format!("Applied: {}", mode_name(self.mode)), true);
            }
            Err(e) => self.set_status(format!("Write error: {e:#}"), false),
        }
    }

    fn restore(&mut self) {
        let path = backup_dir().join("original.bin");
        let result = load_backup(&path).and_then(|cfg| match &self.kb {
            Some(kb) => {
                // Keep what is being replaced, so a restore can be undone too.
                let current = kb.read_lighting()?;
                current.validate()?;
                save_backup(&current)?;
                kb.write_lighting(&cfg)
            }
            None => anyhow::bail!("keyboard not connected"),
        });
        match result {
            Ok(()) => {
                self.connect();
                self.set_status("Original settings restored", true);
            }
            Err(e) => self.set_status(format!("Could not restore: {e:#}"), false),
        }
    }

    /// Saves the selected effect and settings under the typed name.
    fn save_profile(&mut self) {
        let name = match profiles::validate_name(&self.new_profile) {
            Ok(n) => n,
            Err(e) => return self.set_status(format!("{e}"), false),
        };
        // `update` reloads the file under a lock, so profiles saved from the command line
        // since start-up are kept (and now shown).
        let profile = Profile { name: name.clone(), mode: self.mode, params: self.params };
        match profiles::update(|list| Ok(profiles::upsert(list, profile))) {
            Ok((replaced, list)) => {
                self.profiles = list;
                self.new_profile.clear();
                let verb = if replaced { "Updated" } else { "Saved" };
                self.set_status(format!("{verb} profile \"{name}\""), true);
            }
            Err(e) => self.set_status(format!("Could not save the profile: {e:#}"), false),
        }
    }

    fn delete_profile(&mut self, name: &str) {
        match profiles::update(|list| Ok(profiles::remove(list, name))) {
            Ok((_, list)) => {
                self.profiles = list;
                self.set_status(format!("Deleted profile \"{name}\""), true);
            }
            Err(e) => self.set_status(format!("Could not delete the profile: {e:#}"), false),
        }
    }

    /// Saved profiles as chips (click to select, right-click to update or delete) and, at the
    /// right, a button to save the current selection as a new one.
    fn profiles_bar(&mut self, ui: &mut egui::Ui) {
        section_label(ui, "PROFILES");
        if let Some(e) = &self.profiles_error {
            ui.label(RichText::new("Profiles could not be read").size(12.0).color(BAD)).on_hover_text(e);
            return;
        }
        let save_w = if self.naming.is_some() { 330.0 } else { 140.0 };
        let mut load = None;
        let mut update = None;
        let mut delete = None;
        let chips_w = (ui.available_width() - save_w - 8.0).max(0.0);
        ui.allocate_ui_with_layout(vec2(chips_w, 28.0), Layout::left_to_right(Align::Center), |ui| {
            if self.profiles.is_empty() {
                ui.label(RichText::new("Save the current settings to switch back to them in one click").size(12.0).color(TEXT_DIM));
            }
            egui::ScrollArea::horizontal().id_salt("profiles").show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for p in &self.profiles {
                        let active = self.cfg.is_some() && (p.mode, p.params) == (self.mode, self.params);
                        let chip = egui::Button::new(RichText::new(&p.name).size(12.5).color(if active { Color32::WHITE } else { Color32::from_gray(215) }))
                            .fill(if active { Color32::from_rgb(40, 34, 70) } else { CARD })
                            .stroke(Stroke::new(1.0_f32, if active { ACCENT } else { BORDER }))
                            .rounding(Rounding::same(14.0));
                        let hover = format!("{}\nClick to select it, then Apply changes. Right-click for more.", profiles::describe(p.mode, p.params));
                        let resp = ui.add(chip).on_hover_text(hover);
                        if resp.clicked() {
                            load = Some((p.mode, p.params));
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Update with current settings").clicked() {
                                update = Some(p.name.clone());
                                ui.close_menu();
                            }
                            if ui.button("Delete").clicked() {
                                delete = Some(p.name.clone());
                                ui.close_menu();
                            }
                        });
                    }
                });
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if self.naming.is_none() {
                let btn = egui::Button::new(RichText::new("+  Save as profile").size(12.5));
                if ui.add(btn).on_hover_text("Saves the selected effect and settings under a name").clicked() {
                    self.naming = Some(true);
                    self.new_profile.clear();
                }
                return;
            }
            let cancel = ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            let can_save = !self.new_profile.trim().is_empty();
            let label = if profiles::find(&self.profiles, &self.new_profile).is_some() { "Replace" } else { "Save" };
            let save = ui.add_enabled(can_save, egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(ACCENT)).clicked();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.new_profile)
                    .hint_text("Profile name")
                    .char_limit(profiles::MAX_NAME_LEN)
                    .desired_width(160.0),
            );
            // Focus the field when it appears.
            if self.naming == Some(true) {
                resp.request_focus();
                self.naming = Some(false);
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if can_save && (save || enter) {
                self.save_profile();
                self.naming = None;
            } else if cancel {
                self.naming = None;
                self.new_profile.clear();
            }
        });

        if let Some((mode, params)) = load {
            self.mode = mode;
            self.params = params;
        }
        if let Some(name) = update {
            self.new_profile = name;
            self.save_profile();
        }
        if let Some(name) = delete {
            self.delete_profile(&name);
        }
    }

    fn dirty(&self) -> bool {
        self.cfg.is_some() && self.applied != (self.mode, self.params)
    }

    fn header(&mut self, ui: &mut egui::Ui, t: f32) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("REM83 LED").size(24.0).strong().color(Color32::WHITE));
                // Animated rainbow line under the title
                let (r, _) = ui.allocate_exact_size(vec2(120.0, 3.0), Sense::hover());
                let n = 30;
                for i in 0..n {
                    let w = r.width() / n as f32;
                    let rr = Rect::from_min_size(r.min + vec2(i as f32 * w, 0.0), vec2(w + 0.5, 3.0));
                    let c = Color32::from(Hsva::new((i as f32 / n as f32 - t * 0.1).rem_euclid(1.0), 0.8, 1.0, 1.0));
                    ui.painter().rect_filled(rr, Rounding::ZERO, c);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("⟳  Reconnect").clicked() {
                    self.connect();
                }
                let (txt, col) = if self.cfg.is_some() { ("Connected", OK) } else { ("Disconnected", BAD) };
                ui.label(RichText::new(txt).color(col).strong());
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                let pulse = 0.6 + 0.4 * (t * 3.0).sin().abs();
                ui.painter().circle_filled(r.center(), 6.0, col.gamma_multiply(0.25 * pulse));
                ui.painter().circle_filled(r.center(), 4.0, col);
                ui.add_space(12.0);
                self.update_badge(ui);
            });
        });
    }

    /// Effect tiles in a scrollable grid, on a panel `height` tall.
    fn effects_grid(&mut self, ui: &mut egui::Ui, t: f32, height: f32) {
        const GAP: f32 = 8.0;
        panel(ui, height, |ui| egui::ScrollArea::vertical().id_salt("effects").show(ui, |ui| {
            let avail = ui.available_width();
            let cols = ((avail + GAP) / 150.0).floor().max(1.0) as usize;
            let tile_w = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
            egui::Grid::new("grid").spacing(vec2(GAP, GAP)).show(ui, |ui| {
                for (i, (m, name)) in MODES.iter().enumerate() {
                    if self.effect_tile(ui, *m, name, tile_w, t) {
                        self.mode = *m;
                        if let Some(p) = self.cfg.as_ref().and_then(|c| c.params(*m)) {
                            self.params = p;
                        }
                    }
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
        }));
    }

    fn effect_tile(&self, ui: &mut egui::Ui, m: u8, name: &str, w: f32, t: f32) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 58.0), Sense::click());
        let selected = self.mode == m;
        let painter = ui.painter();
        let fill = if selected { Color32::from_rgb(40, 34, 70) } else if resp.hovered() { CARD_HOVER } else { CARD };
        painter.rect_filled(rect, Rounding::same(10.0), fill);
        painter.rect_stroke(
            rect,
            Rounding::same(10.0),
            Stroke::new(if selected { 2.0_f32 } else { 1.0 }, if selected { ACCENT } else { BORDER }),
        );
        painter.text(
            rect.left_top() + vec2(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            name,
            egui::FontId::proportional(13.5),
            if selected { Color32::WHITE } else { Color32::from_gray(215) },
        );
        // Mini preview: strip of 10 "keys"
        let p = if selected { self.params } else { ModeParams { brightness: 4, speed: 2, color: RAINBOW } };
        let n = 10;
        let strip = Rect::from_min_size(rect.left_bottom() + vec2(12.0, -20.0), vec2(w - 24.0, 9.0));
        let kw = strip.width() / n as f32;
        for i in 0..n {
            let r = Rect::from_min_size(strip.min + vec2(i as f32 * kw, 0.0), vec2(kw - 2.0, 9.0));
            let c = effect_color(m, p, (i as f32 + 0.5) / n as f32, 0.5, i as u32 + m as u32 * 31, t);
            painter.rect_filled(r, Rounding::same(2.0), c);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        resp.clicked()
    }

    /// Settings panel, at least `height` tall, with the apply button at the bottom.
    fn settings(&mut self, ui: &mut egui::Ui, height: f32) {
        panel(ui, height, |ui| {
            // The panel's content is at least this tall (set by `panel`).
            let (top, min_height) = (ui.cursor().top(), ui.min_rect().height());
            ui.label(RichText::new(mode_name(self.mode)).size(18.0).strong().color(Color32::WHITE));

            let enabled = self.mode != 0;
            ui.add_enabled_ui(enabled, |ui| {
                ui.label(RichText::new("Brightness").color(TEXT_DIM));
                segmented(ui, &mut self.params.brightness, &["0", "1", "2", "3", "4"]);
                ui.add_space(4.0);
                ui.label(RichText::new("Speed").color(TEXT_DIM));
                segmented(ui, &mut self.params.speed, &["0", "1", "2", "3", "4"]);
                ui.add_space(4.0);
                ui.label(RichText::new("Color").color(TEXT_DIM));
                color_picker(ui, &mut self.params.color);
            });

            ui.add_space(4.0);
            // When there is room, push the button and its note to the bottom of the card.
            let spare = min_height - (ui.cursor().top() - top) - self.footer_height;
            if spare > 0.0 {
                ui.add_space(spare);
            }
            let footer = ui.scope(|ui| {
                let dirty = self.dirty();
                let label = if dirty { "Apply changes" } else { "Applied" };
                let btn = egui::Button::new(RichText::new(label).size(15.0).strong().color(Color32::WHITE))
                    .fill(if dirty { ACCENT } else { CARD })
                    .rounding(Rounding::same(10.0))
                    .min_size(vec2(ui.available_width(), 40.0));
                if ui.add_enabled(self.cfg.is_some(), btn).clicked() {
                    self.apply();
                }
                // Always takes its line, so the button does not move when the note changes.
                let note = match (self.cfg.is_some(), dirty) {
                    (false, _) => " ",
                    (true, true) => "You have unapplied changes",
                    (true, false) => "Stored on the keyboard",
                };
                ui.label(RichText::new(note).size(12.0).color(TEXT_DIM));
            });
            self.footer_height = footer.response.rect.height();
        });
    }
}

/// Bordered panel at least `height` tall (outer size), filling the available width.
fn panel<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    const MARGIN: f32 = 16.0;
    egui::Frame::none()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(14.0))
        .inner_margin(MARGIN)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((height - 2.0 * MARGIN - 1.0).max(0.0));
            add(ui)
        })
        .inner
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(TEXT_DIM).strong());
}

/// One swatch per palette color plus rainbow.
fn color_picker(ui: &mut egui::Ui, value: &mut u8) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let n = COLORS.len() + 1;
        let d = ((ui.available_width() - 6.0 * (n as f32 - 1.0)) / n as f32).min(28.0);
        for c in (0..COLORS.len() as u8).chain([RAINBOW]) {
            let (rect, resp) = ui.allocate_exact_size(vec2(d, d), Sense::click());
            let painter = ui.painter();
            let center = rect.center();
            let r = d / 2.0 - 3.0;
            match COLORS.get(c as usize) {
                Some((_, [red, g, b])) => {
                    painter.circle_filled(center, r, Color32::from_rgb(*red, *g, *b));
                }
                None => {
                    // Rainbow: a ring of hues.
                    for i in 0..24 {
                        let a = i as f32 / 24.0 * std::f32::consts::TAU;
                        let col = Color32::from(Hsva::new(i as f32 / 24.0, 0.85, 1.0, 1.0));
                        painter.circle_filled(center + vec2(a.cos(), a.sin()) * r * 0.6, r * 0.45, col);
                    }
                }
            }
            if *value == c {
                painter.circle_stroke(center, r + 2.5, Stroke::new(2.0_f32, Color32::WHITE));
            } else if resp.hovered() {
                painter.circle_stroke(center, r + 2.5, Stroke::new(1.0_f32, TEXT_DIM));
            }
            if resp.on_hover_text(color_name(c)).clicked() {
                *value = c;
            }
        }
    });
}

fn segmented(ui: &mut egui::Ui, value: &mut u8, labels: &[&str]) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 4.0 * (labels.len() as f32 - 1.0)) / labels.len() as f32;
        for (i, l) in labels.iter().enumerate() {
            let sel = *value as usize == i;
            let btn = egui::Button::new(RichText::new(*l).color(if sel { Color32::WHITE } else { TEXT_DIM }))
                .fill(if sel { ACCENT } else { CARD })
                .min_size(vec2(w, 30.0));
            if ui.add(btn).clicked() {
                *value = i as u8;
            }
        }
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let t = ctx.input(|i| i.time) as f32;
        if let Some(m) = self.update_msg.lock().unwrap().take() {
            self.status = m;
        }
        // The previews are animated: about 30 frames per second, and none while minimized.
        if !ctx.input(|i| i.viewport().minimized.unwrap_or(false)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::none().fill(PANEL).inner_margin(vec2(16.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (msg, ok) = &self.status;
                    ui.label(RichText::new(msg).color(if *ok { TEXT_DIM } else { BAD }));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let checking = *self.update.lock().unwrap() == UpdateState::Checking;
                        ui.menu_button(format!("v{}", env!("CARGO_PKG_VERSION")), |ui| {
                            if ui.add_enabled(!checking, egui::Button::new("Check for updates now")).clicked() {
                                self.check_updates(true);
                                ui.close_menu();
                            }
                            if ui.checkbox(&mut self.auto_check, "Check for updates at start-up").changed() {
                                updater::set_auto_check(self.auto_check);
                            }
                            ui.hyperlink_to("Releases on GitHub", format!("https://github.com/{}/releases", updater::REPO));
                        })
                        .response
                        .on_hover_text("Version and updates");
                        if ui.button("Open backups").on_hover_text(backup_dir().display().to_string()).clicked() {
                            let _ = std::fs::create_dir_all(backup_dir());
                            let _ = std::process::Command::new("explorer").arg(backup_dir()).spawn();
                        }
                        if ui
                            .add_enabled(self.cfg.is_some(), egui::Button::new("Restore original"))
                            .on_hover_text("Writes back the settings the keyboard had before using this app")
                            .clicked()
                        {
                            self.restore();
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(20.0))
            .show(ctx, |ui| {
                self.header(ui, t);
                ui.add_space(12.0);
                draw_keyboard(ui, self.mode, self.params, t, 170.0);
                ui.add_enabled_ui(self.cfg.is_some(), |ui| {
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), 30.0), Layout::left_to_right(Align::Center), |ui| self.profiles_bar(ui));
                });
                ui.add_space(6.0);

                let avail = ui.available_size();
                let right_w = 270.0;
                ui.horizontal_top(|ui| {
                    let down = Layout::top_down(Align::Min);
                    // Both columns: a section label, then content that starts and ends at the
                    // same height.
                    ui.allocate_ui_with_layout(vec2(avail.x - right_w - 12.0, avail.y), down, |ui| {
                        section_label(ui, "EFFECTS");
                        let height = ui.available_height();
                        ui.add_enabled_ui(self.cfg.is_some(), |ui| self.effects_grid(ui, t, height));
                    });
                    ui.allocate_ui_with_layout(vec2(right_w, avail.y), down, |ui| {
                        section_label(ui, "SETTINGS");
                        let height = ui.available_height();
                        egui::ScrollArea::vertical()
                            .id_salt("settings")
                            .show(ui, |ui| ui.add_enabled_ui(self.cfg.is_some(), |ui| self.settings(ui, height)));
                    });
                });
            });
    }
}
