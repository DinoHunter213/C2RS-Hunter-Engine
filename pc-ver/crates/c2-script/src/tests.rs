//! The runtime against a small fake game: synthetic mods written to a
//! scratch folder, run, and judged by what they print.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::host::*;
use crate::{Config, Line, Runtime, ScriptMod};

mod hardening;
mod hunt;
mod look;
mod mods;

/// A new, empty folder of this test's own, removed afterwards.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new(name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("c2-script-{name}-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// A mod folder `id` with these files.
    pub(crate) fn add_mod(&self, id: &str, files: &[(&str, &str)]) -> ScriptMod {
        let dir = self.0.join("mods").join(id);
        for (name, text) in files {
            let p = dir.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        ScriptMod::read(&dir).unwrap()
    }

    fn data(&self) -> PathBuf {
        self.0.join("save")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A game with a flat map at height 100, one hunter and a list of
/// creatures.
#[derive(Default)]
pub(crate) struct Fake {
    in_hunt: bool,
    paused: bool,
    hunter: PlayerInfo,
    pub(crate) creatures: Vec<CreatureInfo>,
    pub(crate) next_id: u32,
    messages: Vec<String>,
    credits: i64,
    hunt_credits: i64,
    rules: Option<Rules>,
    /// `player.maxHealth` and species writes, as the game got them.
    edits: Vec<String>,
    pub(crate) drawn: Option<WeatherDraw>,
    pub(crate) strikes: Vec<Strike>,
    pub(crate) thunder: Vec<(u64, Strike)>,
    pub(crate) wind: WindInfo,
    pub(crate) hud: std::collections::HashMap<String, HudLook>,
    pub(crate) menu: bool,
    pub(crate) sounds: Vec<SoundPlay>,
    pub(crate) ambience: f64,
    pub(crate) held: Vec<String>,
    pub(crate) ticks: u64,
    /// Species changes and the world's switches of the tests.
    pub(crate) species_edits: Vec<(usize, SpeciesChange)>,
    pub(crate) world: FakeWorld,
}

/// What the fake hunt keeps of the creature actions and world switches.
#[derive(Default)]
pub(crate) struct FakeWorld {
    pub(crate) invisible: bool,
    pub(crate) frozen: bool,
    pub(crate) next_time: Option<&'static str>,
    pub(crate) follow: Option<(u32, f64)>,
    pub(crate) sounds: Vec<(u32, usize)>,
    pub(crate) hunter_killed_by: Option<u32>,
    pub(crate) god: bool,
}

impl Fake {
    pub(crate) fn hunt() -> Self {
        Self {
            in_hunt: true,
            hunter: PlayerInfo {
                pos: [1000.0, 100.0, -1000.0],
                yaw: 90.0,
                health: 128.0,
                max_health: 128.0,
                alive: true,
                ..Default::default()
            },
            wind: WindInfo {
                yaw: 45.0,
                speed: 10.0,
                target_yaw: 45.0,
                target_speed: 10.0,
                ..Default::default()
            },
            ambience: 1.0,
            ..Default::default()
        }
    }
}

/// The fake map's own weather.
pub(crate) fn fake_map() -> MapWeather {
    MapWeather {
        values: WeatherValues {
            fog_start: 9000.0,
            fog_end: 15000.0,
            sky: [0.5, 0.6, 0.8],
            sun: [1.0, 1.0, 1.0],
            shadow: [0.5, 0.5, 0.55],
            sky_plane: [1.0, 1.0, 1.0, 1.0],
            clouds_speed: 1.0,
            snow: 0.0,
            ..Default::default()
        },
        view_distance: 15000.0,
        fogs: vec![FogVolume {
            altitude: 2000.0,
            poisonous: false,
        }],
        waters: vec![WaterInfo {
            level: 1500.0,
            color: [0.1, 0.3, 0.3],
            opacity: 0.5,
        }],
    }
}

impl Host for Fake {
    fn game(&self) -> GameInfo {
        GameInfo {
            id: "c2".into(),
            version: "0.0-test".into(),
            platform: "linux".into(),
            language: "en".into(),
        }
    }
    fn stage(&self) -> Stage {
        if self.in_hunt {
            Stage::Hunt
        } else {
            Stage::MenuMain
        }
    }
    fn paused(&self) -> bool {
        self.paused
    }
    fn message(&mut self, text: &str, _seconds: f64) {
        self.messages.push(text.to_string());
    }
    fn species(&self) -> Vec<SpeciesInfo> {
        ["Moshops", "T-Rex"]
            .iter()
            .enumerate()
            .map(|(i, name)| SpeciesInfo {
                id: format!("c2:{}", name.to_lowercase()),
                kind: i as i64,
                name: name.to_string(),
                predator: i == 1,
                loaded: true,
                health: 100.0,
                ..Default::default()
            })
            .collect()
    }
    fn player(&self) -> Option<PlayerInfo> {
        self.in_hunt.then(|| self.hunter.clone())
    }
    fn ground(&self, _x: f64, _z: f64) -> Option<f64> {
        self.in_hunt.then_some(100.0)
    }
    fn creatures(&self) -> Vec<CreatureInfo> {
        self.creatures.clone()
    }
    fn creature(&self, id: u32) -> Option<CreatureInfo> {
        self.creatures.iter().find(|c| c.id == id).cloned()
    }
    fn spawn(&mut self, species: usize, x: f64, z: f64, yaw: f64) -> Option<u32> {
        if !self.in_hunt {
            return None;
        }
        self.next_id += 1;
        self.creatures.push(CreatureInfo {
            id: self.next_id,
            index: self.creatures.len(),
            species,
            alive: true,
            pos: [x, 100.0, z],
            yaw,
            health: 100.0,
            max_health: 100.0,
            scale: 1.0,
            ..Default::default()
        });
        Some(self.next_id)
    }
    fn credits(&self) -> i64 {
        self.credits
    }
    fn add_credits(&mut self, n: i64) -> Option<i64> {
        self.credits += n;
        Some(self.credits)
    }
    fn hunt(&self) -> Option<HuntInfo> {
        self.in_hunt.then(|| HuntInfo {
            credits: self.hunt_credits,
            ..Default::default()
        })
    }
    fn set_hunt(&mut self, change: HuntChange) -> bool {
        match change {
            HuntChange::Credits(n) if self.in_hunt => self.hunt_credits = n,
            _ => return false,
        }
        true
    }
    fn rules(&self) -> Rules {
        self.rules.unwrap_or_default()
    }
    fn set_rules(&mut self, rules: Rules) {
        self.rules = Some(rules);
    }
    fn set_max_health(&mut self, health: f64) -> bool {
        self.edits.push(format!("maxHealth {health}"));
        true
    }
    fn change_creature(&mut self, id: u32, change: CreatureChange) -> bool {
        let Some(i) = self.creatures.iter().position(|c| c.id == id) else {
            return false;
        };
        let c = &mut self.creatures[i];
        match change {
            CreatureChange::Kill if !c.alive => return false,
            CreatureChange::Kill => {
                c.alive = false;
                c.health = 0.0;
            }
            CreatureChange::Remove => {
                self.creatures.remove(i);
                for (n, c) in self.creatures.iter_mut().enumerate() {
                    c.index = n;
                }
            }
            CreatureChange::Pos { x, y, z } => c.pos = [x, y.unwrap_or(100.0), z],
            CreatureChange::Yaw(y) => c.yaw = y,
            CreatureChange::Health(h) => c.health = h,
            CreatureChange::Scale(s) => c.scale = s,
            CreatureChange::Ai(b) => c.ai = b,
            CreatureChange::Tame(b) => c.tame = b,
            CreatureChange::Speed(v) => c.speed = v,
            CreatureChange::Sight(v) => c.sight = v,
            CreatureChange::Tint(t) => c.tint = t,
            CreatureChange::Bleeding(s) => c.bleeding = s,
            CreatureChange::Skid { time, x, z } => c.skid = (time, x, z),
            CreatureChange::Hurt { damage, .. } => {
                c.health -= damage;
                c.alive = c.health > 0.0;
            }
            _ => {}
        }
        true
    }
    fn map_weather(&self) -> Option<MapWeather> {
        self.in_hunt.then(fake_map)
    }
    fn time_of_day(&self) -> Option<&'static str> {
        self.in_hunt.then_some("day")
    }
    fn draw_weather(&mut self, sky: Option<&WeatherDraw>) {
        self.drawn = sky.cloned();
    }
    fn strike(&mut self, strike: Strike) {
        self.strikes.push(strike);
    }
    fn thunder(&mut self, strike: Strike) {
        self.thunder.push((self.ticks, strike));
    }
    fn wind(&self) -> Option<WindInfo> {
        self.in_hunt.then_some(self.wind)
    }
    fn set_wind(&mut self, change: WindChange) -> bool {
        match change {
            WindChange::Yaw(y) => self.wind.yaw = y,
            WindChange::Speed(s) => self.wind.speed = s,
            WindChange::Locked(l) => self.wind.locked = l,
        }
        self.in_hunt
    }
    fn hud_parts(&self) -> Vec<HudPart> {
        vec![
            HudPart {
                name: "compass",
                description: "the compass",
                movable: true,
            },
            HudPart {
                name: "menu",
                description: "the MENU button",
                movable: false,
            },
        ]
    }
    fn set_hud(&mut self, name: &str, look: HudLook) {
        self.hud.insert(name.to_string(), look);
    }
    fn hunt_menu(&mut self, open: Option<bool>) -> bool {
        if let Some(o) = open {
            self.menu = o && self.in_hunt;
        }
        self.menu
    }
    fn play_sound(&mut self, sound: &SoundPlay) -> bool {
        let ok =
            sound.wav.as_ref().is_some_and(|w| w.starts_with(b"RIFF")) || sound.name == "game.wav";
        if ok {
            self.sounds.push(sound.clone());
        }
        ok
    }
    fn set_ambience(&mut self, factor: f64) {
        self.ambience = factor;
    }
    fn key_down(&self, key: &str) -> bool {
        self.held.iter().any(|k| k == key)
    }
    fn binding(&self, action: &str) -> (Option<String>, Option<String>) {
        match action {
            "fire" => (Some("Mouse Left".into()), None),
            _ => (None, None),
        }
    }
    fn species_at(&self, i: usize) -> Option<SpeciesInfo> {
        let mut sp = self.species().into_iter().nth(i)?;
        for (_, e) in self.species_edits.iter().filter(|(n, _)| *n == i) {
            sp.edit(e);
        }
        Some(sp)
    }
    fn set_species(&mut self, i: usize, change: SpeciesChange) -> bool {
        self.edits.push(format!("{i} {change:?}"));
        self.species_edits.push((i, change));
        true
    }
    fn species_anims(&self, _i: usize) -> Vec<AnimInfo> {
        ["Run", "Walk", "Roar", "Die"]
            .iter()
            .map(|n| AnimInfo {
                name: n.to_string(),
                fps: 20.0,
                frames: 20,
                length: 1.0,
                sound: -1,
            })
            .collect()
    }
    fn animate(&mut self, id: u32, dt: f64) -> bool {
        let Some(c) = self.creatures.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        let t = c.anim_time + dt;
        c.anim_time = t % 1.0;
        t >= 1.0
    }
    fn creature_sound(&mut self, id: u32, n: usize, _volume: f64) -> bool {
        self.world.sounds.push((id, n));
        true
    }
    fn follow(&mut self, id: Option<u32>, distance: f64) {
        self.world.follow = id.map(|id| (id, distance));
    }
    fn attack_hunter(&mut self, id: u32, force: bool) -> bool {
        let at = self.hunter.pos;
        self.creature(id)
            .is_some_and(|c| force || (c.pos[0] - at[0]).hypot(c.pos[2] - at[2]) < 300.0)
    }
    fn kill_hunter(&mut self, id: u32) -> bool {
        if self.world.god {
            return false;
        }
        self.world.hunter_killed_by = Some(id);
        self.hunter.alive = false;
        true
    }
    fn bite(&mut self, id: u32, victim: u32) -> bool {
        match (self.creature(id), self.creature(victim)) {
            (Some(a), Some(v)) => (a.pos[0] - v.pos[0]).hypot(a.pos[2] - v.pos[2]) < 300.0,
            _ => false,
        }
    }
    fn wander(&mut self, id: u32, radius: f64) -> Option<(f64, f64)> {
        let c = self.creatures.iter_mut().find(|c| c.id == id)?;
        c.target = (c.pos[0] + radius / 2.0, c.pos[2]);
        Some(c.target)
    }
    fn jump(&mut self, id: u32) -> bool {
        let Some(c) = self.creatures.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        c.jumping = c.species == 1;
        c.jumping
    }
    fn roar(&mut self, id: u32, _face: Option<(f64, f64)>) -> bool {
        self.creature(id).is_some()
    }
    fn invisible(&mut self, on: Option<bool>) -> bool {
        if let Some(on) = on {
            self.world.invisible = on;
        }
        self.world.invisible
    }
    fn frozen(&mut self, on: Option<bool>) -> bool {
        if let Some(on) = on {
            self.world.frozen = on;
        }
        self.world.frozen
    }
    fn trace(&self, from: [f64; 3], to: [f64; 3]) -> Option<TraceHit> {
        // The ground is at 100; a creature stands where the line passes.
        if let Some(c) = self.creatures.iter().find(|c| {
            let (dx, dz) = (to[0] - from[0], to[2] - from[2]);
            let l = dx.hypot(dz).max(1e-9);
            let t = ((c.pos[0] - from[0]) * dx + (c.pos[2] - from[2]) * dz) / (l * l);
            let (px, pz) = (from[0] + dx * t, from[2] + dz * t);
            (0.0..=1.0).contains(&t) && (px - c.pos[0]).hypot(pz - c.pos[2]) < 100.0
        }) {
            return Some(TraceHit {
                what: "creature",
                pos: c.pos,
                creature: Some(c.id),
            });
        }
        (to[1] < 100.0).then(|| {
            let t = (from[1] - 100.0) / (from[1] - to[1]);
            TraceHit {
                what: "terrain",
                pos: [
                    from[0] + (to[0] - from[0]) * t,
                    100.0,
                    from[2] + (to[2] - from[2]) * t,
                ],
                creature: None,
            }
        })
    }
    fn next_time(&mut self, t: Option<Option<&'static str>>) -> Option<&'static str> {
        if let Some(t) = t {
            self.world.next_time = t;
        }
        self.world.next_time
    }
    fn random_point(&mut self, q: &PointQuery) -> Option<(f64, f64)> {
        // Land everywhere, at height 100.
        if q.water || q.near_water.is_some() || q.min_height.is_some_and(|h| h > 100.0) {
            return None;
        }
        let d = q.min_hunter_distance.unwrap_or(0.0) + 10.0;
        Some((self.hunter.pos[0] + d, self.hunter.pos[2]))
    }
}

pub(crate) fn runtime(s: &Scratch, mods: Vec<ScriptMod>) -> Runtime {
    Runtime::new(mods, Config::new(s.data(), 1)).unwrap()
}

pub(crate) fn texts(lines: &[Line]) -> Vec<String> {
    lines.iter().map(|l| l.text.clone()).collect()
}

/// Runs `main` from the main menu for `ticks` ticks; what it printed.
fn run_menu(main: &str, ticks: u32) -> Vec<Line> {
    let s = Scratch::new("menu");
    let m = s.add_mod("t", &[("main.lua", main)]);
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::default();
    rt.start(&mut game);
    for _ in 0..ticks {
        rt.tick(&mut game);
    }
    rt.take_lines()
}

#[test]
fn print_joins_with_spaces_and_tags_the_mod() {
    let lines = run_menu("print('a', 1, true, nil)", 0);
    assert_eq!(
        lines,
        vec![Line {
            mod_id: "t".into(),
            text: "a 1 true nil".into(),
            error: false
        }]
    );
}

#[test]
fn the_sandbox_has_no_io_and_only_safe_os() {
    let lines = run_menu(
        r#"
        print(io == nil, os.execute == nil, os.getenv == nil, type(os.time()), debug == nil, package == nil)
        print(load("return 1 + 1")())
        local f, err = load(string.dump(function() end))
        print(f == nil, err ~= nil)
        print(getmetatable("") == false)
        print(pcall(require, "../secret"))
        "#,
        0,
    );
    let t = texts(&lines);
    assert_eq!(t[0], "true true true number true true");
    assert_eq!(t[1], "2");
    assert_eq!(t[2], "true true");
    assert_eq!(t[3], "true");
    assert!(t[4].starts_with("false"), "{t:?}");
}

#[test]
fn require_loads_own_modules_once() {
    let s = Scratch::new("require");
    let m = s.add_mod(
        "t",
        &[
            (
                "main.lua",
                "local a = require('lib.util') local b = require('lib.util') print(a.n, a == b, n)",
            ),
            ("lib/util.lua", "n = (n or 0) + 1 return {n = n}"),
        ],
    );
    let mut rt = runtime(&s, vec![m]);
    rt.start(&mut Fake::default());
    assert_eq!(texts(&rt.take_lines()), vec!["1 true 1"]);
}

#[test]
fn mods_have_their_own_globals_and_share_exports() {
    let s = Scratch::new("exports");
    let a = s.add_mod(
        "alib",
        &[(
            "main.lua",
            "x = 'a' mod.exports.hello = function() return 'hi' end math.extra = 1",
        )],
    );
    let b = s.add_mod(
        "b",
        &[
            ("mod.json", r#"{"name": "B", "requires": ["alib"]}"#),
            (
                "main.lua",
                "on('mods_loaded', function() print(x, mods.get('alib').hello(), math.extra, mods.has('alib')) end)",
            ),
        ],
    );
    // b first: `requires` still runs alib before it.
    let mut rt = runtime(&s, vec![b, a]);
    rt.start(&mut Fake::default());
    assert_eq!(texts(&rt.take_lines()), vec!["nil hi nil true"]);
}

#[test]
fn events_run_by_priority_and_return_the_table() {
    let lines = run_menu(
        r#"
        local order = {}
        on("x:e", function(e) order[#order + 1] = "low" end, -1)
        local id = on("x:e", function(e) order[#order + 1] = "mid"; e.v = (e.v or 0) + 1 end)
        on("x:e", function(e) order[#order + 1] = "high" end, 5)
        events.once("x:e", function(e) order[#order + 1] = "once" end)
        local e = events.emit("x:e", {v = 41})
        print(table.concat(order, " "), e.v, e.name)
        print(events.off(id), events.off(id), events.has("x:e"), events.has("x:none"))
        events.emit("x:e")
        print(table.concat(order, " "))
        "#,
        0,
    );
    assert_eq!(
        texts(&lines),
        vec![
            "high mid once low 42 x:e",
            "true false true false",
            "high mid once low high low"
        ]
    );
}

#[test]
fn timers_count_ticks_of_game_time() {
    // core_basics' timer checks, on the 10 ms tick.
    let lines = run_menu(
        r#"
        local start = timer.now()
        local fired_at, ticks, every
        timer.after(0.5, function(id) fired_at = timer.now() end)
        every = timer.every(0.2, function()
          ticks = (ticks or 0) + 1
          if ticks == 3 then timer.cancel(every) end
        end)
        timer.after(1.5, function()
          print(fired_at - start, ticks, timer.cancel(every))
        end)
        timer.after(0, function() print("next tick", timer.now()) end)
        local n = 0
        local function again() n = n + 1; if n < 3 then timer.after(0, again) else print("chain", timer.now()) end end
        timer.after(0, again)
        "#,
        200,
    );
    assert_eq!(
        texts(&lines),
        vec!["next tick 0.01", "chain 0.03", "0.5 3 false"]
    );
}

#[test]
fn an_error_stops_only_that_mod_and_names_the_line() {
    let s = Scratch::new("error");
    let bad = s.add_mod(
        "bad",
        &[("main.lua", "\n\non('x:go', function() local t = nil; return t.field end)\ntimer.every(1, function() end)")],
    );
    let good = s.add_mod(
        "good",
        &[("main.lua", "on('x:go', function() print('still here') end)")],
    );
    let mut rt = runtime(&s, vec![bad, good]);
    let mut game = Fake::default();
    rt.start(&mut game);
    rt.enter_test(&mut game, "x:go");
    rt.enter_test(&mut game, "x:go");
    let lines = rt.take_lines();
    let errors: Vec<&Line> = lines.iter().filter(|l| l.error).collect();
    assert_eq!(errors.len(), 1, "{lines:?}");
    assert_eq!(errors[0].mod_id, "bad");
    assert!(errors[0].text.contains("main.lua:3:"), "{}", errors[0].text);
    assert_eq!(lines.iter().filter(|l| l.text == "still here").count(), 2);
    assert!(rt.status()[0].1.is_some() && rt.status()[1].1.is_none());
}

#[test]
fn the_watchdog_stops_endless_loops_even_inside_pcall() {
    let s = Scratch::new("watchdog");
    let m = s.add_mod(
        "loop",
        &[(
            "main.lua",
            "on('x:go', function() while true do pcall(function() while true do end end) end end)",
        )],
    );
    let mut config = Config::new(s.data(), 1);
    config.watchdog = Duration::from_millis(200);
    let mut rt = Runtime::new(vec![m], config).unwrap();
    let mut game = Fake::default();
    rt.start(&mut game);
    rt.enter_test(&mut game, "x:go");
    let lines = rt.take_lines();
    assert!(
        lines.iter().any(|l| l.error && l.text.contains("too long")),
        "{lines:?}"
    );
}

#[test]
fn the_memory_limit_stops_a_greedy_mod() {
    let s = Scratch::new("memory");
    let m = s.add_mod(
        "greedy",
        &[(
            "main.lua",
            "local t = {} for i = 1, 1e9 do t[i] = string.rep('x', 1000) .. i end",
        )],
    );
    let mut config = Config::new(s.data(), 1);
    config.memory_limit = 16 << 20;
    let mut rt = Runtime::new(vec![m], config).unwrap();
    rt.start(&mut Fake::default());
    assert!(rt.status()[0].1.is_some());
}

#[test]
fn json_and_mod_data() {
    let s = Scratch::new("data");
    let m = s.add_mod(
        "t",
        &[
            ("main.lua", r#"
            local back = json.decode(json.encode({a = 1, b = {true, false, "x"}}))
            print(back.a, back.b[3], json.decode("{broken"))
            print(mod.save({count = 3}), mod.load().count)
            print(mod.writeData("dir/a.txt", "hello"), mod.readData("dir/a.txt"), inspect(mod.dataFiles()))
            print(mod.deleteData("dir/a.txt"), mod.readData("dir/a.txt"), mod.writeData("../x", "no"))
            print(type(mod.read("main.lua")), mod.read("../x"), mod.exists("main.lua"), inspect(mod.files()))
            print(mod.setting("loud", true), mod.settings.loud, mod.id, mod.name)
            "#),
        ],
    );
    let mut rt = runtime(&s, vec![m]);
    rt.start(&mut Fake::default());
    let t = texts(&rt.take_lines());
    assert_eq!(
        t[0].split(' ').take(3).collect::<Vec<_>>(),
        vec!["1", "x", "nil"]
    );
    assert_eq!(t[1], "true 3");
    assert_eq!(t[2], r#"true hello {"dir/a.txt"}"#);
    assert_eq!(t[3], "true nil nil ../x: not a name in the data folder");
    assert_eq!(t[4], r#"string nil true {"main.lua"}"#);
    assert_eq!(t[5], "true true t t");
    // Everything of a mod's in its own folder.
    let own = s.data().join("moddata").join("t");
    assert!(own.join("save.json").is_file());
    assert!(own.join("data").join("dir").is_dir());
}

#[test]
fn extras_class_and_inspect() {
    let lines = run_menu(
        r#"
        print(math.clamp(5, 0, 3), math.round(2.5), math.sign(-2), math.yaw(0, 0, 1, 0), math.angleDiff(350, 10))
        print(inspect(("a, b,c"):split(",")), ("  x "):trim(), ("abc"):startsWith("ab"), ("abc"):endsWith("bc"))
        print(inspect(table.keys({b = 1, a = 2})), table.count({1, 2, x = 3}), inspect(table.map({1, 2}, function(v) return v * 2 end)))
        local A = class()
        function A:init(n) self.n = n end
        function A:twice() return self.n * 2 end
        local B = class(A)
        print(B(4):twice(), B.super == A)
        print(inspect({1, "two", {x = {y = {z = 1}}}}))
        "#,
        0,
    );
    assert_eq!(
        texts(&lines),
        vec![
            "3 3 -1 90.0 20",
            r#"{"a", " b", "c"} x true true"#,
            r#"{"a", "b"} 3 {2, 4}"#,
            "8 true",
            r#"{1, "two", {x = {y = {...}}}}"#,
        ]
    );
}

#[test]
fn random_is_seeded_by_the_game() {
    let main = "print(math.random(1000000), math.random(1000000))";
    assert_eq!(run_menu(main, 0), run_menu(main, 0));
}
