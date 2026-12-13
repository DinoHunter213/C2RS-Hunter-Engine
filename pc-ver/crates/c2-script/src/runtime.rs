//! The Lua state, the mods in it, and the game's entry points.
//!
//! One Lua state holds every mod; each mod runs in its own environment
//! (`sandbox`). The game calls in through [`Runtime`]'s methods, each
//! with the game as a [`Host`]: for the length of that call the API
//! functions reach it through a scoped bridge function, so nothing of the
//! game is kept between calls.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mlua::{
    AnyUserData, Function, HookTriggers, IntoLuaMulti, Lua, LuaOptions, MultiValue, StdLib, Table,
    Value, VmState,
};

use crate::host::{Host, TickEvent};
use crate::manifest::ScriptMod;

/// Game time a tick adds: C2RS's fixed simulation step.
pub const TICK_MS: u64 = 10;

/// The events of script API 1 this edition fires (a mod's own events,
/// `"mymod:thing"`, come through `events.emit`).
pub const EVENTS: &[&str] = &[
    "mods_loaded",
    "unload",
    "frame",
    "new_hunt",
    "hunt_start",
    "hunt_end",
    "spawn",
    "shot",
    "hit",
    "creature_damage",
    "kill",
    "player_death",
    "noise",
    "trophy",
    "call",
    "weapon_change",
    "player_damage",
    "key",
];

/// How long one call into the scripts may run.
pub const WATCHDOG: Duration = Duration::from_secs(3);

/// Lua memory for all mods together.
pub const MEMORY_LIMIT: usize = 128 << 20;

/// Most a mod's data folder (`mod.writeData`) holds: bytes, and files.
pub const DATA_BYTES: u64 = 64 << 20;
pub const DATA_FILES: usize = 1000;

/// Printed lines kept for the game to collect, at most.
const MAX_LINES: usize = 10_000;

/// The longest line kept of what a mod prints (or of an error that stops
/// it), in bytes; the rest is cut. Lines are kept outside Lua's memory, so
/// without it a mod printing a long string in a loop could take gigabytes.
pub(crate) const MAX_LINE: usize = 4096;

/// Where and how scripts run.
#[derive(Debug, Clone)]
pub struct Config {
    /// The save folder: each mod keeps its data in `moddata/<id>/` there.
    pub data_dir: PathBuf,
    pub memory_limit: usize,
    pub watchdog: Duration,
    /// Each mod's data folder: at most this many bytes and files.
    pub data_bytes: u64,
    pub data_files: usize,
    /// `math.random`'s seed when the scripts start.
    pub seed: i64,
}

impl Config {
    pub fn new(data_dir: PathBuf, seed: i64) -> Self {
        Self {
            data_dir,
            memory_limit: MEMORY_LIMIT,
            watchdog: WATCHDOG,
            data_bytes: DATA_BYTES,
            data_files: DATA_FILES,
            seed,
        }
    }
}

/// A line a mod printed, or an error that stopped it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub mod_id: String,
    pub text: String,
    pub error: bool,
}

/// A creature's death, for the `kill` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kill {
    pub id: u32,
    /// The creature that killed it.
    pub killer: Option<u32>,
    /// The hunter's shot killed it.
    pub by_hunter: bool,
    pub tranquilized: bool,
}

/// A mod's state in the runtime.
pub(crate) struct ModSlot {
    pub(crate) info: ScriptMod,
    /// Its globals.
    pub(crate) env: Option<Table>,
    /// Its `mod` table (`mod.exports` is read from it).
    pub(crate) api: Option<Table>,
    /// `require`'s modules, by name.
    pub(crate) loaded: Option<Table>,
    /// Why it stopped.
    pub(crate) failed: Option<String>,
}

pub(crate) struct Listener {
    pub(crate) id: i64,
    pub(crate) owner: usize,
    pub(crate) priority: i64,
    pub(crate) once: bool,
    pub(crate) func: Function,
}

pub(crate) struct Timer {
    pub(crate) id: i64,
    pub(crate) owner: usize,
    pub(crate) due_ms: u64,
    pub(crate) every_ms: Option<u64>,
    pub(crate) func: Function,
}

/// What every API function shares.
pub(crate) struct Shared {
    pub(crate) config: Config,
    pub(crate) mods: RefCell<Vec<ModSlot>>,
    /// Per event, in calling order (priority, then registration).
    pub(crate) listeners: RefCell<HashMap<String, Vec<Listener>>>,
    pub(crate) next_listener: Cell<i64>,
    /// In creation order; the due ones fire by due time, then this order.
    pub(crate) timers: RefCell<Vec<Timer>>,
    pub(crate) next_timer: Cell<i64>,
    /// Game time since the scripts started.
    pub(crate) clock_ms: Cell<u64>,
    pub(crate) lines: RefCell<Vec<Line>>,
    /// Creature handles of this hunt, by creature id.
    pub(crate) handles: RefCell<HashMap<u32, AnyUserData>>,
    /// `c.data` of this hunt's creatures.
    pub(crate) data: RefCell<HashMap<u32, Table>>,
    /// Counts hunts; a handle of an older hunt is stale.
    pub(crate) hunt: Cell<u32>,
    /// The game is setting a hunt up (`new_hunt` to `hunt_start`).
    pub(crate) setup: Cell<bool>,
    pub(crate) deadline: Cell<Option<Instant>>,
    pub(crate) depth: Cell<u32>,
    pub(crate) reload: Cell<bool>,
    /// The mods' main files and `mods_loaded` are running.
    pub(crate) loading: Cell<bool>,
    /// The frame event's `dt`, for `game.dt()` outside it.
    pub(crate) bridge: Bridge,
    /// The hunt's seed, for the weather's random strikes.
    pub(crate) hunt_seed: Cell<i64>,
    /// This hunt's weather, once a script asked for it.
    pub(crate) weather: RefCell<Option<crate::weather::State>>,
    /// `world.weather.viewDistance` (lasts for later hunts).
    pub(crate) view_distance: Cell<Option<f64>>,
    /// A script locked the wind.
    pub(crate) wind_locked: Cell<bool>,
    /// HUD parts scripts changed.
    pub(crate) hud: RefCell<std::collections::BTreeMap<String, crate::host::HudLook>>,
    /// The sound files scripts played.
    pub(crate) sounds: RefCell<crate::sound::SoundFiles>,
    /// `sound.ambience`; `None`: the game's.
    pub(crate) ambience: Cell<Option<f64>>,
    /// The game's speed a script set.
    pub(crate) time_scale: Cell<Option<f64>>,
    /// The game's texts scripts replaced.
    pub(crate) texts: RefCell<std::collections::BTreeMap<String, String>>,
}

type Job = Box<dyn FnOnce(&mut dyn Host) -> Box<dyn Any>>;

/// The way from an API function to the game: during a call from the game,
/// `func` is a function made for that call that runs `job` on the game.
#[derive(Default)]
pub(crate) struct Bridge {
    func: RefCell<Option<Function>>,
    job: RefCell<Option<Job>>,
    out: RefCell<Option<Box<dyn Any>>>,
}

impl Shared {
    /// Runs `f` on the game. Outside a call from the game (which cannot
    /// happen while a script runs) it is an error.
    pub(crate) fn host<R: 'static>(
        &self,
        f: impl FnOnce(&mut dyn Host) -> R + 'static,
    ) -> mlua::Result<R> {
        let func = self
            .bridge
            .func
            .borrow()
            .clone()
            .ok_or_else(|| mlua::Error::runtime("the game is not reachable here"))?;
        *self.bridge.job.borrow_mut() = Some(Box::new(move |h| Box::new(f(h)) as Box<dyn Any>));
        func.call::<()>(())?;
        let out = self
            .bridge
            .out
            .borrow_mut()
            .take()
            .ok_or_else(|| mlua::Error::runtime("the game did not answer"))?;
        out.downcast::<R>()
            .map(|b| *b)
            .map_err(|_| mlua::Error::runtime("the game answered something else"))
    }

    pub(crate) fn mod_id(&self, m: usize) -> String {
        self.mods
            .borrow()
            .get(m)
            .map(|s| s.info.id.clone())
            .unwrap_or_default()
    }

    pub(crate) fn failed(&self, m: usize) -> bool {
        self.mods.borrow().get(m).is_none_or(|s| s.failed.is_some())
    }

    pub(crate) fn print(&self, m: usize, text: String, error: bool) {
        let total = text.len();
        self.print_cut(m, text, total, error);
    }

    /// [`Self::print`] of a line that was `total` bytes long before it was
    /// cut (`text` may hold only its start): at most [`MAX_LINE`] bytes are
    /// kept, and how many more there were.
    pub(crate) fn print_cut(&self, m: usize, text: String, total: usize, error: bool) {
        let text = cut(text, MAX_LINE, total);
        let mut lines = self.lines.borrow_mut();
        if lines.len() >= MAX_LINES {
            lines.remove(0);
        }
        lines.push(Line {
            mod_id: self.mod_id(m),
            text,
            error,
        });
    }

    /// Calls a handler of mod `m`. An error stops the mod; `None` then.
    pub(crate) fn call(
        &self,
        m: usize,
        f: &Function,
        args: impl IntoLuaMulti,
    ) -> Option<MultiValue> {
        if self.failed(m) {
            return None;
        }
        let outer = self.depth.get() == 0;
        if outer {
            self.deadline
                .set(Some(Instant::now() + self.config.watchdog));
        }
        self.depth.set(self.depth.get() + 1);
        let r = f.call::<MultiValue>(args);
        self.depth.set(self.depth.get() - 1);
        if outer {
            self.deadline.set(None);
        }
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.fail(m, &describe(&e));
                None
            }
        }
    }

    /// Stops mod `m`: its listeners and timers are dropped.
    pub(crate) fn fail(&self, m: usize, why: &str) {
        // Room for the rest of the line.
        let why = &cut(why.to_string(), MAX_LINE - 64, why.len());
        if let Some(slot) = self.mods.borrow_mut().get_mut(m) {
            if slot.failed.is_some() {
                return;
            }
            slot.failed = Some(why.to_string());
        }
        self.print(m, format!("error: {why} (the mod is stopped)"), true);
        for list in self.listeners.borrow_mut().values_mut() {
            list.retain(|l| l.owner != m);
        }
        self.timers.borrow_mut().retain(|t| t.owner != m);
    }

    pub(crate) fn listen(
        &self,
        owner: usize,
        event: &str,
        func: Function,
        priority: i64,
        once: bool,
    ) -> i64 {
        let id = self.next_listener.get() + 1;
        self.next_listener.set(id);
        let mut all = self.listeners.borrow_mut();
        let list = all.entry(event.to_string()).or_default();
        let at = list.partition_point(|l| l.priority >= priority);
        list.insert(
            at,
            Listener {
                id,
                owner,
                priority,
                once,
                func,
            },
        );
        id
    }

    /// Stops listener `id` of mod `owner` (another mod's stays).
    pub(crate) fn unlisten(&self, owner: usize, id: i64) -> bool {
        let mut found = false;
        for list in self.listeners.borrow_mut().values_mut() {
            let before = list.len();
            list.retain(|l| l.id != id || l.owner != owner);
            found |= list.len() != before;
        }
        found
    }

    pub(crate) fn has(&self, event: &str) -> bool {
        self.listeners
            .borrow()
            .get(event)
            .is_some_and(|l| !l.is_empty())
    }

    /// Calls every listener of `event` with `e` (`e.name` set), in order.
    /// Listeners added meanwhile wait for the next time; removed ones are
    /// skipped.
    pub(crate) fn emit(&self, event: &str, e: &Table) -> mlua::Result<()> {
        e.raw_set("name", event)?;
        let calls: Vec<(i64, usize, bool, Function)> = self
            .listeners
            .borrow()
            .get(event)
            .map(|l| {
                l.iter()
                    .map(|l| (l.id, l.owner, l.once, l.func.clone()))
                    .collect()
            })
            .unwrap_or_default();
        for (id, owner, once, func) in calls {
            let live = self
                .listeners
                .borrow()
                .get(event)
                .is_some_and(|l| l.iter().any(|l| l.id == id));
            if !live {
                continue;
            }
            if once {
                self.unlisten(owner, id);
            }
            self.call(owner, &func, e.clone());
        }
        Ok(())
    }

    pub(crate) fn add_timer(&self, owner: usize, seconds: f64, every: bool, func: Function) -> i64 {
        let id = self.next_timer.get() + 1;
        self.next_timer.set(id);
        let ms = ms(seconds);
        let every_ms = every.then(|| ms.max(TICK_MS));
        // At the earliest the next tick: a timer made by a timer that fires
        // cannot fire again in the same tick, without end.
        self.timers.borrow_mut().push(Timer {
            id,
            owner,
            due_ms: self.clock_ms.get() + every_ms.unwrap_or(ms).max(1),
            every_ms,
            func,
        });
        id
    }

    /// Stops timer `id` of mod `owner` (another mod's runs on).
    pub(crate) fn cancel_timer(&self, owner: usize, id: i64) -> bool {
        let mut timers = self.timers.borrow_mut();
        let before = timers.len();
        timers.retain(|t| t.id != id || t.owner != owner);
        timers.len() != before
    }

    /// Fires the timers due by now, earliest first.
    fn fire_timers(&self) {
        let now = self.clock_ms.get();
        loop {
            let next = {
                let timers = self.timers.borrow();
                timers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| t.due_ms <= now)
                    .min_by_key(|(i, t)| (t.due_ms, *i))
                    .map(|(i, _)| i)
            };
            let Some(i) = next else { break };
            let (id, owner, func, every) = {
                let mut timers = self.timers.borrow_mut();
                let t = &mut timers[i];
                let fire = (t.id, t.owner, t.func.clone(), t.every_ms);
                match t.every_ms {
                    Some(every) => t.due_ms += every,
                    None => {
                        timers.remove(i);
                    }
                }
                fire
            };
            if self.call(owner, &func, id).is_none() && every.is_some() {
                self.cancel_timer(owner, id);
            }
        }
    }
}

/// `text` cut to `max` bytes where a character starts, saying how many
/// more of its `total` there were (it may be cut short already).
fn cut(mut text: String, max: usize, total: usize) -> String {
    if total > max || text.len() > max {
        let mut end = max.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str(&format!(" ... ({} bytes more)", total.saturating_sub(end)));
    }
    text
}

/// Seconds as whole milliseconds of game time (at least 0).
fn ms(seconds: f64) -> u64 {
    if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1000.0).round().min(u64::MAX as f64 / 2.0) as u64
    } else {
        0
    }
}

/// An error as one line: Lua's message (with its file and line), without
/// the traceback.
pub(crate) fn describe(e: &mlua::Error) -> String {
    let text = match e {
        mlua::Error::CallbackError { cause, .. } => return describe(cause),
        mlua::Error::WithContext { cause, .. } => return describe(cause),
        mlua::Error::RuntimeError(s) | mlua::Error::MemoryError(s) => s.clone(),
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        other => other.to_string(),
    };
    text.lines()
        .take_while(|l| !l.starts_with("stack traceback"))
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

/// An error at the script's current line (`main.lua:12: ...`).
pub(crate) fn script_error(lua: &Lua, msg: impl std::fmt::Display) -> mlua::Error {
    // The nearest Lua function on the stack (metamethods add C levels).
    let at = (1..6).find_map(|level| {
        lua.inspect_stack(level, |d| {
            let src = d.source().short_src.map(|s| s.into_owned())?;
            let line = d.current_line()?;
            (!src.starts_with('[')).then_some((src, line))
        })
        .flatten()
    });
    match at {
        Some((src, line)) => mlua::Error::runtime(format!("{src}:{line}: {msg}")),
        None => mlua::Error::runtime(msg.to_string()),
    }
}

/// The scripts of a game.
pub struct Runtime {
    lua: Lua,
    sh: Rc<Shared>,
    started: bool,
}

impl Runtime {
    /// A runtime for `mods` (in the order given; `requires` and `optional`
    /// move a mod after the ones it names). Nothing runs until
    /// [`Self::start`].
    pub fn new(mods: Vec<ScriptMod>, config: Config) -> mlua::Result<Self> {
        let order = crate::manifest::load_order(&mods);
        let slots = order
            .into_iter()
            .map(|i| ModSlot {
                info: mods[i].clone(),
                env: None,
                api: None,
                loaded: None,
                failed: None,
            })
            .collect();
        let sh = Rc::new(Shared {
            config,
            mods: RefCell::new(slots),
            listeners: RefCell::default(),
            next_listener: Cell::new(0),
            timers: RefCell::default(),
            next_timer: Cell::new(0),
            clock_ms: Cell::new(0),
            lines: RefCell::default(),
            handles: RefCell::default(),
            data: RefCell::default(),
            hunt: Cell::new(0),
            setup: Cell::new(false),
            deadline: Cell::new(None),
            depth: Cell::new(0),
            reload: Cell::new(false),
            loading: Cell::new(false),
            bridge: Bridge::default(),
            hunt_seed: Cell::new(0),
            weather: RefCell::default(),
            view_distance: Cell::new(None),
            wind_locked: Cell::new(false),
            hud: RefCell::default(),
            sounds: RefCell::default(),
            ambience: Cell::new(None),
            time_scale: Cell::new(None),
            texts: RefCell::default(),
        });
        let lua = Self::state(&sh)?;
        Ok(Self {
            lua,
            sh,
            started: false,
        })
    }

    /// A fresh Lua state with the safe libraries, the memory limit and the
    /// watchdog.
    fn state(sh: &Rc<Shared>) -> mlua::Result<Lua> {
        let libs = StdLib::COROUTINE
            | StdLib::TABLE
            | StdLib::OS
            | StdLib::STRING
            | StdLib::UTF8
            | StdLib::MATH;
        let lua = Lua::new_with(libs, LuaOptions::new())?;
        // One limit for the whole state: every mod together.
        lua.set_memory_limit(sh.config.memory_limit)?;
        let watch = Rc::clone(sh);
        // The global hook, so coroutines the scripts make inherit it. It
        // counts Lua instructions, so it cannot stop one long call into C:
        // a pattern of `string.find`, `match`, `gmatch` or `gsub` that
        // backtracks without end on a long string runs until it is done.
        lua.set_global_hook(
            HookTriggers::new().every_nth_instruction(10_000),
            move |_, debug| match watch.deadline.get() {
                Some(d) if Instant::now() > d => {
                    let src = debug
                        .source()
                        .short_src
                        .map(|s| s.into_owned())
                        .unwrap_or_default();
                    let line = debug.current_line().unwrap_or(0);
                    Err(mlua::Error::runtime(format!(
                        "{src}:{line}: the script ran for too long ({} s)",
                        watch.config.watchdog.as_secs()
                    )))
                }
                _ => Ok(VmState::Continue),
            },
        )?;
        lua.set_app_data(Rc::clone(sh));
        Ok(lua)
    }

    /// Runs `f` with `host` reachable from the API functions.
    fn enter<R>(
        &self,
        host: &mut dyn Host,
        f: impl FnOnce(&Lua, &Rc<Shared>) -> R,
    ) -> mlua::Result<R> {
        let cell = RefCell::new(host);
        let sh = &self.sh;
        self.lua.scope(|scope| {
            let bridge = scope.create_function(|_, ()| {
                let job = sh
                    .bridge
                    .job
                    .borrow_mut()
                    .take()
                    .ok_or_else(|| mlua::Error::runtime("nothing asked of the game"))?;
                let mut host = cell
                    .try_borrow_mut()
                    .map_err(|_| mlua::Error::runtime("the game is busy"))?;
                let out = job(&mut **host);
                *sh.bridge.out.borrow_mut() = Some(out);
                Ok(())
            })?;
            let before = sh.bridge.func.borrow_mut().replace(bridge);
            let r = f(&self.lua, sh);
            *sh.bridge.func.borrow_mut() = before;
            Ok(r)
        })
    }

    /// Runs each mod's main file once, in load order, then `mods_loaded`.
    pub fn start(&mut self, host: &mut dyn Host) {
        if self.started {
            return;
        }
        self.started = true;
        let r = self.enter(host, |lua, sh| {
            sh.loading.set(true);
            crate::sandbox::start(lua, sh);
            emit_new(lua, sh, "mods_loaded", |_| Ok(()));
            sh.loading.set(false);
        });
        self.report(r);
    }

    /// One tick (10 ms) of game time: the timers due fire. The game skips
    /// it while paused.
    pub fn tick(&mut self, host: &mut dyn Host) {
        self.sh.clock_ms.set(self.sh.clock_ms.get() + TICK_MS);
        let weather = self.sh.weather_active();
        if self.sh.timers.borrow().is_empty() && !weather {
            return;
        }
        let r = self.enter(host, |_, sh| {
            if weather {
                if let Err(e) = sh.weather_tick() {
                    tracing::warn!("scripts: the weather: {}", describe(&e));
                }
            }
            sh.fire_timers();
        });
        self.report(r);
    }

    /// A key or a controller's button went down or up (`key` as the `key`
    /// event names it, `scancode` SDL's); whether a script took it, so
    /// the game should not see it.
    pub fn key(&mut self, host: &mut dyn Host, key: &str, scancode: i64, down: bool) -> bool {
        if !self.sh.has("key") {
            return false;
        }
        let r = self.enter(host, |lua, sh| -> mlua::Result<bool> {
            let e = lua.create_table()?;
            e.raw_set("key", key)?;
            e.raw_set("scancode", scancode)?;
            e.raw_set("down", down)?;
            sh.emit("key", &e)?;
            let cancelled: Value = e.raw_get("cancelled")?;
            Ok(!matches!(cancelled, Value::Nil | Value::Boolean(false)))
        });
        match r.and_then(|r| r) {
            Ok(taken) => taken,
            Err(e) => {
                self.report(Err(e));
                false
            }
        }
    }

    /// The `frame` event (`dt`: real seconds since the last frame).
    pub fn frame(&mut self, host: &mut dyn Host, dt: f64) {
        self.event(host, "frame", move |e| e.raw_set("dt", dt));
    }

    /// A hunt is being set up: every creature handle goes stale,
    /// `math.random` is seeded from the hunt, and `new_hunt` fires. Until
    /// [`Self::hunt_start`], `world.spawn` gives nothing.
    pub fn new_hunt(&mut self, host: &mut dyn Host, seed: i64) {
        self.sh.hunt.set(self.sh.hunt.get() + 1);
        self.sh.handles.borrow_mut().clear();
        self.sh.data.borrow_mut().clear();
        self.sh.setup.set(true);
        self.sh.hunt_seed.set(seed);
        if let Err(e) = seed_random(&self.lua, seed) {
            tracing::warn!("scripts: seeding math.random: {e}");
        }
        // The weather belongs to the map; a view distance a script set
        // lasts.
        let old = self.sh.weather.borrow_mut().take();
        if old.is_some() || self.sh.view_distance.get().is_some() {
            let r = self.enter(host, |_, sh| sh.weather_new_hunt());
            self.report(r.and_then(|r| r));
        }
        self.event(host, "new_hunt", |_| Ok(()));
    }

    /// The first frame of the hunt.
    pub fn hunt_start(&mut self, host: &mut dyn Host) {
        self.sh.setup.set(false);
        self.event(host, "hunt_start", |_| Ok(()));
    }

    /// The hunt is over.
    pub fn hunt_end(&mut self, host: &mut dyn Host) {
        self.sh.setup.set(false);
        self.event(host, "hunt_end", |_| Ok(()));
    }

    /// Creatures the game added, by id (`spawn` for each).
    pub fn spawned(&mut self, host: &mut dyn Host, ids: &[u32]) {
        if ids.is_empty() || !self.sh.has("spawn") {
            return;
        }
        let r = self.enter(host, |lua, sh| {
            for &id in ids {
                emit_new(lua, sh, "spawn", |e| {
                    e.raw_set("creature", crate::world::handle(lua, sh, id)?)
                });
            }
        });
        self.report(r);
    }

    /// Creatures that died (`kill` for each).
    pub fn killed(&mut self, host: &mut dyn Host, kills: &[Kill]) {
        if kills.is_empty() || !self.sh.has("kill") {
            return;
        }
        let r = self.enter(host, |lua, sh| {
            for k in kills {
                crate::world::emit_kill(lua, sh, k);
            }
        });
        self.report(r);
    }

    /// The hunter fired weapon slot `weapon`.
    pub fn shot(&mut self, host: &mut dyn Host, weapon: i64) {
        self.event(host, "shot", move |e| e.raw_set("weapon", weapon));
    }

    /// A moment inside the hunt's tick: `event`'s handlers run (they may
    /// change its writable fields); whether one cancelled it (`shot` and
    /// `trophy` cannot be).
    pub fn hook(&mut self, host: &mut dyn Host, event: &mut TickEvent) -> bool {
        if !self.sh.has(event.name()) {
            return false;
        }
        match self.enter(host, |lua, sh| crate::world::emit_tick(lua, sh, event)) {
            Ok(cancelled) => cancelled,
            Err(e) => {
                self.report(Err(e));
                false
            }
        }
    }

    /// `unload`, before the scripts are dropped (the game quits, or
    /// reloads them).
    pub fn unload(&mut self, host: &mut dyn Host) {
        if self.started {
            self.event(host, "unload", |_| Ok(()));
        }
        // What the scripts changed of the game's look, sound and speed
        // ends with them.
        let r = self.enter(host, |_, sh| sh.undo());
        self.report(r.and_then(|r| r));
    }

    /// A mod asked for `mods.reload()`.
    pub fn reload_requested(&self) -> bool {
        self.sh.reload.get()
    }

    /// Unloads every mod and runs them again from their files, in a new
    /// Lua state. Game time starts again.
    pub fn reload(&mut self, host: &mut dyn Host) -> mlua::Result<()> {
        self.unload(host);
        let mods: Vec<ScriptMod> = self
            .sh
            .mods
            .borrow()
            .iter()
            .map(|s| s.info.clone())
            .collect();
        let lines = std::mem::take(&mut *self.sh.lines.borrow_mut());
        let config = self.sh.config.clone();
        *self = Self::new(mods, config)?;
        *self.sh.lines.borrow_mut() = lines;
        self.start(host);
        Ok(())
    }

    /// What the mods printed (and their errors) since the last call.
    pub fn take_lines(&mut self) -> Vec<Line> {
        std::mem::take(&mut *self.sh.lines.borrow_mut())
    }

    /// Each mod's id and, if it stopped, why.
    pub fn status(&self) -> Vec<(String, Option<String>)> {
        self.sh
            .mods
            .borrow()
            .iter()
            .map(|s| (s.info.id.clone(), s.failed.clone()))
            .collect()
    }

    /// Game time since the scripts started, seconds.
    pub fn now(&self) -> f64 {
        self.sh.clock_ms.get() as f64 / 1000.0
    }

    /// Whether any mod listens to `event` (the game can skip work).
    pub fn listens(&self, event: &str) -> bool {
        self.sh.has(event)
    }

    /// Tests: fires event `name` with an empty table.
    #[cfg(test)]
    pub(crate) fn enter_test(&mut self, host: &mut dyn Host, name: &str) {
        self.event(host, name, |_| Ok(()));
    }

    /// Tests: how many mod folders `sound` listed.
    #[cfg(test)]
    pub(crate) fn sound_walks(&self) -> usize {
        self.sh.sounds.borrow().walks
    }

    fn event(
        &mut self,
        host: &mut dyn Host,
        name: &str,
        fill: impl FnOnce(&Table) -> mlua::Result<()>,
    ) {
        if !self.sh.has(name) {
            return;
        }
        let r = self.enter(host, |lua, sh| emit_new(lua, sh, name, fill));
        self.report(r);
    }

    fn report(&self, r: mlua::Result<()>) {
        if let Err(e) = r {
            tracing::warn!("scripts: {}", describe(&e));
        }
    }
}

/// `math.random`'s state, seeded from the game.
pub(crate) fn seed_random(lua: &Lua, seed: i64) -> mlua::Result<()> {
    let math: Table = lua.globals().get("math")?;
    let f: Function = math.get("randomseed")?;
    f.call::<()>(seed)
}

/// Emits a new event table filled by `fill`.
fn emit_new(lua: &Lua, sh: &Shared, name: &str, fill: impl FnOnce(&Table) -> mlua::Result<()>) {
    if !sh.has(name) {
        return;
    }
    let r = lua.create_table().and_then(|e| {
        fill(&e)?;
        sh.emit(name, &e)
    });
    if let Err(e) = r {
        tracing::warn!("scripts: {name}: {}", describe(&e));
    }
}
