//! "noise as it sounded" (0.7.5): an MML instrument's `noise` that says no
//! `freq` is white since 0.7.5 (4c00b4a); before, it was held at the
//! note's pitch, a comb of its harmonics, which `pitched=yes` keeps. For
//! each song (`.mml`, a studio too) the step writes ` pitched=yes` on every
//! instrument's line (`@`) and layer (`+`) whose wave is noise and that
//! says neither `freq` nor `pitched`, at the end of its words (before a
//! comment); the rest of the line and the file stay as they were. A sum
//! (`=`) has no wave. No `left`: a game made for 0.7.5 writes plain `noise`
//! for white noise on purpose.
//!
//! Squares, pulses and saws became band-limited in the same commit; that
//! change lies about 41 dB under the music and is not written back
//! (`aliased=yes` draws one as before): the step's first line says so.

use super::*;

const NOW: &str = "noise without freq is white since Voxcade 0.7.5 (it was held at the note's pitch): pitched=yes written on each such instrument, so each song sounds as before; take it out where white noise is wanted";

/// Said beside it, and not changed: the other change of the same commit.
const ALIASED: &str = "squares, pulses and saws are band-limited since Voxcade 0.7.5, about 41 dB under the music: not changed; write aliased=yes on an instrument to draw it as before";

/// A song's file changed: its text before and after, and what is said.
struct Change {
    file: PathBuf,
    before: String,
    after: String,
    said: Vec<String>,
}

/// Whether an instrument's words (after `@name`, or after `+`) make a
/// noise that says neither `freq` nor `pitched`: the wave is the last
/// one written (square unless one is), as the parser reads it; `sample`,
/// `voice` and the singer play no noise until a wave is written after them.
fn plain_noise(words: &str) -> bool {
    let mut noise = false;
    for w in words.split_whitespace() {
        let key = w.split_once('=').map_or(w, |(k, _)| k);
        match key {
            "freq" | "pitched" => return false,
            // ("singer" is mml-engine's `clear::WAVE`, which it keeps to itself.)
            "square" | "pulse" | "saw" | "triangle" | "sine" | "sample" | "voice" | "singer" => noise = false,
            "noise" => noise = true,
            _ => {}
        }
    }
    noise
}

/// `text` with `pitched=yes` on every instrument line whose noise says no
/// `freq` or `pitched`, and the lines it wrote (1-based, and the
/// instrument's name: a layer's that of the `@` line above it).
fn pitched(text: &str) -> Option<(String, Vec<(usize, String)>)> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let mut said = Vec::new();
    let mut name = String::new();
    for (n, line) in lines.iter().enumerate() {
        let code = line.split(';').next().unwrap_or("").trim();
        let words = if let Some(rest) = code.strip_prefix('@') {
            let (called, words) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            name = called.to_string();
            words
        } else if let Some(rest) = code.strip_prefix('+') {
            rest
        } else {
            continue;
        };
        if !plain_noise(words) {
            continue;
        }
        let (body, end) = match line.strip_suffix("\r\n").map(|b| (b, "\r\n")).or_else(|| line.strip_suffix('\n').map(|b| (b, "\n"))) {
            Some(split) => split,
            None => (*line, ""),
        };
        let (code, comment) = match body.find(';') {
            Some(at) => body.split_at(at),
            None => (body, ""),
        };
        let kept = code.trim_end();
        let room = &code[kept.len()..];
        out[n] = format!("{kept} pitched=yes{}{comment}{end}", if comment.is_empty() { "" } else if room.is_empty() { " " } else { room });
        said.push((n + 1, if code.trim_start().starts_with('+') { format!("@{name}'s layer") } else { format!("@{name}") }));
    }
    (!said.is_empty()).then(|| (out.concat(), said))
}

fn changes(dir: &Path) -> Result<Vec<Change>> {
    let mut out = Vec::new();
    for file in files_ending(dir, "mml") {
        let before = std::fs::read_to_string(dir.join(&file)).with_context(|| format!("reading {}", file.display()))?;
        if let Some((after, lines)) = pitched(&before) {
            let name = file.display().to_string().replace('\\', "/");
            let said = lines.into_iter().map(|(line, ins)| format!("{name}:{line}: {ins} becomes: pitched=yes")).collect();
            out.push(Change { file, before, after, said });
        }
    }
    Ok(out)
}

pub fn plan(dir: &Path) -> Result<Vec<String>> {
    let changes = changes(dir)?;
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    Ok([NOW, ALIASED].map(str::to_string).into_iter().chain(changes.into_iter().flat_map(|c| c.said)).collect())
}

pub fn apply(dir: &Path) -> Result<Vec<String>> {
    let changes = changes(dir)?;
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec![NOW.to_string(), ALIASED.to_string()];
    for c in changes {
        let path = dir.join(&c.file);
        if std::fs::read_to_string(&path)? != c.before {
            bail!("{} changed while the upgrade read it; nothing written to it", c.file.display());
        }
        crate::blocks::save_at_once(&path, c.after.as_bytes())?;
        out.extend(c.said.into_iter().map(|l| l.replacen(" becomes: ", " now: ", 1)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every noise without freq or pitched says pitched=yes, before its
    /// comment, a layer's too; a noise with freq or pitched, another wave,
    /// a sum and a line whose last wave is not noise are left alone.
    #[test]
    fn noise_without_freq_is_held_at_the_pitch() {
        let song = "#tempo 120\n@hat noise volume=0.3 ; closed\n@snare noise freq=4000\n@shaker noise pitched=no\n@lead square\n@odd noise saw\n@kick sine\n+ noise   \n= drive=2\nA: @hat c4\n";
        let (after, said) = pitched(song).unwrap();
        assert_eq!(after, "#tempo 120\n@hat noise volume=0.3 pitched=yes ; closed\n@snare noise freq=4000\n@shaker noise pitched=no\n@lead square\n@odd noise saw\n@kick sine\n+ noise pitched=yes\n= drive=2\nA: @hat c4\n");
        assert_eq!(said, vec![(2, "@hat".to_string()), (8, "@kick's layer".to_string())]);
        assert!(crate::audio::music::parse(&after).is_ok(), "it still reads");
        assert_eq!(pitched(&after), None, "once is enough");
        assert_eq!(pitched("@h noise\r\n@a saw\r\nA: @h c\r\n").unwrap().0, "@h noise pitched=yes\r\n@a saw\r\nA: @h c\r\n");
        assert_eq!(pitched("#tempo 90\n@lead square\nA: @lead c4\n"), None, "no noise, nothing to do");
    }

    /// The song sounds as it did in 0.7.0: what the step writes renders
    /// sample for sample as pitched=yes, which holds the noise at the
    /// note's pitch as all noise was; unwritten it is white.
    #[test]
    fn the_noise_sounds_as_before() {
        let song = "#tempo 120\n@hat noise attack=0.001 decay=0.08 sustain=0 release=0.01\nA: @hat o5 c8 c8 e8 g8\n";
        let render = |text: &str| {
            let mut p = crate::audio::music::Player::new(crate::audio::music::parse(text).unwrap(), 1.0);
            let mut out = vec![0.0f32; crate::audio::SAMPLE_RATE as usize];
            p.mix(&mut out);
            out
        };
        let (written, _) = pitched(song).unwrap();
        let held = render(&song.replace("@hat noise", "@hat noise pitched=yes"));
        assert_eq!(render(&written), held, "as pitched=yes holds it");
        assert_ne!(render(song), held, "unwritten it is white");
    }
}
