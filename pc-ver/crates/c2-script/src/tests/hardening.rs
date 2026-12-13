//! Scripts that try to hang the game, flood its memory or log, or stop
//! other mods. Each runs on a thread of its own with a time limit, so a
//! hang fails the test instead of stopping the run.

use super::*;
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
