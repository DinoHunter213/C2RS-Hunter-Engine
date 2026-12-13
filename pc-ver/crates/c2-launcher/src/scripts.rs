//! Script mods (Lua): the `scripts` folder in the data folder, beside the
//! add-ons the launcher installs, one folder a mod. Settings lists them
//! with whether the game loads each (`c2-script`'s `manifest::scan`, the
//! game's own reader and checks, in its load order), and Play runs those
//! that load (`c2-pc play --script-mod`).

use std::path::{Path, PathBuf};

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
/// the game loads each, as `c2-script`'s `manifest::scan` judges them: its
/// `mod.json` and main file read, it asks for no newer API than the
/// game's, no mod before it in load order has its id, and the mods it
/// requires load.
pub fn list(dir: &Path) -> Vec<ScriptEntry> {
    c2_script::manifest::scan(dir)
        .into_iter()
        .map(|m| {
            // A read error starts with the folder, which Settings shows
            // above it.
            let at = format!("{}: ", m.dir.display());
            let problem = m
                .problem
                .map(|e| e.strip_prefix(&at).map_or(e.clone(), str::to_string));
            let (name, version) = match m.info {
                Some(i) => (i.name, i.version),
                None => (
                    m.dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    String::new(),
                ),
            };
            ScriptEntry {
                dir: m.dir,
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
        assert_eq!(problem(7), "needs the mod x, which is missing");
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
