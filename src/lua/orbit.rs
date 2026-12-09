//! The camera the player turns round the point it looks at
//! (`c.camera.orbit`): the ground taken hold of with the pointer staying
//! under it, the keys and a stick, nearer and farther. How it is turned is
//! `world.state.camera` (`{ yaw, pitch, zoom }`), so it is hashed, saved,
//! kept by snapshots and replayed with the run; the simulation's copy
//! (`Sim::orbit`) is what the ready-made rules' controls and the picture
//! read.

use super::*;
use crate::sim::{Grip, Orbiting, Turned};

/// Degrees the view tips for a UI voxel the pointer moves up or down while
/// it holds the ground.
const TIP: f32 = 0.6;
/// Degrees the pointer must go round before the view turns:
/// the place it meets comes in sixteenths of a voxel, and a still pointer
/// so holds the view still.
const STILL: f32 = 0.2;
/// The most degrees the pointer turns the camera in a tick (1200 a second):
/// a reading gone astray is no leap.
const MOST_STEP: f32 = 20.0;
/// Voxels round the point looked at too near it to take hold of (its
/// bearing would swing with a voxel).
const GRIP: f32 = 12.0;
/// Degrees the script may turn the camera in a tick and have the picture
/// glide; more is a cut (`orbit_settle`).
const CUT: f32 = 30.0;
/// How much of the newest step the ground's speed round takes while it is
/// held (the rest the speed before): a pointer stopped before it lets go
/// leaves little spin, a flick much.
const FLING: f32 = 0.5;
/// What a tick leaves of the spin after the ground is let go of: it slows
/// as a turntable does, a flick of 5 degrees a tick going on some 80 more.
const FRICTION: f32 = 0.94;
/// Degrees a tick below which the spin stops.
const SPIN_STOPS: f32 = 0.02;
/// How much nearer a step of zooming in comes (and farther, out).
const ZOOM_STEP: f32 = 1.0 / 0.88;

impl<K: Kit> LuaGame<K> {
    /// The camera as `world.state.camera` says, within the game's ranges,
    /// what it leaves out as the game's camera has it: None in a game
    /// whose camera the player does not turn.
    fn turned_now(&self) -> Option<Turned> {
        let sim = self.stage.host.sim();
        let (cam, orbit) = (&sim.cfg.camera, sim.cfg.camera.orbit.as_ref()?);
        let mut t = Turned { yaw: sim.world.yaw.unwrap_or(cam.yaw), pitch: cam.pitch, zoom: 1.0 };
        let said = self.registry("voxcade.state").ok().and_then(|s| s.raw_get::<mlua::Value>("camera").ok());
        if let Some(mlua::Value::Table(c)) = said {
            let number = |key: &str| match c.raw_get::<mlua::Value>(key) {
                Ok(mlua::Value::Integer(n)) => Some(n as f32),
                Ok(mlua::Value::Number(n)) if n.is_finite() => Some(n as f32),
                _ => None,
            };
            t.yaw = number("yaw").unwrap_or(t.yaw);
            t.pitch = number("pitch").unwrap_or(t.pitch);
            t.zoom = number("zoom").unwrap_or(t.zoom);
        }
        Some(within(t, orbit, cam.pitch))
    }

    /// Writes `t` into `world.state.camera` where it says otherwise (or
    /// nothing yet).
    fn write_turned(&self, t: Turned) -> Result<()> {
        let state = self.registry("voxcade.state")?;
        let camera = match state.raw_get::<mlua::Value>("camera")? {
            mlua::Value::Table(c) => c,
            _ => {
                let c = self.sandbox.lua.create_table()?;
                state.raw_set("camera", &c)?;
                c
            }
        };
        for (key, v) in [("yaw", t.yaw), ("pitch", t.pitch), ("zoom", t.zoom)] {
            let v = f64::from(v);
            if camera.raw_get::<Option<f64>>(key).ok().flatten() != Some(v) {
                // A whole number as one, as a script would write it.
                if v.fract() == 0.0 && v.abs() < 1e9 {
                    camera.raw_set(key, v as i64)?;
                } else {
                    camera.raw_set(key, v)?;
                }
            }
        }
        Ok(())
    }

    /// As a level begins: `world.state.camera` says how the camera is
    /// turned (the game's camera at first), a level's own `[camera] yaw`
    /// turning it so, before `on_level_start` (which may turn it otherwise).
    pub(super) fn orbit_enter(&mut self) -> Result<()> {
        let Some(mut t) = self.turned_now() else { return Ok(()) };
        // A new level is no glide from the last one's view, and no hold.
        let sim = self.stage.host.sim_mut();
        (sim.orbit, sim.grip, sim.spin) = (None, None, 0.0);
        if let Some(yaw) = self.stage.host.sim().world.yaw {
            t.yaw = yaw;
        }
        self.write_turned(t)?;
        self.orbit_settle();
        Ok(())
    }

    /// The simulation takes the camera as `world.state.camera` has it now
    /// (after `on_tick` and `on_level_start`, which may have turned it),
    /// the picture gliding there from where it was a tick ago.
    pub(super) fn orbit_settle(&mut self) {
        let Some(now) = self.turned_now() else { return };
        let sim = self.stage.host.sim_mut();
        // A turn the script makes of more than `CUT` degrees in a tick is a
        // cut, not a swing across the screen in a picture or two.
        let cut = sim.orbit.is_some_and(|o| ((now.yaw - o.now.yaw + 180.0).rem_euclid(360.0) - 180.0).abs() > CUT);
        let before = sim.orbit.filter(|_| !cut).map_or(now, |o| o.before);
        sim.orbit = Some(Orbiting { now, before });
    }

    /// A tick's turning, before the ready-made rules move anything (they
    /// walk by the camera's way): every seat's keys and stick, and the
    /// ground the first seat holding `grab` holds with its pointer.
    pub(super) fn orbit_turn(&mut self, input: &Input) -> Result<()> {
        let Some(orbit) = self.stage.host.sim().cfg.camera.orbit.clone() else { return Ok(()) };
        let Some(mut t) = self.turned_now() else { return Ok(()) };
        let was = self.stage.host.sim().orbit.map_or(t, |o| o.now);
        let action = |name: &Option<String>| name.as_deref().and_then(|n| self.actions.iter().position(|a| *a == n));
        let (grab, left, right) = (action(&orbit.grab), action(&orbit.left), action(&orbit.right));
        let (zoom_in, zoom_out) = (action(&orbit.zoom_in), action(&orbit.zoom_out));
        let step = orbit.speed * crate::sim::DT;
        // Every seat in play: its keys now, how long each was held before
        // this tick, and what the pointer showed it.
        let mut seats = vec![(input.clone(), self.held_for, 1)];
        for (i, s) in self.stage.seats.iter().enumerate().skip(1) {
            if let Some(next) = &s.next {
                seats.push((next.clone(), s.held_for, i + 1));
            }
        }
        let held = |i: &Input, a: Option<usize>| a.is_some_and(|a| i.held(a));
        let mut gripped = None;
        let mut steered = false;
        for (i, held_for, seat) in &seats {
            if held(i, left) {
                t.yaw -= step;
                steered = true;
            }
            if held(i, right) {
                t.yaw += step;
                steered = true;
            }
            // A stick of a player on a pad (the mouse aims too: not while
            // a pointer is there).
            if let Some(stick) = orbit.stick.filter(|_| i.pointer.is_none()) {
                let [x, y] = match stick {
                    crate::config::Stick::Left => i.moves,
                    crate::config::Stick::Right => i.aim,
                };
                t.yaw += f32::from(x) / 127.0 * step;
                steered |= x != 0;
                t.pitch += f32::from(y) / 127.0 * step;
            }
            // A step nearer or farther a press, and on as the key is held.
            let pressed = |a: Option<usize>| a.is_some_and(|a| i.held(a) && world::repeats(held_for[4 + a].saturating_add(1)));
            if pressed(zoom_in) {
                t.zoom *= ZOOM_STEP;
            }
            if pressed(zoom_out) {
                t.zoom /= ZOOM_STEP;
            }
            if gripped.is_none() && held(i, grab) {
                let picture = self.stage.gate(*seat).picture;
                gripped = Some(picture.and_then(|p| i.pointer.as_ref()?.checked(p)));
            }
        }
        // The ground held goes round with the pointer: the camera turns by
        // the angle the pointer went round the point it looks at since the
        // tick before, measured on the screen (the ground's bearing and the
        // yaw of the picture that answered, however late it came); a step
        // at most `MOST_STEP`, and none from a reading too near that point
        // or off the level (it begins anew after it).
        let grip = match gripped {
            Some(Some(p)) => {
                let centre = self.stage.host.sim().cam_target;
                let seen = p.seen_yaw.map_or(t.yaw, |y| f32::from(y) / 100.0);
                let round = p.level.as_ref().and_then(|m| m.at).and_then(|(at, _)| {
                    let (x, y) = (at[0] as f32 / 16.0 - centre.x, at[1] as f32 / 16.0 - centre.y);
                    (x * x + y * y >= GRIP * GRIP).then(|| crate::sim::math::atan2(y, x).to_degrees() + seen)
                });
                match self.stage.host.sim().grip {
                    Some(g) => {
                        let mut kept = round;
                        let mut turned = 0.0;
                        if let (Some(before), Some(now)) = (g.round, round) {
                            let went = (now - before + 180.0).rem_euclid(360.0) - 180.0;
                            if went.abs() > STILL {
                                turned = went.clamp(-MOST_STEP, MOST_STEP);
                                t.yaw += turned;
                            } else {
                                // a still pointer turns nothing, a slow one adds up
                                kept = Some(before);
                            }
                        }
                        if orbit.pitch.is_some() {
                            t.pitch += (p.y - g.y) as f32 * TIP;
                        }
                        let speed = g.speed + (turned - g.speed) * FLING;
                        Some(Grip { round: kept, y: p.y, speed })
                    }
                    // Taking hold catches a spin.
                    None => Some(Grip { round, y: p.y, speed: 0.0 }),
                }
            }
            // Held off the picture: the hold kept, nothing turned.
            Some(None) => self.stage.host.sim().grip,
            None => None,
        };
        // Let go of while it went round, the ground turns on, slowing down;
        // taken hold of again or turned by a key or a stick, it stops.
        let sim = self.stage.host.sim();
        let mut spin = match (sim.grip, grip) {
            (Some(g), None) => g.speed,
            (_, Some(_)) => 0.0,
            (None, None) => sim.spin,
        };
        if steered || spin.abs() < SPIN_STOPS {
            spin = 0.0;
        }
        if grip.is_none() && spin != 0.0 {
            t.yaw += spin;
            spin *= FRICTION;
        }
        let t = within(t, &orbit, self.stage.host.sim().cfg.camera.pitch);
        self.write_turned(t)?;
        let sim = self.stage.host.sim_mut();
        sim.grip = grip;
        sim.spin = spin;
        sim.orbit = Some(Orbiting { now: t, before: was });
        Ok(())
    }
}

/// `t` within the game's ranges: its yaw from 0 up to 360, its pitch and
/// zoom as `c.camera.orbit` lets them (the game's own where it gives none).
fn within(t: Turned, orbit: &crate::config::Orbit, pitch: f32) -> Turned {
    let [low, high] = orbit.pitch.unwrap_or([pitch; 2]);
    let [near, far] = orbit.zoom.map_or([1.0; 2], |[a, b]| [a.min(b), a.max(b)]);
    Turned { yaw: t.yaw.rem_euclid(360.0), pitch: t.pitch.clamp(low.min(high), low.max(high)), zoom: t.zoom.clamp(near, far) }
}
