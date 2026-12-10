//! The engine's music (`mml-engine`) on the songs of the repository: its
//! library (`music/`), its games' and templates'.

use super::music::shift::{Move, Picked, pick, shift};
use super::music::{Player, Song, parse, read};
use super::SAMPLE_RATE;

const SR: f32 = SAMPLE_RATE as f32;

fn line(text: &str, row: usize) -> Picked {
    let at: usize = text.split('\n').take(row).map(|l| l.len() + 1).sum();
    pick(text, at, at).unwrap_or_else(|| panic!("line {row} is no channel's: {text}"))
}

/// Whether two songs play the same notes, each at the same start, as long.
fn same_notes(a: &Song, b: &Song) -> bool {
    a.plays_like(b)
}

/// Every song parses, the games' and the library's (`music/`), and its
/// channels are equally long (or the short ones fall silent before it
/// starts over).
#[test]
fn the_songs_line_up() {
    fn songs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                songs(&path, out);
            } else if path.extension().is_some_and(|e| e == "mml") {
                out.push(path);
            }
        }
    }
    let mut all = Vec::new();
    songs("games".as_ref(), &mut all);
    songs("music".as_ref(), &mut all);
    assert!(all.len() >= 7, "only {} songs found", all.len());
    for path in all {
        // (A studio reads too: it has no channels to line up.)
        let song = read(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{}: {e:#}", path.display()));
        let total = song.length as f32 / SR;
        for (channel, length) in song.channel_lengths() {
            assert!((length - total).abs() < 0.01, "{}: channel {channel} is {length:.2}s of {total:.2}s", path.display());
        }
    }
}

/// Every voice of More Blood's theme sounds, and the song loops.
#[test]
fn the_theme_plays() {
    let text = std::fs::read_to_string("games/moreblood/music/theme.mml").unwrap();
    let song = parse(&text).unwrap();
    assert!(song.channel_count() >= 3);
    let length = song.length;
    let mut player = Player::new(song, 1.0);
    let mut out = vec![0.0; (length as usize + 2000) * 2];
    player.mix(&mut out);
    let rms = (out.iter().map(|s| s * s).sum::<f32>() / out.len() as f32).sqrt();
    assert!(rms > 0.03, "the theme is nearly silent ({rms})");
    assert!(player.time() < 4000, "the song did not start over");
}

/// Every channel line of every song of the repo (its music, its games'
/// and templates'), moved a semitone up and back down, plays its notes as
/// before; up twelve semitones it plays what an octave up plays. Where a
/// line cannot be moved, it says why (its notes at octave 9, a macro's).
#[test]
fn every_channel_line_of_the_repos_songs_moves_and_comes_back() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    let mut folders = vec![root.join("music")];
    for group in ["games", "templates"] {
        for entry in std::fs::read_dir(root.join(group)).unwrap().flatten() {
            folders.push(entry.path().join("music"));
        }
    }
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "mml") {
                files.push(path);
            }
        }
    }
    files.sort();
    let (mut moved, mut octaves, mut stretches, mut rests, mut refused) = (0, 0, 0, 0, Vec::new());
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        let Ok(song) = parse(&text) else { continue };
        for (row, raw) in text.split('\n').enumerate() {
            let at: usize = text.split('\n').take(row).map(|l| l.len() + 1).sum();
            let Some(picked) = pick(&text, at, at) else { continue };
            let said = format!("{}:{}: {raw}", file.display(), row + 1);
            // Up and back, down and back.
            for k in [1, -1] {
                match shift(&text, &picked, Move::Semitones(k)) {
                    Ok(there) => {
                        let back = shift(&there.text, &line(&there.text, row), Move::Semitones(-k)).unwrap_or_else(|e| panic!("{said}: {k} and back: {e}"));
                        assert!(same_notes(&song, &parse(&back.text).unwrap()), "{said}: {k} and back");
                        moved += 1;
                    }
                    Err(why) if why.starts_with("No notes") => rests += usize::from(k == 1),
                    Err(why) => {
                        assert!(why.contains("octave") || why.contains("macro"), "{said}: {why}");
                        refused.push((said.clone(), why));
                    }
                }
            }
            if let (Ok(octave), Ok(twelve)) = (shift(&text, &picked, Move::Octaves(1)), shift(&text, &picked, Move::Semitones(12))) {
                assert!(same_notes(&parse(&octave.text).unwrap(), &parse(&twelve.text).unwrap()), "{said}: an octave and twelve semitones");
                octaves += 1;
            }
            // The middle third of the line selected: up and back.
            let (from, to) = (at + raw.len() / 3, at + 2 * raw.len() / 3);
            if text.is_char_boundary(from)
                && text.is_char_boundary(to)
                && let Some(stretch) = pick(&text, from, to)
                && let Ok(up) = shift(&text, &stretch, Move::Semitones(1))
            {
                let back = pick(&up.text, up.map(from, true), up.map(to, false)).unwrap_or_else(|| panic!("{said}: the stretch moved"));
                let down = shift(&up.text, &back, Move::Semitones(-1)).unwrap_or_else(|e| panic!("{said}: the stretch back: {e}"));
                assert!(same_notes(&song, &parse(&down.text).unwrap()), "{said}: the stretch up and back");
                stretches += 1;
            }
        }
    }
    eprintln!("{} songs: {moved} moves of a channel line by a semitone and back, {octaves} an octave as twelve semitones, {stretches} stretches up and back, {rests} lines of rests alone, {} refused", files.len(), refused.len());
    for (said, why) in &refused {
        eprintln!("refused: {said}: {why}");
    }
    assert!(moved > 2000, "{moved} lines");
}
