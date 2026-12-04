//! The words that make drums hit as a drum machine's: a layer louder than
//! full scale, an envelope that holds and plays as one shot, a pitch that
//! falls in two stages, white noise, a line that waits and repeats, shelves
//! on a line, and band-limited squares and saws.

use super::*;
use crate::audio::SAMPLE_RATE;

const SR: f32 = SAMPLE_RATE as f32;

/// Mono samples of a song (the left channel).
fn play(text: &str, seconds: f32) -> Vec<f32> {
    let out = player::Player::new(parse(text).unwrap(), 1.0).render(Some(seconds));
    out.iter().step_by(2).copied().collect()
}

fn rms(s: &[f32], from: f32, to: f32) -> f32 {
    let part = &s[(from * SR) as usize..(to * SR) as usize];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// Upward zero crossings a second between two times: the pitch of a tone.
fn pitch(s: &[f32], from: f32, to: f32) -> f32 {
    let part = &s[(from * SR) as usize..(to * SR) as usize];
    part.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f32 / (to - from)
}

/// The level at `hz` (Goertzel) between two times.
fn at_hz(s: &[f32], hz: f32, from: f32, to: f32) -> f32 {
    let part = &s[(from * SR) as usize..(to * SR) as usize];
    let k = 2.0 * libm::cosf(std::f32::consts::TAU * hz / SR);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for x in part {
        (a, b) = (x + k * a - b, a);
    }
    libm::sqrtf(a * a + b * b - k * a * b) / part.len() as f32
}

/// A layer's volume above 1 stands out over the rest.
#[test]
fn a_layer_louder_than_full_scale() {
    let at = |v: &str| rms(&play(&format!("#tempo 120\n@k sine sustain=1\n+ sine freq=3000 sustain=1 volume={v}\nA: @k o2 c1\n"), 0.5), 0.1, 0.4);
    assert!(at("2.5") > at("1") * 1.8, "{} against {}", at("2.5"), at("1"));
}

/// HOLD: full level after the attack for its time, then the decay; with
/// ONESHOT a note written short plays its whole envelope.
#[test]
fn an_envelope_holds_and_plays_as_one_shot() {
    let held = play("#tempo 120\n@h sine freq=1000 attack=0.001 hold=0.1 decay=0.05 sustain=0 release=0.005\nA: @h c4\n", 0.4);
    let plain = play("#tempo 120\n@h sine freq=1000 attack=0.001 decay=0.05 sustain=0 release=0.005\nA: @h c4\n", 0.4);
    assert!((rms(&held, 0.07, 0.095) / rms(&held, 0.01, 0.03) - 1.0).abs() < 0.05, "flat through the hold");
    assert!(rms(&plain, 0.07, 0.095) < rms(&plain, 0.01, 0.03) * 0.5, "falling without it");
    assert!(rms(&held, 0.2, 0.3) < 1e-4, "gone after hold and decay");
    // A sixty-fourth (31 ms) against a 300 ms decay.
    let shot = play("#tempo 120\n@d sine freq=200 attack=0.001 decay=0.3 sustain=0 release=0.01 oneshot=yes\nA: @d c64 r2\n", 0.5);
    let cut = play("#tempo 120\n@d sine freq=200 attack=0.001 decay=0.3 sustain=0 release=0.01\nA: @d c64 r2\n", 0.5);
    assert!(rms(&shot, 0.12, 0.18) > 0.05 && rms(&cut, 0.12, 0.18) < 1e-4, "one shot rings {}, written short stops {}", rms(&shot, 0.12, 0.18), rms(&cut, 0.12, 0.18));
}

/// PITCH_MID: fast from the start to the middle, slowly from there: at
/// 10 to 50 ms well above where one stage has fallen to.
#[test]
fn a_pitch_falls_in_two_stages() {
    let kick = |mid: &str| play(&format!("#tempo 120\n@k sine freq=50 pitch_start=600 pitch_decay=0.004 {mid} sustain=1\nA: @k c2\n"), 0.6);
    let (two, one) = (kick("pitch_mid=200 pitch_mid_decay=0.05"), kick(""));
    assert!(pitch(&two, 0.01, 0.05) > 110.0 && pitch(&one, 0.01, 0.05) < 75.0, "two stages {} Hz, one {} Hz", pitch(&two, 0.01, 0.05), pitch(&one, 0.01, 0.05));
    assert!((pitch(&two, 0.3, 0.55) - 50.0).abs() < 6.0, "down to the note's in the end: {}", pitch(&two, 0.3, 0.55));
}

/// Noise is white unless held at the note's pitch (`pitched=yes`): no
/// sample alike its neighbour, where held at c4 nearly all are.
#[test]
fn noise_is_white_unless_pitched() {
    let like = |s: &[f32]| {
        let p = &s[(0.1 * SR) as usize..(0.4 * SR) as usize];
        p.windows(2).map(|w| w[0] * w[1]).sum::<f32>() / p.iter().map(|x| x * x).sum::<f32>()
    };
    let white = play("#tempo 120\n@n noise sustain=1\nA: @n o4 c1\n", 0.5);
    let pitched = play("#tempo 120\n@n noise pitched=yes sustain=1\nA: @n o4 c1\n", 0.5);
    assert!(like(&white).abs() < 0.1 && like(&pitched) > 0.9, "white {} pitched {}", like(&white), like(&pitched));
}

/// WAIT and REPEAT: a line begins after its wait; its envelope starts
/// again REPEAT_GAP apart, as a clap's bursts.
#[test]
fn a_line_waits_and_repeats() {
    let waited = play("#tempo 120\n@w sine freq=1000 wait=0.1 sustain=1\nA: @w c2\n", 0.3);
    assert!(rms(&waited, 0.0, 0.095) < 1e-5 && rms(&waited, 0.12, 0.2) > 0.1);
    let clap = play("#tempo 120\n@c sine freq=3000 attack=0.0005 decay=0.003 sustain=0 release=0.001 repeat=3 repeat_gap=0.012 oneshot=yes\nA: @c c4\n", 0.1);
    for burst in 0..3 {
        let at = burst as f32 * 0.012;
        assert!(rms(&clap, at, at + 0.002) > rms(&clap, at + 0.006, at + 0.011) * 4.0, "burst {burst} stands out of the gap after it");
    }
}

/// HIGH_SHELF raises the highs of its line alone.
#[test]
fn a_shelf_on_a_line() {
    let lifted = play("#tempo 120\n@k sine freq=100 sustain=1\n+ noise sustain=1 volume=0.2 high_shelf=12 high_shelf_freq=4000\nA: @k c1\n", 0.5);
    let flat = play("#tempo 120\n@k sine freq=100 sustain=1\n+ noise sustain=1 volume=0.2\nA: @k c1\n", 0.5);
    assert!(at_hz(&lifted, 10_000.0, 0.1, 0.4) > at_hz(&flat, 10_000.0, 0.1, 0.4) * 2.5, "the highs up");
    assert!((at_hz(&lifted, 100.0, 0.1, 0.4) / at_hz(&flat, 100.0, 0.1, 0.4) - 1.0).abs() < 0.1, "the body as it was");
}

/// A square of 3 kHz band-limited: its 13th harmonic (39 kHz) no longer
/// folds back to 5.1 kHz; as drawn (`aliased=yes`) it does.
#[test]
fn squares_are_band_limited() {
    let clean = play("#tempo 120\n@s square freq=3000 sustain=1\nA: @s c1\n", 0.5);
    let drawn = play("#tempo 120\n@s square freq=3000 sustain=1 aliased=yes\nA: @s c1\n", 0.5);
    let (c, d) = (at_hz(&clean, 5100.0, 0.1, 0.4), at_hz(&drawn, 5100.0, 0.1, 0.4));
    assert!(c < d * 0.3, "folded back: band-limited {c}, drawn {d}");
    assert!((at_hz(&clean, 3000.0, 0.1, 0.4) / at_hz(&drawn, 3000.0, 0.1, 0.4) - 1.0).abs() < 0.05, "the note itself as loud");
}
