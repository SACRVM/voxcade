//! The RPG kit as a Lua game's kit (`c.kit = "rpg"`): its behaviors run
//! by themselves, the script sees its things, their hit points, armor,
//! weapons and what each is doing (`thing.phase`), and may attack with
//! them; kinds without a behavior are the script's own, moved after its
//! `on_tick`.

use std::collections::BTreeMap;

use glam::Vec3;

use super::kinds::{self, KindRules};
use super::{Brain, Rpg};
use crate::game::Outcome;
use crate::input::Input;
use crate::lua::host::{Doing, Host, Kept, Kit, Seen, Touched, move_things};
use crate::sim::things::Id;
use crate::sim::{Sim, Who, stand_on_ground};

impl Rpg {
    /// The hero of a handle the script holds: seat 1's for the player's.
    fn handle(&self, id: Id) -> Id {
        if id.raw() == crate::lua::host::PLAYER { self.hero.unwrap_or(id) } else { id }
    }

    /// What a hero's player chose for each action (`p.state.attacks`).
    fn own_attacks(&self, id: Id) -> Option<Kept> {
        match &self.things.get(id)?.brain {
            Brain::Hero(h) if !h.attacks.is_empty() => Some(Kept::Names(h.attacks.clone())),
            _ => None,
        }
    }

    fn set_own_attacks(&mut self, id: Id, value: Kept) -> Result<(), String> {
        let attacks = match value {
            Kept::Names(map) => map,
            Kept::Bool(false) => BTreeMap::new(),
            _ => return Err("the weapon of each action by its name, { attack = \"axe\" }, or nil for its kind's".into()),
        };
        let attacking: Vec<&str> = self.rules.actions.clone();
        for (action, weapon) in &attacks {
            if !attacking.contains(&action.as_str()) {
                return Err(format!("{action} is no action of the game's ({})", attacking.join(", ")));
            }
            if self.rules.weapon(weapon).is_none() {
                return Err(format!("{action} = \"{weapon}\": there is no c.weapons.{weapon} ({})", self.rules.weapon_names.join(", ")));
            }
        }
        let Some(Brain::Hero(h)) = self.things.get_mut(id).map(|t| &mut t.brain) else { return Err("its figure is no hero".into()) };
        h.attacks = attacks;
        Ok(())
    }

    /// A thing's own armor or weapon (`thing.state.armor`, `.weapon`).
    fn own_value(&self, id: Id, key: &str) -> Option<Kept> {
        let t = self.things.get(id)?;
        match (key, &t.brain) {
            ("armor", b) => {
                let f = b.fight()?;
                Some(Kept::Number(f.armor.or(self.rules.kinds[t.kind].fights.as_ref().map(|f| f.armor)).unwrap_or(0) as i64))
            }
            ("max_hp", b) => b.fight().map(|f| Kept::Number(f.own().max_hp.unwrap_or_else(|| self.kind_max_hp(t.kind)) as i64)),
            (scale, b) if super::SCALES.iter().any(|(k, _)| *k == scale) => {
                let o = b.fight()?.own();
                Some(Kept::Number(match scale {
                    "damage_scale" => o.damage,
                    "attack_speed_scale" => o.attack_speed,
                    _ => o.move_speed,
                } as i64))
            }
            ("weapon", Brain::Fighter(f)) => f.weapon.map(|w| Kept::Text(self.rules.weapon_names[w].clone())),
            ("attacks", Brain::Hero(_)) => self.own_attacks(id),
            ("pose", _) => t.pose.as_ref().map(|(p, _)| Kept::Text(p.clone())),
            _ => None,
        }
    }

    /// Most hit points of a thing of kind `kind` unless it says: its kind's
    /// `hp`, a hero's the run's (`c.state.player.hp`) where its kind has none.
    fn kind_max_hp(&self, kind: usize) -> i32 {
        let hp = self.rules.kinds[kind].hp;
        if hp > 0 { hp } else { self.sim.cfg.state.player_number("hp").unwrap_or(0) as i32 }
    }

    /// The most hit points thing `id` may have (`thing.state.max_hp`).
    pub(super) fn max_hp_of(&self, id: Id) -> Option<i32> {
        let t = self.things.get(id)?;
        let f = t.brain.fight()?;
        Some(f.own().max_hp.unwrap_or_else(|| self.kind_max_hp(t.kind)))
    }

    fn set_own_value(&mut self, id: Id, key: &str, value: Kept) -> Result<(), String> {
        if let Some((_, range)) = super::SCALES.iter().find(|(k, _)| *k == key) {
            let n = match value {
                Kept::Number(n) if range.contains(&n) => n as u32,
                Kept::Bool(false) => 100,
                Kept::Number(n) => return Err(format!("whole percent, {} to {} (100 as its kind's), not {n}", range.start(), range.end())),
                _ => return Err(format!("whole percent, {} to {} (100 as its kind's), or nil", range.start(), range.end())),
            };
            let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) else { return Err("it fights by no rules of the kit".into()) };
            let mut own = f.own();
            match key {
                "damage_scale" => own.damage = n,
                "attack_speed_scale" => own.attack_speed = n,
                _ => own.move_speed = n,
            }
            f.own = (own != super::Own::default()).then(|| Box::new(own));
            return Ok(());
        }
        if key == "max_hp" {
            let max = match value {
                Kept::Number(n) if (1..=1_000_000).contains(&n) => Some(n as i32),
                Kept::Bool(false) => None,
                Kept::Number(n) => return Err(format!("the most hit points it may have, 1 or more, not {n}")),
                _ => return Err("the most hit points it may have, a whole number, or nil for its kind's hp".into()),
            };
            let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) else { return Err("it fights by no rules of the kit".into()) };
            let mut own = f.own();
            own.max_hp = max;
            f.own = (own != super::Own::default()).then(|| Box::new(own));
            // Never above it.
            let most = self.max_hp_of(id).unwrap_or(i32::MAX);
            if self.hero == Some(id) {
                self.status.hp = self.status.hp.min(most.max(0) as u32);
            } else if let Some(t) = self.things.get_mut(id) {
                t.hp = t.hp.min(most);
            }
            return Ok(());
        }
        match key {
            "attacks" => return self.set_own_attacks(id, value),
            "armor" => {
                let armor = match value {
                    Kept::Number(n) if (0..=90).contains(&n) => Some(n as i32),
                    Kept::Bool(false) => None,
                    Kept::Number(n) => return Err(format!("percent of a hit taken off, 0 to 90, not {n}")),
                    _ => return Err("percent of a hit taken off, 0 to 90, or nil for its kind's".into()),
                };
                let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) else { return Err("it fights by no rules of the kit".into()) };
                f.armor = armor;
                return Ok(());
            }
            "weapon" => {
                let weapon = match value {
                    Kept::Text(name) => Some(self.rules.weapon(&name).ok_or_else(|| format!("there is no c.weapons.{name} ({})", self.rules.weapon_names.join(", ")))?),
                    Kept::Bool(false) => None,
                    _ => return Err("the name of a weapon of c.weapons, or nil for its kind's".into()),
                };
                let Some(Brain::Fighter(f)) = self.things.get_mut(id).map(|t| &mut t.brain) else { return Err("only a fighter's weapon is kept".into()) };
                f.weapon = weapon;
                return Ok(());
            }
            _ => {}
        }
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        let k = &self.rules.kinds[t.kind];
        match (key, value) {
            ("pose", Kept::Text(name)) => {
                if !k.frames.contains_key(&name) {
                    let names: Vec<&str> = k.frames.keys().map(String::as_str).collect();
                    return Err(format!("a {} has no frames called '{name}' (c.things.{}.frames: {})", k.name, k.name, names.join(", ")));
                }
                if t.pose.as_ref().is_none_or(|(p, _)| *p != name) {
                    t.pose = Some((name, self.sim.tick));
                }
                Ok(())
            }
            ("pose", Kept::Bool(false)) => {
                t.pose = None;
                Ok(())
            }
            ("pose", _) => Err("a pose is the name of a set of its frames, or nil for its rules' own".into()),
            _ => Err(format!("{key} is not kept by its rules")),
        }
    }

    /// The keys a thing of the kit keeps in its state besides `hp`.
    fn keys_of(&self, id: Id) -> &'static [&'static str] {
        match self.things.get(id).map(|t| &t.brain) {
            Some(Brain::Hero(_)) => &["pose", "armor", "attacks", "invulnerable", "max_hp", "damage_scale", "attack_speed_scale", "move_speed_scale"],
            Some(Brain::Fighter(_)) => &["pose", "armor", "weapon", "max_hp", "damage_scale", "attack_speed_scale", "move_speed_scale"],
            Some(Brain::Script(_)) | None => &[],
            Some(_) => &["pose"],
        }
    }
}

impl Host for Rpg {
    fn sim(&self) -> &Sim {
        &self.sim
    }

    fn sim_mut(&mut self) -> &mut Sim {
        &mut self.sim
    }

    fn ids(&self) -> Vec<Id> {
        self.things.iter().map(|t| t.id).collect()
    }

    fn get(&self, id: Id) -> Option<Seen<'_>> {
        self.things.get(id).map(|t| {
            let k = &self.rules.kinds[t.kind];
            Seen { kind: t.kind, body: &t.body, hp: t.hp, flash: t.flash, half: k.width * 0.5, reach: k.reach }
        })
    }

    fn get_mut(&mut self, id: Id) -> Option<Touched<'_>> {
        self.things.get_mut(id).map(|t| {
            let moved = match (&mut t.off, &mut t.brain) {
                (Some(walk), _) | (None, Brain::Script(walk)) => Some((&mut t.body, walk)),
                _ => None,
            };
            Touched { hp: &mut t.hp, moved }
        })
    }

    fn shove(&mut self, id: Id, by: Vec3) -> bool {
        let Some(t) = self.things.get_mut(id) else { return false };
        (t.body.pos, t.body.prev) = (t.body.pos + by, t.body.prev + by);
        true
    }

    fn spawn(&mut self, kind: usize, x: f32, y: f32, z: Option<f32>) -> Result<Id, String> {
        let k = &self.rules.kinds[kind];
        if let KindRules::Script = k.rules {
            let at = match z {
                Some(z) => Vec3::new(x, y, z),
                None => stand_on_ground(&self.sim.world, Vec3::new(x, y, 0.0), k.height, k.width * 0.5),
            };
            if z.is_none() {
                self.sim.lifted_out(&k.name, Vec3::new(x, y, 0.0), at);
            }
            return Ok(self.things.spawn(kind, self.sim.body_facing(at, k.height, k.facing), k.hp, Brain::Script(Default::default())));
        }
        if let KindRules::Projectile = k.rules {
            return Err(format!("a {} is fired by a weapon (thing:attack), not set down", k.name));
        }
        let z = z.unwrap_or_else(|| self.sim.world.column_top(x.floor() as i32, y.floor() as i32) as f32);
        Ok(self.place(kind, Vec3::new(x, y, z)))
    }

    fn remove(&mut self, id: Id) -> bool {
        if self.hero == Some(id) {
            self.hero = None;
        }
        for h in self.seat_heroes.iter_mut().filter(|h| **h == Some(id)) {
            *h = None;
        }
        self.things.remove(id).is_some()
    }

    fn score(&self) -> u32 {
        self.status.score
    }

    fn set_score(&mut self, score: u32) {
        self.status.score = score;
    }

    fn player_keys(&self) -> &'static [&'static str] {
        &["score", "hp", "invulnerable", "pose", "armor", "attacks", "max_hp", "damage_scale", "attack_speed_scale", "move_speed_scale"]
    }

    fn player_kept(&self, key: &str) -> Option<Kept> {
        self.hero.and_then(|id| self.own_value(id, key))
    }

    fn set_player_kept(&mut self, key: &str, value: Kept) -> Result<(), String> {
        match self.hero {
            Some(id) => self.set_own_value(id, key, value),
            None => Err("there is no hero in this level".into()),
        }
    }

    fn player_number(&self, key: &str) -> Option<i64> {
        let fight = || self.hero.and_then(|id| self.things.get(id)).and_then(|t| t.brain.fight());
        match key {
            "score" => Some(self.status.score as i64),
            "hp" => Some(self.status.hp as i64),
            "invulnerable" => fight().map(|f| f.hurt as i64),
            _ => None,
        }
    }

    fn set_player_number(&mut self, key: &str, value: i64) -> bool {
        match key {
            "score" => self.status.score = value.max(0) as u32,
            "hp" => {
                let most = self.hero.and_then(|id| self.max_hp_of(id)).unwrap_or(i32::MAX).max(0) as i64;
                self.status.hp = value.clamp(0, most) as u32;
            }
            "invulnerable" => {
                if let Some(f) = self.hero.and_then(|id| self.things.get_mut(id)).and_then(|t| t.brain.fight_mut()) {
                    f.hurt = value.clamp(0, u32::MAX as i64) as u32;
                }
            }
            _ => return false,
        }
        true
    }

    fn end(&mut self, outcome: Outcome) {
        self.status.outcome = Some(outcome);
    }

    fn follow(&mut self, id: Id) -> Result<(), String> {
        self.watch = if self.seat_of(id).is_some() { crate::sim::Watch::Player } else { crate::sim::Watch::Thing(id) };
        Ok(())
    }

    fn look_at(&mut self, x: f32, y: f32) -> Result<(), String> {
        self.watch = crate::sim::Watch::Still;
        (self.sim.cam_target.x, self.sim.cam_target.y) = (x, y);
        Ok(())
    }

    fn player_id(&self) -> Option<Id> {
        self.hero
    }

    fn seat_figure(&self, seat: usize) -> Option<Id> {
        seat.checked_sub(2).and_then(|i| self.seat_heroes.get(i).copied().flatten())
    }

    fn put_seat(&mut self, seat: usize, figure: Option<(usize, Vec3, Option<glam::IVec2>, i32)>) -> Result<Option<Id>, String> {
        if seat == 1 {
            if let Some(old) = self.hero.take() {
                self.things.remove(old);
            }
            let Some((kind, at, facing, _)) = figure else { return Ok(None) };
            let id = self.place(kind, at);
            if let (Some(t), Some(way)) = (self.things.get_mut(id), facing) {
                t.body.face(Vec3::new(way.x as f32, way.y as f32, 0.0));
            }
            return Ok(Some(id));
        }
        let Some(i) = seat.checked_sub(2).filter(|&i| i < self.seat_heroes.len()) else { return Err(format!("no seat {seat}")) };
        if let Some(old) = self.seat_heroes[i].take() {
            self.things.remove(old);
        }
        let Some((kind, at, facing, hp)) = figure else { return Ok(None) };
        if !matches!(self.rules.kinds.get(kind).map(|k| &k.rules), Some(KindRules::Hero(_))) {
            return Err(format!("a {} is no hero (its behavior is not \"hero\")", self.rules.kinds.get(kind).map_or("?", |k| k.name.as_str())));
        }
        self.seating = true;
        let id = self.place(kind, at);
        self.seating = false;
        if let Some(t) = self.things.get_mut(id) {
            t.hp = hp;
            if let Some(way) = facing {
                t.body.face(Vec3::new(way.x as f32, way.y as f32, 0.0));
            }
        }
        self.seat_heroes[i] = Some(id);
        Ok(Some(id))
    }

    fn put_figure(&mut self, id: Id, at: Vec3) -> Result<(), String> {
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        (t.body.pos, t.body.prev, t.body.vel) = (at, at, Vec3::ZERO);
        if let Some(f) = t.brain.fight_mut() {
            *f = super::Fight { hurt: f.hurt, armor: f.armor, way: f.way, own: f.own.take(), ..super::Fight::default() };
        }
        Ok(())
    }

    fn hero_kind(&self) -> Option<usize> {
        Rpg::hero_kind(self)
    }

    fn follows_players(&self) -> bool {
        matches!(self.watch, crate::sim::Watch::Player)
    }

    fn hold_back(&mut self, id: Id, at: Vec3) {
        if let Some(t) = self.things.get_mut(id) {
            for axis in 0..2 {
                if at[axis] != t.body.pos[axis] {
                    t.body.vel[axis] = 0.0;
                }
            }
            t.body.pos = at;
        }
    }

    fn figure_number(&self, id: Id, key: &str) -> Option<i64> {
        let t = self.things.get(id)?;
        match key {
            "invulnerable" => t.brain.fight().map(|f| f.hurt as i64),
            _ => None,
        }
    }

    fn set_figure_number(&mut self, id: Id, key: &str, value: i64) -> bool {
        match (self.things.get_mut(id).and_then(|t| t.brain.fight_mut()), key) {
            (Some(f), "invulnerable") => {
                f.hurt = value.clamp(0, u32::MAX as i64) as u32;
                true
            }
            _ => false,
        }
    }

    /// A seat's player's armor and own weapons, as seat 1's.
    fn seat_kept(&self, seat: usize, key: &str) -> Option<Kept> {
        let id = if seat == 1 { self.hero } else { self.seat_figure(seat) }?;
        self.own_value(id, key)
    }

    fn set_seat_kept(&mut self, seat: usize, key: &str, value: Kept) -> Result<(), String> {
        let id = if seat == 1 { self.hero } else { self.seat_figure(seat) };
        match id {
            Some(id) => self.set_own_value(id, key, value),
            None => Err("the player has no figure here".into()),
        }
    }

    /// The script hurts one of the kit's (`thing:hurt`): as a hit without
    /// a weapon's knockback, armor not counted (your code decides).
    fn hurt(&mut self, who: Who, damage: i32, by: Option<Who>, weapon: Option<String>) -> Result<(), String> {
        let id = match who {
            Who::Player => self.hero.ok_or("the level has no hero")?,
            Who::Thing(id) => id,
        };
        let Some(t) = self.things.get(id) else { return Err("it is gone".into()) };
        if !self.takes_hits(id) {
            return Err(format!("a {} takes no hits (it has no hp)", self.rules.kinds[t.kind].name));
        }
        let by = by.and_then(|b| match b {
            Who::Player => self.hero,
            Who::Thing(t) => Some(t),
        });
        let from = by.and_then(|b| self.things.get(b)).map_or(t.body.pos - t.body.facing, |b| b.body.pos);
        // (Armor is the kit's simple case: the script's own hit is whole.)
        let armor = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()).map(|f| f.armor.replace(0));
        self.hit_by(id, damage, [0.0, 0.0], 0, weapon, by, from);
        if let Some(was) = armor
            && let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut())
        {
            f.armor = was;
        }
        Ok(())
    }

    fn put_player(&mut self, at: Vec3) -> Result<(), String> {
        let Some(id) = self.hero else { return Err("the level has no hero".into()) };
        self.put_figure(id, at)?;
        self.look_at_heroes();
        Ok(())
    }

    fn launch(&mut self, id: Id, vel: Vec3) -> Result<(), String> {
        let id = self.handle(id);
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        if matches!(t.brain, Brain::Projectile(_)) {
            return Err("what flies goes its weapon's way".into());
        }
        t.body.vel = vel;
        t.body.on_ground &= vel.z <= 0.0;
        if let Some(walk) = &mut t.off {
            *walk = Default::default();
        }
        Ok(())
    }

    fn enable(&mut self, id: Id, behavior: &str, on: bool) -> Result<(), String> {
        let id = self.handle(id);
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        let k = &self.rules.kinds[t.kind];
        let has = kinds::behavior_name(&k.rules);
        if has.is_empty() {
            return Err(format!("a {} has no ready-made behavior: your script moves it", k.name));
        }
        if has != behavior {
            return Err(format!("a {}'s behavior is \"{has}\", not \"{behavior}\"", k.name));
        }
        match (on, t.off.is_some()) {
            (false, false) => t.off = Some(Default::default()),
            (true, true) => t.off = None,
            _ => {}
        }
        Ok(())
    }

    /// Turns a thing (`thing:face`): a hero or fighter turns there (and on
    /// as its rules turn it), the script's things and those whose rules
    /// are off at once.
    fn face(&mut self, id: Id, way: Vec3) -> Result<(), String> {
        let id = self.handle(id);
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        if let Some(f) = t.brain.fight_mut() {
            f.way = way;
        }
        t.body.face(way);
        Ok(())
    }

    /// The game's code attacks with a hero or fighter (`thing:attack`): the
    /// weapon's phases as its own, at the tick's end; ignored while it is
    /// busy (`thing.phase` says).
    fn attack(&mut self, who: Who, weapon: &str, at: Option<(Vec3, Option<Id>)>) -> Result<(), String> {
        let Some(w) = self.rules.weapon(weapon) else {
            return Err(format!("no weapon called '{weapon}' (c.weapons: {})", self.rules.weapon_names.join(", ")));
        };
        let id = match who {
            Who::Player => self.hero.ok_or("the level has no hero")?,
            Who::Thing(id) => id,
        };
        let Some(t) = self.things.get_mut(id) else { return Err("it is gone".into()) };
        let name = self.rules.kinds[t.kind].name.clone();
        let Some(f) = t.brain.fight_mut() else { return Err(format!("a {name} attacks by no rules of the kit (a hero or a fighter does; switched off, it still may)")) };
        f.asked = Some((w, at.map(|(p, _)| p)));
        Ok(())
    }

    fn start_attacks(&mut self) {
        let asked: Vec<(Id, usize, Option<Vec3>)> = self.things.iter().filter_map(|t| t.brain.fight().and_then(|f| f.asked).map(|(w, at)| (t.id, w, at))).collect();
        for (id, w, at) in asked {
            let busy = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()).map(|f| {
                f.asked = None;
                f.act.is_some() || f.dodge > 0 || f.stagger > 0
            });
            if busy == Some(false) {
                self.begin(id, w, None, at);
            }
        }
    }

    fn doing(&self, id: Id) -> Option<Doing> {
        let (weapon, phase, left) = super::doing(self, self.handle(id))?;
        Some(Doing { weapon, phase, left })
    }

    fn max_hp(&self, id: Id) -> Option<i32> {
        self.max_hp_of(self.handle(id))
    }

    fn cooldown(&self, id: Id, name: &str) -> Result<(u32, u32), String> {
        let id = self.handle(id);
        let t = self.things.get(id).ok_or("it is gone")?;
        let f = t.brain.fight().ok_or("it fights by no rules of the kit")?;
        // An action of a hero's names its weapon; else a weapon by name.
        let by_action = match (&t.brain, &self.rules.kinds[t.kind].rules) {
            (Brain::Hero(h), KindRules::Hero(r)) => self.rules.action(name).and_then(|a| self.weapon_for(h, r, a)),
            _ => None,
        };
        let weapon = by_action.or_else(|| self.rules.weapon(name)).ok_or_else(|| {
            let actions: Vec<&str> = match &self.rules.kinds[t.kind].rules {
                KindRules::Hero(r) => r.attacks.keys().map(String::as_str).collect(),
                _ => Vec::new(),
            };
            let what = if actions.is_empty() { String::new() } else { format!("its actions {}; ", actions.join(", ")) };
            format!("no action or weapon called '{name}' ({what}the weapons {})", self.rules.weapon_names.join(", "))
        })?;
        Ok(match f.cools.iter().find(|c| c.weapon == weapon) {
            Some(c) => (c.left, c.whole),
            None => (0, self.rules.weapons[weapon].rules.cooldown),
        })
    }

    /// The ammo seat 1's weapons spend, by item.
    fn stock(&self) -> Vec<(String, u32)> {
        self.seat_stock(1)
    }

    fn set_stock(&mut self, item: &str, count: u32) {
        self.set_seat_stock(1, item, count);
    }

    fn seat_stock(&self, seat: usize) -> Vec<(String, u32)> {
        let spent: Vec<&String> = self.rules.weapon_names.iter().zip(&self.rules.weapons).filter(|(_, w)| w.rules.ammo > 0).map(|(n, _)| n).collect();
        spent.into_iter().map(|n| (n.clone(), self.status.stock.get(seat - 1).and_then(|s| s.get(n)).copied().unwrap_or(0))).collect()
    }

    fn set_seat_stock(&mut self, seat: usize, item: &str, count: u32) {
        if let Some(s) = self.status.stock.get_mut(seat - 1) {
            s.insert(item.to_string(), count);
        }
    }

    fn thing_keys(&self, id: Id) -> &'static [&'static str] {
        self.keys_of(id)
    }

    fn thing_value(&self, id: Id, key: &str) -> Option<Kept> {
        if key == "invulnerable" {
            return self.things.get(id)?.brain.fight().map(|f| Kept::Number(f.hurt as i64));
        }
        self.own_value(id, key)
    }

    fn set_thing_value(&mut self, id: Id, key: &str, value: Kept) -> Result<(), String> {
        if key == "invulnerable" {
            let ticks = match value {
                Kept::Number(n) => n.clamp(0, u32::MAX as i64) as u32,
                Kept::Bool(on) => if on { u32::MAX / 2 } else { 0 },
                _ => return Err("ticks nothing hurts it, or true until set back".into()),
            };
            let Some(f) = self.things.get_mut(id).and_then(|t| t.brain.fight_mut()) else { return Err("it fights by no rules of the kit".into()) };
            f.hurt = ticks;
            return Ok(());
        }
        self.set_own_value(id, key, value)
    }

    fn start_at(&self, _world: &crate::world::World, markers: &[crate::world::Marker]) -> Option<Vec3> {
        let hero = markers.iter().find(|m| matches!(self.rules.kinds[m.kind].rules, KindRules::Hero(_)))?;
        Some(hero.cell.as_vec3() + Vec3::new(0.5, 0.5, 0.0))
    }

    fn thing_body(&mut self, id: Id) -> Option<(&mut crate::sim::Body, &mut Option<crate::sim::things::Walk>)> {
        self.things.get_mut(id).map(|t| (&mut t.body, &mut t.off))
    }

    fn rules_off(&self, id: Id) -> bool {
        self.things.get(id).is_some_and(|t| t.off.is_some())
    }

    fn clear_rounds(&mut self, team: Option<&str>) -> Result<(), String> {
        let gone: Vec<Id> = self.things.iter().filter(|t| matches!(&t.brain, Brain::Projectile(f) if team.is_none_or(|team| f.team.as_deref() == Some(team)))).map(|t| t.id).collect();
        for id in gone {
            self.things.remove(id);
        }
        Ok(())
    }

    fn box_clone(&self) -> Box<dyn Host> {
        Box::new(self.clone())
    }
}

impl Kit for Rpg {
    fn named(name: &str) -> bool {
        name == "rpg"
    }

    fn names() -> Vec<&'static str> {
        vec!["rpg"]
    }

    fn rules(&mut self, input: &Input) {
        self.run(input);
    }

    fn set_seat_inputs(&mut self, inputs: &[Option<Input>]) {
        self.seat_inputs = inputs.to_vec();
    }

    fn set_seat_teams(&mut self, teams: &[Option<&'static str>]) {
        self.seat_teams = teams.to_vec();
    }

    fn plays_several(_cfg: &crate::config::GameConfig) -> bool {
        true
    }

    /// The script built the world after the kit placed its things: each
    /// stood on what was built (lifted out of it), what flies left.
    fn built(&mut self) {
        let world = &self.sim.world;
        for t in self.things.iter_mut().filter(|t| !matches!(t.brain, Brain::Projectile(_))) {
            let half = self.rules.kinds[t.kind].width * 0.5;
            let at = crate::sim::stand_at(world, t.body.pos, t.body.height, half);
            (t.body.pos, t.body.prev) = (at, at);
            if let Brain::Fighter(f) = &mut t.brain {
                f.home = at;
            }
        }
        self.look_at_heroes();
    }

    fn held(&mut self) -> bool {
        let ticked = self.sim.begin_tick();
        for t in self.things.iter_mut() {
            t.body.prev = t.body.pos;
        }
        self.sim.cam_prev = self.sim.cam_target;
        ticked
    }

    fn move_scripted(&mut self, fixed: &dyn Fn(usize) -> bool) {
        move_things(&mut self.things, &self.sim, fixed, |b| match b {
            Brain::Script(walk) => Some(walk),
            _ => None,
        });
    }

    fn run(&self) -> toml::Table {
        let s = &self.status;
        let mut run = toml::Table::new();
        for (key, n) in [("score", s.score), ("hp", s.hp)] {
            run.insert(key.into(), (n as i64).into());
        }
        if let Some(stock) = s.stock.first().filter(|s| !s.is_empty()) {
            run.insert("stock".into(), toml::Value::Table(stock.iter().map(|(k, v)| (k.clone(), toml::Value::Integer(*v as i64))).collect()));
        }
        if let Some(Kept::Names(attacks)) = self.hero.and_then(|id| self.own_attacks(id)) {
            run.insert("attacks".into(), toml::Value::Table(attacks.into_iter().map(|(k, v)| (k, toml::Value::String(v))).collect()));
        }
        run
    }

    fn set_run(&mut self, run: &toml::Table) {
        let n = |key: &str| run.get(key).and_then(toml::Value::as_integer).map(|v| v.max(0) as u32);
        if let Some(v) = n("score") {
            self.status.score = v;
        }
        if let Some(v) = n("hp") {
            self.status.hp = v;
        }
        if let (Some(toml::Value::Table(stock)), Some(first)) = (run.get("stock"), self.status.stock.first_mut()) {
            // A weapon the game no longer has is left out.
            *first = stock.iter().filter(|(k, _)| self.rules.weapon(k).is_some()).filter_map(|(k, v)| Some((k.clone(), v.as_integer()?.max(0) as u32))).collect();
        }
        if let (Some(toml::Value::Table(attacks)), Some(id)) = (run.get("attacks"), self.hero) {
            let kept: BTreeMap<String, String> = attacks.iter().filter_map(|(a, w)| Some((a.clone(), w.as_str()?.to_string()))).filter(|(a, w)| self.rules.weapon(w).is_some() && self.rules.action(a).is_some()).collect();
            let _ = self.set_own_attacks(id, Kept::Names(kept));
        }
    }

    fn enter_level(&mut self, world: crate::world::World, markers: &[crate::world::Marker], _places: &[crate::levels::Place], at: Option<(Vec3, Option<glam::IVec2>)>) {
        let attacks = self.hero.and_then(|id| self.own_attacks(id));
        crate::game::Game::replace_world(self, world, markers);
        if let (Some(a), Some(id)) = (attacks.clone(), self.hero) {
            let _ = self.set_own_attacks(id, a);
        }
        let Some((to, facing)) = at else { return };
        let Some(kind) = self.hero.and_then(|id| self.things.get(id)).map(|t| t.kind) else { return };
        if let Some(id) = self.hero.take() {
            self.things.remove(id);
        }
        let new = self.place(kind, to);
        if let Some(t) = self.things.get_mut(new)
            && let Some(way) = facing
        {
            t.body.face(Vec3::new(way.x as f32, way.y as f32, 0.0));
            if let Some(f) = t.brain.fight_mut() {
                f.way = t.body.facing;
            }
        }
        if let (Some(a), Some(id)) = (attacks, self.hero) {
            let _ = self.set_own_attacks(id, a);
        }
        self.look_at_heroes();
    }
}
