//! The launcher's screens and entry points, without game data.
use super::*;

mod accepted_base;
mod first_run;
mod overlay;

pub(super) fn launcher() -> Launcher {
    Launcher {
        cfg: Config::default(),
        ui: View {
            mode: Mode::Full,
            tab: Tab::Instances,
            note: None,
            balance: Default::default(),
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
            // Not the real one, which may hold the tester's script mods, and
            // never made, so no stray folder is read either.
            scripts_dir: std::env::temp_dir()
                .join(format!("c2-launcher-no-scripts-{}", std::process::id())),
        },
        job: Default::default(),
    }
}

#[test]
fn all_entry_points_keep_the_current_job_and_pending_result() {
    let mut app = launcher();
    app.job
        .start_task("pending", |_| Ok(crate::jobs::Completion::Recipe(vec![])))
        .unwrap();
    app.import_apk("input.apk".into());
    app.import_ice_age("input".into());
    app.base_from_apk("input.apk".into(), true);
    app.add_addons(vec!["input.zip".into()]);
    app.play();
    app.play_vr();
    app.build_3ds();
    app.build_wiiu();
    app.build_windows();
    app.build_android();
    app.install_android();
    app.save_instance();
    app.open_recipe("missing.toml".into());
    app.edit_recipe(Path::new("missing.toml"));
    app.clone_recipe(Path::new("missing.toml"), "copy");
    app.dropped(vec!["missing.toml".into()]);
    assert_eq!(app.job.current().unwrap().title, "pending");
    assert!(app.busy());
    assert!(app.cfg.base.is_none());
    assert!(app.cfg.recipe.is_none());
    assert!(app.ui.recipe_page.is_none());
    assert!(app.ui.recipe_edit.is_none());
    assert!(app.ui.note.is_some());
}

#[test]
fn all_tabs_render_without_game_data() {
    let mut app = launcher();
    let ctx = egui::Context::default();
    for tab in [
        Tab::Instances,
        Tab::Settings,
        Tab::BaseGame,
        Tab::AddOns,
        Tab::Balance,
        Tab::Advanced,
        Tab::Hands,
        Tab::Build,
        Tab::Windows,
        Tab::Android,
        Tab::ThreeDs,
        Tab::WiiU,
    ] {
        app.ui.tab = tab;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                app.top_bar(ui);
                app.page(ui);
            });
        });
        output.textures_delta.clear();
    }
}

#[test]
fn editing_an_instance_shows_its_pages_and_cancel_restores_it() {
    let t = crate::publish::tests::Temp::new();
    let path = t.0.join("inst.toml");
    std::fs::write(&path, "[recipe]\nid = 'inst'\nname = 'Inst'\n").unwrap();
    let mut app = launcher();
    app.edit_recipe(&path);
    assert_eq!(app.ui.tab, Tab::BaseGame);
    assert!(
        !app.ui.recipe_edit.as_ref().expect("editing").changed(),
        "opening is not a change"
    );
    // No game yet: nothing is read (no job writes to the data folder).
    let ctx = egui::Context::default();
    for tab in [Tab::BaseGame, Tab::AddOns, Tab::Balance, Tab::Advanced] {
        app.ui.tab = tab;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.page(ui));
        });
        output.textures_delta.clear();
    }
    let e = app.ui.recipe_edit.as_mut().expect("editing");
    e.recipe.recipe.name = "Renamed".into();
    e.set_game(t.0.join("game"));
    assert!(e.changed());
    app.discard_edit();
    let e = app.ui.recipe_edit.as_ref().expect("editing");
    assert!(!e.changed());
    assert_eq!(e.recipe.recipe.name, "Inst");
    assert_eq!(app.cfg.recipe.as_ref().and_then(|u| u.game.clone()), None);
}

/// Owner's report 2026-11-05: every instance showed JPHL, the folder left
/// on the old Game tab. Nothing an instance plays comes from it.
#[test]
fn an_instance_never_takes_the_old_game_tabs_folder() {
    let t = crate::publish::tests::Temp::new();
    let game = |name: &str| {
        let g = t.0.join(name);
        std::fs::create_dir_all(g.join("HUNTDAT")).unwrap();
        std::fs::write(g.join("HUNTDAT/_RES.TXT"), "characters {\n}\n.\n").unwrap();
        g
    };
    let (old, own, retail) = (game("old-tab"), game("own"), game("retail"));
    let recipe = |name: &str, base: &str| {
        let p = t.0.join(format!("{name}.toml"));
        std::fs::write(&p, format!("[recipe]\nid = '{name}'\nbase = '{base}'\n")).unwrap();
        p
    };
    let mut app = launcher();
    app.cfg.base = Some(old.clone());
    app.cfg.menu_style = MenuStyle::Original;
    let used = |path: PathBuf, game: Option<PathBuf>| RecipeUse {
        path,
        game,
        overlays: Some(Vec::new()),
        on: true,
        ..Default::default()
    };
    // Its own game, and no Carnivores 2 known: the game's own menus.
    app.cfg.recipe = Some(used(recipe("sa", "sa"), Some(own.clone())));
    let args = app.play_args();
    let shown = |p: &Path| args.iter().any(|a| a == &p.display().to_string());
    assert!(shown(&own) && !shown(&old), "{args:?}");
    // The original's menus come from an instance on the retail game.
    app.cfg
        .remembered
        .push(used(recipe("vanilla", "c2-vanilla"), Some(retail.clone())));
    let args = app.play_args();
    assert!(
        args.iter().any(|a| a == &retail.display().to_string()),
        "{args:?}"
    );
    assert!(
        !args.iter().any(|a| a == &old.display().to_string()),
        "{args:?}"
    );
    // No game of its own: none lent.
    app.cfg.recipe = Some(used(recipe("none", ""), None));
    assert!(app.recipe_game(app.active_recipe().unwrap()).is_empty());
}

/// A standalone instance (Triassic) took the Game tab's Modder's Edition
/// overlay: Carnivores 2's animals in its hunt menu and hunts, and in the
/// editor's Advanced lists. Only Carnivores 2 instances take those overlays.
#[test]
fn a_standalone_instance_never_takes_the_game_tabs_overlays() {
    let t = crate::publish::tests::Temp::new();
    let dir = |name: &str| {
        let g = t.0.join(name);
        std::fs::create_dir_all(g.join("HUNTDAT")).unwrap();
        g
    };
    let (triassic, c2, mee) = (dir("triassic"), dir("c2"), dir("mee"));
    let recipe = |name: &str, base: &str, extra: &str| {
        let p = t.0.join(format!("{name}.toml"));
        std::fs::write(
            &p,
            format!("[recipe]\nid = '{name}'\nbase = '{base}'\n{extra}"),
        )
        .unwrap();
        p
    };
    let mut app = launcher();
    app.cfg.overlays = vec![mee.clone()];
    let used = |path: PathBuf, game: &Path, overlays: Option<Vec<PathBuf>>| RecipeUse {
        path,
        game: Some(game.to_path_buf()),
        overlays,
        on: true,
        ..Default::default()
    };
    let tri = recipe("tri", "carnivores-triassic", "");
    // The Game tab on the same folder: still not inherited.
    app.cfg.base = Some(triassic.clone());
    let u = used(tri.clone(), &triassic, None);
    assert_eq!(app.recipe_game_with_overlays(&u), vec![triassic.clone()]);
    // A copy saved into the instance by an earlier version: dropped.
    let u = used(tri.clone(), &triassic, Some(vec![mee.clone()]));
    assert_eq!(app.recipe_game_with_overlays(&u), vec![triassic.clone()]);
    // An overlay the instance was given on purpose: kept.
    let own = dir("patch");
    let u = used(tri, &triassic, Some(vec![own.clone()]));
    assert_eq!(app.recipe_game_with_overlays(&u), [triassic, own]);
    // A Carnivores 2 instance combining standalones still takes them.
    app.cfg.base = Some(c2.clone());
    let combo = recipe(
        "combo",
        "c2-vanilla",
        "[[standalones]]\nid = 'tri'\n[standalones.files]\n'HUNTDAT/X.CAR' = 'sha256:00'\n",
    );
    let u = used(combo, &c2, None);
    assert_eq!(app.recipe_game_with_overlays(&u), [c2, mee]);
}

#[test]
fn the_advanced_tab_is_hidden_until_enabled_in_settings() {
    let t = crate::publish::tests::Temp::new();
    let path = t.0.join("inst.toml");
    std::fs::write(&path, "[recipe]\nid = 'inst'\nname = 'Inst'\n").unwrap();
    let mut app = launcher();
    assert!(!app.cfg.show_advanced, "off by default");
    app.edit_recipe(&path);
    let ctx = egui::Context::default();
    let show = |app: &mut Launcher| {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |ui| app.page(ui));
        });
        output.textures_delta.clear();
    };
    // Hidden: the editor goes back to its first page.
    app.ui.tab = Tab::Advanced;
    show(&mut app);
    assert_eq!(app.ui.tab, Tab::BaseGame);
    app.cfg.show_advanced = true;
    app.ui.tab = Tab::Advanced;
    show(&mut app);
    assert_eq!(app.ui.tab, Tab::Advanced);
}

#[test]
fn android_warns_about_a_base_game_with_no_game_data() {
    let app = launcher();
    let t = crate::publish::tests::Temp::new();
    let (empty, pc, apk) = (t.0.join("empty"), t.0.join("pc-game"), t.0.join("apk-game"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(pc.join("HUNTDAT")).unwrap();
    std::fs::create_dir_all(apk.join("HUNTDAT/MOBILE")).unwrap();
    std::fs::write(apk.join(c2_mods::mobile_base::SOURCE_APK), "sha256:0").unwrap();
    let used = |game: Option<PathBuf>| RecipeUse {
        path: t.0.join("r.toml"),
        game,
        overlays: None,
        folders: Default::default(),
        on: true,
    };
    let problem = app
        .android_base_problem(&used(Some(empty)))
        .unwrap_or_default();
    assert!(problem.contains("empty"), "{problem}");
    assert!(app.android_base_problem(&used(None)).is_some());
    assert!(app.android_base_problem(&used(Some(apk))).is_none());
    // A PC game with no phone kit asks for the APK as an overlay.
    assert_eq!(
        app.android_base_problem(&used(Some(pc))).as_deref(),
        Some(crate::android::UI_OVERLAY_PROBLEM)
    );
}

/// A PC game needs the UI-only overlay to reach the app with the phone's
/// menus: with it (a layer carrying `HUNTDAT/MOBILE`) there is no problem,
/// and the player can still choose the DHC OS terminal alone.
#[test]
fn a_pc_game_asks_for_the_apk_overlay_until_it_has_one_or_the_player_declines() {
    let app = launcher();
    let t = crate::publish::tests::Temp::new();
    let (pc, ui) = (t.0.join("pc-game"), t.0.join("ui"));
    std::fs::create_dir_all(pc.join("HUNTDAT")).unwrap();
    std::fs::create_dir_all(ui.join("HUNTDAT/MOBILE")).unwrap();
    std::fs::write(
        ui.join(c2_mods::mobile_base::UI_MARKER),
        "c2rs-phone-ui 1\nkind = ui-overlay\nsource-apk = sha256:0\n",
    )
    .unwrap();
    let recipe = t.0.join("r.toml");
    let used = |overlays: Option<Vec<PathBuf>>| RecipeUse {
        path: recipe.clone(),
        game: Some(pc.clone()),
        overlays,
        folders: Default::default(),
        on: true,
    };
    let problem = |app: &Launcher, r: &RecipeUse| app.android_base_problem(r);
    assert_eq!(
        problem(&app, &used(None)).as_deref(),
        Some(crate::android::UI_OVERLAY_PROBLEM)
    );
    // An overlay layer with the kit (the Game tab's, or this instance's own
    // beside its base) passes.
    assert!(crate::android::phone_kit_problem(std::slice::from_ref(&pc)).is_some());
    assert!(crate::android::phone_kit_problem(&[pc.clone(), ui.clone()]).is_none());
    // The overlay folder is a game folder to the launcher, not a game: it
    // is not taken for the mobile game, and a PC game with it stays one.
    assert!(!crate::config::is_phone_game(&ui));
    assert!(crate::config::is_ui_overlay_only(&ui));
    assert_eq!(
        crate::config::describe_game(&ui),
        Some("the phone's menus and touch art from your APK (an overlay, not a game)")
    );
    let (merged, base) = (t.0.join("merged"), crate::config::base_install(&pc));
    std::fs::create_dir_all(merged.join("HUNTDAT/MOBILE")).unwrap();
    std::fs::write(merged.join("HUNTDAT/_RES.TXT"), "x").unwrap();
    std::fs::copy(
        ui.join(c2_mods::mobile_base::UI_MARKER),
        merged.join(c2_mods::mobile_base::UI_MARKER),
    )
    .unwrap();
    assert!(!crate::config::is_phone_game(&merged));
    assert_eq!(crate::config::base_install(&merged), base);
    assert_eq!(crate::config::describe_game(&merged), Some("Carnivores 2"));
    // A game built from the APK is still one, with or without the overlay.
    std::fs::write(merged.join(c2_mods::mobile_base::SOURCE_APK), "sha256:0").unwrap();
    assert!(crate::config::is_phone_game(&merged));
}

#[test]
fn a_greyed_build_button_says_why() {
    let mut app = launcher();
    app.cfg.recipe = None;
    assert!(app.build_blocker(true).unwrap().contains("instance"));
    app.cfg.recipe = Some(RecipeUse {
        path: PathBuf::from("r.toml"),
        game: None,
        overlays: None,
        folders: Default::default(),
        on: true,
    });
    assert!(app.build_blocker(false).unwrap().contains("output folder"));
    assert!(app.build_blocker(true).is_none());
}

/// Play Vanilla, Remove and Restore defaults are separate operations: only
/// the last two write the recipe, each changing its own section only.
mod play_vanilla {
    use super::*;
    use c2_mods::classic::{advanced_summary, Advanced};
    use c2_mods::recipe::Recipe;

    const ADVANCED: &str = "# shared by a friend\n[recipe]\nid = 'adv'\nname = 'Adv'\n\n\
        [settings.balance]\nstart = 200\n\n\
        [settings.predation]\nenabled = true\npriority = 'prey'\n\n\
        [settings.flee]\nenabled = true\nmax_distance = 40\n\n\
        [settings.rules.locks]\nteleport = true\n";

    fn instance(t: &crate::publish::tests::Temp) -> PathBuf {
        let path = t.0.join("adv.toml");
        std::fs::write(&path, ADVANCED).unwrap();
        path
    }

    fn using(app: &mut Launcher, path: &Path) {
        app.cfg.recipe = Some(RecipeUse {
            path: path.to_path_buf(),
            on: true,
            ..Default::default()
        });
    }

    #[test]
    fn play_vanilla_adds_classic_and_leaves_the_recipe_byte_identical() {
        let t = crate::publish::tests::Temp::new();
        let path = instance(&t);
        let mut app = launcher();
        using(&mut app, &path);
        let args = app.game_args(true);
        assert!(args.iter().any(|a| a == "--classic"), "{args:?}");
        assert!(args
            .windows(2)
            .any(|w| w[0] == "--recipe" && Path::new(&w[1]) == path));
        assert!(!app.game_args(false).iter().any(|a| a == "--classic"));
        // Started (stopped here by the job in progress, before any game):
        // the recipe file is not written.
        app.job
            .start_task("pending", |_| Ok(crate::jobs::Completion::Recipe(vec![])))
            .unwrap();
        app.play_vanilla();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ADVANCED);
        // No instance in use: no `--classic` for a plain setup.
        app.cfg.recipe = None;
        assert!(!app.game_args(true).iter().any(|a| a == "--classic"));
    }

    #[test]
    fn play_runs_the_script_mods_that_load_and_play_vanilla_runs_none() {
        let t = crate::publish::tests::Temp::new();
        let good = t.0.join("scripts").join("good");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(good.join("main.lua"), "print('hi')").unwrap();
        let mut app = launcher();
        app.ui.scripts_dir = t.0.join("scripts");
        let script_mods = |args: Vec<String>| -> Vec<String> {
            args.windows(2)
                .filter(|w| w[0] == "--script-mod")
                .map(|w| w[1].clone())
                .collect()
        };
        let good = vec![good.display().to_string()];
        // A plain setup, then an instance.
        assert_eq!(script_mods(app.game_args(false)), good, "Play");
        assert!(!app.game_args(true).contains(&"--script-mod".into()));
        let path = instance(&t);
        using(&mut app, &path);
        assert_eq!(script_mods(app.game_args(false)), good, "Play");
        let vanilla = app.game_args(true);
        assert!(vanilla.contains(&"--classic".into()), "{vanilla:?}");
        assert!(!vanilla.contains(&"--script-mod".into()), "{vanilla:?}");
    }

    #[test]
    fn the_button_is_enabled_only_for_an_instance_with_advanced_rules() {
        let plain = Recipe::parse("[recipe]\nid = 'p'\n[settings.balance]\nstart = 5\n").unwrap();
        assert!(advanced_summary(&plain).is_empty());
        assert!(crate::app::play_vanilla_hint(&plain).contains("no enhanced rules"));
        let adv = Recipe::parse(ADVANCED).unwrap();
        assert!(!advanced_summary(&adv).is_empty());
        assert!(crate::app::play_vanilla_hint(&adv).contains("Predation"));
    }

    #[test]
    fn remove_takes_out_only_that_section() {
        let t = crate::publish::tests::Temp::new();
        let path = instance(&t);
        let mut app = launcher();
        app.edit_section(&path, Advanced::Predation, vanilla::SectionEdit::Remove)
            .unwrap();
        let got = Recipe::load(&path).unwrap();
        let mut want = Recipe::parse(ADVANCED).unwrap();
        want.settings.predation = None;
        assert_eq!(got, want);
        assert_eq!(got.settings.balance.and_then(|b| b.start), Some(200));
    }

    #[test]
    fn restore_defaults_keeps_the_section_with_built_in_values() {
        let t = crate::publish::tests::Temp::new();
        let path = instance(&t);
        let mut app = launcher();
        app.edit_section(
            &path,
            Advanced::FleeLimits,
            vanilla::SectionEdit::RestoreDefaults,
        )
        .unwrap();
        let got = Recipe::load(&path).unwrap();
        let f = got.settings.flee.clone().expect("still there");
        assert!(f.enabled && f.limits.is_empty());
        let mut want = Recipe::parse(ADVANCED).unwrap();
        want.settings.flee = got.settings.flee.clone();
        assert_eq!(got, want, "nothing else changed");
        // A section with no defaults is refused and left as it was.
        let before = std::fs::read(&path).unwrap();
        let lock = Advanced::ForcedOn(c2_formats::rules::Lock::Teleport);
        assert!(app
            .edit_section(&path, lock, vanilla::SectionEdit::RestoreDefaults)
            .is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn the_review_dialog_renders_and_stays_until_done() {
        let t = crate::publish::tests::Temp::new();
        let path = instance(&t);
        let mut app = launcher();
        app.ui.dialog = Some(home::Dialog::Review(path.clone()));
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |_| {});
            app.dialogs(ui.ctx());
        });
        output.textures_delta.clear();
        assert!(matches!(app.ui.dialog, Some(home::Dialog::Review(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ADVANCED);
    }

    #[test]
    fn the_dhc_recommendation_renders_and_waits_for_an_answer() {
        let t = crate::publish::tests::Temp::new();
        let path = instance(&t);
        let mut app = launcher();
        app.ui.dialog = Some(home::Dialog::Dhc(path.clone()));
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            egui::CentralPanel::default().show(ui, |_| {});
            app.dialogs(ui.ctx());
        });
        output.textures_delta.clear();
        // Nothing clicked: still asked, nothing recorded, no game started.
        assert!(matches!(app.ui.dialog, Some(home::Dialog::Dhc(_))));
        assert!(app.cfg.dhc_recommended.is_empty());
        assert!(!app.busy());
    }
}

#[test]
fn settings_lay_out_the_script_mods_as_last_read() {
    use crate::scripts::ScriptEntry;
    let mut app = launcher();
    let entry = |name: &str, version: &str, problem: Option<&str>| ScriptEntry {
        dir: PathBuf::from(name),
        name: name.into(),
        version: version.into(),
        problem: problem.map(str::to_string),
    };
    let mods = vec![
        entry("a", "1.0", None),
        entry(
            "b",
            "",
            Some("needs script API 2; this game has script API 1"),
        ),
    ];
    app.ui.scripts = Some(mods.clone());
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.script_mods_ui(ui));
    out.textures_delta.clear();
    // Not read again each frame.
    assert_eq!(app.ui.scripts, Some(mods));
}
