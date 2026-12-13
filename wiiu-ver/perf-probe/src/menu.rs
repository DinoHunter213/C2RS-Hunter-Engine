//! The Wii U menus: the 3DS hunt setup (hexagon grids for areas and animals,
//! times of day, weapons and gear) redrawn for a 16:9 TV and the GamePad,
//! with the original menu pictures and descriptions in an info panel.
//! Independent of GX2; C feeds it buttons and touches and shows the canvas.
//! It also keeps the hunter's save (trophies, score) and record (every kill),
//! and the install (`install.rs`) whose areas, animals and weapons it lists.
use crate::dhc_look::Theme;
use crate::hunt_setup::{HuntChoice, MODE_HUNT, MODE_SURVIVAL, MODE_TROPHY};
use crate::install::{Install, Pick};
use c2_core::record::{Mode, Record};
use c2_formats::sav::{self, Save};
use crate::ui::{in_hex, measure, rect, Canvas, Clip, Font, Image, Rect, Rgba, TileCache, HEIGHT, WIDTH};
use core::cell::RefCell;
use alloc::{format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering};

/// The terminal's boot log has played this run.
static BOOTED: AtomicBool = AtomicBool::new(false);
/// Frames a boot line takes, and the hold after the last (60 fps).
const BOOT_LINE_FRAMES: u32 = 7;
const BOOT_HOLD_FRAMES: u32 = 30;

/// The pictures every game has, under `HUNTDAT/MENU/` (by slot); the
/// areas', animals' and weapons' follow (`Menu::set_install`).
const FIXED_PICS: [&str; 8] = [
    "MENUM.TGA", "TROPHY_G.TGA", "TROPHY.TGA", "MAPFRAME.TGA",
    "PICS/EQUIP1.TGA", "PICS/EQUIP2.TGA", "PICS/EQUIP3.TGA", "PICS/EQUIP4.TGA",
];
const PIC_MENU: usize = 0;
/// The kill's plaque in a hunt, and a trophy's in the trophy room.
pub const PIC_PLAQUE_HUNT: usize = 1;
pub const PIC_PLAQUE_ROOM: usize = 2;
/// The original's map frame (`DrawHMap`), the overview painted in.
pub const PIC_MAP_FRAME: usize = 3;
const PIC_EQUIP: usize = 4;
/// The descriptions every game has, under `HUNTDAT/MENU/TXT/`: camouflage,
/// radar, cover scent, double ammo, tranquilizer, observer, then the times.
const FIXED_TEXTS: [&str; 9] = [
    "CAMOFLAG.NFO", "RADAR.NFO", "SCENT.NFO", "DOUBLE.NFO", "TRANQ.NFO", "OBSERVE.NFO",
    "DAY1.NFO", "DAY2.NFO", "DAY3.NFO",
];
const TXT_GEAR: usize = 0;
const TXT_TIME: usize = 6;

/// Where the install's pictures and texts start (`pics`, `texts`).
#[derive(Default, Clone, Copy)]
struct Bases {
    pic_area: usize,
    pic_dino: usize,
    pic_weapon: usize,
    txt_area: usize,
    txt_dino_metric: usize,
    txt_dino_us: usize,
    txt_weapon: usize,
}

const EQUIPMENT: [&str; 6] = ["Camouflage", "Radar", "Cover scent", "Double ammo", "Night vision (150)", "Flashlight (15)"];
/// The gear as the island rules (`_DHC.TXT`) name it: the PC menu's names.
const EQUIPMENT_NAMES: [&str; 6] = ["Camouflage", "Radar", "Cover Scent", "Double Ammo", "Night vision", "Flashlight"];
const TIMES: [&str; 3] = ["Dawn", "Day", "Night"];
const SURVIVALS: [&str; 2] = ["Classic", "Modded"];
const SURVIVAL_HELP: [&str; 2] = [
    "Stock animals. Budget starts at twice the cheapest attacker; +10% per round.",
    "All eligible animals. Budget starts at twice the cheapest attacker; +10% per round.",
];

/// Behind a picture drawn from a model (a roamer's): baked in when the
/// install opens, so it keeps the original look.
const PORTRAIT_BACK: Rgba = crate::dhc_look::LEGACY.panel;

/// Buttons, as C passes them (edges, one bit each).
pub mod button {
    pub const UP: u32 = 1;
    pub const DOWN: u32 = 2;
    pub const LEFT: u32 = 4;
    pub const RIGHT: u32 = 8;
    pub const A: u32 = 16;
    pub const B: u32 = 32;
    pub const PLUS: u32 = 64;
    pub const L: u32 = 128;
    pub const R: u32 = 256;
    pub const X: u32 = 512;
    pub const Y: u32 = 1024;
}

/// The screen a draw is for (`c2_menu_draw`): most pages are the same on
/// both; the Field Guide puts its lists on the GamePad and the file on the TV.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Tv,
    GamePad,
}

/// The Field Guide's screens (a child module: it draws with the menu's
/// font, pictures and theme).
#[path = "guide.rs"]
mod guide;

/// The DHC OS setup pages on the TV: the file beside a read-only echo of the picks.
#[path = "menu_setup_tv.rs"]
pub mod setup_tv;

/// The setup's lists without what the picked area hides.
#[path = "menu_lists.rs"]
mod lists;

/// The hunter's files on the SD card.
#[path = "menu_profile.rs"]
pub mod profile;

#[path = "menu_pc.rs"]
mod pc;

/// What the menu asks C to do.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    None = 0,
    Hunt = 1,
    Exit = 2,
    Restart = 3,
    MainMenu = 4,
    /// Leave for the PC screens (`menu_pc.rs`).
    FromPc = 5,
}

/// A list row's pick marker: several picks, or one.
#[derive(Clone, Copy)]
enum Mark {
    Check,
    Radio,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Title,
    Area,
    Animals,
    Gear,
    Settings,
    Death,
    /// The hunter's score, trophies and kills.
    Record,
    /// The Field Guide (DHC OS look): lists on the GamePad, files on the TV.
    Guide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Id {
    Play,
    Survival,
    Trophies,
    Record,
    Settings,
    Exit,
    /// The Field Guide (DHC OS title).
    FieldGuide,
    /// Classic or Modded.
    SurvivalKind(usize),
    Area(usize),
    Time(usize),
    Animal(usize),
    Weapon(usize),
    /// Camouflage, radar, cover scent, double ammo.
    Equip(usize),
    Tranq,
    Observer,
    Back,
    Next,
    RunSpeed,
    Ambient,
    Blood,
    DeathCam,
    Units,
    MapMobile,
    Teleport,
    Hints,
    AllHuntable,
    SecretRadar,
    DynamicTime,
    MultiAmmo,
    FreeObserver,
    BoundedFlee,
    /// The DHC OS look (settings row).
    DhcTerminal,
    Logging,
    /// The answers to "Enable logging?".
    LoggingYes,
    LoggingNo,
    /// Show shadows (settings row) and the answers to its question.
    Shadows,
    ShadowsYes,
    ShadowsNo,
    Restart,
    MainMenu,
}

pub struct Menu {
    pub page: Page,
    pub focus: Id,
    pub choice: HuntChoice,
    /// The choice as the settings file had it: the player's own values
    /// for the settings an instance locks.
    own: HuntChoice,
    pub action: Action,
    pub loading: bool,
    message: Option<&'static str>,
    /// X was pressed once on the title.
    pc_asked: bool,
    /// Shots, kills and (a survival) the wave reached.
    death: (u32, u32, u32),
    /// Said on the title after a hunt ("Trophies saved...").
    pub notice: Option<String>,
    /// The hunter's save, as the original keeps it (`trophy00.sav`), and
    /// record (`trophy00.rec`).
    pub room: Save,
    pub record: Record,
    /// How the two stand against the card.
    standing: profile::Standing,
    pub font: Font,
    pics: Vec<Option<Image>>,
    texts: Vec<String>,
    bases: Bases,
    /// The game: its menu lists and files (`None` until C opens it).
    pub install: Option<Install>,
    tiles: RefCell<TileCache>,
    /// What changed since the last `drawn`: everything, or these areas.
    full: bool,
    dirty: Vec<Rect>,
    /// Multi ammo's question: the gear page's Tranquilizer / Observer
    /// rows read Half tranq / Full tranq until one is picked.
    tranq_ask: bool,
    /// The DHC OS look is on (`settings.txt` `dhc_terminal`, default on).
    dhc_terminal: bool,
    /// Log files go to the SD card (`settings.txt` `logging`, default off).
    logging: bool,
    /// "Enable logging?" is open over the settings.
    logging_ask: bool,
    /// Show shadows: a shadow under each animal (`settings.txt` `shadows`,
    /// default off), and its "Continue?" is open over the settings.
    shadows: bool,
    shadows_ask: bool,
    /// The first visible row of the area, animal and weapon lists (DHC OS look).
    pub scroll: [usize; 3],
    /// The DHC OS boot log and the frames it has run (`None`: not booting).
    boot: Option<(Vec<String>, u32)>,
    /// The Field Guide while it is open.
    guide: Option<alloc::boxed::Box<guide::FieldGuide>>,
}

// What decides which parts of the screen an input changed.
#[derive(PartialEq)]
struct Shown {
    page: Page,
    focus: Id,
    choice: HuntChoice,
    message: Option<&'static str>,
    loading: bool,
    tranq_ask: bool,
    scroll: [usize; 3],
}
/// The hunter's files, as C asks for them.
pub const PROFILE_SAVE: u32 = 0;
pub const PROFILE_RECORD: u32 = 1;
const FOOTER: Rect = rect(0.0, 630.0, WIDTH, HEIGHT - 630.0);
const SETTINGS_HELP: Rect = rect(0.0, 586.0, WIDTH, 30.0);
const CONTENT: Rect = rect(0.0, 82.0, WIDTH, 550.0);

const SETUP: [Page; 3] = [Page::Area, Page::Animals, Page::Gear];
const BACK: Rect = rect(32.0, 648.0, 200.0, 60.0);
const NEXT: Rect = rect(1048.0, 648.0, 200.0, 60.0);
const INFO: Rect = rect(800.0, 100.0, 448.0, 524.0);
/// A GamePad list row's height (about 32 screen pixels, a thumb's target) and
/// the width of its scroll strip's touch area.
const PAD_ROW: f32 = 48.0;
const STRIP: f32 = 36.0;
/// The instance lock behind a settings row (`c2_formats::rules`).
fn lock_of(id: Id) -> Option<c2_formats::rules::Lock> {
    use c2_formats::rules::Lock;
    Some(match id {
        Id::AllHuntable => Lock::AllHuntable,
        Id::SecretRadar => Lock::SecretRadar,
        Id::MapMobile => Lock::MobileRadar,
        Id::Teleport => Lock::Teleport,
        Id::DynamicTime => Lock::DynamicTime,
        Id::MultiAmmo => Lock::MultiAmmo,
        Id::FreeObserver => Lock::AdvancedObserver,
        Id::Blood => Lock::Blood,
        Id::DeathCam => Lock::DeathAnimation,
        _ => return None,
    })
}

const SETTINGS_ROWS: [Id; 17] = [Id::RunSpeed, Id::Ambient, Id::AllHuntable, Id::SecretRadar, Id::Blood, Id::DeathCam, Id::Units, Id::MapMobile, Id::Teleport, Id::Hints, Id::DynamicTime, Id::MultiAmmo, Id::FreeObserver, Id::BoundedFlee, Id::DhcTerminal, Id::Shadows, Id::Logging];

const SQRT3: f32 = 1.732_050_8;

/// `n` flat-topped hexagons in rows of `cols`, every other column half a
/// hexagon lower, touching but for a small gap (the 3DS menu's honeycomb).
/// `rr` is the layout radius (centre to corner); boxes from `x0`, `top`.
fn honeycomb(n: usize, cols: usize, rr: f32, x0: f32, top: f32) -> Vec<Rect> {
    let h = rr * SQRT3;
    let r = rr - 2.0;
    (0..n)
        .map(|i| {
            let (c, row) = (i % cols, i / cols);
            let cx = x0 + rr + c as f32 * 1.5 * rr;
            let cy = top + h / 2.0 + row as f32 * h + if c % 2 == 1 { h / 2.0 } else { 0.0 };
            rect(cx - r, cy - r * SQRT3 / 2.0, 2.0 * r, r * SQRT3)
        })
        .collect()
}

/// `n` hexagons in the honeycomb that fits `area` with the biggest ones
/// (at most `max` layout radius), centred across it.
fn fit_honeycomb(n: usize, area: Rect, max: f32) -> Vec<Rect> {
    if n == 0 {
        return Vec::new();
    }
    let mut best = (0.0f32, 1usize);
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        let w = area.w / (2.0 + 1.5 * (cols - 1) as f32);
        let h = area.h / (SQRT3 * (rows as f32 + if cols > 1 && n > 1 { 0.5 } else { 0.0 }));
        let rr = w.min(h).min(max);
        if rr > best.0 + 0.01 {
            best = (rr, cols);
        }
    }
    let (rr, cols) = best;
    let width = rr * (2.0 + 1.5 * (cols - 1) as f32);
    let height = rr * SQRT3 * (n.div_ceil(cols) as f32 + if cols > 1 { 0.5 } else { 0.0 });
    honeycomb(n, cols, rr, area.x + (area.w - width) * 0.5, area.y + (area.h - height) * 0.5)
}

fn flag(v: u32) -> &'static str {
    if v != 0 { "On" } else { "Off" }
}

/// The original descriptions break lines by hand: join prose lines into
/// paragraphs, keep "Key : value" lines and blank lines as breaks.
pub fn reflow(text: &str) -> String {
    let mut out = String::new();
    let mut prose = false;
    for line in text.lines().map(str::trim_end) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push_str(if out.ends_with('\n') { "\n" } else { "\n\n" });
            }
            prose = false;
        } else if trimmed.contains(" : ") || trimmed.contains(": ") && trimmed.len() < 40 {
            if prose {
                out.push('\n');
            }
            out.push_str(trimmed);
            out.push('\n');
            prose = false;
        } else {
            if prose {
                out.push(' ');
            } else if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(trimmed);
            prose = true;
        }
    }
    String::from(out.trim_end())
}

impl Menu {
    pub fn new(font: Font) -> Self {
        Menu {
            page: Page::Title,
            focus: Id::Play,
            choice: HuntChoice::default(),
            own: HuntChoice::default(),
            action: Action::None,
            loading: false,
            message: None,
            pc_asked: false,
            death: (0, 0, 0),
            notice: None,
            room: crate::hunt_setup::new_save(),
            record: Record::default(),
            standing: profile::Standing::default(),
            font,
            pics: (0..FIXED_PICS.len()).map(|_| None).collect(),
            texts: (0..FIXED_TEXTS.len()).map(|_| String::new()).collect(),
            bases: Bases::default(),
            install: None,
            tiles: RefCell::new(TileCache::default()),
            full: true,
            dirty: Vec::new(),
            tranq_ask: false,
            dhc_terminal: true,
            logging: false,
            logging_ask: false,
            shadows: false,
            shadows_ask: false,
            scroll: [0; 3],
            boot: None,
            guide: None,
        }
    }

    /// The colours the menu draws in.
    pub fn theme(&self) -> &'static Theme {
        Theme::pick(self.dhc_terminal)
    }

    /// The game to offer: its lists, and its menu pictures and descriptions
    /// (a missing one only leaves a blank picture or text).
    pub fn set_install(&mut self, install: Install) {
        let read = |path: &str| install.vfs.read(&format!("HUNTDAT/MENU/{path}")).ok();
        let pic = |path: &str| read(path).and_then(|d| Image::from_tga(&d));
        let text = |path: &str| read(path).map_or_else(String::new, |d| reflow(&String::from_utf8_lossy(&d)));
        let mut pics: Vec<Option<Image>> = FIXED_PICS.iter().map(|f| pic(f)).collect();
        let mut texts: Vec<String> = FIXED_TEXTS.iter().map(|f| text(&format!("TXT/{f}"))).collect();
        let mut b = Bases { pic_area: pics.len(), txt_area: texts.len(), ..Default::default() };
        for a in &install.areas {
            pics.push(pic(&format!("PICS/AREA{}.TGA", a.number)));
            texts.push(text(&format!("TXT/AREA{}.TXT", a.number)));
        }
        // An animal's picture and texts by its menu slot; a roamer has
        // none, and some games ship an empty frame (Triassic's 10th), so
        // those are drawn from the model.
        let slot = |p: &Pick| match p {
            Pick::Slot(k) => Some(k + 1),
            Pick::Roamer(_) => None,
        };
        b.pic_dino = pics.len();
        for a in &install.animals {
            let own = slot(&a.pick).and_then(|n| read(&format!("PICS/DINO{n}.TGA"))).filter(|d| {
                c2_formats::tga::parse_console(d).is_ok_and(|t| !c2_formats::portrait::blank_picture(&t.pixels, t.width, t.height))
            });
            pics.push(match (own, &a.model) {
                (Some(d), _) => Image::from_tga(&d),
                (None, Some(car)) => install.vfs.read(car).ok().and_then(|d| Image::portrait(&d, PORTRAIT_BACK)),
                (None, None) => None,
            });
        }
        for (units, base) in [("TXM", &mut b.txt_dino_metric), ("TXU", &mut b.txt_dino_us)] {
            *base = texts.len();
            for a in &install.animals {
                texts.push(slot(&a.pick).map_or_else(String::new, |n| text(&format!("TXT/DINO{n}.{units}"))));
            }
        }
        b.pic_weapon = pics.len();
        b.txt_weapon = texts.len();
        for i in 1..=install.weapons.len() {
            pics.push(pic(&format!("PICS/WEAPON{i}.TGA")));
            texts.push(text(&format!("TXT/WEAPON{i}.TXT")));
        }
        *self.tiles.borrow_mut() = TileCache::default();
        self.pics = pics;
        self.texts = texts;
        self.bases = b;
        self.install = Some(install);
        self.clamp_choice();
        self.full = true;
    }

    /// The game's name for the title (`INFO.TXT`'s `name`).
    fn game_name(&self) -> &str {
        self.install.as_ref().map_or("Carnivores 2", |i| i.info.name.as_str())
    }
    fn area_count(&self) -> usize {
        self.install.as_ref().map_or(0, |i| i.areas.len())
    }
    /// The animals listed: roamers too with "All dinos huntable" on.
    fn animal_count(&self) -> usize {
        self.install.as_ref().map_or(0, |i| if self.choice.all_huntable != 0 { i.animals.len() - i.hidden } else { i.menu_animals })
    }
    fn weapon_count(&self) -> usize {
        self.install.as_ref().map_or(0, |i| i.weapons.len())
    }
    pub fn area_name(&self, i: usize) -> &str {
        self.install.as_ref().and_then(|n| n.areas.get(i)).map_or("", |a| a.name.as_str())
    }
    fn animal_name(&self, i: usize) -> &str {
        self.install.as_ref().and_then(|n| n.animals.get(i)).map_or("", |a| a.name.as_str())
    }
    /// `_RES.TXT` weapon `i`'s name.
    pub fn weapon_name(&self, i: usize) -> &str {
        self.install.as_ref().and_then(|n| n.weapons.get(i)).map_or("", String::as_str)
    }
    /// The name of the area numbered `n` (`AREAn`), for trophies.
    pub fn area_numbered(&self, n: i32) -> &str {
        self.install
            .as_ref()
            .and_then(|i| i.areas.iter().find(|a| a.number as i32 == n))
            .map_or("", |a| a.name.as_str())
    }
    /// The animals that come for the hunter (a survival's waves), by bit.
    fn dangerous(&self) -> u64 {
        self.install.as_ref().map_or(0, |i| {
            i.animals.iter().enumerate().filter(|(_, a)| a.dangerous).fold(0, |m, (k, _)| m | 1 << k)
        })
    }

    /// Keep the picks within the game's lists.
    fn clamp_choice(&mut self) {
        let (areas, animals, weapons) = (self.area_count(), self.animal_count(), self.weapon_count());
        let mask = |n: usize| if n >= 64 { u64::MAX } else { (1u64 << n) - 1 };
        let c = &mut self.choice;
        if !self.install.as_ref().is_some_and(|n| n.classic_survival) { c.survival = 1; }
        c.area = c.area.min(areas.saturating_sub(1) as u32);
        c.animals &= mask(animals);
        c.weapons &= mask(weapons) as u32;
        // What the area hides goes; with no weapon left, the first it lists.
        self.drop_hidden_picks();
        if self.choice.weapons == 0 {
            if let Some(&w) = self.rows(2).first() {
                self.choice.weapons = 1 << w;
            }
        }
        let c = &mut self.choice;
        // The instance's rules: its locked settings and times of day.
        if let Some(i) = &self.install {
            crate::hunt_setup::apply_locks(c, &i.inst);
        }
        // The area's island rules.
        self.prune_island();
    }

    /// The instance rules in force (empty without an install).
    fn inst(&self) -> Option<&c2_formats::rules::Rules> {
        self.install.as_ref().map(|i| &i.inst)
    }

    pub fn open_title(&mut self) {
        self.full = true;
        self.page = Page::Title;
        self.focus = Id::Play;
        self.action = Action::None;
        self.loading = false;
        self.message = None;
        // The terminal boots once a run, before the first title.
        if self.dhc_terminal && self.install.is_some() && !BOOTED.swap(true, Ordering::Relaxed) {
            self.boot = Some((self.boot_lines(), 0));
        }
    }

    /// What the boot log reports: the game's lists and the island rules
    /// (`c2_core::dhc::terminal::boot_log`).
    fn boot_lines(&self) -> Vec<String> {
        use c2_core::dhc::{Catalog, Item, Rules};
        let Some(n) = self.install.as_ref() else { return Vec::new() };
        let items = |v: &mut dyn Iterator<Item = &str>| v.map(|s| Item::new(s, 0)).collect::<Vec<_>>();
        let cat = Catalog {
            areas: items(&mut n.areas.iter().map(|a| a.name.as_str())),
            animals: items(&mut n.animals.iter().take(n.menu_animals).map(|a| a.name.as_str())),
            weapons: items(&mut n.weapons.iter().map(String::as_str)),
            equipment: items(&mut EQUIPMENT_NAMES.into_iter()),
        };
        let rules = Rules { dhc: n.dhc.clone(), limits: Default::default() };
        c2_core::dhc::terminal::boot_log(&cat, &rules)
    }

    /// One frame of the boot log: returns whether the screen changed.
    pub fn tick(&mut self) -> bool {
        let Some((lines, frames)) = self.boot.as_mut() else { return false };
        *frames += 1;
        let shown = *frames / BOOT_LINE_FRAMES;
        if *frames % BOOT_LINE_FRAMES == 0 && (shown as usize) <= lines.len() {
            self.full = true;
            return true;
        }
        if *frames >= lines.len() as u32 * BOOT_LINE_FRAMES + BOOT_HOLD_FRAMES {
            self.boot = None;
            self.full = true;
            return true;
        }
        false
    }

    pub fn open_death(&mut self, shots: u32, kills: u32) {
        self.full = true;
        self.page = Page::Death;
        self.focus = Id::Restart;
        self.action = Action::None;
        self.loading = false;
        self.death = (shots, kills, self.death.2);
    }

    /// The wave a survival ended in (0: a hunt), for the death screen.
    pub fn set_wave(&mut self, wave: u32) {
        self.death.2 = wave;
    }

    fn pic(&self, slot: usize) -> Option<&Image> {
        self.pics.get(slot).and_then(Option::as_ref)
    }

    /// The DHC OS look is on: the hunt takes its screens (`debrief.rs`).
    pub fn logging(&self) -> bool {
        self.logging
    }

    /// "Show shadows" is on.
    pub fn shadows(&self) -> bool {
        self.shadows
    }

    pub fn dhc_terminal(&self) -> bool {
        self.dhc_terminal
    }

    // For the hunt overlay (overlay.rs), which draws with the menu's font
    // and pictures.
    pub fn font(&self) -> &Font {
        &self.font
    }
    pub fn picture(&self, slot: usize) -> Option<&Image> {
        self.pic(slot)
    }
    /// The picture of `animals[i]` (by position in the install's list).
    #[allow(dead_code)] // the host tests'
    pub fn animal_picture(&self, i: usize) -> Option<&Image> {
        self.pic(self.bases.pic_dino + i)
    }
    pub fn tiles(&self) -> &RefCell<TileCache> {
        &self.tiles
    }

    // ---- The hunter's files -------------------------------------------

    /// `PROFILE_SAVE` or `PROFILE_RECORD` as read from the SD card; a save
    /// that does not parse leaves a new hunter.
    pub fn load_profile(&mut self, which: u32, bytes: &[u8]) {
        match which {
            PROFILE_SAVE => {
                if let Ok(s) = sav::parse(bytes) {
                    self.room = s;
                }
            }
            PROFILE_RECORD => self.record = Record::parse(&String::from_utf8_lossy(bytes)),
            _ => {}
        }
    }

    #[allow(dead_code)] // the host tests'
    pub fn profile_bytes(&self, which: u32) -> Vec<u8> {
        match which {
            PROFILE_SAVE => sav::write(&self.room),
            PROFILE_RECORD => self.record.write().into_bytes(),
            _ => Vec::new(),
        }
    }

    fn trophies(&self) -> usize {
        self.room.bodies.iter().filter(|b| b.ctype > 0).count()
    }

    // ---- Settings file ------------------------------------------------

    pub fn settings_text(&self) -> String {
        let shown = self.choice;
        let c = &match &self.install {
            Some(i) => crate::hunt_setup::unlock(&shown, &self.own, &i.inst),
            None => shown,
        };
        format!(
            "area={}\ntime={}\nanimals={}\nweapons={}\nradar={}\ncamo={}\nscent={}\ndouble_ammo={}\ntranq={}\nobserver={}\nrun_pct={}\nblood={}\ndeath_anim={}\nambient={}\nunits_us={}\nsurvival={}\nmap_mobile={}\nteleport={}\nhints={}\nall_huntable={}\nsecret_radar={}\ndynamic_time={}\nnight_vision={}\nflashlight={}\nmulti_ammo={}\nhalf_tranq={}\nadvanced_observer={}\nbounded_flee={}\ndhc_terminal={}\nlogging={}\nshadows={}\n",
            c.area, c.time, c.animals, c.weapons, c.radar, c.camo, c.scent, c.double_ammo, c.tranq,
            c.observer, c.run_pct, c.blood, c.death_anim, c.ambient, c.units_us, c.survival, c.map_mobile, c.teleport, c.hints, c.all_huntable, c.secret_radar, c.dynamic_time, c.night_vision, c.flashlight, c.multi_ammo, c.half_tranq, c.free_observer, c.bounded_flee, self.dhc_terminal as u32, self.logging as u32, self.shadows as u32
        )
    }

    /// Unknown keys and bad values are ignored; values are clamped.
    pub fn load_settings(&mut self, text: &str) {
        self.full = true;
        let c = &mut self.choice;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            if k.trim() == "dhc_terminal" {
                if let Ok(v) = v.trim().parse::<u32>() {
                    self.dhc_terminal = v != 0;
                }
                continue;
            }
            if k.trim() == "logging" {
                self.logging = v.trim() == "1";
                continue;
            }
            if k.trim() == "shadows" {
                self.shadows = v.trim() == "1";
                continue;
            }
            if k.trim() == "animals" {
                if let Ok(v) = v.trim().parse::<u64>() {
                    c.animals = v;
                }
                continue;
            }
            let Ok(v) = v.trim().parse::<u32>() else { continue };
            let field = match k.trim() {
                "area" => &mut c.area,
                "time" => &mut c.time,
                "weapons" => &mut c.weapons,
                "radar" => &mut c.radar,
                "camo" => &mut c.camo,
                "scent" => &mut c.scent,
                "double_ammo" => &mut c.double_ammo,
                "tranq" => &mut c.tranq,
                "observer" => &mut c.observer,
                "run_pct" => &mut c.run_pct,
                "blood" => &mut c.blood,
                "death_anim" => &mut c.death_anim,
                "ambient" => &mut c.ambient,
                "units_us" => &mut c.units_us,
                "survival" => &mut c.survival,
                "map_mobile" => &mut c.map_mobile,
                "teleport" => &mut c.teleport,
                "hints" => &mut c.hints,
                "night_vision" => &mut c.night_vision,
                "flashlight" => &mut c.flashlight,
                "dynamic_time" => &mut c.dynamic_time,
                "all_huntable" => &mut c.all_huntable,
                "secret_radar" => &mut c.secret_radar,
                "multi_ammo" => &mut c.multi_ammo,
                "half_tranq" => &mut c.half_tranq,
                "advanced_observer" => &mut c.free_observer,
                "bounded_flee" => &mut c.bounded_flee,
                _ => continue,
            };
            *field = v;
        }
        c.time = c.time.min(2);
        c.survival = c.survival.min(1);
        c.run_pct = (c.run_pct / 10 * 10).clamp(50, 100);
        for f in [&mut c.radar, &mut c.camo, &mut c.scent, &mut c.double_ammo, &mut c.tranq, &mut c.observer, &mut c.blood, &mut c.death_anim, &mut c.ambient, &mut c.units_us, &mut c.map_mobile, &mut c.teleport, &mut c.hints, &mut c.all_huntable, &mut c.secret_radar, &mut c.dynamic_time, &mut c.night_vision, &mut c.flashlight, &mut c.multi_ammo, &mut c.half_tranq, &mut c.free_observer, &mut c.bounded_flee] {
            *f = (*f != 0) as u32;
        }
        self.own = *c;
        if self.install.is_some() {
            self.clamp_choice();
        }
    }

    // ---- Layout -------------------------------------------------------

    pub fn items(&self) -> Vec<(Id, Rect)> {
        let mut v = Vec::new();
        match self.page {
            Page::Title => {
                // Survival only when the game offers it (the launcher's switch).
                let offered = self.install.as_ref().is_some_and(|n| n.survival_offered());
                // DHC OS: the 3DS terminal's order, the hunter's profile last.
                // The Field Guide follows the trophy room (DHC OS only).
                let ids: &[Id] = if self.dhc_terminal {
                    &[Id::Play, Id::Survival, Id::Trophies, Id::FieldGuide, Id::Settings, Id::Exit, Id::Record]
                } else {
                    &[Id::Play, Id::Survival, Id::Trophies, Id::Record, Id::Settings, Id::Exit]
                };
                let ids: Vec<Id> = ids.iter().copied().filter(|&id| offered || id != Id::Survival).collect();
                // Seven buttons close up to stay above the footer (630).
                let pitch = if ids.len() > 6 { 54.0 } else { 64.0 };
                for (i, id) in ids.into_iter().enumerate() {
                    v.push((id, rect(72.0, 258.0 + i as f32 * pitch, 420.0, pitch - 10.0)));
                }
            }
            Page::Area => {
                if self.list_geometry().is_some() {
                    self.list_items(&mut v, Id::Area);
                } else {
                    for (i, r) in fit_honeycomb(self.area_count(), rect(40.0, 96.0, 740.0, 410.0), 94.5).into_iter().enumerate() {
                        v.push((Id::Area(i), r));
                    }
                }
                for i in 0..3 {
                    // Only the times of day the instance offers.
                    if !self.time_offered(i) {
                        continue;
                    }
                    v.push((Id::Time(i), rect(74.0 + i as f32 * 228.0, 516.0, 212.0, 100.0)));
                }
            }
            Page::Animals => {
                if !self.survival() {
                    if self.list_geometry().is_some() {
                        self.list_items(&mut v, Id::Animal);
                    } else {
                        let shown = self.rows(1);
                        for (r, i) in fit_honeycomb(shown.len(), rect(40.0, 96.0, 740.0, 520.0), 92.0).into_iter().zip(shown) {
                            v.push((Id::Animal(i), r));
                        }
                    }
                }
                if self.survival() {
                    for i in 0..SURVIVALS.len() {
                        if i == 0 && !self.install.as_ref().is_some_and(|n| n.classic_survival) { continue; }
                        v.push((Id::SurvivalKind(i), rect(64.0 + i as f32 * 360.0, 250.0, 330.0, 80.0)));
                    }
                }
            }
            Page::Gear => {
                if self.list_geometry().is_some() {
                    self.list_items(&mut v, Id::Weapon);
                } else {
                    let shown = self.rows(2);
                    for (r, i) in fit_honeycomb(shown.len(), rect(40.0, 96.0, 740.0, 214.0), 77.5).into_iter().zip(shown) {
                        v.push((Id::Weapon(i), r));
                    }
                }
                let mut gear = alloc::vec![Id::Equip(0), Id::Equip(1), Id::Equip(2), Id::Equip(3), Id::Tranq, Id::Observer];
                if self.choice.dynamic_time != 0 { gear.extend([Id::Equip(4), Id::Equip(5)]); }
                for (i, id) in gear.into_iter().enumerate() {
                    v.push((id, rect(40.0 + (i % 2) as f32 * 376.0, 322.0 + (i / 2) as f32 * 60.0, 360.0, 50.0)));
                }
            }
            Page::Settings if self.shadows_ask => {
                v.push((Id::ShadowsNo, rect(340.0, 420.0, 280.0, 64.0)));
                v.push((Id::ShadowsYes, rect(660.0, 420.0, 280.0, 64.0)));
                return v;
            }
            Page::Settings if self.logging_ask => {
                // The question alone: nothing behind it can be picked.
                v.push((Id::LoggingNo, rect(340.0, 420.0, 280.0, 64.0)));
                v.push((Id::LoggingYes, rect(660.0, 420.0, 280.0, 64.0)));
                return v;
            }
            Page::Settings => {
                // Settings the instance fixes aren't shown.
                let rows = SETTINGS_ROWS.into_iter().filter(|&id| !lock_of(id).is_some_and(|l| self.inst().is_some_and(|r| r.is_locked(l))));
                for (i, id) in rows.enumerate() {
                    // Seventeen rows above the help line at 586.
                    v.push((id, rect(200.0, 90.0 + i as f32 * 29.0, 880.0, 27.0)));
                }
            }
            Page::Death => {
                v.push((Id::Restart, rect(430.0, 420.0, 420.0, 64.0)));
                v.push((Id::MainMenu, rect(430.0, 500.0, 420.0, 64.0)));
            }
            // Its own places (`guide::FieldGuide::hit`).
            Page::Record | Page::Guide => {}
        }
        if SETUP.contains(&self.page) || matches!(self.page, Page::Settings | Page::Record) {
            v.push((Id::Back, BACK));
        }
        if !self.survival() && SETUP.contains(&self.page) {
            v.push((Id::Next, NEXT));
        }
        v
    }

    fn survival(&self) -> bool {
        self.choice.mode == MODE_SURVIVAL
    }

    // ---- The DHC OS lists ---------------------------------------------
    // With the terminal look the area, animal and weapon pages are lists
    // (as on Android) that scroll, with the picture and text of the focused
    // row in the info panel beside them; the original look keeps the hexagons.

    /// The page's list: its scroll slot, rows (`rows`), frame and row height.
    fn list_geometry(&self) -> Option<(usize, usize, Rect, f32)> {
        if !self.dhc_terminal {
            return None;
        }
        match self.page {
            Page::Area => Some((0, self.rows(0).len(), rect(40.0, 96.0, 740.0, 396.0), PAD_ROW)),
            Page::Animals if !self.survival() => Some((1, self.rows(1).len(), rect(40.0, 96.0, 740.0, 520.0), PAD_ROW)),
            Page::Gear => Some((2, self.rows(2).len(), rect(40.0, 96.0, 740.0, 216.0), PAD_ROW)),
            _ => None,
        }
    }

    /// The list slot and row an item stands for.
    fn list_index(id: Id) -> Option<(usize, usize)> {
        match id {
            Id::Area(i) => Some((0, i)),
            Id::Animal(i) => Some((1, i)),
            Id::Weapon(i) => Some((2, i)),
            _ => None,
        }
    }

    /// The rows now on screen, as items (`make` is the item's constructor).
    fn list_items(&self, v: &mut Vec<(Id, Rect)>, make: fn(usize) -> Id) {
        let Some((kind, count, frame, row)) = self.list_geometry() else { return };
        let rows = (frame.h / row) as usize;
        let first = self.scroll[kind].min(count.saturating_sub(rows));
        for (n, i) in self.rows(kind).into_iter().skip(first).take(rows).enumerate() {
            v.push((make(i), rect(frame.x, frame.y + n as f32 * row, frame.w - STRIP, row - 4.0)));
        }
    }

    /// Scroll the focused row into view.
    fn reveal(&mut self) {
        let Some((kind, count, frame, row)) = self.list_geometry() else { return };
        let Some((k, i)) = Self::list_index(self.focus) else { return };
        if k != kind {
            return;
        }
        let Some(i) = self.rows(kind).iter().position(|&j| j == i) else { return };
        let rows = (frame.h / row) as usize;
        let at = &mut self.scroll[kind];
        if i < *at {
            *at = i;
        } else if i >= *at + rows {
            *at = i + 1 - rows;
        }
        *at = (*at).min(count.saturating_sub(rows));
    }

    /// Up and down walk the list a row at a time, scrolling as needed;
    /// false at either end (the geometric move takes over).
    fn step_list(&mut self, dy: i32) -> bool {
        let Some((kind, _, _, _)) = self.list_geometry() else { return false };
        let Some((k, i)) = Self::list_index(self.focus) else { return false };
        let shown = self.rows(kind);
        let Some(at) = shown.iter().position(|&j| j == i) else { return false };
        let next = at as i32 + dy;
        if k != kind || dy == 0 || next < 0 || next as usize >= shown.len() {
            return false;
        }
        let next = shown[next as usize];
        self.focus = match kind {
            0 => Id::Area(next),
            1 => Id::Animal(next),
            _ => Id::Weapon(next),
        };
        self.reveal();
        true
    }

    /// A tap on the list's scroll strip pages it; true when it was there.
    fn scroll_tap(&mut self, x: f32, y: f32) -> bool {
        let Some((kind, count, frame, row)) = self.list_geometry() else { return false };
        if !rect(frame.x + frame.w - STRIP, frame.y, STRIP, frame.h).contains(x, y) {
            return false;
        }
        let rows = (frame.h / row) as usize;
        let page = rows.saturating_sub(1).max(1);
        let last = count.saturating_sub(rows);
        // Another area's longer list may have left the scroll past the end.
        let at = &mut self.scroll[kind];
        *at = if y < frame.y + frame.h * 0.5 { (*at).min(last).saturating_sub(page) } else { (*at + page).min(last) };
        true
    }

    fn hexagonal(id: Id) -> bool {
        matches!(id, Id::Area(_) | Id::Animal(_) | Id::Weapon(_))
    }

    fn focus_rect(&self) -> Option<Rect> {
        self.items().into_iter().find(|(id, _)| *id == self.focus).map(|(_, r)| r)
    }

    // ---- Input --------------------------------------------------------

    /// Button edges; returns whether anything changed (redraw).
    pub fn input(&mut self, buttons: u32) -> bool {
        if self.boot.is_some() {
            // Any button skips the boot log.
            if buttons != 0 {
                self.boot = None;
                self.full = true;
                return true;
            }
            return false;
        }
        let before = self.shown();
        let changed = self.input_inner(buttons);
        self.mark(before);
        changed
    }

    /// A GamePad touch in logical coordinates; returns whether it hit.
    pub fn touch(&mut self, x: f32, y: f32) -> bool {
        if self.boot.is_some() {
            self.boot = None;
            self.full = true;
            return true;
        }
        let before = self.shown();
        let hit = self.touch_inner(x, y);
        self.mark(before);
        hit
    }

    fn shown(&self) -> Shown {
        Shown { page: self.page, focus: self.focus, choice: self.choice, message: self.message, loading: self.loading, tranq_ask: self.tranq_ask, scroll: self.scroll }
    }

    // Record the screen areas that differ from `before`.
    fn mark(&mut self, before: Shown) {
        let now = self.shown();
        if now == before {
            return;
        }
        if now.page != before.page || now.loading != before.loading {
            self.full = true;
            return;
        }
        let rect_of = |items: &[(Id, Rect)], id: Id| items.iter().find(|(i, _)| *i == id).map(|(_, r)| *r);
        let items = self.items();
        if now.choice != before.choice || now.tranq_ask != before.tranq_ask || now.scroll != before.scroll {
            self.dirty.push(CONTENT);
        }
        for id in [before.focus, now.focus] {
            if let Some(r) = rect_of(&items, id) {
                self.dirty.push(r);
            }
        }
        if now.page == Page::Title && now.message != before.message {
            self.dirty.push(pc::LINE);
        }
        if SETUP.contains(&now.page) {
            if self.list_geometry().is_some() && (now.focus != before.focus || now.scroll != before.scroll) {
                // The TV's picks follow the focus, wherever it moved.
                self.dirty.push(CONTENT);
            }
            self.dirty.push(INFO);
            self.dirty.push(FOOTER);
        }
        if now.page == Page::Settings {
            // The focused row's help line.
            self.dirty.push(SETTINGS_HELP);
        }
    }

    /// Called once every canvas shows the latest state.
    pub fn drawn(&mut self) {
        self.full = false;
        self.dirty.clear();
    }

    fn input_inner(&mut self, buttons: u32) -> bool {
        use button::*;
        if buttons == 0 || self.loading {
            return false;
        }
        self.message = None;
        if self.page == Page::Guide {
            return self.guide_input(buttons);
        }
        if self.pc_input(buttons) {
            return true;
        }
        if self.focus == Id::RunSpeed && buttons & (LEFT | RIGHT) != 0 {
            let step = if buttons & LEFT != 0 { -10 } else { 10 };
            self.choice.run_pct = (self.choice.run_pct as i32 + step).clamp(50, 100) as u32;
            return true;
        }
        for (bit, dir) in [(UP, (0, -1)), (DOWN, (0, 1)), (LEFT, (-1, 0)), (RIGHT, (1, 0))] {
            if buttons & bit != 0 && !self.step_list(dir.1) {
                self.move_focus(dir);
            }
        }
        if buttons & A != 0 {
            self.activate(self.focus);
        }
        if buttons & B != 0 {
            self.back();
        }
        if !self.survival() && buttons & PLUS != 0 && SETUP.contains(&self.page) {
            self.try_hunt();
        }
        if !self.survival() && SETUP.contains(&self.page) && buttons & (L | R) != 0 {
            let at = SETUP.iter().position(|p| *p == self.page).unwrap();
            if buttons & L != 0 && at > 0 {
                self.go(SETUP[at - 1]);
            } else if buttons & R != 0 && at + 1 < SETUP.len() {
                self.go(SETUP[at + 1]);
            }
        }
        self.reveal();
        true
    }

    fn touch_inner(&mut self, x: f32, y: f32) -> bool {
        if self.loading {
            return false;
        }
        if self.page == Page::Guide {
            return self.guide_touch(x, y);
        }
        if self.scroll_tap(x, y) {
            return true;
        }
        let hexes = !self.dhc_terminal;
        let hit = self.items().into_iter().find(|(id, r)| {
            if hexes && Self::hexagonal(*id) { in_hex(r, x, y) } else { r.contains(x, y) }
        });
        let Some((id, r)) = hit else { return false };
        self.message = None;
        self.focus = id;
        if id == Id::RunSpeed {
            // The left third slows, the right third speeds up, the middle steps.
            let step = if x < r.x + r.w / 3.0 { -10 } else { 10 };
            let pct = self.choice.run_pct as i32 + step;
            self.choice.run_pct = if pct > 100 { 50 } else { pct.max(50) } as u32;
            return true;
        }
        self.activate(id);
        true
    }

    fn move_focus(&mut self, (dx, dy): (i32, i32)) {
        let Some(from) = self.focus_rect() else {
            if let Some((id, _)) = self.items().first() {
                self.focus = *id;
            }
            return;
        };
        let (fx, fy) = from.center();
        let mut best: Option<(f32, Id)> = None;
        for (id, r) in self.items() {
            let (cx, cy) = r.center();
            let (ax, ay) = (cx - fx, cy - fy);
            let along = ax * dx as f32 + ay * dy as f32;
            let across = (ax * dy as f32 - ay * dx as f32).abs();
            if along <= 1.0 {
                continue;
            }
            // Squared, so the nearest row or column wins over a straight
            // line further away (the honeycomb rows are offset).
            let score = along * along + across * across * 4.0;
            if best.is_none_or(|(s, _)| score < s) {
                best = Some((score, id));
            }
        }
        if let Some((_, id)) = best {
            self.focus = id;
        }
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.focus = match page {
            Page::Title => Id::Play,
            Page::Area => Id::Area(self.choice.area as usize),
            Page::Animals if self.survival() => Id::SurvivalKind(self.choice.survival as usize),
            Page::Animals => self.first_row(1, self.choice.animals).map_or(Id::Next, Id::Animal),
            Page::Gear => self.first_row(2, self.choice.weapons.into()).map_or(Id::Equip(0), Id::Weapon),
            Page::Settings => Id::RunSpeed,
            Page::Death => Id::Restart,
            Page::Record => Id::Back,
            Page::Guide => Id::FieldGuide,
        };
        self.reveal();
    }

    /// The row list `kind` opens on: the first picked (bits of `picked`),
    /// else its first (none: it lists nothing).
    fn first_row(&self, kind: usize, picked: u64) -> Option<usize> {
        let shown = self.rows(kind);
        shown.iter().copied().find(|&i| picked & (1 << i) != 0).or_else(|| shown.first().copied())
    }

    fn back(&mut self) {
        if self.shadows_ask {
            self.ask_shadows(false);
            return;
        }
        if self.logging_ask {
            self.ask_logging(false);
            return;
        }
        match self.page {
            Page::Area | Page::Settings | Page::Record => {
                let from = match self.page {
                    Page::Settings => Id::Settings,
                    Page::Record => Id::Record,
                    _ if self.survival() => Id::Survival,
                    _ => Id::Play,
                };
                self.go(Page::Title);
                self.focus = from;
            }
            Page::Animals if self.survival() => self.go(Page::Title),
            Page::Animals => self.go(Page::Area),
            Page::Gear => self.go(Page::Animals),
            Page::Guide => self.close_guide(),
            // As on the other consoles, B leaves a dead hunt for the main menu.
            Page::Death => self.action = Action::MainMenu,
            Page::Title => {}
        }
    }

    fn problem(&self) -> Option<&'static str> {
        let c = &self.choice;
        if self.install.is_none() {
            Some("No game found on the SD card")
        } else if c.dynamic_time != 0 && c.observer == 0 && (c.night_vision * 150 + c.flashlight * 15) as i32 > self.room.score {
            Some("Not enough points for night equipment")
        } else if self.survival() {
            if self.dangerous() == 0 {
                Some("No dangerous animals available for survival")
            } else if c.weapons == 0 {
                Some("Pick a weapon")
            } else {
                None
            }
        } else if c.animals == 0 {
            Some("Pick at least one animal to hunt")
        } else if self.island_forbids() {
            Some("Not allowed on this island")
        } else if c.weapons == 0 && c.observer == 0 {
            Some("Pick a weapon, or Observer mode")
        } else {
            None
        }
    }

    // Whether an item can be picked now (a survival has no observer or
    // tranquilizer, and only the animals that hunt).
    fn enabled(&self, id: Id) -> bool {
        let c = &self.choice;
        let survival = self.survival();
        let observer = c.observer != 0 && !survival;
        let island = self.island_allows(id) || self.picked(id);
        match id {
            Id::Animal(_) => !survival && island,
            Id::Weapon(_) | Id::Tranq => !observer && !(survival && id == Id::Tranq) && island,
            Id::Equip(i) => (!observer || i == 1) && island,
            Id::Observer => !survival,
            _ => true,
        }
    }

    /// The island rules (`_DHC.TXT`) of the area picked; none in a
    /// survival or the trophy room, or for an unrestricted area.
    fn island(&self) -> Option<&c2_formats::dhc::Island> {
        if self.choice.mode != MODE_HUNT {
            return None;
        }
        self.install.as_ref()?.island(self.choice.area as usize)
    }

    /// Whether item `id` is picked now.
    fn picked(&self, id: Id) -> bool {
        let c = &self.choice;
        match id {
            Id::Animal(i) => i < 64 && c.animals & (1 << i) != 0,
            Id::Weapon(i) => i < 32 && c.weapons & (1 << i) != 0,
            Id::Equip(i) => [c.camo, c.radar, c.scent, c.double_ammo, c.night_vision, c.flashlight].get(i).is_some_and(|&v| v != 0),
            _ => false,
        }
    }

    /// Whether time `t` is offered: by the instance and the area's island.
    fn time_offered(&self, t: usize) -> bool {
        self.inst().is_none_or(|r| r.time_allowed(t)) && self.island().is_none_or(|i| i.allows_time(t))
    }

    /// The items picked, as `Id`s (the tranquilizer and observer aside).
    fn picked_ids(&self) -> Vec<Id> {
        let animals = (0..self.animal_count().min(64)).map(Id::Animal);
        let weapons = (0..self.weapon_count().min(32)).map(Id::Weapon);
        animals.chain(weapons).chain((0..EQUIPMENT_NAMES.len()).map(Id::Equip)).filter(|&id| self.picked(id)).collect()
    }

    /// Whether the picks break the area's island rules (picks kept from
    /// another area, or settings edited by hand): the hunt is refused. An
    /// observer carries no weapons.
    fn island_forbids(&self) -> bool {
        let Some(isl) = self.island() else { return false };
        let observer = self.choice.observer != 0;
        !isl.allows_time(self.choice.time as usize)
            || self.picked_ids().into_iter().any(|id| !(observer && matches!(id, Id::Weapon(_))) && !self.island_allows(id))
    }

    /// Drops the picks the area's island doesn't allow and moves the time
    /// to one it offers (day first), as the terminal does.
    fn prune_island(&mut self) {
        if self.island().is_none() {
            return;
        }
        for id in self.picked_ids() {
            if self.island_allows(id) {
                continue;
            }
            let c = &mut self.choice;
            match id {
                Id::Animal(i) => c.animals &= !(1 << i),
                Id::Weapon(i) => c.weapons &= !(1 << i),
                Id::Equip(i) => {
                    if let Some(v) = [&mut c.camo, &mut c.radar, &mut c.scent, &mut c.double_ammo, &mut c.night_vision, &mut c.flashlight].into_iter().nth(i) {
                        *v = 0;
                    }
                }
                _ => {}
            }
        }
        if !self.time_offered(self.choice.time as usize) {
            if let Some(t) = [1, 0, 2].into_iter().find(|&t| self.time_offered(t)) {
                self.choice.time = t as u32;
            }
        }
    }

    fn try_hunt(&mut self) {
        match self.problem() {
            Some(m) => {
                self.message = Some(m);
                if self.choice.animals == 0 || self.survival() && self.choice.animals & self.dangerous() == 0 {
                    self.go(Page::Animals);
                }
            }
            None if self.too_many_models() => {
                self.go(Page::Animals);
                self.message = Some(if self.survival() {
                    "Too many animals in this game for survival"
                } else {
                    "Too many animals for one hunt: pick fewer"
                });
            }
            None => {
                self.action = Action::Hunt;
                self.loading = true;
            }
        }
    }

    /// The picks need more models than a hunt holds.
    fn too_many_models(&self) -> bool {
        self.install.as_ref().is_some_and(|i| crate::hunt_setup::too_many_models(i, &self.choice))
    }

    fn activate(&mut self, id: Id) {
        if !self.enabled(id) {
            return;
        }
        self.notice = None;
        let dangerous = self.dangerous();
        let c = &mut self.choice;
        match id {
            Id::Play => {
                c.mode = MODE_HUNT;
                // A survival's weapon may be one the hunt's area hides.
                self.drop_hidden_picks();
                self.go(Page::Area);
            }
            Id::Survival => {
                c.mode = MODE_SURVIVAL;
                self.go(Page::Animals);
            }
            Id::Trophies if !self.install.as_ref().is_some_and(|i| i.trophy_room) => self.message = Some("This game has no trophy room"),
            Id::Trophies => {
                c.mode = MODE_TROPHY;
                self.action = Action::Hunt;
                self.loading = true;
            }
            Id::Record => self.go(Page::Record),
            Id::FieldGuide => self.open_guide(),
            Id::SurvivalKind(i) => {
                c.survival = i as u32;
                let area = self.install.as_ref().and_then(Install::survival_area);
                let shotgun = self.install.as_ref().and_then(Install::survival_weapon);
                match (area, shotgun) {
                    (Some(area), Some(shotgun)) => {
                        c.area = area as u32;
                        c.weapons = 1 << shotgun;
                        c.time = 1;
                        c.observer = 0;
                        c.tranq = 0;
                        c.double_ammo = 0;
                        c.camo = 0;
                        c.radar = 0;
                        c.scent = 0;
                        c.night_vision = 0;
                        c.flashlight = 0;
                        c.teleport = 0;
                        self.try_hunt();
                    }
                    _ => self.message = Some("Survival needs an area and a weapon"),
                }
            },
            Id::Settings => self.go(Page::Settings),
            Id::Exit => self.action = Action::Exit,
            Id::Area(i) => {
                c.area = i as u32;
                self.prune_island();
            }
            Id::Time(i) => c.time = i as u32,
            Id::Animal(i) => c.animals ^= 1 << i,
            Id::Weapon(i) => c.weapons ^= 1 << i,
            Id::Equip(0) => c.camo ^= 1,
            Id::Equip(1) => c.radar ^= 1,
            Id::Equip(2) => c.scent ^= 1,
            Id::Equip(3) => c.double_ammo ^= 1,
            Id::Equip(4) => c.night_vision ^= 1,
            Id::Equip(5) => c.flashlight ^= 1,
            Id::Equip(_) => {},
            Id::Tranq if self.tranq_ask => {
                c.half_tranq = 1;
                self.tranq_ask = false;
            }
            Id::Observer if self.tranq_ask => {
                c.half_tranq = 0;
                self.tranq_ask = false;
            }
            Id::Tranq => {
                c.tranq ^= 1;
                self.tranq_ask = c.tranq != 0 && c.multi_ammo != 0;
            }
            Id::Observer => c.observer ^= 1,
            Id::Back => self.back(),
            Id::Next => match self.page {
                Page::Area => self.go(Page::Animals),
                Page::Animals if c.mode == MODE_SURVIVAL && dangerous == 0 => self.message = Some("No dangerous animals available for survival"),
                Page::Animals if c.mode != MODE_SURVIVAL && c.animals == 0 => self.message = Some("Pick at least one animal to hunt"),
                Page::Animals => self.go(Page::Gear),
                _ => self.try_hunt(),
            },
            Id::RunSpeed => c.run_pct = if c.run_pct >= 100 { 50 } else { c.run_pct + 10 },
            Id::Ambient => c.ambient ^= 1,
            Id::Blood => c.blood ^= 1,
            Id::DynamicTime => c.dynamic_time ^= 1,
            Id::DeathCam => c.death_anim ^= 1,
            Id::Units => c.units_us ^= 1,
            Id::MapMobile => c.map_mobile ^= 1,
            Id::Teleport => c.teleport ^= 1,
            Id::MultiAmmo => c.multi_ammo ^= 1,
            Id::FreeObserver => c.free_observer ^= 1,
            Id::BoundedFlee => c.bounded_flee ^= 1,
            Id::DhcTerminal => {
                self.dhc_terminal = !self.dhc_terminal;
                self.full = true;
            }
            Id::Hints => c.hints ^= 1,
            Id::Logging if self.logging => self.logging = false,
            Id::Logging => self.ask_logging(true),
            Id::LoggingYes => {
                self.logging = true;
                self.ask_logging(false);
            }
            Id::LoggingNo => self.ask_logging(false),
            Id::Shadows if self.shadows => self.shadows = false,
            Id::Shadows => self.ask_shadows(true),
            Id::ShadowsYes => {
                self.shadows = true;
                self.ask_shadows(false);
            }
            Id::ShadowsNo => self.ask_shadows(false),
            Id::SecretRadar => c.secret_radar ^= 1,
            Id::AllHuntable => {
                c.all_huntable ^= 1;
                self.clamp_choice();
            }
            Id::Restart => self.action = Action::Restart,
            Id::MainMenu => self.action = Action::MainMenu,
        }
    }

    // ---- Drawing ------------------------------------------------------

    /// Draw what changed since `drawn` (everything the first time) for
    /// `surface`.
    pub fn draw(&self, c: &mut Canvas, surface: Surface) {
        if self.full || self.dirty.is_empty() {
            c.set_clip(None);
            self.draw_all(c, surface);
        } else {
            for r in &self.dirty {
                c.set_clip(Some(*r));
                self.draw_all(c, surface);
            }
            c.set_clip(None);
        }
    }

    fn draw_all(&self, c: &mut Canvas, surface: Surface) {
        let t = self.theme();
        c.fill(rect(0.0, 0.0, WIDTH, HEIGHT), t.bg);
        if let Some((lines, frames)) = &self.boot {
            let shown = (*frames / BOOT_LINE_FRAMES) as usize;
            for (i, l) in lines.iter().take(shown).enumerate() {
                let last = i + 1 == lines.len();
                c.text(&self.font, 96.0, 90.0 + i as f32 * 40.0, 28.0, if last || i == 0 { t.white } else { t.text }, l);
            }
            c.text(&self.font, 96.0, 660.0, 20.0, t.dim, "Any button or touch: skip");
            return;
        }
        match self.page {
            Page::Title => self.draw_title(c),
            Page::Settings => self.draw_settings(c),
            Page::Death => self.draw_death(c),
            Page::Record => self.draw_record(c),
            Page::Guide => self.draw_guide(c, surface),
            _ => self.draw_setup(c, surface),
        }
        if self.loading {
            c.fill(rect(0.0, 0.0, WIDTH, HEIGHT), [0, 0, 0, 150]);
            let r = rect(340.0, 300.0, 600.0, 120.0);
            let what = match self.choice.mode {
                MODE_TROPHY => "Opening the trophy room...",
                MODE_SURVIVAL => "Loading survival...",
                _ => "Loading hunt...",
            };
            c.fill(r, t.panel);
            c.frame(r, 3.0, t.gold);
            c.text_centered(&self.font, r, 36.0, t.gold, what);
        }
        self.draw_save_notice(c, if matches!(surface, Surface::GamePad) { profile::Place::GamePad } else { profile::Place::Tv });
    }

    fn shadowed(&self, c: &mut Canvas, x: f32, y: f32, size: f32, col: Rgba, s: &str) -> f32 {
        let t = self.theme();
        let o = (size / 16.0).max(1.5);
        if t.shadow[3] != 0 {
            c.text(&self.font, x + o, y + o, size, t.shadow, s);
        }
        c.text(&self.font, x, y, size, col, s)
    }

    fn shadowed_centered(&self, c: &mut Canvas, r: Rect, size: f32, col: Rgba, s: &str) {
        let w = measure(&self.font, size, s);
        self.shadowed(c, r.x + (r.w - w) * 0.5, r.y + (r.h - size) * 0.5, size, col, s);
    }

    fn button(&self, c: &mut Canvas, r: Rect, label: &str, focused: bool, enabled: bool) {
        let t = self.theme();
        c.fill(r, if focused { t.focus } else { t.panel });
        c.frame(r, if focused { 4.0 } else { 2.0 }, if focused { t.white } else { t.edge });
        c.text_centered(&self.font, r, 26.0, if enabled { t.white } else { t.dim }, label);
    }

    fn toggle(&self, c: &mut Canvas, r: Rect, label: &str, on: bool, focused: bool, enabled: bool) {
        let t = self.theme();
        c.fill(r, if focused { t.focus } else { t.panel });
        c.frame(r, if focused { 4.0 } else { 2.0 }, if focused { t.white } else if on && enabled { t.gold } else { t.edge });
        c.text(&self.font, r.x + 18.0, r.y + (r.h - 24.0) * 0.5, 24.0, if enabled { t.white } else { t.dim }, label);
        let state = flag(on as u32);
        let w = measure(&self.font, 24.0, state);
        c.text(&self.font, r.x + r.w - 18.0 - w, r.y + (r.h - 24.0) * 0.5, 24.0, if on && enabled { t.gold } else { t.dim }, state);
    }

    fn draw_title(&self, c: &mut Canvas) {
        let t = self.theme();
        if let Some(art) = self.pic(PIC_MENU) {
            // The Spinosaurus from the original title picture: its right
            // part, below the painted logo and clear of the painted buttons.
            let (kx, ky) = (art.w as f32 / 800.0, art.h as f32 / 600.0);
            let src = rect(360.0 * kx, 180.0 * ky, 440.0 * kx, 420.0 * ky);
            let w = HEIGHT * src.w / src.h;
            c.image_cached(&mut self.tiles.borrow_mut(), PIC_MENU as u32, art, src, rect(WIDTH - w, 0.0, w, HEIGHT), Clip::None, 1.0);
        }
        c.fill(rect(0.0, 0.0, 540.0, HEIGHT), t.bg);
        c.fade_right(rect(540.0, 0.0, 120.0, HEIGHT), t.bg);
        let name = self.game_name().to_ascii_uppercase();
        let size = (76.0f32).min(76.0 * 440.0 / measure(&self.font, 76.0, &name).max(1.0));
        self.shadowed(c, 72.0, 110.0 + (76.0 - size) * 0.5, size, t.gold, &name);
        self.shadowed(c, 76.0, 200.0, 28.0, t.text, "Classic, rebuilt for Wii U");
        if self.dhc_terminal {
            self.terminal_header(c);
        }
        for (id, r) in self.items() {
            if self.dhc_terminal {
                let label = match id {
                    Id::Play => "> PLAY",
                    Id::Survival => "> SURVIVAL",
                    Id::Trophies => "> TROPHY ROOM",
                    Id::Settings => "> SETTINGS",
                    Id::Record => "> PROFILE",
                    Id::FieldGuide => "> FIELD GUIDE",
                    _ => "> QUIT",
                };
                self.terminal_button(c, r, label, self.focus == id);
                continue;
            }
            let label = match id {
                Id::Play => "Hunt",
                Id::Survival => "Survival",
                Id::Trophies => "Trophy room",
                Id::Record => "Hunter record",
                Id::Settings => "Settings",
                _ => "Exit",
            };
            self.button(c, r, label, self.focus == id, true);
        }
        match self.title_notice() {
            Some(n) => c.text(&self.font, 72.0, 660.0, 22.0, t.gold, n),
            None => c.text(&self.font, 72.0, 660.0, 20.0, t.dim, "A: select   D-pad: move   or tap the GamePad"),
        };
        self.draw_pc_line(c);
    }

    /// A DHC OS button: a square frame and a left-aligned label.
    fn terminal_button(&self, c: &mut Canvas, r: Rect, label: &str, focused: bool) {
        let t = self.theme();
        c.fill(r, if focused { t.focus } else { t.panel });
        c.frame(r, if focused { 3.0 } else { 2.0 }, if focused { t.white } else { t.edge });
        c.text(&self.font, r.x + 20.0, r.y + (r.h - 26.0) * 0.5, 26.0, if focused { t.white } else { t.text }, label);
    }

    /// The terminal's title: its header line and the hunter's record
    /// (rank, score, trophies, kills, longest shot, best kill, wave).
    fn terminal_header(&self, c: &mut Canvas) {
        let t = self.theme();
        c.text(&self.font, 72.0, 36.0, 24.0, t.white, "DINOHUNT CORP // DHC-OS");
        c.fill(rect(72.0, 70.0, 420.0, 2.0), t.edge);
        let r = &self.record;
        let rank = ["BEGINNER", "ADVANCED", "EXPERT"][self.room.rank.clamp(0, 2) as usize];
        let mut rows: Vec<(&str, String)> = alloc::vec![
            ("RANK", String::from(rank)),
            ("SCORE", format!("{}", self.room.score)),
            ("TROPHIES", format!("{}", self.trophies())),
            ("KILLS", format!("{}", self.room.total.success)),
        ];
        if let Some(k) = r.longest() {
            rows.push(("LONGEST", format!("{:.0} m", k.range)));
        }
        if let Some(k) = r.best() {
            rows.push(("BEST", format!("{} {}", k.score, k.animal.to_ascii_uppercase())));
        }
        if r.best_wave > 0 {
            rows.push(("WAVE", format!("{}", r.best_wave)));
        }
        let panel = rect(820.0, 40.0, 420.0, 76.0 + rows.len() as f32 * 34.0);
        c.fill(panel, [t.panel[0], t.panel[1], t.panel[2], 225]);
        c.frame(panel, 2.0, t.edge);
        let name = self.room.player_name().to_ascii_uppercase();
        c.text(&self.font, panel.x + 20.0, panel.y + 14.0, 22.0, t.text, "HUNTER RECORD");
        if !name.is_empty() {
            let w = measure(&self.font, 22.0, &name);
            c.text(&self.font, panel.x + panel.w - 20.0 - w, panel.y + 14.0, 22.0, t.dim, &name);
        }
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = panel.y + 56.0 + i as f32 * 34.0;
            c.fill(rect(panel.x + 20.0, y + 28.0, panel.w - 40.0, 1.0), t.edge);
            c.text(&self.font, panel.x + 20.0, y, 22.0, t.dim, k);
            let w = measure(&self.font, 22.0, v);
            c.text(&self.font, panel.x + panel.w - 20.0 - w, y, 22.0, t.white, v);
        }
    }

    fn header(&self, c: &mut Canvas, title: &str) {
        let t = self.theme();
        c.gradient(rect(0.0, 0.0, WIDTH, 80.0), t.head_a, t.head_b);
        c.fill(rect(0.0, 80.0, WIDTH, 2.0), t.edge);
        self.shadowed(c, 32.0, 22.0, 34.0, t.gold, title);
    }

    fn draw_setup(&self, c: &mut Canvas, surface: Surface) {
        self.setup_head(c);
        if surface == Surface::Tv && self.list_geometry().is_some() {
            self.draw_setup_tv(c);
        } else {
            self.setup_items(c);
        }
        self.setup_foot(c, surface);
    }

    /// The setup pages' header and `[n]` tabs.
    fn setup_head(&self, c: &mut Canvas) {
        let t = self.theme();
        let term = self.dhc_terminal;
        let title = match (self.survival(), term, self.page) {
            (true, false, _) => "Choose survival mode",
            (true, true, _) => "SURVIVAL // SELECT",
            (false, false, _) => "Hunt setup",
            (false, true, Page::Area) => "HUNT SETUP // AREA",
            (false, true, Page::Animals) => "HUNT SETUP // TARGETS",
            (false, true, _) => "HUNT SETUP // ARMS & GEAR",
        };
        self.header(c, title);
        let mut x = if term { 560.0 } else { 460.0 };
        let animals = if self.survival() { "Waves" } else { "Animals" };
        let names = if term { ["AREA", "TARGETS", "ARMS & GEAR"] } else { ["Area", animals, "Weapons & gear"] };
        for (i, (page, name)) in SETUP.iter().filter(|_| !self.survival()).zip(names).enumerate() {
            let on = *page == self.page;
            let label = if term { format!("[{}] {name}", i + 1) } else { format!("{}. {name}", i + 1) };
            let w = c.text(&self.font, x, 26.0, 26.0, if on { t.gold } else { t.dim }, &label);
            if on {
                c.fill(rect(x, 60.0, w, 4.0), t.gold);
            }
            x += w + 48.0;
        }
    }

    /// The setup pages' items (lists, hexagons, toggles, buttons) and the info panel.
    fn setup_items(&self, c: &mut Canvas) {
        let t = self.theme();
        let ch = &self.choice;
        let survival = self.survival();
        let observer = ch.observer != 0 && !survival;
        let term = self.list_geometry().is_some();
        for (id, r) in self.items() {
            let focused = self.focus == id;
            let enabled = self.enabled(id);
            match id {
                Id::Area(i) if term => self.list_row(c, r, self.area_name(i), Mark::Radio, ch.area == i as u32, focused, true),
                Id::Animal(i) if term => self.list_row(c, r, self.animal_name(i), Mark::Check, ch.animals & (1 << i) != 0 && enabled, focused, enabled),
                Id::Weapon(i) if term => self.list_row(c, r, self.weapon_name(i), Mark::Check, ch.weapons & (1 << i) != 0, focused, enabled),
                Id::Area(i) => self.hex_item(c, r, self.bases.pic_area + i, self.area_name(i), ch.area == i as u32, focused, true),
                Id::Animal(i) => self.hex_item(c, r, self.bases.pic_dino + i, self.animal_name(i), ch.animals & (1 << i) != 0 && enabled, focused, enabled),
                Id::Weapon(i) => self.hex_item(c, r, self.bases.pic_weapon + i, self.weapon_name(i), ch.weapons & (1 << i) != 0, focused, enabled),
                // Observer mode carries no weapons or gear but the radar.
                Id::Equip(i) => {
                    let on = [ch.camo, ch.radar, ch.scent, ch.double_ammo, ch.night_vision, ch.flashlight][i] != 0;
                    self.toggle(c, r, EQUIPMENT[i], on, focused, enabled)
                }
                Id::Time(i) => self.time_item(c, r, i, ch.time == i as u32, focused),
                Id::Tranq if self.tranq_ask => self.toggle(c, r, "Half tranq", ch.half_tranq != 0, focused, true),
                Id::Observer if self.tranq_ask => self.toggle(c, r, "Full tranq", ch.half_tranq == 0, focused, true),
                Id::Tranq => {
                    let label = if ch.half_tranq() { "Tranquilizer (half)" } else { "Tranquilizer" };
                    self.toggle(c, r, label, ch.tranq != 0 && enabled, focused, enabled)
                }
                Id::Observer => self.toggle(c, r, "Observer mode", observer, focused, enabled),
                Id::SurvivalKind(i) => {
                    let on = ch.survival == i as u32;
                    c.fill(r, if focused { t.focus } else { t.panel });
                    c.frame(r, if focused || on { 4.0 } else { 2.0 }, if focused { t.white } else if on { t.gold } else { t.edge });
                    c.text_centered(&self.font, r, 26.0, if on { t.gold } else { t.white }, SURVIVALS[i]);
                }
                Id::Back => self.button(c, r, "Back", focused, true),
                Id::Next => {
                    let label = if self.page == Page::Gear { "Hunt!" } else { "Next" };
                    self.button(c, r, label, focused, self.page != Page::Gear || self.problem().is_none());
                }
                _ => {}
            }
        }
        self.draw_scroll_strip(c);
        self.draw_info(c, INFO, 248.0, 21.0);
    }

    /// The summary, earnings and hints under the setup pages. The TV has no
    /// buttons beside them, so its lines are wider and larger.
    fn setup_foot(&self, c: &mut Canvas, surface: Surface) {
        let t = self.theme();
        let ch = &self.choice;
        let survival = self.survival();
        let observer = ch.observer != 0 && !survival;
        let tv = surface == Surface::Tv && self.list_geometry().is_some();
        c.fill(rect(0.0, 632.0, WIDTH, 2.0), t.edge);
        let mid = if tv { rect(40.0, 640.0, WIDTH - 80.0, 40.0) } else { rect(250.0, 642.0, 780.0, 36.0) };
        let size = if tv { 30.0 } else { 24.0 };
        match self.message {
            Some(m) => c.text_centered(&self.font, mid, size + 2.0, t.red, m),
            None => {
                let animals = if survival { (ch.animals & self.dangerous()).count_ones() } else { ch.animals.count_ones() };
                let weapons = if observer { String::from("observer") } else { format!("{} weapon{}", ch.weapons.count_ones(), if ch.weapons.count_ones() == 1 { "" } else { "s" }) };
                let s = if survival {
                    String::from("Mount Ravan ravine - daylight - shotgun only")
                } else {
                    format!("{} - {} - {} animal{} - {}", self.area_name(ch.area as usize), TIMES[ch.time as usize], animals, if animals == 1 { "" } else { "s" }, weapons)
                };
                if self.dhc_terminal {
                    // The earnings the gear leaves (c2_core::dhc::earnings_factor).
                    let gear = [ch.camo, ch.radar, ch.scent, ch.double_ammo, ch.night_vision, ch.flashlight];
                    let names = EQUIPMENT_NAMES.iter().zip(gear).filter(|(_, on)| *on != 0).map(|(n, _)| *n);
                    let k = c2_core::dhc::earnings_factor(names, ch.tranq != 0 && !survival);
                    let s = if survival { s.to_ascii_uppercase() } else { format!("{}  //  EARNINGS x{k:.2}", s.to_ascii_uppercase()) };
                    c.text_centered(&self.font, mid, size, t.text, &s);
                } else {
                    c.text_centered(&self.font, mid, size, t.text, &s);
                }
            }
        }
        let hint = match (survival, self.dhc_terminal) {
            (true, false) => "A: start selected mode   B: back",
            (true, true) => "A: START SELECTED MODE   B: BACK",
            (false, false) => "A: pick   B: back   L/R: page   +: start the hunt",
            (false, true) => "A: PICK   B: BACK   L/R: PAGE   +: DEPLOY",
        };
        let hint_at = if tv { rect(40.0, 684.0, WIDTH - 80.0, 28.0) } else { rect(250.0, 682.0, 780.0, 26.0) };
        c.text_centered(&self.font, hint_at, if tv { 22.0 } else { 18.0 }, t.dim, hint);
    }

    /// One row of a DHC OS list: a pick marker and the name.
    fn list_row(&self, c: &mut Canvas, r: Rect, name: &str, mark: Mark, on: bool, focused: bool, enabled: bool) {
        let t = self.theme();
        c.fill(r, if focused { t.focus } else { t.panel });
        c.frame(r, if focused { 3.0 } else { 2.0 }, if focused { t.white } else if on && enabled { t.gold } else { t.edge });
        let marker = match (mark, on) {
            (Mark::Check, true) => "[X]",
            (Mark::Check, false) => "[ ]",
            (Mark::Radio, true) => "(*)",
            (Mark::Radio, false) => "( )",
        };
        let col = if !enabled { t.dim } else if on { t.gold } else { t.white };
        let size = (r.h * 0.62) as i32 as f32;
        let y = r.y + (r.h - size) * 0.5;
        c.text(&self.font, r.x + 14.0, y, size, col, marker);
        c.text(&self.font, r.x + 14.0 + measure(&self.font, size, "[X] "), y, size, col, name);
    }

    /// The list's scroll strip: a track and a thumb, only when it scrolls.
    fn draw_scroll_strip(&self, c: &mut Canvas) {
        let Some((kind, count, frame, row)) = self.list_geometry() else { return };
        let rows = (frame.h / row) as usize;
        if count <= rows {
            return;
        }
        let t = self.theme();
        let track = rect(frame.x + frame.w - 14.0, frame.y, 8.0, frame.h - 4.0);
        c.fill(track, t.panel);
        c.frame(track, 1.0, t.edge);
        let first = self.scroll[kind].min(count - rows);
        let h = (track.h * rows as f32 / count as f32).max(24.0);
        let y = track.y + (track.h - h) * first as f32 / (count - rows) as f32;
        c.fill(rect(track.x, y, track.w, h), t.gold);
    }

    fn hex_item(&self, c: &mut Canvas, r: Rect, pic: usize, name: &str, on: bool, focused: bool, enabled: bool) {
        let t = self.theme();
        let bright = if !enabled { 0.25 } else if on { 1.0 } else { 0.5 };
        match self.pic(pic) {
            // Weapons and gear are long: the whole picture across the
            // hexagon, on the picture's own background colour.
            Some(img) if pic >= self.bases.pic_weapon && pic < self.bases.pic_weapon + self.weapon_count() => {
                let bg = img.px[img.w * img.h / 2 + 6];
                c.hex(r, Some(bg.map(|v| (v as f32 * bright) as u8)), 0.0, bg);
                let h = r.w * img.h as f32 / img.w as f32;
                let dst = rect(r.x, r.y + (r.h - h) * 0.5, r.w, h);
                c.image_cached(&mut self.tiles.borrow_mut(), pic as u32, img, rect(0.0, 0.0, img.w as f32, img.h as f32), dst, Clip::Hex(r), bright);
            }
            // Areas and animals: the middle of the picture fills the hexagon.
            Some(img) => {
                let h = img.h as f32 * 0.92;
                let w = h * r.w / r.h;
                let src = rect((img.w as f32 - w) * 0.5, (img.h as f32 - h) * 0.5, w, h);
                c.image_cached(&mut self.tiles.borrow_mut(), pic as u32, img, src, r, Clip::Hex(r), bright);
            }
            None => c.hex(r, Some(t.panel), 0.0, t.panel),
        }
        let outline = if focused { t.white } else if on && enabled { t.gold } else { t.edge };
        c.hex(r, None, if focused || on { 5.0 } else { 2.0 }, outline);
        // The label fits the hexagon's flat bottom edge (half its width).
        let size = (if r.w > 180.0 { 20.0 } else { 17.0 } as f32).min(18.0 * r.w * 0.68 / measure(&self.font, 18.0, name).max(1.0));
        let label = rect(r.x, r.y + r.h - size - r.h * 0.12, r.w, size);
        self.shadowed_centered(c, label, size, if enabled { if on { t.gold } else { t.white } } else { t.dim }, name);
    }

    fn time_item(&self, c: &mut Canvas, r: Rect, which: usize, on: bool, focused: bool) {
        let t = self.theme();
        c.fill(r, if focused { t.focus } else { t.panel });
        c.frame(r, if focused || on { 4.0 } else { 2.0 }, if focused { t.white } else if on { t.gold } else { t.edge });
        let (cx, cy) = (r.x + 58.0, r.y + r.h * 0.5);
        match which {
            0 => {
                // Dawn: a sun half over the horizon.
                c.disc(cx, cy + 10.0, 26.0, [250, 150, 60, 255]);
                c.fill(rect(cx - 36.0, cy + 10.0, 72.0, 30.0), if focused { t.focus } else { t.panel });
                c.fill(rect(cx - 36.0, cy + 10.0, 72.0, 3.0), [250, 150, 60, 255]);
            }
            1 => c.disc(cx, cy, 24.0, [255, 220, 90, 255]),
            _ => {
                c.disc(cx, cy, 24.0, [200, 220, 255, 255]);
                c.disc(cx + 11.0, cy - 7.0, 21.0, if focused { t.focus } else { t.panel });
            }
        }
        c.text(&self.font, r.x + 104.0, r.y + (r.h - 30.0) * 0.5, 30.0, if on { t.gold } else { t.white }, TIMES[which]);
    }

    // The focused item's original picture and description.
    fn draw_info(&self, c: &mut Canvas, panel: Rect, pic_h: f32, text_size: f32) {
        let t = self.theme();
        let ch = &self.choice;
        let b = self.bases;
        let (pic, title, text): (Option<usize>, &str, usize) = match self.focus {
            Id::Area(i) => (Some(b.pic_area + i), self.area_name(i), b.txt_area + i),
            Id::Time(i) => (Some(b.pic_area + ch.area as usize), TIMES[i], TXT_TIME + i),
            Id::Animal(i) => (Some(b.pic_dino + i), self.animal_name(i), if ch.units_us != 0 { b.txt_dino_us } else { b.txt_dino_metric } + i),
            Id::Weapon(i) => (Some(b.pic_weapon + i), self.weapon_name(i), b.txt_weapon + i),
            Id::Equip(i @ 4..=5) => {
                c.fill(panel, t.well); c.frame(panel, 2.0, t.edge);
                self.shadowed(c, panel.x + 20.0, panel.y + 20.0, 30.0, t.gold, EQUIPMENT[i]);
                let help = if i == 4 { "Dynamic time equipment. Press the right stick to toggle night vision. Uses 150 points of the loadout budget." } else { "Dynamic time equipment. Press the left stick to toggle the flashlight. Uses 15 points of the loadout budget." };
                c.paragraph(&self.font, panel.x + 20.0, panel.y + 70.0, panel.w - 40.0, panel.y + panel.h - 12.0, text_size, t.text, help);
                return;
            }
            Id::Equip(i) => (Some(PIC_EQUIP + i), EQUIPMENT[i], TXT_GEAR + i),
            Id::Tranq => (None, "Tranquilizer", TXT_GEAR + 4),
            Id::Observer => (None, "Observer mode", TXT_GEAR + 5),
            Id::SurvivalKind(i) => {
                c.fill(panel, t.well);
                c.frame(panel, 2.0, t.edge);
                self.shadowed(c, panel.x + 20.0, panel.y + 20.0, 30.0, t.gold, &format!("{} survival", SURVIVALS[i]));
                c.paragraph(&self.font, panel.x + 20.0, panel.y + 70.0, panel.w - 40.0, panel.y + panel.h - 12.0, text_size, t.text, SURVIVAL_HELP[i]);
                return;
            }
            _ => match self.page {
                Page::Area => (Some(b.pic_area + ch.area as usize), self.area_name(ch.area as usize), b.txt_area + ch.area as usize),
                _ => (None, "", usize::MAX),
            },
        };
        c.fill(panel, t.well);
        c.frame(panel, 2.0, t.edge);
        let mut y = panel.y + 16.0;
        if let Some(img) = pic.and_then(|p| self.pic(p)) {
            let r = c.image_fit(&mut self.tiles.borrow_mut(), pic.unwrap() as u32, img, rect(panel.x + 12.0, y, panel.w - 24.0, pic_h), if self.focus == Id::Time(2) { 0.6 } else { 1.0 });
            y = r.y + r.h + 14.0;
        }
        if title.is_empty() {
            return;
        }
        self.shadowed(c, panel.x + 20.0, y, 30.0, t.gold, title);
        y += 44.0;
        let Some(body) = self.texts.get(text) else { return };
        // Drop a first line that only repeats the name ("Weapon : Pistol").
        let mut body = body.as_str();
        if let Some((first, rest)) = body.split_once('\n') {
            if first.trim().eq_ignore_ascii_case(title) || first.starts_with("Weapon") || first.starts_with("Accessory") || first.starts_with("Hunting time") || first.starts_with("Name") {
                body = rest.trim_start();
            }
        }
        c.paragraph(&self.font, panel.x + 20.0, y, panel.w - 40.0, panel.y + panel.h - 12.0, text_size, t.text, body);
    }

    fn draw_settings(&self, c: &mut Canvas) {
        let t = self.theme();
        self.header(c, "Settings");
        if self.shadows_ask {
            self.draw_shadows_ask(c);
            return;
        }
        if self.logging_ask {
            self.draw_logging_ask(c);
            return;
        }
        let ch = &self.choice;
        for (id, r) in self.items() {
            let focused = self.focus == id;
            let (label, value, help) = match id {
                Id::RunSpeed => ("Dinosaur run speed", format!("<  {}%  >", ch.run_pct), "Slows every species by the same amount. 100% is the original."),
                Id::Ambient => ("Ambient animals", String::from(flag(ch.ambient)), "The small animals that score nothing."),
                Id::DynamicTime => ("Dynamic time (experimental)", String::from(flag(ch.dynamic_time)), "Day to night: 30 minutes; night to day: 30 minutes. Approximate lighting."),
                Id::Blood => ("Blood", String::from(flag(ch.blood)), "Blood sprays and the trails of wounded animals."),
                Id::DeathCam => ("Death camera", String::from(flag(ch.death_anim)), "Off: straight to the restart screen when you die."),
                Id::Units => ("Animal descriptions", String::from(if ch.units_us != 0 { "US units" } else { "Metric" }), "Sizes and weights in the animal descriptions."),
                Id::MapMobile => ("Map look", String::from(if ch.map_mobile != 0 { "Mobile" } else { "Original" }), "Mobile: a yellow frame, ring and view cone. Original: the PC game's dotted ring."),
                Id::Teleport => ("Teleport", String::from(flag(ch.teleport)), "Tap a spot on the GamePad map, then Teleport: there in 5 s, then wait a minute. Not in survival."),
                Id::Hints => ("Button hints", String::from(flag(ch.hints)), "The hunt's controls along the bottom of the TV."),
                Id::MultiAmmo => ("Multi ammo", String::from(flag(ch.multi_ammo)), "With the tranquilizer: half lethal rounds and half darts (D-pad Left swaps them), or darts only."),
                Id::FreeObserver => ("Advanced observer mode", String::from(flag(ch.free_observer)), "Observer mode with unlimited instant teleports, flying (D-pad Left) and stopping time (Y)."),
                Id::BoundedFlee => ("Bounded fleeing (experimental)", String::from(flag(ch.bounded_flee)), "Scared animals stay on the map and stop after about 24 cells or 20 seconds. Off: the original."),
                Id::DhcTerminal => ("DHC OS look", String::from(flag(self.dhc_terminal as u32)), "The DinoHunt Corp terminal's green phosphor colours. Off: the original menu colours."),
                Id::Logging => ("Enable logging", String::from(flag(self.logging as u32)), "For developers: writes log and timing files to the SD card, which can cause stutters."),
                Id::Shadows => ("Show shadows", String::from(flag(self.shadows as u32)), "A shadow under each animal, as on the PC. Can cause performance issues in larger modded games."),
                Id::SecretRadar => ("Show secret dinosaurs on radar", String::from(flag(ch.secret_radar)), "On: huntable animals nothing marks, and picked ones the mod hides, show blue. Off: the original's radar."),
                Id::AllHuntable => ("All dinos huntable", String::from(flag(ch.all_huntable)), "Add-ons that only roam their own maps are in the animal list too."),
                Id::Back => {
                    self.button(c, r, "Back", focused, true);
                    continue;
                }
                _ => continue,
            };
            c.fill(r, if focused { t.focus } else { t.panel });
            c.frame(r, if focused { 4.0 } else { 2.0 }, if focused { t.white } else { t.edge });
            c.text(&self.font, r.x + 24.0, r.y + (r.h - 26.0) * 0.5, 26.0, t.white, label);
            let w = measure(&self.font, 26.0, &value);
            c.text(&self.font, r.x + r.w - 24.0 - w, r.y + (r.h - 26.0) * 0.5, 26.0, t.gold, &value);
            if focused {
                c.text_centered(&self.font, SETTINGS_HELP, 22.0, t.text, help);
            }
        }
        c.fill(rect(0.0, 632.0, WIDTH, 2.0), t.edge);
        c.text_centered(&self.font, rect(250.0, 660.0, 780.0, 26.0), 18.0, t.dim, "A: change   Left/Right: run speed   B: back (settings are saved)");
    }

    /// Opens or closes "Enable logging?". No is picked first.
    fn ask_logging(&mut self, open: bool) {
        self.logging_ask = open;
        self.focus = if open { Id::LoggingNo } else { Id::Logging };
        self.full = true;
    }

    /// Opens or closes "Show shadows: continue?". No is picked first.
    fn ask_shadows(&mut self, open: bool) {
        self.shadows_ask = open;
        self.focus = if open { Id::ShadowsNo } else { Id::Shadows };
        self.full = true;
    }

    fn draw_shadows_ask(&self, c: &mut Canvas) {
        let t = self.theme();
        let panel = rect(240.0, 180.0, 800.0, 340.0);
        c.fill(panel, t.panel);
        c.frame(panel, 3.0, t.gold);
        c.text_centered(&self.font, rect(panel.x, 210.0, panel.w, 50.0), 40.0, t.gold, "Show shadows");
        c.text_centered(&self.font, rect(panel.x, 290.0, panel.w, 36.0), 28.0, t.white, "Can cause performance issues in larger modded games.");
        c.text_centered(&self.font, rect(panel.x, 336.0, panel.w, 30.0), 22.0, t.text, "Continue?");
        for (id, r) in self.items() {
            let label = if id == Id::ShadowsYes { "Yes" } else { "No" };
            self.button(c, r, label, self.focus == id, true);
        }
    }

    fn draw_logging_ask(&self, c: &mut Canvas) {
        let t = self.theme();
        let panel = rect(240.0, 180.0, 800.0, 340.0);
        c.fill(panel, t.panel);
        c.frame(panel, 3.0, t.gold);
        c.text_centered(&self.font, rect(panel.x, 210.0, panel.w, 50.0), 40.0, t.gold, "Are you sure?");
        c.text_centered(&self.font, rect(panel.x, 290.0, panel.w, 36.0), 28.0, t.white, "Logging is recommended for developers only.");
        c.text_centered(&self.font, rect(panel.x, 336.0, panel.w, 30.0), 22.0, t.text, "It writes files to the SD card while you play and can cause stutters.");
        for (id, r) in self.items() {
            let label = if id == Id::LoggingYes { "Enable" } else { "Cancel" };
            self.button(c, r, label, self.focus == id, true);
        }
    }

    fn draw_record(&self, c: &mut Canvas) {
        let t = self.theme();
        self.header(c, "Hunter record");
        let r = &self.record;
        let units = |m: f32| if self.choice.units_us != 0 { format!("{:.0} ft", m / 0.3) } else { format!("{m:.0} m") };
        let longest = r.longest().map_or(String::from("-"), |k| format!("{} ({}, {})", units(k.range), k.animal, k.weapon));
        let best = r.best().map_or(String::from("-"), |k| format!("{} points ({})", k.score, k.animal));
        let rows = [
            ("Score", format!("{}", self.room.score)),
            ("Trophies", format!("{} of 24", self.trophies())),
            ("Kills while hunting", format!("{}", r.count(Mode::Hunt))),
            ("Kills in survival", format!("{}", r.count(Mode::Survival))),
            ("Best survival wave", if r.best_wave > 0 { format!("{}", r.best_wave) } else { String::from("-") }),
            ("Longest shot", longest),
            ("Best kill", best),
        ];
        let panel = rect(40.0, 100.0, 560.0, 520.0);
        c.fill(panel, t.panel);
        c.frame(panel, 2.0, t.edge);
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = panel.y + 20.0 + i as f32 * 70.0;
            c.text(&self.font, panel.x + 24.0, y, 22.0, t.text, label);
            c.text(&self.font, panel.x + 24.0, y + 28.0, 26.0, t.white, value);
        }
        let list = rect(630.0, 100.0, 610.0, 520.0);
        c.fill(list, t.well);
        c.frame(list, 2.0, t.edge);
        self.shadowed(c, list.x + 20.0, list.y + 16.0, 28.0, t.gold, "Last kills");
        if r.kills.is_empty() {
            c.text(&self.font, list.x + 20.0, list.y + 70.0, 22.0, t.dim, "None yet. Leave a hunt with + to keep its trophies.");
        }
        for (i, k) in r.kills.iter().rev().take(11).enumerate() {
            let y = list.y + 62.0 + i as f32 * 40.0;
            let what = match k.mode {
                Mode::Survival => String::from("survival"),
                Mode::Hunt => format!("{} pts", k.score),
            };
            c.text(&self.font, list.x + 20.0, y, 22.0, t.white, &k.animal);
            c.text(&self.font, list.x + 250.0, y, 22.0, t.text, &format!("{}, {}", units(k.range), k.weapon));
            let w = measure(&self.font, 22.0, &what);
            c.text(&self.font, list.x + list.w - 20.0 - w, y, 22.0, t.gold, &what);
        }
        c.fill(rect(0.0, 632.0, WIDTH, 2.0), t.edge);
        for (id, r) in self.items() {
            if id == Id::Back {
                self.button(c, r, "Back", self.focus == id, true);
            }
        }
        c.text_centered(&self.font, rect(250.0, 660.0, 780.0, 26.0), 18.0, t.dim, "Trophies and score are saved when you leave a hunt (+, then A)");
    }

    fn draw_death(&self, c: &mut Canvas) {
        let t = self.theme();
        let panel = rect(240.0, 120.0, 800.0, 480.0);
        c.fill(panel, t.panel);
        c.frame(panel, 3.0, t.edge);
        self.shadowed_centered(c, rect(panel.x, 160.0, panel.w, 70.0), 64.0, t.red, "You were killed");
        c.text_centered(&self.font, rect(panel.x, 250.0, panel.w, 40.0), 32.0, t.gold, "Your hunt has ended");
        let stats = if self.death.2 > 0 {
            format!("Survived to wave {}   Shots {}   Kills {}", self.death.2, self.death.0, self.death.1)
        } else {
            format!("Shots {}   Kills {}", self.death.0, self.death.1)
        };
        c.text_centered(&self.font, rect(panel.x, 316.0, panel.w, 36.0), 28.0, t.white, &stats);
        for (id, r) in self.items() {
            self.button(c, r, if id == Id::Restart { "Restart hunt" } else { "Main menu" }, self.focus == id, true);
        }
    }
}
