//! Discoverable selection actions, shared by the toolbar and canvas menu.
use super::*;

enum SelectionCommand {
    Duplicate,
    Delete,
    Front,
    Back,
}

impl App {
    pub(super) fn selection_commands(&mut self, ui: &mut egui::Ui, menu: bool) {
        let enabled = matches!(
            self.editor.selection,
            Some(Selection::Surface(_) | Selection::Treat(_) | Selection::Object(_))
        );
        for (label, shortcut, action) in [
            ("Duplicate", "Ctrl+D", SelectionCommand::Duplicate),
            ("Delete", "Delete", SelectionCommand::Delete),
            ("Bring to front", "Ctrl+Shift+]", SelectionCommand::Front),
            ("Send to back", "Ctrl+Shift+[", SelectionCommand::Back),
        ] {
            let button = egui::Button::new(label).shortcut_text(if menu { shortcut } else { "" });
            if ui
                .add_enabled(enabled, button)
                .on_hover_text(shortcut)
                .clicked()
            {
                self.finish_drag();
                match action {
                    SelectionCommand::Duplicate => self.editor.duplicate_selection(),
                    SelectionCommand::Delete => self.delete_selected(),
                    SelectionCommand::Front => self.editor.reorder_selection(true),
                    SelectionCommand::Back => self.editor.reorder_selection(false),
                }
                if menu {
                    ui.close_menu();
                }
            }
        }
    }

    /// The transparent central panel only supplies egui's popup handling. Canvas
    /// dragging stays in Macroquad, except while a menu owns the interaction.
    pub(super) fn canvas_menu(&mut self, ctx: &egui::Context) -> (bool, bool) {
        let mut menu_input = false;
        let response = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let response = ui.allocate_rect(ui.max_rect(), egui::Sense::click());
                if self.game.is_none() && self.ui.sign.is_none() {
                    let was_open = response.context_menu_opened();
                    if response.secondary_clicked()
                        && let Some(p) = response.interact_pointer_pos()
                    {
                        self.finish_drag();
                        let world = self.view().world(vec2(p.x, p.y));
                        self.editor.selection = self.editor.pick(world, 12. / self.editor.zoom);
                        self.test_position = world;
                    }
                    response.context_menu(|ui| {
                        ui.set_min_width(220.);
                        ui.label(
                            RichText::new(if self.editor.selection.is_some() {
                                "Selection"
                            } else {
                                "No item selected"
                            })
                            .strong(),
                        );
                        ui.separator();
                        self.selection_commands(ui, true);
                        ui.separator();
                        if ui
                            .add_enabled(
                                self.editor.selection.is_some(),
                                egui::Button::new("Properties…"),
                            )
                            .clicked()
                        {
                            self.ui.inspector = true;
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new("Undo").shortcut_text("Ctrl+Z"))
                            .clicked()
                        {
                            self.finish_drag();
                            self.editor.undo();
                            ui.close_menu();
                        }
                        if ui
                            .add(egui::Button::new("Redo").shortcut_text("Ctrl+Shift+Z"))
                            .clicked()
                        {
                            self.finish_drag();
                            self.editor.redo();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .add(egui::Button::new("Test here").shortcut_text("F6"))
                            .clicked()
                        {
                            self.start(true);
                            ui.close_menu();
                        }
                    });
                    // Include the dismissing frame: its click must not paint, erase,
                    // or start a drag beneath the closing popup.
                    menu_input =
                        was_open || response.context_menu_opened() || response.secondary_clicked();
                }
                response.surrender_focus();
                response
            })
            .inner;
        (response.contains_pointer(), menu_input)
    }
}
