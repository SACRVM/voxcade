//! "ducking asked for" (0.8.0): an instrument ducks under a sidechain only
//! where it says `duck=` (unset 0 since 0.8.0, b62b1c6; it was 1). Before,
//! one instrument with `sidechain=` ducked every other instrument of its
//! song that did not say `duck=`. For each song (`.mml`, a studio too)
//! with an instrument whose `sidechain=` is above 0, the step writes
//! `duck=1` on every other instrument's line that says no `duck=`, at the
//! end of its words (before a comment), so the song pumps as before. Songs
//! without a sidechain are left alone: nothing ducked there.

use super::*;

const NOW: &str = "an instrument ducks under a sidechain only where it says duck= since Voxcade 0.8.0 (unset, it was 1 and ducked fully): duck=1 written on the instruments that ducked, so each song pumps as before; take it out where an instrument should not";

/// A song's file changed: its text before and after, and what is said.
struct Change {
    file: PathBuf,
    before: String,
    after: String,
    said: Vec<String>,
}

/// The value of `word=` among an instrument line's words, if it says one.
fn word<'a>(words: &[&'a str], name: &str) -> Option<&'a str> {
    words.iter().find_map(|w| w.strip_prefix(name)?.strip_prefix('='))
}

/// `text` with `duck=1` on every instrument that ducked under the song's
/// sidechain unasked, and the lines it wrote (1-based, and the name).
fn ducked(text: &str) -> Option<(String, Vec<(usize, String)>)> {
    // An instrument's line: `@name wave words...`, its comment after `;`.
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let words = |line: &str| -> Option<Vec<String>> {
        let code = line.split(';').next().unwrap_or("").trim();
        code.starts_with('@').then(|| code.split_whitespace().map(str::to_string).collect())
    };
    let pumps = |w: &[&str]| word(w, "sidechain").and_then(|v| v.parse::<f64>().ok()).is_some_and(|v| v > 0.0);
    let instruments: Vec<(usize, Vec<String>)> = lines.iter().enumerate().filter_map(|(n, l)| Some((n, words(l)?))).collect();
    if !instruments.iter().any(|(_, w)| pumps(&w.iter().map(String::as_str).collect::<Vec<_>>())) {
        return None;
    }
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let mut said = Vec::new();
    for (n, w) in &instruments {
        let w: Vec<&str> = w.iter().map(String::as_str).collect();
        if pumps(&w) || word(&w, "duck").is_some() {
            continue;
        }
        let line = lines[*n];
        let (body, end) = match line.strip_suffix("\r\n").map(|b| (b, "\r\n")).or_else(|| line.strip_suffix('\n').map(|b| (b, "\n"))) {
            Some(split) => split,
            None => (line, ""),
        };
        let (code, comment) = match body.find(';') {
            Some(at) => body.split_at(at),
            None => (body, ""),
        };
        let kept = code.trim_end();
        let room = &code[kept.len()..];
        out[*n] = format!("{kept} duck=1{}{comment}{end}", if comment.is_empty() { "" } else if room.is_empty() { " " } else { room });
        said.push((n + 1, w[0].trim_start_matches('@').to_string()));
    }
    (!said.is_empty()).then(|| (out.concat(), said))
}

fn changes(dir: &Path) -> Result<Vec<Change>> {
    let mut out = Vec::new();
    for file in files_ending(dir, "mml") {
        let before = std::fs::read_to_string(dir.join(&file)).with_context(|| format!("reading {}", file.display()))?;
        if let Some((after, lines)) = ducked(&before) {
            let name = file.display().to_string().replace('\\', "/");
            let said = lines.into_iter().map(|(line, ins)| format!("{name}:{line}: @{ins} becomes: duck=1")).collect();
            out.push(Change { file, before, after, said });
        }
    }
    Ok(out)
}

pub fn left(dir: &Path) -> bool {
    changes(dir).is_ok_and(|c| !c.is_empty())
}

pub fn plan(dir: &Path) -> Result<Vec<String>> {
    let changes = changes(dir)?;
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    Ok(std::iter::once(NOW.to_string()).chain(changes.into_iter().flat_map(|c| c.said)).collect())
}

pub fn apply(dir: &Path) -> Result<Vec<String>> {
    let changes = changes(dir)?;
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec![NOW.to_string()];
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

    /// Every instrument that ducked unasked says duck=1, before its
    /// comment; the sidechain's own, one that says duck= and a song
    /// without a sidechain are left alone.
    #[test]
    fn the_instruments_that_ducked_say_so() {
        let song = "#tempo 120\n@kick triangle volume=0.8 sidechain=0.3\n@lead square volume=0.5 ; the tune\n@pad saw duck=0\n@bass  saw   \n+ sine volume=0.2\nA: @kick c4\n";
        let (after, said) = ducked(song).unwrap();
        assert_eq!(after, "#tempo 120\n@kick triangle volume=0.8 sidechain=0.3\n@lead square volume=0.5 duck=1 ; the tune\n@pad saw duck=0\n@bass  saw duck=1\n+ sine volume=0.2\nA: @kick c4\n");
        assert_eq!(said, vec![(3, "lead".to_string()), (5, "bass".to_string())]);
        assert!(crate::audio::music::parse(&after).is_ok(), "it still reads");
        assert_eq!(ducked("#tempo 120\n@lead square\n@kick triangle sidechain=0\nA: @lead c4\n"), None, "no sidechain, nothing ducked");
        assert_eq!(ducked(&after), None, "once is enough");
        assert_eq!(ducked("@k sine sidechain=1\r\n@a saw\r\n").unwrap().0, "@k sine sidechain=1\r\n@a saw duck=1\r\n");
    }

    /// The song sounds as it did before the default changed: rendered
    /// with duck=1 written it ducks as the old default ducked.
    #[test]
    fn the_song_pumps_as_before() {
        let song = "#tempo 120\n@kick triangle attack=0.001 decay=0.1 sustain=0 release=0.01 sidechain=0.8 sidechain_release=0.3\n@pad saw attack=0.01 sustain=1 release=0.1\nA: @kick o3 c4 c4 c4 c4\nB: @pad o4 c1\n";
        let render = |text: &str| {
            let mut p = crate::audio::music::Player::new(crate::audio::music::parse(text).unwrap(), 1.0);
            let mut out = vec![0.0f32; crate::audio::SAMPLE_RATE as usize * 2];
            p.mix(&mut out);
            out
        };
        let (written, _) = ducked(song).unwrap();
        let old = render(&song.replace("@pad saw", "@pad saw duck=1"));
        assert_eq!(render(&written), old, "as the old default ducked");
        assert_ne!(render(song), old, "unwritten it no longer ducks");
    }
}
