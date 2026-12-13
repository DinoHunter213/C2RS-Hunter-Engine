#![cfg(feature = "portable-load")]
#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The Wii U's end of a hunt on the host: the DHC OS screens
//! (`debrief.rs`), the hunter's files and what stays the same with the look
//! off. With C2_MENU_SHOTS=DIR each screen is also written as a PNG of the
//! TV; C2_MENU_FONT=FILE.ttf stands in for the console's font.
extern crate alloc;
#[allow(dead_code)]
// The Wii U sources keep their own workspace's style.
#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::unwrap_used,
    clippy::large_enum_variant,
    clippy::chunks_exact_to_as_chunks
)]
#[path = "../../../../wiiu-ver/perf-probe/src/hunt_setup.rs"]
mod hunt_setup;
#[allow(dead_code)]
#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::unwrap_used,
    clippy::large_enum_variant,
    clippy::chunks_exact_to_as_chunks
)]
#[path = "../../../../wiiu-ver/perf-probe/src/ui.rs"]
mod ui;
#[allow(dead_code)]
#[path = "../../../../wiiu-ver/perf-probe/src/dhc_look.rs"]
mod dhc_look;
#[allow(dead_code)]
#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::unwrap_used,
    clippy::large_enum_variant,
    clippy::chunks_exact_to_as_chunks
)]
#[path = "../../../../wiiu-ver/perf-probe/src/menu.rs"]
mod menu;
#[allow(dead_code)]
#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::unwrap_used,
    clippy::large_enum_variant,
    clippy::chunks_exact_to_as_chunks
)]
#[path = "../../../../wiiu-ver/perf-probe/src/overlay.rs"]
mod overlay;
#[allow(dead_code)]
#[rustfmt::skip]
#[allow(
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::unwrap_used,
    clippy::large_enum_variant,
    clippy::chunks_exact_to_as_chunks
)]
#[path = "../../../../wiiu-ver/perf-probe/src/install.rs"]
mod install;
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../../../wiiu-ver/perf-probe/src/debrief.rs"]
mod debrief;

use c2_core::area::Area;
use c2_core::dhc::hunt_end::{Choice, Page};
use c2_core::dino::Herd;
use c2_core::game::{
    DeathCam, Ending, Hunt, HuntInput, HuntKind, HuntOptions, HuntRecord, HuntSummary, SummaryKill,
    TrophyFate, WeaponAnims, Weapons,
};
use c2_core::player::Player;
use c2_core::record::{Kill, Record};
use c2_core::rng::MsRand;
use c2_core::save_file::Disk;
use c2_formats::bits::Bits;
use c2_formats::sav;
use debrief::{Debrief, MenuStore, Pad, LIVE, MAIN_MENU, NONE, RESTART, STILL};
use menu::{button, Menu, PROFILE_RECORD, PROFILE_SAVE};

#[path = "wiiu_debrief/saves.rs"]
mod saves;

fn font() -> ui::Font {
    let bytes = std::env::var("C2_MENU_FONT")
        .ok()
        .and_then(|p| std::fs::read(p).ok());
    ui::Font::new(bytes.map(|b| &*Box::leak(b.into_boxed_slice())))
}

/// An SD card in memory.
#[derive(Default)]
struct Card {
    files: Vec<(String, Vec<u8>)>,
    /// Nothing can be written.
    full: bool,
    /// Nothing can be read.
    broken: bool,
    /// Nor can names starting so be written.
    refused: &'static str,
    also_refused: &'static str,
    /// Renames and existence checks fail (a card that takes writes only).
    no_rename: bool,
    no_exists: bool,
}

impl Card {
    fn get(&self, path: &str) -> Option<&[u8]> {
        self.files
            .iter()
            .find(|f| f.0 == path)
            .map(|f| f.1.as_slice())
    }
}

impl Disk for Card {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, String> {
        if self.broken {
            return Err("read error".into());
        }
        Ok(self.get(path).map(<[u8]>::to_vec))
    }
    fn exists(&mut self, path: &str) -> Result<bool, String> {
        if self.no_exists {
            return Err("SD card error -5".into());
        }
        Ok(self.get(path).is_some())
    }
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let named = |p: &str| !p.is_empty() && path.starts_with(p);
        if self.full || named(self.refused) || named(self.also_refused) {
            return Err("card full".into());
        }
        self.files.retain(|f| f.0 != path);
        self.files.push((path.into(), bytes.to_vec()));
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        if self.no_rename {
            return Err("SD card error -6".into());
        }
        assert!(self.get(to).is_none(), "renamed over {to}");
        let f = self.files.iter_mut().find(|f| f.0 == from).ok_or("none")?;
        f.0 = to.into();
        Ok(())
    }
    fn remove(&mut self, path: &str) -> Result<(), String> {
        self.files.retain(|f| f.0 != path);
        Ok(())
    }
    fn make_dir(&mut self, _dir: &str) -> Result<(), String> {
        if self.full {
            return Err("card full".into());
        }
        Ok(())
    }
}

fn hunt() -> (Area, Hunt) {
    let area = Area::flat(10);
    let player = Player::new(&area, (500, 500));
    let weapons = Weapons::new(Vec::new(), Vec::<WeaponAnims>::new(), Bits::NONE, false);
    let mut hunt = Hunt::new(
        &area,
        player,
        Herd::default(),
        weapons,
        MsRand::new(5),
        HuntOptions::default(),
        hunt_setup::new_save(),
    );
    hunt.area_no = 1;
    (area, hunt)
}

fn die(hunt: &mut Hunt) {
    hunt.health = 0;
    hunt.death = Some(DeathCam {
        body: 0,
        killer: None,
        time: 100,
        pos: [0.0; 3],
        alpha: 0.0,
        beta: 0.0,
        base: 824.0,
        lift: 256.0,
        kind: 0,
    });
}

/// A hunt with the DHC OS screens, as main.c drives it.
struct Sim {
    area: Area,
    hunt: Hunt,
    menu: Menu,
    card: Card,
    screens: Debrief,
}

impl Sim {
    fn new() -> Self {
        let (area, hunt) = hunt();
        let menu = Menu::new(font());
        let screens = Debrief::for_hunt(&menu, &hunt, &[]).expect("on by default");
        let mut s = Sim {
            area,
            hunt,
            menu,
            card: Card::default(),
            screens,
        };
        assert_eq!(s.frame(Pad::default()), NONE);
        assert!(!s.screens.blocks_hunt());
        s
    }

    /// The tick, then the screens' frame.
    fn frame(&mut self, mut pad: Pad) -> u32 {
        pad.ms = 16;
        if !self.screens.still(&self.hunt) {
            self.hunt
                .tick(&self.area, &[], &HuntInput::default(), 16, &mut Vec::new());
        }
        let mut store = MenuStore {
            menu: &mut self.menu,
            disk: &mut self.card,
        };
        self.screens.frame(&mut self.hunt, &mut store, &pad)
    }

    fn run(&mut self, ms: u32) -> u32 {
        (0..ms / 16)
            .map(|_| self.frame(Pad::default()))
            .last()
            .expect("frames")
    }

    fn press(&mut self, buttons: u32) -> u32 {
        let state = self.frame(Pad {
            buttons,
            held: true,
            ..Pad::default()
        });
        if state == RESTART || state == MAIN_MENU {
            return state;
        }
        self.frame(Pad::default())
    }

    fn title(&self) -> String {
        let v = self.screens.view(&self.hunt).expect("a screen");
        v.recap
            .map_or(v.text.title.to_string(), |r| r.title.to_string())
    }
}

#[test]
fn with_the_look_off_there_are_no_screens() {
    let (_, hunt) = hunt();
    let mut menu = Menu::new(font());
    menu.load_settings("dhc_terminal=0\n");
    assert!(Debrief::for_hunt(&menu, &hunt, &[]).is_none());
    // The death page and its wait are the original's.
    let mut dead = hunt;
    die(&mut dead);
    assert!(!hunt_setup::death_menu_ready(&dead, 11_999));
    assert!(hunt_setup::death_menu_ready(&dead, 12_000));
    menu.open_death(3, 1);
    assert_eq!(menu.focus, menu::Id::Restart);
    let ids: Vec<menu::Id> = menu.items().into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids, [menu::Id::Restart, menu::Id::MainMenu]);
}

/// The overlay's quads for the hunt's notices, as `c2_overlay_draw` asks.
fn notices(menu: &Menu, area: &Area, hunt: &Hunt, leaving: bool) -> Vec<f32> {
    let mut notice = overlay::Notice::default();
    notice.leaving = leaving;
    let view = overlay::View {
        menu,
        hunt,
        area,
        map: false,
        map_mobile: false,
        hints: false,
        notice: &notice,
        ask: None,
        units_us: false,
        night: false,
        cross: None,
        masked: false,
    };
    let (w, h) = (overlay::TEX_W, overlay::TEX_H);
    let mut tex = vec![0u8; w * h * 4];
    let n = overlay::MAX_QUADS * overlay::QUAD_FLOATS;
    let (mut pos, mut uv) = (vec![0f32; n], vec![0f32; n]);
    let mut o = overlay::Overlay::default();
    let canvas = &mut overlay::canvas(&mut tex, w);
    let (quads, _) = o.draw(menu, &view, canvas, &mut pos, &mut uv);
    pos.truncate(quads * overlay::QUAD_FLOATS);
    pos
}

#[test]
fn the_countdown_shows_at_the_top_with_the_look_on_only() {
    let (area, mut hunt) = hunt();
    hunt.leave_now();
    let mut menu = Menu::new(font());
    // The top edge of the one quad, in the screen's -1..1.
    let top = |menu: &Menu| notices(menu, &area, &hunt, true)[1];
    assert!(top(&menu) > 0.9, "at the top");
    menu.load_settings("dhc_terminal=0\n");
    assert!(
        (top(&menu) - 0.2).abs() < 0.01,
        "the original's line, mid-screen"
    );
}

#[test]
fn the_health_bar_shows_top_right_while_hurt() {
    let (area, mut hunt) = hunt();
    let menu = Menu::new(font());
    assert!(notices(&menu, &area, &hunt, false).is_empty(), "unhurt");
    hunt.health = 50_000;
    let pos = notices(&menu, &area, &hunt, false);
    assert_eq!(pos.len(), overlay::QUAD_FLOATS);
    // Its first corner in the screen's -1..1: right of the middle, near the
    // top.
    assert!(pos[0] > 0.3 && pos[1] > 0.9, "{:?}", &pos[..2]);
    hunt.health = 0;
    assert!(notices(&menu, &area, &hunt, false).is_empty(), "dead");
}

#[test]
fn the_field_menu_pauses_resumes_and_leaves() {
    let mut s = Sim::new();
    s.hunt.press_escape();
    assert_eq!(s.run(700), LIVE);
    assert!(s.screens.blocks_hunt());
    // D-pad Right pauses, as in the hunt, and moves no focus.
    assert_eq!(s.press(button::RIGHT), LIVE);
    assert!(s.hunt.paused);
    assert_eq!(s.screens.view(&s.hunt).expect("open").focus, 0);
    assert_eq!(s.press(button::PLUS), NONE);
    assert!(!s.hunt.paused && !s.screens.blocks_hunt());
    // Resume, Pause, Leave.
    s.hunt.press_escape();
    s.run(700);
    s.press(button::DOWN);
    s.press(button::DOWN);
    s.press(button::A);
    assert!(s.hunt.evacuation_seconds().is_some());
    assert!(s.screens.view(&s.hunt).is_none() && s.card.files.is_empty());
    // Saved, then the recap over a hunt that stands still.
    assert_eq!(s.run(4_200), STILL);
    assert_eq!(s.title(), "Hunt Successful!");
    assert!(s.card.get("trophy00.sav").is_some() && s.card.get("trophy00.rec").is_some());
    s.run(700);
    assert_eq!(s.press(button::B), MAIN_MENU);
    assert_eq!(
        s.screens.note(&s.hunt).as_deref(),
        Some("Hunt saved: score 0")
    );
}

#[test]
fn a_death_waits_for_retry_and_its_recap_is_asked_for_early_by_touch() {
    let mut s = Sim::new();
    die(&mut s.hunt);
    assert_eq!(s.run(200), NONE);
    let finger = Pad {
        touch: Some((640.0, 360.0)),
        ..Pad::default()
    };
    assert_eq!(s.frame(finger), LIVE);
    assert_eq!(s.title(), "You Died!");
    assert!(
        s.card.get("trophy00.sav").is_none(),
        "a death saves no room"
    );
    assert!(s.card.get("trophy00.rec").is_some());
    assert_eq!(s.run(20_000), LIVE, "it waits");
    assert_eq!(s.press(button::Y), RESTART);
    assert_eq!(s.screens.note(&s.hunt), None);
    s.screens.next_hunt();
    assert!(s.screens.view(&s.hunt).is_none());
}

#[test]
fn a_tap_on_the_gamepad_answers_a_screen() {
    let mut s = Sim::new();
    s.hunt.leave_now();
    s.run(5_000);
    let v = s.screens.view(&s.hunt).expect("recap");
    let lay = debrief::layout(v.page, &v.buttons);
    let (choice, r) = lay.buttons[0];
    assert_eq!(choice, Choice::TryAgain);
    let at = Pad {
        touch: Some((r.x + r.w / 2.0, r.y + r.h / 2.0)),
        ..Pad::default()
    };
    assert_eq!(s.frame(at), STILL);
    assert_eq!(s.frame(Pad::default()), RESTART);
}

#[test]
fn a_save_that_fails_is_shown_and_tried_again() {
    let mut s = Sim::new();
    s.card.full = true;
    s.hunt.room.score = 40;
    s.hunt.leave_now();
    assert_eq!(s.run(5_000), STILL);
    assert_eq!(s.title(), "HUNT NOT SAVED");
    // The menu's copy is what the card has: the new hunter still.
    assert_eq!(s.menu.room.score, 0);
    assert!(s.menu.record.deploys.is_empty());
    s.card.full = false;
    s.press(button::A);
    assert_eq!(s.title(), "Hunt Successful!");
    assert_eq!(s.menu.room.score, 40);
    assert_eq!(s.menu.record.deploys.len(), 1);
    let saved = sav::parse(s.card.get("trophy00.sav").expect("saved")).expect("a save");
    assert_eq!(saved.score, 40);
}

#[test]
fn closing_the_app_tries_the_unsaved_hunt_once_more() {
    let mut s = Sim::new();
    s.card.full = true;
    s.hunt.leave_now();
    s.run(5_000);
    s.card.full = false;
    s.screens.close(&mut MenuStore {
        menu: &mut s.menu,
        disk: &mut s.card,
    });
    s.menu.close_profiles(&mut s.card, "app");
    assert!(s.card.get("trophy00.sav").is_some());
    assert!(!s.card.files.iter().any(|f| f.0.contains("recovery")));
}

fn lines() -> HuntRecord {
    HuntRecord {
        kills: vec![Kill {
            animal: "One".into(),
            ..Kill::default()
        }],
        ..HuntRecord::default()
    }
}

#[test]
fn a_survival_keeps_no_save_and_adds_to_the_record() {
    use c2_core::dhc::hunt_end::console::Store;
    let mut menu = Menu::new(font());
    let mut card = Card::default();
    let mut room = hunt_setup::new_save();
    room.score = 99;
    let mut store = MenuStore {
        menu: &mut menu,
        disk: &mut card,
    };
    store.save_room(&room, true).expect("nothing to write");
    store.add_record(&lines()).expect("written");
    assert_eq!(menu.room.score, 0);
    assert!(card.get("trophy00.sav").is_none());
    let text = String::from_utf8_lossy(card.get("trophy00.rec").expect("record"));
    assert_eq!(Record::parse(&text).kills.len(), 1);
}

#[test]
fn the_profiles_load_as_before_and_unreadable_ones_are_kept() {
    let mut card = Card::default();
    let mut first = Menu::new(font());
    first.room.score = 321;
    first.record.best_wave = 4;
    for which in [PROFILE_SAVE, PROFILE_RECORD] {
        first.write_profile(&mut card, which).expect("written");
    }
    // The same bytes as before, and read back.
    assert_eq!(
        card.get("trophy00.sav"),
        Some(&first.profile_bytes(PROFILE_SAVE)[..])
    );
    let mut m = Menu::new(font());
    assert_eq!(m.read_profiles(&mut card), [false, false]);
    assert_eq!((m.room.score, m.record.best_wave), (321, 4));
    // A write cut short between its renames is finished on the next start.
    card.rename("trophy00.sav", "trophy00.sav.old")
        .expect("cut");
    let mut m = Menu::new(font());
    m.read_profiles(&mut card);
    assert_eq!(m.room.score, 321);
    // Unreadable at start: not written over, even once it reads again.
    card.broken = true;
    let mut m = Menu::new(font());
    assert_eq!(m.read_profiles(&mut card), [true, true]);
    card.broken = false;
    for which in [PROFILE_SAVE, PROFILE_RECORD] {
        assert!(m.write_profile(&mut card, which).is_err());
    }
    assert_eq!(
        card.get("trophy00.sav"),
        Some(&first.profile_bytes(PROFILE_SAVE)[..])
    );
    // A damaged save is kept as it is.
    let mut card = Card::default();
    card.write("trophy00.sav", b"damaged").expect("put");
    let mut m = Menu::new(font());
    m.read_profiles(&mut card);
    assert!(m.write_profile(&mut card, PROFILE_SAVE).is_err());
    assert_eq!(card.get("trophy00.sav"), Some(&b"damaged"[..]));
}

fn summary(ending: Ending, kind: HuntKind, kills: usize) -> HuntSummary {
    HuntSummary {
        ending,
        kind,
        area: "Delta of the Longest Rivers".into(),
        kills: (0..kills)
            .map(|i| SummaryKill {
                animal: "A Very Long Modded Animal Name Indeed".into(),
                skin: if i % 2 == 0 { "Swamp" } else { "" }.into(),
                weapon: "Double-barreled shotgun".into(),
                range: 142.0,
                points: 12_345,
                tranq: true,
                off_target: true,
                trophy: TrophyFate::Replaced(23),
            })
            .collect(),
        shots: 99,
        seconds: 600,
        wave: 3,
        score: 2_468,
        best_score: 1_000,
        death: (ending == Ending::Died).then(|| c2_core::game::Death {
            kind: 0,
            killer: "Velociraptor".into(),
        }),
        account: 1_000,
        imperial: false,
    }
}

/// Draws the open screen, checks its places and writes a picture if asked.
fn drawn(name: &str, menu: &Menu, view: &debrief::View, o: &mut overlay::Overlay) -> usize {
    let lay = debrief::layout(view.page, &view.buttons);
    let p = lay.panel;
    assert!(
        p.x >= 0.0 && p.y >= 0.0 && p.x + p.w <= 1280.0 && p.y + p.h <= 720.0,
        "{name}"
    );
    for (i, (_, r)) in lay.buttons.iter().enumerate() {
        // At least 46 pixels of the GamePad's 480.
        assert!(r.h >= 68.0 && r.w >= 300.0, "{name}");
        assert!(r.x >= p.x && r.x + r.w <= p.x + p.w && r.y + r.h <= p.y + p.h - 26.0);
        for (_, other) in &lay.buttons[i + 1..] {
            assert!(
                r.x + r.w <= other.x
                    || other.x + other.w <= r.x
                    || r.y + r.h <= other.y
                    || other.y + other.h <= r.y,
                "{name}: buttons overlap"
            );
        }
        if let Some(l) = lay.list {
            assert!(r.y >= l.y + l.h, "{name}: a button over the list");
        }
    }
    let (w, h) = (overlay::TEX_W, overlay::TEX_H);
    let mut tex = vec![0u8; w * h * 4];
    let n = overlay::MAX_QUADS * overlay::QUAD_FLOATS;
    let (mut pos, mut uv) = (vec![0f32; n], vec![0f32; n]);
    let canvas = &mut overlay::canvas(&mut tex, w);
    let (quads, changed) = debrief::draw(o, menu, view, canvas, &mut pos, &mut uv);
    assert!(changed, "{name}");
    assert!(uv[..quads * 24]
        .iter()
        .all(|v| (-0.001..=1.001).contains(v)));
    shot(name, &tex, &pos, &uv, quads);
    quads
}

/// The quads over grey at 1280x720.
fn shot(name: &str, tex: &[u8], pos: &[f32], uv: &[f32], quads: usize) {
    let Ok(dir) = std::env::var("C2_MENU_SHOTS") else {
        return;
    };
    let (w, h) = (overlay::TEX_W, overlay::TEX_H);
    let (sw, sh) = (1280usize, 720usize);
    let mut screen: Vec<u8> = [90u8, 110, 80, 255].repeat(sw * sh);
    for q in 0..quads {
        let (p, t) = (&pos[q * 24..], &uv[q * 24..]);
        let x0 = ((p[0] + 1.0) / 2.0 * sw as f32).round() as usize;
        let x1 = ((p[4] + 1.0) / 2.0 * sw as f32).round() as usize;
        let y0 = ((1.0 - p[1]) / 2.0 * sh as f32).round() as usize;
        let y1 = ((1.0 - p[9]) / 2.0 * sh as f32).round() as usize;
        for y in y0..y1.min(sh) {
            for x in x0..x1.min(sw) {
                let u = t[0] + (t[4] - t[0]) * (x - x0) as f32 / (x1 - x0) as f32;
                let v = t[1] + (t[9] - t[1]) * (y - y0) as f32 / (y1 - y0) as f32;
                let at = (((v * h as f32) as usize).min(h - 1) * w
                    + ((u * w as f32) as usize).min(w - 1))
                    * 4;
                let a = u32::from(tex[at + 3]);
                for k in 0..3 {
                    let d = &mut screen[(y * sw + x) * 4 + k];
                    *d = ((u32::from(tex[at + k]) * a + u32::from(*d) * (255 - a)) / 255) as u8;
                }
            }
        }
    }
    std::fs::create_dir_all(&dir).unwrap();
    let file = std::fs::File::create(format!("{dir}/debrief-{name}.png")).unwrap();
    let mut enc = png::Encoder::new(file, sw as u32, sh as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&screen)
        .unwrap();
}

#[test]
fn every_screen_fits_and_the_blink_redraws_nothing() {
    use c2_core::dhc::hunt_end::{HuntScreens, Nav, ARM_MS, BLINK_MS};
    let menu = Menu::new(font());
    let (_, mut hunt) = hunt();
    let mut o = overlay::Overlay::default();
    let mut show = |name: &str, screens: &HuntScreens, hunt: &Hunt| {
        let d = screens.dialog().expect("open");
        let buttons = screens.buttons(hunt);
        let recap = match d.page() {
            Page::Recap { summary, .. } => Some(summary.recap()),
            _ => None,
        };
        let v = debrief::View {
            page: d.page(),
            focus: d.focused(&buttons),
            first: d.first_row(debrief::ROWS),
            bright: d.blink_bright(),
            buttons,
            text: screens.text(hunt),
            recap: recap.as_ref(),
            time: "NIGHT",
        };
        drawn(name, &menu, &v, &mut o)
    };
    let mut screens = HuntScreens::default();
    screens.rows = debrief::ROWS;
    screens.touch = true;
    hunt.press_escape();
    screens.watch(&mut hunt);
    assert_eq!(show("menu", &screens, &hunt), 1);
    screens.step(ARM_MS, false);
    screens.input(Nav::Press(Choice::Restart), &mut hunt);
    show("confirm", &screens, &hunt);
    screens.save_failed(
        "Could not write trophy00.sav: SD card error -17".into(),
        false,
    );
    show("save-failed", &screens, &hunt);
    for (name, ending, kind, kills, quads) in [
        ("success", Ending::Escaped, HuntKind::Hunt, 3, 1),
        ("success-many", Ending::Escaped, HuntKind::Hunt, 30, 1),
        ("died", Ending::Died, HuntKind::Hunt, 8, 2),
        ("died-none", Ending::Died, HuntKind::Hunt, 0, 2),
        ("forfeit", Ending::Forfeited, HuntKind::Hunt, 2, 1),
        ("survival", Ending::Escaped, HuntKind::Survival, 5, 1),
    ] {
        screens.show_recap(summary(ending, kind, kills), false);
        assert_eq!(show(name, &screens, &hunt), quads, "{name}");
    }

    // The blinking line changes which strip shows, not the texture.
    screens.show_recap(summary(Ending::Died, HuntKind::Hunt, 0), false);
    let (w, h) = (overlay::TEX_W, overlay::TEX_H);
    let mut tex = vec![0u8; w * h * 4];
    let n = overlay::MAX_QUADS * overlay::QUAD_FLOATS;
    let (mut pos, mut uv) = (vec![0f32; n], vec![0f32; n]);
    let mut o = overlay::Overlay::default();
    let mut frame = |screens: &HuntScreens, hunt: &Hunt| {
        let d = screens.dialog().expect("open");
        let buttons = screens.buttons(hunt);
        let recap = match d.page() {
            Page::Recap { summary, .. } => summary.recap(),
            _ => unreachable!("a recap"),
        };
        let v = debrief::View {
            page: d.page(),
            focus: d.focused(&buttons),
            first: 0,
            bright: d.blink_bright(),
            buttons,
            text: screens.text(hunt),
            recap: Some(&recap),
            time: "DAY",
        };
        let canvas = &mut overlay::canvas(&mut tex, w);
        let (quads, changed) = debrief::draw(&mut o, &menu, &v, canvas, &mut pos, &mut uv);
        assert_eq!(quads, 2);
        // The second quad's top in the texture.
        (changed, uv[24 + 1])
    };
    let (first, bright) = frame(&screens, &hunt);
    screens.step(BLINK_MS, false);
    let (again, dim) = frame(&screens, &hunt);
    assert!(first && !again && dim > bright);
}
