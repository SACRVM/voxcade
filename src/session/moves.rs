//! The built-in movements of a figure of parts (a kind's `rig =
//! "humanoid"`): standing and breathing, walking and running by the
//! distance walked, jumping and falling, a blow's three phases by its
//! weapon's `animation`, the dodge's roll, a hit, a stagger and lying
//! down. A pure function of what the simulation says of the thing and the
//! time between two ticks, so every picture of one moment is the same
//! (`shot`, `film`, `sheet`, the editor, the pointer's `part`): no memory
//! of the pictures before. Only the picture.
//!
//! The humanoid's parts: `body` (the root), `head`, `arm_left`,
//! `arm_right`, `leg_left`, `leg_right`; `hand_left` and `hand_right`,
//! empty parts on the arms, hold what the figure carries. A model's
//! forward is +y, its right +x, up +z; a limb hangs down from its joint,
//! so a positive pitch swings it forward and a negative roll lifts a
//! right arm out to the side (`turning`).

use glam::Vec3;
#[cfg(test)]
use glam::Quat;

use super::{PartPose, turning};
use crate::sim::math;

/// The rigs a kind may name (`rig`), and their parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rig {
    Humanoid,
}

impl Rig {
    pub const NAMES: [&'static str; 1] = ["humanoid"];

    pub fn from_name(name: &str) -> Option<Self> {
        (name == "humanoid").then_some(Rig::Humanoid)
    }

    /// The parts the rig moves; a model lacking one is told so as the
    /// game loads.
    pub fn parts(self) -> &'static [&'static str] {
        &["body", "head", "arm_left", "arm_right", "leg_left", "leg_right"]
    }
}

/// How a blow moves the figure (a weapon's `animation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Animation {
    /// Across from the right, the weapon arm high to low.
    Slash,
    /// Straight ahead.
    Thrust,
    /// From over the head down in front.
    Overhead,
    /// Wide round, the body turning with it.
    Sweep,
    /// Both arms over the head, down onto the ground.
    Slam,
    /// The left arm holds the bow out, the right draws.
    Bow,
    /// The arm back over the shoulder, then forward.
    Throw,
    /// Both hands up and forward.
    Cast,
}

impl Animation {
    pub const NAMES: [&'static str; 8] = ["slash", "thrust", "overhead", "sweep", "slam", "bow", "throw", "cast"];

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "slash" => Animation::Slash,
            "thrust" => Animation::Thrust,
            "overhead" => Animation::Overhead,
            "sweep" => Animation::Sweep,
            "slam" => Animation::Slam,
            "bow" => Animation::Bow,
            "throw" => Animation::Throw,
            "cast" => Animation::Cast,
            _ => return None,
        })
    }
}

/// The phase of a blow (`rpg::Phase`'s, as the picture takes it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Windup,
    Strike,
    Recovery,
}

/// A blow under way: how it moves, its phase, how far through the phase
/// (0 to 1) and how many ticks into it, and whether it comes the other way
/// (`mirror`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub animation: Animation,
    pub stroke: Stroke,
    pub through: f32,
    pub ticks_in: f32,
    pub mirror: bool,
}

/// What a figure does, as the kits know it: the body's own motion
/// (`Body`), and what a fight adds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doing {
    /// Ground distance walked since it started walking (`Body::walked`)
    /// and how fast, voxels a second on the ground.
    pub walked: f32,
    pub speed: f32,
    /// The speed its walk is tuned to at its full stride (its kind's).
    pub full_speed: f32,
    /// In the air, and how fast up (below 0: falling).
    pub air: bool,
    pub rising: f32,
    /// Ticks since it last changed between standing, walking and the air,
    /// and what it did before (`Body::motion_before`): the step out of one
    /// into the next is eased.
    pub settled: f32,
    pub before: Before,
    /// A blow under way.
    pub blow: Option<Blow>,
    /// A dodge, 0 to 1 through it.
    pub dodge: Option<f32>,
    /// A hit taken, 0 (just now) to 1 (over).
    pub hurt: Option<f32>,
    /// Staggered: ticks it has stood so.
    pub stagger: Option<f32>,
    /// Down, lying.
    pub down: bool,
    /// It holds something in its right hand, in its left: that arm carries
    /// it steady as it walks (a blade on a swinging arm whips up and down
    /// at every step).
    pub armed_right: bool,
    pub armed_left: bool,
    /// The game's ticks (between two too): breathing goes by them.
    pub ticks: f32,
}

impl Doing {
    /// What a body does as the built-in movements take it, nothing of a
    /// fight: walking, in the air, out of what it did before; `full_speed`
    /// its walk's at the full stride (0: a figure `tall` voxels high walks
    /// at its full stride at 3.4 times its height a second).
    pub fn of_body(body: &crate::sim::Body, full_speed: f32, tall: f32, ticks: f32) -> Self {
        let (before, settled) = body.before();
        Self {
            walked: body.walked,
            speed: body.vel.truncate().length(),
            full_speed: if full_speed > 0.0 { full_speed } else { tall * 3.4 },
            air: body.motion().0 == crate::sim::Motion::Air,
            rising: body.vel.z,
            settled: settled as f32,
            before,
            ticks,
            ..Self::default()
        }
    }
}

/// How a figure's parts move: by its rig's built-in movements where it has
/// one (`humanoid`), else swinging with its steps as its kind's `swing`
/// says (`swinging`).
pub fn moving<'a>(rig: Option<Rig>, swing: &'a std::collections::BTreeMap<String, f32>, body: &crate::sim::Body, tall: f32, ticks: f32) -> Box<dyn Fn(&str) -> PartPose + 'a> {
    match rig {
        Some(Rig::Humanoid) => Box::new(humanoid(&Doing::of_body(body, 0.0, tall, ticks), tall)),
        None => Box::new(super::swinging(swing, body, tall)),
    }
}

/// The states of a rig one can watch it play alone (the voxel editor's
/// row of them, `voxcade sheet --state`): standing, walking, running, a
/// jump, each blow's animation, the dodge's roll, a hit, a stagger, lying.
pub const SHOWN_STATES: [&str; 16] = ["idle", "walk", "run", "jump", "slash", "thrust", "overhead", "sweep", "slam", "bow", "throw", "cast", "roll", "hurt", "stagger", "down"];

/// What a figure `tall` voxels high does `ticks` into the state `state`
/// of `SHOWN_STATES` played over and over: a walk at half its full speed,
/// a run at the full, a jump up and down, a blow's wind-up, strike and
/// recovery (8, 4 and 14 ticks, a pause between), a roll of 18 ticks; None
/// for a name that is none of them.
pub fn shown(state: &str, tall: f32, ticks: f32) -> Option<Doing> {
    let full = tall * 3.4;
    let still = Doing { full_speed: full, settled: ticks, ticks, ..Doing::default() };
    let round = |length: f32| ticks.rem_euclid(length);
    Some(match state {
        "idle" => still,
        "walk" | "run" => {
            let speed = if state == "walk" { full * 0.5 } else { full };
            Doing { walked: speed * ticks / 60.0, speed, before: Before::Still, ..still }
        }
        "jump" => {
            // Up and down in 40 ticks, then 20 on the ground.
            let t = round(60.0);
            if t < 40.0 { Doing { air: true, rising: (20.0 - t) * 6.0, settled: t, before: Before::Still, ..still } } else { Doing { settled: t - 40.0, before: Before::Air, ..still } }
        }
        "roll" => {
            let t = round(48.0);
            if t < 18.0 { Doing { dodge: Some(t / 18.0), ..still } } else { still }
        }
        "hurt" => {
            let t = round(48.0);
            if t < 12.0 { Doing { hurt: Some(t / 12.0), ..still } } else { still }
        }
        "stagger" => Doing { stagger: Some(round(48.0)), ..still },
        "down" => Doing { down: true, ..still },
        _ => {
            let animation = Animation::from_name(state)?;
            let t = round(48.0);
            let (stroke, from, length) = match t {
                t if t < 8.0 => (Stroke::Windup, 0.0, 8.0),
                t if t < 12.0 => (Stroke::Strike, 8.0, 4.0),
                t if t < 26.0 => (Stroke::Recovery, 12.0, 14.0),
                _ => return Some(still),
            };
            let ticks_in = t - from;
            Doing { blow: Some(Blow { animation, stroke, through: (ticks_in / length).clamp(0.0, 1.0), ticks_in, mirror: false }), ..still }
        }
    })
}

/// What a body did before what it does now, and how it was then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Before {
    #[default]
    Still,
    /// Walking, the distance walked when it stopped.
    Walking(f32),
    Air,
}

/// How far a part turns and moves: degrees round, pitched and rolled
/// (`turning`), and an offset in voxels of the figure 32 tall.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Limb {
    round: f32,
    pitch: f32,
    roll: f32,
    offset: Vec3,
}

impl Limb {
    const REST: Self = Self { round: 0.0, pitch: 0.0, roll: 0.0, offset: Vec3::ZERO };

    fn new(round: f32, pitch: f32, roll: f32) -> Self {
        Self { round, pitch, roll, offset: Vec3::ZERO }
    }

    fn mix(self, other: Self, t: f32) -> Self {
        Self {
            round: self.round + (other.round - self.round) * t,
            pitch: self.pitch + (other.pitch - self.pitch) * t,
            roll: self.roll + (other.roll - self.roll) * t,
            offset: self.offset + (other.offset - self.offset) * t,
        }
    }

    fn add(self, other: Self) -> Self {
        Self { round: self.round + other.round, pitch: self.pitch + other.pitch, roll: self.roll + other.roll, offset: self.offset + other.offset }
    }

    fn mirrored(self) -> Self {
        Self { round: -self.round, pitch: self.pitch, roll: -self.roll, offset: Vec3::new(-self.offset.x, self.offset.y, self.offset.z) }
    }
}

/// A whole pose of the humanoid's six parts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    body: Limb,
    head: Limb,
    arm_left: Limb,
    arm_right: Limb,
    leg_left: Limb,
    leg_right: Limb,
}

impl Pose {
    const REST: Self = Self { body: Limb::REST, head: Limb::REST, arm_left: Limb::REST, arm_right: Limb::REST, leg_left: Limb::REST, leg_right: Limb::REST };

    fn mix(self, other: Self, t: f32) -> Self {
        if t <= 0.0 {
            return self;
        }
        if t >= 1.0 {
            return other;
        }
        Self {
            body: self.body.mix(other.body, t),
            head: self.head.mix(other.head, t),
            arm_left: self.arm_left.mix(other.arm_left, t),
            arm_right: self.arm_right.mix(other.arm_right, t),
            leg_left: self.leg_left.mix(other.leg_left, t),
            leg_right: self.leg_right.mix(other.leg_right, t),
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            body: self.body.add(other.body),
            head: self.head.add(other.head),
            arm_left: self.arm_left.add(other.arm_left),
            arm_right: self.arm_right.add(other.arm_right),
            leg_left: self.leg_left.add(other.leg_left),
            leg_right: self.leg_right.add(other.leg_right),
        }
    }

    /// Left for right: the same move the other way round.
    fn mirrored(self) -> Self {
        Self {
            body: self.body.mirrored(),
            head: self.head.mirrored(),
            arm_left: self.arm_right.mirrored(),
            arm_right: self.arm_left.mirrored(),
            leg_left: self.leg_right.mirrored(),
            leg_right: self.leg_left.mirrored(),
        }
    }

    fn part(&self, name: &str) -> Option<Limb> {
        Some(match name {
            "body" => self.body,
            "head" => self.head,
            "arm_left" => self.arm_left,
            "arm_right" => self.arm_right,
            "leg_left" => self.leg_left,
            "leg_right" => self.leg_right,
            _ => return None,
        })
    }
}

/// Eases 0 to 1 slowly at both ends.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Ticks a change between standing, walking and the air is eased over.
const SETTLE: f32 = 7.0;
/// Ticks a blow's wind-up takes to come out of what the figure did.
const INTO_BLOW: f32 = 5.0;

/// Standing: breathing, the arms a little out.
fn idle(ticks: f32) -> Pose {
    let breath = math::sin(ticks * std::f32::consts::TAU / 200.0);
    Pose {
        head: Limb::new(0.0, 1.5 * breath, 0.0),
        arm_left: Limb::new(0.0, 0.0, 3.0 + 2.0 * breath),
        arm_right: Limb::new(0.0, 0.0, -3.0 - 2.0 * breath),
        ..Pose::REST
    }
}

/// Walking at `lean` of its full stride (0 to 1 and a little more running),
/// `walked` voxels along: a stride every 32 voxels of the figure 32 tall.
fn walk(walked: f32, lean: f32, tall: f32, armed: (bool, bool)) -> Pose {
    let phase = math::sin(std::f32::consts::TAU * walked / (tall * 1.1).max(1.0));
    let bob = math::cos(std::f32::consts::TAU * 2.0 * walked / (tall * 1.1).max(1.0));
    let legs = 38.0 * lean;
    let arms = 34.0 * lean;
    // An arm that holds something carries it: a little forward, hardly swinging.
    let arm = |held: bool, swing: f32, out: f32| if held { Limb::new(0.0, 10.0 * lean + 0.18 * swing, out) } else { Limb::new(0.0, swing, out) };
    Pose {
        body: Limb { round: 4.0 * phase * lean, pitch: -4.0 * lean, roll: 0.0, offset: Vec3::new(0.0, 0.0, 0.6 * lean * (bob + 1.0) * 0.5) },
        head: Limb::new(-4.0 * phase * lean, 4.0 * lean, 0.0),
        arm_left: arm(armed.0, -arms * phase, 4.0),
        arm_right: arm(armed.1, arms * phase, -4.0),
        leg_left: Limb::new(0.0, legs * phase + 4.0 * lean, 0.0),
        leg_right: Limb::new(0.0, -legs * phase + 4.0 * lean, 0.0),
    }
}

/// In the air: going up, a leg drawn up and the arms lifted; falling, the
/// arms out.
fn air(rising: f32) -> Pose {
    let up = smooth(rising / 120.0 + 0.5);
    let up_pose = Pose {
        body: Limb::new(0.0, -6.0, 0.0),
        head: Limb::new(0.0, 6.0, 0.0),
        arm_left: Limb::new(0.0, 40.0, 20.0),
        arm_right: Limb::new(0.0, -30.0, -20.0),
        leg_left: Limb::new(0.0, 45.0, 0.0),
        leg_right: Limb::new(0.0, -15.0, 0.0),
    };
    let down_pose = Pose {
        body: Limb::new(0.0, 4.0, 0.0),
        head: Limb::new(0.0, -6.0, 0.0),
        arm_left: Limb::new(0.0, 20.0, 50.0),
        arm_right: Limb::new(0.0, 20.0, -50.0),
        leg_left: Limb::new(0.0, 20.0, 0.0),
        leg_right: Limb::new(0.0, -5.0, 0.0),
    };
    down_pose.mix(up_pose, up)
}

/// The keys of a blow: where its wind-up ends (and its strike begins), and
/// where its strike ends; the recovery goes from there back to standing.
fn blow_keys(animation: Animation) -> (Pose, Pose) {
    let r = Pose::REST;
    match animation {
        // A cut across in front of it, level: the arm low, the blade (which
        // points ahead of a hanging arm) swung round the shoulder from far
        // right to far left, the body turning with it. Seen from above it
        // is an arc, where a cut from over the shoulder was a flick.
        Animation::Slash => (
            Pose {
                body: Limb::new(38.0, 4.0, 0.0),
                head: Limb::new(-26.0, 0.0, 0.0),
                arm_right: Limb::new(85.0, 38.0, -12.0),
                arm_left: Limb::new(-20.0, 25.0, 12.0),
                leg_left: Limb::new(0.0, 14.0, 0.0),
                leg_right: Limb::new(0.0, -12.0, 0.0),
            },
            Pose {
                body: Limb::new(-42.0, -8.0, 0.0),
                head: Limb::new(30.0, 0.0, 0.0),
                arm_right: Limb::new(-95.0, 52.0, 10.0),
                arm_left: Limb::new(15.0, -25.0, 15.0),
                leg_left: Limb::new(0.0, 24.0, 0.0),
                leg_right: Limb::new(0.0, -20.0, 0.0),
            },
        ),
        Animation::Thrust => (
            Pose {
                body: Limb { round: 22.0, pitch: 4.0, roll: 0.0, offset: Vec3::new(0.0, -1.0, 0.0) },
                head: Limb::new(-18.0, 0.0, 0.0),
                arm_right: Limb { round: 0.0, pitch: 70.0, roll: -10.0, offset: Vec3::new(0.0, -2.0, 0.0) },
                arm_left: Limb::new(0.0, 30.0, 10.0),
                leg_left: Limb::new(0.0, 15.0, 0.0),
                leg_right: Limb::new(0.0, -12.0, 0.0),
            },
            Pose {
                body: Limb { round: -12.0, pitch: -10.0, roll: 0.0, offset: Vec3::new(0.0, 2.0, 0.0) },
                head: Limb::new(10.0, 4.0, 0.0),
                arm_right: Limb { round: 0.0, pitch: 92.0, roll: 0.0, offset: Vec3::new(0.0, 2.0, 0.0) },
                arm_left: Limb::new(0.0, -25.0, 12.0),
                leg_left: Limb::new(0.0, 30.0, 0.0),
                leg_right: Limb::new(0.0, -22.0, 0.0),
            },
        ),
        Animation::Overhead => (
            Pose {
                body: Limb::new(0.0, 10.0, 0.0),
                head: Limb::new(0.0, 8.0, 0.0),
                arm_right: Limb::new(0.0, 165.0, -10.0),
                arm_left: Limb::new(0.0, 150.0, 10.0),
                leg_left: Limb::new(0.0, 14.0, 0.0),
                leg_right: Limb::new(0.0, -10.0, 0.0),
            },
            Pose {
                body: Limb { round: 0.0, pitch: -16.0, roll: 0.0, offset: Vec3::new(0.0, 1.0, -1.0) },
                head: Limb::new(0.0, 6.0, 0.0),
                arm_right: Limb::new(0.0, 55.0, -5.0),
                arm_left: Limb::new(0.0, 50.0, 5.0),
                leg_left: Limb::new(0.0, 28.0, 0.0),
                leg_right: Limb::new(0.0, -20.0, 0.0),
            },
        ),
        Animation::Sweep => (
            Pose {
                body: Limb::new(55.0, 0.0, 0.0),
                head: Limb::new(-35.0, 0.0, 0.0),
                arm_right: Limb::new(0.0, 90.0, -70.0),
                arm_left: Limb::new(0.0, 30.0, 30.0),
                leg_left: Limb::new(0.0, 16.0, 10.0),
                leg_right: Limb::new(0.0, -14.0, -10.0),
            },
            Pose {
                body: Limb::new(-70.0, -4.0, 0.0),
                head: Limb::new(40.0, 0.0, 0.0),
                arm_right: Limb::new(0.0, 85.0, 30.0),
                arm_left: Limb::new(0.0, -10.0, 50.0),
                leg_left: Limb::new(0.0, 16.0, 10.0),
                leg_right: Limb::new(0.0, -14.0, -10.0),
            },
        ),
        Animation::Slam => (
            Pose {
                body: Limb { round: 0.0, pitch: 14.0, roll: 0.0, offset: Vec3::new(0.0, 0.0, 1.0) },
                head: Limb::new(0.0, 12.0, 0.0),
                arm_right: Limb::new(0.0, 175.0, -12.0),
                arm_left: Limb::new(0.0, 175.0, 12.0),
                leg_left: Limb::new(0.0, 8.0, 6.0),
                leg_right: Limb::new(0.0, 8.0, -6.0),
            },
            Pose {
                body: Limb { round: 0.0, pitch: -30.0, roll: 0.0, offset: Vec3::new(0.0, 1.0, -3.0) },
                head: Limb::new(0.0, 14.0, 0.0),
                arm_right: Limb::new(0.0, 40.0, -8.0),
                arm_left: Limb::new(0.0, 40.0, 8.0),
                leg_left: Limb::new(0.0, 40.0, 8.0),
                leg_right: Limb::new(0.0, -10.0, -8.0),
            },
        ),
        Animation::Bow => (
            Pose {
                body: Limb::new(-40.0, 0.0, 0.0),
                head: Limb::new(38.0, 0.0, 0.0),
                arm_left: Limb::new(35.0, 90.0, 0.0),
                arm_right: Limb { round: 30.0, pitch: 90.0, roll: 20.0, offset: Vec3::new(0.0, -3.0, 0.0) },
                leg_left: Limb::new(0.0, 14.0, 8.0),
                leg_right: Limb::new(0.0, -10.0, -8.0),
            },
            Pose {
                body: Limb::new(-40.0, 2.0, 0.0),
                head: Limb::new(38.0, 0.0, 0.0),
                arm_left: Limb::new(35.0, 90.0, 0.0),
                arm_right: Limb { round: 10.0, pitch: 70.0, roll: -30.0, offset: Vec3::new(0.0, -4.0, 0.0) },
                leg_left: Limb::new(0.0, 14.0, 8.0),
                leg_right: Limb::new(0.0, -10.0, -8.0),
            },
        ),
        Animation::Throw => (
            Pose {
                body: Limb::new(30.0, 8.0, 0.0),
                head: Limb::new(-24.0, 0.0, 0.0),
                arm_right: Limb::new(0.0, -150.0, -20.0),
                arm_left: Limb::new(0.0, 60.0, 15.0),
                leg_left: Limb::new(0.0, 18.0, 0.0),
                leg_right: Limb::new(0.0, -14.0, 0.0),
            },
            Pose {
                body: Limb::new(-24.0, -12.0, 0.0),
                head: Limb::new(18.0, 6.0, 0.0),
                arm_right: Limb::new(0.0, 60.0, 15.0),
                arm_left: Limb::new(0.0, -30.0, 10.0),
                leg_left: Limb::new(0.0, 28.0, 0.0),
                leg_right: Limb::new(0.0, -22.0, 0.0),
            },
        ),
        Animation::Cast => (
            Pose {
                body: Limb::new(0.0, 8.0, 0.0),
                head: Limb::new(0.0, 10.0, 0.0),
                arm_right: Limb::new(0.0, 140.0, -25.0),
                arm_left: Limb::new(0.0, 140.0, 25.0),
                ..r
            },
            Pose {
                body: Limb { round: 0.0, pitch: -8.0, roll: 0.0, offset: Vec3::new(0.0, 1.0, 0.0) },
                head: Limb::new(0.0, 0.0, 0.0),
                arm_right: Limb::new(0.0, 88.0, -6.0),
                arm_left: Limb::new(0.0, 88.0, 6.0),
                leg_left: Limb::new(0.0, 16.0, 0.0),
                leg_right: Limb::new(0.0, -12.0, 0.0),
            },
        ),
    }
}

/// A blow's pose: into the wind-up from standing, the strike quick at its
/// start, the recovery back to standing.
fn blow_pose(b: &Blow) -> Pose {
    let (wound, struck) = blow_keys(b.animation);
    let pose = match b.stroke {
        Stroke::Windup => Pose::REST.mix(wound, smooth(b.through)),
        Stroke::Strike => wound.mix(struck, 1.0 - (1.0 - b.through.clamp(0.0, 1.0)).powi(3)),
        Stroke::Recovery => struck.mix(Pose::REST, smooth(b.through)),
    };
    if b.mirror { pose.mirrored() } else { pose }
}

/// How much a blow holds the figure: coming in over its wind-up's first
/// ticks, going out over its recovery.
fn blow_weight(b: &Blow) -> f32 {
    match b.stroke {
        Stroke::Windup => smooth(b.ticks_in / INTO_BLOW),
        Stroke::Strike => 1.0,
        Stroke::Recovery => 1.0 - smooth(b.through),
    }
}

/// The dodge: a roll forward, tucked, about the figure's middle.
fn roll(through: f32, tall: f32) -> Pose {
    let p = through.clamp(0.0, 1.0);
    // Down into it and up out of it over the first and last tenth, the
    // turn itself between; tucked for nearly all of it.
    let t = smooth((p - 0.1) / 0.8);
    let angle = -360.0 * t;
    let tuck = (math::sin(std::f32::consts::PI * p) * 1.6).min(1.0);
    // Turning about the hips (the body's joint, a third of the way up) as
    // if about the middle (lifted by what the turn moves the middle), and
    // low: a ball along the ground, not a flip through the air.
    let lever = tall * 0.15;
    let a = angle.to_radians();
    let offset = Vec3::new(0.0, lever * math::sin(a), lever * (1.0 - math::cos(a)) - tall * 0.2 * tuck);
    Pose {
        body: Limb { round: 0.0, pitch: angle - 25.0 * tuck, roll: 0.0, offset },
        head: Limb::new(0.0, -45.0 * tuck, 0.0),
        arm_left: Limb::new(0.0, 125.0 * tuck, -20.0 * tuck),
        arm_right: Limb::new(0.0, 125.0 * tuck, 20.0 * tuck),
        leg_left: Limb::new(0.0, 125.0 * tuck, 0.0),
        leg_right: Limb::new(0.0, 125.0 * tuck, 0.0),
    }
}

/// A hit: thrown back a little, then upright again.
fn hurt(since: f32) -> Pose {
    let w = 1.0 - smooth(since);
    Pose {
        body: Limb::new(0.0, 14.0 * w, 0.0),
        head: Limb::new(0.0, 18.0 * w, 0.0),
        arm_left: Limb::new(0.0, -10.0 * w, 25.0 * w),
        arm_right: Limb::new(0.0, -10.0 * w, -25.0 * w),
        ..Pose::REST
    }
}

/// Staggered: rocking, arms loose.
fn stagger(ticks: f32) -> Pose {
    let rock = math::sin(ticks * std::f32::consts::TAU / 24.0);
    Pose {
        body: Limb::new(6.0 * rock, 12.0, 6.0 * rock),
        head: Limb::new(-8.0 * rock, 16.0, 0.0),
        arm_left: Limb::new(0.0, -5.0, 30.0 + 8.0 * rock),
        arm_right: Limb::new(0.0, -5.0, -30.0 + 8.0 * rock),
        leg_left: Limb::new(0.0, 10.0, 6.0),
        leg_right: Limb::new(0.0, -6.0, -6.0),
    }
}

/// Lying on its face, about its hips.
fn down(tall: f32) -> Pose {
    Pose {
        body: Limb { round: 0.0, pitch: -88.0, roll: 0.0, offset: Vec3::new(0.0, 0.0, -tall * 0.3) },
        head: Limb::new(25.0, 30.0, 0.0),
        arm_left: Limb::new(0.0, 150.0, 30.0),
        arm_right: Limb::new(0.0, 20.0, -20.0),
        leg_left: Limb::new(0.0, 0.0, 8.0),
        leg_right: Limb::new(0.0, 0.0, -8.0),
    }
}

/// What the figure does with its legs and as a whole: standing, walking,
/// in the air, out of what it did before.
fn going(d: &Doing, tall: f32) -> Pose {
    let lean = if d.full_speed > 0.0 { (d.speed / d.full_speed).min(1.3) } else { 0.0 };
    let now = if d.air {
        air(d.rising)
    } else if d.walked > 0.0 {
        walk(d.walked, lean, tall, (d.armed_left, d.armed_right))
    } else {
        idle(d.ticks)
    };
    let before = match d.before {
        Before::Still => idle(d.ticks),
        Before::Walking(walked) => walk(walked, 1.0, tall, (d.armed_left, d.armed_right)),
        Before::Air => air(-60.0),
    };
    before.mix(now, smooth(d.settled / SETTLE))
}

/// The humanoid's pose for what `d` says, its parts by name: what no part
/// of the rig is stays as it stands. `tall` is the figure's height in
/// voxels, the offsets scaled from the 32 they were set on.
pub fn humanoid(d: &Doing, tall: f32) -> impl Fn(&str) -> PartPose + use<> {
    let scale = tall / 32.0;
    let pose = if d.down {
        down(32.0)
    } else if let Some(through) = d.dodge {
        roll(through, 32.0)
    } else {
        let mut pose = going(d, 32.0);
        if let Some(b) = &d.blow {
            pose = pose.mix(blow_pose(b), blow_weight(b));
        }
        if let Some(t) = d.stagger {
            pose = pose.mix(stagger(t), smooth(t / 6.0));
        } else if let Some(since) = d.hurt {
            pose = pose.add(hurt(since));
        }
        pose
    };
    // Drawing a bow, the hand that holds it stands it upright: what a
    // hand holds points forward while the arm hangs, so with the arm
    // raised forward it would lie along the arrow.
    let bow = match &d.blow {
        Some(b) if b.animation == Animation::Bow && !d.down && d.dodge.is_none() && d.stagger.is_none() => Some((if b.mirror { "hand_right" } else { "hand_left" }, blow_weight(b))),
        _ => None,
    };
    move |name: &str| match pose.part(name) {
        Some(l) => PartPose { turn: turning(l.round, l.pitch, l.roll), offset: l.offset * scale, glow: None },
        None => match bow {
            Some((hand, w)) if hand == name => PartPose::turned(turning(0.0, -90.0 * w, 0.0)),
            _ => PartPose::REST,
        },
    }
}

/// Whether a quaternion turns at all (for tests).
#[cfg(test)]
fn turns(q: Quat) -> bool {
    !same(q, Quat::IDENTITY)
}

/// Whether two turns are the same (a quaternion or its negative).
#[cfg(test)]
fn same(a: Quat, b: Quat) -> bool {
    a.dot(b).abs() > 1.0 - 1e-6
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> Doing {
        Doing { full_speed: 60.0, ..Doing::default() }
    }

    #[test]
    fn standing_still_hardly_moves_and_walking_swings_the_legs_apart() {
        let still = humanoid(&standing(), 32.0);
        assert!(!turns(still("leg_left").turn));
        let walking = Doing { walked: 8.0, speed: 60.0, settled: 30.0, ..standing() };
        let p = humanoid(&walking, 32.0);
        let (l, r) = (p("leg_left").turn, p("leg_right").turn);
        assert!(l.dot(r).abs() < 0.96, "the legs swing apart: {}", l.dot(r));
    }

    #[test]
    fn the_same_moment_is_the_same_pose() {
        let d = Doing { walked: 13.0, speed: 50.0, settled: 3.0, before: Before::Air, ticks: 77.5, ..standing() };
        let (a, b) = (humanoid(&d, 32.0), humanoid(&d, 32.0));
        for part in Rig::Humanoid.parts() {
            assert_eq!(a(part), b(part));
        }
    }

    #[test]
    fn a_blow_eases_in_and_its_strike_ends_where_its_recovery_begins() {
        for animation in Animation::NAMES.iter().map(|n| Animation::from_name(n).unwrap()) {
            let at = |stroke, through| {
                let d = Doing { blow: Some(Blow { animation, stroke, through, ticks_in: 99.0, mirror: false }), ..standing() };
                humanoid(&d, 32.0)("arm_right")
            };
            let end = at(Stroke::Strike, 1.0);
            let start = at(Stroke::Recovery, 0.0);
            assert!(same(end.turn, start.turn), "{animation:?}");
            let into = Doing { blow: Some(Blow { animation, stroke: Stroke::Windup, through: 0.0, ticks_in: 0.0, mirror: false }), ..standing() };
            assert!(same(humanoid(&into, 32.0)("arm_right").turn, humanoid(&standing(), 32.0)("arm_right").turn), "{animation:?}");
        }
    }

    #[test]
    fn a_mirrored_blow_swings_the_other_way() {
        let d = |mirror| Doing { blow: Some(Blow { animation: Animation::Slash, stroke: Stroke::Strike, through: 1.0, ticks_in: 9.0, mirror }), ..standing() };
        let (a, b) = (humanoid(&d(false), 32.0)("body").turn, humanoid(&d(true), 32.0)("body").turn);
        let (ya, yb) = ((a * Vec3::Y).x, (b * Vec3::Y).x);
        assert!(ya * yb < 0.0, "the body turns one way and then the other: {ya} {yb}");
    }
}
