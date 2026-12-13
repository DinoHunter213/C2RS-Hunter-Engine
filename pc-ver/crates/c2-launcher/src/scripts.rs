//! Script mods (Lua): the `scripts` folder in the data folder, beside the
//! add-ons the launcher installs, one folder a mod, as the Android app keeps
//! them. Settings lists them with whether the game loads each (read with
//! `c2-script`'s own reader and checks), and Play runs those that load
//! (`c2-pc play --script-mod`).

use std::path::{Path, PathBuf};

use c2_script::ScriptMod;

/// One folder in `scripts`, as Settings shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptEntry {
    pub dir: PathBuf,
    /// From its `mod.json` (the folder's name when it has none or does
    /// not read).
    pub name: String,
    pub version: String,
    /// Why the game does not load it; `None`: it loads.
    pub problem: Option<String>,
}

/// The script mods' folder.
pub fn dir() -> PathBuf {
    crate::config::data_dir().join("scripts")
}

/// The folders in `dir` by name (not those starting with `.`), and whether
/// the game loads each: its `mod.json` and main file read, it asks for no
/// newer API than the game's, no mod before it has its id, and the mods it
/// requires load.
pub fn list(dir: &Path) -> Vec<ScriptEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| !n.to_string_lossy().starts_with('.'))
        })
        .collect();
    dirs.sort();
    let mods: Vec<Result<ScriptMod, String>> = dirs
        .iter()
        .map(|d| {
            // Its errors start with the folder, which Settings shows above.
            ScriptMod::read(d).map_err(|e| {
                let e = e.to_string();
                let at = format!("{}: ", d.display());
                e.strip_prefix(&at).map_or(e.clone(), str::to_string)
            })
        })
        .collect();
    let mut problems: Vec<Option<String>> = mods
        .iter()
        .enumerate()
        .map(|(i, m)| match m {
            Err(e) => Some(e.clone()),
            Ok(m) => m.unsupported().or_else(|| {
                let id = m.id.to_lowercase();
                mods[..i]
                    .iter()
                    .flatten()
                    .any(|o| o.id.to_lowercase() == id)
                    .then(|| format!("another mod has the id {}", m.id))
            }),
        })
        .collect();
    // A mod that requires one that does not load does not load either.
    let mut changed = true;
    while changed {
        changed = false;
        for (i, m) in mods.iter().enumerate() {
            let Ok(m) = m else { continue };
            if problems[i].is_some() {
                continue;
            }
            for dep in &m.requires {
                let at = mods
                    .iter()
                    .position(|o| o.as_ref().is_ok_and(|o| &o.id == dep));
                let why = match at {
                    None => format!("needs the mod {dep}, which is not in the folder"),
                    Some(j) if problems[j].is_some() => {
                        format!("needs the mod {dep}, which does not load")
                    }
                    Some(_) => continue,
                };
                problems[i] = Some(why);
                changed = true;
                break;
            }
        }
    }
    dirs.into_iter()
        .zip(mods)
        .zip(problems)
        .map(|((dir, m), problem)| {
            let folder = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (name, version) = match m {
                Ok(m) => (m.name, m.version),
                Err(_) => (folder, String::new()),
            };
            ScriptEntry {
                dir,
                name,
                version,
                problem,
            }
        })
        .collect()
}

/// `--script-mod DIR` for each mod in `dir` that loads.
pub fn play_args(dir: &Path) -> Vec<String> {
    list(dir)
        .into_iter()
        .filter(|m| m.problem.is_none())
        .flat_map(|m| ["--script-mod".to_string(), m.dir.display().to_string()])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safe_file::tests::Temp;

    fn add(root: &Path, folder: &str, json: Option<&str>, main: bool) {
        let d = root.join(folder);
        std::fs::create_dir_all(&d).unwrap();
        if let Some(j) = json {
            std::fs::write(d.join("mod.json"), j).unwrap();
        }
        if main {
            std::fs::write(d.join("main.lua"), "print('hi')").unwrap();
        }
    }

    #[test]
    fn the_folder_lists_each_mod_and_whether_it_loads() {
        let t = Temp::new("scripts-list");
        let root = &t.0;
        let json = |api: &str, requires: &str| {
            format!(r#"{{"name": "N", "version": "1.2", "api": {api}, "requires": [{requires}]}}"#)
        };
        add(root, "a-good", Some(&json(r#"{"script": 1}"#, "")), true);
        add(root, "b-newer", Some(&json(r#"{"script": 2}"#, "")), true);
        add(
            root,
            "c-no-main",
            Some(&json(r#"{"script": 1}"#, "")),
            false,
        );
        add(root, "d-bad-json", Some("{"), true);
        add(root, "e-needs-good", Some(&json("1", r#""a-good""#)), true);
        add(
            root,
            "f-needs-newer",
            Some(&json("1", r#""b-newer""#)),
            true,
        );
        add(
            root,
            "g-needs-f",
            Some(&json("1", r#""f-needs-newer""#)),
            true,
        );
        add(root, "h-needs-none", Some(&json("1", r#""x""#)), true);
        add(root, "i-no-json", None, true);
        add(root, ".hidden", None, true);
        let l = list(root);
        let names: Vec<_> = l
            .iter()
            .map(|m| m.dir.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 9, "{names:?}");
        assert!(!names.contains(&".hidden".to_string()));
        let problem = |i: usize| l[i].problem.clone().unwrap_or_default();
        assert_eq!((l[0].name.as_str(), l[0].version.as_str()), ("N", "1.2"));
        assert_eq!(l[0].problem, None);
        assert!(problem(1).contains("script API 2"), "{}", problem(1));
        assert!(problem(2).contains("main.lua"), "{}", problem(2));
        assert!(!problem(2).contains(&root.display().to_string()));
        assert!(problem(3).contains("mod.json"), "{}", problem(3));
        assert_eq!(l[3].name, "d-bad-json");
        assert_eq!(l[4].problem, None);
        assert_eq!(problem(5), "needs the mod b-newer, which does not load");
        assert_eq!(
            problem(6),
            "needs the mod f-needs-newer, which does not load"
        );
        assert_eq!(problem(7), "needs the mod x, which is not in the folder");
        assert_eq!((l[8].name.as_str(), &l[8].problem), ("i-no-json", &None));
        // Play runs the three that load, by folder.
        let args = play_args(root);
        let dirs: Vec<_> = args.iter().skip(1).step_by(2).collect();
        assert!(args.iter().step_by(2).all(|a| a == "--script-mod"));
        assert_eq!(
            dirs,
            ["a-good", "e-needs-good", "i-no-json"]
                .map(|f| root.join(f).display().to_string())
                .iter()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn no_folder_no_mods() {
        let t = Temp::new("scripts-none");
        assert!(list(&t.0.join("scripts")).is_empty());
        assert!(play_args(&t.0.join("scripts")).is_empty());
    }
}
