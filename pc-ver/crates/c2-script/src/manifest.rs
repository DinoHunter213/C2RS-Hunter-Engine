//! A script mod's folder and its `mod.json` (the HD edition's mod format:
//! `name`, `version`, `author`, `description`, `games`, `main`, `api`,
//! `requires`, `optional`).

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The script API this runtime implements (`Herbivores/api/script-api-1.json`).
pub const SCRIPT_API: i64 = 1;

/// The edition of The Herbivores Project this is (`game.edition()`; the
/// HD edition's is `hd`).
pub const EDITION: &str = "classic";

/// The HD edition's API whose core script API 1 is (`from_hd_api`): a
/// `mod.json` asking for this or less runs if it keeps to the core.
pub const HD_API: i64 = 8;

#[derive(Debug, thiserror::Error)]
pub enum ModError {
    #[error("{0}: not a folder")]
    NotAFolder(PathBuf),
    #[error("{0}: mod.json: {1}")]
    Json(PathBuf, String),
    #[error("{0}: no {1} (not a script mod)")]
    NoMain(PathBuf, String),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("{0}: the folder's name makes no mod id (letters, digits, `-`, `_` or `.`, not starting with `.`)")]
    BadId(PathBuf),
}

/// Longest mod id, in characters.
pub const MAX_ID: usize = 64;

/// A mod's id from its folder's name, safe as a folder name on every
/// system (its data goes to `moddata/<id>/`): letters, digits, `-`, `_` and
/// `.` are kept and anything else becomes `_`, cut to [`MAX_ID`]
/// characters. Trailing dots go (Windows drops them), and a name Windows
/// reserves for a device before its first dot (`CON`, `nul.txt`, `COM1` ...)
/// gets a `_` in front. `None` for a name that is empty or starts with `.`
/// (also `.` and `..`).
pub fn mod_id(name: &str) -> Option<String> {
    let safe = |s: &str| -> String {
        let cut: String = s.chars().take(MAX_ID).collect();
        cut.trim_end_matches(['.', ' ']).to_string()
    };
    let mut id = safe(
        &name
            .chars()
            .take(MAX_ID)
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>(),
    );
    if reserved(id.split('.').next().unwrap_or_default()) {
        id = safe(&format!("_{id}"));
    }
    (!id.is_empty() && !id.starts_with('.')).then_some(id)
}

/// A device name Windows reserves, in any case: no file or folder may have
/// it (with or without an extension).
fn reserved(stem: &str) -> bool {
    let s = stem.to_ascii_uppercase();
    matches!(s.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((s.starts_with("COM") || s.starts_with("LPT"))
            && s.len() == 4
            && matches!(s.as_bytes()[3], b'1'..=b'9'))
}

/// What a mod asks for in `"api"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ApiLevel {
    /// Nothing asked.
    #[default]
    Any,
    /// `"api": N`: the HD edition's API number.
    Hd(i64),
    /// `"api": {"script": N}`: the shared script API (MOD-FORMAT section 4).
    Script(i64),
}

/// One script mod, as its folder describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptMod {
    /// Its folder's name.
    pub id: String,
    pub dir: PathBuf,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    /// The games it says it is made for (informative here).
    pub games: Vec<String>,
    /// The Lua file that starts it, relative to [`Self::dir`].
    pub main: String,
    pub api: ApiLevel,
    pub requires: Vec<String>,
    pub optional: Vec<String>,
}

impl ScriptMod {
    /// Reads the mod in `dir`. A folder without its main Lua file is not a
    /// script mod.
    pub fn read(dir: &Path) -> Result<Self, ModError> {
        if !dir.is_dir() {
            return Err(ModError::NotAFolder(dir.to_path_buf()));
        }
        // The folder's own name, also when given as `.` or through a link.
        let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let id = real
            .file_name()
            .and_then(|n| mod_id(&n.to_string_lossy()))
            .ok_or_else(|| ModError::BadId(dir.to_path_buf()))?;
        let json = match std::fs::read(dir.join("mod.json")) {
            Ok(bytes) => crate::json::parse(&String::from_utf8_lossy(&bytes))
                .map_err(|e| ModError::Json(dir.to_path_buf(), e))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(ModError::Io(dir.join("mod.json"), e)),
        };
        let text = |k: &str| json.get(k).and_then(Value::as_str).map(str::to_owned);
        let list = |k: &str| -> Vec<String> {
            match json.get(k) {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                Some(Value::String(s)) => vec![s.clone()],
                _ => Vec::new(),
            }
        };
        let api = match json.get("api") {
            Some(Value::Number(n)) => ApiLevel::Hd(n.as_i64().unwrap_or(i64::MAX)),
            Some(Value::Object(o)) => o
                .get("script")
                .and_then(Value::as_i64)
                .map_or(ApiLevel::Any, ApiLevel::Script),
            _ => ApiLevel::Any,
        };
        let main = text("main").unwrap_or_else(|| "main.lua".into());
        if crate::paths::existing(dir, &main).is_none_or(|p| !p.is_file()) {
            return Err(ModError::NoMain(dir.to_path_buf(), main));
        }
        Ok(Self {
            name: text("name").unwrap_or_else(|| id.clone()),
            version: text("version").unwrap_or_default(),
            author: text("author").unwrap_or_default(),
            description: text("description").unwrap_or_default(),
            games: list("games"),
            main,
            api,
            requires: list("requires"),
            optional: list("optional"),
            id,
            dir: dir.to_path_buf(),
        })
    }

    /// Why this runtime cannot run the mod, if it cannot.
    pub fn unsupported(&self) -> Option<String> {
        match self.api {
            ApiLevel::Script(n) if n > SCRIPT_API => Some(format!(
                "needs script API {n}; this game has script API {SCRIPT_API}"
            )),
            ApiLevel::Hd(n) if n > HD_API => Some(format!(
                "needs the HD edition's API {n}; this game has script API {SCRIPT_API} (the core of its API {HD_API})"
            )),
            _ => None,
        }
    }
}

/// The folders in a folder of mods, in name order, but those starting with
/// `.`.
fn folders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
        })
        .collect();
    out.sort();
    out
}

/// The script mods in a folder of mods (one folder each, in name order;
/// folders starting with `.` and folders without a main file are left
/// out).
pub fn find(dir: &Path) -> Vec<PathBuf> {
    folders(dir)
        .into_iter()
        .filter(|p| ScriptMod::read(p).is_ok())
        .collect()
}

/// A folder in a folder of mods, as [`scan`] found it.
#[derive(Debug, Clone, PartialEq)]
pub struct Scanned {
    pub dir: PathBuf,
    /// The mod the folder describes; `None`: its `mod.json` or main file
    /// does not read.
    pub info: Option<ScriptMod>,
    /// Why the game does not load it: the read error or [`problem`]'s
    /// reason. `None`: it loads (an error in its main file shows only as
    /// it runs).
    pub problem: Option<String>,
}

/// Each folder in a folder of mods (in name order, not those starting with
/// `.`), and whether the game loads it when it is given them all, as on
/// Android: the ones that read are judged in load order, as the game
/// starts them ([`problem`]).
pub fn scan(dir: &Path) -> Vec<Scanned> {
    let read: Vec<(PathBuf, Result<ScriptMod, ModError>)> = folders(dir)
        .into_iter()
        .map(|d| {
            let m = ScriptMod::read(&d);
            (d, m)
        })
        .collect();
    let mods: Vec<ScriptMod> = read
        .iter()
        .filter_map(|(_, m)| m.as_ref().ok().cloned())
        .collect();
    let mut problems = problems(&mods).into_iter();
    // Folders that do not read: one named like a required mod is that mod,
    // which does not load, not a missing one (the game never sees it).
    let unread: Vec<String> = read
        .iter()
        .filter(|(_, m)| m.is_err())
        .filter_map(|(d, _)| Some(d.file_name()?.to_string_lossy().into_owned()))
        .collect();
    read.into_iter()
        .map(|(dir, m)| match m {
            Ok(m) => Scanned {
                dir,
                problem: problems
                    .next()
                    .flatten()
                    .map(|why| unread_dep(&m, &unread, why)),
                info: Some(m),
            },
            Err(e) => Scanned {
                dir,
                info: None,
                problem: Some(e.to_string()),
            },
        })
        .collect()
}

/// `why`, with "which is missing" made "which does not load" when the
/// required mod's folder is among `unread` (it is there but does not read).
fn unread_dep(m: &ScriptMod, unread: &[String], why: String) -> String {
    for dep in &m.requires {
        if why == format!("needs the mod {dep}, which is missing")
            && unread.iter().any(|u| u == dep)
        {
            return format!("needs the mod {dep}, which does not load");
        }
    }
    why
}

/// Why each of `mods`, given to the game in this order, does not load
/// (`None`: it loads): [`problem`] in load order, each knowing which of
/// the mods before it do not load.
pub(crate) fn problems(mods: &[ScriptMod]) -> Vec<Option<String>> {
    let order = load_order(mods);
    let loading: Vec<&ScriptMod> = order.iter().map(|&i| &mods[i]).collect();
    let mut out = vec![None; mods.len()];
    let mut stopped = vec![false; mods.len()];
    for (k, &i) in order.iter().enumerate() {
        let why = problem(&loading, k, |j| stopped[j]);
        stopped[k] = why.is_some();
        out[i] = why;
    }
    out
}

/// Why `mods[i]` cannot run, `mods` in load order: the game lacks the API
/// it asks for, a mod before it has its id (in any case: on Windows and
/// macOS, whose file names ignore case, the two would share one folder),
/// or a mod it requires is missing or does not load (`stopped(j)`: mod
/// `j` does not). The game asks this as it starts each mod, the launcher
/// through [`scan`].
pub(crate) fn problem(
    mods: &[&ScriptMod],
    i: usize,
    stopped: impl Fn(usize) -> bool,
) -> Option<String> {
    let m = mods.get(i)?;
    if let Some(why) = m.unsupported() {
        return Some(why);
    }
    let id = m.id.to_lowercase();
    if mods[..i].iter().any(|o| o.id.to_lowercase() == id) {
        return Some(format!("another mod has the id {}", m.id));
    }
    for dep in &m.requires {
        match mods.iter().position(|o| &o.id == dep) {
            None => return Some(format!("needs the mod {dep}, which is missing")),
            Some(j) if stopped(j) => {
                return Some(format!("needs the mod {dep}, which does not load"))
            }
            Some(_) => {}
        }
    }
    None
}

/// `mods` in load order: each after the ones it requires or uses, ties in
/// the given order. A cycle keeps the given order for its members.
pub fn load_order(mods: &[ScriptMod]) -> Vec<usize> {
    let mut placed = vec![false; mods.len()];
    let mut order = Vec::with_capacity(mods.len());
    fn visit(
        i: usize,
        mods: &[ScriptMod],
        placed: &mut [bool],
        stack: &mut Vec<usize>,
        order: &mut Vec<usize>,
    ) {
        if placed[i] || stack.contains(&i) {
            return;
        }
        stack.push(i);
        for dep in mods[i].requires.iter().chain(&mods[i].optional) {
            if let Some(j) = mods.iter().position(|m| &m.id == dep) {
                visit(j, mods, placed, stack, order);
            }
        }
        stack.pop();
        if !placed[i] {
            placed[i] = true;
            order.push(i);
        }
    }
    let mut stack = Vec::new();
    for i in 0..mods.len() {
        visit(i, mods, &mut placed, &mut stack, &mut order);
    }
    order
}
