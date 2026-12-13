//! Mod folders: `mod.json`, mod ids, the data folder and links.

use super::*;

#[test]
fn mod_json_is_read_leniently() {
    let s = Scratch::new("manifest");
    let m = s.add_mod(
        "x",
        &[
            ("mod.json", "{ // comment\n \"name\": \"X\", \"games\": [\"c2\",], \"api\": {\"script\": 2}, \"main\": \"start.lua\" }"),
            ("start.lua", ""),
        ],
    );
    assert_eq!(m.name, "X");
    assert_eq!(m.games, vec!["c2"]);
    assert!(m.unsupported().is_some());
    let none = s.0.join("empty");
    std::fs::create_dir_all(&none).unwrap();
    assert!(ScriptMod::read(&none).is_err());
    assert_eq!(
        crate::manifest::find(&s.0.join("mods")),
        vec![m.dir.clone()]
    );
    assert!(Path::new(&m.dir).ends_with("x"));
}

#[test]
fn mod_ids_are_safe_file_names() {
    use crate::manifest::{mod_id, MAX_ID};
    assert_eq!(mod_id("My Mod (v2)").as_deref(), Some("My_Mod__v2_"));
    assert_eq!(mod_id("a/b\\c").as_deref(), Some("a_b_c"));
    assert_eq!(mod_id("Ünï").as_deref(), Some("_n_"));
    assert_eq!(mod_id("raptors-1.2_x").as_deref(), Some("raptors-1.2_x"));
    for bad in ["", ".", "..", ".hidden"] {
        assert_eq!(mod_id(bad), None, "{bad:?}");
    }
    assert_eq!(mod_id(&"x".repeat(300)).map(|s| s.len()), Some(MAX_ID));
    // Names Windows cannot have: trailing dots go, device names get a `_`.
    assert_eq!(mod_id("mod...").as_deref(), Some("mod"));
    for (name, id) in [
        ("CON", "_CON"),
        ("nul.txt", "_nul.txt"),
        ("Com7", "_Com7"),
        ("lpt1.mod.", "_lpt1.mod"),
        ("aux_mod", "aux_mod"),
        ("COM0", "COM0"),
        ("console", "console"),
    ] {
        assert_eq!(mod_id(name).as_deref(), Some(id), "{name:?}");
    }

    let s = Scratch::new("ids");
    let odd = s.add_mod("weird name!", &[("main.lua", "print(mod.id)")]);
    assert_eq!(odd.id, "weird_name_");
    // A folder given as `.` (or through a link) is named by its real name.
    assert_eq!(
        ScriptMod::read(&odd.dir.join(".")).unwrap().id,
        "weird_name_"
    );
    let same = s.add_mod("weird_name_", &[("main.lua", "print('second')")]);
    let mut rt = runtime(&s, vec![odd, same]);
    rt.start(&mut Fake::default());
    let lines = rt.take_lines();
    assert_eq!(lines[0].text, "weird_name_");
    assert!(lines[1].error && lines[1].text.contains("another mod has the id weird_name_"));

    // `Foo` and `foo` would share one folder where names ignore case. The two
    // folders sit in different places here, so they exist apart on every system
    // (on Windows and macOS, `twin` beside `Twin` would be the same folder).
    let upper = s.add_mod("Twin", &[("main.lua", "print('first')")]);
    let elsewhere = Scratch::new("ids-twin");
    let lower = elsewhere.add_mod("twin", &[("main.lua", "print('second')")]);
    let mut rt = runtime(&s, vec![upper, lower]);
    rt.start(&mut Fake::default());
    let lines = rt.take_lines();
    assert_eq!(lines[0].text, "first");
    assert!(lines[1].error && lines[1].text.contains("another mod has the id twin"));
}

#[test]
fn a_folder_of_mods_is_judged_as_the_game_starts_them() {
    use crate::manifest::{find, scan};
    let s = Scratch::new("scan");
    let needs = |dep: &str| format!(r#"{{"requires": ["{dep}"]}}"#);
    s.add_mod("a", &[("main.lua", "")]);
    s.add_mod(
        "b-newer",
        &[("mod.json", r#"{"api": {"script": 2}}"#), ("main.lua", "")],
    );
    let broken = s.0.join("mods/c-broken");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("mod.json"), "{").unwrap();
    std::fs::write(broken.join("main.lua"), "").unwrap();
    s.add_mod(
        "d-needs-b",
        &[("mod.json", &needs("b-newer")), ("main.lua", "")],
    );
    s.add_mod(
        "e-needs-c",
        &[("mod.json", &needs("c-broken")), ("main.lua", "")],
    );
    // Two folders, one id.
    s.add_mod("f twin", &[("main.lua", "")]);
    s.add_mod("f_twin", &[("main.lua", "")]);
    std::fs::create_dir_all(s.0.join("mods/.hidden")).unwrap();
    let found = scan(&s.0.join("mods"));
    let folders: Vec<_> = found
        .iter()
        .map(|m| m.dir.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        folders,
        [
            "a",
            "b-newer",
            "c-broken",
            "d-needs-b",
            "e-needs-c",
            "f twin",
            "f_twin"
        ]
    );
    let problem = |i: usize| found[i].problem.clone().unwrap_or_default();
    assert_eq!(found[0].problem, None);
    assert!(problem(1).contains("script API 2"), "{}", problem(1));
    assert!(found[2].info.is_none() && problem(2).contains("mod.json"));
    assert_eq!(problem(3), "needs the mod b-newer, which does not load");
    // c-broken is there but does not read: it does not load, it is not missing.
    assert_eq!(problem(4), "needs the mod c-broken, which does not load");
    assert_eq!(found[5].problem, None);
    assert_eq!(problem(6), "another mod has the id f_twin");
    // The ones that read are what `find` gives the game on Android.
    let read: Vec<_> = found
        .iter()
        .filter(|m| m.info.is_some())
        .map(|m| m.dir.clone())
        .collect();
    assert_eq!(find(&s.0.join("mods")), read);
}

#[test]
fn the_scan_and_the_game_agree_when_requires_reorders_the_mods() {
    // `Twin` comes first by name but requires `twin`, so `twin` starts
    // first. The two ids are one where file names ignore case: `twin` loads
    // and `Twin` does not.
    let s = Scratch::new("scan-order");
    let base = s.add_mod("base", &[("main.lua", "")]);
    let upper = ScriptMod {
        id: "Twin".into(),
        requires: vec!["twin".into()],
        ..base.clone()
    };
    let lower = ScriptMod {
        id: "twin".into(),
        ..base
    };
    let mods = vec![upper, lower];
    let twin = "another mod has the id Twin".to_string();
    assert_eq!(crate::manifest::problems(&mods), [Some(twin.clone()), None]);
    // The game, in load order, the same.
    let mut rt = runtime(&s, mods);
    rt.start(&mut Fake::default());
    assert_eq!(
        rt.status(),
        [("twin".to_string(), None), ("Twin".to_string(), Some(twin))]
    );
}

#[test]
fn the_data_folder_has_limits() {
    let s = Scratch::new("quota");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            print(mod.writeData("a.txt", "12345"), mod.writeData("dir/b.txt", "123"))
            print(mod.writeData("c.txt", "1"))
            print(mod.writeData("a.txt", "1234567"))
            print(mod.writeData("dir/b.txt", "1234"))
            print(mod.deleteData("dir/b.txt"), mod.writeData("c.txt", "1"))
            "#,
        )],
    );
    let mut config = Config::new(s.data(), 1);
    config.data_files = 2;
    config.data_bytes = 10;
    let mut rt = Runtime::new(vec![m], config).unwrap();
    rt.start(&mut Fake::default());
    assert_eq!(
        texts(&rt.take_lines()),
        vec![
            "true true nil",
            "nil c.txt: the mod's data folder has 2 files already",
            "true nil",
            "nil dir/b.txt: the mod's data folder would pass 10 bytes",
            "true true nil",
        ]
    );
}

#[test]
fn a_refused_write_leaves_the_data_folder_unchanged() {
    let s = Scratch::new("quota-folders");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            print(mod.writeData("a.txt", "1"))
            print(mod.writeData("new/deeper/b.txt", "123456789"))
            "#,
        )],
    );
    let mut config = Config::new(s.data(), 1);
    config.data_bytes = 5;
    let mut rt = Runtime::new(vec![m], config).unwrap();
    rt.start(&mut Fake::default());
    assert_eq!(
        texts(&rt.take_lines()),
        vec![
            "true nil",
            "nil new/deeper/b.txt: the mod's data folder would pass 5 bytes",
        ]
    );
    let data = s.data().join("moddata").join("t").join("data");
    assert!(data.join("a.txt").is_file());
    assert!(!data.join("new").exists());
}

/// Links inside a mod's folder, or its data folder, that lead out of them
/// are not followed. Unix only: making links on Windows needs extra rights.
#[cfg(unix)]
#[test]
fn links_cannot_lead_out_of_a_mod() {
    use std::os::unix::fs::symlink;
    let s = Scratch::new("links");
    let outside = s.0.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("secret.lua"), "return 'secret'").unwrap();
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            print(pcall(require, "secret"), (pcall(require, "out.secret")))
            print(mod.read("secret.lua"), mod.exists("secret.lua"), mod.exists("out"), inspect(mod.files()))
            print(mod.writeData("out/x.txt", "no"))
            print(mod.readData("out/secret.lua"), inspect(mod.dataFiles()))
            "#,
        )],
    );
    symlink(outside.join("secret.lua"), m.dir.join("secret.lua")).unwrap();
    symlink(&outside, m.dir.join("out")).unwrap();
    let data = s.data().join("moddata").join("t").join("data");
    std::fs::create_dir_all(&data).unwrap();
    symlink(&outside, data.join("out")).unwrap();
    let mut rt = runtime(&s, vec![m]);
    rt.start(&mut Fake::default());
    let t = texts(&rt.take_lines());
    assert_eq!(t[0], "false false", "{t:?}");
    assert_eq!(t[1], r#"nil false false {"main.lua"}"#);
    assert_eq!(
        t[2],
        "nil out/x.txt: leads outside the data folder, or through a file"
    );
    assert_eq!(t[3], "nil {}");
    assert!(!outside.join("x.txt").exists());
}
