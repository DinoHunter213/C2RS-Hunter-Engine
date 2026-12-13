//! The hunt's API: `player` and `world` (the Creature handle is in
//! `world/creature.rs`, the SpeciesHandle in `species.rs`).

use std::rc::Rc;

use mlua::{
    AnyUserData, Lua, MetaMethod, MultiValue, Table, UserData, UserDataMethods, Value, Variadic,
};

use crate::color;
use crate::host::{CreatureChange, CreatureInfo, PlayerChange, PointQuery, SpeciesInfo, TickEvent};
use crate::runtime::{script_error, Kill, Shared};
use crate::species::SpeciesRef;

mod creature;

pub(crate) use creature::handle;

/// The most health a script may give the hunter (`player.maxHealth`) or a
/// species: the game counts health in whole numbers (the hunter's in
/// thousandths), and its sums must stay in range.
pub(crate) const MAX_HEALTH: f64 = 1_000_000.0;
/// The largest `scaleMin` and `scaleRange` (in thousandths in the game).
pub(crate) const MAX_SCALE: f64 = 100.0;
/// A map's side (units): the largest distance or radius a script gives.
pub(crate) const MAP_SIZE: f64 = 262_144.0;

/// `v` held in `lo` to `hi` (not a number: `lo`), where it enters the game.
pub(crate) fn within(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_nan() {
        lo
    } else {
        v.clamp(lo, hi)
    }
}

/// Field `k` of the table `t` given to `what` (`c.skid`): `None` when it is
/// not set, an error when it is not a finite number.
pub(crate) fn finite_field(lua: &Lua, t: &Table, what: &str, k: &str) -> mlua::Result<Option<f64>> {
    match t.get::<Option<f64>>(k)? {
        Some(v) if !v.is_finite() => Err(script_error(
            lua,
            format!("{what}'s {k} takes a finite number"),
        )),
        v => Ok(v),
    }
}

pub(crate) fn install(lua: &Lua, sh: &Rc<Shared>, env: &Table) -> mlua::Result<()> {
    env.raw_set("player", player(lua, sh)?)?;
    env.raw_set("world", world(lua, sh)?)?;
    Ok(())
}

pub(crate) fn shared(lua: &Lua) -> mlua::Result<Rc<Shared>> {
    lua.app_data_ref::<Rc<Shared>>()
        .map(|s| Rc::clone(&s))
        .ok_or_else(|| mlua::Error::runtime("no scripts"))
}

fn none() -> MultiValue {
    MultiValue::new()
}

fn three(lua: &Lua, v: Option<[f64; 3]>) -> mlua::Result<MultiValue> {
    use mlua::IntoLuaMulti;
    match v {
        Some([x, y, z]) => (x, y, z).into_lua_multi(lua),
        None => Ok(MultiValue::from_vec(vec![Value::Nil])),
    }
}

/// Yaw from one point to another: 0 along -z, 90 along +x.
fn yaw_to(x1: f64, z1: f64, x2: f64, z2: f64) -> f64 {
    (x2 - x1).atan2(z1 - z2).to_degrees().rem_euclid(360.0)
}

fn forward(yaw: f64) -> (f64, f64) {
    let r = yaw.to_radians();
    (r.sin(), -r.cos())
}

fn player(lua: &Lua, sh: &Rc<Shared>) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    macro_rules! read {
        ($name:literal, |$p:ident| $e:expr, $default:expr) => {{
            let s = Rc::clone(sh);
            t.raw_set(
                $name,
                lua.create_function(move |_, ()| {
                    s.host(|h| h.player().map(|$p| $e).unwrap_or($default))
                })?,
            )?;
        }};
    }
    read!("exists", |_p| true, false);
    read!("alive", |p| p.alive, false);
    read!("weapon", |p| p.weapon, -1);
    read!("yaw", |p| Some(p.yaw), None);
    read!("pitch", |p| Some(p.pitch), None);
    read!("health", |p| Some(p.health), None);
    read!("swimming", |p| p.swimming, false);
    read!("underwater", |p| p.underwater, false);
    read!("inWater", |p| p.in_water, false);
    let s = Rc::clone(sh);
    t.raw_set(
        "pos",
        lua.create_function(move |lua, ()| three(lua, s.host(|h| h.player().map(|p| p.pos))?))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "eye",
        lua.create_function(move |lua, ()| three(lua, s.host(|h| h.player().map(|p| p.eye))?))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "forward",
        lua.create_function(move |lua, ()| {
            use mlua::IntoLuaMulti;
            match s.host(|h| h.player())? {
                Some(p) => forward(p.yaw).into_lua_multi(lua),
                None => Ok(none()),
            }
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "maxHealth",
        lua.create_function(move |lua, set: Option<f64>| {
            if let Some(n) = set {
                if !(n.is_finite() && n > 0.0) {
                    return Err(script_error(lua, "player.maxHealth(n): n above 0"));
                }
                s.host(move |h| h.set_max_health(n.min(MAX_HEALTH)))?;
            }
            s.host(|h| h.player().map_or(128.0, |p| p.max_health))
        })?,
    )?;
    let set = |name: &str, f: fn(f64) -> PlayerChange| -> mlua::Result<()> {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |_, v: f64| s.host(move |h| h.set_player(f(v))).map(|_| ()))?,
        )
    };
    set("setYaw", PlayerChange::Yaw)?;
    set("setPitch", |v| PlayerChange::Pitch(v.clamp(-89.0, 89.0)))?;
    set("setHealth", PlayerChange::Health)?;
    let s = Rc::clone(sh);
    t.raw_set(
        "setPos",
        lua.create_function(move |lua, v: Variadic<f64>| {
            let change = match v.as_slice() {
                [x, z] => PlayerChange::Pos {
                    x: *x,
                    y: None,
                    z: *z,
                },
                [x, y, z, ..] => PlayerChange::Pos {
                    x: *x,
                    y: Some(*y),
                    z: *z,
                },
                _ => {
                    return Err(script_error(
                        lua,
                        "player.setPos(x, y, z) or player.setPos(x, z)",
                    ))
                }
            };
            s.host(move |h| h.set_player(change)).map(|_| ())
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "teleport",
        lua.create_function(move |_, (x, z): (f64, f64)| {
            s.host(move |h| h.set_player(PlayerChange::Pos { x, y: None, z }))
                .map(|_| ())
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "ammo",
        lua.create_function(move |lua, slot: Option<i64>| {
            use mlua::IntoLuaMulti;
            let p = s.host(|h| h.player())?;
            let ammo = p.and_then(|p| {
                let slot = slot.unwrap_or(p.weapon);
                usize::try_from(slot)
                    .ok()
                    .and_then(|i| p.ammo.get(i).copied().flatten())
            });
            match ammo {
                Some((left, loaded)) => (left, loaded).into_lua_multi(lua),
                None => Ok(none()),
            }
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "credits",
        lua.create_function(move |_, ()| s.host(|h| h.credits()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "addCredits",
        lua.create_function(move |_, n: i64| {
            // false: no credits to add to here (over a hunt's settings).
            s.host(move |h| {
                h.add_credits(n)
                    .map_or(Value::Boolean(false), Value::Integer)
            })
        })?,
    )?;
    Ok(t)
}

/// Which creatures `world.creatures`, `world.nearest` and `world.count`
/// take.
#[derive(Default)]
struct Filter {
    /// `Some(None)`: a species was named that the game does not have.
    species: Option<Option<usize>>,
    radius: Option<f64>,
    at: Option<(f64, f64)>,
    team: Option<i64>,
    dead: bool,
    all: bool,
}

impl Filter {
    fn read(v: Value, species: &[SpeciesInfo]) -> mlua::Result<Self> {
        Ok(match v {
            Value::Nil => Self::default(),
            Value::Table(t) => {
                let x: Option<f64> = t.get("x")?;
                let z: Option<f64> = t.get("z")?;
                Self {
                    species: match t.get::<Value>("species")? {
                        Value::Nil => None,
                        s => Some(resolve(&s, species)),
                    },
                    radius: t.get("radius")?,
                    at: x.zip(z),
                    team: t.get("team")?,
                    dead: t.get::<Option<bool>>("dead")?.unwrap_or(false),
                    all: t.get::<Option<bool>>("all")?.unwrap_or(false),
                }
            }
            other => Self {
                species: Some(resolve(&other, species)),
                ..Self::default()
            },
        })
    }

    /// The matching creatures, nearest first (from `at`, else `hunter`).
    fn apply(&self, list: Vec<CreatureInfo>, hunter: Option<(f64, f64)>) -> Vec<CreatureInfo> {
        let from = self.at.or(hunter);
        let dist = |c: &CreatureInfo| from.map(|(x, z)| (c.pos[0] - x).hypot(c.pos[2] - z));
        let mut out: Vec<(Option<f64>, CreatureInfo)> = list
            .into_iter()
            .filter(|c| self.all || c.alive != self.dead)
            .filter(|c| self.species.is_none_or(|s| s == Some(c.species)))
            .filter(|c| self.team.is_none_or(|t| t == c.team))
            .map(|c| (dist(&c), c))
            .filter(|(d, _)| match (self.radius, d) {
                (Some(r), Some(d)) => *d <= r,
                _ => true,
            })
            .collect();
        if from.is_some() {
            out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        }
        out.into_iter().map(|(_, c)| c).collect()
    }
}

/// A species named by id (namespaced or bare, any case), name, type
/// number or handle.
pub(crate) fn resolve(v: &Value, species: &[SpeciesInfo]) -> Option<usize> {
    match v {
        Value::Integer(n) => species.iter().position(|s| s.kind == *n),
        Value::Number(n) => species.iter().position(|s| s.kind as f64 == *n),
        Value::String(s) => {
            let want = s.to_string_lossy().to_ascii_lowercase();
            species
                .iter()
                .position(|s| s.id.eq_ignore_ascii_case(&want))
                .or_else(|| {
                    species.iter().position(|s| {
                        s.id.rsplit(':')
                            .next()
                            .is_some_and(|b| b.eq_ignore_ascii_case(&want))
                    })
                })
                .or_else(|| {
                    species
                        .iter()
                        .position(|s| s.name.eq_ignore_ascii_case(&want))
                })
        }
        Value::UserData(u) => u.borrow::<SpeciesRef>().ok().map(|s| s.0),
        _ => None,
    }
}

fn world(lua: &Lua, sh: &Rc<Shared>) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    let s = Rc::clone(sh);
    t.raw_set(
        "spawn",
        lua.create_function(
            move |lua, (species, x, z, yaw): (Value, f64, f64, Option<f64>)| {
                spawn(lua, &s, species, move |h| {
                    let yaw = yaw.or_else(|| h.player().map(|p| yaw_to(x, z, p.pos[0], p.pos[2])));
                    Some((x, z, yaw.unwrap_or(0.0)))
                })
            },
        )?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "spawnNear",
        lua.create_function(move |lua, (species, distance): (Value, Option<f64>)| {
            let d = distance.unwrap_or(1500.0);
            spawn(lua, &s, species, move |h| {
                let p = h.player()?;
                let (fx, fz) = forward(p.yaw);
                let (x, z) = (p.pos[0] + fx * d, p.pos[2] + fz * d);
                Some((x, z, yaw_to(x, z, p.pos[0], p.pos[2])))
            })
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "inFront",
        lua.create_function(move |lua, distance: Option<f64>| {
            let d = distance.unwrap_or(1000.0);
            let at = s.host(move |h| {
                let p = h.player()?;
                let (fx, fz) = forward(p.yaw);
                let (x, z) = (p.pos[0] + fx * d, p.pos[2] + fz * d);
                Some([x, h.ground(x, z)?, z])
            })?;
            three(lua, at)
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "creatures",
        lua.create_function(move |lua, filter: Value| {
            let found = find(&s, filter)?;
            lua.create_sequence_from(
                found
                    .iter()
                    .map(|c| handle(lua, &s, c.id))
                    .collect::<mlua::Result<Vec<_>>>()?,
            )
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "nearest",
        lua.create_function(move |lua, filter: Value| {
            find(&s, filter)?
                .first()
                .map(|c| handle(lua, &s, c.id))
                .transpose()
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "count",
        lua.create_function(move |_, filter: Value| Ok(find(&s, filter)?.len()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "get",
        lua.create_function(move |lua, index: i64| {
            let id = s.host(move |h| {
                let i = usize::try_from(index).ok()?;
                h.creatures().get(i).map(|c| c.id)
            })?;
            id.map(|id| handle(lua, &s, id)).transpose()
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "byId",
        lua.create_function(move |lua, id: i64| {
            let Ok(id) = u32::try_from(id) else {
                return Ok(None);
            };
            let exists = s.host(move |h| h.creature(id).is_some())?;
            exists.then(|| handle(lua, &s, id)).transpose()
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "killAll",
        lua.create_function(move |lua, ()| {
            let living: Vec<u32> = s.host(|h| {
                h.creatures()
                    .iter()
                    .filter(|c| c.alive)
                    .map(|c| c.id)
                    .collect()
            })?;
            for id in living {
                kill(lua, &s, id)?;
            }
            Ok(())
        })?,
    )?;
    for (name, dead) in [("removeAll", false), ("clearBodies", true)] {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |_, ()| {
                s.host(move |h| {
                    let ids: Vec<u32> = h
                        .creatures()
                        .iter()
                        .filter(|c| c.alive != dead)
                        .map(|c| c.id)
                        .collect();
                    for id in ids {
                        h.change_creature(id, CreatureChange::Remove);
                    }
                })
            })?,
        )?;
    }
    for (name, toggle) in [
        (
            "fights",
            (|h, on| h.fights(on)) as fn(&mut dyn crate::Host, Option<bool>) -> bool,
        ),
        ("god", |h, on| h.god(on)),
    ] {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |_, on: Option<bool>| s.host(move |h| toggle(h, on)))?,
        )?;
    }
    let s = Rc::clone(sh);
    t.raw_set(
        "clearTeams",
        lua.create_function(move |_, ()| {
            s.host(|h| {
                let ids: Vec<u32> = h
                    .creatures()
                    .iter()
                    .filter(|c| c.team != 0)
                    .map(|c| c.id)
                    .collect();
                for id in ids {
                    h.change_creature(id, CreatureChange::Team(0));
                }
            })
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "ground",
        lua.create_function(move |_, (x, z): (f64, f64)| s.host(move |h| h.ground(x, z)))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "water",
        lua.create_function(move |_, (x, z): (f64, f64)| s.host(move |h| h.water(x, z)))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "slope",
        lua.create_function(move |_, (x, z): (f64, f64)| {
            s.host(move |h| {
                let d = 128.0;
                let dx = h.ground(x + d, z)? - h.ground(x - d, z)?;
                let dz = h.ground(x, z + d)? - h.ground(x, z - d)?;
                Some(dx.hypot(dz) / (2.0 * d))
            })
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "nearWater",
        lua.create_function(move |_, (x, z, radius): (f64, f64, Option<f64>)| {
            let r = radius.unwrap_or(1024.0).max(0.0);
            s.host(move |h| {
                let steps = (r / 256.0).ceil() as i64;
                (-steps..=steps).any(|i| {
                    (-steps..=steps).any(|j| {
                        let (dx, dz) = (i as f64 * 256.0, j as f64 * 256.0);
                        dx.hypot(dz) <= r && h.water(x + dx, z + dz).is_some()
                    })
                })
            })
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "time",
        lua.create_function(move |_, ()| s.host(|h| h.time_of_day()))?,
    )?;
    for (name, toggle) in [
        (
            "invisible",
            (|h, on| h.invisible(on)) as fn(&mut dyn crate::Host, Option<bool>) -> bool,
        ),
        ("frozen", |h, on| h.frozen(on)),
    ] {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |_, on: Option<bool>| s.host(move |h| toggle(h, on)))?,
        )?;
    }
    let s = Rc::clone(sh);
    t.raw_set(
        "trace",
        lua.create_function(
            move |lua, (x1, y1, z1, x2, y2, z2): (f64, f64, f64, f64, f64, f64)| {
                let Some(hit) = s.host(move |h| h.trace([x1, y1, z1], [x2, y2, z2]))? else {
                    return Ok(none());
                };
                let creature = match hit.creature {
                    Some(id) => Value::UserData(handle(lua, &s, id)?),
                    None => Value::Nil,
                };
                let [x, y, z] = hit.pos;
                use mlua::IntoLuaMulti;
                (hit.what, x, y, z, creature).into_lua_multi(lua)
            },
        )?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "nextTime",
        lua.create_function(move |lua, args: MultiValue| {
            let set = match args.front() {
                None => None,
                Some(Value::Nil) => Some(None),
                Some(Value::String(t)) => match &*t.to_str()? {
                    "dawn" => Some(Some("dawn")),
                    "day" => Some(Some("day")),
                    "night" => Some(Some("night")),
                    other => {
                        return Err(script_error(
                            lua,
                            format!("world.nextTime: no time {other:?} (dawn, day, night)"),
                        ))
                    }
                },
                Some(other) => {
                    return Err(script_error(
                        lua,
                        format!("world.nextTime takes a text, not {}", show(other)),
                    ))
                }
            };
            s.host(move |h| h.next_time(set))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "randomPoint",
        lua.create_function(move |lua, opts: Option<Table>| {
            let mut q = PointQuery::default();
            if let Some(o) = &opts {
                // This edition has no zones: no point lies in one.
                if !o.get::<Value>("zone")?.is_nil() {
                    return Ok(none());
                }
                q.water = o.get::<Option<bool>>("water")?.unwrap_or(false);
                q.near_water = o.get("nearWater")?;
                q.away_from_water = o.get("awayFromWater")?;
                q.min_height = o.get("minHeight")?;
                q.max_height = o.get("maxHeight")?;
                q.max_slope = o.get("maxSlope")?;
                q.min_hunter_distance = o.get("minHunterDistance")?;
                q.max_hunter_distance = o.get("maxHunterDistance")?;
                let species = o.get::<Value>("species")?;
                if !species.is_nil() {
                    let list = s.host(|h| h.species())?;
                    q.species = Some(resolve(&species, &list).ok_or_else(|| {
                        script_error(lua, format!("no species {}", show(&species)))
                    })?);
                }
            }
            use mlua::IntoLuaMulti;
            match s.host(move |h| h.random_point(&q))? {
                Some((x, z)) => (x, z).into_lua_multi(lua),
                None => Ok(none()),
            }
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "species",
        lua.create_function(move |lua, id: Value| {
            let list = s.host(|h| h.species())?;
            if !id.is_nil() {
                return Ok(match resolve(&id, &list) {
                    Some(i) => Value::UserData(lua.create_userdata(SpeciesRef(i))?),
                    None => Value::Nil,
                });
            }
            let out = lua.create_table()?;
            for (i, sp) in list.iter().enumerate() {
                let e = lua.create_table()?;
                e.raw_set("id", sp.id.as_str())?;
                e.raw_set("type", sp.kind)?;
                e.raw_set("name", sp.name.as_str())?;
                e.raw_set("predator", sp.predator)?;
                e.raw_set("loaded", sp.loaded)?;
                out.raw_set(i + 1, e)?;
            }
            Ok(Value::Table(out))
        })?,
    )?;
    Ok(t)
}

fn find(sh: &Shared, filter: Value) -> mlua::Result<Vec<CreatureInfo>> {
    let (list, species, hunter) = sh.host(|h| {
        (
            h.creatures(),
            h.species(),
            h.player().map(|p| (p.pos[0], p.pos[2])),
        )
    })?;
    Ok(Filter::read(filter, &species)?.apply(list, hunter))
}

/// `world.spawn` and `world.spawnNear`: `place` picks the spot and heading
/// (`None`: nowhere, outside a hunt).
fn spawn(
    lua: &Lua,
    sh: &Rc<Shared>,
    species: Value,
    place: impl FnOnce(&dyn crate::Host) -> Option<(f64, f64, f64)> + 'static,
) -> mlua::Result<Option<AnyUserData>> {
    if sh.setup.get() {
        return Ok(None);
    }
    let list = sh.host(|h| h.species())?;
    let Some(i) = resolve(&species, &list) else {
        return Err(script_error(lua, format!("no species {}", show(&species))));
    };
    let id = sh.host(move |h| {
        let (x, z, yaw) = place(h)?;
        h.spawn(i, x, z, yaw)
    })?;
    let Some(id) = id else {
        return Ok(None);
    };
    let c = handle(lua, sh, id)?;
    if sh.has("spawn") {
        let e = lua.create_table()?;
        e.raw_set("creature", &c)?;
        sh.emit("spawn", &e)?;
    }
    Ok(Some(c))
}

pub(crate) fn show(v: &Value) -> String {
    match v {
        Value::String(s) => format!("{:?}", s.to_string_lossy()),
        other => format!("{other:?}"),
    }
}

pub(crate) fn emit_kill(lua: &Lua, sh: &Shared, k: &Kill) {
    let r = (|| -> mlua::Result<()> {
        let e = lua.create_table()?;
        e.raw_set("creature", handle(lua, sh, k.id)?)?;
        if let Some(killer) = k.killer {
            e.raw_set("killer", handle(lua, sh, killer)?)?;
        }
        e.raw_set("byHunter", k.by_hunter)?;
        e.raw_set("tranquilized", k.tranquilized)?;
        sh.emit("kill", &e)
    })();
    if let Err(e) = r {
        tracing::warn!("scripts: kill: {}", crate::runtime::describe(&e));
    }
}

/// Fires a moment of the hunt's tick ([`crate::Runtime::hook`]) and reads
/// its writable fields back; whether a handler cancelled it.
pub(crate) fn emit_tick(lua: &Lua, sh: &Shared, ev: &mut TickEvent) -> bool {
    let r = (|| -> mlua::Result<bool> {
        let e = lua.create_table()?;
        match &*ev {
            TickEvent::Shot { weapon } => e.raw_set("weapon", *weapon)?,
            TickEvent::Hit {
                creature,
                weapon,
                damage,
                mortal,
            } => {
                e.raw_set("creature", handle(lua, sh, *creature)?)?;
                e.raw_set("weapon", *weapon)?;
                e.raw_set("damage", *damage)?;
                e.raw_set("mortal", *mortal)?;
            }
            TickEvent::CreatureDamage {
                creature,
                attacker,
                damage,
            } => {
                e.raw_set("creature", handle(lua, sh, *creature)?)?;
                e.raw_set("attacker", handle(lua, sh, *attacker)?)?;
                e.raw_set("damage", *damage)?;
            }
            TickEvent::PlayerDamage { amount, cause } => {
                e.raw_set("amount", *amount)?;
                e.raw_set("cause", *cause)?;
            }
            TickEvent::PlayerDeath { killer } => {
                if let Some(k) = killer {
                    e.raw_set("killer", handle(lua, sh, *k)?)?;
                }
                let cause = if killer.is_some() {
                    "creature"
                } else {
                    "environment"
                };
                e.raw_set("cause", cause)?;
            }
            TickEvent::WeaponChange { from, to } => {
                e.raw_set("from", *from)?;
                e.raw_set("to", *to)?;
            }
            TickEvent::Trophy { creature, points } => {
                e.raw_set("creature", handle(lua, sh, *creature)?)?;
                e.raw_set("points", *points)?;
            }
            TickEvent::Call { species } => e.raw_set("species", species.as_str())?,
            TickEvent::Noise { pos, radius } => {
                e.raw_set("x", pos[0])?;
                e.raw_set("y", pos[1])?;
                e.raw_set("z", pos[2])?;
                e.raw_set("radius", *radius)?;
            }
        }
        sh.emit(ev.name(), &e)?;
        let number = |key: &str| -> mlua::Result<Option<f64>> {
            Ok(match e.raw_get::<Value>(key)? {
                Value::Integer(i) => Some(i as f64),
                Value::Number(n) if n.is_finite() => Some(n),
                _ => None,
            })
        };
        match ev {
            TickEvent::Hit { damage, .. } | TickEvent::CreatureDamage { damage, .. } => {
                if let Some(d) = number("damage")? {
                    *damage = d.max(0.0);
                }
            }
            TickEvent::PlayerDamage { amount, .. } => {
                if let Some(a) = number("amount")? {
                    *amount = a.max(0.0);
                }
            }
            TickEvent::Trophy { points, .. } => {
                if let Some(p) = number("points")? {
                    *points = p.round() as i64;
                }
            }
            TickEvent::Noise { radius, .. } => {
                if let Some(r) = number("radius")? {
                    *radius = r.max(0.0);
                }
            }
            _ => {}
        }
        let cancellable = !matches!(ev, TickEvent::Shot { .. } | TickEvent::Trophy { .. });
        Ok(cancellable && matches!(e.raw_get::<Value>("cancelled")?, Value::Boolean(true)))
    })();
    r.unwrap_or_else(|e| {
        tracing::warn!("scripts: {}: {}", ev.name(), crate::runtime::describe(&e));
        false
    })
}

/// `c:kill()`: it dies, and `kill` fires (no killer).
fn kill(lua: &Lua, sh: &Shared, id: u32) -> mlua::Result<bool> {
    let done = sh.host(move |h| h.change_creature(id, CreatureChange::Kill))?;
    if done && sh.has("kill") {
        emit_kill(
            lua,
            sh,
            &Kill {
                id,
                ..Kill::default()
            },
        );
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_convention() {
        assert!((yaw_to(0.0, 0.0, 0.0, -1.0) - 0.0).abs() < 1e-9);
        assert!((yaw_to(0.0, 0.0, 1.0, 0.0) - 90.0).abs() < 1e-9);
        assert!((yaw_to(0.0, 0.0, 0.0, 1.0) - 180.0).abs() < 1e-9);
        assert!((yaw_to(0.0, 0.0, -1.0, 0.0) - 270.0).abs() < 1e-9);
        let (x, z) = forward(90.0);
        assert!((x - 1.0).abs() < 1e-9 && z.abs() < 1e-9);
    }
}
