//! The weather, wind, sounds, HUD and keys in a fake hunt, and what
//! scripts changed ending when they unload.

use super::*;

/// A hunt with the fake map; `main` runs in it. Ticks `ticks` after
/// `hunt_start`; what was printed, and the game.
fn run_hunt(main: &str, ticks: u32) -> (Vec<String>, Fake) {
    let s = Scratch::new("weather");
    let m = s.add_mod("t", &[("main.lua", main), ("beep.wav", "RIFF....WAVE")]);
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    // main.lua runs in the menus.
    game.in_hunt = false;
    rt.start(&mut game);
    game.in_hunt = true;
    rt.new_hunt(&mut game, 5);
    rt.hunt_start(&mut game);
    for _ in 0..ticks {
        game.ticks += 1;
        rt.tick(&mut game);
    }
    (texts(&rt.take_lines()), game)
}

#[test]
fn the_weather_fades_on_game_time() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          local c = weather.current()
          print(c.preset, c.fade, c.rain, c.fogEnd, c.skyColor.r, weather.rain())
          weather.rain(1, 2)
          timer.after(1, function() print("half", weather.rain(), weather.current().target.rain) end)
          timer.after(2.5, function()
            print("end", weather.rain(), weather.current().fade)
            weather.set("storm")
            local s = weather.current()
            print(s.preset, s.rain, s.lightning, s.fogEnd < c.fogEnd)
            weather.set({preset = "rain", rain = 0.4, skyColor = "#ff0000"})
            s = weather.current()
            print(s.preset, s.rain, s.skyColor.r, s.skyColor.g)
            weather.reset()
            print(weather.current().preset, weather.current().rain, weather.current().fogEnd)
            print(pcall(weather.set, "nope"))
          end)
        end)
        "##,
        300,
    );
    assert_eq!(t[0], "map 0.0 0.0 15000.0 0.5 0.0");
    assert_eq!(t[1], "half 0.5 1.0");
    assert_eq!(t[2], "end 1.0 0.0");
    assert_eq!(t[3], "storm 1.0 6.0 true");
    assert_eq!(t[4], "custom 0.4 1.0 0.0");
    assert_eq!(t[5], "map 0.0 15000.0");
    assert!(
        t[6].starts_with("false") && t[6].contains("no preset"),
        "{t:?}"
    );
    // After a reset the map's own weather is drawn again (no rain).
    assert_eq!(game.drawn.map(|d| d.values.rain), Some(0.0));
}

#[test]
fn the_weather_is_the_maps_until_a_script_changes_it() {
    let (t, game) = run_hunt(
        r##"
        print(weather.current() == nil, pcall(weather.set, "rain"), #weather.presets())
        on("hunt_start", function()
          local w = world.weather
          print(w.fogStart, w.fogEnd, w.fogCount, w.waterCount, w:fog(1))
          print(w:water(1).level, w.viewDistance, w.snow)
        end)
        "##,
        10,
    );
    assert_eq!(t[0], "true false 8");
    assert_eq!(t[1], "9000.0 15000.0 1 1 2000.0 false");
    assert_eq!(t[2], "1500.0 15000.0 0.0");
    assert!(
        game.drawn.is_none(),
        "nothing changed: the game draws its own"
    );
}

#[test]
fn world_weather_writes_and_resets() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          local w = world.weather
          w.fogEnd = 7000
          w.skyColor = {r = 1, g = 0, b = 0}
          w:setFog(1, 3000, true)
          w:setWater(1, "#ffffff", 0.9)
          w.viewDistance = 100000
          print(weather.current().fogEnd, w.skyColor.r, w:water(1).opacity, w.viewDistance, w:fog(1))
          weather.rain(0.5)
          w:reset()
          print(w.fogEnd, weather.current().preset, weather.rain(), w.viewDistance, w:fog(1))
        end)
        "##,
        0,
    );
    assert_eq!(t[0], "7000.0 1.0 0.9 58368.0 3000.0 true");
    assert_eq!(t[1], "15000.0 map 0.0 15000.0 2000.0 false");
    assert!(game.drawn.is_none());
}

#[test]
fn a_strike_flashes_and_thunders_after_the_sound_travels() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          local x, _, z = player.pos()
          local s = weather.strike(x + 43904, z)
          print(s.distance, s.delay, world.weather.skyColor.r > 0.5)
        end)
        "##,
        150,
    );
    // 43904 units = 343 m: the thunder comes a second later.
    assert_eq!(t[0], "43904.0 1.0 true");
    assert_eq!(game.strikes.len(), 1);
    assert_eq!(game.thunder.len(), 1);
    assert_eq!(game.thunder[0].0, 100, "heard on the 100th tick");
    // The flash is over.
    assert_eq!(game.drawn.map(|d| d.flash), Some(0.0));
}

#[test]
fn random_lightning_is_the_same_in_every_run() {
    let main = r##"on("hunt_start", function() weather.lightning(60) end)"##;
    let a = run_hunt(main, 6000).1.strikes;
    let b = run_hunt(main, 6000).1.strikes;
    assert!(a.len() > 30 && a.len() < 100, "{}", a.len());
    assert_eq!(a, b);
}

#[test]
fn a_sound_file_is_read_once_whatever_name_finds_it() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          print(sound.play("beep.wav"), sound.play("./beep.wav"), sound.play("././beep.wav"))
        end)
        "##,
        0,
    );
    assert_eq!(t, ["true true true"]);
    let [a, b, c] = &game.sounds[..] else {
        panic!("{:?}", game.sounds.len());
    };
    assert!(a.path.is_some() && a.path == b.path && b.path == c.path);
    let same = |x: &SoundPlay, y: &SoundPlay| match (&x.wav, &y.wav) {
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        _ => false,
    };
    assert!(same(a, b) && same(b, c), "one copy of the file");
}

#[test]
fn a_folder_or_a_large_file_in_one_mod_does_not_hide_anothers_sound() {
    let s = Scratch::new("sound-find");
    let main = r#"
        on("hunt_start", function() print(sound.play("x.wav"), sound.play("big.wav")) end)
    "#;
    let a = s.add_mod("a", &[("main.lua", main)]);
    let wav = "RIFF....WAVE";
    let b = s.add_mod("b", &[("main.lua", ""), ("x.wav", wav), ("big.wav", wav)]);
    // Mod a, which plays them, has a folder x.wav and a big.wav past the
    // limit of 16 MB.
    std::fs::create_dir_all(a.dir.join("x.wav")).unwrap();
    let big = std::fs::File::create(a.dir.join("big.wav")).unwrap();
    big.set_len((16 << 20) + 1).unwrap();
    let dir = std::fs::canonicalize(&b.dir).unwrap();
    let mut rt = runtime(&s, vec![a, b]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    assert_eq!(texts(&rt.take_lines()), ["true true"]);
    let paths: Vec<_> = game.sounds.iter().map(|p| p.path.clone()).collect();
    assert_eq!(paths, [Some(dir.join("x.wav")), Some(dir.join("big.wav"))]);
}

#[test]
fn each_mods_folder_is_listed_once_for_its_sounds() {
    let s = Scratch::new("sound-index");
    let main = r#"
        on("hunt_start", function()
          local played = 0
          for i = 1, 300 do
            if sound.play("missing" .. i .. ".wav") then played = played + 1 end
          end
          print(played, sound.play("deep.wav"), sound.play("Deep.wav"))
        end)
    "#;
    let wav = "RIFF....WAVE";
    let a = s.add_mod("a", &[("main.lua", main), ("sounds/x.wav", wav)]);
    let b = s.add_mod("b", &[("main.lua", ""), ("more/deep/deep.wav", wav)]);
    let c = s.add_mod("c", &[("main.lua", ""), ("y.wav", wav)]);
    let deep = std::fs::canonicalize(&b.dir)
        .unwrap()
        .join("more/deep/deep.wav");
    let mut rt = runtime(&s, vec![a, b, c]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    // 300 names no mod has, one in a subfolder of another mod, and the same
    // spelt otherwise: each of the three folders listed once.
    assert_eq!(texts(&rt.take_lines()), ["0 true false"]);
    assert_eq!(rt.sound_walks(), 3);
    let paths: Vec<_> = game.sounds.iter().map(|p| p.path.clone()).collect();
    assert_eq!(paths, [Some(deep)]);
}

#[test]
fn a_loop_of_strikes_stays_bounded() {
    // 100,000 strikes, 1,000 a tick for 100 ticks, 3 km away: their
    // thunder comes 8.75 seconds later.
    let (t, game) = run_hunt(
        r##"
        local tries, struck = 0, 0
        on("hunt_start", function()
          timer.every(0.01, function()
            for i = 1, 1000 do
              if tries < 100000 then
                tries = tries + 1
                if weather.strike(385000, -1000) then struck = struck + 1 end
              end
            end
          end)
          timer.after(2, function() print(tries, struck) end)
        end)
        "##,
        1200,
    );
    assert_eq!(t, ["100000 400"], "4 strikes a tick");
    assert_eq!(game.strikes.len(), 400);
    assert_eq!(game.thunder.len(), 256, "the thunder on its way is held");
}

#[test]
fn the_wind() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          local w = world.wind
          print(w.yaw, w.speed, w.locked, math.floor(w.dirX * 1000 + 0.5), math.floor(w.dirZ * 1000 + 0.5))
          w.locked = true
          w.yaw = 90
          w.speed = 150
          print(w.yaw, w.speed, w.locked, w.dirX, math.abs(w.dirZ) < 1e-9)
        end)
        "##,
        0,
    );
    assert_eq!(t[0], "45.0 10.0 false 707 -707");
    assert_eq!(t[1], "90.0 100.0 true 1.0 true");
    assert!(game.wind.locked);
}

#[test]
fn hud_parts_sounds_and_keys() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          hud.hide("all")
          print(hud.shown("compass"), hud.shown("menu"), pcall(hud.hide, "nope"))
          print(hud.offset("compass", 5, -40))
          print(hud.scale("compass", 9), pcall(hud.scale, "menu", 2))
          hud.show("compass")
          print(hud.shown("compass"), #hud.elements(), hud.elements()[1].scale)
          print(hud.openMenu(), hud.menuOpen(), hud.closeMenu(), hud.menuOpen())
          hud.reset()
          print(hud.shown("menu"), hud.offset("compass"))
          print(sound.play("beep.wav", 0.5), sound.play("missing.wav"), sound.play("game.wav"),
            sound.playAt("beep.wav", 1, 2, 3), sound.play("notes.txt"))
          print(sound.ambience(), sound.ambience(0.25), sound.ambience(), sound.ambience(nil))
          local id = keys.bind("g", function(e) print("G", e.key, e.down) end)
          print(math.type(id), keys.down("Space"), keys.binding("fire"), keys.mouse())
        end)
        "##,
        0,
    );
    assert!(t[0].starts_with("false false false"), "{t:?}");
    assert!(game.hud.is_empty() || game.hud.values().all(|l| l.shown && l.scale == 1.0));
    assert_eq!(t[1], "5.0 -40.0");
    assert!(t[2].starts_with("4.0 false"), "{t:?}");
    assert_eq!(t[3], "true 2 4.0");
    assert_eq!(t[4], "true true true false");
    assert_eq!(t[5], "true 0.0 0.0");
    assert_eq!(t[6], "true false true true false");
    assert_eq!(t[7], "1.0 0.25 0.25 1.0");
    assert_eq!(t[8], "integer false Mouse Left 0.0 0.0 false false false");
    assert_eq!(game.sounds.len(), 3);
    assert_eq!(game.sounds[2].at, Some([1.0, 2.0, 3.0]));
    assert_eq!(game.ambience, 1.0);
}

#[test]
fn a_bound_key_is_taken_unless_its_function_says_false() {
    let s = Scratch::new("keys");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r##"
            keys.bind("G", function(e) print("G", e.scancode) end)
            keys.bind("H", function() return false end)
            on("key", function(e) if not e.down then print("up", e.key) end end)
            "##,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::default();
    rt.start(&mut game);
    assert!(rt.key(&mut game, "G", 10, true));
    assert!(!rt.key(&mut game, "G", 10, false));
    assert!(!rt.key(&mut game, "H", 11, true));
    assert!(!rt.key(&mut game, "J", 13, true));
    assert_eq!(texts(&rt.take_lines()), vec!["G 10", "up G"]);
}

#[test]
fn what_scripts_changed_ends_when_they_unload() {
    let s = Scratch::new("undo");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r##"
            on("hunt_start", function()
              weather.set("storm")
              hud.hide("compass")
              sound.ambience(0)
              world.wind.locked = true
              game.setText("menu_start", "Hunt")
              print(game.text("menu_start"))
            end)
            "##,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    assert!(game.drawn.is_some() && game.wind.locked && game.ambience == 0.0);
    rt.unload(&mut game);
    assert_eq!(texts(&rt.take_lines()), vec!["Hunt"]);
    assert!(game.drawn.is_none());
    assert!(!game.wind.locked);
    assert_eq!(game.ambience, 1.0);
    assert_eq!(game.hud.get("compass"), Some(&HudLook::default()));
}

#[test]
fn the_edition_is_classic() {
    let t = texts(&run_menu(
        "print(game.edition(), game.id(), game.apiVersion())",
        0,
    ));
    assert_eq!(t, vec!["classic c2 1"]);
}

#[test]
fn huge_weather_hud_and_sound_values_stay_in_range() {
    let (t, game) = run_hunt(
        r##"
        on("hunt_start", function()
          local w = world.weather
          w.fogEnd = 1e300
          w:setFog(1, -1e300)
          print(w.fogEnd, w:fog(1))
          print(hud.offset("compass", 1e300, -1e300))
          local s = weather.strike(math.huge, 0)
          print(s.x, s.delay < 1000)
          print(sound.playAt("beep.wav", 1e300, 0, -1e300, 1, 1e300), pcall(game.project, 0 / 0, 0, 0))
        end)
        "##,
        10,
    );
    assert_eq!(t[0], "1000000.0 -1000000.0 false");
    assert_eq!(t[1], "100000.0 -100000.0");
    assert_eq!(t[2], "1048576.0 true");
    assert_eq!(t[3], "true true");
    let s = game.sounds.last().unwrap();
    assert_eq!(s.at, Some([1_048_576.0, 0.0, -1_048_576.0]));
    assert_eq!(s.radius, 262_144.0);
}
