//! Where a GAME JAM's game lies on each machine (`docs/multiplayer-plan.md`,
//! "Joining a JAM"): the host's JAM id for its folder, kept so the same
//! game is the same JAM another evening; a guest's copy, one folder per
//! JAM game in its projects folder, found again by the JAM's id, written
//! only from what the host sent (through the store), what it changed alone
//! meanwhile named before it is overwritten.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::files::Store;

use super::names;
use super::wire::Entry;

/// The JAM ids hosted here (by the folder's whole path) and the copies
/// joined here (by the JAM's id), in the config folder.
#[derive(Default, Serialize, Deserialize)]
pub struct Book {
    #[serde(default)]
    hosted: BTreeMap<String, String>,
    #[serde(default)]
    copies: BTreeMap<String, Copy>,
}

/// A guest's copy: its folder and each file as last written from the host.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Copy {
    pub folder: PathBuf,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

pub fn hex(id: &[u8; 16]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<[u8; 16]> {
    let mut id = [0u8; 16];
    if text.len() != 32 {
        return None;
    }
    for (n, b) in id.iter_mut().enumerate() {
        *b = u8::from_str_radix(text.get(n * 2..n * 2 + 2)?, 16).ok()?;
    }
    Some(id)
}

impl Book {
    /// This machine's, in `config_dir()/jam/book.toml`.
    pub fn path() -> PathBuf {
        crate::settings::config_dir().join("jam").join("book.toml")
    }

    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        crate::blocks::save_at_once(path, toml::to_string(self)?.as_bytes())
    }

    /// The JAM id of the game in `dir` hosted here, made the first time.
    pub fn hosted(&mut self, dir: &Path) -> [u8; 16] {
        let key = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()).to_string_lossy().into_owned();
        if let Some(id) = self.hosted.get(&key).and_then(|h| from_hex(h)) {
            return id;
        }
        let mut id = [0u8; 16];
        id[..8].copy_from_slice(&crate::net::machine::random().to_le_bytes());
        id[8..].copy_from_slice(&crate::net::machine::random().to_le_bytes());
        self.hosted.insert(key, hex(&id));
        id
    }

    /// The copy of the JAM `jam` joined here before, if its folder is
    /// still there.
    pub fn copy(&self, jam: &[u8; 16]) -> Option<&Copy> {
        self.copies.get(&hex(jam)).filter(|c| c.folder.is_dir())
    }

    /// The copy of `jam` now holds these files, written from the host.
    pub fn wrote(&mut self, jam: &[u8; 16], copy: Copy) {
        self.copies.insert(hex(jam), copy);
    }
}

/// Where a new copy of the game `game` goes in `projects`: its name, or
/// with a number where that is taken.
pub fn new_folder(projects: &Path, game: &str) -> PathBuf {
    let first = projects.join(game);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| projects.join(format!("{game} {n}"))).find(|p| !p.exists()).expect("a free name")
}

/// What the guest's copy holds that differs from what was last written
/// from the host: files changed, gone, or new (not left out of a JAM).
/// These the next write overwrites, moves to the trash or brings back.
pub fn own_changes(copy: &Copy) -> Vec<String> {
    let folder = names::look(&copy.folder);
    let mut changed = Vec::new();
    for (path, file) in &folder.files {
        match copy.files.get(path) {
            Some(hash) if std::fs::read(file).is_ok_and(|b| crate::files::hash(&b) == *hash) => {}
            _ => changed.push(path.clone()),
        }
    }
    changed.extend(copy.files.keys().filter(|p| !folder.files.contains_key(*p)).cloned());
    changed.sort();
    changed
}

/// What writing a copy did.
#[derive(Debug, Default, PartialEq)]
pub struct Written {
    /// Files written anew (new or changed).
    pub written: Vec<String>,
    /// Files the host does not have, moved to the system's trash.
    pub trashed: Vec<String>,
}

/// Writes the guest's copy in `folder` as the host's files are (every one
/// in `store` by now): each file that differs written beside itself, then
/// renamed; every file the JAM carries but the host lacks moved to the
/// system's trash (with `system_trash`, else to `trash_dir`), never
/// deleted. The copy as it now stands.
pub fn write(folder: &Path, entries: &[Entry], store: &Store, system_trash: bool, trash_dir: &Path) -> Result<(Copy, Written)> {
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let mut done = Written::default();
    let mut copy = Copy { folder: folder.to_path_buf(), files: BTreeMap::new() };
    for e in entries {
        let path = folder.join(&e.path);
        let same = std::fs::read(&path).is_ok_and(|b| crate::files::hash(&b) == e.hash);
        if !same {
            let file = store.get(&e.hash)?;
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            crate::blocks::save_at_once(&path, &file.bytes)?;
            done.written.push(e.path.clone());
        }
        copy.files.insert(e.path.clone(), e.hash.clone());
    }
    for (path, file) in names::look(folder).files {
        if copy.files.contains_key(&path) {
            continue;
        }
        if !(system_trash && trash::delete(&file).is_ok()) {
            let to = trash_dir.join(&path);
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
            }
            std::fs::rename(&file, &to).with_context(|| format!("moving {} aside", file.display()))?;
        }
        done.trashed.push(path);
    }
    Ok((copy, done))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy written from the store: the files that differ written, a file
    /// the host lacks set aside, the guest's own changes named before.
    #[test]
    fn a_copy_is_written_from_the_hosts_files_and_its_own_changes_named() {
        let root = crate::scratch::Scratch::new("jam-copy");
        let store = Store::at(&root.join("store"));
        let entries: Vec<Entry> = [("main.lua", "print(1)\n"), ("levels/a.toml", "x")]
            .iter()
            .map(|(p, t)| Entry { path: p.to_string(), size: t.len() as u64, hash: store.put(t.as_bytes()).unwrap() })
            .collect();
        let folder = new_folder(&root.join("projects"), "beans");
        assert!(folder.ends_with("projects/beans"));
        let (copy, done) = write(&folder, &entries, &store, false, &root.join("aside")).unwrap();
        assert_eq!(done.written, ["main.lua", "levels/a.toml"]);
        assert_eq!(std::fs::read_to_string(folder.join("main.lua")).unwrap(), "print(1)\n");
        assert!(own_changes(&copy).is_empty());
        assert_eq!(new_folder(&root.join("projects"), "beans"), root.join("projects/beans 2"));
        // The guest changes one, makes one, loses one.
        std::fs::write(folder.join("main.lua"), "print(2)\n").unwrap();
        std::fs::write(folder.join("mine.lua"), "").unwrap();
        std::fs::remove_file(folder.join("levels/a.toml")).unwrap();
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        assert_eq!(own_changes(&copy), ["levels/a.toml", "main.lua", "mine.lua"]);
        let (copy, done) = write(&folder, &entries, &store, false, &root.join("aside")).unwrap();
        assert_eq!(done.written, ["main.lua", "levels/a.toml"]);
        assert_eq!(done.trashed, ["mine.lua"]);
        assert!(!folder.join("mine.lua").exists() && root.join("aside/mine.lua").exists() && folder.join(".git").exists());
        assert!(own_changes(&copy).is_empty());
    }

    /// The host's id for a folder stays; a copy is found again by the JAM's.
    #[test]
    fn the_book_keeps_ids_and_copies() {
        let root = crate::scratch::Scratch::new("jam-book");
        let path = root.join("book.toml");
        let mut book = Book::load(&path);
        let id = book.hosted(&root);
        assert_eq!(book.hosted(&root), id);
        book.wrote(&id, Copy { folder: root.to_path_buf(), files: BTreeMap::from([("main.lua".into(), "ab".into())]) });
        book.save(&path).unwrap();
        let book = Book::load(&path);
        assert_eq!(book.copy(&id).unwrap().files["main.lua"], "ab");
        assert!(book.copy(&[1; 16]).is_none());
    }
}
