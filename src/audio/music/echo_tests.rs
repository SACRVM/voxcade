//! The echo, the buses and the levels (`echo::Desk`): a click comes back
//! on the song's beats, quieter and darker each time; the game turns an
//! echo on while the song plays; a bus sums its channels through one echo;
//! each channel's and bus's level is measured as it plays.

use super::*;
use crate::audio::SAMPLE_RATE;

const SR: usize = SAMPLE_RATE as usize;

/// A short click on channel A at the song's start, at 120 beats a minute
/// (a beat half a second), and on B half a beat later.
const CLICKS: &str = "#tempo 120\n@k square attack=0 decay=0.004 sustain=0 release=0\nA: @k o5 c16 r16 r8 r4 r2 r1 r1\nB: @k o5 r8 c16 r16 r4 r2 r1 r1\n";

/// `song` played for `seconds`, its mix `mix` from the start: the left
/// side, and the player.
fn played(song: &str, seconds: f32, mix: &Mix) -> (Vec<f32>, Player) {
    let mut p = Player::new(parse(song).unwrap(), 1.0);
    p.start_mix(mix);
    let mut out = vec![0.0f32; (seconds * SR as f32) as usize * 2];
    p.mix(&mut out);
    (out.into_iter().step_by(2).collect(), p)
}

/// The loudest sample within `ms` milliseconds after `at` seconds.
fn peak(s: &[f32], at: f32, ms: f32) -> f32 {
    let from = (at * SR as f32) as usize;
    s[from..(from + (ms / 1000.0 * SR as f32) as usize).min(s.len())].iter().fold(0.0f32, |m, x| m.max(x.abs()))
}

/// The game's mix with `letter`'s (a channel or a bus) words turned.
fn with(mut mix: Mix, letter: char, words: &[(&str, f32)]) -> Mix {
    let strip = std::sync::Arc::make_mut(&mut mix.strips).entry(letter).or_default();
    for (w, v) in words {
        assert!(strip.turn(w, Some(*v), 0.0));
    }
    mix
}

#[test]
fn a_click_comes_back_on_the_songs_beats_quieter_each_time() {
    let song = "#echo A echo=0.6 echo_time=1 echo_feedback=0.5 echo_tone=1\n".to_string() + CLICKS;
    let (dry, _) = played(CLICKS, 2.0, &Mix::default());
    let (wet, _) = played(&song, 2.0, &Mix::default());
    let click = peak(&wet, 0.0, 20.0);
    // Nothing between the click and the first repeat a beat later.
    assert!(peak(&wet, 0.3, 150.0) <= peak(&dry, 0.3, 150.0) + 1e-6);
    let (first, second) = (peak(&wet, 0.5, 30.0), peak(&wet, 1.0, 30.0));
    assert!(first > 0.3 * click && first < 0.9 * click, "the first repeat at the echo's level: {first} of {click}");
    assert!(second > 0.1 * first && second < 0.7 * first, "the next one fed back, quieter: {second} after {first}");
    // B's click, half a beat later, has no echo of its own.
    assert!(peak(&wet, 0.75, 30.0) < 1e-4, "B writes no echo");
}

#[test]
fn a_darker_echo_loses_its_highs() {
    let at = |tone: f32| {
        let song = format!("#echo A echo=0.8 echo_time=1 echo_feedback=0 echo_tone={tone}\n{CLICKS}");
        peak(&played(&song, 1.0, &Mix::default()).0, 0.5, 30.0)
    };
    assert!(at(0.0) < 0.6 * at(1.0), "a dark repeat of a click is much smaller: {} against {}", at(0.0), at(1.0));
}

#[test]
fn the_game_turns_an_echo_on_while_the_song_plays_and_it_follows_the_tempo() {
    let mix = with(Mix::default(), 'A', &[("echo", 0.6), ("echo_time", 0.5), ("echo_feedback", 0.0), ("echo_tone", 1.0)]);
    let (wet, p) = played(CLICKS, 1.0, &mix);
    assert!(peak(&wet, 0.25, 20.0) > 0.1 * peak(&wet, 0.0, 20.0), "half a beat on: a quarter second");
    // Its words as asked, read back.
    let strip = mix.strip('A');
    assert_eq!(strip.turned().filter(|(w, _)| w.starts_with("echo")).count(), 4);
    drop(p);
    // At half the tempo the same half beat is half a second.
    let slow = CLICKS.replace("#tempo 120", "#tempo 60");
    let (wet, _) = played(&slow, 1.0, &mix);
    assert!(peak(&wet, 0.25, 20.0) < 1e-4 && peak(&wet, 0.5, 20.0) > 0.0, "the echo's time is in beats");
}

#[test]
fn a_bus_sums_its_channels_through_one_echo_and_every_level_is_measured() {
    let mut mix = Mix::default();
    let mut strip = Strip::default();
    for (w, v) in [("echo", 0.6), ("echo_time", 1.0), ("echo_feedback", 0.0), ("echo_tone", 1.0)] {
        strip.turn(w, Some(v), 0.0);
    }
    std::sync::Arc::make_mut(&mut mix.buses).insert("drums".into(), Group { channels: vec!['A', 'B'], strip });
    let (wet, p) = played(CLICKS, 1.4, &mix);
    // Both clicks come back a beat after themselves, through the bus's echo.
    assert!(peak(&wet, 0.5, 20.0) > 0.1 * peak(&wet, 0.0, 20.0));
    assert!(peak(&wet, 0.75, 20.0) > 0.1 * peak(&wet, 0.25, 20.0));
    let levels = p.levels();
    let level = |name: &str| levels.iter().find(|(n, _)| n == name).map(|(_, l)| *l).unwrap();
    assert!(level("drums") > 0.0 && level("A") > 0.0 && level("B") > 0.0, "{levels:?}");
    // The bus muted: nothing of A and B is heard.
    let mut muted = mix.clone();
    let group = std::sync::Arc::make_mut(&mut muted.buses).get_mut("drums").unwrap();
    group.strip.level.ask(0.0, 0.0);
    let (silent, _) = played(CLICKS, 0.5, &muted);
    assert!(peak(&silent, 0.01, 400.0) < 1e-6);
}

#[test]
fn a_song_without_echoes_or_buses_plays_as_it_always_did() {
    // The meters measure, nothing else changes: byte for byte as the pins
    // (`the_instruments_play_as_pinned`) hold every older song.
    let (a, p) = played(CLICKS, 0.5, &Mix::default());
    assert!(a.iter().any(|x| *x != 0.0));
    assert!(p.levels().iter().all(|(n, _)| n == "A" || n == "B"));
}

#[test]
fn an_echo_line_is_read_wrong_never() {
    for (line, said) in [
        ("#echo A echo=2\n", "echo is a number from 0 to 1"),
        ("#echo A ecco=0.3\n", "did you mean echo?"),
        ("#echo echo=0.3\n", "names its channels first"),
        ("#echo Z echo=0.3\n", "#echo names channel Z, which plays nothing"),
    ] {
        let e = parse(&format!("{line}{CLICKS}")).unwrap_err();
        assert!(format!("{e:#}").contains(said), "{line}: {e:#}");
    }
}
