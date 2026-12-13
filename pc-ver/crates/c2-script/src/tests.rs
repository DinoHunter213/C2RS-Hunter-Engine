//! The runtime against a small fake game: synthetic mods written to a
//! scratch folder, run, and judged by what they print.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::host::*;
use crate::{Config, Line, Runtime, ScriptMod};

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

#[test]
fn creatures_in_a_hunt() {
    let s = Scratch::new("hunt");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            local spawned, killed = {}, {}
            on("spawn", function(e) spawned[#spawned + 1] = e.creature end)
            on("kill", function(e) killed[#killed + 1] = e end)
            on("hunt_start", function()
              print(game.inHunt(), world.spawn("c2:t-rex", 0, 0) ~= nil)
              local x, y, z = player.pos()
              local c = world.spawnNear("t-rex", 3000)
              print(c.valid, c.alive, c.species, c.name, c.index, spawned[#spawned] == c)
              print(math.floor(c.x - x + 0.5), math.floor(c.z - z + 0.5), c.yaw, world.count())
              c.data.mine = true
              print(c:kill(), c.alive, #killed, killed[1].creature == c, c:kill(), c.data.mine)
              c.health = 0
              print(#killed, world.count(), world.count({all = true}), world.nearest({dead = true}) == c)
              print(pcall(function() c.target = c end))
              keep = c
            end)
            on("new_hunt", function()
              print("stale", keep and keep.valid, pcall(function() return keep.x end))
              print(world.spawn("c2:t-rex", 0, 0))
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 7);
    rt.hunt_start(&mut game);
    rt.new_hunt(&mut game, 8);
    let t = texts(&rt.take_lines());
    assert!(t[0].starts_with("stale nil false"), "{t:?}");
    assert_eq!(t[1], "nil");
    assert_eq!(t[2], "true true");
    assert_eq!(t[3], "true true c2:t-rex T-Rex 1 true");
    assert_eq!(t[4], "3000 0 270.0 2");
    assert_eq!(t[5], "true false 1 true false true");
    assert_eq!(t[6], "1 1 2 true");
    assert!(
        t[7].starts_with("false") && t[7].contains("itself"),
        "{t:?}"
    );
    assert!(t[8].starts_with("stale false false"), "{t:?}");
    assert!(t[8].contains("creature #2 no longer exists"), "{t:?}");
}

#[test]
fn tick_events_change_what_happens_and_cancel_it() {
    let s = Scratch::new("tick");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            on("hit", function(e)
              print("hit", e.creature.species, e.weapon, e.damage, e.mortal)
              e.damage = e.damage * 2
              e.cancelled = e.weapon == 1
            end)
            on("trophy", function(e) e.points = 99; e.cancelled = true end)
            on("player_death", function(e) print("death", e.cause, e.killer); e.cancelled = true end)
            on("noise", function(e) e.radius = "far" end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    let id = game.spawn(1, 0.0, 0.0, 0.0).unwrap();
    let mut hit = TickEvent::Hit {
        creature: id,
        weapon: 0,
        damage: 4.0,
        mortal: false,
    };
    assert!(!rt.hook(&mut game, &mut hit));
    assert!(matches!(hit, TickEvent::Hit { damage, .. } if damage == 8.0));
    let mut hit = TickEvent::Hit {
        creature: id,
        weapon: 1,
        damage: 4.0,
        mortal: false,
    };
    assert!(rt.hook(&mut game, &mut hit), "cancelled");
    // `trophy` cannot be cancelled; its points are written back.
    let mut trophy = TickEvent::Trophy {
        creature: id,
        points: 10,
    };
    assert!(!rt.hook(&mut game, &mut trophy));
    assert_eq!(
        trophy,
        TickEvent::Trophy {
            creature: id,
            points: 99
        }
    );
    assert!(rt.hook(&mut game, &mut TickEvent::PlayerDeath { killer: None }));
    // Not a number: the radius stays.
    let mut noise = TickEvent::Noise {
        pos: [0.0; 3],
        radius: 500.0,
    };
    assert!(!rt.hook(&mut game, &mut noise));
    assert!(matches!(noise, TickEvent::Noise { radius, .. } if radius == 500.0));
    // Nobody listens: nothing runs.
    let mut call = TickEvent::Call {
        species: "c2:t-rex".into(),
    };
    assert!(!rt.hook(&mut game, &mut call));
    let t = texts(&rt.take_lines());
    assert_eq!(t[0], "hit c2:t-rex 0 4.0 false");
    assert_eq!(t[2], "death environment nil");
}

#[test]
fn huge_values_stay_in_the_games_range() {
    let s = Scratch::new("huge-values");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            on("hunt_start", function()
              player.maxHealth(1e7)
              local sp = world.species("c2:moshops")
              sp.health = 1e10
              sp.scaleMin = 1e7
              sp.scaleRange = 1e7
              sp.killCamera = {height = 1e300, distance = -5}
              print(pcall(function() sp.killCamera = {waterHeight = 0/0} end))
              print(pcall(function() sp.killCamera = {distance = -math.huge} end))
              print(pcall(hunt.balance, "SCORE_BONUS_NO_RADAR", 0/0))
              print(pcall(hunt.balance, "SCORE_BONUS_NO_RADAR", math.huge))
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::hunt();
    rt.start(&mut game);
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    assert_eq!(
        game.edits,
        [
            "maxHealth 1000000",
            "0 Health(1000000.0)",
            "0 ScaleMin(100.0)",
            "0 ScaleRange(100.0)",
            "0 KillCamera(Some(KillCamera { height: 20000.0, distance: 0.0, water_height: 20000.0, \
             water_distance: 0.0, water_depth: 0.0 }))"
        ]
    );
    let t = texts(&rt.take_lines());
    assert_eq!(t.len(), 4, "{t:?}");
    for line in &t {
        assert!(
            line.starts_with("false") && line.contains("finite"),
            "{t:?}"
        );
    }
    assert_eq!(game.rules, None, "no balance was set");
}

#[test]
fn hunt_counters_rules_and_balance() {
    let s = Scratch::new("hunt-api");
    let m = s.add_mod(
        "t",
        &[(
            "main.lua",
            r#"
            print(hunt.credits(), hunt.rules.relocateDelay)
            hunt.rules.scoreMultiplier = 3
            on("hunt_start", function()
              print(hunt.credits(), hunt.credits(5), hunt.credits())
              local r = hunt.rules
              print(r.relocateDelay, r.resupplyInWater, math.type(r.flyerCredits), r.scoreMultiplier)
              r.relocateDelay = 30
              print(r.relocateDelay, tostring(r))
              print(hunt.balance("SCORE_BONUS_CAMOUFLAGE", 7), r.bonusCamouflage,
                hunt.balance("SCORE_BONUS_CAMOUFLAGE", nil), hunt.balance("NO_SUCH_KEY"))
              print(pcall(function() r.noSuchRule = 1 end))
              print(player.addCredits(10), player.credits())
            end)
            "#,
        )],
    );
    let mut rt = runtime(&s, vec![m]);
    let mut game = Fake::default();
    rt.start(&mut game);
    game.in_hunt = true;
    rt.new_hunt(&mut game, 1);
    rt.hunt_start(&mut game);
    let t = texts(&rt.take_lines());
    assert_eq!(t[0], "nil 60.0");
    assert_eq!(t[1], "0 5 5");
    assert_eq!(t[2], "60.0 false integer 3.0");
    assert_eq!(t[3], "30.0 HuntRules");
    assert_eq!(t[4], "7.0 7.0 0.0 nil");
    assert!(
        t[5].starts_with("false") && t[5].contains("no rule noSuchRule"),
        "{t:?}"
    );
    assert_eq!(t[6], "10 10");
}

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
