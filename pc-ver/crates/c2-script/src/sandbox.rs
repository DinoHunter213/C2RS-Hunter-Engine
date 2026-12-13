//! Each mod's environment: the safe parts of Lua's library (no `io`, no
//! `debug`, no `package`, `os` only for the clock and dates, `load` only
//! for text), `require` of the mod's own files, and the API tables, all
//! copies of its own.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use mlua::chunk::ChunkMode;
use mlua::{Function, Lua, Table, Value, Variadic};

use crate::runtime::{describe, script_error, Shared, MAX_LINE};
use crate::ScriptMod;

/// Base functions a mod gets as they are.
const BASE: &[&str] = &[
    "assert",
    "error",
    "getmetatable",
    "ipairs",
    "next",
    "pairs",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "select",
    "tonumber",
    "tostring",
    "type",
    "_VERSION",
];

/// Libraries a mod gets a copy of.
const LIBS: &[&str] = &["math", "string", "table", "utf8", "coroutine"];

/// `os` without the parts that reach the computer.
const OS: &[&str] = &["clock", "date", "difftime", "time"];

/// Builds every mod's environment and runs its main file, in order.
pub(crate) fn start(lua: &Lua, sh: &Rc<Shared>) {
    let prelude = match prelude(lua, sh) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!("scripts: the prelude failed: {}", describe(&e));
            return;
        }
    };
    if let Err(e) = crate::runtime::seed_random(lua, sh.config.seed) {
        tracing::warn!("scripts: seeding math.random: {}", describe(&e));
    }
    let count = sh.mods.borrow().len();
    for m in 0..count {
        if let Some(why) = problem(sh, m) {
            sh.fail(m, &why);
            continue;
        }
        match environment(lua, sh, m, &prelude) {
            Ok(env) => run_main(lua, sh, m, env),
            Err(e) => sh.fail(m, &describe(&e)),
        }
    }
}

/// Why mod `m` cannot run ([`crate::manifest::problem`], as the launcher
/// judges it): a required mod counts as not loading once it has stopped
/// (`failed` is set).
fn problem(sh: &Shared, m: usize) -> Option<String> {
    let mods = sh.mods.borrow();
    let infos: Vec<&ScriptMod> = mods.iter().map(|s| &s.info).collect();
    crate::manifest::problem(&infos, m, |j| mods[j].failed.is_some())
}

/// The prelude's table (`prelude.lua`).
fn prelude(lua: &Lua, sh: &Rc<Shared>) -> mlua::Result<Table> {
    let env = lua.create_table()?;
    let meta = lua.create_table()?;
    meta.raw_set("__index", lua.globals())?;
    env.set_metatable(Some(meta))?;
    let watch = Rc::clone(sh);
    env.raw_set(
        "expired",
        lua.create_function(move |_, ()| {
            Ok(watch
                .deadline
                .get()
                .is_some_and(|d| std::time::Instant::now() > d))
        })?,
    )?;
    lua.load(include_str!("prelude.lua"))
        .set_name("=c2-script prelude")
        .set_mode(ChunkMode::Text)
        .set_environment(env)
        .eval()
}

fn copy(lua: &Lua, t: &Table) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    for pair in t.pairs::<Value, Value>() {
        let (k, v) = pair?;
        out.raw_set(k, v)?;
    }
    Ok(out)
}

fn environment(lua: &Lua, sh: &Rc<Shared>, m: usize, prelude: &Table) -> mlua::Result<Table> {
    let g = lua.globals();
    let env = lua.create_table()?;
    for &name in BASE {
        env.raw_set(name, g.raw_get::<Value>(name)?)?;
    }
    for &name in ["pcall", "xpcall", "setmetatable"].iter() {
        env.raw_set(name, prelude.raw_get::<Function>(name)?)?;
    }
    for &name in LIBS {
        let lib = copy(lua, &g.raw_get::<Table>(name)?)?;
        if let Ok(extra) = prelude.raw_get::<Table>(name) {
            for pair in extra.pairs::<Value, Value>() {
                let (k, v) = pair?;
                lib.raw_set(k, v)?;
            }
        }
        if name == "coroutine" {
            lib.raw_set("resume", prelude.raw_get::<Function>("resume")?)?;
        }
        env.raw_set(name, lib)?;
    }
    let os = lua.create_table()?;
    let real_os: Table = g.raw_get("os")?;
    for &name in OS {
        os.raw_set(name, real_os.raw_get::<Value>(name)?)?;
    }
    env.raw_set("os", os)?;
    env.raw_set("_G", &env)?;
    env.raw_set("class", prelude.raw_get::<Function>("class")?)?;
    env.raw_set("inspect", prelude.raw_get::<Function>("inspect")?)?;
    env.raw_set("print", print(lua, sh, m)?)?;
    env.raw_set("load", load(lua, sh, m)?)?;
    env.raw_set("require", require(lua, sh, m)?)?;
    env.raw_set("collectgarbage", collectgarbage(lua)?)?;
    let loaded = lua.create_table()?;
    let api = crate::api::install(lua, sh, m, &env)?;
    crate::world::install(lua, sh, &env)?;
    crate::hunt::install(lua, sh, &env)?;
    crate::weather::install(lua, sh, &env)?;
    if let Some(slot) = sh.mods.borrow_mut().get_mut(m) {
        slot.env = Some(env.clone());
        slot.api = Some(api);
        slot.loaded = Some(loaded);
    }
    Ok(env)
}

fn run_main(lua: &Lua, sh: &Shared, m: usize, env: Table) {
    let (dir, main) = {
        let mods = sh.mods.borrow();
        let Some(slot) = mods.get(m) else { return };
        (slot.info.dir.clone(), slot.info.main.clone())
    };
    let Some(file) = crate::paths::existing(&dir, &main).filter(|f| f.is_file()) else {
        sh.fail(m, &format!("{main}: not a file of the mod"));
        return;
    };
    let code = match std::fs::read(file) {
        Ok(c) => c,
        Err(e) => {
            sh.fail(m, &format!("{main}: {e}"));
            return;
        }
    };
    if has_close_variable(&code) {
        sh.fail(m, &format!("{main}: {NO_CLOSE}"));
        return;
    }
    let f = lua
        .load(code)
        .set_name(format!("@{main}"))
        .set_mode(ChunkMode::Text)
        .set_environment(env)
        .into_function();
    match f {
        Ok(f) => {
            sh.call(m, &f, ());
        }
        Err(e) => sh.fail(m, &describe(&e)),
    }
}

/// `print`: one line, the values as `tostring` gives them, separated by
/// spaces. Only the start that is kept is copied ([`MAX_LINE`]).
fn print(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Function> {
    let sh = Rc::clone(sh);
    let tostring: Function = lua.globals().raw_get("tostring")?;
    lua.create_function(move |_, args: Variadic<Value>| {
        let mut line: Vec<u8> = Vec::new();
        let mut total = 0;
        for (i, v) in args.into_iter().enumerate() {
            let s = tostring.call::<mlua::LuaString>(v)?;
            let bytes = s.as_bytes();
            let part: &[u8] = &bytes;
            let sep: &[u8] = if i > 0 { b" " } else { b"" };
            total += sep.len() + part.len();
            for b in [sep, part] {
                // A few bytes past the limit, so the cut can find where a
                // character starts.
                let room = (MAX_LINE + 4).saturating_sub(line.len());
                line.extend_from_slice(&b[..b.len().min(room)]);
            }
        }
        let text = String::from_utf8_lossy(&line).into_owned();
        sh.print_cut(m, text, total, false);
        Ok(())
    })
}

/// `load`: text only; the chunk runs in the mod's environment unless
/// another is given.
fn load(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Function> {
    let sh = Rc::clone(sh);
    lua.create_function(
        move |lua, (text, name, _mode, env): (Value, Option<String>, Value, Option<Table>)| {
            let Value::String(text) = text else {
                return Ok((Value::Nil, Some("load: only text is accepted".to_string())));
            };
            if has_close_variable(&text.as_bytes()) {
                return Ok((Value::Nil, Some(format!("load: {NO_CLOSE}"))));
            }
            let env = match env {
                Some(e) => e,
                None => own_env(&sh, m)?,
            };
            let name = name.map_or_else(|| "=(load)".to_string(), |n| format!("={n}"));
            match lua
                .load(text.as_bytes().to_vec())
                .set_name(name)
                .set_mode(ChunkMode::Text)
                .set_environment(env)
                .into_function()
            {
                Ok(f) => Ok((Value::Function(f), None)),
                Err(e) => Ok((Value::Nil, Some(describe(&e)))),
            }
        },
    )
}

fn own_env(sh: &Shared, m: usize) -> mlua::Result<Table> {
    sh.mods
        .borrow()
        .get(m)
        .and_then(|s| s.env.clone())
        .ok_or_else(|| mlua::Error::runtime("the mod has no environment"))
}

/// `require`: `"util"` is `util.lua`, `"ai.raptor"` `ai/raptor.lua` or
/// `ai/raptor/init.lua`, `"@othermod/name"` a module of another enabled
/// mod. Each runs once, in the requiring mod's environment.
fn require(lua: &Lua, sh: &Rc<Shared>, m: usize) -> mlua::Result<Function> {
    let sh = Rc::clone(sh);
    let loading: RefCell<HashSet<String>> = RefCell::default();
    lua.create_function(move |lua, name: String| {
        let loaded = sh
            .mods
            .borrow()
            .get(m)
            .and_then(|s| s.loaded.clone())
            .ok_or_else(|| mlua::Error::runtime("the mod has no modules"))?;
        let have: Value = loaded.raw_get(name.as_str())?;
        if !have.is_nil() {
            return Ok(have);
        }
        if loading.borrow().contains(&name) {
            return Err(script_error(
                lua,
                format!("require {name:?}: it requires itself"),
            ));
        }
        let (owner, module) = match name.strip_prefix('@') {
            Some(rest) => {
                let (id, module) = rest.split_once('/').ok_or_else(|| {
                    script_error(lua, format!("require {name:?}: use \"@modid/module\""))
                })?;
                let other = sh.mods.borrow().iter().position(|s| s.info.id == id);
                let other = other.ok_or_else(|| {
                    script_error(lua, format!("require {name:?}: no enabled mod {id}"))
                })?;
                (other, module.to_string())
            }
            None => (m, name.clone()),
        };
        let dir = sh.mods.borrow()[owner].info.dir.clone();
        let base = module.replace('.', "/");
        let found = [format!("{base}.lua"), format!("{base}/init.lua")]
            .into_iter()
            .find_map(|p| {
                let file = crate::paths::existing(&dir, &p).filter(|f| f.is_file())?;
                Some((p, file))
            });
        let Some((path, file)) = found else {
            return Err(script_error(
                lua,
                format!("require {name:?}: no {base}.lua"),
            ));
        };
        let code = std::fs::read(file).map_err(|e| script_error(lua, format!("{path}: {e}")))?;
        if has_close_variable(&code) {
            return Err(script_error(lua, format!("{path}: {NO_CLOSE}")));
        }
        let chunk = if owner == m {
            format!("@{path}")
        } else {
            format!("@{}/{path}", sh.mod_id(owner))
        };
        let f = lua
            .load(code)
            .set_name(chunk)
            .set_mode(ChunkMode::Text)
            .set_environment(own_env(&sh, m)?)
            .into_function()?;
        loading.borrow_mut().insert(name.clone());
        let r = f.call::<Value>(name.as_str());
        loading.borrow_mut().remove(&name);
        let v = match r? {
            Value::Nil => Value::Boolean(true),
            v => v,
        };
        loaded.raw_set(name.as_str(), &v)?;
        Ok(v)
    })
}

/// `collectgarbage`: `"count"` (KB), `"step"` and `"collect"` only.
fn collectgarbage(lua: &Lua) -> mlua::Result<Function> {
    lua.create_function(
        |lua, opt: Option<String>| match opt.as_deref().unwrap_or("count") {
            "count" => Ok(lua.used_memory() as f64 / 1024.0),
            "step" => lua.gc_step().map(|_| 0.0),
            "collect" => lua.gc_collect().map(|()| 0.0),
            other => Err(script_error(
                lua,
                format!("collectgarbage({other:?}) is not allowed"),
            )),
        },
    )
}

/// Why a chunk with a to-be-closed variable is refused.
const NO_CLOSE: &str = "<close> variables are not allowed in script mods";

/// Whether Lua code declares a to-be-closed variable (`local x <close> =
/// ...`). Its `__close` runs while an error unwinds, and when the error is
/// the watchdog's (or the variable is in a coroutine the watchdog stopped),
/// Lua runs it with its hooks still off, where nothing stops a loop. Only
/// such variables run `__close`, so a mod without them cannot hang the game
/// that way. Strings and comments are skipped; `<const>` is allowed.
fn has_close_variable(src: &[u8]) -> bool {
    #[derive(PartialEq)]
    enum Tok<'a> {
        Name(&'a [u8]),
        Punct(u8),
        Other,
    }
    // `[[`, `[==[` ...: the number of `=`, if a long bracket opens at `i`.
    let long_open = |i: usize| -> Option<usize> {
        let n = src[i + 1..].iter().take_while(|&&c| c == b'=').count();
        (src.get(i + 1 + n) == Some(&b'[')).then_some(n)
    };
    // Past the long bracket of level `n` whose body starts at `i`.
    let long_end = |mut i: usize, n: usize| -> usize {
        while i < src.len() {
            if src[i] == b']'
                && src[i + 1..].iter().take(n).all(|&c| c == b'=')
                && src.get(i + 1 + n) == Some(&b']')
            {
                return i + n + 2;
            }
            i += 1;
        }
        src.len()
    };
    let mut toks = Vec::new();
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if src[i..].starts_with(b"--") {
            i += 2;
            match (src.get(i) == Some(&b'[')).then(|| long_open(i)).flatten() {
                Some(n) => i = long_end(i + n + 2, n),
                None => {
                    while i < src.len() && src[i] != b'\n' {
                        i += 1;
                    }
                }
            }
        } else if c == b'"' || c == b'\'' {
            i += 1;
            while i < src.len() && src[i] != c && src[i] != b'\n' {
                i += if src[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            toks.push(Tok::Other);
        } else if c == b'[' && long_open(i).is_some() {
            let n = long_open(i).unwrap_or(0);
            i = long_end(i + n + 2, n);
            toks.push(Tok::Other);
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let start = i;
            while i < src.len() && (src[i].is_ascii_alphanumeric() || src[i] == b'_') {
                i += 1;
            }
            toks.push(Tok::Name(&src[start..i]));
        } else if c.is_ascii_digit() {
            while i < src.len() && (src[i].is_ascii_alphanumeric() || src[i] == b'.') {
                i += 1;
            }
            toks.push(Tok::Other);
        } else {
            // `<=`, `<<`, `>=`, `>>` are not the brackets of an attribute.
            let two = src
                .get(i + 1)
                .is_some_and(|&d| matches!((c, d), (b'<' | b'>', b'=' | b'<' | b'>')));
            toks.push(if two { Tok::Other } else { Tok::Punct(c) });
            i += if two { 2 } else { 1 };
        }
    }
    // `local NAME [<attr>] {, NAME [<attr>]}`
    let mut k = 0;
    while k < toks.len() {
        if toks[k] == Tok::Name(b"local") && toks.get(k + 1) != Some(&Tok::Name(b"function")) {
            k += 1;
            while matches!(toks.get(k), Some(Tok::Name(_))) {
                k += 1;
                if toks.get(k) == Some(&Tok::Punct(b'<')) {
                    if toks.get(k + 1) == Some(&Tok::Name(b"close"))
                        && toks.get(k + 2) == Some(&Tok::Punct(b'>'))
                    {
                        return true;
                    }
                    k += 3;
                }
                if toks.get(k) != Some(&Tok::Punct(b',')) {
                    break;
                }
                k += 1;
            }
        } else {
            k += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_variables_are_found_and_nothing_else() {
        for src in [
            "local x <close> = f()",
            "local a, b <const>, c<close> = 1, 2, f()",
            "do\n  local\n  x\n  <\n  close\n  > = f()\nend",
            "local s = '<close>' local x <close> = f()",
        ] {
            assert!(has_close_variable(src.as_bytes()), "{src}");
        }
        for src in [
            "local x <const> = 1",
            "local s = 'local x <close> = f()'",
            "local s = [==[ local x <close> = f() ]==]",
            "-- local x <close> = f()\nlocal y = 1",
            "--[[ local x <close> = f() ]] local y = 1",
            "local close = 1 print(a < close, close > b, a <close> b)",
            "local function close() end local x = a <= close",
            "local s = \"a\\\"local x <close>\"",
        ] {
            assert!(!has_close_variable(src.as_bytes()), "{src}");
        }
    }
}
