//! Scripts that try to hang the game, flood its memory or log, or stop
//! other mods. Each runs on a thread of its own with a time limit, so a
//! hang fails the test instead of stopping the run.

use super::*;
use crate::runtime::MAX_LINE;
use std::sync::mpsc;

/// What `f` returns, or a failure once `secs` have passed.
fn within<R: Send + 'static>(secs: u64, f: impl FnOnce() -> R + Send + 'static) -> R {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(r) => r,
        Err(_) => panic!("still running after {secs} s"),
    }
}

/// A runtime whose watchdog stops a call after `watchdog` ms.
fn quick(s: &Scratch, mods: Vec<ScriptMod>, memory: usize, watchdog: u64) -> Runtime {
    let mut c = Config::new(s.data(), 1);
    c.watchdog = Duration::from_millis(watchdog);
    c.memory_limit = memory;
    Runtime::new(mods, c).unwrap()
}

/// Runs one mod's `main` (and the modules `files`) and `steps` in a fake
/// hunt, unloads and drops the scripts; the lines printed. The watchdog
/// stops a call after `watchdog` ms.
fn run_with(
    name: &str,
    main: &str,
    files: &[(&'static str, &'static str)],
    watchdog: u64,
    steps: fn(&mut Runtime, &mut Fake),
) -> Vec<String> {
    let (name, main, files) = (name.to_string(), main.to_string(), files.to_vec());
    within(60, move || {
        let s = Scratch::new(&name);
        let mut all = vec![("main.lua", main.as_str())];
        all.extend(files.iter().copied());
        let m = s.add_mod("t", &all);
        let mut rt = quick(&s, vec![m], MEMORY_LIMIT_TEST, watchdog);
        let mut game = Fake::hunt();
        rt.start(&mut game);
        steps(&mut rt, &mut game);
        rt.unload(&mut game);
        let t = texts(&rt.take_lines());
        drop(rt);
        t
    })
}

/// [`run_with`], no modules, a watchdog of 300 ms.
fn run_quick(name: &str, main: &str, steps: fn(&mut Runtime, &mut Fake)) -> Vec<String> {
    run_with(name, main, &[], 300, steps)
}

const MEMORY_LIMIT_TEST: usize = 64 << 20;

fn stopped_for_time(line: &str) -> bool {
    line.starts_with("error:") && line.contains("ran for too long")
}

#[test]
fn an_xpcall_handler_cannot_outrun_the_watchdog() {
    // Lua calls the handler for the watchdog's own error with its hooks off.
    for main in [
        "xpcall(function() while true do end end, function() while true do end end) print('on')",
        "xpcall(function() error('x') end, function() while true do end end) print('on')",
    ] {
        let t = run_quick("xpcall", main, |_, _| {});
        assert!(t.len() == 1 && stopped_for_time(&t[0]), "{main}: {t:?}");
    }
    // A handler still handles errors.
    let t = run_quick(
        "xpcall-ok",
        "print(xpcall(function() error('x', 0) end, function(e) return 'handled ' .. e end))",
        |_, _| {},
    );
    assert_eq!(t, ["false handled x"]);
}

#[test]
fn a_mod_cannot_have_close_variables() {
    // Their `__close` runs while the watchdog's error unwinds with Lua's
    // hooks still off: a loop there is not stopped.
    let t = run_with(
        "close",
        "local x <close> = setmetatable({}, {__close = function() while true do end end})
         while true do end",
        &[],
        300,
        |_, _| {},
    );
    assert_eq!(
        t,
        ["error: main.lua: <close> variables are not allowed in script mods (the mod is stopped)"]
    );
    let t = run_with(
        "close-load",
        r#"print(load("local x <close> = nil"))
           print(pcall(require, "util"))
           local x <const> = 1
           print(load("local close = 1 return close")())"#,
        &[("util.lua", "local y <close> = nil return 1")],
        300,
        |_, _| {},
    );
    assert_eq!(t.len(), 3, "{t:?}");
    assert_eq!(
        t[0],
        "nil load: <close> variables are not allowed in script mods"
    );
    assert!(
        t[1].starts_with("false") && t[1].contains("util.lua: <close> variables are not allowed"),
        "{t:?}"
    );
    assert_eq!(t[2], "1");
}

#[test]
fn a_mod_cannot_have_finalizers() {
    // A finalizer runs with the hooks off, also when the scripts are
    // dropped: it could hang the game where nothing stops it.
    let t = run_quick(
        "gc",
        r#"local loop = function() while true do end end
           print(pcall(setmetatable, {}, {__gc = loop}))
           print(pcall(setmetatable, {}, {__gc = true}))
           local C = class({__gc = loop})
           print(pcall(C))
           local mt = {}
           local o = setmetatable({}, mt)
           rawset(mt, "__gc", loop)
           print(pcall(table.copy, o), pcall(table.deepcopy, o))
           local P = class()
           print(getmetatable(P()) == P, getmetatable(setmetatable({}, {__index = P})) ~= nil)"#,
        |rt, g| {
            for _ in 0..50 {
                rt.frame(g, 0.01);
            }
        },
    );
    assert_eq!(t.len(), 5, "{t:?}");
    for line in &t[..4] {
        assert!(
            line.starts_with("false") && line.contains("__gc is not allowed"),
            "{t:?}"
        );
    }
    assert_eq!(t[4], "true true");
}

#[test]
fn the_game_reads_event_tables_and_the_mod_table_raw() {
    // A handler that leaves a looping metatable on the event table, the
    // mod table or its settings: the game reads past it.
    let t = run_quick(
        "raw-reads",
        r#"local loop = {__index = function() while true do end end,
                       __newindex = function() while true do end end}
           on("hit", function(e) e.damage = 2 setmetatable(e, loop) end)
           on("key", function(e) e.cancelled = true setmetatable(e, loop) end)
           on("frame", function(e) setmetatable(e, loop) end)
           setmetatable(mod, loop)
           setmetatable(mod.settings, loop)
           print("ready")"#,
        |rt, g| {
            let mut ev = TickEvent::Hit {
                creature: 1,
                weapon: 0,
                damage: 1.0,
                mortal: false,
            };
            rt.hook(g, &mut ev);
            assert!(matches!(ev, TickEvent::Hit { damage, .. } if damage == 2.0));
            assert!(rt.key(g, "A", 4, true));
            rt.frame(g, 0.01);
        },
    );
    assert_eq!(t, ["ready"]);
}

#[test]
fn json_text_is_bounded() {
    // The game's own watchdog: writing 16 MB takes a while in a debug build.
    let t = run_with(
        "json",
        r#"-- 25 tables, each holding the one before twice: 33 million values.
           local t = "leaf"
           for i = 1, 25 do t = {t, t} end
           print(pcall(json.encode, t))
           print(mod.save(t))
           -- Shared tables that fit are written.
           local s = "leaf"
           for i = 1, 5 do s = {s, s} end
           print(#json.encode(s))
           print(json.decode(string.rep(" ", (16 << 20) + 1)))"#,
        &[],
        30_000,
        |_, _| {},
    );
    assert_eq!(t.len(), 4, "{t:?}");
    assert!(
        t[0].starts_with("false") && t[0].contains("json.encode: larger than 16 MB"),
        "{t:?}"
    );
    assert_eq!(t[1], "nil mod.save: larger than 16 MB");
    assert_eq!(t[2], "285");
    assert_eq!(t[3], "nil larger than 16 MB");
}

#[test]
fn a_printed_line_is_cut() {
    let t = run_quick(
        "print",
        r#"local s = string.rep("x", 1 << 20)
           for i = 1, 50 do print(s) end
           local many = {}
           for i = 1, 100 do many[i] = s end
           print(table.unpack(many))
           print(string.rep("\u{e9}", 3000))
           error(string.rep("y", 1 << 20))"#,
        |_, _| {},
    );
    assert_eq!(t.len(), 53, "{}", t.len());
    let more = (1 << 20) - MAX_LINE;
    for line in &t[..50] {
        assert_eq!(
            line.len(),
            MAX_LINE + format!(" ... ({more} bytes more)").len()
        );
    }
    let all = 100 * (1 << 20) + 99;
    assert!(
        t[50].ends_with(&format!(" ... ({} bytes more)", all - MAX_LINE)),
        "{}",
        &t[50][MAX_LINE..]
    );
    // Cut where a character starts.
    assert!(t[51].starts_with("\u{e9}\u{e9}") && t[51].ends_with("(1904 bytes more)"));
    assert!(
        t[52].starts_with("error: main.lua:7: yyy"),
        "{}",
        &t[52][..40]
    );
    assert!(t[52].ends_with("bytes more) (the mod is stopped)") && t[52].len() < MAX_LINE);
}

#[test]
fn a_mod_cannot_stop_another_mods_listeners_and_timers() {
    let t = within(30, || {
        let s = Scratch::new("tamper");
        let a = s.add_mod(
            "a",
            &[(
                "main.lua",
                r#"on("frame", function() print("a frame") end)
                   timer.every(0.01, function() print("a timer") end)
                   local own = on("frame", function() end)
                   print("a own", events.off(own))"#,
            )],
        );
        let b = s.add_mod(
            "b",
            &[(
                "main.lua",
                r#"local n = 0
                   for i = 1, 100 do
                     if events.off(i) then n = n + 1 end
                     if timer.cancel(i) then n = n + 1 end
                   end
                   print("b stopped", n)
                   print(pcall(events.emit, "hit", {}))
                   print(getmetatable(world.weather), getmetatable(world.wind), getmetatable(""))"#,
            )],
        );
        let mut rt = quick(&s, vec![a, b], MEMORY_LIMIT_TEST, 300);
        let mut game = Fake::hunt();
        rt.start(&mut game);
        rt.tick(&mut game);
        rt.frame(&mut game, 0.01);
        texts(&rt.take_lines())
    });
    assert_eq!(t[0], "a own true");
    assert_eq!(t[1], "b stopped 0");
    assert!(
        t[2].starts_with("false") && t[2].contains("\"hit\" is the game's own event"),
        "{t:?}"
    );
    assert_eq!(t[3], "false false false");
    assert_eq!(&t[4..], ["a timer", "a frame"]);
}

#[test]
fn a_creature_handles_metatable_is_out_of_reach() {
    let t = within(30, || {
        let s = Scratch::new("handle-mt");
        let m = s.add_mod(
            "a",
            &[(
                "main.lua",
                r#"on("hunt_start", function()
                     local c = world.byId(1)
                     print(c ~= nil, getmetatable(c), pcall(setmetatable, c, {}))
                   end)"#,
            )],
        );
        let mut rt = quick(&s, vec![m], MEMORY_LIMIT_TEST, 300);
        let mut game = Fake::hunt();
        game.creatures.push(CreatureInfo {
            id: 1,
            alive: true,
            ..Default::default()
        });
        rt.start(&mut game);
        rt.new_hunt(&mut game, 1);
        rt.hunt_start(&mut game);
        texts(&rt.take_lines())
    });
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(t[0].starts_with("true false false"), "{t:?}");
}

#[test]
fn a_mod_that_fills_the_memory_stops_mods_not_the_game() {
    // The limit is for all mods together: a mod that keeps what it took
    // leaves the others none, and the game's own calls into Lua fail too.
    // They fail as errors, logged; nothing aborts.
    let t = within(60, || {
        let s = Scratch::new("memory");
        let a = s.add_mod(
            "a",
            &[(
                "main.lua",
                r#"big = {}
                   print("a full", pcall(function()
                     for i = 1, 1e9 do big[i] = string.rep("x", 100) .. i end
                   end))"#,
            )],
        );
        let b = s.add_mod(
            "b",
            &[(
                "main.lua",
                r#"on("frame", function() print("b frame") end)"#,
            )],
        );
        let mut rt = quick(&s, vec![a, b], 16 << 20, 300);
        let mut game = Fake::hunt();
        rt.start(&mut game);
        for _ in 0..3 {
            rt.tick(&mut game);
            rt.frame(&mut game, 0.01);
        }
        rt.new_hunt(&mut game, 1);
        rt.hunt_start(&mut game);
        rt.key(&mut game, "A", 4, true);
        let mut ev = TickEvent::Shot { weapon: 0 };
        rt.hook(&mut game, &mut ev);
        rt.unload(&mut game);
        let status = rt.status();
        let t = texts(&rt.take_lines());
        drop(rt);
        (t, status)
    });
    let (t, status) = t;
    assert!(t[0].starts_with("a full false"), "{t:?}");
    assert!(status[0].1.is_none(), "a caught its error: {status:?}");
    assert!(
        status[1].1.as_deref().is_some_and(|e| e.contains("memory")),
        "{status:?}"
    );
}

#[test]
fn mods_reload_is_ignored_while_the_mods_load() {
    let reloads = |main: &'static str| {
        within(30, move || {
            let s = Scratch::new("reload");
            let m = s.add_mod("a", &[("main.lua", main)]);
            let mut rt = quick(&s, vec![m], MEMORY_LIMIT_TEST, 300);
            let mut game = Fake::hunt();
            rt.start(&mut game);
            let mut n = 0;
            for _ in 0..10 {
                rt.frame(&mut game, 0.01);
                if rt.reload_requested() {
                    n += 1;
                    rt.reload(&mut game).unwrap();
                }
            }
            (n, texts(&rt.take_lines()))
        })
    };
    // Asked while loading, it would load them again every frame.
    let (n, t) = reloads("mods.reload()");
    assert_eq!(n, 0);
    assert_eq!(t, ["mods.reload() is ignored while the mods load"]);
    let (n, _) = reloads(r#"on("mods_loaded", function() mods.reload() end)"#);
    assert_eq!(n, 0);
    // Later it reloads at the next frame (here every frame: each new load
    // asks again, as this mod is written to).
    let (n, _) = reloads(r#"on("frame", function() mods.reload() end)"#);
    assert_eq!(n, 10);
}
