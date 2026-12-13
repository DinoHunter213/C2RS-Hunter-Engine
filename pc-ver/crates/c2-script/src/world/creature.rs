//! The Creature handle (`Creature` in the API): its fields, and its methods
//! with the game's actions.

use super::*;

/// The handle of creature `id` (the same object each time this hunt).
pub(crate) fn handle(lua: &Lua, sh: &Shared, id: u32) -> mlua::Result<AnyUserData> {
    if let Some(u) = sh.handles.borrow().get(&id) {
        return Ok(u.clone());
    }
    let u = lua.create_userdata(CreatureRef {
        id,
        hunt: sh.hunt.get(),
    })?;
    sh.handles.borrow_mut().insert(id, u.clone());
    Ok(u)
}

/// A creature handle (`Creature` in the API).
pub(crate) struct CreatureRef {
    id: u32,
    hunt: u32,
}

impl CreatureRef {
    /// The creature, or the error a stale handle raises.
    fn get(&self, lua: &Lua, sh: &Shared) -> mlua::Result<CreatureInfo> {
        let id = self.id;
        let c = if self.hunt == sh.hunt.get() {
            sh.host(move |h| h.creature(id))?
        } else {
            None
        };
        c.ok_or_else(|| script_error(lua, format!("creature #{id} no longer exists")))
    }

    fn change(&self, lua: &Lua, sh: &Shared, change: CreatureChange) -> mlua::Result<bool> {
        self.get(lua, sh)?;
        let id = self.id;
        sh.host(move |h| h.change_creature(id, change))
    }
}

impl UserData for CreatureRef {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let sh = shared(lua)?;
            if key == "valid" {
                let id = this.id;
                return Ok(Value::Boolean(
                    this.hunt == sh.hunt.get() && sh.host(move |h| h.creature(id).is_some())?,
                ));
            }
            let c = this.get(lua, &sh)?;
            let sp_index = c.species;
            let (sp, hunter) =
                sh.host(move |h| (h.species_at(sp_index), h.player().map(|p| p.pos)))?;
            let sp = sp.unwrap_or_default();
            Ok(match key.as_str() {
                "index" => Value::Integer(c.index as i64),
                "id" => Value::Integer(i64::from(c.id)),
                "alive" => Value::Boolean(c.alive),
                "type" => Value::Integer(sp.kind),
                "species" => Value::String(lua.create_string(&sp.id)?),
                "name" => Value::String(lua.create_string(&sp.name)?),
                "x" => Value::Number(c.pos[0]),
                "y" => Value::Number(c.pos[1]),
                "z" => Value::Number(c.pos[2]),
                "yaw" => Value::Number(c.yaw),
                "health" => Value::Number(c.health),
                "maxHealth" => Value::Number(c.max_health),
                "scale" => Value::Number(c.scale),
                "anim" => Value::Integer(c.anim),
                "animTime" => Value::Number(c.anim_time),
                "animCount" => Value::Integer(c.anim_count),
                "distance" => hunter.map_or(Value::Nil, |p| {
                    Value::Number((c.pos[0] - p[0]).hypot(c.pos[2] - p[2]))
                }),
                "team" => Value::Integer(c.team),
                "pitch" => Value::Number(c.pitch),
                "roll" => Value::Number(c.roll),
                "targetYaw" => Value::Number(c.target_yaw),
                "velocity" => Value::Number(c.velocity),
                "turnRate" => Value::Number(c.turn_rate),
                "stuck" => Value::Integer(c.stuck),
                "targetTime" => Value::Number(c.target_time),
                "animLength" => Value::Number(c.anim_length),
                "blend" => {
                    let (anim, time, t) = c.blend;
                    let b = lua.create_table()?;
                    b.raw_set("anim", anim)?;
                    b.raw_set("time", time)?;
                    b.raw_set("t", t)?;
                    b.raw_set("active", t < 0.25)?;
                    Value::Table(b)
                }
                "skid" => {
                    let (time, x, z) = c.skid;
                    let b = lua.create_table()?;
                    b.raw_set("time", time)?;
                    b.raw_set("x", x)?;
                    b.raw_set("z", z)?;
                    Value::Table(b)
                }
                "alerted" => Value::Boolean(c.alerted),
                "huntingPlayer" => Value::Boolean(c.hunting_player),
                "target" => match c.chasing {
                    Some(id) => Value::UserData(handle(lua, &sh, id)?),
                    None => Value::Nil,
                },
                "chaser" => {
                    let (me, at) = (c.id, (c.pos[0], c.pos[2]));
                    let chaser = sh.host(move |h| {
                        h.creatures()
                            .into_iter()
                            .filter(|o| o.alive && o.chasing == Some(me))
                            .min_by(|a, b| {
                                let d = |o: &CreatureInfo| (o.pos[0] - at.0).hypot(o.pos[2] - at.1);
                                d(a).total_cmp(&d(b))
                            })
                            .map(|o| o.id)
                    })?;
                    match chaser {
                        Some(id) => Value::UserData(handle(lua, &sh, id)?),
                        None => Value::Nil,
                    }
                }
                "attacking" => Value::Boolean(c.attacking),
                "fleeing" => Value::Boolean(c.fleeing),
                "kills" => Value::Integer(c.kills),
                "damageDealt" => Value::Number(c.damage_dealt),
                "damageTaken" => Value::Number(c.damage_taken),
                "armor" => Value::Number(c.armor),
                "canKillHunter" => Value::Boolean(c.can_kill_hunter),
                "mood" => Value::String(lua.create_string(mood(&c, sp.predator))?),
                "state" => Value::Integer(c.state),
                "afraid" => Value::Number(c.afraid),
                "targetX" => Value::Number(c.target.0),
                "targetZ" => Value::Number(c.target.1),
                "ai" => Value::Boolean(c.ai),
                "height" => Value::Number(c.height),
                "animName" => Value::String(lua.create_string(&c.anim_name)?),
                "tint" => match c.tint {
                    Some(t) => Value::Table(color::to_table(lua, t)?),
                    None => Value::Nil,
                },
                "speed" => Value::Number(c.speed),
                "sight" => Value::Number(c.sight),
                "smell" => Value::Number(c.smell),
                "hearing" => Value::Number(c.hearing),
                "tame" => Value::Boolean(c.tame),
                "moveSpeed" => Value::Number(c.move_speed),
                "turnSpeed" => Value::Number(c.turn_speed),
                "animSpeed" => Value::Number(c.anim_speed),
                "visible" => Value::Boolean(c.visible),
                "cameraDistance" => Value::Number(c.camera_distance),
                "locked" => Value::Boolean(c.locked),
                "fightMode" => match c.fight_mode {
                    Some(m) => Value::String(lua.create_string(m)?),
                    None => Value::Nil,
                },
                "jumping" => Value::Boolean(c.jumping),
                "predator" => Value::Boolean(sp.predator),
                "huntable" => Value::Boolean(sp.huntable),
                "dangerous" => Value::Boolean(sp.dangerous),
                "flyer" => Value::Boolean(sp.flyer),
                "swimming" => Value::Boolean(c.swimming),
                "bleeding" => Value::Number(c.bleeding),
                "data" => {
                    let mut data = sh.data.borrow_mut();
                    let t = match data.get(&c.id) {
                        Some(t) => t.clone(),
                        None => {
                            let t = lua.create_table()?;
                            data.insert(c.id, t.clone());
                            t
                        }
                    };
                    Value::Table(t)
                }
                _ => Value::Nil,
            })
        });
        methods.add_meta_method(
            MetaMethod::NewIndex,
            |lua, this, (key, value): (String, Value)| {
                let sh = shared(lua)?;
                let c = this.get(lua, &sh)?;
                let num = || -> mlua::Result<f64> {
                    match &value {
                        Value::Integer(i) => Ok(*i as f64),
                        Value::Number(n) if n.is_finite() => Ok(*n),
                        other => Err(script_error(
                            lua,
                            format!("c.{key} takes a number, not a {}", other.type_name()),
                        )),
                    }
                };
                let change = match key.as_str() {
                    "x" => CreatureChange::Pos {
                        x: num()?,
                        y: Some(c.pos[1]),
                        z: c.pos[2],
                    },
                    "y" => CreatureChange::Pos {
                        x: c.pos[0],
                        y: Some(num()?),
                        z: c.pos[2],
                    },
                    "z" => CreatureChange::Pos {
                        x: c.pos[0],
                        y: Some(c.pos[1]),
                        z: num()?,
                    },
                    "yaw" => CreatureChange::Yaw(num()?.rem_euclid(360.0)),
                    "health" if num()? <= 0.0 => {
                        if c.alive {
                            kill(lua, &sh, c.id)?;
                        }
                        return Ok(());
                    }
                    "health" => CreatureChange::Health(num()?),
                    "scale" => CreatureChange::Scale(num()?.clamp(0.01, MAX_SCALE)),
                    "state" => CreatureChange::State(num()? as i64),
                    "afraid" => CreatureChange::Afraid(num()?.max(0.0)),
                    "targetX" => CreatureChange::Target {
                        x: num()?,
                        z: c.target.1,
                    },
                    "targetZ" => CreatureChange::Target {
                        x: c.target.0,
                        z: num()?,
                    },
                    "anim" => CreatureChange::Anim(num()? as i64),
                    "animTime" => CreatureChange::AnimTime(num()?.max(0.0)),
                    "targetTime" => CreatureChange::TargetTime(num()?.max(0.0)),
                    "team" => CreatureChange::Team(num()?.clamp(0.0, 255.0) as i64),
                    "armor" => CreatureChange::Armor(num()?.max(0.0)),
                    "canKillHunter" => match value {
                        Value::Boolean(b) => CreatureChange::CanKillHunter(b),
                        _ => return Err(script_error(lua, "c.canKillHunter takes a boolean")),
                    },
                    "ai" | "tame" => match value {
                        Value::Boolean(b) if key == "ai" => CreatureChange::Ai(b),
                        Value::Boolean(b) => CreatureChange::Tame(b),
                        _ => return Err(script_error(lua, format!("c.{key} takes a boolean"))),
                    },
                    "speed" => CreatureChange::Speed(num()?.clamp(0.0, 10.0)),
                    "sight" => CreatureChange::Sight(within(num()?, 0.0, 100.0)),
                    "smell" => CreatureChange::Smell(within(num()?, 0.0, 100.0)),
                    "hearing" => CreatureChange::Hearing(within(num()?, 0.0, 100.0)),
                    "moveSpeed" => CreatureChange::MoveSpeed(num()?.clamp(0.0, 10.0)),
                    "turnSpeed" => CreatureChange::TurnSpeed(num()?.clamp(0.0, 10.0)),
                    "animSpeed" => CreatureChange::AnimSpeed(num()?.clamp(0.0, 10.0)),
                    "bleeding" => CreatureChange::Bleeding(within(num()?, 0.0, 3600.0)),
                    "skid" => match &value {
                        Value::Table(t) => {
                            let get = |k: &str, was: f64| -> mlua::Result<f64> {
                                Ok(finite_field(lua, t, "c.skid", k)?.unwrap_or(was))
                            };
                            // x and z are a direction (c2-core's slidex,
                            // slidez): each within -1 to 1.
                            CreatureChange::Skid {
                                time: within(get("time", c.skid.0)?, 0.0, 60.0),
                                x: get("x", c.skid.1)?.clamp(-1.0, 1.0),
                                z: get("z", c.skid.2)?.clamp(-1.0, 1.0),
                            }
                        }
                        _ => return Err(script_error(lua, "c.skid takes {time, x, z}")),
                    },
                    "tint" => CreatureChange::Tint(match &value {
                        Value::Nil => None,
                        v => Some(color::read(v).ok_or_else(|| {
                            script_error(lua, format!("c.tint takes a colour, not {}", show(v)))
                        })?),
                    }),
                    "target" => CreatureChange::Chase(match &value {
                        Value::Nil => None,
                        Value::UserData(u) => {
                            let t = u.borrow::<CreatureRef>()?.get(lua, &sh)?.id;
                            if t == c.id {
                                return Err(script_error(
                                    lua,
                                    "c.target cannot be the creature itself",
                                ));
                            }
                            Some(t)
                        }
                        _ => return Err(script_error(lua, "c.target takes a creature or nil")),
                    }),
                    "mood" => match &value {
                        Value::String(m) => match &*m.to_str()? {
                            "calm" => CreatureChange::Calm,
                            "alert" | "hunt" | "flee" => CreatureChange::Alert(60.0),
                            other => {
                                return Err(script_error(
                                    lua,
                                    format!("c.mood cannot be {other:?} in this edition"),
                                ))
                            }
                        },
                        _ => return Err(script_error(lua, "c.mood takes a string")),
                    },
                    "data" => {
                        match value {
                            Value::Table(t) => {
                                sh.data.borrow_mut().insert(c.id, t);
                            }
                            Value::Nil => {
                                sh.data.borrow_mut().remove(&c.id);
                            }
                            _ => return Err(script_error(lua, "c.data takes a table")),
                        }
                        return Ok(());
                    }
                    _ => {
                        return Err(script_error(
                            lua,
                            format!("c.{key} cannot be changed in this edition yet"),
                        ))
                    }
                };
                this.change(lua, &sh, change)?;
                Ok(())
            },
        );
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: Value| {
            Ok(match other {
                Value::UserData(u) => u.borrow::<CreatureRef>().is_ok_and(|o| o.id == this.id),
                _ => false,
            })
        });
        methods.add_meta_method(MetaMethod::ToString, |_, this, ()| {
            Ok(format!("Creature #{}", this.id))
        });
        methods.add_method("kill", |lua, this, ()| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            if !c.alive {
                return Ok(false);
            }
            kill(lua, &sh, this.id)
        });
        methods.add_method("remove", |lua, this, ()| {
            let sh = shared(lua)?;
            this.change(lua, &sh, CreatureChange::Remove)
        });
        methods.add_method(
            "teleport",
            |lua, this, (x, z, y): (f64, f64, Option<f64>)| {
                let sh = shared(lua)?;
                this.change(lua, &sh, CreatureChange::Pos { x, y, z })
                    .map(|_| ())
            },
        );
        methods.add_method("face", |lua, this, (x, z): (f64, f64)| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            this.change(
                lua,
                &sh,
                CreatureChange::Yaw(yaw_to(c.pos[0], c.pos[2], x, z)),
            )
            .map(|_| ())
        });
        methods.add_method("pos", |lua, this, ()| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            Ok((c.pos[0], c.pos[1], c.pos[2]))
        });
        methods.add_method(
            "distanceTo",
            |lua, this, (other, z): (Value, Option<f64>)| {
                let sh = shared(lua)?;
                let c = this.get(lua, &sh)?;
                let (x, z) = match (&other, z) {
                    (Value::UserData(u), _) => {
                        let o = u.borrow::<CreatureRef>()?.get(lua, &sh)?;
                        (o.pos[0], o.pos[2])
                    }
                    (Value::Integer(x), Some(z)) => (*x as f64, z),
                    (Value::Number(x), Some(z)) => (*x, z),
                    _ => {
                        return Err(script_error(
                            lua,
                            "c:distanceTo(other) or c:distanceTo(x, z)",
                        ))
                    }
                };
                Ok((c.pos[0] - x).hypot(c.pos[2] - z))
            },
        );
        methods.add_method("move", |lua, this, (distance, yaw): (f64, Option<f64>)| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            let (fx, fz) = forward(yaw.unwrap_or(c.yaw));
            let (x, z) = (c.pos[0] + fx * distance, c.pos[2] + fz * distance);
            this.change(lua, &sh, CreatureChange::Pos { x, y: None, z })
                .map(|_| ())
        });
        methods.add_method("alert", |lua, this, seconds: Option<f64>| {
            let sh = shared(lua)?;
            let s = seconds.unwrap_or(20.0).max(0.0);
            this.change(lua, &sh, CreatureChange::Alert(s)).map(|_| ())
        });
        methods.add_method("hurt", |lua, this, (amount, opts): (f64, Option<Table>)| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            if !c.alive {
                return Ok(0.0);
            }
            let flag = |key: &str, default: bool| -> mlua::Result<bool> {
                Ok(match &opts {
                    Some(t) => t.get::<Option<bool>>(key)?.unwrap_or(default),
                    None => default,
                })
            };
            let damage = amount.max(0.0) * c.armor;
            let change = CreatureChange::Hurt {
                damage,
                calm: flag("calm", false)?,
                bleed: flag("bleed", true)?,
                by_hunter: flag("byHunter", false)?,
            };
            this.change(lua, &sh, change)?;
            // The game rounds the damage: whether it died is the game's word.
            let id = c.id;
            let died = sh.host(move |h| h.creature(id).is_some_and(|c| !c.alive))?;
            if died && sh.has("kill") {
                let killer = match &opts {
                    Some(t) => match t.get::<Value>("attacker")? {
                        Value::UserData(u) => Some(u.borrow::<CreatureRef>()?.id),
                        _ => None,
                    },
                    None => None,
                };
                let by_hunter = flag("byHunter", false)?;
                emit_kill(
                    lua,
                    &sh,
                    &Kill {
                        id: c.id,
                        killer,
                        by_hunter,
                        tranquilized: false,
                    },
                );
            }
            Ok(damage)
        });
        methods.add_method("die", |lua, this, opts: Option<Table>| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            if !c.alive {
                return Ok(false);
            }
            let (killer, by_hunter) = match &opts {
                Some(t) => (
                    match t.get::<Value>("killer")? {
                        Value::UserData(u) => Some(u.borrow::<CreatureRef>()?.id),
                        _ => None,
                    },
                    t.get::<Option<bool>>("byHunter")?.unwrap_or(false)
                        || t.get::<Option<bool>>("trophy")?.unwrap_or(false),
                ),
                None => (None, false),
            };
            let change = if by_hunter {
                CreatureChange::DieByHunter
            } else {
                CreatureChange::Kill
            };
            let done = this.change(lua, &sh, change)?;
            if done && sh.has("kill") {
                emit_kill(
                    lua,
                    &sh,
                    &Kill {
                        id: c.id,
                        killer,
                        by_hunter,
                        tranquilized: false,
                    },
                );
            }
            Ok(done)
        });
        methods.add_method("nearby", |lua, this, (radius, filter): (f64, Value)| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            let (list, species) = sh.host(|h| (h.creatures(), h.species()))?;
            let mut f = Filter::read(filter, &species)?;
            f.radius = Some(radius);
            f.at = Some((c.pos[0], c.pos[2]));
            let found: Vec<AnyUserData> = f
                .apply(list, None)
                .iter()
                .filter(|o| o.id != c.id)
                .map(|o| handle(lua, &sh, o.id))
                .collect::<mlua::Result<_>>()?;
            lua.create_sequence_from(found)
        });
        creature_actions(methods);
    }
}

/// The creature's animations, sounds, camera and the game's actions.
fn creature_actions<M: UserDataMethods<CreatureRef>>(methods: &mut M) {
    methods.add_method("animate", |lua, this, dt: Option<f64>| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let id = this.id;
        sh.host(move |h| {
            let dt = within(dt.unwrap_or_else(|| h.dt()), 0.0, 60.0);
            h.animate(id, dt)
        })
    });
    methods.add_method("anims", |lua, this, ()| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        let anims = sh.host(move |h| h.species_anims(c.species))?;
        lua.create_sequence_from(anims.into_iter().map(|a| a.name))
    });
    methods.add_method("findAnim", |lua, this, name: String| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        let anims = sh.host(move |h| h.species_anims(c.species))?;
        let name = name.to_lowercase();
        Ok(anims
            .iter()
            .position(|a| a.name.to_lowercase().contains(&name))
            .map(|i| i as i64))
    });
    methods.add_method("follow", |lua, this, distance: Option<f64>| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let id = this.id;
        let d = within(distance.unwrap_or(800.0), 0.0, 100_000.0);
        sh.host(move |h| h.follow(Some(id), d))
    });
    methods.add_method("sound", |lua, this, (n, volume): (i64, Option<f64>)| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let id = this.id;
        let volume = volume.unwrap_or(1.0).clamp(0.0, 1.0);
        if let Ok(n) = usize::try_from(n) {
            sh.host(move |h| h.creature_sound(id, n, volume))?;
        }
        Ok(())
    });
    methods.add_method("screen", |lua, this, ()| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        let head = [c.pos[0], c.pos[1] + c.height, c.pos[2]];
        let at = sh.host(move |h| h.project(head))?;
        use mlua::IntoLuaMulti;
        match at {
            Some((x, y)) => (x, y).into_lua_multi(lua),
            None => Ok(none()),
        }
    });
    methods.add_method("attackHunter", |lua, this, force: Option<bool>| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        let id = c.id;
        let force = force.unwrap_or(false);
        if !c.alive || !sh.host(move |h| h.attack_hunter(id, force))? {
            return Ok(false);
        }
        let mut ev = TickEvent::PlayerDeath { killer: Some(id) };
        let spared = sh.has("player_death") && emit_tick(lua, &sh, &mut ev);
        if !spared {
            sh.host(move |h| h.kill_hunter(id))?;
        }
        Ok(true)
    });
    methods.add_method(
        "bite",
        |lua, this, (other, damage): (AnyUserData, Option<f64>)| {
            let sh = shared(lua)?;
            let c = this.get(lua, &sh)?;
            let victim = other.borrow::<CreatureRef>()?.get(lua, &sh)?;
            let (id, vid) = (c.id, victim.id);
            if !c.alive || !victim.alive || !sh.host(move |h| h.bite(id, vid))? {
                return Ok(false);
            }
            // A strong bite: half its species' full health.
            let sp_index = c.species;
            let strong =
                sh.host(move |h| h.species_at(sp_index).map_or(1.0, |s| s.health / 2.0))?;
            let mut ev = TickEvent::CreatureDamage {
                creature: vid,
                attacker: id,
                damage: within(damage.unwrap_or(strong), 0.0, MAX_HEALTH),
            };
            if sh.has("creature_damage") && emit_tick(lua, &sh, &mut ev) {
                return Ok(true);
            }
            let TickEvent::CreatureDamage { damage, .. } = ev else {
                return Ok(true);
            };
            let hurt = CreatureChange::Hurt {
                damage: damage.max(0.0) * victim.armor,
                calm: false,
                bleed: true,
                by_hunter: false,
            };
            sh.host(move |h| h.change_creature(vid, hurt))?;
            let died = sh.host(move |h| h.creature(vid).is_some_and(|v| !v.alive))?;
            if died && sh.has("kill") {
                emit_kill(
                    lua,
                    &sh,
                    &Kill {
                        id: vid,
                        killer: Some(id),
                        by_hunter: false,
                        tranquilized: false,
                    },
                );
            }
            Ok(true)
        },
    );
    methods.add_method("wander", |lua, this, radius: Option<f64>| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let id = this.id;
        let r = within(radius.unwrap_or(8048.0), 0.0, MAP_SIZE);
        use mlua::IntoLuaMulti;
        match sh.host(move |h| h.wander(id, r))? {
            Some((x, z)) => (x, z).into_lua_multi(lua),
            None => Ok(none()),
        }
    });
    methods.add_method("jump", |lua, this, ()| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let id = this.id;
        sh.host(move |h| h.jump(id))
    });
    methods.add_method("roar", |lua, this, face: Option<AnyUserData>| {
        let sh = shared(lua)?;
        this.get(lua, &sh)?;
        let face = match face {
            Some(u) => {
                let o = u.borrow::<CreatureRef>()?.get(lua, &sh)?;
                Some((o.pos[0], o.pos[2]))
            }
            None => None,
        };
        let id = this.id;
        sh.host(move |h| h.roar(id, face))
    });
    methods.add_method("threat", |lua, this, ()| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        let sp_index = c.species;
        let (sp, hunter) = sh.host(move |h| (h.species_at(sp_index), h.player()))?;
        let sp = sp.unwrap_or_default();
        let t = lua.create_table()?;
        t.raw_set("predator", sp.predator)?;
        t.raw_set(
            "attacks",
            c.alive && !c.tame && c.can_kill_hunter && (sp.predator || sp.dangerous),
        )?;
        t.raw_set("hunting", c.hunting_player)?;
        t.raw_set("alerted", c.alerted)?;
        t.raw_set("mood", mood(&c, sp.predator))?;
        if let Some(p) = hunter {
            let (dx, dz) = (p.pos[0] - c.pos[0], p.pos[2] - c.pos[2]);
            let distance = dx.hypot(dz);
            let (fx, fz) = forward(c.yaw);
            let heading = if distance > 0.0 {
                (fx * dx + fz * dz) / distance
            } else {
                1.0
            };
            let closing = c.velocity * heading;
            t.raw_set("distance", distance)?;
            t.raw_set("heading", heading)?;
            t.raw_set("closing", closing)?;
            if closing > 0.0 {
                t.raw_set("eta", distance / closing)?;
            }
        }
        Ok(t)
    });
    methods.add_method("awareOfHunter", |lua, this, ()| {
        let sh = shared(lua)?;
        let c = this.get(lua, &sh)?;
        Ok(c.alerted.then(|| c.aware.unwrap_or("unknown")))
    });
}

/// `c.mood`: what it is up to as far as the hunter is concerned.
fn mood(c: &CreatureInfo, predator: bool) -> &'static str {
    if !c.alive {
        "dead"
    } else if c.hunting_player {
        "hunt"
    } else if c.fleeing || (c.afraid > 0.0 && !predator) {
        "flee"
    } else if c.alerted {
        "alert"
    } else {
        "calm"
    }
}
