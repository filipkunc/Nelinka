use super::*;
use egui_macroquad::egui::{self, RichText};
use nelinka::workspace::{Entry, new_level};
use std::path::PathBuf;

#[derive(Clone)]
pub(super) enum Dialog {
    SaveAs { after: Option<AfterSave> },
    Close(usize),
    Rename(PathBuf),
    Duplicate(PathBuf),
    Remove(PathBuf),
    NewFolder,
    OpenFolder,
    Quit,
}
#[derive(Clone)]
pub(super) enum AfterSave {
    Close(usize),
    Quit,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SidebarTab {
    Explorer,
    Objects,
}
pub(super) struct WorkspaceUi {
    pub sidebar: SidebarTab,
    pub dialog: Option<Dialog>,
    tree: Vec<Entry>,
    text: String,
    error: String,
    focus: bool,
    pub quit: bool,
    pub clear_focus: bool,
}
impl Default for WorkspaceUi {
    fn default() -> Self {
        Self {
            sidebar: SidebarTab::Explorer,
            dialog: None,
            tree: vec![],
            text: String::new(),
            error: String::new(),
            focus: false,
            quit: false,
            clear_focus: false,
        }
    }
}
impl App {
    pub(super) fn refresh_explorer(&mut self) {
        match self.workspace.tree() {
            Ok(tree) => self.workspace_ui.tree = tree,
            Err(e) => self.status = format!("Explorer: {e}"),
        }
    }
    fn prepare_switch(&mut self) {
        self.workspace_ui.clear_focus = true;
        if self.game.is_some() {
            self.stop();
        }
        self.finish_drag();
        self.ui.palette_drag = None;
        self.ui.property_edit = false;
    }
    fn switch_tab(&mut self, index: usize) {
        self.prepare_switch();
        self.workspace.switch(&mut self.editor, index);
        self.status = self.workspace.tabs[self.workspace.active]
            .path
            .as_ref()
            .map_or_else(
                || "Unsaved level · Save As to choose a file".into(),
                |p| p.display().to_string(),
            );
    }
    pub(super) fn new_tab(&mut self) {
        self.prepare_switch();
        self.workspace.add(&mut self.editor, new_level());
        self.status = "New level. Save As to choose its filename.".into();
    }
    fn open_level(&mut self, path: &std::path::Path) {
        self.prepare_switch();
        match self.workspace.open(&mut self.editor, path) {
            Ok(()) => self.status = path.display().to_string(),
            Err(e) => self.status = format!("Could not open level: {e}"),
        }
    }
    pub(super) fn dialog(&mut self, dialog: Dialog, text: String) {
        self.finish_drag();
        self.ui.palette_drag = None;
        self.workspace_ui.dialog = Some(dialog);
        self.workspace_ui.text = text;
        self.workspace_ui.error.clear();
        self.workspace_ui.focus = true;
        self.ui.keyboard = true;
        self.ui.pointer = true;
    }
    pub(super) fn save_tab(&mut self) {
        if self.workspace.tabs[self.workspace.active].path.is_none() {
            self.dialog(Dialog::SaveAs { after: None }, "new-level.json".into());
        } else {
            match self.workspace.save(&mut self.editor) {
                Ok(()) => {
                    self.status = format!(
                        "Saved {}",
                        self.workspace.tabs[self.workspace.active]
                            .path
                            .as_ref()
                            .unwrap()
                            .display()
                    )
                }
                Err(e) => self.status = e,
            }
        }
    }
    fn request_close(&mut self, index: usize) {
        self.prepare_switch();
        if self.workspace.dirty(&self.editor, index) {
            self.dialog(Dialog::Close(index), String::new());
        } else {
            self.workspace.close(&mut self.editor, index);
        }
    }
    fn request_quit(&mut self) {
        self.finish_drag();
        if (0..self.workspace.tabs.len()).any(|i| self.workspace.dirty(&self.editor, i)) {
            self.dialog(Dialog::Quit, String::new());
        } else {
            self.workspace_ui.quit = true;
        }
    }
    pub(super) fn workspace_shortcuts(&mut self) {
        if is_quit_requested() && self.workspace_ui.dialog.is_none() {
            self.request_quit();
        }
        if self.workspace_ui.dialog.is_some() || self.ui.sign.is_some() || self.game.is_some() {
            return;
        }
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper);
        if !ctrl {
            return;
        }
        if is_key_pressed(KeyCode::N) {
            self.new_tab();
        }
        if is_key_pressed(KeyCode::W) {
            self.request_close(self.workspace.active);
        }
        if is_key_pressed(KeyCode::S) {
            self.finish_drag();
            if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                self.dialog(Dialog::SaveAs { after: None }, "level-copy.json".into());
            } else {
                self.save_tab();
            }
        }
        if is_key_pressed(KeyCode::O) {
            self.load();
        }
        if is_key_pressed(KeyCode::PageDown) {
            self.switch_tab((self.workspace.active + 1) % self.workspace.tabs.len());
        }
        if is_key_pressed(KeyCode::PageUp) {
            self.switch_tab(
                (self.workspace.active + self.workspace.tabs.len() - 1) % self.workspace.tabs.len(),
            );
        }
    }
    pub(super) fn tab_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(
            self.ui.sign.is_none() && self.workspace_ui.dialog.is_none(),
            |ui| {
                egui::ScrollArea::horizontal()
                    .id_salt("level-tabs")
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let mut switch = None;
                            let mut close = None;
                            for i in 0..self.workspace.tabs.len() {
                                let editor = self.workspace.editor(&self.editor, i);
                                let tab = &self.workspace.tabs[i];
                                let name =
                                    tab.path.as_ref().and_then(|p| p.file_name()).map_or_else(
                                        || editor.level.name.clone(),
                                        |n| n.to_string_lossy().into_owned(),
                                    );
                                let dirty = self.workspace.dirty(&self.editor, i);
                                ui.push_id(i, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 2.;
                                        let response = ui.selectable_label(
                                            i == self.workspace.active,
                                            format!("{}{}", name, if dirty { " *" } else { "" }),
                                        );
                                        if response.clicked() {
                                            switch = Some(i);
                                        }
                                        if response.middle_clicked() {
                                            close = Some(i);
                                        }
                                        response.on_hover_text(tab.path.as_ref().map_or_else(
                                            || "Unsaved level".into(),
                                            |p| p.display().to_string(),
                                        ));
                                        if ui
                                            .small_button("×")
                                            .on_hover_text("Close level · Ctrl+W")
                                            .clicked()
                                        {
                                            close = Some(i);
                                        }
                                    });
                                });
                            }
                            if ui.button("+").on_hover_text("New level · Ctrl+N").clicked() {
                                self.new_tab();
                            }
                            if let Some(i) = switch {
                                self.switch_tab(i);
                            }
                            if let Some(i) = close {
                                self.request_close(i);
                            }
                        });
                    });
            },
        );
    }
    pub(super) fn explorer_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(
                    self.workspace
                        .root
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy(),
                )
                .strong(),
            )
            .on_hover_text(self.workspace.root.display().to_string());
            ui.menu_button("…", |ui| {
                if ui.button("New level").clicked() {
                    self.new_tab();
                    ui.close_menu();
                }
                if ui.button("New folder…").clicked() {
                    self.dialog(Dialog::NewFolder, "new-folder".into());
                    ui.close_menu();
                }
                if ui.button("Open folder…").clicked() {
                    self.dialog(
                        Dialog::OpenFolder,
                        self.workspace.root.display().to_string(),
                    );
                    ui.close_menu();
                }
                if ui.button("Refresh").clicked() {
                    self.refresh_explorer();
                    ui.close_menu();
                }
            });
        });
        let tree = self.workspace_ui.tree.clone();
        egui::ScrollArea::both()
            .id_salt("level-explorer")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if tree.is_empty() {
                    ui.label("No levels in this folder");
                }
                for entry in &tree {
                    self.explorer_entry(ui, entry);
                }
            });
    }
    fn explorer_entry(&mut self, ui: &mut egui::Ui, entry: &Entry) {
        let name = entry.path.file_name().unwrap().to_string_lossy();
        let response = if let Some(children) = &entry.children {
            egui::CollapsingHeader::new(name.as_ref())
                .id_salt(&entry.path)
                .show(ui, |ui| {
                    for child in children {
                        self.explorer_entry(ui, child);
                    }
                })
                .header_response
        } else {
            let open = self
                .workspace
                .tabs
                .iter()
                .position(|t| t.path.as_ref() == Some(&entry.path));
            let dirty = open.is_some_and(|i| self.workspace.dirty(&self.editor, i));
            let response = ui.selectable_label(
                open == Some(self.workspace.active),
                format!("{}{}", name, if dirty { " *" } else { "" }),
            );
            if response.clicked() {
                self.open_level(&entry.path);
            }
            response
        };
        response.context_menu(|ui| {
            let relative = entry
                .path
                .strip_prefix(&self.workspace.root)
                .unwrap_or(&entry.path)
                .display()
                .to_string();
            if ui.button("Rename…").clicked() {
                self.dialog(Dialog::Rename(entry.path.clone()), relative.clone());
                ui.close_menu();
            }
            if entry.children.is_none() {
                if ui.button("Duplicate…").clicked() {
                    let stem = entry.path.file_stem().unwrap().to_string_lossy();
                    let parent = std::path::Path::new(&relative).parent().unwrap();
                    self.dialog(
                        Dialog::Duplicate(entry.path.clone()),
                        parent
                            .join(format!("{stem}-copy.json"))
                            .display()
                            .to_string(),
                    );
                    ui.close_menu();
                }
                if ui.button("Move to trash…").clicked() {
                    self.dialog(Dialog::Remove(entry.path.clone()), String::new());
                    ui.close_menu();
                }
            } else if ui.button("New subfolder…").clicked() {
                self.dialog(Dialog::NewFolder, format!("{relative}/new-folder"));
                ui.close_menu();
            }
        });
    }
    pub(super) fn workspace_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.workspace_ui.dialog.clone() else {
            return;
        };
        let mut action = 0;
        egui::Modal::new(egui::Id::new("workspace-dialog")).show(ctx, |ui| {
            ui.set_width(440.);
            ui.heading(match &dialog {
                Dialog::SaveAs {..} => "Save level as", Dialog::Close(_) => "Save changes before closing?",
                Dialog::Rename(_) => "Rename", Dialog::Duplicate(_) => "Duplicate level", Dialog::Remove(_) => "Move level to trash?",
                Dialog::NewFolder => "New folder", Dialog::OpenFolder => "Open folder", Dialog::Quit => "Unsaved levels",
            });
            match &dialog {
                Dialog::Close(i) => { ui.label(&self.workspace.editor(&self.editor, *i).level.name); }
                Dialog::Remove(path) => {
                    ui.label(path.display().to_string());
                    ui.label("The file will move to .trash in this workspace. Unsaved edits in its open tab will be discarded.");
                }
                Dialog::Quit => {
                    for i in 0..self.workspace.tabs.len() {
                        if self.workspace.dirty(&self.editor, i) { ui.label(format!("• {}", self.workspace.editor(&self.editor, i).level.name)); }
                    }
                }
                _ => {
                    if !matches!(dialog, Dialog::OpenFolder) { ui.label(format!("Inside {}", self.workspace.root.display())); }
                    let response = ui.text_edit_singleline(&mut self.workspace_ui.text);
                    if self.workspace_ui.focus { response.request_focus(); self.workspace_ui.focus = false; }
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { action = 1; }
                }
            }
            if !self.workspace_ui.error.is_empty() { ui.colored_label(egui::Color32::LIGHT_RED, &self.workspace_ui.error); }
            ui.horizontal(|ui| {
                if ui.button(match dialog { Dialog::Close(_) => "Save", Dialog::Quit => "Save all and quit", Dialog::Remove(_) => "Move to trash", _ => "Apply" }).clicked() { action = 1; }
                if matches!(dialog, Dialog::Close(_) | Dialog::Quit) && ui.button(if matches!(dialog, Dialog::Quit) { "Discard all and quit" } else { "Discard" }).clicked() { action = 2; }
                if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) { action = 3; }
            });
        });
        if action == 0 {
            return;
        }
        if action == 3 {
            self.workspace_ui.dialog = None;
            return;
        }
        let result = self.apply_dialog(dialog, action);
        if let Err(e) = result {
            self.workspace_ui.error = e;
        }
    }
    fn after_save(&mut self, after: Option<AfterSave>) {
        match after {
            Some(AfterSave::Close(i)) => self.workspace.close(&mut self.editor, i),
            Some(AfterSave::Quit) => self.request_quit(),
            None => {}
        }
    }
    fn apply_dialog(&mut self, dialog: Dialog, action: i32) -> Result<(), String> {
        let text = self.workspace_ui.text.clone();
        match dialog {
            Dialog::Close(i) => {
                if action == 1 {
                    self.switch_tab(i);
                    if self.workspace.tabs[i].path.is_none() {
                        self.dialog(
                            Dialog::SaveAs {
                                after: Some(AfterSave::Close(i)),
                            },
                            "new-level.json".into(),
                        );
                        return Ok(());
                    }
                    self.workspace.save(&mut self.editor)?;
                }
                self.workspace.close(&mut self.editor, i);
            }
            Dialog::SaveAs { after } => {
                self.workspace.save_as(&mut self.editor, &text)?;
                self.status = format!(
                    "Saved {}",
                    self.workspace.tabs[self.workspace.active]
                        .path
                        .as_ref()
                        .unwrap()
                        .display()
                );
                self.workspace_ui.dialog = None;
                self.after_save(after);
                self.refresh_explorer();
                return Ok(());
            }
            Dialog::Rename(path) => self.workspace.rename(&path, &text)?,
            Dialog::Duplicate(path) => {
                self.prepare_switch();
                self.workspace.duplicate(&mut self.editor, &path, &text)?;
            }
            Dialog::Remove(path) => {
                let target = self.workspace.trash(&path)?;
                if let Some(i) = self
                    .workspace
                    .tabs
                    .iter()
                    .position(|t| t.path.as_ref() == Some(&path))
                {
                    self.workspace.close(&mut self.editor, i);
                }
                self.status = format!("Moved to {}", target.display());
            }
            Dialog::NewFolder => self.workspace.create_folder(&text)?,
            Dialog::OpenFolder => {
                let path = PathBuf::from(text.trim())
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                if !path.is_dir() {
                    return Err("Choose a folder".into());
                }
                self.workspace.root = path;
                self.workspace_ui.sidebar = SidebarTab::Explorer;
            }
            Dialog::Quit => {
                if action == 1 {
                    for i in 0..self.workspace.tabs.len() {
                        if self.workspace.dirty(&self.editor, i) {
                            self.switch_tab(i);
                            if self.workspace.tabs[i].path.is_none() {
                                self.dialog(
                                    Dialog::SaveAs {
                                        after: Some(AfterSave::Quit),
                                    },
                                    "new-level.json".into(),
                                );
                                return Ok(());
                            }
                            self.workspace.save(&mut self.editor)?;
                        }
                    }
                }
                self.workspace_ui.quit = true;
            }
        }
        self.workspace_ui.dialog = None;
        self.refresh_explorer();
        Ok(())
    }
    pub fn should_quit(&self) -> bool {
        self.workspace_ui.quit
    }
}
