//! A guest's side of a GAME JAM without the network (`docs/multiplayer-plan.md`,
//! "Joining a JAM"): its hello, what the host says, the files' list
//! checked name by name, the files it lacks asked for and put together
//! piece by piece into the store by their hashes. Writing them into the
//! guest's copy of the game is `super::copies`.

use std::collections::{BTreeMap, BTreeSet};

use crate::files::Store;

use super::names;
use super::ot::{Change, Misfit};
use super::texts::{Came, Client, Logged};
use super::wire::{Cursor, Entry, MOST_PEOPLE, Person, Refusal, ToGuest, ToHost, VERSION};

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
    /// The texts edited together, once the files are here; the revision
    /// of each the files' list holds; what the host logged before that.
    texts: BTreeMap<String, Client>,
    revisions: BTreeMap<String, u64>,
    early: Vec<(String, Logged)>,
    /// Others' changes on the texts shown, to show; texts whose shadow
    /// changed, for the copy.
    shown: Vec<(String, Change)>,
    shadows: BTreeSet<String>,
    /// Where the others' cursors are, in the texts shown.
    cursors: BTreeMap<u8, (String, usize, usize)>,
    /// Who holds which files.
    locks: Vec<(String, u8)>,
    /// Files new or changed since the files' list, to write once in the
    /// store (with a new shared text's revision); files gone.
    coming_files: Vec<(Entry, Option<u64>)>,
    files: Vec<Entry>,
    gone: Vec<String>,
    /// What PLAY plays as the host last said (None: nothing), and whether
    /// that changed since asked.
    play: Option<crate::files::Set>,
    play_news: bool,
    /// The round as the host last sent it.
    round: Option<Box<super::round::Rounds>>,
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
            texts: BTreeMap::new(),
            revisions: BTreeMap::new(),
            early: Vec::new(),
            shown: Vec::new(),
            shadows: BTreeSet::new(),
            cursors: BTreeMap::new(),
            locks: Vec::new(),
            coming_files: Vec::new(),
            files: Vec::new(),
            gone: Vec::new(),
            play: None,
            play_news: false,
            round: None,
        }
    }

    pub fn standing(&self) -> &Standing {
        &self.standing
    }

    /// The round as the host last sent it.
    pub fn round(&self) -> Option<&super::round::Rounds> {
        self.round.as_deref()
    }

    /// A word in the round (an idea, a comment, a vote, a note, an OK, a
    /// parked idea brought in) for the host; anything else is not sent.
    pub fn round_word(&mut self, word: ToHost) {
        if matches!(word, ToHost::Idea(_) | ToHost::Comment { .. } | ToHost::Vote { .. } | ToHost::Note(_) | ToHost::Ok(_) | ToHost::BringIn(_)) && matches!(self.standing, Standing::In { .. }) {
            self.out.push(word);
        }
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

    /// Who holds `path` (or a folder it is in), if anyone.
    pub fn holder(&self, path: &str) -> Option<u8> {
        self.locks.iter().find(|(k, _)| super::host::overlaps(k, path)).map(|(_, s)| *s)
    }

    pub fn locks(&self) -> &[(String, u8)] {
        &self.locks
    }

    /// Asks to hold `paths`, or gives them back.
    pub fn lock(&mut self, paths: Vec<String>) {
        self.out.push(ToHost::Lock(paths));
    }

    pub fn unlock(&mut self, paths: Vec<String>) {
        self.out.push(ToHost::Unlock(paths));
    }

    /// A new file made in the copy, a file deleted there: asked of the host.
    pub fn make(&mut self, path: &str, bytes: Vec<u8>) {
        self.out.push(ToHost::Make { path: path.to_string(), bytes });
    }

    pub fn delete(&mut self, path: &str) {
        self.out.push(ToHost::Delete(path.to_string()));
    }

    /// What PLAY plays, when the host's word on it is new: Some(set) once
    /// every file of it is in the store, None when PLAY stopped.
    pub fn take_play(&mut self) -> Option<Option<crate::files::Set>> {
        if !self.play_news {
            return None;
        }
        match &self.play {
            Some(set) if set.values().all(|h| self.store.has(h)) => {
                self.play_news = false;
                Some(Some(set.clone()))
            }
            Some(_) => None,
            None => {
                self.play_news = false;
                Some(None)
            }
        }
    }

    /// The files the JAM carries, as last heard.
    pub fn entries(&self) -> &[Entry] {
        self.manifest.as_deref().unwrap_or(&[])
    }

    /// Files new or changed (each in the store) to write into the copy, and
    /// files gone, since taken last.
    pub fn take_files(&mut self) -> (Vec<Entry>, Vec<String>) {
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.coming_files).into_iter().partition(|(e, _)| self.store.has(&e.hash));
        self.coming_files = waiting;
        for (e, rev) in &ready {
            if let Some(rev) = rev
                && !self.texts.contains_key(&e.path)
                && let Ok(Ok(text)) = self.store.get(&e.hash).map(|f| String::from_utf8(f.bytes.to_vec()))
            {
                self.texts.insert(e.path.clone(), Client::new(&e.path, text, *rev));
            }
        }
        self.files.extend(ready.into_iter().map(|(e, _)| e));
        (std::mem::take(&mut self.files), std::mem::take(&mut self.gone))
    }

    /// A file new or changed: carried from now on, asked for if the store
    /// lacks it.
    fn file(&mut self, entry: Entry, rev: Option<u64>) {
        if names::trouble(&entry.path).is_some() || names::left_out(&entry.path) {
            self.refused_names.push(format!("{}: a name a JAM never writes", entry.path));
            return;
        }
        let list = self.manifest.get_or_insert_with(Vec::new);
        match list.iter_mut().find(|e| e.path == entry.path) {
            Some(e) => *e = entry.clone(),
            None => list.push(entry.clone()),
        }
        if !self.store.has(&entry.hash) && self.wanted.insert(entry.hash.clone()) {
            self.out.push(ToHost::Want(vec![entry.hash.clone()]));
        }
        self.coming_files.push((entry, rev));
    }

    /// A file gone from the game.
    fn gone(&mut self, path: String) {
        if let Some(list) = &mut self.manifest {
            list.retain(|e| e.path != path);
        }
        self.texts.remove(&path);
        self.cursors.retain(|_, (p, _, _)| *p != path);
        self.coming_files.retain(|(e, _)| e.path != path);
        self.gone.push(path);
    }

    /// Back after a lost connection: the hello again, the revision of each
    /// text held (to be sent what followed), and the change in flight sent
    /// again (the host counts it once).
    pub fn again(&mut self, name: &str) {
        self.out.push(ToHost::Hello { version: VERSION, build: crate::net::machine::COMMIT.to_string(), name: name.to_string() });
        self.out.push(ToHost::Since(self.texts.iter().map(|(p, c)| (p.clone(), c.rev())).collect()));
        for client in self.texts.values() {
            if let Some(out) = client.resend() {
                self.out.push(ToHost::Edit { path: out.path, rev: out.rev, seq: out.seq, change: out.change });
            }
        }
    }

    /// Leaves the JAM.
    pub fn leave(&mut self) {
        self.out.push(ToHost::Leave);
    }

    /// The files of the game once every one is in the store: the list
    /// (when it is new since last taken). The texts edited together are
    /// taken up then, at the revisions the list holds.
    pub fn take_manifest(&mut self) -> Option<Vec<Entry>> {
        if !self.fresh || !self.wanted.is_empty() {
            return None;
        }
        self.fresh = false;
        let entries = self.manifest.clone()?;
        for e in &entries {
            if self.texts.contains_key(&e.path) {
                continue;
            }
            let Some(&rev) = self.revisions.get(&e.path) else { continue };
            match self.store.get(&e.hash).map(|f| String::from_utf8(f.bytes.to_vec())) {
                Ok(Ok(text)) => {
                    self.texts.insert(e.path.clone(), Client::new(&e.path, text, rev));
                }
                _ => self.trouble.push(format!("{}: a shared text that does not read", e.path)),
            }
        }
        for (path, logged) in std::mem::take(&mut self.early) {
            if self.texts.get(&path).is_some_and(|c| logged.rev > c.rev()) {
                self.came(&path, &logged);
            }
        }
        Some(entries)
    }

    fn slot(&self) -> u8 {
        match self.standing {
            Standing::In { slot, .. } => slot,
            _ => u8::MAX,
        }
    }

    /// The paths of the texts edited together.
    pub fn texts_shared(&self) -> Vec<String> {
        self.texts.keys().cloned().collect()
    }

    /// Whether `path` is a text edited together here.
    pub fn shares(&self, path: &str) -> bool {
        self.texts.contains_key(path)
    }

    /// A shared text as shown here, and as the host acknowledged it.
    pub fn view(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(Client::view)
    }

    pub fn shadow(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(Client::shadow)
    }

    /// One's own change of the shared text `path` as shown.
    pub fn edit(&mut self, path: &str, change: Change) -> Result<(), Misfit> {
        let client = self.texts.get_mut(path).ok_or(Misfit)?;
        if let Some(out) = client.local(change.clone())? {
            self.out.push(ToHost::Edit { path: out.path, rev: out.rev, seq: out.seq, change: out.change });
        }
        self.moved_cursors(path, &change);
        Ok(())
    }

    /// One's last step in `path` taken back (`forth`: again): the change it
    /// made to the text shown.
    pub fn step(&mut self, path: &str, forth: bool) -> Option<Change> {
        let client = self.texts.get_mut(path)?;
        let (change, out) = client.step(forth).ok()??;
        if let Some(out) = out {
            self.out.push(ToHost::Edit { path: out.path, rev: out.rev, seq: out.seq, change: out.change });
        }
        self.moved_cursors(path, &change);
        Some(change)
    }

    /// Where this guest's cursor is in the text shown (None: in no shared
    /// text).
    pub fn cursor(&mut self, at: Option<(&str, usize, usize)>) {
        let at = at.and_then(|(path, anchor, head)| {
            let c = self.texts.get(path)?;
            Some(Cursor { path: path.to_string(), rev: c.rev(), anchor: c.place_at_rev(anchor), head: c.place_at_rev(head) })
        });
        self.out.push(ToHost::Cursor(at));
    }

    /// The others' cursors in the texts shown: place, text, from, to.
    pub fn cursors(&self) -> &BTreeMap<u8, (String, usize, usize)> {
        &self.cursors
    }

    /// Others' changes on the texts shown since taken last.
    pub fn take_shown(&mut self) -> Vec<(String, Change)> {
        std::mem::take(&mut self.shown)
    }

    /// The texts whose acknowledged state changed since taken last.
    pub fn take_shadows(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.shadows)
    }

    /// The others' cursors in `path` moved by a change of its text shown.
    fn moved_cursors(&mut self, path: &str, change: &Change) {
        for (p, a, h) in self.cursors.values_mut() {
            if p == path {
                (*a, *h) = (change.place(*a, false), change.place(*h, false));
            }
        }
    }

    /// A change the host logged on `path`.
    fn came(&mut self, path: &str, logged: &Logged) {
        let me = self.slot();
        let Some(client) = self.texts.get_mut(path) else {
            self.dropped += 1;
            return;
        };
        match client.remote(logged, me) {
            Ok((came, out)) => {
                if let Some(out) = out {
                    self.out.push(ToHost::Edit { path: out.path, rev: out.rev, seq: out.seq, change: out.change });
                }
                self.shadows.insert(path.to_string());
                if let Came::Shown(change) = came {
                    self.moved_cursors(path, &change);
                    self.shown.push((path.to_string(), change));
                }
            }
            Err(_) => self.trouble.push(format!("{path}: a change from the host that does not fit (the text is shown as the host had it when you joined)")),
        }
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
            ToGuest::Revisions(revs) if let_in => self.revisions.extend(revs),
            ToGuest::Changed { path, logged } if let_in => {
                if self.texts.contains_key(&path) {
                    self.came(&path, &logged);
                } else {
                    self.early.push((path, logged));
                }
            }
            ToGuest::Locks(locks) if let_in => self.locks = locks,
            ToGuest::Play(set) if let_in => {
                let wanted: Vec<String> = set.iter().map(|(_, h)| h.clone()).filter(|h| !self.store.has(h) && !self.wanted.contains(h)).collect();
                if !wanted.is_empty() {
                    self.wanted.extend(wanted.iter().cloned());
                    self.out.push(ToHost::Want(wanted));
                }
                self.play = Some(set.into_iter().collect());
                self.play_news = true;
            }
            ToGuest::Round(round) if let_in => self.round = Some(round),
            ToGuest::Stop if let_in => {
                self.play = None;
                self.play_news = true;
            }
            ToGuest::File { entry, rev } if let_in => self.file(entry, rev),
            ToGuest::Gone(path) if let_in => self.gone(path),
            ToGuest::Cursor { slot, at } if let_in => match at.and_then(|c| self.texts.get(&c.path).filter(|t| t.rev() == c.rev).map(|t| (c.path.clone(), t.place_shown(c.anchor), t.place_shown(c.head)))) {
                Some(at) => {
                    self.cursors.insert(slot, at);
                }
                None => {
                    self.cursors.remove(&slot);
                }
            },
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
