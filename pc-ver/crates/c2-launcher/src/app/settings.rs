//! Launcher settings and first-run preferences.
use super::*;

impl Launcher {
    pub(super) fn settings_tab(&mut self, ui: &mut egui::Ui) {
        heading(ui, "Settings");
        if panel(ui, |ui| {
            ui.label(RichText::new("Look").color(theme::section()));
            help(
                ui,
                "The launcher's colours, fonts and frames. Legacy is the launcher's earlier look. \
                 The game's own menus have their own settings.",
            );
            let mut changed = false;
            for (look, name) in [
                (theme::Look::Dhc, "DHC OS (default)"),
                (theme::Look::Legacy, "Legacy"),
            ] {
                changed |= ui.radio_value(&mut self.cfg.look, look, name).changed();
            }
            changed
        }) {
            theme::set_look(self.cfg.look);
            style(ui.ctx());
            self.save();
        }
        ui.add_space(8.0);
        if panel(ui, |ui| {
            ui.label(RichText::new("Window").color(theme::section()));
            self.ui_scale_ui(ui)
        }) {
            self.save();
        }
        ui.add_space(8.0);
        panel(ui, |ui| {
            ui.label(RichText::new("Tools folder").color(theme::section()));
            help(
                ui,
                "Where c2-pc, c2-vr, c2-cook and c2-3ds.3dsx (and for .cia builds c2-3ds.elf, makerom \
                 and bannertool) are, if not beside the launcher.",
            );
            ui.horizontal(|ui| {
                let shown = self
                    .cfg
                    .tools
                    .as_ref()
                    .map_or("beside the launcher".to_string(), |p| {
                        p.display().to_string()
                    });
                ui.label(RichText::new(shown).color(theme::path()));
                if ui.button("Browse...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        self.cfg.tools = Some(p);
                        self.save();
                    }
                }
                if self.cfg.tools.is_some() && ui.button("Reset").clicked() {
                    self.cfg.tools = None;
                    self.save();
                }
            });
            for tool in [
                "c2-pc",
                "c2-vr",
                "c2-cook",
                "c2-3ds.3dsx",
                "c2-3ds.elf",
                "makerom",
                "bannertool",
                crate::wiiu::APP,
            ] {
                if (["c2-3ds.3dsx", "c2-3ds.elf", "makerom", "bannertool"].contains(&tool)
                    && !self.shows_3ds())
                    || (tool == crate::wiiu::APP && !self.shows_wiiu())
                {
                    continue;
                }
                let found = find_tool(tool, self.cfg.tools.as_deref());
                let (text, col) = match &found {
                    Some(p) => (format!("{tool}: {}", p.display()), theme::path()),
                    None => (format!("{tool}: not found"), theme::red()),
                };
                ui.label(RichText::new(text).color(col));
            }
        });
        ui.add_space(8.0);
        self.search_dirs_ui(ui);
        if self.ui.mode == Mode::Full {
            ui.add_space(8.0);
            self.script_mods_ui(ui);
        }
        ui.add_space(8.0);
        self.lan_panel(ui);
        ui.add_space(8.0);
        self.storage_panel(ui);
        ui.add_space(8.0);
        if panel(ui, |ui| {
            ui.label(RichText::new("Advanced").color(theme::section()));
            let changed = ui
                .checkbox(
                    &mut self.cfg.show_advanced,
                    "Show the Advanced tab in the instance editor",
                )
                .changed();
            help(
                ui,
                "For modpack makers: the base game's parts, times of day, settings fixed for \
                 players, spawn rules, and experimental options that may change between \
                 versions.",
            );
            changed
        }) {
            self.save();
        }
    }

    /// Where instances' downloads are looked for.
    pub(super) fn search_dirs_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        panel(ui, |ui| {
            ui.label(RichText::new("Mod and add-on folders").color(theme::section()));
            help(
                ui,
                "Where Play, the builds and Fix missing look for an instance's base game and \
                 downloads (each folder in it, up to 4 folders down). Unpack each download \
                 (.zip, .rar, .7z) into its own folder inside one mods folder, add that folder \
                 here, and keep a clean copy of your game there or add its folder too. With \
                 none added: source, source/mods, addons and mods beside the recipes folder.",
            );
            if self.cfg.search_dirs().is_empty() {
                ui.label(RichText::new("No folders yet.").color(theme::dim()));
            }
            let mut remove = None;
            for (i, d) in self.cfg.search_dirs().iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(d.display().to_string()).color(theme::path()));
                    if !self.cfg.mod_dirs.is_empty() && ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.cfg.mod_dirs.remove(i);
                changed = true;
            }
            ui.horizontal(|ui| {
                if ui.button("Add folder...").clicked() {
                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                        changed = self.cfg.add_search_dir(p);
                    }
                }
                if !self.cfg.mod_dirs.is_empty() && ui.button("Reset").clicked() {
                    self.cfg.mod_dirs.clear();
                    changed = true;
                }
            });
        });
        if changed {
            self.save();
        }
    }

    /// The script mods Play runs, and whether each loads.
    pub(super) fn script_mods_ui(&mut self, ui: &mut egui::Ui) {
        let dir = self.ui.scripts_dir.clone();
        panel(ui, |ui| {
            ui.label(RichText::new("Script mods (Lua)").color(theme::section()));
            help(
                ui,
                "Play runs the script mods in this folder with every instance (Play Vanilla \
                 does not): one folder each, with its main.lua and mod.json. What they print \
                 goes to the game's log.",
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new(dir.display().to_string()).color(theme::path()));
                if ui.small_button("Refresh").clicked() {
                    self.ui.scripts = None;
                }
            });
            let mods = self
                .ui
                .scripts
                .get_or_insert_with(|| crate::scripts::list(&dir));
            if mods.is_empty() {
                ui.label(RichText::new("No script mods.").color(theme::dim()));
            }
            for m in mods.iter() {
                ui.horizontal_wrapped(|ui| {
                    let title = if m.version.is_empty() {
                        m.name.clone()
                    } else {
                        format!("{} {}", m.name, m.version)
                    };
                    ui.label(RichText::new(title).color(theme::text()));
                    match &m.problem {
                        None => ui.label(RichText::new("loads").color(theme::green())),
                        Some(why) => ui.label(
                            RichText::new(format!("does not load: {why}")).color(theme::red()),
                        ),
                    };
                });
            }
        });
    }
}
