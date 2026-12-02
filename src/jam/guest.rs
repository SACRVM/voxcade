//! A guest's side of a GAME JAM without the network (`docs/multiplayer-plan.md`,
//! "Joining a JAM"): its hello, what the host says, the files' list
//! checked name by name, the files it lacks asked for and put together
//! piece by piece into the store by their hashes. Writing them into the
//! guest's copy of the game is `super::copies`.

use std::collections::{BTreeMap, BTreeSet};

use crate::files::Store;

use super::names;
use super::wire::{Entry, MOST_PEOPLE, Person, Refusal, ToGuest, ToHost, VERSION};

/// Where a guest stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Standing {
    /// Connected, waiting for the host to let it in.
    Asking,
    /// Let in: the JAM, the game's title and folder name, its place.
    In { jam: [u8; 16], title: String, game: String, slot: u8 },
    Refused(Refusal),
    /// The host ended the JAM.
    Ended,
}

/// A file being put together.
struct Coming {
    size: u64,
    bytes: Vec<u8>,
}

pub struct Guest {
    standing: Standing,
    people: Vec<Person>,
    manifest: Option<Vec<Entry>>,
    /// What the host's list held that no system should write: not written,
    /// said.
    pub refused_names: Vec<String>,
    wanted: BTreeSet<String>,
    coming: BTreeMap<String, Coming>,
    store: Store,
    out: Vec<ToHost>,
    /// Messages from the host dropped as broken or out of place.
    pub dropped: u32,
    /// The files' list changed since it was taken (`take_manifest`).
    fresh: bool,
    trouble: Vec<String>,
}

impl Guest {
    /// A guest going by `name`, keeping files in `store`: its hello said.
    pub fn new(name: &str, store: Store) -> Self {
        Self::built_as(name, store, crate::net::machine::COMMIT)
    }

    /// As `new`, speaking as built from `build`.
    pub fn built_as(name: &str, store: Store, build: &str) -> Self {
        let hello = ToHost::Hello { version: VERSION, build: build.to_string(), name: name.to_string() };
        Self {
            standing: Standing::Asking,
            people: Vec::new(),
            manifest: None,
            refused_names: Vec::new(),
            wanted: BTreeSet::new(),
            coming: BTreeMap::new(),
            store,
            out: vec![hello],
            dropped: 0,
            fresh: false,
            trouble: Vec::new(),
        }
    }

    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    pub fn people(&self) -> &[Person] {
        &self.people
    }

    /// What to send the host, taken.
    pub fn take(&mut self) -> Vec<ToHost> {
        std::mem::take(&mut self.out)
    }

    /// What went wrong with the files, taken.
    pub fn trouble(&mut self) -> Vec<String> {
        std::mem::take(&mut self.trouble)
    }

    /// Says which file it has open.
    pub fn opened(&mut self, open: Option<String>) {
        self.out.push(ToHost::Opened(open));
    }

    /// Leaves the JAM.
    pub fn leave(&mut self) {
        self.out.push(ToHost::Leave);
    }

    /// The files of the game once every one is in the store: the list
    /// (when it is new since last taken).
    pub fn take_manifest(&mut self) -> Option<Vec<Entry>> {
        if !self.fresh || !self.wanted.is_empty() {
            return None;
        }
        self.fresh = false;
        self.manifest.clone()
    }

    /// The files still to come: how many, and their bytes.
    pub fn to_come(&self) -> (usize, u64) {
        let sizes: BTreeMap<&String, u64> = self.manifest.iter().flatten().map(|e| (&e.hash, e.size)).collect();
        let bytes = self.wanted.iter().map(|h| sizes.get(h).copied().unwrap_or(0).saturating_sub(self.coming.get(h).map_or(0, |c| c.bytes.len() as u64))).sum();
        (self.wanted.len(), bytes)
    }

    /// A message from the host.
    pub fn message(&mut self, bytes: &[u8]) {
        let Ok(message) = ToGuest::read(bytes) else {
            self.dropped += 1;
            return;
        };
        let let_in = matches!(self.standing, Standing::In { .. });
        match message {
            ToGuest::Refused(why) => self.standing = Standing::Refused(why),
            ToGuest::Ended => self.standing = Standing::Ended,
            ToGuest::Welcome { jam, title, game, slot } if !let_in => {
                // The game's folder name is a name like any other.
                let game = if names::trouble(&game).is_none() && !game.contains('/') && !names::left_out(&game) { game } else { "jam".to_string() };
                self.standing = Standing::In { jam, title, game, slot }
            }
            ToGuest::People(people) if let_in => self.people = people.into_iter().take(MOST_PEOPLE).collect(),
            ToGuest::Manifest(entries) if let_in => self.manifest(entries),
            ToGuest::Piece { hash, at, size, bytes } if let_in => self.piece(hash, at, size, bytes),
            _ => self.dropped += 1,
        }
    }

    /// The host's list of files: each name checked as the host checked its
    /// own (one that should not be written is left out and said), the
    /// files the store lacks asked for.
    fn manifest(&mut self, entries: Vec<Entry>) {
        let mut kept = Vec::new();
        let mut seen = BTreeSet::new();
        self.refused_names.clear();
        for e in entries {
            let why = names::trouble(&e.path).or_else(|| names::left_out(&e.path).then(|| format!("{}: a name a JAM never writes", e.path))).or_else(|| (!seen.insert(e.path.to_lowercase())).then(|| format!("{}: a second file of that name", e.path)));
            match why {
                Some(why) => self.refused_names.push(why),
                None => kept.push(e),
            }
        }
        self.wanted = kept.iter().filter(|e| !self.store.has(&e.hash)).map(|e| e.hash.clone()).collect();
        self.coming.retain(|h, _| self.wanted.contains(h));
        if !self.wanted.is_empty() {
            self.out.push(ToHost::Want(self.wanted.iter().cloned().collect()));
        }
        self.manifest = Some(kept);
        self.fresh = true;
    }

    /// A piece of a wanted file; the whole, once there, checked against its
    /// hash and kept in the store.
    fn piece(&mut self, hash: String, at: u64, size: u64, bytes: Vec<u8>) {
        if !self.wanted.contains(&hash) {
            self.dropped += 1;
            return;
        }
        let coming = self.coming.entry(hash.clone()).or_insert_with(|| Coming { size, bytes: Vec::new() });
        if coming.size != size || coming.bytes.len() as u64 != at {
            // Out of order on an ordered stream: the host is not ours.
            self.coming.remove(&hash);
            self.dropped += 1;
            return;
        }
        coming.bytes.extend_from_slice(&bytes);
        if (coming.bytes.len() as u64) < size {
            return;
        }
        let Some(done) = self.coming.remove(&hash) else { return };
        let file = crate::files::File::of(done.bytes);
        if file.hash != hash {
            self.trouble.push(format!("a file came damaged ({hash})"));
            return;
        }
        match self.store.put_file(&file) {
            Ok(()) => {
                self.wanted.remove(&hash);
            }
            Err(e) => self.trouble.push(format!("keeping a file: {e:#}")),
        }
    }
}
