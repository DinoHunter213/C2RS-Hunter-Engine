//! The scripts' host for what they change of the game's look and sound
//! (`weather`, `hud`, `sound`), the input they read (`keys`) and the
//! screen (`game.project`), through [`crate::look`].

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use c2_core::area::{Area, TimeOfDay};
use c2_core::game::Hunt;
use c2_core::H_SCALE;
use c2_formats::sav::KeyMap;
use c2_script::{
    FogVolume, HudLook, HudPart, MapWeather, SoundPlay, Strike, WaterInfo, WeatherDraw,
    WeatherValues, WindChange, WindInfo,
};
use winit::keyboard::KeyCode;

use super::hunt_host::local;
use crate::look::{self, Sky, Sound};

thread_local! {
    /// The game's sound files by lower-case name.
    static GAME_SOUNDS: RefCell<HashMap<String, PathBuf>> = RefCell::default();
    /// The sounds scripts played, decoded.
    static DECODED: RefCell<Decoded> = RefCell::new(Decoded::new(DECODED_BYTES));
}

/// The most bytes of decoded sounds kept between plays: 64 MB, 16 MB on
/// Android (why: `CLIP_BYTES` in `hunt_view/script_look.rs`). A sound that
/// decodes to more (an 8-bit file of 16 MB makes 32 MB) is decoded for each
/// play and not kept.
const DECODED_BYTES: usize = if cfg!(target_os = "android") {
    16 << 20
} else {
    64 << 20
};

/// 16-bit samples, the rate and the channels.
type Samples = (Arc<[i16]>, u32, u16);

/// Sounds decoded once, by the file's real path (`None`: not a sound this
/// edition plays), the oldest first out past the byte limit. A sound larger
/// than the limit is not kept.
struct Decoded {
    by_path: HashMap<PathBuf, Option<Samples>>,
    order: VecDeque<PathBuf>,
    bytes: usize,
    limit: usize,
}

impl Decoded {
    fn new(limit: usize) -> Self {
        Self {
            by_path: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            limit,
        }
    }

    /// The sound at `path`, decoded by `decode` the first time.
    fn get(&mut self, path: &Path, decode: impl FnOnce() -> Option<Samples>) -> Option<Samples> {
        if let Some(d) = self.by_path.get(path) {
            return d.clone();
        }
        let d = decode();
        let size = d.as_ref().map_or(0, |d| d.0.len() * 2);
        if size > self.limit {
            return d;
        }
        while self.bytes + size > self.limit {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(Some(o)) = self.by_path.remove(&old) {
                self.bytes -= o.0.len() * 2;
            }
        }
        self.bytes += size;
        self.order.push_back(path.to_path_buf());
        self.by_path.insert(path.to_path_buf(), d.clone());
        d
    }
}

/// Where the hunt view's fog starts, a fraction of how far it draws, when
/// no view told it (`AreaView::FOG_START`).
const FOG_START: f32 = 0.6;

/// The largest sound file read.
const MAX_SOUND: u64 = 16 << 20;

/// The most bolts, thunder and script sounds one frame takes; more wait
/// for no frame and are dropped.
const FRAME_BOLTS: usize = 16;
const FRAME_THUNDER: usize = 16;
const FRAME_SOUNDS: usize = 64;

/// Finds the game's sounds (every `.wav` under `HUNTDAT/SOUNDFX`) and the
/// script mods' own `rain.wav` and `thunder.wav`.
pub(super) fn index_sounds(game_dir: &Path, mods: &[PathBuf]) {
    let mut found = HashMap::new();
    if let Some(dir) = crate::area_view::find_file(game_dir, "HUNTDAT/SOUNDFX") {
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.to_ascii_lowercase().ends_with(".wav") {
                        found.entry(name.to_ascii_lowercase()).or_insert(p);
                    }
                }
            }
        }
    }
    GAME_SOUNDS.with_borrow_mut(|s| *s = found);
    // A mod later in the list wins, as for the game's files.
    let mod_sound = |name: &str| {
        mods.iter()
            .rev()
            .find_map(|dir| read_inside(dir, name))
            .and_then(|bytes| decode(&bytes))
            .map(|s| Arc::new(sound(s, None, 1.0, 0.0)))
    };
    let (rain, thunder) = (mod_sound("rain.wav"), mod_sound("thunder.wav"));
    look::with(|l| {
        l.rain_sound = rain;
        l.thunder_sound = thunder;
    });
}

/// The file `name` directly in the mod's folder, if it is a file inside
/// it (not a link out of it).
fn read_inside(dir: &Path, name: &str) -> Option<Vec<u8>> {
    let root = dir.canonicalize().ok()?;
    let path = dir.join(name).canonicalize().ok()?;
    let meta = std::fs::metadata(&path).ok()?;
    if !path.starts_with(&root) || !meta.is_file() || meta.len() > MAX_SOUND {
        return None;
    }
    std::fs::read(path).ok()
}

/// 16-bit samples, the rate and the channels of a WAV file (integer PCM,
/// 8 or 16 bits, mono or stereo); `None` for anything else.
pub(super) fn decode(bytes: &[u8]) -> Option<Samples> {
    let w = c2_formats::wav::parse(bytes).ok()?;
    let f = w.format?;
    if f.tag != 1 || !(1..=2).contains(&f.channels) || f.sample_rate == 0 {
        return None;
    }
    let samples: Arc<[i16]> = match f.bits {
        16 => w
            .pcm
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect(),
        8 => w.pcm.iter().map(|&b| (i16::from(b) - 128) << 8).collect(),
        _ => return None,
    };
    (!samples.is_empty()).then_some((samples, f.sample_rate, f.channels))
}

fn sound(s: Samples, at: Option<[f32; 3]>, volume: f32, radius: f32) -> Sound {
    Sound {
        samples: s.0,
        rate: s.1,
        channels: s.2,
        at,
        volume,
        radius,
    }
}

/// Plays a script's sound: the mod's file, or one of the game's by name.
/// Each file is decoded once. False when it cannot play, also when the
/// frame already has its [`FRAME_SOUNDS`] (it is dropped).
pub(super) fn play_sound(s: &SoundPlay) -> bool {
    if look::with(|l| l.sounds.len() >= FRAME_SOUNDS) {
        return false;
    }
    let decoded = match (&s.path, &s.wav) {
        (Some(path), Some(bytes)) => DECODED.with_borrow_mut(|d| d.get(path, || decode(bytes))),
        (_, Some(bytes)) => decode(bytes),
        (_, None) => {
            let path = GAME_SOUNDS.with_borrow(|g| g.get(&s.name.to_ascii_lowercase()).cloned());
            path.and_then(|p| {
                let read = || std::fs::read(&p).ok().and_then(|b| decode(&b));
                DECODED.with_borrow_mut(|d| d.get(&p, read))
            })
        }
    };
    let Some(d) = decoded else {
        return false;
    };
    let at = s.at.map(|p| {
        let (x, z) = local(p[0], p[2]);
        [x, p[1] as f32, z]
    });
    let snd = sound(d, at, s.volume as f32, s.radius as f32);
    look::with(|l| l.sounds.push(snd));
    true
}

/// The scripts unload: what they gave creatures to look like goes, and the
/// sounds decoded for them (the rest of the look they undo themselves,
/// through the host).
pub(super) fn unload() {
    look::with(|l| {
        l.tints.clear();
        l.follow = None;
    });
    // A reload reads the mods' sounds again.
    DECODED.with_borrow_mut(|d| *d = Decoded::new(DECODED_BYTES));
}

pub(super) fn set_ambience(factor: f64) {
    look::with(|l| l.ambience = factor as f32);
}

/// The hunt's speed: `factor` sets it first.
pub(super) fn time_scale(factor: Option<f64>) -> f64 {
    look::with(|l| {
        if let Some(f) = factor {
            l.time_scale = f as f32;
        }
        f64::from(l.time_scale)
    })
}

/// The map's own weather values, as the hunt view draws it without
/// scripts, and how far it draws.
fn map_values(hunt: &Hunt, area: &Area) -> (WeatherValues, f64) {
    let (far, fog_start) =
        look::with(|l| l.view).unwrap_or((hunt.opts.view_r.max(1) as f32 * 256.0, FOG_START));
    let far = f64::from(far);
    // The sky colour before the view's brightness, as the area gives it.
    let sky = area.sky_rgb().map(|c| f64::from(c.clamp(0, 255)) / 255.0);
    // C2RS has no sun colour of its own: its light by the time of day.
    let sun = match area.time {
        TimeOfDay::Dusk => [1.0, 0.85, 0.7],
        TimeOfDay::Day => [1.0, 1.0, 1.0],
        TimeOfDay::Night => [0.5, 0.55, 0.7],
    };
    // The creatures' shadows darken the ground to this (`dino::shadow`).
    let shadow = sun.map(|c| c * (1.0 - 96.0 / 255.0));
    let snow = hunt
        .effects
        .snow
        .as_ref()
        .map_or(0.0, |s| (f64::from(s.kind.dens) / 2048.0).clamp(0.0, 1.0));
    let values = WeatherValues {
        fog_start: far * f64::from(fog_start),
        fog_end: far,
        sky,
        sun,
        shadow,
        sky_plane: [1.0; 4],
        clouds_speed: 1.0,
        snow,
        ..Default::default()
    };
    (values, far)
}

/// The map's own weather.
pub(super) fn map_weather(hunt: &Hunt, area: &Area) -> MapWeather {
    let (values, far) = map_values(hunt, area);
    let fogs = area
        .rsc
        .fogs
        .iter()
        .map(|f| FogVolume {
            altitude: f64::from(f.y_begin * H_SCALE),
            poisonous: f.mortal != 0,
        })
        .collect();
    let waters = area
        .rsc
        .waters
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let (color, opacity) = look::map_water(area, i).unwrap_or_default();
            WaterInfo {
                level: f64::from(w.level as f32 * H_SCALE),
                color: color.map(f64::from),
                opacity: f64::from(opacity),
            }
        })
        .collect();
    MapWeather {
        values,
        view_distance: far,
        fogs,
        waters,
    }
}

fn ratio(a: f64, b: f64) -> f32 {
    if b > 0.0 {
        (a / b) as f32
    } else {
        1.0
    }
}

/// What the hunt view draws: the weather scripts made, against the map's.
/// The fog volumes go to the hunt, whose poison check reads them each tick.
pub(super) fn draw_weather(hunt: &mut Hunt, area: &Area, sky: Option<&WeatherDraw>) {
    hunt.fogs = sky.map(|d| {
        d.fogs
            .iter()
            .map(|f| (f.altitude as f32 / H_SCALE, f.poisonous))
            .collect()
    });
    let sky = sky.map(|d| {
        let map = map_values(hunt, area).0;
        let (v, m) = (&d.values, &map);
        Sky {
            fog: (v.fog_start as f32, v.fog_end as f32),
            clear_rgb: v.sky.map(|c| c as f32),
            sun: core::array::from_fn(|i| ratio(v.sun[i], m.sun[i])),
            shadow: core::array::from_fn(|i| ratio(v.shadow[i], m.shadow[i])),
            sky_plane: core::array::from_fn(|i| ratio(v.sky_plane[i], m.sky_plane[i])),
            clouds_speed: ratio(v.clouds_speed, m.clouds_speed),
            cover: v.cover as f32,
            rain: v.rain as f32,
            snow: v.snow as f32,
            flash: d.flash as f32,
            view_distance: d.view_distance.map(|v| v as f32),
            waters: d
                .waters
                .iter()
                .map(|w| (w.color.map(|c| c as f32), w.opacity as f32))
                .collect(),
        }
    });
    look::with(|l| l.sky = sky);
}

pub(super) fn strike(s: Strike) {
    let (x, z) = local(s.x, s.z);
    look::with(|l| {
        if l.bolts.len() < FRAME_BOLTS {
            l.bolts.push([x, z]);
        }
    });
}

pub(super) fn thunder(s: Strike) {
    look::with(|l| {
        if l.thunder.len() < FRAME_THUNDER {
            l.thunder.push(s.distance as f32);
        }
    });
}

/// The wind in the shared frame (the hunter's heading convention: C2RS's
/// wind blows along `[sin a, 0, -cos a]`). C2RS's wind drifts at random,
/// with no target: the targets are where it is.
pub(super) fn wind(hunt: &Hunt) -> WindInfo {
    let yaw = (f64::from(hunt.wind.alpha).to_degrees() - 90.0).rem_euclid(360.0);
    let speed = f64::from(hunt.wind.speed);
    WindInfo {
        yaw,
        speed,
        locked: hunt.wind.locked,
        target_yaw: yaw,
        target_speed: speed,
    }
}

pub(super) fn set_wind(hunt: &mut Hunt, change: WindChange) {
    match change {
        WindChange::Yaw(y) => hunt.wind.alpha = (y + 90.0).to_radians() as f32,
        WindChange::Speed(s) => hunt.wind.speed = s as f32,
        WindChange::Locked(l) => hunt.wind.locked = l,
    }
}

pub(super) fn hud_parts() -> Vec<HudPart> {
    look::HUD_PARTS
        .iter()
        .map(|&(name, description, movable)| HudPart {
            name,
            description,
            movable,
        })
        .collect()
}

pub(super) fn set_hud(name: &str, h: HudLook) {
    let h = look::HudLook {
        shown: h.shown,
        dx: h.dx as f32,
        dy: h.dy as f32,
        scale: h.scale as f32,
    };
    look::with(|l| {
        if h == look::HudLook::default() {
            l.hud.remove(name);
        } else {
            l.hud.insert(name.to_string(), h);
        }
    });
}

/// The hunt's menu (its exit prompt, as Esc opens it): opens or closes it
/// first; whether it is open. It does not open for a dead or leaving
/// hunter.
pub(super) fn hunt_menu(hunt: &mut Hunt, open: Option<bool>) -> bool {
    let is_open = hunt.show_exit() && hunt.health > 0;
    match open {
        Some(true) if !is_open && hunt.health > 0 && hunt.evacuation_seconds().is_none() => {
            hunt.paused = false;
            hunt.press_escape();
        }
        Some(false) if is_open => hunt.resume(),
        _ => {}
    }
    hunt.show_exit() && hunt.health > 0
}

/// Where a shared-frame point is on the screen of the last frame drawn.
pub(super) fn project(p: [f64; 3]) -> Option<(f64, f64)> {
    let cam = look::with(|l| l.camera)?;
    let (x, z) = local(p[0], p[2]);
    let (sx, sy) = cam.project([x, p[1] as f32, z])?;
    Some((f64::from(sx), f64::from(sy)))
}

/// The `key` event's name of a key, and SDL's scancode for it.
pub(super) fn key_name(k: KeyCode) -> Option<(String, i64)> {
    use KeyCode as K;
    let letters = [
        K::KeyA,
        K::KeyB,
        K::KeyC,
        K::KeyD,
        K::KeyE,
        K::KeyF,
        K::KeyG,
        K::KeyH,
        K::KeyI,
        K::KeyJ,
        K::KeyK,
        K::KeyL,
        K::KeyM,
        K::KeyN,
        K::KeyO,
        K::KeyP,
        K::KeyQ,
        K::KeyR,
        K::KeyS,
        K::KeyT,
        K::KeyU,
        K::KeyV,
        K::KeyW,
        K::KeyX,
        K::KeyY,
        K::KeyZ,
    ];
    if let Some(i) = letters.iter().position(|&l| l == k) {
        return Some((char::from(b'A' + i as u8).to_string(), 4 + i as i64));
    }
    let digits = [
        K::Digit1,
        K::Digit2,
        K::Digit3,
        K::Digit4,
        K::Digit5,
        K::Digit6,
        K::Digit7,
        K::Digit8,
        K::Digit9,
        K::Digit0,
    ];
    if let Some(i) = digits.iter().position(|&d| d == k) {
        return Some((((i + 1) % 10).to_string(), 30 + i as i64));
    }
    let f = [
        K::F1,
        K::F2,
        K::F3,
        K::F4,
        K::F5,
        K::F6,
        K::F7,
        K::F8,
        K::F9,
        K::F10,
        K::F11,
        K::F12,
    ];
    if let Some(i) = f.iter().position(|&x| x == k) {
        return Some((format!("F{}", i + 1), 58 + i as i64));
    }
    let pad = [
        K::Numpad1,
        K::Numpad2,
        K::Numpad3,
        K::Numpad4,
        K::Numpad5,
        K::Numpad6,
        K::Numpad7,
        K::Numpad8,
        K::Numpad9,
        K::Numpad0,
    ];
    if let Some(i) = pad.iter().position(|&x| x == k) {
        return Some((format!("Keypad {}", (i + 1) % 10), 89 + i as i64));
    }
    let (name, code) = match k {
        K::Enter => ("Return", 40),
        K::Escape => ("Escape", 41),
        K::Backspace => ("Backspace", 42),
        K::Tab => ("Tab", 43),
        K::Space => ("Space", 44),
        K::Minus => ("-", 45),
        K::Equal => ("=", 46),
        K::BracketLeft => ("[", 47),
        K::BracketRight => ("]", 48),
        K::Backslash => ("\\", 49),
        K::Semicolon => (";", 51),
        K::Quote => ("'", 52),
        K::Backquote => ("`", 53),
        K::Comma => (",", 54),
        K::Period => (".", 55),
        K::Slash => ("/", 56),
        K::CapsLock => ("CapsLock", 57),
        K::Insert => ("Insert", 73),
        K::Home => ("Home", 74),
        K::PageUp => ("PageUp", 75),
        K::Delete => ("Delete", 76),
        K::End => ("End", 77),
        K::PageDown => ("PageDown", 78),
        K::ArrowRight => ("Right", 79),
        K::ArrowLeft => ("Left", 80),
        K::ArrowDown => ("Down", 81),
        K::ArrowUp => ("Up", 82),
        K::NumpadDivide => ("Keypad /", 84),
        K::NumpadMultiply => ("Keypad *", 85),
        K::NumpadSubtract => ("Keypad -", 86),
        K::NumpadAdd => ("Keypad +", 87),
        K::NumpadEnter => ("Keypad Enter", 88),
        K::NumpadDecimal => ("Keypad .", 99),
        K::ControlLeft => ("Left Ctrl", 224),
        K::ShiftLeft => ("Left Shift", 225),
        K::AltLeft => ("Left Alt", 226),
        K::ControlRight => ("Right Ctrl", 228),
        K::ShiftRight => ("Right Shift", 229),
        K::AltRight => ("Right Alt", 230),
        _ => return None,
    };
    Some((name.to_string(), code))
}

/// A binding's name in the `key` event's terms (VK codes; 1 to 4 are the
/// mouse's buttons).
fn vk_name(vk: i32) -> Option<String> {
    match vk {
        0 => None,
        1 => Some("Mouse Left".into()),
        2 => Some("Mouse Right".into()),
        4 => Some("Mouse Middle".into()),
        // Shift, Ctrl and Alt bind either side.
        16 => Some("Left Shift".into()),
        17 => Some("Left Ctrl".into()),
        18 => Some("Left Alt".into()),
        _ => crate::keys::key_of(vk).and_then(key_name).map(|(n, _)| n),
    }
}

/// The player's keys for one of the game's actions (the HD edition's
/// names; `strafe`, `crouch` and `nextcall` are this edition's own). The
/// HD edition's `resupply`, `cameraroll`, `trophylock`, `trophydelete`,
/// `nextweapon` and `prevweapon` have no key here.
pub(super) fn binding(keys: &KeyMap, action: &str) -> (Option<String>, Option<String>) {
    let one = |vk: i32| (vk_name(vk), None);
    let fixed = |name: &str| (Some(name.to_string()), None);
    match action {
        "forward" => (vk_name(keys.forward), vk_name(keys.up)),
        "back" => (vk_name(keys.backward), vk_name(keys.down)),
        "left" => (vk_name(keys.strafe_left), vk_name(keys.left)),
        "right" => (vk_name(keys.strafe_right), vk_name(keys.right)),
        "run" => one(keys.run),
        "jump" => one(keys.jump),
        "fire" => one(keys.fire),
        "binoculars" => one(keys.binoculars),
        "weapon" => one(keys.show),
        "call" => one(keys.call),
        "strafe" => one(keys.strafe),
        "crouch" => one(keys.crouch),
        "map" => fixed("Tab"),
        "zoom" => (Some("=".into()), Some("-".into())),
        "nextcall" => one(keys.change_call),
        _ => match action
            .strip_prefix("slot")
            .and_then(|n| n.parse::<u8>().ok())
        {
            Some(n @ 1..=6) => fixed(&n.to_string()),
            _ => (None, None),
        },
    }
}

/// The game's keys a hunt holds (the signed-in player's).
pub(super) fn hunt_keys(hunt: &Hunt) -> KeyMap {
    hunt.room.options.keys
}

/// The default keys, for the menus.
pub(super) fn default_keys() -> KeyMap {
    c2_core::profile::default_keys()
}

/// Is key `name` held (names as the `key` event gives them, any case)?
pub(super) fn key_down(name: &str) -> bool {
    look::with(|l| l.held.keys.iter().any(|k| k.eq_ignore_ascii_case(name)))
}

pub(super) fn mouse() -> (f64, f64, bool, bool, bool) {
    look::with(|l| {
        let h = &l.held;
        (
            f64::from(h.mouse.0),
            f64::from(h.mouse.1),
            h.left,
            h.right,
            h.middle,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV file of 16-bit mono samples.
    fn wav(samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&22_050u32.to_le_bytes());
        b.extend_from_slice(&44_100u32.to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        b
    }

    #[test]
    fn a_frame_takes_a_bounded_number_of_bolts_thunder_and_sounds() {
        let s = Strike {
            x: 1000.0,
            z: -1000.0,
            distance: 3000.0,
        };
        let play = SoundPlay {
            name: "beep.wav".into(),
            path: Some("/mods/a/beep.wav".into()),
            wav: Some(wav(&[0, 1000, -1000]).into()),
            at: None,
            volume: 1.0,
            radius: 1000.0,
        };
        let mut played = 0;
        for _ in 0..100_000 {
            strike(s);
            thunder(s);
            played += usize::from(play_sound(&play));
        }
        // The sounds past the frame's limit are dropped, and say so.
        assert_eq!(played, FRAME_SOUNDS);
        let lens = look::with(|l| {
            let lens = (l.bolts.len(), l.thunder.len(), l.sounds.len());
            l.bolts.clear();
            l.thunder.clear();
            l.sounds.clear();
            lens
        });
        assert_eq!(lens, (FRAME_BOLTS, FRAME_THUNDER, FRAME_SOUNDS));
    }

    #[test]
    fn a_sound_is_decoded_once_and_the_decoded_stay_under_the_limit() {
        let play = |path: &str, samples: &[i16]| SoundPlay {
            name: "x.wav".into(),
            path: Some(path.into()),
            wav: Some(wav(samples).into()),
            at: None,
            volume: 1.0,
            radius: 1000.0,
        };
        assert!(play_sound(&play("/mods/a/x.wav", &[1, 2, 3])));
        // The same file again, its bytes read anew: decoded once.
        assert!(play_sound(&play("/mods/a/x.wav", &[1, 2, 3])));
        let sounds = look::with(|l| std::mem::take(&mut l.sounds));
        assert!(Arc::ptr_eq(&sounds[0].samples, &sounds[1].samples));
        // 100 bytes kept at most: 3 sounds of 40 bytes, the oldest goes.
        let mut d = Decoded::new(100);
        for i in 0..3_i16 {
            let path = PathBuf::from(format!("/mods/a/{i}.wav"));
            let bytes = wav(&[i; 20]);
            assert!(d.get(&path, || decode(&bytes)).is_some());
        }
        assert_eq!((d.by_path.len(), d.bytes), (2, 80));
        assert!(!d.by_path.contains_key(Path::new("/mods/a/0.wav")));
        // One larger than the limit is decoded but not kept, and the others
        // stay.
        let big = PathBuf::from("/mods/a/big.wav");
        let bytes = wav(&[9; 51]);
        assert_eq!(d.get(&big, || decode(&bytes)).map(|s| s.0.len()), Some(51));
        assert_eq!((d.by_path.len(), d.bytes), (2, 80));
        assert!(!d.by_path.contains_key(&big));
    }
}
