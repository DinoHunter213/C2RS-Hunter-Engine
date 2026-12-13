//! The weather: `weather` (presets, fades, rain, snow, lightning, the
//! cloud cover, strikes), `world.weather` (the map's values as drawn) and
//! `world.wind`.
//!
//! The weather belongs to the loaded map: it starts as the map's own at
//! each hunt, and nothing changes in the game until a script changes it.
//! Every value fades on its own, in game time (the tick), so a fade, a
//! random strike and its thunder happen on the same tick in every run.

use std::rc::Rc;

use mlua::{
    IntoLua, IntoLuaMulti, Lua, MetaMethod, MultiValue, Table, UserData, UserDataMethods, Value,
};

use crate::host::{
    FogVolume, MapWeather, Rgb, Strike, WaterInfo, WeatherDraw, WeatherValues, WindChange,
};
use crate::runtime::{script_error, Shared, TICK_MS};
use crate::world::{shared, within, MAP_SIZE};

mod api;

pub(crate) use api::install;

/// The presets, in the order `weather.presets()` lists them.
pub(crate) const PRESETS: &[&str] = &[
    "map", "clear", "overcast", "fog", "rain", "storm", "snow", "blizzard",
];

/// How many numbers [`WeatherValues`] holds.
const N: usize = 20;

/// Sound travels 343 m a second; 128 units are a metre.
const SOUND_SPEED: f64 = 343.0 * 128.0;

/// How long a strike's flash lasts, ms.
const FLASH_MS: u64 = 350;

/// The farthest fog (units).
const FOG_MAX: f64 = 1_000_000.0;

/// The view distance's limits (units).
const VIEW_MIN: f64 = 512.0;
const VIEW_MAX: f64 = 58368.0;

/// Random strikes: from about 100 m to 3 km away, units.
const STRIKE_NEAR: f64 = 12_800.0;
const STRIKE_FAR: f64 = 384_000.0;

/// The most strikes in one tick: more are refused, so a loop of strikes
/// cannot flood the game's drawing and sound.
const MAX_STRIKES: u32 = 4;
/// The most thunder on its way; a strike past that is not heard.
const MAX_THUNDER: usize = 256;

fn to_array(v: &WeatherValues) -> [f64; N] {
    let mut a = [0.0; N];
    a[0] = v.fog_start;
    a[1] = v.fog_end;
    a[2..5].copy_from_slice(&v.sky);
    a[5..8].copy_from_slice(&v.sun);
    a[8..11].copy_from_slice(&v.shadow);
    a[11..15].copy_from_slice(&v.sky_plane);
    a[15] = v.clouds_speed;
    a[16] = v.cover;
    a[17] = v.rain;
    a[18] = v.snow;
    a[19] = v.lightning;
    a
}

fn from_array(a: &[f64; N]) -> WeatherValues {
    WeatherValues {
        fog_start: a[0],
        fog_end: a[1],
        sky: [a[2], a[3], a[4]],
        sun: [a[5], a[6], a[7]],
        shadow: [a[8], a[9], a[10]],
        sky_plane: [a[11], a[12], a[13], a[14]],
        clouds_speed: a[15],
        cover: a[16],
        rain: a[17],
        snow: a[18],
        lightning: a[19],
    }
}

/// A value's name in scripts, and where it sits in the array.
fn slots(name: &str) -> Option<std::ops::Range<usize>> {
    Some(match name {
        "fogStart" => 0..1,
        "fogEnd" => 1..2,
        "skyColor" => 2..5,
        "sunColor" => 5..8,
        "shadowColor" => 8..11,
        "skyPlaneColor" => 11..15,
        "cloudsSpeed" => 15..16,
        "cover" => 16..17,
        "rain" => 17..18,
        "snow" => 18..19,
        "lightning" => 19..20,
        _ => return None,
    })
}

/// The values' names, in a table's order.
const NAMES: &[&str] = &[
    "fogStart",
    "fogEnd",
    "skyColor",
    "sunColor",
    "shadowColor",
    "skyPlaneColor",
    "cloudsSpeed",
    "cover",
    "rain",
    "snow",
    "lightning",
];

/// A value's limits.
fn clamp(i: usize, v: f64) -> f64 {
    match i {
        0 | 1 => v.clamp(0.0, FOG_MAX),
        2..=14 | 16..=18 => v.clamp(0.0, 1.0),
        15 => v.clamp(0.0, 20.0),
        _ => v.clamp(0.0, 60.0),
    }
}

fn lum(c: Rgb) -> f64 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn times(c: Rgb, k: [f64; 3]) -> Rgb {
    [
        (c[0] * k[0]).min(1.0),
        (c[1] * k[1]).min(1.0),
        (c[2] * k[2]).min(1.0),
    ]
}

/// The map's sky made grey, `k` times as bright.
fn grey(c: Rgb, k: f64) -> Rgb {
    let l = (lum(c) * k).min(1.0);
    [l, l, l]
}

/// The `map` preset: the map's own weather, with no rain, cover or
/// lightning (and its own snow).
fn map_preset(m: &WeatherValues) -> WeatherValues {
    WeatherValues {
        rain: 0.0,
        lightning: 0.0,
        cover: 0.0,
        ..*m
    }
}

/// A preset, made from the map's own weather `m` (a night map stays a
/// night map).
pub(crate) fn preset(name: &str, m: &WeatherValues) -> Option<WeatherValues> {
    let clear = WeatherValues {
        rain: 0.0,
        snow: 0.0,
        lightning: 0.0,
        cover: 0.0,
        ..*m
    };
    let l = lum(m.sky);
    // A cold white-grey, as bright as the map's sky.
    let cold = [l * 0.95, l, (l * 1.1).min(1.0)];
    Some(match name {
        "map" => map_preset(m),
        "clear" => clear,
        "overcast" => WeatherValues {
            sky: mix(m.sky, grey(m.sky, 0.85), 0.6),
            sun: times(m.sun, [0.75; 3]),
            shadow: times(m.shadow, [0.9; 3]),
            fog_start: m.fog_start * 0.85,
            fog_end: m.fog_end * 0.85,
            clouds_speed: m.clouds_speed * 1.3,
            cover: 0.6,
            ..clear
        },
        "fog" => WeatherValues {
            sky: mix(m.sky, grey(m.sky, 1.0), 0.5),
            sun: times(m.sun, [0.85; 3]),
            shadow: times(m.shadow, [0.95; 3]),
            fog_start: 0.0,
            fog_end: m.fog_end * 0.35,
            cover: 1.0,
            ..clear
        },
        "rain" => WeatherValues {
            sky: mix(m.sky, grey(m.sky, 0.6), 0.8),
            sun: times(m.sun, [0.6; 3]),
            shadow: times(m.shadow, [0.75; 3]),
            fog_start: m.fog_start * 0.6,
            fog_end: m.fog_end * 0.65,
            clouds_speed: m.clouds_speed * 2.0,
            cover: 0.75,
            rain: 0.7,
            ..clear
        },
        "storm" => WeatherValues {
            sky: mix(m.sky, grey(m.sky, 0.4), 0.9),
            sun: times(m.sun, [0.45; 3]),
            shadow: times(m.shadow, [0.6; 3]),
            fog_start: m.fog_start * 0.45,
            fog_end: m.fog_end * 0.5,
            clouds_speed: m.clouds_speed * 3.0,
            cover: 0.95,
            rain: 1.0,
            lightning: 6.0,
            ..clear
        },
        "snow" => WeatherValues {
            sky: mix(m.sky, cold, 0.7),
            sun: times(m.sun, [0.85, 0.9, 1.0]),
            shadow: times(m.shadow, [0.9, 0.95, 1.05]),
            fog_start: m.fog_start * 0.75,
            fog_end: m.fog_end * 0.75,
            cover: 0.7,
            snow: 0.6,
            ..clear
        },
        "blizzard" => WeatherValues {
            sky: mix(m.sky, cold, 0.85),
            sun: times(m.sun, [0.65, 0.7, 0.8]),
            shadow: times(m.shadow, [0.8; 3]),
            fog_start: m.fog_start * 0.15,
            fog_end: m.fog_end * 0.3,
            clouds_speed: m.clouds_speed * 2.5,
            cover: 1.0,
            snow: 1.0,
            ..clear
        },
        _ => return None,
    })
}

/// One value on its way: from `from` at `start` to `to` in `len` ms.
#[derive(Debug, Clone, Copy)]
struct Fade {
    from: f64,
    to: f64,
    start: u64,
    len: u64,
}

impl Fade {
    fn at(v: f64) -> Self {
        Self {
            from: v,
            to: v,
            start: 0,
            len: 0,
        }
    }

    fn value(&self, now: u64) -> f64 {
        let t = now.saturating_sub(self.start);
        if t >= self.len {
            self.to
        } else {
            self.from + (self.to - self.from) * t as f64 / self.len as f64
        }
    }

    fn left_ms(&self, now: u64) -> u64 {
        (self.start + self.len).saturating_sub(now)
    }
}

/// The weather of one hunt.
pub(crate) struct State {
    /// The hunt it belongs to ([`Shared::hunt`]).
    hunt: u32,
    map: MapWeather,
    preset: String,
    fades: [Fade; N],
    fogs: Vec<FogVolume>,
    waters: Vec<WaterInfo>,
    /// A script changed something: the game draws this weather.
    active: bool,
    /// The last strike's flash: when, how strong.
    flash: Option<(u64, f64)>,
    /// Thunder on its way: when it is heard.
    thunder: Vec<(u64, Strike)>,
    /// The tick of the last strike and how many it had.
    strikes: (u64, u32),
    rng: u64,
}

impl State {
    fn new(hunt: u32, map: MapWeather, seed: i64) -> Self {
        let values = map_preset(&map.values);
        let a = to_array(&values);
        Self {
            hunt,
            preset: "map".into(),
            fades: a.map(Fade::at),
            fogs: map.fogs.clone(),
            waters: map.waters.clone(),
            map,
            active: false,
            flash: None,
            thunder: Vec::new(),
            strikes: (0, 0),
            // Never zero, the same for the same hunt.
            rng: (seed as u64 ^ 0x9E37_79B9_7F4A_7C15) | 1,
        }
    }

    fn values(&self, now: u64) -> WeatherValues {
        from_array(&self.fades.map(|f| f.value(now)))
    }

    fn target(&self) -> WeatherValues {
        from_array(&self.fades.map(|f| f.to))
    }

    fn fade_left(&self, now: u64) -> f64 {
        self.fades.iter().map(|f| f.left_ms(now)).max().unwrap_or(0) as f64 / 1000.0
    }

    /// Fades the values in `to` (by index) over `seconds`.
    fn fade(&mut self, now: u64, to: impl IntoIterator<Item = (usize, f64)>, seconds: f64) {
        let len = (seconds.max(0.0) * 1000.0).round() as u64;
        for (i, v) in to {
            let from = self.fades[i].value(now);
            self.fades[i] = Fade {
                from,
                to: clamp(i, v),
                start: now,
                len,
            };
        }
        self.active = true;
    }

    /// A number from 0 to 1 (xorshift64*).
    fn random(&mut self) -> f64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let r = self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (r >> 11) as f64 / (1u64 << 53) as f64
    }

    /// What the game draws now.
    fn draw(&self, now: u64, view: Option<f64>) -> WeatherDraw {
        let mut v = self.values(now);
        // Rain on a bright sky brings a darker, greyer, wetter light, and
        // rain and snow clouds of their own.
        let k = v.rain * lum(v.sky);
        if k > 0.0 {
            v.sun = times(v.sun, [1.0 - 0.3 * k; 3]);
            v.shadow = times(v.shadow, [1.0 - 0.15 * k; 3]);
            v.sky = mix(v.sky, grey(v.sky, 0.75), 0.4 * k);
        }
        v.cover = v.cover.max(0.6 * v.rain).max(0.5 * v.snow);
        let flash = match self.flash {
            Some((at, strength)) if now < at + FLASH_MS => {
                strength * (1.0 - (now - at) as f64 / FLASH_MS as f64)
            }
            _ => 0.0,
        };
        if flash > 0.0 {
            let up = |c: Rgb| mix(c, [1.0; 3], 0.7 * flash);
            v.sky = up(v.sky);
            v.sun = up(v.sun);
            v.shadow = up(v.shadow);
        }
        WeatherDraw {
            values: v,
            view_distance: view,
            fogs: self.fogs.clone(),
            waters: self.waters.clone(),
            flash,
        }
    }
}

impl Shared {
    /// This hunt's weather; `None` outside a hunt.
    fn weather_state(&self) -> mlua::Result<Option<std::cell::RefMut<'_, State>>> {
        let hunt = self.hunt.get();
        let stale = self
            .weather
            .borrow()
            .as_ref()
            .is_none_or(|w| w.hunt != hunt);
        if stale {
            let Some(map) = self.host(|h| h.map_weather())? else {
                return Ok(None);
            };
            let mut st = State::new(hunt, map, self.hunt_seed.get());
            // The view distance a script set lasts for later hunts.
            st.active = self.view_distance.get().is_some();
            *self.weather.borrow_mut() = Some(st);
            if self.view_distance.get().is_some() {
                self.draw_weather()?;
            }
        }
        Ok(std::cell::RefMut::filter_map(self.weather.borrow_mut(), |w| w.as_mut()).ok())
    }

    /// Tells the game what to draw now.
    fn draw_weather(&self) -> mlua::Result<()> {
        let now = self.clock_ms.get();
        let draw = match self.weather.borrow().as_ref() {
            Some(w) if w.active && w.hunt == self.hunt.get() => {
                Some(w.draw(now, self.view_distance.get()))
            }
            _ => None,
        };
        self.host(move |h| h.draw_weather(draw.as_ref()))
    }

    /// A strike at `x`, `z` now: its flash, its bolt, and its thunder
    /// after the sound's way. `None` outside a hunt, or past
    /// [`MAX_STRIKES`] this tick.
    fn strike(&self, x: f64, z: f64) -> mlua::Result<Option<Strike>> {
        let Some(p) = self.host(|h| h.player())? else {
            return Ok(None);
        };
        let distance = (x - p.pos[0]).hypot(z - p.pos[2]);
        let s = Strike { x, z, distance };
        let now = self.clock_ms.get();
        {
            let Some(mut w) = self.weather_state()? else {
                return Ok(None);
            };
            let n = if w.strikes.0 == now { w.strikes.1 } else { 0 };
            if n >= MAX_STRIKES {
                return Ok(None);
            }
            w.strikes = (now, n + 1);
            let strength = (1.2 - distance / 150_000.0).clamp(0.25, 1.0);
            w.flash = Some((now, strength));
            let delay = ((distance / SOUND_SPEED) * 1000.0).round() as u64;
            if w.thunder.len() < MAX_THUNDER {
                w.thunder.push((now.saturating_add(delay.max(TICK_MS)), s));
            }
            w.active = true;
        }
        self.host(move |h| h.strike(s))?;
        self.draw_weather()?;
        Ok(Some(s))
    }

    /// One tick of the weather: fades, the flash, random strikes and the
    /// thunder that is due. Nothing when no script changed the weather.
    pub(crate) fn weather_tick(&self) -> mlua::Result<()> {
        let now = self.clock_ms.get();
        let (fading, strike, thunder) = {
            let mut guard = self.weather.borrow_mut();
            let Some(w) = guard.as_mut() else {
                return Ok(());
            };
            if !w.active || w.hunt != self.hunt.get() {
                return Ok(());
            }
            // Ticks that change what is drawn: a fade or the flash, up to
            // the tick it ends on.
            let fading = w
                .fades
                .iter()
                .any(|f| f.len > 0 && now < f.start + f.len + TICK_MS)
                || w.flash.is_some_and(|(at, _)| now < at + FLASH_MS + TICK_MS);
            let lightning = w.fades[19].value(now);
            // Strikes a minute; a minute has 6000 ticks.
            let strike = if lightning > 0.0 && w.random() < lightning / 6000.0 {
                let yaw = w.random() * std::f64::consts::TAU;
                let r = w.random();
                // Mostly a few hundred metres to two kilometres.
                let d = STRIKE_NEAR + (STRIKE_FAR - STRIKE_NEAR) * r * r;
                Some((yaw, d))
            } else {
                None
            };
            let (due, rest): (Vec<_>, Vec<_>) = w.thunder.drain(..).partition(|(t, _)| *t <= now);
            w.thunder = rest;
            (fading, strike, due)
        };
        for (_, s) in thunder {
            self.host(move |h| h.thunder(s))?;
        }
        if let Some((yaw, d)) = strike {
            if let Some(p) = self.host(|h| h.player())? {
                let (x, z) = (p.pos[0] + d * yaw.sin(), p.pos[2] - d * yaw.cos());
                self.strike(x, z)?;
                return Ok(());
            }
        }
        if fading {
            self.draw_weather()?;
        }
        Ok(())
    }

    /// A script changed this hunt's weather.
    pub(crate) fn weather_active(&self) -> bool {
        self.weather
            .borrow()
            .as_ref()
            .is_some_and(|w| w.active && w.hunt == self.hunt.get())
    }

    /// A new hunt: its map's own weather, with the view distance a script
    /// set.
    pub(crate) fn weather_new_hunt(&self) -> mlua::Result<()> {
        if self.view_distance.get().is_some() {
            self.weather_state()?;
            Ok(())
        } else {
            self.host(|h| h.draw_weather(None))
        }
    }

    /// The weather and the view distance scripts set end (the scripts
    /// unload).
    pub(crate) fn weather_undo(&self) -> mlua::Result<()> {
        let was = self.weather.borrow_mut().take().is_some_and(|w| w.active);
        let view = self.view_distance.take().is_some();
        if was || view {
            self.host(|h| h.draw_weather(None))?;
        }
        Ok(())
    }
}
