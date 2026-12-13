//! The API tables that need no hunt: `on`, `events`, `timer`, `json`,
//! `mod`, `mods` and `game`.

use std::rc::Rc;

use mlua::{Function, IntoLuaMulti, Lua, MultiValue, Table, Value};

use crate::host::Stage;
use crate::manifest::{EDITION, SCRIPT_API};
use crate::runtime::{script_error, Shared};

/// Largest file `mod.writeData` (and `mod.save`) writes.
const MAX_FILE: usize = 16 << 20;

/// Adds the tables to mod `m`'s environment; its `mod` table.
pub(crate) fn install(lua: &Lua, sh: &Rc<Shared>, m: usize, env: &Table) -> mlua::Result<Table> {
    let on = listen(lua, sh, m, false)?;
    env.raw_set("on", &on)?;
    env.raw_set("events", events(lua, sh, m, on)?)?;
    env.raw_set("timer", timer(lua, sh, m)?)?;
    env.raw_set("json", json(lua)?)?;
    env.raw_set("mods", mods(lua, sh, m)?)?;
    env.raw_set("game", game(lua, sh)?)?;
    let api = mod_table(lua, sh, m)?;
    env.raw_set("mod", &api)?;
    crate::hud::install(lua, sh, env)?;
    crate::sound::install(lua, sh, m, env)?;
    crate::keys::install(lua, sh, m, env)?;
    Ok(api)
}

/// `on` / `events.on` (`once`: `events.once`).
fn listen(lua: &Lua, sh: &Rc<Shared>, m: usize, once: bool) -> mlua::Result<Function> {
    let sh = Rc::clone(sh);
    lua.create_function(
        move |_, (event, handler, priority): (String, Function, Option<i64>)| {
            Ok(sh.listen(m, &event, handler, priority.unwrap_or(0), once))
        },
    )
}

fn events(lua: &Lua, sh: &Rc<Shared>, m: usize, on: Function) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set("on", on)?;
    t.raw_set("once", listen(lua, sh, m, true)?)?;
    let s = Rc::clone(sh);
    t.raw_set(
        "off",
        lua.create_function(move |_, id: i64| Ok(s.unlisten(m, id)))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "emit",
        lua.create_function(move |lua, (event, data): (String, Option<Table>)| {
            // The game's own events come from the game only: a mod cannot
            // make others hear a hit, a kill or a hunt that did not happen.
            if crate::runtime::EVENTS.contains(&event.as_str()) {
                return Err(script_error(
                    lua,
                    format!("events.emit: {event:?} is the game's own event"),
                ));
            }
            let e = match data {
                Some(d) => d,
                None => lua.create_table()?,
            };
            s.emit(&event, &e)?;
            Ok(e)
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "has",
        lua.create_function(move |_, event: String| Ok(s.has(&event)))?,
    )?;
    Ok(t)
}

fn timer(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for (name, every) in [("after", false), ("every", true)] {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |_, (seconds, f): (f64, Function)| {
                Ok(s.add_timer(m, seconds, every, f))
            })?,
        )?;
    }
    let s = Rc::clone(sh);
    t.raw_set(
        "cancel",
        lua.create_function(move |_, id: i64| Ok(s.cancel_timer(m, id)))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "now",
        lua.create_function(move |_, ()| Ok(s.clock_ms.get() as f64 / 1000.0))?,
    )?;
    Ok(t)
}

fn json(lua: &Lua) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set(
        "encode",
        lua.create_function(|lua, (v, pretty): (Value, Option<bool>)| {
            crate::json::encode(&v, pretty.unwrap_or(false))
                .map_err(|e| script_error(lua, format!("json.encode: {e}")))
        })?,
    )?;
    t.raw_set(
        "decode",
        lua.create_function(|lua, text: mlua::LuaString| {
            // Its values take several times the text, outside Lua's memory.
            if text.as_bytes().len() > crate::json::MAX_TEXT {
                return Ok((Value::Nil, Some(crate::json::TOO_LARGE.to_string())));
            }
            match crate::json::parse(&text.to_string_lossy()) {
                Ok(v) => Ok((crate::json::to_lua(lua, &v)?, None)),
                Err(e) => Ok((Value::Nil, Some(e))),
            }
        })?,
    )?;
    Ok(t)
}

fn mods(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    let s = Rc::clone(sh);
    t.raw_set(
        "get",
        lua.create_function(move |_, id: String| {
            let mods = s.mods.borrow();
            let api = mods
                .iter()
                .find(|slot| slot.info.id == id && slot.failed.is_none())
                .and_then(|slot| slot.api.clone());
            match api {
                Some(api) => api.raw_get::<Value>("exports"),
                None => Ok(Value::Nil),
            }
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "list",
        lua.create_function(move |lua, ()| {
            let out = lua.create_table()?;
            for (i, slot) in s.mods.borrow().iter().enumerate() {
                let info = &slot.info;
                let e = lua.create_table()?;
                e.raw_set("id", info.id.as_str())?;
                e.raw_set("name", info.name.as_str())?;
                e.raw_set("version", info.version.as_str())?;
                e.raw_set("author", info.author.as_str())?;
                e.raw_set("description", info.description.as_str())?;
                e.raw_set(
                    "games",
                    lua.create_sequence_from(info.games.iter().map(String::as_str))?,
                )?;
                e.raw_set("enabled", true)?;
                e.raw_set("scripted", true)?;
                e.raw_set("loaded", slot.failed.is_none())?;
                e.raw_set("files", crate::paths::list_all(&info.dir).len())?;
                e.raw_set(
                    "problems",
                    lua.create_sequence_from(slot.failed.iter().map(String::as_str))?,
                )?;
                out.raw_set(i + 1, e)?;
            }
            Ok(out)
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "has",
        lua.create_function(move |_, id: String| {
            Ok(s.mods.borrow().iter().any(|slot| slot.info.id == id))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "reload",
        lua.create_function(move |_, ()| {
            // While the mods load, a reload would load them again, which
            // would ask again: every frame, without end.
            if s.loading.get() {
                s.print(
                    m,
                    "mods.reload() is ignored while the mods load".into(),
                    false,
                );
            } else {
                s.reload.set(true);
            }
            Ok(())
        })?,
    )?;
    Ok(t)
}

fn game(lua: &Lua, sh: &Rc<Shared>) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    let s = Rc::clone(sh);
    t.raw_set(
        "id",
        lua.create_function(move |_, ()| s.host(|h| h.game().id))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "version",
        lua.create_function(move |_, ()| s.host(|h| h.game().version))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "platform",
        lua.create_function(move |_, ()| s.host(|h| h.game().platform))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "language",
        lua.create_function(move |_, ()| s.host(|h| h.game().language))?,
    )?;
    t.raw_set("apiVersion", lua.create_function(|_, ()| Ok(SCRIPT_API))?)?;
    t.raw_set("edition", lua.create_function(|_, ()| Ok(EDITION))?)?;
    let s = Rc::clone(sh);
    t.raw_set(
        "stage",
        lua.create_function(move |_, ()| s.host(|h| h.stage().name()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "inHunt",
        lua.create_function(move |_, ()| {
            s.host(|h| h.stage() == Stage::Hunt && h.player().is_some())
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "area",
        lua.create_function(move |_, ()| s.host(|h| h.area()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "paused",
        lua.create_function(move |_, ()| s.host(|h| h.paused()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set("dt", lua.create_function(move |_, ()| s.host(|h| h.dt()))?)?;
    let s = Rc::clone(sh);
    t.raw_set(
        "screen",
        lua.create_function(move |_, ()| s.host(|h| h.screen()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "shots",
        lua.create_function(move |_, ()| s.host(|h| h.shots()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "message",
        lua.create_function(move |_, (text, seconds): (String, Option<f64>)| {
            s.host(move |h| h.message(&text, seconds.unwrap_or(4.0)))
        })?,
    )?;
    // No script changes the game's definitions yet in this edition.
    t.raw_set(
        "changes",
        lua.create_function(|lua, ()| lua.create_table())?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "timeScale",
        lua.create_function(move |lua, factor: Option<f64>| {
            let factor = match factor {
                Some(f) if !f.is_finite() => {
                    return Err(script_error(lua, "game.timeScale takes a number"))
                }
                Some(f) => Some(f.clamp(0.05, 4.0)),
                None => None,
            };
            if let Some(f) = factor {
                s.time_scale.set(Some(f));
            }
            s.host(move |h| h.time_scale(factor))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "text",
        lua.create_function(move |_, (key, language): (String, Option<String>)| {
            if language.is_none() {
                if let Some(t) = s.texts.borrow().get(&key) {
                    return Ok(Some(t.clone()));
                }
            }
            s.host(move |h| h.text(&key, language.as_deref()))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "setText",
        lua.create_function(move |_, (key, text): (String, Option<String>)| {
            // The game's fonts have Latin-1 only.
            let text = text.map(|t| {
                t.chars()
                    .map(|c| if u32::from(c) < 256 { c } else { '?' })
                    .collect::<String>()
            });
            match &text {
                Some(t) => s.texts.borrow_mut().insert(key.clone(), t.clone()),
                None => s.texts.borrow_mut().remove(&key),
            };
            s.host(move |h| h.set_text(&key, text.as_deref()))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "project",
        lua.create_function(move |lua, (x, y, z): (f64, f64, f64)| {
            if ![x, y, z].iter().all(|v| v.is_finite()) {
                return Ok(MultiValue::new());
            }
            match s.host(move |h| h.project([x, y, z]))? {
                Some((sx, sy)) => (sx, sy).into_lua_multi(lua),
                None => Ok(MultiValue::new()),
            }
        })?,
    )?;
    Ok(t)
}

impl Shared {
    /// Undoes what scripts changed of the game's look, sound, speed and
    /// texts (they unload).
    pub(crate) fn undo(&self) -> mlua::Result<()> {
        self.weather_undo()?;
        self.hud_undo()?;
        self.ambience_undo()?;
        if self.time_scale.take().is_some() {
            self.host(|h| h.time_scale(Some(1.0)))?;
        }
        if self.wind_locked.take() {
            self.host(|h| h.set_wind(crate::host::WindChange::Locked(false)))?;
        }
        let texts = std::mem::take(&mut *self.texts.borrow_mut());
        for key in texts.into_keys() {
            self.host(move |h| h.set_text(&key, None))?;
        }
        Ok(())
    }
}

/// Mod `m`'s `mod` table.
fn mod_table(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Table> {
    let info = sh
        .mods
        .borrow()
        .get(m)
        .map(|s| s.info.clone())
        .ok_or_else(|| mlua::Error::runtime("no such mod"))?;
    let t = lua.create_table()?;
    t.raw_set("id", info.id.as_str())?;
    t.raw_set("name", info.name.as_str())?;
    t.raw_set("version", info.version.as_str())?;
    t.raw_set("exports", lua.create_table()?)?;
    let settings = lua.create_table()?;
    t.raw_set("settings", &settings)?;

    // Everything of the mod's in a folder of its own: `moddata/<id>/` holds
    // `save.json` (`mod.save`), `settings.json` and `data/`
    // (`mod.writeData`), so no two mods' names can meet.
    let own = sh.config.data_dir.join("moddata").join(&info.id);
    let save_name = "save.json";
    let settings_file = own.join("settings.json");
    let own_data = own.join("data");
    let dir = info.dir.clone();

    let d = own.clone();
    t.raw_set(
        "save",
        lua.create_function(move |lua, v: Value| {
            let text = match crate::json::encode(&v, true) {
                Ok(text) => text,
                Err(e) if e == crate::json::TOO_LARGE => {
                    return Ok((None, Some("mod.save: larger than 16 MB".to_string())));
                }
                Err(e) => return Err(script_error(lua, format!("mod.save: {e}"))),
            };
            if text.len() > MAX_FILE {
                return Ok((None, Some("mod.save: larger than 16 MB".to_string())));
            }
            Ok(
                match crate::paths::writable(&d, save_name)
                    .and_then(|f| std::fs::write(f, text).map_err(|e| e.to_string()))
                {
                    Ok(()) => (Some(true), None),
                    Err(e) => (None, Some(format!("mod.save: {e}"))),
                },
            )
        })?,
    )?;
    let d = own;
    t.raw_set(
        "load",
        lua.create_function(move |lua, ()| {
            let bytes = crate::paths::existing(&d, save_name).and_then(|f| std::fs::read(f).ok());
            match bytes.map(|b| crate::json::parse(&String::from_utf8_lossy(&b))) {
                Some(Ok(v)) => crate::json::to_lua(lua, &v),
                _ => Ok(Value::Nil),
            }
        })?,
    )?;
    let saved = std::fs::read(&settings_file)
        .ok()
        .and_then(|b| crate::json::parse(&String::from_utf8_lossy(&b)).ok());
    t.raw_set(
        "setting",
        lua.create_function(
            move |lua, (key, default, _opts): (String, Value, Option<Table>)| {
                let kept = saved
                    .as_ref()
                    .and_then(|s| s.get(&key))
                    .map(|v| crate::json::to_lua(lua, v))
                    .transpose()?
                    .filter(|v| same_kind(v, &default));
                let value = kept.unwrap_or(default);
                settings.raw_set(key, &value)?;
                Ok(value)
            },
        )?,
    )?;
    let d = dir.clone();
    t.raw_set(
        "read",
        lua.create_function(move |lua, path: String| {
            let Some(file) = crate::paths::existing(&d, &path).filter(|f| f.is_file()) else {
                return Ok((None, Some(format!("{path}: no such file in the mod"))));
            };
            match std::fs::read(file) {
                Ok(bytes) => Ok((Some(lua.create_string(bytes)?), None)),
                Err(e) => Ok((None, Some(format!("{path}: {e}")))),
            }
        })?,
    )?;
    let d = dir.clone();
    t.raw_set(
        "exists",
        lua.create_function(
            move |_, path: String| Ok(crate::paths::existing(&d, &path).is_some()),
        )?,
    )?;
    let d = dir;
    t.raw_set(
        "files",
        lua.create_function(move |lua, folder: Option<String>| {
            let folder = folder.filter(|f| !f.is_empty() && f != ".");
            lua.create_sequence_from(crate::paths::list(&d, folder.as_deref()))
        })?,
    )?;
    let d = own_data.clone();
    let limits = (sh.config.data_bytes, sh.config.data_files);
    t.raw_set(
        "writeData",
        lua.create_function(move |_, (name, text): (String, mlua::LuaString)| {
            Ok(match write_data(&d, &name, &text.as_bytes(), limits) {
                Ok(()) => (Some(true), None),
                Err(e) => (None, Some(format!("{name}: {e}"))),
            })
        })?,
    )?;
    let d = own_data.clone();
    t.raw_set(
        "readData",
        lua.create_function(move |lua, name: String| {
            match crate::paths::existing(&d, &name).and_then(|f| std::fs::read(f).ok()) {
                Some(bytes) => Ok(Some(lua.create_string(bytes)?)),
                None => Ok(None),
            }
        })?,
    )?;
    let d = own_data.clone();
    t.raw_set(
        "deleteData",
        lua.create_function(move |_, name: String| {
            Ok(crate::paths::deletable(&d, &name).is_some_and(|f| std::fs::remove_file(f).is_ok()))
        })?,
    )?;
    let d = own_data;
    t.raw_set(
        "dataFiles",
        lua.create_function(move |lua, ()| lua.create_sequence_from(crate::paths::list_all(&d)))?,
    )?;
    Ok(t)
}

/// `mod.writeData`: one file of the mod's data folder, within the limits:
/// [`MAX_FILE`] a file, and `(bytes, files)` the whole folder
/// ([`crate::Config::data_bytes`], [`crate::Config::data_files`]).
fn write_data(
    dir: &std::path::Path,
    name: &str,
    bytes: &[u8],
    (max_bytes, max_files): (u64, usize),
) -> Result<(), String> {
    if bytes.len() > MAX_FILE {
        return Err("larger than 16 MB".into());
    }
    // The limits come first: a refused write must not leave the folders it
    // would have made behind.
    let own = crate::paths::relative(name).map(|r| {
        r.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/")
    });
    let others: Vec<(String, u64)> = crate::paths::list_all_sized(dir)
        .into_iter()
        .filter(|(n, _)| Some(n) != own.as_ref())
        .collect();
    if others.len() >= max_files {
        return Err(format!(
            "the mod's data folder has {max_files} files already"
        ));
    }
    let used: u64 = others.iter().map(|(_, size)| size).sum();
    if used + bytes.len() as u64 > max_bytes {
        return Err(format!(
            "the mod's data folder would pass {max_bytes} bytes"
        ));
    }
    let file = crate::paths::writable(dir, name)?;
    std::fs::write(file, bytes).map_err(|e| e.to_string())
}

/// A saved setting is kept only while it has its default's type.
fn same_kind(a: &Value, b: &Value) -> bool {
    matches!(
        (a, b),
        (Value::Boolean(_), Value::Boolean(_))
            | (Value::String(_), Value::String(_))
            | (
                Value::Integer(_) | Value::Number(_),
                Value::Integer(_) | Value::Number(_)
            )
    )
}
