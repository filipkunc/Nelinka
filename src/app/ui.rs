//! Editor widgets live apart from scene rendering and headless document operations.
use super::*;
mod commands;
use egui_macroquad::egui::{self, Color32, RichText};

pub(super) struct EditorUi {
    pub canvas: Rect,
    pub keyboard: bool,
    pub pointer: bool,
    search: String,
    category: &'static str,
    inspector: bool,
    toolbar_menu: bool,
    thumbnails: Vec<egui::TextureHandle>,
    pub palette_drag: Option<Tool>,
    pub(super) sign: Option<(u32, String)>,
    pub(super) property_edit: bool,
}
impl Default for EditorUi {
    fn default() -> Self {
        Self {
            canvas: Rect::new(
                PANEL,
                TOP,
                (screen_width() - PANEL).max(1.),
                (screen_height() - TOP - 36.).max(1.),
            ),
            keyboard: false,
            pointer: false,
            search: String::new(),
            category: "All objects",
            inspector: false,
            toolbar_menu: false,
            thumbnails: Vec::new(),
            palette_drag: None,
            sign: None,
            property_edit: false,
        }
    }
}

pub(super) fn palette() -> Vec<(&'static str, &'static str, Tool)> {
    let mut entries = vec![
        ("Grass", "Terrain", Tool::Shape(Material::Grass)),
        ("Soil", "Terrain", Tool::Shape(Material::Soil)),
        ("Wood branch", "Terrain", Tool::Shape(Material::Wood)),
        ("Tree trunk", "Terrain", Tool::Trunk),
        ("Tree", "Terrain", Tool::Tree),
        ("Ramp up", "Terrain", Tool::RampUp),
        ("Ramp down", "Terrain", Tool::RampDown),
        ("Treat", "Adventure", Tool::Treat),
        ("Start position", "Adventure", Tool::Spawn),
        ("Home", "Adventure", Tool::Exit),
    ];
    entries.extend(ObjectKind::ALL.iter().map(|&kind| {
        let category = if kind.enemy() {
            "Creatures"
        } else if kind.platform() || matches!(kind, ObjectKind::Water | ObjectKind::Waterfall) {
            "Terrain"
        } else {
            "Adventure"
        };
        (kind.name(), category, Tool::Object(kind))
    }));
    entries
}

impl App {
    pub(super) fn ui(&mut self) {
        // EguiMq does not seed native DPI until it changes; match Macroquad from frame one.
        egui_macroquad::cfg(|ctx| {
            ctx.set_pixels_per_point(screen_dpi_scale());
            // Our Linux backend is X11: Miniquad reports one unit per wheel notch,
            // but egui-macroquad 0.17.3 divides native deltas by 90. Compensate
            // before egui smooths the input, for 60 logical pixels per notch.
            // Browser/Windows/macOS use different units and keep their defaults.
            #[cfg(target_os = "linux")]
            ctx.options_mut(|options| options.line_scroll_speed = 90. * 60.);
        });
        egui_macroquad::ui(|ctx| {
            // Tab belongs to playtest only when no text/number editor owns focus.
            // Remove that event before egui can use it to focus the search box.
            if !self.ui.keyboard && is_key_pressed(KeyCode::Tab) {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                ctx.input_mut(|i| {
                    i.events.retain(|event| {
                        !matches!(
                            event,
                            egui::Event::Key {
                                key: egui::Key::Tab,
                                ..
                            }
                        )
                    })
                });
            }
            if self.ui.thumbnails.is_empty() {
                let mut style = (*ctx.style()).clone();
                style.visuals = egui::Visuals::dark();
                style.visuals.panel_fill = Color32::from_rgb(29, 35, 39);
                style.visuals.window_fill = style.visuals.panel_fill;
                style.visuals.selection.bg_fill = Color32::from_rgb(57, 100, 82);
                style.spacing.button_padding = egui::vec2(10., 6.);
                style.spacing.item_spacing = egui::vec2(8., 8.);
                ctx.set_style(style);
                for (name, _, tool) in palette() {
                    let image = self.renderer.thumbnail(tool);
                    self.ui.thumbnails.push(ctx.load_texture(
                        name,
                        egui::ColorImage::from_rgba_unmultiplied(
                            [image.width as usize, image.height as usize],
                            &image.bytes,
                        ),
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            let workspace_modal = self.workspace_ui.dialog.is_some();
            let toolbar_menu_was_open = self.ui.toolbar_menu;
            self.ui.toolbar_menu = false;
            self.toolbar(ctx);
            #[cfg(not(target_arch = "wasm32"))]
            egui::TopBottomPanel::top("level-tabs-panel")
                .exact_height(38.)
                .show(ctx, |ui| self.tab_bar(ui));
            egui::TopBottomPanel::bottom("status")
                .exact_height(36.)
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.label(RichText::new(&self.status).small());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(format!("{:.0}%", self.view().zoom * 100.));
                        });
                    });
                });
            egui::SidePanel::left("palette")
                .exact_width(PANEL)
                .resizable(false)
                .show(ctx, |ui| {
                    if self.game.is_some() {
                        self.playtest_panel(ui);
                    } else {
                        ui.add_enabled_ui(self.ui.sign.is_none(), |ui| {
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                use workspace_ui::SidebarTab;
                                ui.horizontal(|ui| {
                                    ui.selectable_value(
                                        &mut self.workspace_ui.sidebar,
                                        SidebarTab::Explorer,
                                        "Explorer",
                                    );
                                    ui.selectable_value(
                                        &mut self.workspace_ui.sidebar,
                                        SidebarTab::Objects,
                                        "Objects",
                                    );
                                });
                                ui.separator();
                                match self.workspace_ui.sidebar {
                                    SidebarTab::Explorer => self.explorer_panel(ui),
                                    SidebarTab::Objects => self.palette_panel(ui),
                                }
                            }
                            #[cfg(target_arch = "wasm32")]
                            self.palette_panel(ui);
                        });
                    }
                });
            if self.ui.inspector {
                egui::SidePanel::right("inspector")
                    .exact_width(PANEL)
                    .resizable(false)
                    .show(ctx, |ui| {
                        ui.add_space(8.);
                        ui.label(RichText::new("INSPECTOR").small().strong());
                        ui.separator();
                        egui::ScrollArea::vertical().show(ui, |ui| self.properties(ui));
                    });
            }
            let rect = ctx.available_rect();
            self.ui.canvas = Rect::new(rect.min.x, rect.min.y, rect.width(), rect.height());
            let (canvas_pointer, menu_input) = self.canvas_menu(ctx);
            let menu_input = menu_input || self.ui.toolbar_menu || toolbar_menu_was_open;

            #[cfg(not(target_arch = "wasm32"))]
            if self.workspace_ui.clear_focus {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                self.workspace_ui.clear_focus = false;
            }
            #[cfg(not(target_arch = "wasm32"))]
            self.workspace_dialog(ctx);
            if !self.ui.keyboard && is_key_pressed(KeyCode::Tab) {
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
            }
            self.ui.keyboard = ctx.wants_keyboard_input() || self.ui.sign.is_some() || menu_input;
            self.ui.pointer = (ctx.is_pointer_over_area() && !canvas_pointer)
                || self.ui.sign.is_some()
                || menu_input;
            #[cfg(not(target_arch = "wasm32"))]
            if workspace_modal || self.workspace_ui.dialog.is_some() {
                self.ui.keyboard = true;
                self.ui.pointer = true;
            }
            if self.ui.property_edit
                && !ctx.wants_keyboard_input()
                && !ctx.input(|i| i.pointer.any_down())
            {
                self.finish_drag();
                self.ui.property_edit = false;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.ui.palette_drag = None;
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
            }
            if let Some(tool) = self.ui.palette_drag {
                if ctx.input(|i| i.pointer.any_released()) {
                    if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                        let p = vec2(p.x, p.y);
                        if self.ui.canvas.contains(p) {
                            self.place_palette(tool, p);
                        }
                    }
                    self.ui.palette_drag = None;
                } else if let Some(p) = ctx.input(|i| i.pointer.interact_pos())
                    && !self.ui.canvas.contains(vec2(p.x, p.y))
                {
                    let index = palette().iter().position(|(_, _, t)| *t == tool).unwrap();
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Tooltip,
                        egui::Id::new("drag-preview"),
                    ));
                    painter.image(
                        self.ui.thumbnails[index].id(),
                        egui::Rect::from_center_size(p, egui::vec2(90., 64.)),
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
            }
        });
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        let play = self.game.is_some();
        egui::TopBottomPanel::top("toolbar")
            .exact_height(88.)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("NELINKA").strong().size(18.));
                    ui.separator();
                    ui.add_enabled_ui(!play && self.ui.sign.is_none(), |ui| {
                        if ui
                            .button("Save")
                            .on_hover_text("Save level · Ctrl+S")
                            .clicked()
                        {
                            self.save();
                        }
                        if ui
                            .button(if cfg!(target_arch = "wasm32") {
                                "Load"
                            } else {
                                "Open"
                            })
                            .on_hover_text(if cfg!(target_arch = "wasm32") {
                                "Load saved level · Ctrl+O"
                            } else {
                                "Browse levels in Explorer · Ctrl+O"
                            })
                            .clicked()
                        {
                            self.load();
                        }
                        if ui.button("Undo").on_hover_text("Ctrl+Z").clicked() {
                            self.finish_drag();
                            self.editor.undo();
                        }
                        if ui.button("Redo").on_hover_text("Ctrl+Shift+Z").clicked() {
                            self.finish_drag();
                            self.editor.redo();
                        }
                        ui.menu_button("Level", |ui| {
                            self.ui.toolbar_menu = true;
                            #[cfg(not(target_arch = "wasm32"))]
                            {
                                if ui.button("New level · Ctrl+N").clicked() {
                                    self.new_tab();
                                    ui.close_menu();
                                }
                                if ui.button("Save As… · Ctrl+Shift+S").clicked() {
                                    self.dialog(
                                        super::workspace_ui::Dialog::SaveAs { after: None },
                                        "level-copy.json".into(),
                                    );
                                    ui.close_menu();
                                }
                                if ui.button("Open folder…").clicked() {
                                    self.dialog(
                                        super::workspace_ui::Dialog::OpenFolder,
                                        self.workspace.root.display().to_string(),
                                    );
                                    ui.close_menu();
                                }
                                ui.separator();
                            }
                            if ui.button("Objects tour").clicked() {
                                self.finish_drag();
                                #[cfg(not(target_arch = "wasm32"))]
                                self.workspace.add(
                                    &mut self.editor,
                                    Level::from_json(include_str!(
                                        "../../levels/objects-tour.json"
                                    ))
                                    .expect("Validated object tour"),
                                );
                                #[cfg(target_arch = "wasm32")]
                                {
                                    self.editor.begin();
                                    self.editor.level = Level::from_json(include_str!(
                                        "../../levels/objects-tour.json"
                                    ))
                                    .expect("Validated object tour");
                                    self.editor.selection = None;
                                    let _ = self.editor.commit();
                                    self.editor.camera = self.editor.level.spawn + vec2(100., -80.);
                                }
                                self.status = "Objects tour loaded.".into();
                                ui.close_menu();
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.ui.sign.is_none(),
                                egui::Button::new(if play { "Stop  [Tab]" } else { "Play  [Tab]" })
                                    .fill(Color32::from_rgb(57, 100, 82)),
                            )
                            .clicked()
                        {
                            if play {
                                self.stop();
                            } else {
                                self.start(false);
                            }
                        }
                        if ui
                            .add_enabled(
                                !play && self.ui.sign.is_none(),
                                egui::Button::new("Test here"),
                            )
                            .on_hover_text("Test from the last canvas position · F6")
                            .clicked()
                        {
                            self.start(true);
                        }
                        if ui.available_width() > 140. {
                            ui.label(
                                RichText::new(format!(
                                    "{}{}",
                                    self.editor.level.name,
                                    if self.editor.dirty() { " *" } else { "" }
                                ))
                                .color(Color32::GRAY),
                            );
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!play && self.ui.sign.is_none(), |ui| {
                        for (name, tool) in [("Select  V", Tool::Select), ("Erase  E", Tool::Erase)]
                        {
                            if ui
                                .selectable_label(self.editor.tool == tool, name)
                                .clicked()
                            {
                                self.finish_drag();
                                self.editor.tool = tool;
                            }
                        }
                        ui.separator();
                        ui.checkbox(&mut self.editor.snap, "Snap")
                            .on_hover_text("Snap to 16 px · N");
                        ui.checkbox(&mut self.grid, "Grid").on_hover_text("G");
                    });
                    ui.checkbox(&mut self.collisions, "Collision")
                        .on_hover_text("F3");
                    ui.separator();
                    ui.add_enabled_ui(!play && self.ui.sign.is_none(), |ui| {
                        if ui.available_width() > 650. {
                            self.selection_commands(ui, false);
                        } else {
                            ui.menu_button("Edit selection", |ui| {
                                self.ui.toolbar_menu = true;
                                self.selection_commands(ui, true)
                            });
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut self.ui.inspector, "Inspector");
                        let mut sound = !self.sounds.muted();
                        if ui.checkbox(&mut sound, "Sound").changed() {
                            self.sounds.set_muted(!sound);
                        }
                        if ui.available_width() > 240. {
                            ui.label(
                                RichText::new("Wheel to zoom · Middle drag to pan")
                                    .small()
                                    .weak(),
                            );
                        }
                    });
                });
            });
    }

    fn palette_panel(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_arch = "wasm32")]
        {
            ui.add_space(8.);
            ui.label(RichText::new("OBJECTS").small().strong());
        }
        ui.horizontal(|ui| {
            ui.add_sized(
                [168., 26.],
                egui::TextEdit::singleline(&mut self.ui.search).hint_text("Search objects…"),
            );
            if ui.small_button("×").on_hover_text("Clear search").clicked() {
                self.ui.search.clear();
            }
        });
        egui::ComboBox::from_id_salt("category")
            .selected_text(self.ui.category)
            .width(192.)
            .show_ui(ui, |ui| {
                for category in ["All objects", "Terrain", "Creatures", "Adventure"] {
                    ui.selectable_value(&mut self.ui.category, category, category);
                }
            });
        ui.label(
            RichText::new("Click to place, or drag into the level")
                .small()
                .weak(),
        );
        ui.separator();
        let query = self.ui.search.trim().to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("objects")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut count = 0;
                for (index, (name, category, tool)) in palette().into_iter().enumerate() {
                    if (self.ui.category != "All objects" && self.ui.category != category)
                        || !name.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    count += 1;
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 68.),
                        egui::Sense::click_and_drag(),
                    );
                    let active = self.editor.tool == tool;
                    let fill = if active {
                        Color32::from_rgb(47, 76, 65)
                    } else if response.hovered() {
                        Color32::from_rgb(43, 51, 55)
                    } else {
                        Color32::from_rgb(34, 41, 45)
                    };
                    ui.painter().rect_filled(rect, 5., fill);
                    let image = egui::Rect::from_min_size(
                        rect.min + egui::vec2(5., 4.),
                        egui::vec2(76., 60.),
                    );
                    ui.painter().image(
                        self.ui.thumbnails[index].id(),
                        image,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                    ui.painter().text(
                        rect.min + egui::vec2(88., 24.),
                        egui::Align2::LEFT_CENTER,
                        name,
                        egui::FontId::proportional(13.),
                        Color32::from_rgb(230, 234, 229),
                    );
                    ui.painter().text(
                        rect.min + egui::vec2(88., 44.),
                        egui::Align2::LEFT_CENTER,
                        category,
                        egui::FontId::proportional(11.),
                        Color32::from_rgb(142, 158, 156),
                    );
                    if response.clicked() {
                        self.finish_drag();
                        self.editor.tool = tool;
                        self.status = if tool == Tool::Shape(Material::Wood) {
                            "Wood branch: drag from root to tip. Snap joins branches and trunk sides; square handle changes thickness.".into()
                        } else if tool == Tool::Trunk {
                            "Tree trunk: click to plant a trunk, or drag its rectangle. Top only collision lets you pass in front; choose Solid to block movement.".into()
                        } else if tool == Tool::Tree {
                            "Tree: click at the base to plant. Each trunk and branch is editable; P adds branches.".into()
                        } else { format!("{name}: click or drag on the canvas to place.") };
                    }
                    if response.drag_started() {
                        self.finish_drag();
                        self.ui.palette_drag = Some(tool);
                    }
                    response.on_hover_text(format!("Place {name}"));
                }
                if count == 0 {
                    ui.label("No matching objects");
                }
            });
    }

    fn place_palette(&mut self, tool: Tool, screen: Vec2) {
        self.finish_drag();
        let p = self.editor.snapped(self.view().world(screen));
        self.editor.begin();
        self.editor.selection = place_default(&mut self.editor.level, tool, p);
        self.finish_drag();
        self.editor.tool = Tool::Select;
        self.status = "Placed. Drag to move; Ctrl+Z to undo.".into();
    }

    fn playtest_panel(&self, ui: &mut egui::Ui) {
        let g = self.game.as_ref().unwrap();
        ui.add_space(12.);
        ui.heading(if g.won { "Home at last!" } else { "Playtest" });
        ui.label("Your level is preserved.");
        ui.separator();
        ui.label("A / D or arrows    Move");
        ui.label("Space    Jump");
        ui.label("↓    Drop through a one-way platform");
        ui.label("E    Bark");
        ui.label("R    Restart");
        ui.label("Tab / Esc    Return to editor");
        ui.separator();
        ui.label(format!(
            "Treats  {} / {}",
            g.collected.iter().filter(|v| **v).count(),
            g.collected.len()
        ));
        let (rescued, total) = g.rescued();
        if total > 0 {
            ui.label(format!("Ducklings  {rescued} / {total}"));
        }
        if g.has_key() {
            ui.label("Key found");
        }
        if g.checkpoint.is_some() {
            ui.label("Checkpoint reached");
        }
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        if let Some(g) = &self.game {
            ui.label("Stop playtest to edit.");
            if let Some(sign) = g
                .level
                .objects
                .iter()
                .find(|o| o.kind == ObjectKind::Sign && g.position.distance(o.position) < 180.)
            {
                ui.separator();
                ui.label(&sign.text);
            }
            return;
        }
        if let Some((id, mut text)) = self.ui.sign.clone() {
            ui.heading("Sign text");
            let response = ui.add(
                egui::TextEdit::multiline(&mut text)
                    .desired_width(f32::INFINITY)
                    .desired_rows(5)
                    .char_limit(160),
            );
            if !response.has_focus() && !ui.ctx().memory(|m| m.focused().is_some()) {
                response.request_focus();
            }
            let cancel_key = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let apply_key = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
            let mut apply = apply_key;
            let mut cancel = cancel_key;
            ui.horizontal(|ui| {
                apply |= ui.button("Apply").clicked();
                cancel |= ui.button("Cancel").clicked();
            });
            ui.label(
                RichText::new("Enter to apply · Esc to cancel")
                    .small()
                    .weak(),
            );
            self.ui.sign = Some((id, text.clone()));
            if apply || cancel {
                if apply {
                    let text = text.trim_end_matches('\n');
                    if text.len() > 160 {
                        self.status = "Sign text must fit in 160 UTF-8 bytes.".into();
                        return;
                    }
                    self.editor.begin();
                    if let Some(o) = self.editor.level.objects.iter_mut().find(|o| o.id == id) {
                        o.text = text.to_owned();
                    }
                    self.finish_drag();
                }
                self.ui.sign = None;
                response.surrender_focus();
            }
            return;
        }
        match self.editor.selection {
            Some(Selection::Surface(id)) => {
                let Some(mut edited) = self
                    .editor
                    .level
                    .surfaces
                    .iter()
                    .find(|s| s.id == id)
                    .cloned()
                else {
                    return;
                };
                let original = edited.clone();
                ui.heading("Terrain");
                ui.label(RichText::new(format!("Shape #{id}")).small().weak());
                ui.separator();
                egui::ComboBox::from_label("Material")
                    .selected_text(format!("{:?}", edited.material))
                    .show_ui(ui, |ui| {
                        for (name, material) in [
                            ("Grass", Material::Grass),
                            ("Soil", Material::Soil),
                            ("Wood", Material::Wood),
                        ] {
                            ui.selectable_value(&mut edited.material, material, name);
                        }
                    });
                egui::ComboBox::from_label("Collision")
                    .selected_text(if edited.one_way { "Top only" } else { "Solid" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut edited.one_way, false, "Solid")
                            .on_hover_text("Blocks from every side. Down cannot drop through solid terrain.");
                        ui.selectable_value(&mut edited.one_way, true, "Top only")
                            .on_hover_text("Stand on top, press Down to drop, or pass underneath. Thickness is visual.");
                    })
                    .response
                    .on_hover_text("Use Top only for upper platforms above another path. Keep the lower ground Solid.");
                number(ui, "Thickness", &mut edited.depth, 8. ..=MAX_DEPTH, 1.);
                ui.separator();
                ui.label(format!("Start   {:.0}, {:.0}", edited.a.x, edited.a.y));
                ui.label(format!("End     {:.0}, {:.0}", edited.b.x, edited.b.y));
                ui.label(format!(
                    "Angle   {:.1}°",
                    (edited.b.y - edited.a.y)
                        .atan2(edited.b.x - edited.a.x)
                        .to_degrees()
                ));
                ui.label(
                    RichText::new(
                        "Round handles adjust the ends. The square handle adjusts thickness.",
                    )
                    .small()
                    .weak(),
                );
                if original != edited {
                    self.editor.begin();
                    self.ui.property_edit = true;
                    *self
                        .editor
                        .level
                        .surfaces
                        .iter_mut()
                        .find(|s| s.id == id)
                        .unwrap() = edited;
                }
            }
            Some(Selection::Object(id)) => {
                let Some(mut edited) = self
                    .editor
                    .level
                    .objects
                    .iter()
                    .find(|o| o.id == id)
                    .cloned()
                else {
                    return;
                };
                let original = edited.clone();
                ui.heading(edited.kind.name());
                ui.label(RichText::new(format!("Object #{id}")).small().weak());
                ui.separator();
                if edited.kind.enemy() {
                    number(ui, "Patrol", &mut edited.travel.x, 0. ..=2048., 1.);
                    number(ui, "Speed", &mut edited.speed, 0. ..=400., 1.);
                } else if edited.kind.platform()
                    || matches!(
                        edited.kind,
                        ObjectKind::Gate | ObjectKind::Water | ObjectKind::Waterfall
                    )
                {
                    number(ui, "Width", &mut edited.size.x, 8. ..=2048., 1.);
                    number(ui, "Height", &mut edited.size.y, 8. ..=2048., 1.);
                }
                if matches!(
                    edited.kind,
                    ObjectKind::MovingLog | ObjectKind::LeafLift | ObjectKind::FlowerBridge
                ) {
                    number(ui, "Travel X", &mut edited.travel.x, -2048. ..=2048., 1.);
                    number(ui, "Travel Y", &mut edited.travel.y, -2048. ..=2048., 1.);
                    if edited.kind != ObjectKind::FlowerBridge {
                        number(ui, "Period", &mut edited.period, 1. ..=60., 0.1);
                    }
                }
                if edited.kind == ObjectKind::Sign {
                    ui.label(&edited.text);
                    if ui.button("Edit sign text").clicked() {
                        self.finish_drag();
                        self.ui.sign = Some((id, edited.text.clone()));
                    }
                }
                if original != edited {
                    self.editor.begin();
                    self.ui.property_edit = true;
                    *self
                        .editor
                        .level
                        .objects
                        .iter_mut()
                        .find(|o| o.id == id)
                        .unwrap() = edited;
                }
                ui.separator();
                ui.label(
                    RichText::new(
                        "Drag to move. Square handles resize; a gold handle adjusts travel.",
                    )
                    .small()
                    .weak(),
                );
            }
            Some(selection) => {
                ui.heading(match selection {
                    Selection::Spawn => "Start position",
                    Selection::Exit => "Home",
                    _ => "Treat",
                });
                ui.label("Drag in the level to reposition.");
            }
            None => {
                ui.heading("Nothing selected");
                ui.label("Select an object in the level to edit its properties.");
                ui.add_space(16.);
                ui.label(RichText::new("BUILD YOUR LEVEL").small().strong());
                ui.label("Drag an object from the palette, or choose one and draw on the canvas.");
                ui.add_space(12.);
                ui.label("Press Tab to try your level.");
                return;
            }
        }
        ui.add_space(12.);
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Duplicate").on_hover_text("Ctrl+D").clicked() {
                self.finish_drag();
                self.editor.duplicate_selection();
            }
            if ui
                .button("Delete")
                .on_hover_text("Delete / Backspace")
                .clicked()
            {
                self.delete_selected();
            }
        });
        if matches!(
            self.editor.selection,
            Some(Selection::Surface(_) | Selection::Object(_) | Selection::Treat(_))
        ) {
            ui.add_space(8.);
            ui.label("Drawing order");
            if ui
                .button("Bring to front")
                .on_hover_text("Ctrl+Shift+]")
                .clicked()
            {
                self.finish_drag();
                self.editor.reorder_selection(true);
            }
            if ui
                .button("Send to back")
                .on_hover_text("Ctrl+Shift+[")
                .clicked()
            {
                self.finish_drag();
                self.editor.reorder_selection(false);
            }
        }
    }
}

fn number(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f64,
) {
    ui.horizontal(|ui| {
        ui.add_sized([92., 24.], egui::Label::new(name));
        ui.add(
            egui::DragValue::new(value)
                .range(range)
                .speed(speed)
                .max_decimals(1),
        );
    });
}
