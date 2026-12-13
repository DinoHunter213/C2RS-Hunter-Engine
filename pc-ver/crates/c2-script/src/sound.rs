//! `sound`: a mod's own WAV files and the game's sounds, for the hunter or
//! at a point of the world, and the map's ambient sounds' volume.
//!
//! A file is found by name: first in the playing mod's folder (any
//! subfolder, the name spelt the same), then in the other script mods',
//! then among the game's own sounds. Only files inside a mod's folder are
//! read, as for `mod.read`.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{Lua, MultiValue, Table, Value};

use crate::host::SoundPlay;
use crate::runtime::{script_error, Shared};
use crate::world::{within, MAP_SIZE};

/// The largest sound file read (as `mod.read`'s limit).
const MAX_FILE: u64 = 16 << 20;

/// The most bytes of sound files kept between plays: 64 MB, 16 MB on
/// Android, where the game has less memory to spare (one file of the
/// largest size still fits).
const CACHE_BYTES: usize = if cfg!(target_os = "android") {
    16 << 20
} else {
    64 << 20
};
const _: () = assert!(CACHE_BYTES >= MAX_FILE as usize);

/// The most names kept with the file they found; then they are looked up
/// again.
const MAX_NAMES: usize = 1024;

/// How far a sound carries by default (units).
const RADIUS: f64 = 8000.0;

/// The sound files scripts played: where each mod's name leads, and the
/// files' bytes by their real path, so the same file is read once whatever
/// name found it.
pub(crate) struct SoundFiles {
    /// By mod and name; `None`: no mod has it.
    names: HashMap<(usize, String), Option<PathBuf>>,
    /// Each mod folder's `.wav` files by name, listed the first time a name
    /// is looked for in its subfolders ([`wavs_by_name`]). A reload starts
    /// a new list, as for the rest.
    folders: HashMap<PathBuf, HashMap<String, Vec<String>>>,
    /// How many folders were listed.
    #[cfg(test)]
    pub(crate) walks: usize,
    files: HashMap<PathBuf, Rc<[u8]>>,
    /// The files in the order they were read, the oldest first out.
    order: VecDeque<PathBuf>,
    bytes: usize,
    /// The most bytes kept.
    limit: usize,
}

impl Default for SoundFiles {
    fn default() -> Self {
        Self {
            names: HashMap::new(),
            folders: HashMap::new(),
            #[cfg(test)]
            walks: 0,
            files: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            limit: CACHE_BYTES,
        }
    }
}

impl SoundFiles {
    /// `name` in the folder `dir`, its real path: the path itself, or a
    /// file of that name (spelt the same) in any subfolder. Only a file
    /// that can be read counts (no folder, nothing over [`MAX_FILE`]), so
    /// such a one in a mod does not hide the sound in another. The
    /// subfolders are listed once, and each path found is checked again.
    fn find(&mut self, dir: &Path, name: &str) -> Option<PathBuf> {
        let usable =
            |p: &PathBuf| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE);
        if let Some(p) = crate::paths::existing(dir, name).filter(usable) {
            return Some(p);
        }
        let by_name = match self.folders.entry(dir.to_path_buf()) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => {
                #[cfg(test)]
                {
                    self.walks += 1;
                }
                e.insert(wavs_by_name(dir))
            }
        };
        by_name
            .get(name)?
            .iter()
            .filter_map(|p| crate::paths::existing(dir, p))
            .find(usable)
    }

    /// The bytes of the file at the real path `path`, kept unless they are
    /// more than the limit.
    fn read(&mut self, path: &Path) -> Option<Rc<[u8]>> {
        if let Some(b) = self.files.get(path) {
            return Some(b.clone());
        }
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_FILE {
            return None;
        }
        let bytes: Rc<[u8]> = std::fs::read(path).ok()?.into();
        if bytes.len() > self.limit {
            return Some(bytes);
        }
        while self.bytes + bytes.len() > self.limit {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(b) = self.files.remove(&old) {
                self.bytes -= b.len();
            }
        }
        self.bytes += bytes.len();
        self.order.push_back(path.to_path_buf());
        self.files.insert(path.to_path_buf(), bytes.clone());
        Some(bytes)
    }
}

impl Shared {
    /// The real path and bytes of `name` from mod `m`'s folder, or another
    /// script mod's; `None` when no mod has it.
    fn mod_sound(&self, m: usize, name: &str) -> Option<(PathBuf, Rc<[u8]>)> {
        let key = (m, name.to_string());
        let known = self.sounds.borrow().names.get(&key).cloned();
        let path = match known {
            Some(p) => p,
            None => {
                let dirs: Vec<PathBuf> = {
                    let mods = self.mods.borrow();
                    let own = mods.get(m).map(|s| s.info.dir.clone());
                    own.into_iter()
                        .chain(
                            mods.iter()
                                .enumerate()
                                .filter(|(i, _)| *i != m)
                                .map(|(_, s)| s.info.dir.clone()),
                        )
                        .collect()
                };
                let mut sounds = self.sounds.borrow_mut();
                let found = dirs.iter().find_map(|dir| sounds.find(dir, name));
                if sounds.names.len() >= MAX_NAMES {
                    sounds.names.clear();
                }
                sounds.names.insert(key, found.clone());
                found
            }
        }?;
        let bytes = self.sounds.borrow_mut().read(&path)?;
        Some((path, bytes))
    }

    /// The ambient sounds as the game plays them (the scripts unload).
    pub(crate) fn ambience_undo(&self) -> mlua::Result<()> {
        if self.ambience.take().is_some() {
            self.host(|h| h.set_ambience(1.0))?;
        }
        Ok(())
    }
}

/// The `.wav` files in `dir` and its subfolders by their name, the last
/// part of their path, with the paths in [`crate::paths::list_all`]'s
/// order. Only `.wav` names are looked for.
fn wavs_by_name(dir: &Path) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for p in crate::paths::list_all(dir) {
        let name = p.rsplit('/').next().unwrap_or_default().to_string();
        if is_wav(&name) {
            out.entry(name).or_default().push(p);
        }
    }
    out
}

fn is_wav(name: &str) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".wav")
}

fn volume(v: Option<f64>) -> f64 {
    v.filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0)
}

/// Plays `name` for mod `m`; whether it plays.
fn play(
    sh: &Shared,
    m: usize,
    name: String,
    at: Option<[f64; 3]>,
    volume: f64,
    radius: f64,
) -> mlua::Result<bool> {
    if !is_wav(&name) {
        return Ok(false);
    }
    let (path, wav) = sh.mod_sound(m, &name).unzip();
    let sound = SoundPlay {
        name,
        path,
        wav,
        at,
        volume,
        radius,
    };
    sh.host(move |h| h.play_sound(&sound))
}

pub(crate) fn install(lua: &Lua, sh: &Rc<Shared>, m: usize, env: &Table) -> mlua::Result<()> {
    let t = lua.create_table()?;
    let s = Rc::clone(sh);
    t.raw_set(
        "play",
        lua.create_function(move |_, (file, vol): (String, Option<f64>)| {
            play(&s, m, file, None, volume(vol), RADIUS)
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "playAt",
        lua.create_function(
            move |_,
                  (file, x, y, z, vol, radius): (
                String,
                f64,
                f64,
                f64,
                Option<f64>,
                Option<f64>,
            )| {
                let radius = radius
                    .filter(|r| r.is_finite() && *r > 0.0)
                    .unwrap_or(RADIUS)
                    .min(MAP_SIZE);
                let at = [x, y, z].map(|v| within(v, -MAP_SIZE * 4.0, MAP_SIZE * 4.0));
                play(&s, m, file, Some(at), volume(vol), radius)
            },
        )?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "ambience",
        lua.create_function(move |lua, args: MultiValue| {
            match args.front() {
                None => {}
                Some(Value::Nil) => {
                    s.ambience_undo()?;
                }
                Some(v) => {
                    let f = match v {
                        Value::Integer(n) => *n as f64,
                        Value::Number(n) if n.is_finite() => *n,
                        other => {
                            return Err(script_error(
                                lua,
                                format!(
                                    "sound.ambience takes a number, not a {}",
                                    other.type_name()
                                ),
                            ))
                        }
                    }
                    .clamp(0.0, 1.0);
                    s.ambience.set(Some(f));
                    s.host(move |h| h.set_ambience(f))?;
                }
            }
            Ok(s.ambience.get().unwrap_or(1.0))
        })?,
    )?;
    env.raw_set("sound", t)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_kept_stay_under_the_limit() {
        let dir =
            std::env::temp_dir().join(format!("c2-script-sound-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = SoundFiles {
            limit: 250,
            ..Default::default()
        };
        for i in 0..5 {
            let p = dir.join(format!("{i}.wav"));
            std::fs::write(&p, [i as u8; 100]).unwrap();
            assert_eq!(c.read(&p).map(|b| b.len()), Some(100));
        }
        // The last two: the oldest went first.
        assert_eq!((c.files.len(), c.bytes), (2, 200));
        assert!(
            c.files.contains_key(&dir.join("4.wav")) && c.files.contains_key(&dir.join("3.wav"))
        );
        // One larger than the limit is read but not kept, and the others stay.
        let big = dir.join("big.wav");
        std::fs::write(&big, [9; 251]).unwrap();
        assert_eq!(c.read(&big).map(|b| b.len()), Some(251));
        assert_eq!((c.files.len(), c.bytes), (2, 200));
        assert!(!c.files.contains_key(&big));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_or_a_file_too_large_is_not_the_sound() {
        let dir = std::env::temp_dir().join(format!("c2-script-sound-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("x.wav")).unwrap();
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let big = std::fs::File::create(dir.join("big.wav")).unwrap();
        big.set_len(MAX_FILE + 1).unwrap();
        let mut files = SoundFiles::default();
        assert_eq!(files.find(&dir, "x.wav"), None);
        assert_eq!(files.find(&dir, "big.wav"), None);
        // One of that name in a subfolder is found past them (in a new
        // list: the folder was listed before they were there).
        std::fs::write(dir.join("sub/x.wav"), b"RIFF").unwrap();
        std::fs::write(dir.join("sub/big.wav"), b"RIFF").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut files = SoundFiles::default();
        assert_eq!(files.find(&dir, "x.wav"), Some(real.join("sub/x.wav")));
        assert_eq!(files.find(&dir, "big.wav"), Some(real.join("sub/big.wav")));
        // A path listed is checked again when it is used.
        std::fs::remove_file(dir.join("sub/x.wav")).unwrap();
        assert_eq!(files.find(&dir, "x.wav"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
