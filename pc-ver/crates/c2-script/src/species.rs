//! The SpeciesHandle (`world.species(id)`): a species' fields, read and
//! written, and its methods.

use mlua::{Lua, MetaMethod, UserData, UserDataMethods, Value};

use crate::color;
use crate::host::{KillCamera, SpeciesChange, SpeciesInfo};
use crate::runtime::script_error;
use crate::world::{finite_field, resolve, shared, show, within, MAP_SIZE, MAX_HEALTH, MAX_SCALE};

/// The farthest a kill camera's height or distance goes (units).
const CAMERA_MAX: f64 = 20_000.0;

/// `"#rrggbb"`, or nil.
fn hex(lua: &Lua, c: Option<crate::host::Rgb>) -> mlua::Result<Value> {
    Ok(match c {
        Some(c) => Value::String(lua.create_string(color::hex(c))?),
        None => Value::Nil,
    })
}

fn json(lua: &Lua, v: Option<&serde_json::Value>) -> mlua::Result<Value> {
    v.map_or(Ok(Value::Nil), |v| crate::json::to_lua(lua, v))
}

/// A list of species ids, or nil.
fn ids(lua: &Lua, list: Option<&[String]>) -> mlua::Result<Value> {
    match list {
        Some(l) => Ok(Value::Table(
            lua.create_sequence_from(l.iter().map(String::as_str))?,
        )),
        None => Ok(Value::Nil),
    }
}

/// Species ids from a script: one species, a list of them, or nil.
fn read_ids(
    lua: &Lua,
    v: &Value,
    species: &[SpeciesInfo],
    key: &str,
) -> mlua::Result<Option<Vec<String>>> {
    let one = |v: &Value| -> mlua::Result<String> {
        resolve(v, species)
            .map(|i| species[i].id.clone())
            .ok_or_else(|| script_error(lua, format!("species.{key}: no species {}", show(v))))
    };
    Ok(match v {
        Value::Nil => None,
        Value::Table(t) => Some(
            t.clone()
                .sequence_values::<Value>()
                .map(|v| one(&v?))
                .collect::<mlua::Result<_>>()?,
        ),
        v => Some(vec![one(v)?]),
    })
}

/// A species handle (`SpeciesHandle`). Writes last for the session (until
/// the scripts unload): later hunts keep them.
pub(crate) struct SpeciesRef(pub(crate) usize);

impl UserData for SpeciesRef {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, this, key: String| {
            let sh = shared(lua)?;
            let i = this.0;
            let Some(sp) = sh.host(move |h| h.species_at(i))? else {
                return Ok(Value::Nil);
            };
            Ok(match key.as_str() {
                "id" => Value::String(lua.create_string(&sp.id)?),
                "type" => Value::Integer(sp.kind),
                "name" => Value::String(lua.create_string(&sp.name)?),
                "loaded" => Value::Boolean(sp.loaded),
                "predator" => Value::Boolean(sp.predator),
                "huntable" => Value::Boolean(sp.huntable),
                "dangerous" => Value::Boolean(sp.dangerous),
                "flyer" => Value::Boolean(sp.flyer),
                "health" => Value::Number(sp.health),
                "animCount" => Value::Integer(sp.anim_count),
                "soundCount" => Value::Integer(sp.sound_count),
                "mass" => Value::Number(sp.mass),
                "size" => Value::Number(sp.size),
                "radius" => Value::Number(sp.radius),
                "score" => Value::Number(sp.score),
                "smell" => Value::Number(sp.smell),
                "sight" => Value::Number(sp.sight),
                "hearing" => Value::Number(sp.hearing),
                "scaleMin" => Value::Number(sp.scale_min),
                "scaleRange" => Value::Number(sp.scale_range),
                "flags" => Value::Integer(
                    i64::from(sp.huntable)
                        | i64::from(sp.dangerous) << 1
                        | i64::from(sp.flyer) << 2,
                ),
                "radar" => sp.radar.map_or(Value::Nil, Value::Boolean),
                "scannable" => Value::Boolean(sp.scannable),
                "carryHeight" => Value::Number(sp.carry_height),
                "callVariants" => Value::Integer(sp.call_variants),
                "bloodColor" => hex(lua, sp.blood_color)?,
                "radarColor" => hex(lua, sp.radar_color)?,
                "radarMark" => match &sp.radar_mark {
                    Some(m) => Value::String(lua.create_string(m)?),
                    None => Value::Nil,
                },
                "trophyPose" => json(lua, sp.trophy_pose.as_ref())?,
                "animSets" => json(lua, sp.anim_sets.as_ref())?,
                "walkSpeed" => sp.walk_speed.map_or(Value::Nil, Value::Number),
                "runSpeed" => sp.run_speed.map_or(Value::Nil, Value::Number),
                "jumpSpeed" => sp.jump_speed.map_or(Value::Nil, Value::Number),
                "swimSpeed" => sp.swim_speed.map_or(Value::Nil, Value::Number),
                "flySpeed" => sp.fly_speed.map_or(Value::Nil, Value::Number),
                "glideSpeed" => sp.glide_speed.map_or(Value::Nil, Value::Number),
                "fleeTurnSpeed" => Value::Number(sp.flee_turn_speed),
                "killRadius" => sp.kill_radius.map_or(Value::Nil, Value::Number),
                "answersCalls" => ids(lua, sp.answers_calls.as_deref())?,
                "fearsCalls" => ids(lua, sp.fears_calls.as_deref())?,
                "charge" => sp.charge.map_or(Value::Nil, Value::Number),
                "chargeWhen" => Value::String(lua.create_string(&sp.charge_when)?),
                "killCamera" => match sp.kill_camera {
                    Some(k) => {
                        let t = lua.create_table()?;
                        t.raw_set("height", k.height)?;
                        t.raw_set("distance", k.distance)?;
                        t.raw_set("waterHeight", k.water_height)?;
                        t.raw_set("waterDistance", k.water_distance)?;
                        t.raw_set("waterDepth", k.water_depth)?;
                        Value::Table(t)
                    }
                    None => Value::Nil,
                },
                "hunterModel" => ids(lua, sp.hunter_model.as_deref())?,
                _ => Value::Nil,
            })
        });
        methods.add_meta_method(
            MetaMethod::NewIndex,
            |lua, this, (key, value): (String, Value)| -> mlua::Result<()> {
                let sh = shared(lua)?;
                let i = this.0;
                let Some(sp) = sh.host(move |h| h.species_at(i))? else {
                    return Ok(());
                };
                let num = || -> mlua::Result<f64> {
                    match &value {
                        Value::Integer(n) => Ok(*n as f64),
                        Value::Number(n) if n.is_finite() => Ok(*n),
                        other => Err(script_error(
                            lua,
                            format!("species.{key} takes a number, not {other:?}"),
                        )),
                    }
                };
                let flag = |want: bool, what: &str| -> mlua::Result<()> {
                    match what {
                        "huntable" if want != sp.huntable => Err(script_error(
                            lua,
                            "species.huntable follows the species' AI in this edition",
                        )),
                        "flyer" if want != sp.flyer => Err(script_error(
                            lua,
                            "species.flyer follows the species' AI in this edition",
                        )),
                        _ => Ok(()),
                    }
                };
                let change = match key.as_str() {
                    "health" => SpeciesChange::Health(num()?.clamp(1.0, MAX_HEALTH)),
                    "mass" => SpeciesChange::Mass(num()?.max(0.0)),
                    "size" => SpeciesChange::Size(num()?.max(0.0)),
                    "radius" => SpeciesChange::Radius(num()?.max(0.0)),
                    "score" => SpeciesChange::Score(num()?),
                    "smell" => SpeciesChange::Smell(num()?.max(0.01)),
                    "sight" => SpeciesChange::Sight(num()?.max(0.01)),
                    "hearing" => SpeciesChange::Hearing(num()?.max(0.0)),
                    "scaleMin" => SpeciesChange::ScaleMin(num()?.clamp(0.01, MAX_SCALE)),
                    "scaleRange" => SpeciesChange::ScaleRange(num()?.clamp(0.0, MAX_SCALE)),
                    "dangerous" | "huntable" | "flyer" => {
                        let Value::Boolean(b) = value else {
                            return Err(script_error(
                                lua,
                                format!("species.{key} takes a boolean"),
                            ));
                        };
                        flag(b, &key)?;
                        SpeciesChange::Dangerous(if key == "dangerous" { b } else { sp.dangerous })
                    }
                    "flags" => {
                        let f = num()? as i64;
                        flag(f & 1 != 0, "huntable")?;
                        flag(f & 4 != 0, "flyer")?;
                        SpeciesChange::Dangerous(f & 2 != 0)
                    }
                    "radar" => SpeciesChange::Radar(match value {
                        Value::Nil => None,
                        Value::Boolean(b) => Some(b),
                        _ => return Err(script_error(lua, "species.radar takes a boolean or nil")),
                    }),
                    "scannable" => match value {
                        Value::Boolean(b) => SpeciesChange::Scannable(b),
                        _ => return Err(script_error(lua, "species.scannable takes a boolean")),
                    },
                    "carryHeight" => {
                        SpeciesChange::CarryHeight(within(num()?, -MAP_SIZE, MAP_SIZE))
                    }
                    "callVariants" => SpeciesChange::CallVariants(num()?.clamp(1.0, 3.0) as i64),
                    "bloodColor" | "radarColor" => {
                        let c = match &value {
                            Value::Nil => None,
                            v => Some(color::read(v).ok_or_else(|| {
                                script_error(lua, format!("species.{key} takes a colour or nil"))
                            })?),
                        }
                        .map(|c| [c[0], c[1], c[2]]);
                        if key == "bloodColor" {
                            SpeciesChange::BloodColor(c)
                        } else {
                            SpeciesChange::RadarColor(c)
                        }
                    }
                    "radarMark" => SpeciesChange::RadarMark(match &value {
                        Value::Nil => None,
                        Value::String(m) => Some(m.to_str()?.to_string()),
                        _ => {
                            return Err(script_error(lua, "species.radarMark takes a text or nil"))
                        }
                    }),
                    "trophyPose" | "animSets" => {
                        let v = match &value {
                            Value::Nil => None,
                            Value::Table(_) => {
                                Some(crate::json::from_lua(&value).map_err(|e| {
                                    script_error(lua, format!("species.{key}: {e}"))
                                })?)
                            }
                            _ => {
                                return Err(script_error(
                                    lua,
                                    format!("species.{key} takes a table"),
                                ))
                            }
                        };
                        if key == "trophyPose" {
                            SpeciesChange::TrophyPose(v)
                        } else {
                            SpeciesChange::AnimSets(v)
                        }
                    }
                    "walkSpeed" | "runSpeed" | "jumpSpeed" | "swimSpeed" | "flySpeed"
                    | "glideSpeed" => {
                        let v = match value {
                            Value::Nil => None,
                            _ => Some(num()?.clamp(0.0, 100.0)),
                        };
                        match key.as_str() {
                            "walkSpeed" => SpeciesChange::WalkSpeed(v),
                            "runSpeed" => SpeciesChange::RunSpeed(v),
                            "jumpSpeed" => SpeciesChange::JumpSpeed(v),
                            "swimSpeed" => SpeciesChange::SwimSpeed(v),
                            "flySpeed" => SpeciesChange::FlySpeed(v),
                            _ => SpeciesChange::GlideSpeed(v),
                        }
                    }
                    "fleeTurnSpeed" => SpeciesChange::FleeTurnSpeed(num()?.clamp(0.0, 10.0)),
                    "killRadius" | "charge" => {
                        let v = match value {
                            Value::Nil => None,
                            _ => Some(within(num()?, 0.0, MAP_SIZE)),
                        };
                        if key == "killRadius" {
                            SpeciesChange::KillRadius(v)
                        } else {
                            SpeciesChange::Charge(v)
                        }
                    }
                    "chargeWhen" => match &value {
                        Value::String(w)
                            if matches!(&*w.to_str()?, "always" | "hurt" | "unhurt") =>
                        {
                            SpeciesChange::ChargeWhen(w.to_str()?.to_string())
                        }
                        _ => {
                            return Err(script_error(
                                lua,
                                "species.chargeWhen is \"always\", \"hurt\" or \"unhurt\"",
                            ))
                        }
                    },
                    "answersCalls" | "fearsCalls" | "hunterModel" => {
                        let list = sh.host(|h| h.species())?;
                        let v = read_ids(lua, &value, &list, &key)?;
                        match key.as_str() {
                            "answersCalls" => SpeciesChange::AnswersCalls(v),
                            "fearsCalls" => SpeciesChange::FearsCalls(v),
                            _ => SpeciesChange::HunterModel(v),
                        }
                    }
                    "killCamera" => SpeciesChange::KillCamera(match &value {
                        Value::Nil => None,
                        Value::Table(t) => {
                            let was = sp.kill_camera.unwrap_or(KillCamera {
                                height: 512.0,
                                distance: 824.0,
                                water_height: 512.0,
                                water_distance: 824.0,
                                water_depth: 0.0,
                            });
                            // Units, as far as the camera goes from the
                            // body; finite numbers only, as for `c.skid`.
                            let get = |k: &str, d: f64| -> mlua::Result<f64> {
                                let v = finite_field(lua, t, "species.killCamera", k)?;
                                Ok(v.unwrap_or(d).clamp(0.0, CAMERA_MAX))
                            };
                            let (height, distance) =
                                (get("height", was.height)?, get("distance", was.distance)?);
                            Some(KillCamera {
                                height,
                                distance,
                                water_height: get("waterHeight", height)?,
                                water_distance: get("waterDistance", distance)?,
                                water_depth: get("waterDepth", was.water_depth)?,
                            })
                        }
                        _ => return Err(script_error(lua, "species.killCamera takes a table")),
                    }),
                    _ => {
                        return Err(script_error(
                            lua,
                            format!("species.{key} cannot be changed in this edition yet"),
                        ))
                    }
                };
                sh.host(move |h| h.set_species(i, change)).map(|_| ())
            },
        );
        methods.add_method("anims", |lua, this, ()| {
            let sh = shared(lua)?;
            let i = this.0;
            let list = sh.host(move |h| h.species_anims(i))?;
            let out = lua.create_table()?;
            for (n, a) in list.into_iter().enumerate() {
                let t = lua.create_table()?;
                t.raw_set("index", n)?;
                t.raw_set("name", a.name)?;
                t.raw_set("fps", a.fps)?;
                t.raw_set("frames", a.frames)?;
                t.raw_set("length", a.length)?;
                t.raw_set("sound", a.sound)?;
                out.raw_set(n + 1, t)?;
            }
            Ok(out)
        });
        methods.add_method("animFps", |lua, this, (n, fps): (usize, Option<f64>)| {
            let sh = shared(lua)?;
            let i = this.0;
            if let Some(fps) = fps {
                let change = SpeciesChange::AnimFps(n, fps.clamp(1.0, 1000.0));
                sh.host(move |h| h.set_species(i, change))?;
            }
            let a = sh.host(move |h| h.species_anims(i).into_iter().nth(n))?;
            Ok(a.map(|a| a.fps.round() as i64))
        });
        methods.add_method(
            "animSound",
            |lua, this, (n, sound): (usize, Option<i64>)| {
                let sh = shared(lua)?;
                let i = this.0;
                if let Some(sound) = sound {
                    let change = SpeciesChange::AnimSound(n, sound.max(-1));
                    sh.host(move |h| h.set_species(i, change))?;
                }
                let a = sh.host(move |h| h.species_anims(i).into_iter().nth(n))?;
                Ok(a.map(|a| a.sound))
            },
        );
        methods.add_method("applyToLiving", |lua, this, ()| {
            let sh = shared(lua)?;
            let i = this.0;
            sh.host(move |h| h.apply_species(i))
        });
        methods.add_method("reset", |lua, this, ()| {
            let sh = shared(lua)?;
            let i = this.0;
            sh.host(move |h| h.reset_species(i))
        });
        methods.add_meta_method(MetaMethod::Eq, |_, this, other: Value| {
            Ok(match other {
                Value::UserData(u) => u.borrow::<SpeciesRef>().is_ok_and(|o| o.0 == this.0),
                _ => false,
            })
        });
        methods.add_meta_method(MetaMethod::ToString, |lua, this, ()| {
            let sh = shared(lua)?;
            let i = this.0;
            let id = sh.host(move |h| h.species_at(i).map(|s| s.id))?;
            Ok(format!("Species {}", id.unwrap_or_default()))
        });
    }
}
