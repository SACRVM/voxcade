//! The words of sound, in one register: what each word a sound file
//! (`sounds/NAME.toml`, `audio::sound`) or an MML instrument (`@lead square
//! duty=0.5 ...`, `audio::music`) knows means, in which unit, the values it
//! takes and what it is unless written. One vocabulary for both: a word
//! both know means the same in both, in the same unit (test
//! `a_word_means_the_same_in_a_sound_and_an_instrument`), so a maker who
//! learnt one has learnt the other. The sound reader's messages come from
//! here, and the editors' help will.

/// What a word's value is counted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Seconds,
    Hz,
    /// Steps of the scale: 12 an octave, -12 an octave down.
    Semitones,
    /// A part of a whole, 0 to 1 (a level, a depth, a volume).
    Share,
    /// One of a few words (`wave = "square"`).
    Choice,
    /// true or false.
    YesNo,
    /// Semitone steps as a list, `0,4,7`.
    SemitoneList,
    /// Loudness against loudness: 6 is about twice as loud a wave.
    Decibels,
    /// A whole number of bits.
    Bits,
    /// A note, a letter and an octave: c4, f#3, b-2.
    Note,
    /// A name: a file's without its ending.
    Name,
    /// A whole number of things (oscillators).
    Count,
    /// Beats of the song: 1 a beat, 0.5 half of one.
    Beats,
}

impl Unit {
    /// The unit as a word after a number ("seconds", "Hz"), or nothing.
    pub fn after_number(self) -> &'static str {
        match self {
            Unit::Seconds => " seconds",
            Unit::Hz => " Hz",
            Unit::Semitones => " semitones",
            Unit::Decibels => " dB",
            Unit::Bits => " bits",
            Unit::Beats => " beats",
            _ => "",
        }
    }
}

/// What a word means in one of the two readers.
#[derive(Clone, Copy, Debug)]
pub struct Use {
    pub unit: Unit,
    /// Plain English, for people who do not know the engine.
    pub meaning: &'static str,
    /// The values it takes (numbers), lowest and highest; a value outside
    /// is refused, in a sound file and in an MML instrument alike.
    pub range: Option<(f64, f64)>,
    /// What it is when not written, as it would be written.
    pub default: &'static str,
}

pub struct Word {
    pub name: &'static str,
    /// In a sound file, if a word there.
    pub sound: Option<Use>,
    /// In an MML instrument, if a word there.
    pub mml: Option<Use>,
}

const fn sound(unit: Unit, range: Option<(f64, f64)>, default: &'static str, meaning: &'static str) -> Option<Use> {
    Some(Use { unit, meaning, range, default })
}

const fn mml(unit: Unit, range: Option<(f64, f64)>, default: &'static str, meaning: &'static str) -> Option<Use> {
    Some(Use { unit, meaning, range, default })
}

/// Pitches a sound starts, ends and filters at: the range of hearing.
pub const PITCHES: (f64, f64) = (20.0, 20_000.0);
/// Times within a sound: up to the longest sound (`synth::LONGEST`).
const TIMES: Option<(f64, f64)> = Some((0.0, super::synth::LONGEST as f64));

/// Times within a song's instrument: up to ten minutes (a riser over
/// sixteen bars, a sweep over a whole break; a sound file keeps
/// `synth::LONGEST`). In a song they may be written in its beats or bars,
/// `cutoff_time=8bars`.
const SONG_TIMES: Option<(f64, f64)> = Some((0.0, 600.0));

use Unit::*;

/// Every word, a sound's in the order a sound file is written.
pub const WORDS: &[Word] = &[
    Word {
        name: "wave",
        sound: sound(Choice, None, "square", "the oscillator's wave: square, saw, triangle, sine or noise; pulse is square"),
        mml: mml(Choice, None, "square", "the same waves, written as a bare word: @lead square ...; or voice or singer, which sing the text in quotes before each note (singer the clearer); or sample, which plays a recording of the game's samples/ (name=...)"),
    },
    Word {
        name: "freq",
        sound: sound(Hz, Some(PITCHES), "440", "the pitch at the start; for noise how fast it changes, higher is brighter"),
        mml: mml(Hz, Some(PITCHES), "the note's", "a pitch the instrument always plays, whatever the note: drums"),
    },
    Word {
        name: "sweep",
        sound: sound(Semitones, Some((-120.0, 120.0)), "0", "how far the pitch slides over the whole sound, evenly: -12 an octave down"),
        mml: mml(Semitones, Some((-120.0, 120.0)), "0", "how far each note's pitch slides, over sweep_time"),
    },
    Word {
        name: "duty",
        sound: sound(Share, Some((0.01, 0.99)), "0.5", "how much of a square wave's turn is high: 0.5 hollow, less thin and nasal"),
        mml: mml(Share, Some((0.05, 0.95)), "0.5", "the same, from 0.05 to 0.95"),
    },
    Word {
        name: "attack",
        sound: sound(Seconds, TIMES, "0", "fading in from silence to full volume"),
        mml: mml(Seconds, SONG_TIMES, "0.004", "from silence to the peak at a note's start"),
    },
    Word {
        name: "hold",
        sound: sound(Seconds, TIMES, "0.1", "time at full volume after the attack"),
        mml: mml(Seconds, SONG_TIMES, "0", "how long the level holds full after the attack, before the decay: a hat's or clap's plateau"),
    },
    Word {
        name: "decay",
        sound: sound(Seconds, TIMES, "0.2", "fading from full volume to silence at the end, 0.005 at least"),
        mml: mml(Seconds, SONG_TIMES, "0.1", "from the peak down to the sustain level, where the note stays until released (in a sound file decay is the fade to silence)"),
    },
    Word {
        name: "punch",
        sound: sound(Share, Some((0.0, 1.0)), "0", "extra loudness at the start of the hold, falling away"),
        mml: None,
    },
    Word {
        name: "vibrato",
        sound: sound(Share, Some((0.0, 1.0)), "0", "how far the pitch wobbles, a share of it; 0.01 is gentle"),
        mml: mml(Share, Some((0.0, 1.0)), "0", "the same wobble on every note"),
    },
    Word {
        name: "vibrato_speed",
        sound: sound(Hz, Some((0.0, 50.0)), "6", "how often the pitch wobbles in a second"),
        mml: mml(Hz, Some((0.0, 50.0)), "6", "the same"),
    },
    Word {
        name: "jump",
        sound: sound(Semitones, Some((-48.0, 48.0)), "0", "the pitch jumps by this many semitones once, at jump_at; a coin: 5, a fourth"),
        mml: None,
    },
    Word {
        name: "jump_at",
        sound: sound(Seconds, TIMES, "0", "when the pitch jumps, from the sound's start"),
        mml: None,
    },
    Word {
        name: "lowpass",
        sound: sound(Hz, Some(PITCHES), "none", "a gentle filter: above this pitch it grows quieter, for rumble and muffling"),
        mml: mml(Hz, Some(PITCHES), "none", "the same gentle filter, fixed"),
    },
    Word {
        name: "lowpass_end",
        sound: sound(Hz, Some(PITCHES), "lowpass", "where the filter has slid to at the end, from lowpass"),
        mml: None,
    },
    Word {
        name: "volume",
        sound: sound(Share, Some((0.0, 1.0)), "0.5", "how loud, 1 full scale"),
        mml: mml(Share, Some((0.0, 4.0)), "0.5", "how loud the instrument (or this layer) plays; above 1 louder than full scale, for a layer that must stand out (a kick's click)"),
    },
    Word {
        name: "silent",
        sound: sound(YesNo, None, "false", "true: no sound at all, silencing one the engine or the ready-made rules bring"),
        mml: None,
    },
    // MML's own.
    Word { name: "sustain", sound: None, mml: mml(Share, Some((0.0, 1.0)), "0.7", "the level a held note stays at after the decay") },
    Word { name: "release", sound: None, mml: mml(Seconds, SONG_TIMES, "0.08", "fading to silence after the note is let go") },
    Word { name: "vibrato_delay", sound: None, mml: mml(Seconds, SONG_TIMES, "0", "how long a note plays before it wobbles") },
    Word { name: "arp", sound: None, mml: mml(SemitoneList, None, "none", "semitone steps a note cycles through, fast; 0,4,7 a major chord") },
    Word { name: "arp_speed", sound: None, mml: mml(Hz, Some((0.0, 1000.0)), "50", "steps of arp in a second") },
    Word { name: "sweep_time", sound: None, mml: mml(Seconds, SONG_TIMES, "attack + decay", "how long the sweep takes") },
    Word { name: "pwm", sound: None, mml: mml(Share, Some((0.0, 0.5)), "0", "how far the duty wobbles") },
    Word { name: "pwm_speed", sound: None, mml: mml(Hz, Some((0.0, 50.0)), "1", "how often the duty wobbles") },
    Word { name: "filter", sound: None, mml: mml(Choice, None, "none", "the SID's filter: lowpass, bandpass or highpass") },
    Word { name: "cutoff", sound: None, mml: mml(Hz, Some((20.0, 20_000.0)), "1000", "where the SID filter cuts") },
    Word { name: "cutoff_end", sound: None, mml: mml(Hz, Some((20.0, 20_000.0)), "none", "where the cutoff slides to on every note") },
    Word { name: "cutoff_time", sound: None, mml: mml(Seconds, SONG_TIMES, "attack + decay", "how long the cutoff slides") },
    Word { name: "resonance", sound: None, mml: mml(Share, Some((0.0, 1.0)), "0", "how much the filter rings at its cutoff") },
    Word { name: "sidechain", sound: None, mml: mml(Share, Some((0.0, 1.0)), "0", "how far this instrument's notes duck the other channels") },
    Word { name: "sidechain_release", sound: None, mml: mml(Seconds, SONG_TIMES, "0.2", "how long the others take to come back") },
    Word { name: "duck", sound: None, mml: mml(Share, Some((0.0, 1.0)), "0", "how far this instrument follows the ducking (0: not at all; 1 to duck fully under a sidechain)") },
    Word { name: "consonants", sound: None, mml: mml(Decibels, Some((-24.0, 12.0)), "0", "a voice's consonants against its vowels: their hiss, bursts and breath louder or softer; only a voice takes it") },
    Word { name: "drive", sound: None, mml: mml(Decibels, Some((0.0, 36.0)), "0", "how hard the sound is pushed into a soft clipper before the filters: 0 leaves it clean, 12 rough, 20 a megaphone's shout") },
    Word { name: "drive_end", sound: None, mml: mml(Decibels, Some((0.0, 36.0)), "none", "where drive slides to on every note, evenly in dB: 18 to 3 a kick that strikes hard and dies away clean; with it the clipper works the whole note, 0 dB a gentle rounding, not clean") },
    Word { name: "drive_time", sound: None, mml: mml(Seconds, SONG_TIMES, "attack + decay", "how long the drive slides") },
    Word { name: "crush_rate", sound: None, mml: mml(Hz, Some((100.0, 44_100.0)), "none", "a bit crusher: the sound held at this rate, as an early sampler played it; 6000 the speech of old games") },
    Word { name: "crush_bits", sound: None, mml: mml(Bits, Some((1.0, 16.0)), "none", "a bit crusher: the sound rounded to this many bits, after the envelope; 4 a grainy 8-bit voice") },
    Word { name: "pitch_start", sound: None, mml: mml(Hz, Some(PITCHES), "none", "the pitch each note begins at, falling fast to the note's own, evenly in Hz: a drum's thump; not with sweep") },
    Word { name: "pitch_decay", sound: None, mml: mml(Seconds, Some((0.001, 2.0)), "0.02", "how fast the pitch falls from pitch_start: in this time it has gone about two thirds of the way") },
    Word { name: "pitch_mid", sound: None, mml: mml(Hz, Some(PITCHES), "none", "a second stage of the fall from pitch_start: fast towards this pitch (over pitch_decay), slowly from it to the note's own (over pitch_mid_decay), as a drum machine's kick; with pitch_start") },
    Word { name: "pitch_mid_decay", sound: None, mml: mml(Seconds, Some((0.001, 2.0)), "0.05", "how fast the slow stage falls from pitch_mid to the note's pitch: in this time about two thirds of the way") },
    Word { name: "oneshot", sound: None, mml: mml(YesNo, None, "no", "yes: attack, hold and decay play through however short the note is written, the release after them: a drum as long as itself, at any tempo") },
    Word { name: "pitched", sound: None, mml: mml(YesNo, None, "no", "yes: noise held at the note's pitch, a comb of its harmonics (as noise was before); no: white noise, or as fast as freq says") },
    Word { name: "aliased", sound: None, mml: mml(YesNo, None, "no", "yes: a square, pulse or saw as drawn, its highs folding back into metal (an old chip's); no: band-limited, clean") },
    Word { name: "wait", sound: None, mml: mml(Seconds, Some((0.0, 2.0)), "0", "how long after the note's start this line (or layer) begins: a flam inside one instrument") },
    Word { name: "repeat", sound: None, mml: mml(Count, Some((1.0, 16.0)), "1", "how many times the envelope starts, repeat_gap apart, the last one ringing out: a clap's bursts") },
    Word { name: "repeat_gap", sound: None, mml: mml(Seconds, Some((0.001, 1.0)), "0.01", "how far apart the repeats start: 0.008 to 0.012 a clap") },
    Word { name: "low_shelf", sound: None, mml: mml(Decibels, Some((-24.0, 24.0)), "0", "the lows of this line (or layer) raised or lowered, below low_shelf_freq") },
    Word { name: "low_shelf_freq", sound: None, mml: mml(Hz, Some(PITCHES), "200", "where low_shelf begins") },
    Word { name: "high_shelf", sound: None, mml: mml(Decibels, Some((-24.0, 24.0)), "0", "the highs of this line (or layer) raised or lowered, above high_shelf_freq: a click lifted without the body") },
    Word { name: "high_shelf_freq", sound: None, mml: mml(Hz, Some(PITCHES), "3000", "where high_shelf begins") },
    Word { name: "glide", sound: None, mml: mml(Seconds, Some((0.0, 2.0)), "0.06", "how long a slide takes to reach its pitch (c8&e8, a tie to another pitch: held on, not struck again), evenly in octaves; 0 a jump without striking") },
    Word { name: "name", sound: None, mml: mml(Name, None, "none", "the recording the wave sample plays: its file in samples/ without the ending, name=thump for samples/thump.wav; the wave sample needs one") },
    Word { name: "map", sound: None, mml: mml(Name, None, "none", "a set of recordings the wave sample plays by note, in place of name: map=bass_ plays samples/bass_e1.wav, bass_a1.wav and the like, each note the nearest one's, faster or slower to its pitch; _v1, _v2 in a name are velocity layers (v softest to loudest), _1, _2 takes played in turn") },
    Word { name: "root", sound: None, mml: mml(Note, None, "c4", "the note at which a sample plays at its own speed: a higher note plays it faster and shorter, a lower one slower and longer") },
    Word { name: "start", sound: None, mml: mml(Seconds, TIMES, "0", "where in its recording a sample begins, seconds from the recording's start") },
    Word { name: "end", sound: None, mml: mml(Seconds, TIMES, "the recording's end", "where in its recording a sample stops, seconds from the recording's start, after start") },
    Word { name: "loop", sound: None, mml: mml(YesNo, None, "no", "yes: a sample's stretch, start to end, goes round while the note sounds, a few milliseconds faded across the seam") },
    Word { name: "reverse", sound: None, mml: mml(YesNo, None, "no", "yes: a sample plays backwards, from its end to its start") },
    Word { name: "stereo", sound: None, mml: mml(YesNo, None, "no", "yes: a stereo recording plays its two sides as they are, its width kept (a double-tracked guitar, a room), the channel's pan then moving the balance; no: both sides added, placed by the pan as any note. Not with drive, a filter, a shelf, the crusher or layers") },
    Word { name: "curve", sound: None, mml: mml(Choice, None, "linear", "how decay and release fall: linear, a straight line, or exp, as a drum dies away, their time then the fall to -60 dB") },
    Word { name: "unison", sound: None, mml: mml(Count, Some((1.0, 7.0)), "1", "how many oscillators play each note together, spread evenly over detune: thick pads and fat basses; a square, saw, triangle or sine only") },
    Word { name: "lfo_speed", sound: None, mml: mml(Hz, Some((0.01, 50.0)), "5", "how often the LFO turns in a second, from each note's start: what lfo_cutoff and lfo_volume move by") },
    Word { name: "lfo_beats", sound: None, mml: mml(Beats, Some((0.0625, 64.0)), "none", "in place of lfo_speed: one turn of the LFO lasts so many of the song's beats, on the song's beat wherever a note begins and with the game's tempo; 0.5 a wobble each eighth") },
    Word { name: "lfo_wave", sound: None, mml: mml(Choice, None, "sine", "the LFO's wave: sine, triangle, square, saw (falling, a pump) or noise (a new random value each turn)") },
    Word { name: "lfo_cutoff", sound: None, mml: mml(Semitones, Some((0.0, 60.0)), "0", "how far the LFO moves the filter's cutoff up and down: 24 two octaves each way, a wobble; the line needs a filter") },
    Word { name: "lfo_volume", sound: None, mml: mml(Share, Some((0.0, 1.0)), "0", "how far the LFO takes the volume down at its lowest, never up: 1 to silence, a tremolo") },
    Word { name: "intervals", sound: None, mml: mml(SemitoneList, None, "none", "semitones above the note that sound with it, summed before the line's drive: 0,7,12 a power chord driven as one, as an amp drives a guitar's chord; a square, saw, triangle or sine only, not with unison") },
    Word { name: "detune", sound: None, mml: mml(Semitones, Some((0.0, 1.0)), "0.1", "how far the outermost unison oscillators lie from the note, below and above it") },
];

/// Names a sound once had (in `c.sounds`), and what says it now.
pub const RENAMED: &[(&str, &str)] = &[
    ("sustain", "hold (seconds at full volume; sustain is a level in MML instruments)"),
    ("freq_end", "sweep (semitones the pitch slides, -12 an octave down; freq_end was the end pitch in Hz)"),
    ("arp", "jump (semitones the pitch jumps, 5 a fourth; arp was a factor)"),
    ("arp_at", "jump_at"),
];

pub fn word(name: &str) -> Option<&'static Word> {
    WORDS.iter().find(|w| w.name == name)
}

/// The words of a sound file.
pub fn sound_words() -> impl Iterator<Item = (&'static str, &'static Use)> {
    WORDS.iter().filter_map(|w| Some((w.name, w.sound.as_ref()?)))
}

/// The word meant, when `name` is one or two letters off a word of
/// `among`.
pub fn near<'a>(name: &str, among: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    among.map(|w| (distance(name, w), w)).filter(|(d, _)| *d <= 2).min_by_key(|(d, _)| *d).map(|(_, w)| w)
}

/// The word of `among` nearest to `name`, however far (the first of
/// those as near); None when `among` is empty.
pub fn nearest<'a>(name: &str, among: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    among.map(|w| (distance(name, w), w)).min_by_key(|(d, _)| *d).map(|(_, w)| w)
}

/// Letters to change, add or take away to make one word the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (last + (ca != *cb) as usize).min(row[j] + 1).min(here + 1);
            last = here;
        }
    }
    row[b.len()]
}

/// "from 0 to 10 seconds": a word's range in words.
pub fn range_words(u: &Use) -> String {
    match u.range {
        Some((lo, hi)) => format!("from {lo} to {hi}{}", u.unit.after_number()),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One vocabulary: a word a sound file and an MML instrument both know
    /// is counted in the same unit in both; and the register holds exactly
    /// the words each reader takes.
    #[test]
    fn a_word_means_the_same_in_a_sound_and_an_instrument() {
        for w in WORDS {
            if let (Some(s), Some(m)) = (&w.sound, &w.mml) {
                assert!(s.unit == m.unit, "{}: {:?} in a sound, {:?} in MML", w.name, s.unit, m.unit);
            }
            assert!(w.sound.is_some() || w.mml.is_some(), "{} is a word of neither", w.name);
        }
        let mut names: Vec<&str> = WORDS.iter().map(|w| w.name).collect();
        names.sort();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count, "a word twice in the register");
        // The words MML's reader takes: its options' arms, the waves as
        // the word `wave`.
        let source = include_str!("music/parse.rs");
        let body = &source[source.find("fn parse_instrument").unwrap()..source.find("fn expand").unwrap()];
        let mut taken: Vec<&str> = Vec::new();
        for line in body.lines().filter(|l| l.starts_with("            \"")) {
            for word in line.split("=>").next().unwrap().split('|') {
                let word = word.trim().trim_matches('"');
                taken.push(if crate::audio::Wave::ALL.iter().any(|(n, _)| *n == word) || ["pulse", "voice", "sample"].contains(&word) { "wave" } else { word });
            }
        }
        taken.sort();
        taken.dedup();
        let in_register: Vec<&str> = {
            let mut v: Vec<&str> = WORDS.iter().filter(|w| w.mml.is_some()).map(|w| w.name).collect();
            v.sort();
            v
        };
        assert_eq!(taken, in_register, "MML's options and the register's MML words");
        // Every word the register gives MML, MML takes.
        for w in WORDS.iter().filter(|w| w.mml.is_some() && w.name != "wave") {
            let value = match w.name {
                "arp" => "0,4,7".to_string(),
                "intervals" => "0,7,12".to_string(),
                "filter" => "lowpass".to_string(),
                "curve" => "exp".to_string(),
                "lfo_wave" => "triangle".to_string(),
                "name" => "thump".to_string(),
                "map" => "thump".to_string(),
                "root" => "f#3".to_string(),
                "loop" | "reverse" | "stereo" | "oneshot" | "pitched" | "aliased" => "yes".to_string(),
                // A value inside the word's range (MML refuses the rest).
                _ => match w.mml.as_ref().and_then(|u| u.range) {
                    Some((lo, hi)) if lo > 1.0 || hi < 1.0 => ((lo + hi) / 2.0).to_string(),
                    _ => "1".to_string(),
                },
            };
            // A voice's own word on a voice, singing; a sample's on a sample.
            let (wave, note) = match w.name {
                "consonants" => ("voice ", "\"l a\" c"),
                "name" | "map" => ("sample ", "c"),
                "root" | "start" | "end" | "loop" | "reverse" | "stereo" => ("sample name=thump ", "c"),
                // The LFO's cutoff moves a filter, which the line needs.
                "lfo_cutoff" => ("filter=lowpass ", "c"),
                // The pitch's second stage after its start; noise's pitch on noise.
                "pitch_mid" => ("pitch_start=900 ", "c"),
                "pitched" => ("noise ", "c"),
                _ => ("", "c"),
            };
            crate::audio::music::parse(&format!("@x {wave}{}={value}\nA: {note}", w.name)).unwrap_or_else(|e| panic!("{}: {e:#}", w.name));
        }
        // Renamed words are no words of a sound any more.
        for (old, _) in RENAMED {
            assert!(word(old).is_none_or(|w| w.sound.is_none()), "{old} is still a sound's word");
        }
    }

    /// A slip of a letter or two finds the word meant.
    #[test]
    fn a_near_word_is_found() {
        let words = || sound_words().map(|(n, _)| n);
        assert_eq!(near("frq", words()), Some("freq"));
        assert_eq!(near("hlod", words()), Some("hold"));
        assert_eq!(near("wav", words()), Some("wave"));
        assert_eq!(near("vibratospeed", words()), Some("vibrato_speed"));
        assert_eq!(near("loudness", words()), None);
    }
}
