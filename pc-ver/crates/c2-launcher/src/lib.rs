//! The launchers (README M10): set up the game from its folders, manage
//! add-ons, play on PC, and build 3DS and Wii U installs. Three builds of
//! one app: `c2-launcher` (PC and Wii U, with an optional 3DS section), `c2-3ds-builder` (3DS only) and `c2-wiiu-builder` (Wii U
//! only). The work is done by `c2-pc` and `c2-cook`,
//! run as programs; this only gathers the choices (the balance editor reads
//! the game's prices and scores itself, with `c2-mods`).

mod android;
mod app;
mod balance;
mod benchmark;
mod cia;
mod config;
mod console;
mod console_app;
mod game_cfg;
mod hands;
mod instances;
mod jobs;
mod lan;
mod publish;
mod recipe_edit;
mod recipe_page;
mod safe_file;
mod scripts;
#[cfg(test)]
mod source_strings;
mod storage;
mod wiiu;
mod windows;

use std::path::PathBuf;

/// Which build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Play on PC and build Wii U installs; the 3DS section if turned on.
    Full,
    /// Build 3DS installs only.
    ThreeDs,
    /// Build Wii U installs only.
    WiiU,
}

/// The launcher's colours, in two looks. The default is the DHC OS
/// terminal's phosphor (`c2-pc` `menu/terminal/palette.rs`): near-black
/// green, monospace text, square panels. Legacy is the game menus' look
/// (`c2-pc` `menu.rs`, `c2-3ds` `menu.rs`): dark olive panels, pale green
/// text, gold for what is picked, sand for titles, rounded panels. No
/// original artwork is used.
///
/// Each colour is a function, because the look is chosen in the settings
/// and switches while the launcher runs ([`set_look`]).
pub mod theme {
    use eframe::egui::Color32;
    use serde::{Deserialize, Serialize};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Which colours and shapes the launcher draws with.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    #[serde(rename_all = "lowercase")]
    pub enum Look {
        /// The DHC OS terminal's phosphor and square frames.
        #[default]
        Dhc,
        /// The game menus' olive panels, as before the DHC look.
        Legacy,
    }

    static LEGACY: AtomicBool = AtomicBool::new(false);

    /// Chooses the look the colour functions return from now on. The
    /// caller restyles the egui context (`app::style`) to match.
    pub fn set_look(look: Look) {
        LEGACY.store(look == Look::Legacy, Ordering::Relaxed);
    }

    /// The current look.
    pub fn look() -> Look {
        if LEGACY.load(Ordering::Relaxed) {
            Look::Legacy
        } else {
            Look::Dhc
        }
    }

    fn pick<T>(legacy: T, dhc: T) -> T {
        if look() == Look::Legacy {
            legacy
        } else {
            dhc
        }
    }

    /// Corner radius of frames and buttons (square under the DHC look).
    pub fn corner() -> u8 {
        pick(4, 0)
    }

    /// The fill behind text fields and inside scroll bars.
    pub fn well() -> Color32 {
        pick(Color32::from_rgb(10, 14, 10), Color32::from_rgb(0, 3, 1))
    }

    pub fn bg() -> Color32 {
        pick(Color32::from_rgb(16, 22, 16), Color32::from_rgb(1, 6, 3))
    }

    /// Panel fill.
    pub fn panel() -> Color32 {
        pick(Color32::from_rgb(32, 44, 30), Color32::from_rgb(5, 24, 13))
    }

    /// Frame lines and the panels' strokes.
    pub fn panel_hi() -> Color32 {
        pick(Color32::from_rgb(48, 66, 44), Color32::from_rgb(18, 64, 31))
    }

    pub fn button() -> Color32 {
        pick(Color32::from_rgb(60, 82, 52), Color32::from_rgb(9, 40, 21))
    }

    /// Selection and the big action buttons.
    pub fn green() -> Color32 {
        pick(
            Color32::from_rgb(60, 110, 60),
            Color32::from_rgb(20, 74, 41),
        )
    }

    /// Body text.
    pub fn text() -> Color32 {
        pick(
            Color32::from_rgb(158, 209, 128),
            Color32::from_rgb(84, 217, 138),
        )
    }

    /// Text under the pointer and focus.
    pub fn hover() -> Color32 {
        pick(
            Color32::from_rgb(230, 255, 191),
            Color32::from_rgb(148, 255, 191),
        )
    }

    /// Accents: section labels, buttons, links and what is picked.
    pub fn gold() -> Color32 {
        pick(
            Color32::from_rgb(240, 200, 70),
            Color32::from_rgb(148, 255, 191),
        )
    }

    /// Section labels: white in both looks, so they read apart from the
    /// gold accents and buttons around them.
    pub fn section() -> Color32 {
        Color32::from_rgb(255, 255, 255)
    }

    /// Instance borders and the Play button: yellow in both looks.
    pub fn yellow() -> Color32 {
        Color32::from_rgb(255, 214, 64)
    }

    /// Folder and file paths: white, so they stand out from the green
    /// text around them.
    pub fn path() -> Color32 {
        Color32::from_rgb(255, 255, 255)
    }

    /// Warnings, such as an instance's missing files: yellow in Legacy,
    /// the terminal's red under DHC OS.
    pub fn warn() -> Color32 {
        pick(
            Color32::from_rgb(240, 200, 70),
            Color32::from_rgb(255, 94, 94),
        )
    }

    /// Titles.
    pub fn sand() -> Color32 {
        pick(
            Color32::from_rgb(230, 199, 153),
            Color32::from_rgb(148, 255, 191),
        )
    }

    /// Help text and what is not available.
    pub fn dim() -> Color32 {
        pick(
            Color32::from_rgb(92, 107, 77),
            Color32::from_rgb(43, 148, 87),
        )
    }

    pub fn red() -> Color32 {
        pick(
            Color32::from_rgb(240, 80, 60),
            Color32::from_rgb(255, 94, 94),
        )
    }

    pub fn blue() -> Color32 {
        pick(
            Color32::from_rgb(140, 199, 242),
            Color32::from_rgb(148, 255, 191),
        )
    }
}

/// A tool the launcher runs (`c2-pc`, `c2-cook`, `c2-3ds.3dsx`, and for
/// `.cia` builds `c2-3ds.elf`, `makerom`, `bannertool`; the Wii U app
/// `c2-wiiu-perf-probe.rpx` and (for WUHB output) `wuhbtool`): in the tools
/// folder if set, beside the launcher, or (working from the source tree) in
/// the other workspace's build folder or the tree's top folder.
pub fn find_tool(name: &str, tools: Option<&std::path::Path>) -> Option<PathBuf> {
    let file = if cfg!(windows) && !name.contains('.') {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(std::path::Path::to_path_buf));
    let mut dirs: Vec<PathBuf> = tools
        .map(std::path::Path::to_path_buf)
        .into_iter()
        .collect();
    if let Some(d) = &exe_dir {
        dirs.push(d.clone());
        // pc-ver/target/release -> 3ds-ver/target/...
        if let Some(root) = d.ancestors().nth(3) {
            dirs.push(root.join("3ds-ver/target/release"));
            dirs.push(root.join("3ds-ver/target/armv6k-nintendo-3ds/release"));
            dirs.push(root.join("wiiu-ver/perf-probe/build"));
            dirs.push(root.join("android-ver/target"));
            dirs.push(root.to_path_buf());
        }
    }
    if let Some(devkitpro) = std::env::var_os("DEVKITPRO").map(PathBuf::from) {
        dirs.push(devkitpro.join("tools/bin"));
    }
    dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    dirs.into_iter()
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}

/// `c2-3ds-builder --cia NAME --tools DIR --out DIR [--target o3ds|n3ds]
/// [--art-from GAME] [--icon PNG] [--banner PNG] [--sound WAV]`: the
/// `.cia` build without the window (the packs are `c2-cook`'s). Writes
/// `OUT/cia/NAME.cia`; `TOOLS` holds `c2-3ds.elf`, `makerom`, `bannertool`.
pub fn cia_cli(args: &[String]) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    let name = config::install_name(&get("--cia").ok_or("--cia NAME")?.to_string_lossy());
    let tools = get("--tools").ok_or("--tools DIR")?;
    let out = get("--out").ok_or("--out DIR")?;
    let target = match get("--target").as_deref().and_then(|p| p.to_str()) {
        Some("n3ds") => config::Target::New,
        _ => config::Target::Old,
    };
    let tool = |n: &str| {
        let p = tools.join(n);
        p.exists()
            .then_some(p)
            .ok_or_else(|| format!("no {n} in {}", tools.display()))
    };
    let (icon, banner, sound, art) = (
        get("--icon"),
        get("--banner"),
        get("--sound"),
        get("--art-from"),
    );
    let steps = cia::steps(&cia::Cia {
        name: &name,
        target,
        elf: tool("c2-3ds.elf")?,
        makerom: tool("makerom")?,
        bannertool: tool("bannertool")?,
        icon: icon.as_deref(),
        banner: banner.as_deref(),
        sound: sound.as_deref(),
        art_from: art.as_deref(),
        work: config::data_dir().join("cia").join(&name),
        out: out.join("cia").join(format!("{name}.cia")),
    });
    if run_job(format!("cia {name}"), steps) {
        Ok(out.join("cia").join(format!("{name}.cia")))
    } else {
        Err(format!("building {name}.cia failed"))
    }
}

/// Runs a job to its end for the command line, then prints its log.
fn run_job(title: String, steps: Vec<jobs::Step>) -> bool {
    let job = jobs::Job::start(title, steps);
    while job.result().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    for l in job.lines() {
        eprintln!("{l}");
    }
    job.result() == Some(true)
}

/// `c2-3ds-builder --benchmark --game DIR --out SD_DIR [--tools DIR]
/// [--target o3ds|n3ds]`: the benchmark install (`benchmark.rs`) without
/// the window. Returns its folder.
pub fn benchmark_cli(args: &[String]) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let get = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .map(PathBuf::from)
    };
    let game = get("--game").ok_or("--game DIR (the original game)")?;
    let out = get("--out").ok_or("--out SD_DIR")?;
    let tools = get("--tools");
    let target = match get("--target").as_deref().and_then(|p| p.to_str()) {
        None | Some("o3ds") => config::Target::Old,
        Some("n3ds") => config::Target::New,
        Some(t) => return Err(format!("--target is o3ds or n3ds, not {t}")),
    };
    let tool = |n: &str| {
        find_tool(n, tools.as_deref()).ok_or_else(|| format!("{n} not found (--tools DIR)"))
    };
    let steps = benchmark::steps(tool("c2-cook")?, tool("c2-3ds.3dsx")?, &game, &out, target);
    if run_job("3DS benchmark".into(), steps) {
        Ok(benchmark::folder(&out))
    } else {
        Err("building the benchmark failed".into())
    }
}

/// `c2-wiiu-builder --install NAME --title TITLE --sd DIR [--tools DIR]
/// [--rpx] [--art-from GAME] [--icon PNG] [--tv-image PNG] [--drc-image PNG]
/// -- COOK_ARGS...`: one Wii U install without
/// the window: `c2-cook --target wiiu` with `COOK_ARGS` (`--game`,
/// `--overlay`, `--mod`, `--recipe`...) into `SD/wiiu/apps/NAME/`, and
/// `NAME.wuhb` (its own Wii U Menu entry; `--rpx`: the Homebrew Launcher's
/// named install). The tools are found as the window finds them.
/// `c2-wiiu-builder --benchmark --sd DIR -- --game GAME` makes the
/// benchmark install (`wiiu/apps/benchmark/`, listed as "benchmark").
pub fn wiiu_cli(args: &[String]) -> Result<std::path::PathBuf, String> {
    use std::path::PathBuf;
    let split = args.iter().position(|a| a == "--").unwrap_or(args.len());
    let (own, cook_args) = (&args[..split], args.get(split + 1..).unwrap_or_default());
    let get = |k: &str| {
        own.iter()
            .position(|a| a == k)
            .and_then(|i| own.get(i + 1))
            .cloned()
    };
    let bench = own.iter().any(|a| a == "--benchmark");
    let install = if bench {
        benchmark::only_the_game(cook_args)?;
        benchmark::NAME.into()
    } else {
        get("--install").ok_or("--install NAME")?
    };
    let name = wiiu::folder_name(&install, None);
    let title = get("--title").unwrap_or_else(|| name.clone());
    let sd = PathBuf::from(get("--sd").ok_or("--sd DIR")?);
    let tools = get("--tools").map(PathBuf::from);
    let tool = |n: &str| {
        find_tool(n, tools.as_deref()).ok_or_else(|| format!("{n} not found (--tools DIR)"))
    };
    let (cook, app) = (tool("c2-cook")?, tool(wiiu::APP)?);
    let wuhbtool = if own.iter().any(|a| a == "--rpx") {
        None
    } else {
        Some(tool(wiiu::WUHB_TOOL)?)
    };
    let art = get("--art-from")
        .map(PathBuf::from)
        .or_else(|| wiiu::art_source(cook_args));
    let work = config::data_dir().join("wiiu").join(&name);
    let own: Vec<Option<PathBuf>> = ["--icon", "--tv-image", "--drc-image"]
        .iter()
        .map(|k| get(k).map(PathBuf::from))
        .collect();
    let mut steps = wiiu::steps(
        &wiiu::Install {
            name: &name,
            title: &title,
            cook_args: cook_args.to_vec(),
            art_from: art.as_deref(),
            own_art: [own[0].as_deref(), own[1].as_deref(), own[2].as_deref()],
        },
        &wiiu::Tools {
            cook: &cook,
            app: &app,
            wuhbtool: wuhbtool.as_deref(),
        },
        &sd,
        &work,
    );
    if bench {
        steps.push(benchmark::wiiu_marker(
            &sd.join("wiiu").join("apps").join(&name),
        ));
    }
    let job = jobs::Job::start(format!("wiiu {name}"), steps);
    while job.result().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    for l in job.lines() {
        eprintln!("{l}");
    }
    if job.result() == Some(true) {
        Ok(sd.join("wiiu").join("apps").join(&name))
    } else {
        Err(format!("building the Wii U install {name} failed"))
    }
}

pub fn run(mode: Mode) -> eframe::Result {
    let title = match mode {
        Mode::Full => "Carnivores 2 (Rust) - Launcher",
        Mode::ThreeDs => "Carnivores 2 (Rust) - 3DS Builder",
        Mode::WiiU => "Carnivores 2 (Rust) - Wii U Builder",
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([900.0, 640.0])
            .with_min_inner_size([640.0, 480.0])
            .with_drag_and_drop(true)
            // Steam's game mode / Big Picture: the whole screen.
            .with_fullscreen(app::steam_game_mode()),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |cc| Ok(Box::new(app::Launcher::new(cc, mode)))),
    )
}
