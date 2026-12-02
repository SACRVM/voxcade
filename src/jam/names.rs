//! What of a game folder a GAME JAM carries, and whether every system can
//! hold it (`docs/multiplayer-plan.md`, "Joining a JAM"): the host looks
//! at its folder before anyone joins and names what another system could
//! not write; a guest checks every name the host sends by the same rules
//! before it writes anything.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// At most so many files a JAM carries, so big each and so big in all
/// (our numbers: the game folders measured were 54 KB to 5.1 MB, 5 to 119
/// files).
pub const MOST_FILES: usize = 2000;
pub const MOST_FILE_BYTES: u64 = 16 << 20;
pub const MOST_BYTES: u64 = 64 << 20;

/// The longest path a JAM carries, in bytes (Windows' paths are short).
pub const MOST_PATH: usize = 200;

/// A name in Unicode's composed form (NFC), as every machine of a JAM
/// writes it: macOS gives decomposed names, Linux and Windows what was
/// typed.
pub fn nfc(name: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(name).into_owned()
}

/// Whether a JAM leaves the file at `path` (relative, `/`) out: hidden
/// files and folders, what is made from the game (`builds/`, `shots/`,
/// `target/`), and the notes for the host's own agent (`CLAUDE.md`,
/// `CLAUDE.local.md`), which a JAM never writes in a game folder.
pub fn left_out(path: &str) -> bool {
    let mut parts = path.split('/');
    let first = parts.next().unwrap_or("");
    let top_only = !path.contains('/');
    path.split('/').any(|part| part.starts_with('.'))
        || (!top_only && matches!(first, "builds" | "shots" | "target"))
        || (top_only && matches!(first, "CLAUDE.md" | "CLAUDE.local.md"))
}

/// The names Windows keeps for its devices, with or without an ending.
const RESERVED: [&str; 22] = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];

/// Why another system could not hold a file at `path` (relative, `/`,
/// NFC), or None: a name empty, `.` or `..`, a sign Windows forbids or a
/// control character, a trailing dot or space, a reserved name, a path
/// too long, or one not in NFC.
pub fn trouble(path: &str) -> Option<String> {
    if path.is_empty() || path.starts_with('/') {
        return Some(format!("\"{path}\" is no path within the game"));
    }
    if path.len() > MOST_PATH {
        return Some(format!("{path}: a path longer than {MOST_PATH} bytes"));
    }
    if nfc(path) != path {
        return Some(format!("{path}: a name not in Unicode's composed form"));
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Some(format!("\"{path}\" is no path within the game"));
        }
        if let Some(sign) = part.chars().find(|c| matches!(c, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*') || c.is_control()) {
            return Some(format!("{path}: a name with \"{}\", which Windows does not allow", sign.escape_default()));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Some(format!("{path}: a name ending in a dot or a space, which Windows drops"));
        }
        let stem = part.split('.').next().unwrap_or(part).trim_end();
        if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
            return Some(format!("{path}: {} is a name Windows keeps for a device", stem.to_uppercase()));
        }
    }
    None
}

/// A game folder as a JAM sees it: the files it carries (each its name in
/// NFC and where it lies here), and what another system could not hold.
#[derive(Debug, Default)]
pub struct Folder {
    pub files: BTreeMap<String, PathBuf>,
    pub problems: Vec<String>,
    /// All the files' bytes together.
    pub bytes: u64,
}

/// Looks at the game folder `dir`: what a JAM carries and what stands in
/// its way (a link or anything not a plain file, a name `trouble` finds,
/// two names alike but for case, past the bounds). Nothing is read but
/// the folder's entries.
pub fn look(dir: &Path) -> Folder {
    let mut folder = Folder::default();
    walk(dir, dir, &mut folder);
    // Two names alike but for case: one file on Windows and macOS.
    let mut lower: BTreeMap<String, &str> = BTreeMap::new();
    let mut alike = Vec::new();
    for path in folder.files.keys() {
        if let Some(other) = lower.insert(path.to_lowercase(), path) {
            alike.push(format!("{other} and {path}: two names alike but for case, one file on Windows and macOS"));
        }
    }
    folder.problems.extend(alike);
    if folder.files.len() > MOST_FILES {
        folder.problems.push(format!("{} files, more than a JAM carries ({MOST_FILES})", folder.files.len()));
    }
    if folder.bytes > MOST_BYTES {
        folder.problems.push(format!("{:.1} MB in all, more than a JAM carries ({} MB)", folder.bytes as f64 / 1e6, MOST_BYTES >> 20));
    }
    folder
}

fn walk(dir: &Path, root: &Path, folder: &mut Folder) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        folder.problems.push(format!("{}: cannot be read", dir.display()));
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let name = nfc(&crate::files::slashed(rel));
        if left_out(&name) {
            continue;
        }
        let Ok(kind) = entry.file_type() else {
            folder.problems.push(format!("{name}: cannot be read"));
            continue;
        };
        if kind.is_symlink() {
            folder.problems.push(format!("{name}: a link, which a JAM does not carry"));
        } else if kind.is_dir() {
            walk(&path, root, folder);
        } else if !kind.is_file() {
            folder.problems.push(format!("{name}: not a plain file"));
        } else {
            if let Some(why) = trouble(&name) {
                folder.problems.push(why);
            }
            let size = entry.metadata().map_or(0, |m| m.len());
            if size > MOST_FILE_BYTES {
                folder.problems.push(format!("{name}: {:.1} MB, more than a JAM carries in one file ({} MB)", size as f64 / 1e6, MOST_FILE_BYTES >> 20));
            }
            folder.bytes += size;
            if folder.files.insert(name.clone(), path).is_some() {
                folder.problems.push(format!("{name}: two files of one name once composed (NFC)"));
            }
        }
    }
}

/// Whether a file of this path is text a JAM shares and so keeps with
/// `\n` line ends (egui types `\n`).
pub fn is_text(path: &str) -> bool {
    let end = path.rsplit_once('.').map_or("", |(_, e)| e);
    matches!(end, "lua" | "toml" | "mml" | "md" | "txt" | "vvx" | "json" | "csv" | "cfg" | "ini")
}

/// Text files of `folder` written with `\r\n` turned to `\n`, once as the
/// JAM begins (the fingerprint folds them, so no replay notices): the
/// paths changed.
pub fn unix_line_ends(folder: &Folder) -> Vec<String> {
    let mut changed = Vec::new();
    for (name, path) in &folder.files {
        if !is_text(name) {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else { continue };
        if !bytes.windows(2).any(|w| w == b"\r\n") {
            continue;
        }
        let mut out = Vec::with_capacity(bytes.len());
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'\r' && bytes.get(at + 1) == Some(&b'\n') {
                at += 1;
                continue;
            }
            out.push(bytes[at]);
            at += 1;
        }
        if crate::blocks::save_at_once(path, &out).is_ok() {
            changed.push(name.clone());
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What another system cannot hold is named, the rest passes.
    #[test]
    fn names_every_system_holds() {
        for good in ["main.lua", "levels/01 the crypt.toml", "models/Größe.vvx", "music/a.b.mml", "consoles.lua", "icon.png"] {
            assert_eq!(trouble(good), None, "{good}");
        }
        for (bad, says) in [
            ("", "no path"),
            ("/etc/passwd", "no path"),
            ("../up.lua", "no path"),
            ("a//b", "no path"),
            ("levels/./a", "no path"),
            ("a:b.lua", "\":\""),
            ("what?.lua", "\"?\""),
            ("tab\there", "\"\\t\""),
            ("back\\slash", "\"\\\\\""),
            ("end.", "dot or a space"),
            ("end /x", "dot or a space"),
            ("CON", "CON is a name"),
            ("models/nul.vvx", "NUL is a name"),
            ("Com3.txt", "COM3 is a name"),
            ("u\u{0308}ber.lua", "composed form"),
        ] {
            let why = trouble(bad).unwrap_or_else(|| panic!("{bad:?} passed"));
            assert!(why.contains(says), "{bad:?}: {why}");
        }
        assert!(trouble(&"a".repeat(MOST_PATH + 1)).is_some());
    }

    /// Hidden files, what is made from the game and the agent's notes are
    /// left out; a game's own folders of those names deeper in are not.
    #[test]
    fn what_a_jam_leaves_out() {
        for out in [".git/HEAD", ".gitignore", "levels/.hidden", "builds/x.zip", "shots/a.png", "target/release/x", "CLAUDE.md", "CLAUDE.local.md", ".claude/settings.json", ".mcp.json"] {
            assert!(left_out(out), "{out}");
        }
        for kept in ["main.lua", "builds.lua", "levels/shots/a.toml", "docs/CLAUDE.md", "replays/demo.toml"] {
            assert!(!left_out(kept), "{kept}");
        }
    }

    /// A folder looked at: its files in NFC, links, names alike but for
    /// case and Windows' names named; line ends made `\n`.
    #[test]
    fn a_folder_is_looked_at_before_a_jam() {
        let dir = crate::scratch::Scratch::new("jam-look");
        for (path, text) in [("main.lua", "a\r\nb\r\n"), ("Hero.vvx", "x"), ("hero.vvx", "y"), ("aux.lua", ""), ("u\u{0308}ber.lua", ""), (".git/HEAD", ""), ("shots/a.png", "")] {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("main.lua"), dir.join("link.lua")).unwrap();
        let folder = look(&dir);
        let names: Vec<&str> = folder.files.keys().map(String::as_str).collect();
        assert_eq!(names, ["Hero.vvx", "aux.lua", "hero.vvx", "main.lua", "über.lua"]);
        let said = folder.problems.join("\n");
        assert!(said.contains("Hero.vvx and hero.vvx"), "{said}");
        assert!(said.contains("AUX is a name"), "{said}");
        #[cfg(unix)]
        assert!(said.contains("link.lua: a link"), "{said}");
        assert_eq!(unix_line_ends(&folder), ["main.lua"]);
        assert_eq!(std::fs::read_to_string(dir.join("main.lua")).unwrap(), "a\nb\n");
        assert!(unix_line_ends(&look(&dir)).is_empty());
    }
}
