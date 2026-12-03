//! The echo of a channel or a bus, and the desk that routes the song's
//! channels through their echoes and buses and measures each one's level.
//!
//! The echo follows DAWinci's DELAY (`../dawinci/src/fx.rs`, the owner's
//! own DAW, taken in with their yes on 2026-12-03): a line a side, each
//! repeat read back through a low-pass (`echo_tone`) and a low cut, so it
//! comes back darker and thinner, and fed into the line again by
//! `echo_feedback`; what is heard is the repeats alone, added to the sound
//! by `echo`. Ours reads the line at a time that can move while it plays
//! (the game turns `echo_time`, or the song's tempo changes): the read
//! point slides there over `SLIDE`, as a tape echo's head does, and
//! between two samples it reads by straight lines.

use super::SAMPLE_RATE;
use super::mix::{ECHO, Group, LETTERS, Mix, MOST_BUSES, Strip};

/// The longest echo: two seconds of the line a side.
pub(super) const LONGEST: usize = 2 * SAMPLE_RATE as usize;
/// How fast the read point follows a new time: about 30 ms.
const SLIDE: f32 = 1.0 / (0.03 * SAMPLE_RATE as f32);
/// The low cut on every repeat (Hz), as DAWinci's default.
const LOW_CUT: f32 = 150.0;
/// How fast a meter falls after a peak: to a third in a quarter second.
pub(super) const METER_FALL: f32 = 0.999_909_3;

/// One echo: its line (`LONGEST` frames), where it writes, where it reads
/// from (samples back, sliding), each side's low-pass and low cut, and the
/// low-pass's coefficient for the tone it was worked out for.
pub(super) struct Echo {
    line: Box<[[f32; 2]]>,
    at: usize,
    back: f32,
    low: [f32; 2],
    cut: [f32; 2],
    tone: (f32, f32),
}

/// A coefficient of a one-pole low-pass at `hz`.
fn pole(hz: f32) -> f32 {
    1.0 - libm::expf(-2.0 * std::f32::consts::PI * hz / SAMPLE_RATE as f32)
}

impl Echo {
    /// Made on the main thread (the audio thread makes nothing).
    pub(super) fn new() -> Box<Echo> {
        Box::new(Echo { line: vec![[0.0; 2]; LONGEST].into_boxed_slice(), at: 0, back: f32::NAN, low: [0.0; 2], cut: [0.0; 2], tone: (f32::NAN, 0.0) })
    }

    /// A frame of sound `x` in; its repeats out, `back` samples apart,
    /// each fed into the next by `feedback`, as bright as `tone` (0..1).
    pub(super) fn next(&mut self, x: [f32; 2], back: f32, feedback: f32, tone: f32) -> [f32; 2] {
        let back = back.clamp(1.0, (LONGEST - 2) as f32);
        self.back = if self.back.is_nan() { back } else { self.back + (back - self.back) * SLIDE };
        if self.tone.0 != tone {
            // 600 Hz dark to 18 kHz bright, evenly in octaves.
            self.tone = (tone, pole(600.0 * libm::powf(30.0, tone.clamp(0.0, 1.0))));
        }
        let (a, c) = (self.tone.1, pole(LOW_CUT));
        let n = LONGEST as f32;
        let read = self.at as f32 - self.back + n;
        let i = read.floor();
        let f = read - i;
        let (i0, i1) = (i as usize % LONGEST, (i as usize + 1) % LONGEST);
        let mut out = [0.0; 2];
        for side in 0..2 {
            let y = self.line[i0][side] * (1.0 - f) + self.line[i1][side] * f;
            self.low[side] += (y - self.low[side]) * a;
            self.cut[side] += (self.low[side] - self.cut[side]) * c;
            let e = self.low[side] - self.cut[side];
            // No denormals in a long trail fading out.
            let into = x[side] + e * feedback;
            self.line[self.at][side] = if into.abs() < 1e-20 { 0.0 } else { into };
            out[side] = e;
        }
        self.at = (self.at + 1) % LONGEST;
        out
    }
}

/// An echo's words for one sample: how loud, how far apart (beats), the
/// feedback, the tone.
pub(super) type Words = [f32; ECHO.len()];

/// One of `ECHO`'s words as the desk applies it: the song's own value, the
/// game's over it (`Knob`) gliding sample by sample.
#[derive(Clone, Copy, Debug)]
struct EchoWord {
    now: f32,
    to: f32,
    step: f32,
    asked: (u32, u32, u32, u32),
}

impl EchoWord {
    fn at(v: f32) -> Self {
        Self { now: v, to: v, step: 0.0, asked: (0, 0, 0, 0) }
    }

    /// Towards what `k` asks over `own` (the song's), from where it is.
    fn follow(&mut self, k: &super::mix::Knob, own: f32, fresh: bool) {
        let to = if k.on.to > 0.0 { k.value.to } else { own };
        let key = (k.value.asked, k.on.asked, k.value.to.to_bits(), own.to_bits());
        if fresh {
            *self = Self { now: to, to, step: 0.0, asked: key };
            return;
        }
        if key != self.asked {
            let samples = (k.value.left().max(k.on.left()).max(0.005) * SAMPLE_RATE as f32).max(1.0);
            (self.to, self.step, self.asked) = (to, (to - self.now) / samples, key);
        }
    }

    fn next(&mut self) -> f32 {
        let now = self.now;
        if self.now != self.to {
            let n = self.now + self.step;
            self.now = if self.step == 0.0 || (self.step > 0.0) == (n >= self.to) { self.to } else { n };
        }
        now
    }
}

/// A strip's echo as the desk applies it: its words, its unit once made.
struct Sends {
    words: [EchoWord; ECHO.len()],
    unit: Option<Box<Echo>>,
}

impl Sends {
    fn new() -> Self {
        Self { words: ECHO.map(|(_, _, default, _)| EchoWord::at(default)), unit: None }
    }

    /// Follows `strip` over the song's `own` echo (None: none written, its
    /// loudness 0); a unit made where one is heard now or asked.
    fn follow(&mut self, strip: &Strip, own: Option<Words>, fresh: bool) {
        let own = own.unwrap_or_else(|| {
            let mut w = ECHO.map(|(_, _, default, _)| default);
            w[0] = 0.0;
            w
        });
        for (i, word) in self.words.iter_mut().enumerate() {
            word.follow(&strip.echo[i], own[i], fresh);
        }
        if self.unit.is_none() && (own[0] > 0.0 || strip.echoes()) {
            self.unit = Some(Echo::new());
        }
    }

    /// The repeats of `x` for this sample, `beat` samples a beat (heard).
    fn run(&mut self, x: [f32; 2], beat: f32) -> [f32; 2] {
        let [level, time, feedback, tone] = self.words.each_mut().map(|w| w.next());
        let Some(unit) = &mut self.unit else { return [0.0; 2] };
        let [l, r] = unit.next(x, time * beat, feedback, tone);
        [l * level, r * level]
    }
}

/// A bus as the desk applies it.
struct BusLane {
    name: String,
    level: EchoWord,
    pan: EchoWord,
    sends: Sends,
    sum: [f32; 2],
    meter: f32,
}

/// What the song's channels go through after their strips' gains: each
/// one's echo, the buses the game made, and each one's level as it plays.
/// Made and set on the main thread (`follow`); the audio thread only runs
/// it (`route`).
pub(super) struct Desk {
    sums: Box<[[f32; 2]; LETTERS]>,
    sends: Box<[Sends]>,
    own: [Option<Words>; LETTERS],
    buses: Vec<BusLane>,
    bus_of: [Option<u8>; LETTERS],
    meters: Box<[f32; LETTERS]>,
    /// Whether anything goes another way than straight into the song's
    /// sum: then `route` makes the sum, else it is as it always was.
    pub(super) routed: bool,
}

impl Desk {
    /// For a song whose channels write `echoes` (`#echo`): their units made.
    pub(super) fn new(echoes: &[(char, Words)]) -> Self {
        let mut desk = Desk {
            sums: Box::new([[0.0; 2]; LETTERS]),
            sends: (0..LETTERS).map(|_| Sends::new()).collect(),
            own: [None; LETTERS],
            buses: Vec::with_capacity(MOST_BUSES),
            bus_of: [None; LETTERS],
            meters: Box::new([0.0; LETTERS]),
            routed: false,
        };
        desk.write(echoes);
        desk.follow(&Mix::default(), true);
        desk
    }

    /// The song's own echoes, as a song swapped in writes them (no unit
    /// made: a channel's echo comes with the song begun).
    pub(super) fn write(&mut self, echoes: &[(char, Words)]) {
        self.own = [None; LETTERS];
        for (c, w) in echoes {
            if let Some(i) = super::mix::letter_index(*c) {
                self.own[i] = Some(*w);
            }
        }
    }

    /// Follows the game's `mix` (`fresh`: as it is now, no glide). On the
    /// main thread: units and buses are made here.
    pub(super) fn follow(&mut self, mix: &Mix, fresh: bool) {
        for (i, sends) in self.sends.iter_mut().enumerate() {
            sends.follow(&mix.strip(super::mix::letter(i)), self.own[i], fresh);
        }
        let groups: Vec<(&String, &Group)> = mix.buses.iter().take(MOST_BUSES).collect();
        self.buses.retain(|b| groups.iter().any(|(n, _)| **n == b.name));
        for (name, group) in &groups {
            let at = match self.buses.iter().position(|b| &b.name == *name) {
                Some(at) => at,
                None => {
                    self.buses.push(BusLane { name: name.to_string(), level: EchoWord::at(1.0), pan: EchoWord::at(0.0), sends: Sends::new(), sum: [0.0; 2], meter: 0.0 });
                    self.buses.len() - 1
                }
            };
            let b = &mut self.buses[at];
            let s = &group.strip;
            let level = super::mix::Knob { set: Some(0.0), value: s.level, on: super::mix::Glide::still(1.0) };
            let pan = super::mix::Knob { set: Some(0.0), value: s.pan, on: super::mix::Glide::still(1.0) };
            b.level.follow(&level, 1.0, fresh);
            b.pan.follow(&pan, 0.0, fresh);
            b.sends.follow(s, None, fresh);
        }
        self.buses.sort_by(|a, b| a.name.cmp(&b.name));
        self.bus_of = [None; LETTERS];
        for (b, (_, group)) in groups.iter().enumerate() {
            for c in &group.channels {
                if let Some(i) = super::mix::letter_index(*c)
                    && self.bus_of[i].is_none()
                {
                    self.bus_of[i] = Some(b as u8);
                }
            }
        }
        self.routed = !self.buses.is_empty() || self.sends.iter().any(|s| s.unit.is_some());
    }

    /// Channel `strip`'s frame `x`, after its strip's gains.
    #[inline]
    pub(super) fn add(&mut self, strip: u8, [l, r]: [f32; 2]) {
        let s = &mut self.sums[strip as usize];
        (s[0], s[1]) = (s[0] + l, s[1] + r);
    }

    /// This sample's channels through their echoes and buses into one
    /// frame, `beat` samples a beat as heard (made only while `routed`;
    /// else the meters alone); the sums emptied for the next.
    pub(super) fn route(&mut self, beat: f32) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        for b in &mut self.buses {
            b.sum = [0.0; 2];
        }
        for i in 0..LETTERS {
            let mut x = self.sums[i];
            self.sums[i] = [0.0; 2];
            if self.routed {
                if self.sends[i].unit.is_some() {
                    let [l, r] = self.sends[i].run(x, beat);
                    x = [x[0] + l, x[1] + r];
                }
                match self.bus_of[i] {
                    Some(b) => {
                        let s = &mut self.buses[b as usize].sum;
                        (s[0], s[1]) = (s[0] + x[0], s[1] + x[1]);
                    }
                    None => (out[0], out[1]) = (out[0] + x[0], out[1] + x[1]),
                }
            }
            let m = &mut self.meters[i];
            *m = (x[0].abs().max(x[1].abs())).max(*m * METER_FALL);
        }
        for b in &mut self.buses {
            let (level, pan) = (b.level.next(), b.pan.next());
            let mut x = [b.sum[0] * level * (1.0 - pan).min(1.0), b.sum[1] * level * (1.0 + pan).min(1.0)];
            if b.sends.unit.is_some() {
                let [l, r] = b.sends.run(x, beat);
                x = [x[0] + l, x[1] + r];
            }
            b.meter = (x[0].abs().max(x[1].abs())).max(b.meter * METER_FALL);
            (out[0], out[1]) = (out[0] + x[0], out[1] + x[1]);
        }
        out
    }

    /// Each channel's level (of `names`) and each bus's, as they play now:
    /// the last peaks, falling.
    pub(super) fn levels(&self, names: &[char]) -> Vec<(String, f32)> {
        let channels = names.iter().filter_map(|c| Some((c.to_string(), self.meters[super::mix::letter_index(*c)?])));
        channels.chain(self.buses.iter().map(|b| (b.name.clone(), b.meter))).collect()
    }
}
