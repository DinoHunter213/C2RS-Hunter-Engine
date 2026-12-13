//! The launcher window (owner, 2026-11-05): a home screen of instances and
//! Settings; editing an instance shows its Base game, Add-ons and Balance
//! pages; Build asks for the platform and shows only its page. The job log
//! is at the bottom.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, RichText};

use crate::config::{describe_game, install_name, AddOn, Config, MenuStyle, RecipeUse, Target};
use crate::jobs::{is_archive, Job, Step};
use crate::theme;
use crate::{find_tool, Mode};

mod android;
mod builds;
mod dhc_hint;
mod edit;
mod hands_offer;
mod home;
mod lan;
mod menu;
mod new_instance;
mod play;
mod recipes;
mod screen;
mod settings;
mod setup;
pub(crate) mod standalones;
mod storage;
mod survival;
mod three_ds;
mod tuning;
mod update_notice;
mod vanilla;
mod wiiu;
mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// The home screen.
    Instances,
    Settings,
    /// Editing an instance.
    BaseGame,
    AddOns,
    Balance,
    /// Experimental options, shown when enabled in Settings.
    Advanced,
    /// The weapon hands editor, filling the page (opened from Advanced or
    /// an instance's Options).
    Hands,
    /// Building an instance: the platform, then its page.
    Build,
    Windows,
    Android,
    ThreeDs,
    WiiU,
}

impl Tab {
    fn editing(self) -> bool {
        matches!(
            self,
            Tab::BaseGame | Tab::AddOns | Tab::Balance | Tab::Advanced | Tab::Hands
        )
    }

    fn building(self) -> bool {
        matches!(
            self,
            Tab::Build | Tab::Windows | Tab::Android | Tab::ThreeDs | Tab::WiiU
        )
    }
}

/// Configuration, presentation state, and one owner of asynchronous work.
pub struct Launcher {
    cfg: Config,
    ui: View,
    job: crate::jobs::Handle,
}

/// Presentation data only; workers and completion receivers belong to jobs.
struct View {
    mode: Mode,
    tab: Tab,
    note: Option<(String, Color32)>,
    balance: crate::balance::Editor,
    recipe_page: Option<crate::recipe_page::Page>,
    recipe_edit: Option<crate::recipe_edit::Editor>,
    instances: crate::instances::List,
    /// The instance whose platform is being picked after Build.
    build_for: Option<PathBuf>,
    /// Fix missing, while it runs.
    fixing: Option<home::Fixing>,
    dialog: Option<home::Dialog>,
    /// A weapon hands file that came with an imported recipe, to preview.
    hands_offer: Option<hands_offer::Offer>,
    /// The Install over adb confirmation is showing.
    adb_confirm: bool,
    /// The engine APK is older than its source: the source tree to rebuild it
    /// from, while the Build Android package question is showing.
    engine_confirm: Option<PathBuf>,
    /// The instance a phone UI overlay is being extracted for.
    apk_ui_for: Option<PathBuf>,
    storage: storage::Storage,
    /// Sending console builds over the local network; off at start.
    lan: crate::lan::Share,
    /// The script mods as Settings last read them.
    scripts: Option<Vec<crate::scripts::ScriptEntry>>,
    /// Their folder: [`crate::scripts::dir`] (a folder of their own in
    /// tests).
    scripts_dir: PathBuf,
}

/// The egui style for the chosen look: colours, square or rounded frames,
/// and monospace text under the DHC look. Called at start-up and when the
/// look changes (the colour functions are read every frame).
pub(crate) fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    let corner = egui::CornerRadius::same(theme::corner());
    v.window_corner_radius = corner;
    v.menu_corner_radius = corner;
    v.panel_fill = theme::bg();
    v.window_fill = theme::panel();
    v.extreme_bg_color = theme::well();
    v.faint_bg_color = theme::panel();
    v.override_text_color = Some(theme::text());
    v.hyperlink_color = theme::gold();
    v.selection.bg_fill = theme::green();
    v.selection.stroke.color = theme::gold();
    v.widgets.noninteractive.bg_fill = theme::panel();
    v.widgets.noninteractive.weak_bg_fill = theme::panel();
    v.widgets.noninteractive.bg_stroke.color = theme::panel_hi();
    v.widgets.inactive.bg_fill = theme::button();
    v.widgets.inactive.weak_bg_fill = theme::button();
    v.widgets.hovered.bg_fill = theme::panel_hi();
    v.widgets.hovered.weak_bg_fill = theme::panel_hi();
    v.widgets.hovered.fg_stroke.color = theme::hover();
    v.widgets.active.bg_fill = theme::green();
    v.widgets.active.weak_bg_fill = theme::green();
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = corner;
    }
    ctx.set_visuals(v);
    let family = match theme::look() {
        theme::Look::Dhc => egui::FontFamily::Monospace,
        theme::Look::Legacy => egui::FontFamily::Proportional,
    };
    ctx.all_styles_mut(|s| {
        for font in s.text_styles.values_mut() {
            font.family = family.clone();
        }
    });
    screen::scroll_style(ctx);
}

pub(crate) use screen::steam_game_mode;
pub(crate) use vanilla::play_vanilla_hint;

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(20.0).color(theme::sand()).strong());
}

/// A row picking the user's own picture (a PNG of `size`): the file, a
/// warning if it is another size, Browse and Clear. Whether it changed.
fn art_picker(
    ui: &mut egui::Ui,
    label: &str,
    size: (u32, u32),
    slot: &mut Option<std::path::PathBuf>,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(format!("{label} ({}x{} PNG):", size.0, size.1));
        match slot.as_ref() {
            Some(p) => {
                ui.label(RichText::new(p.display().to_string()).color(theme::path()));
                match crate::cia::png_size(p) {
                    Some(s) if s == size => {}
                    Some((w, h)) => {
                        ui.label(RichText::new(format!("is {w}x{h}")).color(theme::red()));
                    }
                    None => {
                        ui.label(RichText::new("not a PNG").color(theme::red()));
                    }
                }
            }
            None => help(ui, "from the game's menu picture"),
        }
        if ui.button("Browse...").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter(label, &["png"])
                .pick_file()
            {
                *slot = Some(p);
                changed = true;
            }
        }
        if slot.is_some() && ui.small_button("Clear").clicked() {
            *slot = None;
            changed = true;
        }
    });
    changed
}

pub(crate) fn help(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::dim()));
}

/// A framed box like the game menus' panels.
pub(crate) fn panel<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::panel())
        .stroke(egui::Stroke::new(1.0, theme::panel_hi()))
        .inner_margin(10.0)
        .corner_radius(theme::corner())
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn big_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(text).size(18.0).color(theme::gold()).strong())
            .min_size(egui::vec2(180.0, 40.0))
            .fill(theme::green()),
    )
    .clicked()
}

/// A build's BUILD button, with what keeps it greyed out listed under it
/// (owner's report 2026-11-05: greyed out with no reason given).
fn build_button(ui: &mut egui::Ui, blockers: &[String], busy: bool) -> bool {
    let go = big_button(ui, "BUILD", blockers.is_empty() && !busy);
    if busy {
        help(ui, "Wait for the current operation to finish.");
    }
    for b in blockers {
        ui.label(RichText::new(format!("Not ready: {b}")).color(theme::red()));
    }
    go
}

/// Why `game` can't be built from, if it can't.
fn game_blocker(game: Option<&Path>, instance: bool) -> Option<String> {
    match game {
        None if instance => {
            Some("the instance has no game: Edit it and choose its base game".into())
        }
        None => Some("pick an instance to build on the Instances page".into()),
        Some(g) if describe_game(g).is_none() => {
            Some(format!("no game (a HUNTDAT folder) in {}", g.display()))
        }
        Some(_) => None,
    }
}

impl Launcher {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: Mode) -> Self {
        // Asked first: loading can set a broken file aside.
        let new_player = update_notice::new_player(&crate::config::data_dir());
        let (mut cfg, unread) = Config::load();
        if new_player {
            update_notice::mark_all_seen(&mut cfg.notices_seen);
        }
        theme::set_look(cfg.look);
        style(&cc.egui_ctx);
        let pending = crate::publish::pending(&crate::config::data_dir());
        let unfinished = (!pending.is_empty()).then(|| format!("Unfinished install transactions: {}. Inspect data (new output) and previous (backup); close other launchers before recovery.", pending.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")));
        let (mut balance, unread_balance) = crate::balance::Editor::load();
        let notes: Vec<String> = unread
            .into_iter()
            .chain(unread_balance)
            .chain(unfinished)
            .collect();
        balance.mobile = cfg_mobile(&cfg);
        let ui = View {
            mode,
            tab: Tab::Instances,
            note: (!notes.is_empty()).then(|| (notes.join("\n"), theme::red())),
            balance,
            recipe_page: None,
            recipe_edit: None,
            instances: Default::default(),
            build_for: None,
            fixing: None,
            dialog: None,
            hands_offer: None,
            adb_confirm: false,
            engine_confirm: None,
            apk_ui_for: None,
            storage: Default::default(),
            lan: Default::default(),
            scripts: None,
            scripts_dir: crate::scripts::dir(),
        };
        Self {
            cfg,
            ui,
            job: Default::default(),
        }
    }

    fn poll_job(&mut self) {
        if let Some(result) = self.job.poll() {
            match result {
                Ok(crate::jobs::Completion::Imported(out)) => self.import_done(out),
                Ok(crate::jobs::Completion::BaseMatch(m)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (game, id) = *m;
                        editor.base_matched(game, id);
                    }
                }
                Ok(crate::jobs::Completion::RecipeBalance(values)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.values_read(*values);
                    }
                }
                Ok(crate::jobs::Completion::HandsWeapons(list)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.hands_weapons_read(list);
                    }
                }
                Ok(crate::jobs::Completion::VariantCatalog(catalog)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.catalog_read(*catalog);
                    }
                }
                Ok(crate::jobs::Completion::AreaOverview(picture)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (area, rgba) = *picture;
                        editor.overview_read(area, rgba);
                    }
                }
                Ok(crate::jobs::Completion::ApkBase { out, for_recipe }) => {
                    self.apk_base_done(out, for_recipe)
                }
                Ok(crate::jobs::Completion::ApkUi { out }) => self.apk_ui_done(out),
                Ok(crate::jobs::Completion::Pinned(pinned)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (kind, entry, dir) = *pinned;
                        editor.pinned(kind, entry, dir);
                    }
                }
                Ok(crate::jobs::Completion::ReuseChecked(checked)) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        let (key, verdict) = *checked;
                        editor.reuse_checked(key, verdict);
                    }
                }
                Ok(crate::jobs::Completion::Recipe(messages)) => {
                    if let Some(page) = &mut self.ui.recipe_page {
                        page.apply(messages);
                    }
                }
                Ok(crate::jobs::Completion::Addons(paths)) => self.add_addons(paths),
                Ok(crate::jobs::Completion::Played(p)) => {
                    let (instance, secs, error) = *p;
                    self.played(instance, secs, error);
                }
                Ok(crate::jobs::Completion::Saved(saved)) => {
                    let (r, u) = *saved;
                    self.saving_done(r, u);
                }
                Err(e) => {
                    if let Some(editor) = &mut self.ui.recipe_edit {
                        editor.failed(&e);
                    }
                    if let Some(page) = &mut self.ui.recipe_page {
                        page.failed(&e);
                    }
                    self.ui.note = Some((e, theme::red()));
                }
            }
        }
    }

    fn start_job(&mut self, title: impl Into<String>, steps: Vec<Step>) {
        if let Err(e) = self.job.start(title, steps) {
            self.ui.note = Some((e, theme::red()));
        }
    }

    /// This launcher builds for the 3DS (the full one, or the 3DS builder).
    fn shows_3ds(&self) -> bool {
        self.ui.mode != Mode::WiiU
    }

    fn shows_wiiu(&self) -> bool {
        self.ui.mode != Mode::ThreeDs
    }

    fn save(&mut self) {
        self.cfg.remember_builds();
        let told = self.cfg.store();
        self.report_save("Settings", told);
    }

    /// Shows what a settings save has to say, if anything.
    fn report_save(&mut self, what: &str, saved: Result<Option<String>, String>) {
        let told = saved.unwrap_or_else(|e| Some(format!("{what} not saved: {e}")));
        if let Some(m) = told {
            self.ui.note = Some((m, theme::red()));
        }
    }

    fn busy(&self) -> bool {
        self.job.busy()
    }

    fn can_start_operation(&mut self) -> bool {
        if self.busy() {
            self.ui.note = Some((
                "Wait for the current operation to finish.".into(),
                theme::red(),
            ));
            false
        } else {
            true
        }
    }

    fn instance_build_heading(&mut self, ui: &mut egui::Ui) {
        if let Some(r) = self.active_recipe() {
            ui.label(RichText::new(format!("Instance: {}", r.id())).color(theme::section()));
            help(ui, "Rebuilds from the saved recipe using the current tools and app. Output choices are remembered for this instance.");
        }
    }

    /// Why a package build button is greyed out, in a sentence under it:
    /// a task running, no saved instance in use, or no output folder.
    fn build_blocker(&self, output_set: bool) -> Option<&'static str> {
        if self.busy() {
            Some("Waiting for the running task to finish.")
        } else if self.active_recipe().is_none() {
            Some("Choose a saved instance first (Home page).")
        } else if !output_set {
            Some("Choose an output folder first.")
        } else {
            None
        }
    }

    fn dropped(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let first = files[0].clone();
        let ext_is =
            |p: &PathBuf, e: &str| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(e));
        if self.ui.recipe_edit.is_some() {
            self.dropped_on_editor(files);
            return;
        }
        if !self.can_start_operation() {
            return;
        }
        // A recipe opens its page; while it is open, folders dropped are
        // looked through for its entries, and an APK is its game.
        if ext_is(&first, "toml") {
            self.open_recipe(first);
            return;
        }
        if let Some(p) = &mut self.ui.recipe_page {
            if ext_is(&first, "apk") && p.is_apk_base() {
                self.base_from_apk(first, true);
                return;
            }
            if files.iter().all(|f| f.is_dir()) {
                p.scan(files);
                p.dispatch(&mut self.job);
                return;
            }
        }
        self.ui.note = Some((
            "To add a game or add-ons, open an instance with Edit (or make a new one) and drop \
             them there."
                .into(),
            theme::text(),
        ));
    }

    /// Dropped while editing: an APK or a game folder on the Base game page
    /// is the base game; folders elsewhere are added as add-ons.
    fn dropped_on_editor(&mut self, files: Vec<PathBuf>) {
        let busy = self.busy();
        let Some(e) = &mut self.ui.recipe_edit else {
            return;
        };
        if busy || e.working() {
            self.ui.note = Some((
                "Wait for the current operation to finish.".into(),
                theme::red(),
            ));
            return;
        }
        let first = files[0].clone();
        // A weapon hands file on the editor or the Advanced page: previewed.
        if matches!(self.ui.tab, Tab::Hands | Tab::Advanced)
            && first
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
        {
            if let Err(msg) = e.hands_import_file(first) {
                self.ui.note = Some((msg, theme::red()));
            }
            return;
        }
        if first
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("apk"))
        {
            self.ui.tab = Tab::BaseGame;
            self.base_from_apk(first, true);
            return;
        }
        if self.ui.tab == Tab::BaseGame && describe_game(&first).is_some() {
            e.set_game(first);
            return;
        }
        let (dirs, other): (Vec<PathBuf>, Vec<PathBuf>) =
            files.into_iter().partition(|f| f.is_dir());
        if !other.is_empty() {
            self.ui.note = Some((
                "Only folders can be added here: unpack archives (.zip, .rar, .7z) first.".into(),
                theme::red(),
            ));
        }
        if !dirs.is_empty() {
            e.queue_pins(crate::recipe_edit::Kind::AddOn, dirs);
            self.ui.tab = Tab::AddOns;
        }
    }
}

fn log_panel(ui: &mut egui::Ui, job: &Job) {
    let (status, col) = match job.result() {
        None => ("working...", theme::gold()),
        Some(true) => ("done", theme::text()),
        Some(false) => ("failed", theme::red()),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(&job.title).color(theme::sand()).strong());
        ui.label(RichText::new(status).color(col));
        if job.result().is_none() {
            ui.spinner();
        }
    });
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .max_height(160.0)
        .show(ui, |ui| {
            for l in job.lines() {
                ui.label(RichText::new(l).monospace().size(12.0));
            }
        });
}

impl eframe::App for Launcher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        screen::fit_screen(&ctx, self.cfg.ui_scale);
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if ctx.input(|i| i.viewport().close_requested()) {
            self.close_window();
        }
        self.poll_job();
        self.dropped(dropped);
        self.fix_step();
        self.lan_follow_outputs();
        let mut next = None;
        let busy = self.busy();
        if let Some(p) = &mut self.ui.recipe_page {
            p.dispatch(&mut self.job);
            if p.working() {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            } else if p.ready() && !busy {
                next = p.next.take();
            }
        }
        if let Some(destination) = next {
            self.use_recipe(destination == crate::instances::Destination::Play);
            if destination == crate::instances::Destination::PlayVr {
                self.play_vr();
            }
            if destination == crate::instances::Destination::PlayVanilla {
                self.play_vanilla();
            }
            self.ui.tab = match destination {
                crate::instances::Destination::Play
                | crate::instances::Destination::PlayVr
                | crate::instances::Destination::PlayVanilla => Tab::Instances,
                crate::instances::Destination::Windows => Tab::Windows,
                crate::instances::Destination::Android => Tab::Android,
                crate::instances::Destination::ThreeDs => Tab::ThreeDs,
                crate::instances::Destination::WiiU => Tab::WiiU,
            };
        }
        // Editing shows only the editor's pages; anything else leaves it.
        if self.ui.recipe_edit.is_some() && !self.ui.tab.editing() {
            self.ui.tab = Tab::BaseGame;
        } else if self.ui.recipe_edit.is_none() && self.ui.tab.editing() {
            self.ui.tab = Tab::Instances;
        }
        if self.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        egui::Panel::top("tabs")
            .frame(egui::Frame::new().fill(theme::panel()).inner_margin(8.0))
            .show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("log")
            .frame(egui::Frame::new().fill(theme::panel()).inner_margin(8.0))
            .show(ui, |ui| {
                if let Some((n, c)) = &self.ui.note {
                    ui.label(RichText::new(n).color(*c));
                }
                match self.job.current() {
                    Some(j) => log_panel(ui, j),
                    None => help(
                        ui,
                        "Drop game folders, APKs or add-ons on an instance's Edit pages.",
                    ),
                }
            });
        if self.ui.tab.editing() {
            egui::Panel::bottom("edit-bar")
                .frame(egui::Frame::new().fill(theme::panel_hi()).inner_margin(8.0))
                .show(ui, |ui| self.edit_bar(ui));
        } else if self.ui.tab.building() {
            egui::Panel::bottom("build-bar")
                .frame(egui::Frame::new().fill(theme::panel_hi()).inner_margin(8.0))
                .show(ui, |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Cancel").size(16.0))
                                .min_size(egui::vec2(120.0, 30.0)),
                        )
                        .on_hover_text("Back to the instances.")
                        .clicked()
                    {
                        self.go_home();
                    }
                });
        }
        // The editor's own jobs (reading its game, pinning) leave it usable.
        let editor_job = self
            .ui
            .recipe_edit
            .as_ref()
            .is_some_and(|e| e.reading() || e.working());
        let enabled = !self.busy() || editor_job;
        egui::CentralPanel::default().show(ui, |ui| {
            // The hands editor fills the page and scrolls its own lists.
            if self.ui.tab == Tab::Hands {
                ui.add_enabled_ui(enabled, |ui| self.page(ui));
                return;
            }
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .auto_shrink(false)
                .show(ui, |ui| {
                    ui.add_enabled_ui(enabled, |ui| self.page(ui));
                });
        });
        self.dialogs(&ctx);
        self.hands_offer_dialog(&ctx);
        self.update_notice(&ctx);
    }
}

impl Launcher {
    /// The page for the current tab.
    fn page(&mut self, ui: &mut egui::Ui) {
        match self.ui.tab {
            Tab::Instances => self.instances_tab(ui),
            Tab::Settings => self.settings_tab(ui),
            Tab::BaseGame | Tab::AddOns | Tab::Balance | Tab::Advanced => self.edit_tab(ui),
            Tab::Hands => self.hands_tab(ui),
            Tab::Build => self.build_pick_tab(ui),
            Tab::Windows => self.windows_tab(ui),
            Tab::Android => self.android_tab(ui),
            Tab::ThreeDs => self.three_ds_tab(ui),
            Tab::WiiU => self.wiiu_tab(ui),
        }
    }

    /// The title and the tabs of the current screen: Instances and
    /// Settings at home, the editor's pages while editing, none while
    /// building (Cancel at the bottom goes back).
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("CARNIVORES 2")
                    .size(22.0)
                    .color(theme::gold())
                    .strong(),
            );
            ui.add_space(16.0);
            let tabs: Vec<(Tab, &str)> = if let Some(e) = &self.ui.recipe_edit {
                ui.label(
                    RichText::new(format!(
                        "Editing {}",
                        crate::instances::display_name(&e.recipe)
                    ))
                    .size(16.0)
                    .color(theme::sand()),
                );
                ui.add_space(12.0);
                let mut t = vec![(Tab::BaseGame, "Base game"), (Tab::AddOns, "Add-ons")];
                // The Wii U reads the game's files as they are: no balance yet.
                if self.ui.mode != Mode::WiiU {
                    t.push((Tab::Balance, "Balance"));
                }
                if self.cfg.show_advanced {
                    t.push((Tab::Advanced, "Advanced"));
                }
                t
            } else if self.ui.tab.building() {
                let name = self.active_recipe().map(|r| r.id()).unwrap_or_default();
                let platform = match self.ui.tab {
                    Tab::Windows => "Windows",
                    Tab::Android => "Android",
                    Tab::ThreeDs => "3DS",
                    Tab::WiiU => "Wii U",
                    _ => "",
                };
                ui.label(
                    RichText::new(format!("Build {platform}"))
                        .size(16.0)
                        .color(theme::sand()),
                );
                if !name.is_empty() && self.ui.tab != Tab::Build {
                    ui.label(RichText::new(name).color(theme::dim()));
                }
                Vec::new()
            } else {
                vec![(Tab::Instances, "Instances"), (Tab::Settings, "Settings")]
            };
            for (t, name) in tabs {
                let col = if self.ui.tab == t {
                    theme::gold()
                } else {
                    theme::text()
                };
                if ui
                    .selectable_label(self.ui.tab == t, RichText::new(name).size(16.0).color(col))
                    .clicked()
                {
                    self.ui.tab = t;
                }
            }
        });
    }
}

/// The mobile values file the config names, if it reads.
fn cfg_mobile(cfg: &Config) -> Option<c2_mods::balance::Balance> {
    cfg.mobile_values
        .as_deref()
        .and_then(|p| c2_mods::balance::Balance::load(p).ok())
}

#[cfg(test)]
mod operation_tests;
