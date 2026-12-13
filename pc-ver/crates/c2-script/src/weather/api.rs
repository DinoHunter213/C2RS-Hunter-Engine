//! The weather's API tables: `weather`, and the `world.weather` and
//! `world.wind` handles.

use super::*;

/// A colour from a script (the API's Color: `"#rrggbb"`, a name, or
/// `{r =, g =, b =, a =}`).
pub(crate) fn color(lua: &Lua, v: &Value, what: &str) -> mlua::Result<[f64; 4]> {
    crate::color::read(v).ok_or_else(|| {
        script_error(
            lua,
            format!("{what} takes a colour (\"#rrggbb\" or {{r =, g =, b =}})"),
        )
    })
}

fn rgb_table(lua: &Lua, c: &[f64]) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set("r", c[0])?;
    t.raw_set("g", c[1])?;
    t.raw_set("b", c[2])?;
    if let Some(a) = c.get(3) {
        t.raw_set("a", *a)?;
    }
    Ok(t)
}

/// The values as a table: `weather.current()`'s fields and its `target`.
fn values_table(lua: &Lua, v: &WeatherValues, t: &Table) -> mlua::Result<()> {
    t.raw_set("fogStart", v.fog_start)?;
    t.raw_set("fogEnd", v.fog_end)?;
    t.raw_set("skyColor", rgb_table(lua, &v.sky)?)?;
    t.raw_set("sunColor", rgb_table(lua, &v.sun)?)?;
    t.raw_set("shadowColor", rgb_table(lua, &v.shadow)?)?;
    t.raw_set("skyPlaneColor", rgb_table(lua, &v.sky_plane)?)?;
    t.raw_set("cloudsSpeed", v.clouds_speed)?;
    t.raw_set("cover", v.cover)?;
    t.raw_set("rain", v.rain)?;
    t.raw_set("snow", v.snow)?;
    t.raw_set("lightning", v.lightning)?;
    Ok(())
}

fn number(lua: &Lua, v: &Value, what: &str) -> mlua::Result<f64> {
    match v {
        Value::Integer(n) => Ok(*n as f64),
        Value::Number(n) if n.is_finite() => Ok(*n),
        other => Err(script_error(
            lua,
            format!("{what} takes a number, not a {}", other.type_name()),
        )),
    }
}

/// The optional fade time of a call.
fn seconds(lua: &Lua, v: Option<&Value>) -> mlua::Result<f64> {
    match v {
        None | Some(Value::Nil) => Ok(0.0),
        Some(v) => number(lua, v, "the fade").map(|s| s.clamp(0.0, 3600.0)),
    }
}

/// The values a table names, by index (colours as three or four).
fn table_values(lua: &Lua, t: &Table) -> mlua::Result<Vec<(usize, f64)>> {
    let mut out = Vec::new();
    for name in NAMES {
        let v: Value = t.raw_get(*name)?;
        if v.is_nil() {
            continue;
        }
        let Some(range) = slots(name) else {
            continue;
        };
        if range.len() == 1 {
            out.push((range.start, number(lua, &v, name)?));
        } else {
            let c = color(lua, &v, name)?;
            for (k, i) in range.enumerate() {
                out.push((i, c[k]));
            }
        }
    }
    Ok(out)
}

fn not_in_hunt(lua: &Lua, what: &str) -> mlua::Error {
    script_error(
        lua,
        format!("{what}: the weather belongs to a hunt's map (not in a hunt now)"),
    )
}

/// Adds `weather`, `world.weather` and `world.wind` (after `world`).
pub(crate) fn install(lua: &Lua, sh: &Rc<Shared>, env: &Table) -> mlua::Result<()> {
    env.raw_set("weather", weather(lua, sh)?)?;
    let world: Table = env.raw_get("world")?;
    world.raw_set("weather", lua.create_userdata(WeatherRef)?)?;
    world.raw_set("wind", lua.create_userdata(WindRef)?)?;
    Ok(())
}

/// The `weather` table.
fn weather(lua: &Lua, sh: &Rc<Shared>) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set(
        "presets",
        lua.create_function(|lua, ()| lua.create_sequence_from(PRESETS.iter().copied()))?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "current",
        lua.create_function(move |lua, ()| {
            let now = s.clock_ms.get();
            let Some(w) = s.weather_state()? else {
                return Ok(Value::Nil);
            };
            let t = lua.create_table()?;
            t.raw_set("preset", w.preset.as_str())?;
            t.raw_set("fade", w.fade_left(now))?;
            values_table(lua, &w.values(now), &t)?;
            let target = lua.create_table()?;
            values_table(lua, &w.target(), &target)?;
            t.raw_set("target", target)?;
            Ok(Value::Table(t))
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "set",
        lua.create_function(move |lua, (what, secs): (Value, Option<Value>)| {
            let secs = seconds(lua, secs.as_ref())?;
            let now = s.clock_ms.get();
            {
                let Some(mut w) = s.weather_state()? else {
                    return Err(not_in_hunt(lua, "weather.set"));
                };
                match &what {
                    Value::String(name) => {
                        let name = name.to_str()?.to_string();
                        let p = preset(&name, &w.map.values).ok_or_else(|| {
                            script_error(
                                lua,
                                format!(
                                    "weather.set: no preset {name:?} (weather.presets() lists them)"
                                ),
                            )
                        })?;
                        w.fade(now, to_array(&p).into_iter().enumerate(), secs);
                        w.preset = name;
                    }
                    Value::Table(t) => {
                        let base: Value = t.raw_get("preset")?;
                        let mut to: Vec<(usize, f64)> = Vec::new();
                        if let Value::String(name) = &base {
                            let name = name.to_str()?.to_string();
                            let p = preset(&name, &w.map.values).ok_or_else(|| {
                                script_error(lua, format!("weather.set: no preset {name:?}"))
                            })?;
                            to.extend(to_array(&p).into_iter().enumerate());
                            w.preset = "custom".into();
                        }
                        to.extend(table_values(lua, t)?);
                        w.fade(now, to, secs);
                    }
                    other => {
                        return Err(script_error(
                            lua,
                            format!(
                                "weather.set takes a preset's name or a table, not a {}",
                                other.type_name()
                            ),
                        ))
                    }
                }
            }
            s.draw_weather()
        })?,
    )?;
    let s = Rc::clone(sh);
    t.raw_set(
        "reset",
        lua.create_function(move |lua, secs: Option<Value>| {
            let secs = seconds(lua, secs.as_ref())?;
            let now = s.clock_ms.get();
            {
                let Some(mut w) = s.weather_state()? else {
                    return Err(not_in_hunt(lua, "weather.reset"));
                };
                let p = map_preset(&w.map.values);
                w.fade(now, to_array(&p).into_iter().enumerate(), secs);
                w.preset = "map".into();
            }
            s.draw_weather()
        })?,
    )?;
    for (name, i) in [("rain", 17), ("snow", 18), ("lightning", 19), ("cover", 16)] {
        let s = Rc::clone(sh);
        t.raw_set(
            name,
            lua.create_function(move |lua, args: MultiValue| {
                let now = s.clock_ms.get();
                if args.is_empty() {
                    return Ok(match s.weather_state()? {
                        Some(w) => w.fades[i].value(now),
                        None => 0.0,
                    });
                }
                let secs = seconds(lua, args.get(1))?;
                let v = {
                    let Some(mut w) = s.weather_state()? else {
                        return Err(not_in_hunt(lua, &format!("weather.{name}")));
                    };
                    let to = match &args[0] {
                        // The map's own: none, or its snow.
                        Value::Nil => to_array(&map_preset(&w.map.values))[i],
                        v => number(lua, v, &format!("weather.{name}"))?,
                    };
                    w.fade(now, [(i, to)], secs);
                    w.fades[i].value(now)
                };
                s.draw_weather()?;
                Ok(v)
            })?,
        )?;
    }
    let s = Rc::clone(sh);
    t.raw_set(
        "strike",
        lua.create_function(move |lua, (x, z): (Option<f64>, Option<f64>)| {
            let Some(p) = s.host(|h| h.player())? else {
                return Err(not_in_hunt(lua, "weather.strike"));
            };
            let (x, z) = match (x, z) {
                (Some(x), Some(z)) => (
                    within(x, -MAP_SIZE * 4.0, MAP_SIZE * 4.0),
                    within(z, -MAP_SIZE * 4.0, MAP_SIZE * 4.0),
                ),
                _ => {
                    let Some(mut w) = s.weather_state()? else {
                        return Err(not_in_hunt(lua, "weather.strike"));
                    };
                    let yaw = w.random() * std::f64::consts::TAU;
                    let r = w.random();
                    let d = STRIKE_NEAR + (STRIKE_FAR - STRIKE_NEAR) * r * r;
                    (p.pos[0] + d * yaw.sin(), p.pos[2] - d * yaw.cos())
                }
            };
            // nil: more strikes this tick than the game takes.
            let Some(st) = s.strike(x, z)? else {
                return Ok(Value::Nil);
            };
            let t = lua.create_table()?;
            t.raw_set("x", st.x)?;
            t.raw_set("z", st.z)?;
            t.raw_set("distance", st.distance)?;
            t.raw_set("delay", st.distance / SOUND_SPEED)?;
            Ok(Value::Table(t))
        })?,
    )?;
    Ok(t)
}

/// `world.weather`: the map's weather as it is drawn.
pub(crate) struct WeatherRef;

impl UserData for WeatherRef {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, key: String| {
            let sh = shared(lua)?;
            let now = sh.clock_ms.get();
            let view = sh.view_distance.get();
            let Some(w) = sh.weather_state()? else {
                return Ok(Value::Nil);
            };
            let d = w.draw(now, view);
            let v = &d.values;
            Ok(match key.as_str() {
                "fogStart" => Value::Number(v.fog_start),
                "fogEnd" => Value::Number(v.fog_end),
                "skyColor" => Value::Table(rgb_table(lua, &v.sky)?),
                "sunColor" => Value::Table(rgb_table(lua, &v.sun)?),
                "shadowColor" => Value::Table(rgb_table(lua, &v.shadow)?),
                "skyPlaneColor" => Value::Table(rgb_table(lua, &v.sky_plane)?),
                "cloudsSpeed" => Value::Number(v.clouds_speed),
                // The weather's snowfall (the drawn values carry no flash).
                "snow" => Value::Number(w.fades[18].value(now)),
                "viewDistance" => Value::Number(view.unwrap_or(w.map.view_distance)),
                "fogCount" => Value::Integer(w.fogs.len() as i64),
                "waterCount" => Value::Integer(w.waters.len() as i64),
                "time" => {
                    drop(w);
                    match sh.host(|h| h.time_of_day())? {
                        Some(t) => t.into_lua(lua)?,
                        None => Value::Nil,
                    }
                }
                _ => Value::Nil,
            })
        });
        methods.add_meta_method(
            MetaMethod::NewIndex,
            |lua, _, (key, value): (String, Value)| {
                let sh = shared(lua)?;
                let now = sh.clock_ms.get();
                if key == "viewDistance" {
                    let v = match value {
                        Value::Nil => None,
                        v => Some(
                            number(lua, &v, "world.weather.viewDistance")?
                                .clamp(VIEW_MIN, VIEW_MAX),
                        ),
                    };
                    let Some(mut w) = sh.weather_state()? else {
                        return Err(not_in_hunt(lua, "world.weather"));
                    };
                    sh.view_distance.set(v);
                    w.active = true;
                    drop(w);
                    return sh.draw_weather();
                }
                let writable = matches!(
                    key.as_str(),
                    "fogStart"
                        | "fogEnd"
                        | "skyColor"
                        | "sunColor"
                        | "shadowColor"
                        | "skyPlaneColor"
                        | "cloudsSpeed"
                        | "snow"
                );
                let range = match slots(&key) {
                    Some(r) if writable => r,
                    _ => {
                        return Err(script_error(
                            lua,
                            format!("world.weather.{key} cannot be changed"),
                        ))
                    }
                };
                let to: Vec<(usize, f64)> = if range.len() == 1 {
                    vec![(range.start, number(lua, &value, &key)?)]
                } else {
                    let c = color(lua, &value, &key)?;
                    range.enumerate().map(|(k, i)| (i, c[k])).collect()
                };
                {
                    let Some(mut w) = sh.weather_state()? else {
                        return Err(not_in_hunt(lua, "world.weather"));
                    };
                    // A field written here is the weather's from now on.
                    w.fade(now, to, 0.0);
                }
                sh.draw_weather()
            },
        );
        methods.add_method("fog", |lua, _, i: i64| {
            let sh = shared(lua)?;
            let Some(w) = sh.weather_state()? else {
                return Ok(MultiValue::new());
            };
            match usize::try_from(i - 1).ok().and_then(|i| w.fogs.get(i)) {
                Some(f) => (f.altitude, f.poisonous).into_lua_multi(lua),
                None => Ok(MultiValue::new()),
            }
        });
        methods.add_method(
            "setFog",
            |lua, _, (i, altitude, poisonous): (i64, f64, Option<bool>)| {
                let sh = shared(lua)?;
                {
                    let Some(mut w) = sh.weather_state()? else {
                        return Err(not_in_hunt(lua, "world.weather:setFog"));
                    };
                    let n = w.fogs.len();
                    let f = usize::try_from(i - 1)
                        .ok()
                        .and_then(|i| w.fogs.get_mut(i))
                        .ok_or_else(|| {
                            script_error(
                                lua,
                                format!("world.weather:setFog: no fog volume {i} (1 to {n})"),
                            )
                        })?;
                    f.altitude = within(altitude, -FOG_MAX, FOG_MAX);
                    if let Some(p) = poisonous {
                        f.poisonous = p;
                    }
                    w.active = true;
                }
                sh.draw_weather()
            },
        );
        methods.add_method("water", |lua, _, i: i64| {
            let sh = shared(lua)?;
            let Some(w) = sh.weather_state()? else {
                return Ok(Value::Nil);
            };
            let Some(water) = usize::try_from(i - 1).ok().and_then(|i| w.waters.get(i)) else {
                return Ok(Value::Nil);
            };
            let t = lua.create_table()?;
            t.raw_set("level", water.level)?;
            t.raw_set("color", rgb_table(lua, &water.color)?)?;
            t.raw_set("opacity", water.opacity)?;
            Ok(Value::Table(t))
        });
        methods.add_method(
            "setWater",
            |lua, _, (i, c, opacity): (i64, Value, Option<f64>)| {
                let sh = shared(lua)?;
                let c = match c {
                    Value::Nil => None,
                    c => Some(color(lua, &c, "world.weather:setWater")?),
                };
                {
                    let Some(mut w) = sh.weather_state()? else {
                        return Err(not_in_hunt(lua, "world.weather:setWater"));
                    };
                    let n = w.waters.len();
                    let water = usize::try_from(i - 1)
                        .ok()
                        .and_then(|i| w.waters.get_mut(i))
                        .ok_or_else(|| {
                            script_error(
                                lua,
                                format!("world.weather:setWater: no water {i} (1 to {n})"),
                            )
                        })?;
                    if let Some(c) = c {
                        water.color = [c[0], c[1], c[2]];
                    }
                    if let Some(o) = opacity {
                        water.opacity = o.clamp(0.0, 1.0);
                    }
                    w.active = true;
                }
                sh.draw_weather()
            },
        );
        methods.add_method("reset", |lua, _, ()| {
            let sh = shared(lua)?;
            let hunt = sh.hunt.get();
            let Some(map) = sh.host(|h| h.map_weather())? else {
                return Ok(());
            };
            // Every script change of the weather is undone, as when the
            // scripts unload.
            *sh.weather.borrow_mut() = Some(State::new(hunt, map, sh.hunt_seed.get()));
            sh.view_distance.set(None);
            sh.host(|h| h.draw_weather(None))
        });
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Weather"));
    }
}

/// `world.wind`.
pub(crate) struct WindRef;

impl UserData for WindRef {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::Index, |lua, _, key: String| {
            let sh = shared(lua)?;
            let Some(w) = sh.host(|h| h.wind())? else {
                return Ok(Value::Nil);
            };
            let rad = w.yaw.to_radians();
            Ok(match key.as_str() {
                "yaw" => Value::Number(w.yaw),
                "speed" => Value::Number(w.speed),
                "locked" => Value::Boolean(w.locked),
                "targetYaw" => Value::Number(w.target_yaw),
                "targetSpeed" => Value::Number(w.target_speed),
                "dirX" => Value::Number(rad.sin()),
                "dirZ" => Value::Number(-rad.cos()),
                _ => Value::Nil,
            })
        });
        methods.add_meta_method(
            MetaMethod::NewIndex,
            |lua, _, (key, value): (String, Value)| {
                let sh = shared(lua)?;
                let change = match key.as_str() {
                    "yaw" => {
                        WindChange::Yaw(number(lua, &value, "world.wind.yaw")?.rem_euclid(360.0))
                    }
                    "speed" => WindChange::Speed(
                        number(lua, &value, "world.wind.speed")?.clamp(0.0, 100.0),
                    ),
                    "locked" => match value {
                        Value::Boolean(b) => WindChange::Locked(b),
                        _ => return Err(script_error(lua, "world.wind.locked takes a boolean")),
                    },
                    _ => {
                        return Err(script_error(
                            lua,
                            format!("world.wind.{key} cannot be changed"),
                        ))
                    }
                };
                if !sh.host(move |h| h.set_wind(change))? {
                    return Err(script_error(
                        lua,
                        "world.wind: there is no wind outside a hunt",
                    ));
                }
                if let WindChange::Locked(b) = change {
                    sh.wind_locked.set(b);
                }
                Ok(())
            },
        );
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("Wind"));
    }
}
