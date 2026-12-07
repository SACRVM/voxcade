//! A thing as a script holds it (`player` too): its body, its state, what it does.

use super::*;

/// A thing as a script holds it: its id. `player` is one too (`PLAYER`):
/// everything a thing has, its state the run's, its figure the host's
/// from level to level.
#[derive(Clone, Copy, Debug)]
pub struct ThingRef(pub u32);

impl UserData for ThingRef {
    fn add_fields<F: UserDataFields<Self>>(f: &mut F) {
        f.add_meta_field(MetaMethod::Type, "thing");
        f.add_field_method_get("id", |_, t| Ok(handle_seat(t.0).is_none().then_some(t.0)));
        f.add_field_method_get("seat", |_, t| Ok(handle_seat(t.0)));
        // A player's keys (`input` is seat 1's) and what it plays with.
        f.add_field_method_get("input", |lua, t| {
            let Some(seat) = handle_seat(t.0) else { return Err(mlua::Error::runtime("thing.input: only a player has keys (thing.seat)")) };
            let view = look(lua, |h| {
                if !h.ticking {
                    return Err(mlua::Error::runtime("player.input: the keys held are only there in on_tick"));
                }
                let s = &h.seats[seat - 1];
                Ok(InputView::new(s.input.clone(), s.before.clone(), h.actions.clone(), s.held_for, h.gate(seat)))
            })?;
            lua.create_userdata(view)
        });
        f.add_field_method_get("controls", |lua, t| match handle_seat(t.0) {
            Some(seat) => lua.create_userdata(ControlsView(seat)),
            None => Err(mlua::Error::runtime("thing.controls: only a player plays with something (thing.seat)")),
        });
        f.add_field_method_get("kind", |lua, t| look(lua, |h| Ok(h.kind_name(h.thing(t.0)?.kind).map(str::to_string))));
        f.add_field_method_get("x", |lua, t| look(lua, |h| Ok(h.thing(t.0)?.body.pos.x)));
        f.add_field_method_get("y", |lua, t| look(lua, |h| Ok(h.thing(t.0)?.body.pos.y)));
        f.add_field_method_get("z", |lua, t| look(lua, |h| Ok(h.thing(t.0)?.body.pos.z)));
        f.add_field_method_get("on_ground", |lua, t| look(lua, |h| Ok(h.thing(t.0)?.body.on_ground)));
        // The way to a wall beside it (within half a voxel: bodies move in
        // steps of less), higher than a step (the way it faces first), or
        // nil.
        f.add_field_method_get("wall", |lua, t| {
            let way = look(lua, |h| {
                let seen = h.thing(t.0)?;
                let (b, half) = (seen.body, seen.half);
                let sim = h.host.sim();
                let lift = (sim.cfg.physics.step.max(0) as f32 + 0.01).min(b.height * 0.5);
                let ways = [b.look, glam::IVec2::X, glam::IVec2::NEG_X, glam::IVec2::Y, glam::IVec2::NEG_Y];
                Ok(ways.into_iter().filter(|w| *w != glam::IVec2::ZERO).find(|w| {
                    let at = b.pos + w.as_vec2().extend(0.0) * 0.5 + Vec3::Z * lift;
                    crate::sim::body_hits(&sim.world, at, half, b.height - lift)
                }))
            })?;
            match way {
                Some(w) => {
                    let t = lua.create_table()?;
                    t.raw_set("x", w.x)?;
                    t.raw_set("y", w.y)?;
                    Ok(Value::Table(t))
                }
                None => Ok(Value::Nil),
            }
        });
        // What it does by its ready-made rules' phases (the RPG kit's: a
        // wind-up, a strike, a dodge), nil where it does nothing of them.
        let doing = |lua: &Lua, raw: u32| -> mlua::Result<Option<crate::lua::host::Doing>> {
            look(lua, |h| {
                let id = match handle_seat(raw) {
                    Some(1) => h.host.player_id(),
                    Some(seat) => h.host.seat_figure(seat),
                    None => Some(crate::sim::things::Id::from_raw(raw)),
                };
                Ok(id.and_then(|id| h.host.doing(id)))
            })
        };
        f.add_field_method_get("attacking", move |lua, t| Ok(doing(lua, t.0)?.and_then(|d| d.weapon)));
        f.add_field_method_get("phase", move |lua, t| Ok(doing(lua, t.0)?.map(|d| d.phase)));
        f.add_field_method_get("phase_left", move |lua, t| Ok(doing(lua, t.0)?.map(|d| d.left)));
        f.add_field_method_get("facing", |lua, t| {
            let way = look(lua, |h| Ok(h.thing(t.0)?.body.look))?;
            let w = lua.create_table()?;
            w.raw_set("x", way.x)?;
            w.raw_set("y", way.y)?;
            Ok(w)
        });
        f.add_field_method_get("rotation", |lua, t| {
            look(lua, |h| {
                let b = &h.thing(t.0)?.body;
                // The bearing exactly (`rig::way`: a quarter turn whole, else
                // from the body's way), kept below 360.
                let degrees = crate::sim::rig::way(b.look, b.facing, 0.0, 0.0)[0].rem_euclid(360.0);
                Ok(if degrees >= 360.0 { 0.0 } else { degrees })
            })
        });
        f.add_field_method_get("state", |lua, t| thing_state(lua, t.0));
        f.add_field_method_get("name", |lua, t| look(lua, |h| Ok(h.here.names.get(&t.0).cloned())));
        f.add_field_method_get("families", |lua, t| {
            let families = look(lua, |h| Ok(h.kinds.get(h.thing(t.0)?.kind).map(|k| k.families.clone()).unwrap_or_default()))?;
            let set = lua.create_table()?;
            for f in families {
                set.raw_set(f, true)?;
            }
            readonly(lua, set, "thing.families")
        });
        f.add_field_method_get("props", |lua, t| {
            let cache: Table = lua.named_registry_value("voxcade.props")?;
            if let Some(p) = cache.raw_get::<Option<Value>>(t.0)? {
                return Ok(p);
            }
            // Its own over its kind's.
            let props = look(lua, |h| {
                let props = lua.create_table()?;
                let kind = h.kinds.get(h.thing(t.0)?.kind).map(|k| &k.props);
                for (k, v) in kind.into_iter().flatten().chain(h.here.props.get(&t.0).into_iter().flat_map(|own| own.iter())) {
                    props.raw_set(k.as_str(), from_toml(lua, v)?)?;
                }
                Ok(props)
            })?;
            let props = readonly(lua, props, "thing.props")?;
            cache.raw_set(t.0, &props)?;
            Ok(props)
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(m: &mut M) {
        m.add_meta_method(MetaMethod::Eq, |_, a, b: AnyUserData| Ok(b.borrow::<ThingRef>().is_ok_and(|b| b.0 == a.0)));
        // A thing's fields are read, never assigned: the body is the
        // physics' (`thing:place`), the game's own data goes in
        // `thing.state`.
        m.add_meta_method(MetaMethod::NewIndex, |_, t, (key, _): (Value, Value)| -> mlua::Result<()> {
            let of = if handle_seat(t.0).is_some() { "player" } else { "thing" };
            Err(mlua::Error::runtime(format!("{of}.{} cannot be set: a thing's fields are only to read (thing:place(x, y, z) moves it, the game's own data goes in {of}.state)", key_shown(&key))))
        });
        // A name a thing does not have is a mistake, not a nil.
        m.add_meta_method(MetaMethod::Index, |_, t, key: Value| -> mlua::Result<Value> {
            let of = if handle_seat(t.0).is_some() { "player" } else { "thing" };
            Err(no_such(of, &key, Some(if of == "player" { "player.state" } else { "thing.state" })))
        });
        m.add_meta_method(MetaMethod::ToString, |lua, t, ()| {
            match handle_seat(t.0) {
                Some(1) => return Ok("player".to_string()),
                Some(seat) => return Ok(format!("player {seat}")),
                None => {}
            }
            let kind = look(lua, |h| Ok(h.host.get(Id::from_raw(t.0)).and_then(|x| h.kind_name(x.kind).map(str::to_string)))).ok().flatten();
            Ok(match kind {
                Some(kind) => format!("thing {} ({kind})", t.0),
                None => format!("thing {}", t.0),
            })
        });
        m.add_method("walk", |lua, t, (GivenValue(dir), speed): (GivenValue, f32)| {
            let wish = to_dir(&dir, "thing:walk")?.normalize_or_zero();
            change(lua, "thing:walk", |h| {
                let (body, walk) = h.moved(t.0, "thing:walk")?;
                *walk = Walk { wish, speed };
                body.face(wish);
                Ok(())
            })
        });
        m.add_method("face", |lua, t, GivenValue(dir): GivenValue| {
            let way = to_dir(&dir, "thing:face")?;
            on_target(lua, t.0, "thing:face", |h, id| h.host.face(id, way))
        });
        m.add_method("jump", |lua, t, height: f32| {
            change(lua, "thing:jump", |h| {
                let gravity = h.host.sim().cfg.physics.gravity;
                let b = h.moved(t.0, "thing:jump")?.0;
                if b.on_ground {
                    b.vel.z = rise_speed(gravity, height);
                    b.on_ground = false;
                }
                Ok(())
            })
        });
        m.add_method("touching", |lua, t, what: Option<String>| {
            let ids = look(lua, |h| {
                h.thing(t.0)?;
                let pick = what.map(|w| h.pick(&w, "thing:touching")).transpose()?;
                let others = h.contacts_of(t.0).into_iter().map(|(a, b)| if a == t.0 { b } else { a });
                Ok(others.filter(|&o| pick.as_ref().is_none_or(|p| h.is(o, p))).collect::<Vec<u32>>())
            })?;
            handles(lua, ids)
        });
        m.add_method("in_block", |lua, t, kind: String| {
            let flag = block_flag(&kind, "thing:in_block")?;
            look(lua, |h| h.in_block(t.0, flag))
        });
        m.add_method("launch", |lua, t, (GivenValue(dir), speed, rise): (GivenValue, f32, Option<f32>)| {
            let way = to_dir(&dir, "thing:launch")?.normalize_or_zero();
            on_target(lua, t.0, "thing:launch", |h, id| {
                let up = rise.map_or(0.0, |r| rise_speed(h.host.sim().cfg.physics.gravity, r));
                h.host.launch(id, way * speed + Vec3::Z * up)
            })
        });
        m.add_method("enable", |lua, t, (behavior, on): (String, bool)| {
            on_target(lua, t.0, "thing:enable", |h, id| h.host.enable(id, &behavior, on))
        });
        m.add_method("bounce", |lua, t, height: f32| {
            on_target(lua, t.0, "thing:bounce", |h, id| {
                let speed = rise_speed(h.host.sim().cfg.physics.gravity, height);
                h.host.bounce(id, speed)
            })
        });
        m.add_method("ahead", |lua, t, distance: f32| {
            let p = look(lua, |h| {
                let b = h.thing(t.0)?.body;
                Ok(b.pos + b.facing * distance + Vec3::Z)
            })?;
            point(lua, p)
        });
        m.add_method("part", |lua, t, name: String| {
            let placed = look(lua, |h| part_placed(lua, h, t.0, &name))?;
            let p = point(lua, placed.middle)?;
            p.raw_set("low", point(lua, placed.low)?)?;
            p.raw_set("high", point(lua, placed.high)?)?;
            p.raw_set("joint", point(lua, placed.joint)?)?;
            Ok(p)
        });
        m.add_method("near", |lua, t, (other, distance): (Value, f32)| {
            let o = thing_id(&other, "thing:near")?;
            look(lua, |h| Ok(h.thing(t.0)?.body.pos.distance(h.thing(o)?.body.pos) < distance))
        });
        m.add_method("place", |lua, t, (GivenValue(first), y, z): (GivenValue, Option<f32>, Option<f32>)| {
            // A place (`level.places.west`: where, and the way it faces), a
            // thing (where it stands) or x, y, z.
            let (x, y, z, facing) = match &first {
                Value::UserData(ud) if ud.is::<ThingRef>() => {
                    let other = ud.borrow::<ThingRef>()?.0;
                    let at = look(lua, |h| Ok(h.thing(other)?.body.pos))?;
                    (at.x, at.y, Some(at.z), None)
                }
                Value::Table(p) => {
                    let at = to_point(lua, &first, "thing:place")?;
                    let facing = p.raw_get::<Option<GivenValue>>("facing")?.map(|f| to_dir(&f.0, "thing:place: facing")).transpose()?;
                    (at.x, at.y, Some(at.z), facing)
                }
                Value::Integer(_) | Value::Number(_) => {
                    let x = match first {
                        Value::Integer(i) => i as f32,
                        Value::Number(n) => n as f32,
                        _ => unreachable!("a number"),
                    };
                    let y = y.ok_or_else(|| mlua::Error::runtime("thing:place: x and y (and z), or a place"))?;
                    (x, y, z, None)
                }
                other => return Err(mlua::Error::runtime(format!("thing:place: x and y (and z), or a place, not a {}", other.type_name()))),
            };
            change(lua, "thing:place", |h| {
                // A player whose figure is not standing yet: where it comes in.
                if let Some(seat) = handle_seat(t.0).filter(|_| h.target(t.0).is_none())
                    && let Some(kind) = h.seat_kind(seat)
                    && h.seats[seat - 1].taken
                {
                    let (half, height) = (h.host.sim().half(), h.kinds[kind].height);
                    let at = match z {
                        Some(z) => Vec3::new(x, y, z),
                        None => crate::sim::stand_on_ground(&h.host.sim().world, Vec3::new(x, y, 0.0), height, half),
                    };
                    let way = facing.map(|f| glam::IVec2::new(f.x.round() as i32, f.y.round() as i32)).filter(|w| *w != glam::IVec2::ZERO);
                    h.seats[seat - 1].coming = Some((at, way));
                    return Ok(());
                }
                let (half, height) = (h.host.sim().half(), h.thing(t.0)?.body.height);
                let at = match z {
                    Some(z) => Vec3::new(x, y, z),
                    None => crate::sim::stand_on_ground(&h.host.sim().world, Vec3::new(x, y, 0.0), height, half),
                };
                // A seat's figure of the ready-made rules: stood there by them.
                if let Some(seat) = handle_seat(t.0).filter(|&n| n > 1)
                    && let Some(figure) = h.host.seat_figure(seat).filter(|&f| h.host.get_mut(f).is_some_and(|m| m.moved.is_none()))
                {
                    h.host.put_figure(figure, at).map_err(|e| mlua::Error::runtime(format!("player:place: {e}")))?;
                    h.here.placed.push(t.0);
                    return Ok(());
                }
                // The player of ready-made rules is stood there by them.
                if t.0 == PLAYER && h.host.player_id().is_none_or(|id| h.host.get_mut(id).is_some_and(|m| m.moved.is_none())) {
                    h.host.put_player(at).map_err(|e| mlua::Error::runtime(format!("player:place: {e}")))?;
                    h.here.placed.push(t.0);
                    return Ok(());
                }
                let body = h.moved(t.0, "thing:place")?.0;
                (body.pos, body.vel) = (at, Vec3::ZERO);
                if let Some(way) = facing {
                    body.face(way);
                }
                // What it touches there it touches without on_touch.
                h.here.placed.push(t.0);
                Ok(())
            })
        });
        // A weapon's cooldown: the ticks left and the whole of it.
        m.add_method("cooldown", |lua, t, name: String| {
            look(lua, |h| {
                let id = match handle_seat(t.0) {
                    Some(1) => h.host.player_id(),
                    Some(seat) => h.host.seat_figure(seat),
                    None => Some(crate::sim::things::Id::from_raw(t.0)),
                };
                let id = id.ok_or_else(|| mlua::Error::runtime("thing:cooldown: the player has no figure here"))?;
                h.host.cooldown(id, &name).map_err(|e| mlua::Error::runtime(format!("thing:cooldown: {e}")))
            })
        });
        m.add_method("attack", |lua, t, (weapon, target): (String, Option<Value>)| {
            let at = match target.filter(|v| !v.is_nil()) {
                Some(v) => {
                    let point = to_point(lua, &v, "thing:attack")?;
                    let id = match &v {
                        Value::UserData(ud) if ud.is::<ThingRef>() => Some(ud.borrow::<ThingRef>()?.0),
                        _ => None,
                    };
                    Some((point, id))
                }
                None => None,
            };
            change(lua, "thing:attack", |h| {
                h.thing(t.0)?;
                let who = h.who(t.0);
                let at = at.map(|(p, id)| (p, id.and_then(|id| h.target(id)).filter(|&id| id != PLAYER).map(Id::from_raw)));
                h.host.attack(who, &weapon, at).map_err(|e| mlua::Error::runtime(format!("thing:attack: {e}")))
            })
        });
        m.add_method("hurt", |lua, t, (damage, by, weapon): (i64, Option<Value>, Option<String>)| {
            if damage < 1 {
                return Err(mlua::Error::runtime("thing:hurt: damage is 1 or more (hit points back: set thing.state.hp)"));
            }
            let by = by.filter(|v| !v.is_nil()).map(|v| thing_id(&v, "thing:hurt: by")).transpose()?;
            change(lua, "thing:hurt", |h| {
                let who = |raw: u32| h.who(raw);
                let (whom, by_handle) = (who(t.0), by);
                let by = by.map(who);
                let kind = h.thing(t.0)?.kind;
                match h.kinds.get(kind) {
                    // The script's own kinds: their hit points, and the hit told.
                    Some(k) if k.scripted => {
                        if !k.has_hp {
                            let name = k.name.clone();
                            return Err(mlua::Error::runtime(format!("thing:hurt: a {name} has no hit points (c.things.{name}.hp)")));
                        }
                        let hp = h.thing_mut(t.0)?.hp;
                        *hp -= damage as i32;
                        if *hp <= 0 {
                            h.here.killers.insert(t.0, (by_handle, weapon.clone()));
                        }
                        h.here.later.push(Event::Hit { who: whom, by, damage: damage as i32, weapon: weapon.clone() });
                    }
                    // The ready-made rules' own, taken by their rules.
                    _ => {
                        h.host.hurt(whom, damage as i32, by, weapon.clone()).map_err(|e| mlua::Error::runtime(format!("thing:hurt: {e}")))?;
                        let told = std::mem::take(&mut h.host.sim_mut().events);
                        h.here.later.extend(told);
                    }
                }
                Ok(())
            })
        });
        m.add_method("take", |lua, t, (item, count): (String, Option<i64>)| {
            let count = count.unwrap_or(1);
            if count < 1 {
                return Err(mlua::Error::runtime("thing:take: how many is 1 or more"));
            }
            let stack = look(lua, |h| {
                let cfg = &h.host.sim().cfg;
                match cfg.items.get(&item) {
                    Some(i) => Ok(i.stack as i64),
                    None => Err(mlua::Error::runtime(format!("thing:take: no item called '{item}' (c.items: {})", cfg.item_names().join(", ")))),
                }
            })?;
            let Value::Table(state) = thing_state(lua, t.0)? else { return Err(mlua::Error::runtime("thing:take: no state")) };
            let inventory = match state.get::<Value>("inventory")? {
                Value::Table(inv) => inv,
                Value::Nil => {
                    let inv = lua.create_table()?;
                    state.set("inventory", &inv)?;
                    inv
                }
                other => return Err(mlua::Error::runtime(format!("thing:take: its state.inventory is a {}, not a table", other.type_name()))),
            };
            let have = inventory.get::<Option<i64>>(item.as_str())?.unwrap_or(0);
            let now = (have + count).min(stack).max(have);
            inventory.set(item.as_str(), now)?;
            let taken = now - have;
            if taken > 0 {
                change(lua, "thing:take", |h| {
                    let who = h.who(t.0);
                    h.here.later.push(Event::Pickup { who, item });
                    Ok(())
                })?;
            }
            Ok(taken)
        });
        m.add_method("remove", |lua, t, ()| {
            if handle_seat(t.0).is_some() {
                return Err(mlua::Error::runtime("player:remove: the player belongs to no level; it goes from level to level (out of play: state.out = true)"));
            }
            change(lua, "thing:remove", |h| {
                let there = h.host.get(Id::from_raw(t.0)).is_some() && !h.here.gone.contains(&t.0);
                if there {
                    h.here.gone.push(t.0);
                }
                Ok(there)
            })
        });
    }
}

/// `what` (`thing:face`) done by the host to what it acts on for thing
/// `t` (a player's figure for a player), its refusal said as `what: why`.
fn on_target(lua: &Lua, t: u32, what: &'static str, act: impl FnOnce(&mut Stage, Id) -> Result<(), String>) -> mlua::Result<()> {
    change(lua, what, |h| {
        let Some(id) = h.target(t) else { return Err(h.no_target(t, &what.replace("thing:", "player:"))) };
        h.thing(t)?;
        act(h, Id::from_raw(id)).map_err(|e| mlua::Error::runtime(format!("{what}: {e}")))
    })
}

/// Where part `name` of thing `id` is (`thing:part`): a level's piece's
/// figure, standing on its pivot's cell (`floor(pos)`, as the picture draws
/// a piece), facing as its body does, the part and its parents posed as
/// its state says (`thing.state.parts`, only their entries read). The
/// same in the tick and in `on_draw`: nothing of the picture's (its
/// `frame:pose`, gliding).
fn part_placed(lua: &Lua, h: &Stage, id: u32, name: &str) -> mlua::Result<crate::sim::rig::Placed> {
    let what = "thing:part";
    let fail = |why: String| mlua::Error::runtime(format!("{what}: {why}"));
    let seen = h.thing(id)?;
    let Some(piece) = h.here.pieces.get(&id) else {
        let kind = h.kind_name(seen.kind).unwrap_or("player");
        return Err(fail(format!("only a level's piece (a [[thing]] of its file with a model) answers where its parts are for now, not a thing of the kind '{kind}'")));
    };
    let Some(file) = &piece.model else { return Err(fail(format!("{} has no model (a light alone)", piece_name(h, id)))) };
    let Some(rig) = h.rigs.get(file) else { return Err(fail(format!("{file} is no figure of parts (its objects named in the file)"))) };
    let Some(i) = rig.index(name) else {
        let names: Vec<&str> = rig.parts.iter().map(|p| p.name.as_str()).collect();
        let near = crate::audio::words::near(name, names.iter().copied()).map_or(String::new(), |n| format!("; did you mean '{n}'?"));
        let listed = if names.len() <= 12 { names.join(", ") } else { format!("{}, … {} in all", names[..8].join(", "), names.len()) };
        return Err(fail(format!("{file} has no part '{name}'{near} (its parts: {listed})")));
    };
    // Only the entries of the part and those it hangs on, read from the
    // state as it is (a pose of hundreds of parts read whole every call
    // would cost the tick).
    let chain = rig.chain(i);
    let mut posed = vec![crate::sim::rig::Posed::default(); chain.len()];
    let state = lua.named_registry_value::<Table>("voxcade.data")?.raw_get::<Option<Table>>(id)?;
    match state.map(|s| s.raw_get::<Value>(PARTS)).transpose()?.unwrap_or(Value::Nil) {
        Value::Nil => {}
        Value::Table(pose) => {
            for (n, &k) in chain.iter().enumerate() {
                let part = &rig.parts[k].name;
                let e = match pose.raw_get::<GivenValue>(part.as_str())?.0 {
                    Value::Nil => continue,
                    // (The mistake's words made only for a mistake.)
                    Value::Table(e) => entry(&e, "", true).or_else(|_| entry(&e, &format!("thing.state.parts of {}, part '{part}'", piece_name(h, id)), true))?,
                    _ => return Err(mlua::Error::runtime(format!("thing.state.parts of {}: a pose is parts by name, each a rotation: {{ leaf = {{ rotation = 90 }} }}", piece_name(h, id)))),
                };
                posed[n] = crate::sim::rig::Posed { turn: e.turn.unwrap_or_default(), offset: Vec3::from(e.offset.unwrap_or_default()) };
            }
        }
        // A pose the figure keeps by name: its entries of the chain.
        Value::String(s) => {
            let pose = s.to_str()?;
            let Some(named) = rig.poses.iter().find(|p| p.name == *pose) else {
                return Err(mlua::Error::runtime(format!("thing.state.parts of {}: {file} keeps no pose called \"{}\" ({})", piece_name(h, id), &*pose, super::pose::named_poses(&rig.poses))));
            };
            for e in &named.parts {
                if let Some(n) = chain.iter().position(|&k| rig.parts[k].name == e.part) {
                    posed[n] = crate::sim::rig::Posed { turn: e.turn.unwrap_or_default(), offset: Vec3::from(e.offset.unwrap_or_default()) };
                }
            }
        }
        other => return Err(mlua::Error::runtime(format!("thing.state.parts of {}: a pose is parts by name, or the name of a pose its figure keeps, not a {}", piece_name(h, id), other.type_name()))),
    }
    let way = crate::sim::rig::way(seen.body.look, seen.body.facing, piece.pitch, piece.roll);
    let at = seen.body.pos.floor().as_ivec3();
    Ok(rig.place(i, at, way, |k| chain.iter().position(|&c| c == k).map_or(crate::sim::rig::Posed::default(), |n| posed[n])))
}

/// How fast a body leaves the ground to rise `height` voxels against
/// `gravity`.
fn rise_speed(gravity: f32, height: f32) -> f32 {
    (2.0 * gravity * height.max(0.0)).sqrt()
}
