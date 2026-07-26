#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

use eframe::{egui, egui::Color32};
use egui::{
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
    FontId, Key, TextBuffer as _, TextureHandle, Vec2,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{mpsc, Arc},
};

#[path = "notepad_on_top/noe_import.rs"]
mod noe_import;
#[path = "notepad_on_top/noe_hotkey.rs"]
mod noe_hotkey;
#[path = "notepad_on_top/noe_converter.rs"]
mod noe_converter;
#[cfg(target_os = "windows")]
#[path = "notepad_on_top/noe_windows_tray.rs"]
mod noe_windows_tray;
#[cfg(target_os = "windows")]
#[path = "notepad_on_top/noe_windows_instance.rs"]
mod noe_windows_instance;

fn main() -> eframe::Result<()> {
    log_event("process started");
    #[cfg(target_os = "windows")]
    let _instance = match noe_windows_instance::SingleInstance::acquire() {
        Ok(Some(instance)) => instance,
        Ok(None) => {
            noe_windows_instance::focus_existing();
            return Ok(());
        }
        Err(error) => {
            log_event(&format!("single-instance check failed: {error}"));
            return Ok(());
        }
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Notepad of Exile Mini")
        .with_inner_size([640.0, 420.0])
        .with_min_inner_size([220.0, 36.0])
        .with_always_on_top()
        .with_resizable(true)
        .with_decorations(false);
    if let Some(saved) = load_state() {
        if let (Some(w), Some(h)) = (saved.window_size_w, saved.window_size_h) {
            viewport = viewport.with_inner_size([w, h]);
        }
        if let (Some(x), Some(y)) = (saved.window_pos_x, saved.window_pos_y) {
            #[cfg(not(target_os = "windows"))]
            {
                viewport = viewport.with_position([x, y]);
            }
            #[cfg(target_os = "windows")]
            if noe_windows_instance::position_is_visible(
                x,
                y,
                saved.window_size_w.unwrap_or(640.0),
                saved.window_size_h.unwrap_or(420.0),
            ) {
                viewport = viewport.with_position([x, y]);
            }
        }
        if saved.is_maximized {
            viewport = viewport.with_maximized(true);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let result = eframe::run_native(
        "Notepad of Exile Mini",
        options,
        Box::new(|_cc| {
            log_event("window created");
            Box::new(NotepadOnTopApp::default())
        }),
    );
    match &result {
        Ok(()) => log_event("event loop stopped"),
        Err(error) => log_event(&format!("event loop failed: {error:?}")),
    }
    result
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct NoteTab {
    name: String,
    kind: String,
    content: String,
    image_zoom: f32,
    image_fit: bool,
    image_offset_x: f32,
    image_offset_y: f32,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct NotepadOnTopState {
    tabs: Vec<NoteTab>,
    active_tab: usize,
    pin_top: bool,
    window_locked: bool,
    tree_locked: bool,
    menu_hidden: bool,
    hide_tree_labels: bool,
    font_size: f32,
    ui_scale: f32,
    selected_stage: usize,
    window_pos_x: Option<f32>,
    window_pos_y: Option<f32>,
    window_size_w: Option<f32>,
    window_size_h: Option<f32>,
    is_maximized: bool,
    collapsed_mode: bool,
    split_mode: bool,
    expanded_window_size_w: Option<f32>,
    expanded_window_size_h: Option<f32>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct StageEntry {
    title: String,
    gems_text: String,
    image_path: String,
    image_path_plain: String,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct MicroNoEPack {
    build_name: String,
    source_pob: String,
    generated_at: String,
    notes_text: String,
    stages: Vec<StageEntry>,
}

struct NotepadOnTopApp {
    tabs: Vec<NoteTab>,
    active_tab: usize,
    pin_top: bool,
    window_locked: bool,
    tree_locked: bool,
    menu_hidden: bool,
    hide_tree_labels: bool,
    font_size: f32,
    ui_scale: f32,
    selected_stage: usize,
    stage_pack: Option<MicroNoEPack>,
    is_maximized: bool,
    last_image_texture: Option<TextureHandle>,
    last_image_loaded_for: String,
    window_pos_x: Option<f32>,
    window_pos_y: Option<f32>,
    window_size_w: Option<f32>,
    window_size_h: Option<f32>,
    collapsed_mode: bool,
    split_mode: bool,
    peek_until: Option<f64>,
    peek_restore_collapsed: bool,
    import_status: String,
    import_receiver: Option<mpsc::Receiver<noe_import::ImportResult>>,
    focus_hotkey: noe_hotkey::NoeHotkey,
    window_level_applied: bool,
    expanded_window_size_w: Option<f32>,
    expanded_window_size_h: Option<f32>,
    #[cfg(target_os = "windows")]
    windows_tray: Option<noe_windows_tray::WindowsTray>,
    #[cfg(target_os = "windows")]
    windows_exit_requested: bool,
}

impl Default for NoteTab {
    fn default() -> Self {
        Self {
            name: String::new(),
            kind: "text".to_owned(),
            content: String::new(),
            image_zoom: 1.0,
            image_fit: true,
            image_offset_x: 0.0,
            image_offset_y: 0.0,
        }
    }
}

impl Default for NotepadOnTopApp {
    fn default() -> Self {
        if let Some(saved) = load_state() {
            let mut tabs = saved.tabs;
            tabs.retain(|t| t.name != "Passive Tree 2");
            for tab in &mut tabs {
                if tab.name.starts_with("Passive Tree") {
                    tab.name = "Passive Tree".to_owned();
                }
            }
            if let Some(first) = tabs.first_mut() {
                first.name = "Notes".to_owned();
                first.kind = "text".to_owned();
            }
            if tabs.len() < 3 {
                tabs = vec![
                    NoteTab {
                        name: "Notes".to_owned(),
                        kind: "text".to_owned(),
                        content: String::new(),
                        ..Default::default()
                    },
                    NoteTab {
                        name: "Gems".to_owned(),
                        kind: "text".to_owned(),
                        content: String::new(),
                        ..Default::default()
                    },
                    NoteTab {
                        name: "Passive Tree".to_owned(),
                        kind: "image".to_owned(),
                        content: String::new(),
                        ..Default::default()
                    },
                    NoteTab {
                        name: "Notes".to_owned(),
                        kind: "text".to_owned(),
                        content: String::new(),
                        ..Default::default()
                    },
                ];
            } else if tabs.len() >= 4 {
                tabs[3].name = "Notes".to_owned();
                tabs[3].kind = "text".to_owned();
            }
            let active_tab = saved.active_tab.min(tabs.len().saturating_sub(1));
            let mut app = Self {
                tabs,
                active_tab,
                pin_top: saved.pin_top,
                window_locked: saved.window_locked,
                tree_locked: saved.tree_locked,
                menu_hidden: saved.menu_hidden,
                hide_tree_labels: saved.hide_tree_labels,
                font_size: saved.font_size,
                ui_scale: saved.ui_scale,
                selected_stage: saved.selected_stage,
                stage_pack: load_latest_micro_noe_pack(),
                is_maximized: saved.is_maximized,
                last_image_texture: None,
                last_image_loaded_for: String::new(),
                window_pos_x: saved.window_pos_x,
                window_pos_y: saved.window_pos_y,
                window_size_w: saved.window_size_w,
                window_size_h: saved.window_size_h,
                collapsed_mode: saved.collapsed_mode,
                split_mode: saved.split_mode,
                peek_until: None,
                peek_restore_collapsed: false,
                import_status: String::new(),
                import_receiver: None,
                focus_hotkey: noe_hotkey::NoeHotkey::register(),
                window_level_applied: false,
                expanded_window_size_w: saved.expanded_window_size_w,
                expanded_window_size_h: saved.expanded_window_size_h,
                #[cfg(target_os = "windows")]
                windows_tray: noe_windows_tray::WindowsTray::new().ok(),
                #[cfg(target_os = "windows")]
                windows_exit_requested: false,
            };
            app.apply_selected_stage();
            return app;
        }

        let mut app = Self {
            tabs: vec![
                NoteTab {
                    name: "Notes".to_owned(),
                    kind: "text".to_owned(),
                    content: "Campaign\n- Act 1\n- Act 2\n".to_owned(),
                    image_zoom: 1.0,
                    image_fit: true,
                    image_offset_x: 0.0,
                    image_offset_y: 0.0,
                },
                NoteTab {
                    name: "Gems".to_owned(),
                    kind: "text".to_owned(),
                    content: "Main link\nAuras\nMovement\n".to_owned(),
                    image_zoom: 1.0,
                    image_fit: true,
                    image_offset_x: 0.0,
                    image_offset_y: 0.0,
                },
                NoteTab {
                    name: "Passive Tree".to_owned(),
                    kind: "image".to_owned(),
                    content: String::new(),
                    image_zoom: 1.0,
                    image_fit: true,
                    image_offset_x: 0.0,
                    image_offset_y: 0.0,
                },
                NoteTab {
                    name: "Custom Tree Saver".to_owned(),
                    kind: "image".to_owned(),
                    content: String::new(),
                    image_zoom: 1.0,
                    image_fit: true,
                    image_offset_x: 0.0,
                    image_offset_y: 0.0,
                },
            ],
            active_tab: 0,
            pin_top: true,
            window_locked: false,
            tree_locked: false,
            menu_hidden: false,
            hide_tree_labels: true,
            font_size: 18.0,
            ui_scale: 1.0,
            selected_stage: 0,
            stage_pack: load_latest_micro_noe_pack(),
            is_maximized: false,
            last_image_texture: None,
            last_image_loaded_for: String::new(),
            window_pos_x: None,
            window_pos_y: None,
            window_size_w: None,
            window_size_h: None,
            collapsed_mode: false,
            split_mode: false,
            peek_until: None,
            peek_restore_collapsed: false,
            import_status: String::new(),
            import_receiver: None,
            focus_hotkey: noe_hotkey::NoeHotkey::register(),
            window_level_applied: false,
            expanded_window_size_w: None,
            expanded_window_size_h: None,
            #[cfg(target_os = "windows")]
            windows_tray: noe_windows_tray::WindowsTray::new().ok(),
            #[cfg(target_os = "windows")]
            windows_exit_requested: false,
        };
        app.apply_selected_stage();
        app
    }
}

impl eframe::App for NotepadOnTopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx, self.ui_scale);
        #[cfg(target_os = "windows")]
        self.handle_windows_tray(ctx);
        if !self.window_level_applied {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pin_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            }));
            self.window_level_applied = true;
        }
        if let Some(receiver) = &self.import_receiver {
            match receiver.try_recv() {
                Ok(result) => {
                    self.import_receiver = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.pin_top {
                        egui::WindowLevel::AlwaysOnTop
                    } else {
                        egui::WindowLevel::Normal
                    }));
                    match result {
                        Ok(Some(pack)) => {
                            self.import_status = format!("Loaded: {}", pack.build_name);
                            self.stage_pack = Some(pack);
                            self.selected_stage = 0;
                            self.apply_selected_stage();
                            self.save_state();
                        }
                        Ok(None) => {}
                        Err(error) => self.import_status = error,
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.import_receiver = None;
                }
            }
        }
        if let Some(action) = self.focus_hotkey.poll() {
            match action {
                noe_hotkey::NoeHotkeyAction::Focus => {
                    self.peek_until = None;
                    self.peek_restore_collapsed = false;
                }
                noe_hotkey::NoeHotkeyAction::Peek => {
                    self.peek_until = Some(ctx.input(|i| i.time) + 10.0);
                    self.peek_restore_collapsed = true;
                }
            }
            if self.collapsed_mode {
                self.exit_collapsed_mode(ctx);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.capture_viewport_state(ctx);
        if let Some(until) = self.peek_until {
            let now = ctx.input(|i| i.time);
            if now >= until {
                self.peek_until = None;
                self.enter_collapsed_mode(ctx);
                self.peek_restore_collapsed = false;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        if !self.menu_hidden && !self.collapsed_mode {
            egui::TopBottomPanel::top("top")
                .exact_height(56.0 * self.ui_scale)
                .show(ctx, |ui| {
                    let drag_resp = ui.allocate_response(
                        Vec2::new(ui.available_width(), 44.0 * self.ui_scale),
                        egui::Sense::click_and_drag(),
                    );
                    if drag_resp.drag_started() && !self.window_locked {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    ui.allocate_ui_at_rect(drag_resp.rect, |ui| {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_sized([38.0, 24.0], egui::Button::new("_")).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                            }
                            if ui
                                .add_sized(
                                    [38.0, 24.0],
                                    egui::Button::new(if self.is_maximized { "❐" } else { "□" }),
                                )
                                .clicked()
                            {
                                self.is_maximized = !self.is_maximized;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(self.is_maximized));
                            }
                            if ui.add_sized([38.0, 24.0], egui::Button::new("×")).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            if ui
                                .add_sized(
                                    [78.0, 24.0],
                                    egui::Button::new("PIN").fill(if self.pin_top {
                                        Color32::from_rgb(137, 112, 44)
                                    } else {
                                        Color32::from_rgb(66, 66, 66)
                                    }),
                                )
                                .clicked()
                            {
                                self.pin_top = !self.pin_top;
                                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                                    if self.pin_top {
                                        egui::WindowLevel::AlwaysOnTop
                                    } else {
                                        egui::WindowLevel::Normal
                                    },
                                ));
                            }
                            if ui
                                .add_sized(
                                    [94.0, 24.0],
                                    egui::Button::new(if self.window_locked { "WINLOCK" } else { "WINDOW" }).fill(
                                        if self.window_locked {
                                            Color32::from_rgb(63, 87, 132)
                                        } else {
                                            Color32::from_rgb(58, 58, 72)
                                        }
                                    ),
                                )
                                .clicked()
                            {
                                self.window_locked = !self.window_locked;
                            }
                            if ui
                                .add_sized(
                                    [86.0, 24.0],
                                    egui::Button::new(if self.tree_locked { "TREELOCK" } else { "TREE" }).fill(
                                        if self.tree_locked {
                                            Color32::from_rgb(120, 60, 34)
                                        } else {
                                            Color32::from_rgb(40, 84, 53)
                                        }
                                    ),
                                )
                                .clicked()
                            {
                                self.tree_locked = !self.tree_locked;
                            }
                            if ui.add_sized([26.0, 24.0], egui::Button::new("F-")).clicked() {
                                self.font_size = (self.font_size - 1.0).clamp(8.0, 48.0);
                            }
                            if ui.add_sized([26.0, 24.0], egui::Button::new("F+")).clicked() {
                                self.font_size = (self.font_size + 1.0).clamp(8.0, 48.0);
                            }
                            if ui.add_sized([26.0, 24.0], egui::Button::new("U-")).clicked() {
                                self.ui_scale = (self.ui_scale - 0.05).clamp(0.4, 2.2);
                            }
                            if ui.add_sized([26.0, 24.0], egui::Button::new("U+")).clicked() {
                                self.ui_scale = (self.ui_scale + 0.05).clamp(0.4, 2.2);
                            }
                            ui.checkbox(&mut self.hide_tree_labels, "Hide labels");
                        });
                    });
                });
        }

        self.handle_border_resize(ctx);

        if self
            .tabs
            .get(self.active_tab)
            .map(|tab| tab.name == "Custom Tree Saver")
            .unwrap_or(false)
        {
            if let Some(tree_idx) = self.tabs.iter().position(|t| t.name == "Passive Tree") {
                self.active_tab = tree_idx;
            } else {
                self.active_tab = 0;
            }
        }

        let show_body = !self.collapsed_mode || self.peek_until.is_some();

        let footer_height = (42.0 * self.ui_scale).max(40.0);
        egui::TopBottomPanel::bottom("footer_tabs")
            .exact_height(footer_height)
            .show(ctx, |ui| {
                if ui.input(|i| i.pointer.any_pressed()) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                let row_resp = ui.allocate_response(
                    egui::vec2(ui.available_width(), (37.0 * self.ui_scale).max(35.0)),
                    egui::Sense::click_and_drag(),
                );
                if row_resp.drag_started() && !self.window_locked {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                ui.allocate_ui_at_rect(row_resp.rect, |ui| {
                ui.horizontal_wrapped(|ui| {
                let notes_idx = self.tabs.iter().position(|t| t.name == "Notes");
                let gems_idx = self.tabs.iter().position(|t| t.name.starts_with("Gems"));
                let tree_idx = self.tabs.iter().position(|t| t.name == "Passive Tree");

                for idx in [notes_idx, gems_idx, tree_idx].into_iter().flatten() {
                    let tab = &self.tabs[idx];
                    let tab_label = if tab.name.starts_with("Gems") {
                        "Gems"
                    } else {
                        &tab.name
                    };
                    let tab_width = if tab_label == "Passive Tree" { 78.0 } else { 46.0 };
                    if ui
                        .add_sized(
                            [tab_width, 24.0],
                            egui::SelectableLabel::new(idx == self.active_tab, tab_label),
                        )
                        .clicked()
                    {
                        self.active_tab = idx;
                        if Some(idx) != tree_idx {
                            self.split_mode = false;
                        }
                    }
                    if Some(idx) == tree_idx {
                        if ui
                            .add_sized([70.0, 24.0], egui::Button::new("SPLIT").fill(if self.split_mode {
                                Color32::from_rgb(72, 88, 120)
                            } else {
                                Color32::from_rgb(58, 58, 72)
                            }))
                            .clicked()
                        {
                            self.split_mode = !self.split_mode;
                            if let Some(ti) = self.tabs.iter().position(|t| t.name == "Passive Tree") {
                                self.active_tab = ti;
                            }
                        }
                        if let Some(pack) = &self.stage_pack {
                            if !pack.stages.is_empty() {
                                let mut changed = false;
                                egui::ComboBox::from_id_source("stage_selector")
                                    .width(120.0)
                                    .selected_text(
                                        pack.stages
                                            .get(self.selected_stage.min(pack.stages.len().saturating_sub(1)))
                                            .map(|s| compact_stage_title(&s.title))
                                            .unwrap_or_else(|| "Stage".to_owned()),
                                    )
                                    .show_ui(ui, |ui| {
                                        for (stage_idx, stage) in pack.stages.iter().enumerate() {
                                            let label = compact_stage_title(&stage.title);
                                            let response = ui
                                                .selectable_value(&mut self.selected_stage, stage_idx, label)
                                                .on_hover_text(&stage.title);
                                            if response.changed() {
                                                changed = true;
                                            }
                                        }
                                    });
                                if changed {
                                    self.apply_selected_stage();
                                }
                            }
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized([54.0, 24.0], egui::Button::new("LOAD"))
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                            egui::WindowLevel::Normal,
                        ));
                        self.import_receiver = Some(noe_import::start_pick_and_convert());
                    }
                    if ui
                        .add_sized([38.0, 24.0], egui::Button::new("UP"))
                        .clicked()
                    {
                        if self.peek_until.is_some() {
                            self.peek_until = None;
                            self.peek_restore_collapsed = false;
                            self.exit_collapsed_mode(ctx);
                        } else {
                            let now = ctx.input(|i| i.time);
                            self.peek_until = Some(now + 10.0);
                            self.peek_restore_collapsed = true;
                            self.exit_collapsed_mode(ctx);
                        }
                    }
                    if ui
                        .add_sized([64.0, 24.0], egui::Button::new(if self.collapsed_mode { "FULL" } else { "MINI" }).fill(
                            if self.collapsed_mode {
                                Color32::from_rgb(92, 82, 44)
                            } else {
                                Color32::from_rgb(58, 58, 72)
                            }
                        ))
                        .clicked()
                    {
                        if self.collapsed_mode {
                            self.exit_collapsed_mode(ctx);
                        } else {
                            self.enter_collapsed_mode(ctx);
                        }
                        self.peek_until = None;
                        self.peek_restore_collapsed = false;
                    }
                    if ui
                        .add(
                            egui::Button::new(if self.menu_hidden { "Show Menu" } else { "Hide Menu" })
                                .fill(Color32::from_rgb(46, 60, 84))
                        )
                        .clicked()
                    {
                        self.menu_hidden = !self.menu_hidden;
                    }
                });
            });
            });
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            if ui.input(|i| i.pointer.any_pressed()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }

            if !show_body {
                self.save_state();
                return;
            }

            if self.split_mode {
                ui.columns(2, |cols| {
                    cols[0].set_min_width(260.0 * self.ui_scale);
                    let tree_idx = self.tabs.iter().position(|t| t.name == "Passive Tree");
                    if let Some(tree_idx) = tree_idx {
                        let current_path = self.current_image_path().to_owned();
                        if self.last_image_loaded_for != current_path {
                            self.last_image_texture = load_runtime_image_texture(ctx, &current_path);
                            self.last_image_loaded_for = current_path;
                        }
                        if let Some(tex) = self.last_image_texture.clone() {
                            let tex_id = tex.id();
                            let avail = cols[0].available_size();
                            let size = tex.size_vec2();
                            let fit_scale = (avail.x / size.x).min(avail.y / size.y).max(0.1).min(1.0);
                            let tree_tab = &self.tabs[tree_idx];
                            let scale = if tree_tab.image_fit { fit_scale } else { tree_tab.image_zoom };
                            let desired = size * scale;
                            let offset = egui::vec2(tree_tab.image_offset_x, tree_tab.image_offset_y);
                            let (rect, response) = cols[0].allocate_exact_size(avail, egui::Sense::drag());
                            let rect_min = rect.min;
                            if response.hovered() && !self.tree_locked {
                                let scroll = cols[0].input(|i| i.raw_scroll_delta.y);
                                if scroll.abs() > 0.0 {
                                    let hover_pos = cols[0].input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                                    let old_scale = scale;
                                    let cursor_local = hover_pos - rect_min - offset;
                                    let factor = if scroll > 0.0 { 1.1 } else { 0.9 };
                                    let new_scale = (old_scale * factor).clamp(0.1, 4.0);
                                    let image_coord = cursor_local / old_scale.max(0.0001);
                                    let new_offset = (hover_pos - rect_min) - image_coord * new_scale;
                                    let tab = &mut self.tabs[tree_idx];
                                    tab.image_fit = false;
                                    tab.image_zoom = new_scale;
                                    tab.image_offset_x = new_offset.x;
                                    tab.image_offset_y = new_offset.y;
                                }
                            }
                            if response.dragged() && !self.tree_locked {
                                let delta = response.drag_delta();
                                let tab = &mut self.tabs[tree_idx];
                                tab.image_fit = false;
                                tab.image_offset_x += delta.x;
                                tab.image_offset_y += delta.y;
                            }
                            let painter = cols[0].painter_at(rect);
                            let image_rect = egui::Rect::from_min_size(rect.min + offset, desired);
                            painter.image(
                                tex_id,
                                image_rect,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                    }

                    let right_idx = self.tabs.iter().position(|t| t.name.starts_with("Gems")).unwrap_or(1);
                    let font_size = self.font_size;
                    let mut layouter = move |ui: &egui::Ui, string: &str, wrap_width: f32| -> Arc<egui::Galley> {
                        let mut job = parse_pob_color_text(string, font_size);
                        job.wrap.max_width = wrap_width;
                        ui.fonts(|f| f.layout_job(job))
                    };
                    let content = &mut self.tabs[right_idx].content;
                    egui::ScrollArea::vertical()
                        .id_source(format!("split_text_scroll_{}", right_idx))
                        .auto_shrink([false, false])
                        .show(&mut cols[1], |ui| {
                            egui::TextEdit::multiline(content)
                                .font(FontId::proportional(font_size))
                                .desired_width(f32::INFINITY)
                                .desired_rows(100)
                                .layouter(&mut layouter)
                                .show(ui);
                        });
                });
                self.save_state();
                return;
            }

            if self.current_tab().kind == "image" {
                let path_text = self.current_tab().content.clone();

                let current_path = self.current_image_path().to_owned();
                if self.last_image_loaded_for != current_path {
                    self.last_image_texture = load_runtime_image_texture(ctx, &current_path);
                    self.last_image_loaded_for = current_path;
                }

                ui.separator();
                if let Some(tex) = self.last_image_texture.clone() {
                    let tex_id = tex.id();
                    let avail = ui.available_size();
                    let size = tex.size_vec2();
                    let fit_scale = (avail.x / size.x).min(avail.y / size.y).max(0.1).min(1.0);
                    let scale = if self.current_tab().image_fit {
                        fit_scale
                    } else {
                        self.current_tab().image_zoom
                    };
                    let desired = size * scale;
                    let offset = egui::vec2(self.current_tab().image_offset_x, self.current_tab().image_offset_y);
                    let (rect, response) = ui.allocate_exact_size(avail, egui::Sense::drag());
                    let rect_min = rect.min;
                    if response.hovered() && !self.tree_locked {
                        let scroll = ui.input(|i| i.raw_scroll_delta.y);
                        if scroll.abs() > 0.0 {
                            let hover_pos = ui.input(|i| i.pointer.hover_pos()).unwrap_or(rect.center());
                            let old_scale = scale;
                            let current_offset = egui::vec2(self.current_tab().image_offset_x, self.current_tab().image_offset_y);
                            let cursor_local = hover_pos - rect_min - current_offset;
                            let tab = self.current_tab_mut();
                            let factor = if scroll > 0.0 { 1.1 } else { 0.9 };
                            let new_scale = (old_scale * factor).clamp(0.1, 4.0);
                            tab.image_fit = false;
                            tab.image_zoom = new_scale;
                            let image_coord = cursor_local / old_scale.max(0.0001);
                            let new_offset = (hover_pos - rect_min) - image_coord * new_scale;
                            tab.image_offset_x = new_offset.x;
                            tab.image_offset_y = new_offset.y;
                        }
                    }
                    if response.dragged() && !self.tree_locked {
                        let delta = response.drag_delta();
                        let tab = self.current_tab_mut();
                        tab.image_fit = false;
                        tab.image_offset_x += delta.x;
                        tab.image_offset_y += delta.y;
                    }
                    let painter = ui.painter_at(rect);
                    let image_min = rect.min + offset;
                    let image_rect = egui::Rect::from_min_size(image_min, desired);
                    painter.image(
                        tex_id,
                        image_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else if path_text.trim().is_empty() {
                    ui.label("Paste screenshot path here.");
                } else {
                    ui.label("Image not loaded.");
                }
                self.save_state();
                return;
            }

            let font_size = self.font_size;
            let mut layouter = move |ui: &egui::Ui, string: &str, wrap_width: f32| -> Arc<egui::Galley> {
                let mut job = parse_pob_color_text(string, font_size);
                job.wrap.max_width = wrap_width;
                ui.fonts(|f| f.layout_job(job))
            };

            let active_tab = self.active_tab;
            let content = &mut self.current_tab_mut().content;
            let output = egui::ScrollArea::vertical()
                .id_source(format!("text_scroll_{}", active_tab))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_enabled_ui(true, |ui| {
                        egui::TextEdit::multiline(content)
                            .font(FontId::proportional(font_size))
                            .desired_width(f32::INFINITY)
                            .desired_rows(100)
                            .layouter(&mut layouter)
                            .show(ui)
                    })
                    .inner
                })
                .inner;

            let mut do_copy = false;
            let mut do_cut = false;
            let mut do_paste = false;
            let current_text = self.current_tab().content.clone();
            let selection_snapshot = selected_char_range(ui.ctx(), output.response.id);
            let selected_snapshot = selection_snapshot
                .as_ref()
                .filter(|range| range.start != range.end)
                .map(|range| current_text.char_range(range.clone()).to_owned());

            output.response.context_menu(|ui| {
                if ui.button("Cut").clicked() {
                    do_cut = true;
                    ui.close_menu();
                }
                if ui.button("Copy").clicked() {
                    do_copy = true;
                    ui.close_menu();
                }
                if ui.button("Paste").clicked() {
                    do_paste = true;
                    ui.close_menu();
                }
                if ui.button("Paste Append").clicked() {
                    if let Some(paste) = read_clipboard_text() {
                        append_clipboard(&mut self.current_tab_mut().content, &paste);
                    }
                    ui.close_menu();
                }
            });

            if output.response.secondary_clicked() {
                if let Some(range) = selection_snapshot.clone() {
                    if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), output.response.id) {
                        state
                            .cursor
                            .set_char_range(Some(CCursorRange::two(CCursor::new(range.start), CCursor::new(range.end))));
                        state.store(ui.ctx(), output.response.id);
                    }
                }
            }

            if output.response.has_focus() {
                ctx.input(|i| {
                    let ctrl = i.modifiers.ctrl || i.modifiers.command;
                    if ctrl && i.key_pressed(Key::Insert) {
                        do_copy = true;
                    }
                    if i.modifiers.shift && i.key_pressed(Key::Insert) {
                        do_paste = true;
                    }
                    if i.modifiers.shift && i.key_pressed(Key::Delete) {
                        do_cut = true;
                    }
                });
            }

            if do_copy {
                let text = selected_snapshot.clone().unwrap_or_else(|| current_text.clone());
                copy_to_clipboard(ctx, &text);
            }
            if do_cut {
                if let Some(range) = selection_snapshot.clone() {
                    if range.start != range.end {
                        let text = current_text.char_range(range.clone()).to_owned();
                        copy_to_clipboard(ctx, &text);
                        replace_char_range(&mut self.current_tab_mut().content, range, "");
                    } else {
                        copy_to_clipboard(ctx, &current_text);
                    }
                } else {
                    copy_to_clipboard(ctx, &current_text);
                }
            }
            if do_paste {
                if let Some(paste) = read_clipboard_text() {
                    if let Some(range) = selection_snapshot.clone() {
                        replace_char_range(&mut self.current_tab_mut().content, range, &paste);
                    } else {
                        self.current_tab_mut().content.push_str(&paste);
                    }
                }
            }
            self.save_state();
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

impl NotepadOnTopApp {
    #[cfg(target_os = "windows")]
    fn handle_windows_tray(&mut self, ctx: &egui::Context) {
        if let Some(tray) = self.windows_tray.as_ref() {
            tray.set_context(ctx);
        }
        if ctx.input(|input| input.viewport().close_requested()) && !self.windows_exit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        let Some(action) = self.windows_tray.as_ref().and_then(|tray| tray.poll()) else {
            return;
        };
        match action {
            noe_windows_tray::WindowsTrayAction::Open => {
                log_event("tray open");
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            noe_windows_tray::WindowsTrayAction::Exit => {
                self.save_state();
                log_event("tray exit");
                self.windows_tray.take();
                std::thread::sleep(std::time::Duration::from_millis(150));
                std::process::exit(0);
            }
        }
    }

    fn current_tab(&self) -> &NoteTab {
        &self.tabs[self.active_tab.min(self.tabs.len().saturating_sub(1))]
    }

    fn current_tab_mut(&mut self) -> &mut NoteTab {
        let idx = self.active_tab.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    fn save_state(&self) {
        let state = NotepadOnTopState {
            tabs: self.tabs.clone(),
            active_tab: self.active_tab,
            pin_top: self.pin_top,
            window_locked: self.window_locked,
            tree_locked: self.tree_locked,
            menu_hidden: self.menu_hidden,
            hide_tree_labels: self.hide_tree_labels,
            font_size: self.font_size,
            ui_scale: self.ui_scale,
            selected_stage: self.selected_stage,
            window_pos_x: self.window_pos_x,
            window_pos_y: self.window_pos_y,
            window_size_w: self.window_size_w,
            window_size_h: self.window_size_h,
            is_maximized: self.is_maximized,
            collapsed_mode: self.collapsed_mode,
            split_mode: self.split_mode,
            expanded_window_size_w: self.expanded_window_size_w,
            expanded_window_size_h: self.expanded_window_size_h,
        };
        if let Ok(text) = serde_json::to_string_pretty(&state) {
            let path = state_file_path();
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, text);
        }
    }

    fn apply_selected_stage(&mut self) {
        let Some(pack) = &self.stage_pack else {
            return;
        };
        let Some(stage) = pack.stages.get(self.selected_stage.min(pack.stages.len().saturating_sub(1))) else {
            return;
        };
        if self.tabs.len() >= 2 {
            self.tabs[1].name = format!("Gems {}", stage.title);
            self.tabs[1].kind = "text".to_owned();
            self.tabs[1].content = stage.gems_text.clone();
        }
        if self.tabs.len() >= 3 {
            self.tabs[2].name = "Passive Tree".to_owned();
            self.tabs[2].kind = "image".to_owned();
            self.tabs[2].content = stage.image_path.clone();
            if self.tabs[2].image_zoom <= 0.0 {
                self.tabs[2].image_zoom = 1.0;
            }
            self.last_image_texture = None;
            self.last_image_loaded_for.clear();
        }
        if self.tabs.len() >= 1 {
            self.tabs[0].name = "Notes".to_owned();
            self.tabs[0].kind = "text".to_owned();
            self.tabs[0].content = if pack.notes_text.is_empty() {
                default_notes_for_build(&pack.build_name, &stage.title)
            } else {
                pack.notes_text.clone()
            };
        }
        if self.tabs.len() >= 4 && self.tabs[3].name.is_empty() {
            self.tabs[3].name = "Custom Tree Saver".to_owned();
        }
    }

    fn handle_border_resize(&self, ctx: &egui::Context) {
        if self.collapsed_mode {
            return;
        }
        let screen = ctx.input(|i| i.screen_rect());
        let pointer = ctx.input(|i| i.pointer.clone());
        let Some(pos) = pointer.hover_pos() else {
            return;
        };
        if self.window_locked {
            return;
        }
        let edge = 8.0;

        let left = (pos.x - screen.left()).abs() <= edge;
        let right = (pos.x - screen.right()).abs() <= edge;
        let top = (pos.y - screen.top()).abs() <= edge;
        let bottom = (pos.y - screen.bottom()).abs() <= edge;
        let drag = pointer.any_down();

        use egui::ResizeDirection::*;
        let dir = if left && top {
            Some(NorthWest)
        } else if right && top {
            Some(NorthEast)
        } else if left && bottom {
            Some(SouthWest)
        } else if right && bottom {
            Some(SouthEast)
        } else if left {
            Some(West)
        } else if right {
            Some(East)
        } else if top {
            Some(North)
        } else if bottom {
            Some(South)
        } else {
            None
        };

        if let Some(direction) = dir {
            if drag {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
            }
        }

        let grip = |id: &str, pos: egui::Pos2, size: egui::Vec2, direction: egui::ResizeDirection, glyph: &str| {
            egui::Area::new(egui::Id::new(id.to_owned())).fixed_pos(pos).show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                if resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                }
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    glyph,
                    FontId::proportional(16.0),
                    Color32::from_rgb(120, 140, 180),
                );
            });
        };
        grip(
            "resize_grip_se",
            egui::pos2(screen.right() - 22.0, screen.bottom() - 22.0),
            egui::vec2(20.0, 20.0),
            egui::ResizeDirection::SouthEast,
            "◢",
        );
        grip(
            "resize_grip_e",
            egui::pos2(screen.right() - 10.0, screen.center().y - 16.0),
            egui::vec2(10.0, 32.0),
            egui::ResizeDirection::East,
            "⋮",
        );
        grip(
            "resize_grip_w",
            egui::pos2(screen.left(), screen.center().y - 16.0),
            egui::vec2(10.0, 32.0),
            egui::ResizeDirection::West,
            "⋮",
        );
        grip(
            "resize_grip_s",
            egui::pos2(screen.center().x - 16.0, screen.bottom() - 10.0),
            egui::vec2(32.0, 10.0),
            egui::ResizeDirection::South,
            "⋯",
        );
        grip(
            "resize_grip_n",
            egui::pos2(screen.center().x - 16.0, screen.top()),
            egui::vec2(32.0, 10.0),
            egui::ResizeDirection::North,
            "⋯",
        );
    }

    fn capture_viewport_state(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            if let Some(rect) = vp.outer_rect {
                self.window_pos_x = Some(rect.min.x);
                self.window_pos_y = Some(rect.min.y);
                self.window_size_w = Some(rect.width());
                self.window_size_h = Some(rect.height());
                if !self.collapsed_mode {
                    self.expanded_window_size_w = Some(rect.width());
                    self.expanded_window_size_h = Some(rect.height());
                }
            }
            if let Some(maximized) = vp.maximized {
                self.is_maximized = maximized;
            }
        });
    }

    fn enter_collapsed_mode(&mut self, ctx: &egui::Context) {
        self.collapsed_mode = true;
        let width = self
            .expanded_window_size_w
            .or(self.window_size_w)
            .unwrap_or(640.0);
        let current_y = self.window_pos_y.unwrap_or(120.0);
        let current_h = self.window_size_h.unwrap_or(420.0);
        let target_h = (51.0 * self.ui_scale).max(49.0);
        let target_y = current_y + current_h - target_h;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, target_h)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            self.window_pos_x.unwrap_or(120.0),
            target_y,
        )));
    }

    fn exit_collapsed_mode(&mut self, ctx: &egui::Context) {
        self.collapsed_mode = false;
        let width = self
            .expanded_window_size_w
            .or(self.window_size_w)
            .unwrap_or(640.0);
        let height = self
            .expanded_window_size_h
            .or(self.window_size_h)
            .unwrap_or(420.0);
        let current_y = self.window_pos_y.unwrap_or(120.0);
        let current_h = self.window_size_h.unwrap_or((34.0 * self.ui_scale).max(32.0));
        let target_y = current_y + current_h - height;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            self.window_pos_x.unwrap_or(120.0),
            target_y,
        )));
    }

    fn current_image_path(&self) -> &str {
        let tab = self.current_tab();
        if let Some(pack) = &self.stage_pack {
            if let Some(stage) = pack.stages.get(self.selected_stage.min(pack.stages.len().saturating_sub(1))) {
                if self.hide_tree_labels && !stage.image_path_plain.is_empty() {
                    return &stage.image_path_plain;
                }
            }
        }
        &tab.content
    }
}

fn state_file_path() -> PathBuf {
    app_data_dir().join("notepad_on_top_state.json")
}

fn load_state() -> Option<NotepadOnTopState> {
    let text = fs::read_to_string(state_file_path()).ok()?;
    serde_json::from_str(&text).ok()
}

fn load_latest_micro_noe_pack() -> Option<MicroNoEPack> {
    let root = app_data_dir().join("builds");
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.to_string_lossy().ends_with(".micro_noe.json") {
                continue;
            }
            let modified = entry.metadata().ok()?.modified().ok()?;
            match &best {
                Some((best_time, _)) if &modified <= best_time => {}
                _ => best = Some((modified, path)),
            }
        }
    }
    let (_, path) = best?;
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn app_data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("noe-mini")
}

fn log_event(message: &str) {
    eprintln!("{message}");
    let dir = app_data_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("noe-mini.log"))
    {
        let _ = writeln!(file, "{:?} {message}", std::time::SystemTime::now());
    }
}


fn load_runtime_image_texture(ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
    if path.trim().is_empty() {
        return None;
    }
    let bytes = fs::read(path.trim()).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (w, h) = decoded.dimensions();
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], decoded.as_raw());
    Some(ctx.load_texture(path.trim().to_owned(), color_image, egui::TextureOptions::LINEAR))
}

fn apply_theme(ctx: &egui::Context, scale: f32) {
    ctx.set_pixels_per_point(scale);
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(Color32::from_rgb(222, 230, 244));
    visuals.panel_fill = Color32::from_rgb(4, 7, 13);
    visuals.window_fill = Color32::from_rgb(4, 7, 13);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(16, 27, 44);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 55, 86);
    visuals.widgets.active.bg_fill = Color32::from_rgb(52, 80, 123);
    visuals.selection.bg_fill = Color32::from_rgb(67, 101, 155);
    ctx.set_visuals(visuals);
}

fn parse_pob_color_text(text: &str, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut current = Color32::from_rgb(200, 200, 200);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        if chars[i] == '^' {
            if i + 8 <= chars.len() && chars.get(i + 1) == Some(&'x') {
                let hex: String = chars[i + 2..i + 8].iter().collect();
                if let Some(color) = parse_hex_color(&hex) {
                    current = color;
                    i += 8;
                    continue;
                }
            }
            if i + 2 <= chars.len() {
                if let Some(d) = chars[i + 1].to_digit(10) {
                    current = digit_color(d as u8);
                    i += 2;
                    continue;
                }
            }
        }

        let ch = chars[i].to_string();
        job.append(
            &ch,
            0.0,
            TextFormat {
                font_id: FontId::proportional(font_size),
                color: current,
                ..Default::default()
            },
        );
        i += 1;
    }

    job
}

fn parse_hex_color(hex: &str) -> Option<Color32> {
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn digit_color(d: u8) -> Color32 {
    match d {
        0 => Color32::from_rgb(255, 255, 255),
        1 => Color32::from_rgb(255, 128, 128),
        2 => Color32::from_rgb(128, 255, 128),
        3 => Color32::from_rgb(128, 170, 255),
        4 => Color32::from_rgb(255, 255, 128),
        5 => Color32::from_rgb(255, 128, 255),
        6 => Color32::from_rgb(128, 255, 255),
        7 => Color32::from_rgb(200, 200, 200),
        8 => Color32::from_rgb(128, 128, 128),
        9 => Color32::from_rgb(255, 170, 0),
        _ => Color32::from_rgb(200, 200, 200),
    }
}

fn selected_char_range(ctx: &egui::Context, id: egui::Id) -> Option<std::ops::Range<usize>> {
    let state = egui::TextEdit::load_state(ctx, id)?;
    let range = state.cursor.char_range()?;
    let a = range.primary.index.min(range.secondary.index);
    let b = range.primary.index.max(range.secondary.index);
    Some(a..b)
}

fn extract_selected_text(ctx: &egui::Context, id: egui::Id, text: &str) -> Option<String> {
    let range = selected_char_range(ctx, id)?;
    if range.start == range.end {
        return None;
    }
    Some(text.char_range(range).to_owned())
}

fn replace_char_range(text: &mut String, range: std::ops::Range<usize>, replacement: &str) {
    let mut chars: Vec<char> = text.chars().collect();
    chars.splice(range, replacement.chars());
    *text = chars.into_iter().collect();
}

fn copy_to_clipboard(ctx: &egui::Context, text: &str) {
    ctx.copy_text(text.to_owned());
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_owned());
    }
}

fn read_clipboard_text() -> Option<String> {
    if let Ok(mut cb) = arboard::Clipboard::new() {
        if let Ok(text) = cb.get_text() {
            return Some(text);
        }
    }
    None
}

fn append_clipboard(text: &mut String, paste: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(paste);
}

fn default_notes_for_build(build_name: &str, stage_title: &str) -> String {
    if build_name.contains("Bleed_Slayer_Slam") {
        return format!(
            "Stage: {stage_title}\nLoot search\nOne line: \"s: g-g-g|r-r-r|b-b-b|g-g-g-g|r-r-r-r|b-b-b-b|oot|axe|y: r|mov|phys|damage|life|maximum life|resist|10|15|20|25|30%\" \"!caster\"\n3L/4L: \"s: g-g-g|r-r-r|b-b-b|g-g-g-g|r-r-r-r|b-b-b-b\"\nBoots MS: \"oot\" \"mov\" \"10|15|20|25|30%\"\nAxes: \"axe\" \"phys|damage\" \"!caster\"\nRares: \"y: r\" \"life|maximum life|resist\"\n"
        );
    }
    format!("Stage: {stage_title}\n")
}

fn compact_stage_title(title: &str) -> String {
    if title.chars().count() <= 18 {
        return title.to_owned();
    }
    format!("{}...", title.chars().take(15).collect::<String>())
}
