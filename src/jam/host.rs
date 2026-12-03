//! The host's side of a GAME JAM without any I/O (`docs/multiplayer-plan.md`,
//! "Joining a JAM"): who asks in and who is let in, the people and their
//! places, who is away and for how long, the files each guest wants. The
//! network's glue (`super::Jam`) hands it what came and sends what it says.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::names;
use super::ot::Change;
use super::round::{Author, Rounds};
use super::texts::{self, Logged, Refused, Server};
use super::wire::{Cursor, Entry, MOST_NAME, MOST_PEOPLE, PIECE, Person, Refusal, ToGuest, ToHost, VERSION};

/// A person whose connection is lost keeps their name, colour and place
/// so long (the plan's "within minutes").
pub const AWAY_KEPT: Duration = Duration::from_secs(5 * 60);

/// What the host says to do: a message to a machine, or its connection
/// ended.
#[derive(Debug, PartialEq)]
pub enum Out {
    Send(u32, Vec<u8>),
    Close(u32),
    /// A shared text changed (the host's own editor shows it, its disk
    /// takes it).
    Changed(String, Logged),
    /// A guest's new file to write into the host's folder, a file a guest
    /// deleted to take out of it; a line for OUTPUT.
    Write(String, Vec<u8>),
    Remove(String),
    Said(String),
    /// The round changed (the host keeps it in its config folder).
    Round,
}

/// Whether two locks meet: the same file, or a folder (a path ending in
/// `/`) and a file in it.
pub fn overlaps(a: &str, b: &str) -> bool {
    a == b || (a.ends_with('/') && b.starts_with(a)) || (b.ends_with('/') && a.starts_with(b))
}

/// A machine that connected and asks in, before the host let it in.
#[derive(Clone, Debug, PartialEq)]
pub struct Knock {
    pub peer: u32,
    pub key: [u8; 32],
    /// The name it said in its hello (none yet: it said nothing).
    pub name: Option<String>,
}

/// A person's place.
struct Seat {
    /// The host's has no key and no connection.
    key: Option<[u8; 32]>,
    name: String,
    open: Option<String>,
    peer: Option<u32>,
    /// Since when away, its connection lost.
    away: Option<Instant>,
}

/// The files the JAM carries now, by path, and their bytes by hash.
#[derive(Default)]
pub struct Shared {
    pub entries: Vec<Entry>,
    pub bytes: BTreeMap<String, std::sync::Arc<Vec<u8>>>,
}

impl Shared {
    /// The files of a folder as they are: (path, bytes) in the order given.
    pub fn of(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Self {
        let mut shared = Self::default();
        for (path, bytes) in files {
            let hash = crate::files::hash(&bytes);
            shared.entries.push(Entry { path, size: bytes.len() as u64, hash: hash.clone() });
            shared.bytes.insert(hash, std::sync::Arc::new(bytes));
        }
        shared
    }
}

pub struct Host {
    jam: [u8; 16],
    title: String,
    game: String,
    seats: [Option<Seat>; MOST_PEOPLE],
    /// Machines connected but not let in.
    knocking: BTreeMap<u32, Knock>,
    /// Connections and the place each holds.
    peers: BTreeMap<u32, u8>,
    removed: BTreeSet<[u8; 32]>,
    shared: Shared,
    /// The texts edited together, and where each person's cursor is.
    texts: Server,
    cursors: BTreeMap<u8, Cursor>,
    /// Who holds which files (an editor open on them).
    locks: BTreeMap<String, u8>,
    /// The files PLAY plays, while it plays.
    play: Option<Vec<(String, String)>>,
    /// The round: ideas, votes, the page.
    rounds: Rounds,
    out: Vec<Out>,
    /// Messages from guests dropped as broken or not theirs to send.
    pub dropped: u32,
    build: String,
}

/// The texts of `shared` a JAM edits together: every text file
/// (`names::is_text`) that reads as UTF-8 and is not too big.
fn texts_of(shared: &Shared) -> Server {
    let mut server = Server::default();
    for e in &shared.entries {
        if names::is_text(&e.path)
            && let Some(bytes) = shared.bytes.get(&e.hash)
            && bytes.len() <= texts::MOST_TEXT
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            server.share(&e.path, text.to_string());
        }
    }
    server
}

impl Host {
    /// A JAM of the game `game` (its folder's name), titled `title`, hosted
    /// by `name`, carrying `shared`.
    pub fn new(jam: [u8; 16], title: &str, game: &str, name: &str, shared: Shared) -> Self {
        let host = Seat { key: None, name: crate::net::wire::cut(name, MOST_NAME).to_string(), open: None, peer: None, away: None };
        Self {
            jam,
            title: title.to_string(),
            game: game.to_string(),
            seats: [Some(host), None, None, None],
            knocking: BTreeMap::new(),
            peers: BTreeMap::new(),
            removed: BTreeSet::new(),
            texts: texts_of(&shared),
            cursors: BTreeMap::new(),
            locks: BTreeMap::new(),
            play: None,
            rounds: Rounds::default(),
            shared,
            out: Vec::new(),
            dropped: 0,
            build: crate::net::machine::COMMIT.to_string(),
        }
    }

    /// As `new`, as if built from `build` (a test of another build).
    #[cfg(test)]
    pub fn built_as(mut self, build: &str) -> Self {
        self.build = build.to_string();
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn jam(&self) -> [u8; 16] {
        self.jam
    }

    /// The files the JAM carries.
    pub fn entries(&self) -> &[Entry] {
        &self.shared.entries
    }

    /// The shared texts.
    pub fn texts(&self) -> &Server {
        &self.texts
    }

    /// The files as they stand now, each shared text at its revision now.
    fn manifest(&mut self) -> Vec<Entry> {
        let mut entries = self.shared.entries.clone();
        for e in &mut entries {
            if let Some(text) = self.texts.text(&e.path) {
                let bytes = text.as_bytes().to_vec();
                let hash = crate::files::hash(&bytes);
                if hash != e.hash {
                    (e.size, e.hash) = (bytes.len() as u64, hash.clone());
                    self.shared.bytes.entry(hash).or_insert_with(|| std::sync::Arc::new(bytes));
                }
            }
        }
        entries
    }

    /// Where the others' cursors are, at the texts' revisions now.
    pub fn cursors(&self) -> Vec<(u8, Cursor)> {
        self.cursors.iter().map(|(&slot, c)| (slot, self.now(c, slot))).collect()
    }

    /// A cursor brought to its text's revision now.
    fn now(&self, c: &Cursor, slot: u8) -> Cursor {
        let rev = self.texts.rev(&c.path).unwrap_or(c.rev);
        Cursor { path: c.path.clone(), rev, anchor: self.texts.place_now(&c.path, c.rev, c.anchor, slot), head: self.texts.place_now(&c.path, c.rev, c.head, slot) }
    }

    /// A logged change to every guest let in, and to the host's own side.
    fn changed(&mut self, path: &str, logged: Logged) {
        let message = ToGuest::Changed { path: path.to_string(), logged: logged.clone() };
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &message);
        }
        // Its author's cursor moved with it (said before the change came,
        // it stood before what was typed): said again where it is now.
        if let Some(c) = self.cursors.get(&logged.author).filter(|c| c.path == path) {
            let message = ToGuest::Cursor { slot: logged.author, at: Some(self.now(c, logged.author)) };
            for (peer, s) in self.peers.clone() {
                if s != logged.author {
                    self.send(peer, &message);
                }
            }
        }
        self.out.push(Out::Changed(path.to_string(), logged));
    }

    /// The host's own change of a shared text (made on it as it is now).
    pub fn edit(&mut self, path: &str, change: Change) -> Result<(), Refused> {
        self.made(path, 0, change)
    }

    /// A shared text changed on the host's disk from outside the JAM: the
    /// difference goes in as a change by DISK.
    pub fn disk(&mut self, path: &str, text: &str) -> Result<(), Refused> {
        let now = self.texts.text(path).ok_or(Refused::NoText)?;
        if now == text {
            return Ok(());
        }
        let change = Change::between(now, text);
        self.made(path, texts::DISK, change)
    }

    fn made(&mut self, path: &str, author: u8, change: Change) -> Result<(), Refused> {
        if change.is_noop() {
            return Ok(());
        }
        let logged = self.texts.local(path, author, change)?;
        self.changed(path, logged);
        Ok(())
    }

    /// Whether the connection `peer` is a person's let in (their datagrams
    /// reach the network game).
    pub fn seated(&self, peer: u32) -> bool {
        self.peers.contains_key(&peer)
    }

    /// PLAY plays the files `set` (path to hash), their bytes kept to send
    /// to whoever lacks them: every guest is told, and one joining later.
    pub fn play(&mut self, set: &crate::files::Set, bytes: Vec<(String, Vec<u8>)>) {
        for (_, b) in bytes {
            let hash = crate::files::hash(&b);
            self.shared.bytes.entry(hash).or_insert_with(|| std::sync::Arc::new(b));
        }
        let list: Vec<(String, String)> = set.iter().map(|(p, h)| (p.clone(), h.clone())).collect();
        let message = ToGuest::Play(list.clone());
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &message);
        }
        self.play = Some(list);
    }

    /// PLAY stopped for everyone.
    pub fn stop(&mut self) {
        if self.play.take().is_some() {
            for peer in self.peers.keys().copied().collect::<Vec<_>>() {
                self.send(peer, &ToGuest::Stop);
            }
        }
    }

    /// Who holds `path` (or a folder it is in), if anyone.
    pub fn holder(&self, path: &str) -> Option<u8> {
        self.locks.iter().find(|(k, _)| overlaps(k, path)).map(|(_, &s)| s)
    }

    pub fn locks(&self) -> Vec<(String, u8)> {
        self.locks.iter().map(|(p, &s)| (p.clone(), s)).collect()
    }

    fn tell_locks(&mut self) {
        let message = ToGuest::Locks(self.locks());
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &message);
        }
    }

    /// `slot` asks to hold `paths`: all of them, or none if another holds
    /// one. Whether it holds them now.
    pub fn lock(&mut self, slot: u8, paths: &[String]) -> bool {
        if paths.iter().any(|p| self.locks.iter().any(|(k, &s)| s != slot && overlaps(k, p))) {
            // (Said again, so the one who asked learns it was refused.)
            self.tell_locks();
            return false;
        }
        for p in paths {
            self.locks.insert(p.clone(), slot);
        }
        self.tell_locks();
        true
    }

    /// `slot` gives `paths` back.
    pub fn unlock(&mut self, slot: u8, paths: &[String]) {
        let before = self.locks.len();
        self.locks.retain(|p, s| !(*s == slot && paths.contains(p)));
        if self.locks.len() != before {
            self.tell_locks();
        }
    }

    /// Every file `slot` holds given back (it left, is away, was removed).
    fn free_locks(&mut self, slot: u8) {
        let before = self.locks.len();
        self.locks.retain(|_, s| *s != slot);
        if self.locks.len() != before {
            self.tell_locks();
        }
    }

    /// The host takes `path` back from whoever holds it.
    pub fn take_back(&mut self, path: &str) {
        let before = self.locks.len();
        self.locks.retain(|k, _| !overlaps(k, path));
        if self.locks.len() != before {
            self.tell_locks();
        }
    }

    /// A file new or changed in the host's folder (or a guest's new one,
    /// written there): carried from now on and sent to everyone; a text
    /// already shared changes by DISK instead.
    pub fn came(&mut self, path: &str, bytes: Vec<u8>) {
        if self.texts.has(path) {
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let _ = self.disk(path, text);
            }
            return;
        }
        let hash = crate::files::hash(&bytes);
        let entry = Entry { path: path.to_string(), size: bytes.len() as u64, hash: hash.clone() };
        if self.shared.entries.contains(&entry) {
            return;
        }
        let text = (names::is_text(path) && bytes.len() <= texts::MOST_TEXT).then(|| std::str::from_utf8(&bytes).ok().map(str::to_string)).flatten();
        let rev = text.map(|t| {
            self.texts.share(path, t);
            0
        });
        self.shared.bytes.insert(hash, std::sync::Arc::new(bytes));
        match self.shared.entries.iter_mut().find(|e| e.path == path) {
            Some(e) => *e = entry.clone(),
            None => {
                self.shared.entries.push(entry.clone());
                self.shared.entries.sort_by(|a, b| a.path.cmp(&b.path));
            }
        }
        let message = ToGuest::File { entry, rev };
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &message);
        }
    }

    /// A file gone from the host's folder (or deleted by a guest).
    pub fn went(&mut self, path: &str) {
        let before = self.shared.entries.len();
        self.shared.entries.retain(|e| e.path != path);
        if self.shared.entries.len() == before {
            return;
        }
        self.texts.unshare(path);
        self.cursors.retain(|_, c| c.path != path);
        let message = ToGuest::Gone(path.to_string());
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &message);
        }
    }

    /// Whether the JAM carries a file at `path`.
    pub fn carries(&self, path: &str) -> bool {
        self.shared.entries.iter().any(|e| e.path == path)
    }

    fn name_of(&self, slot: u8) -> String {
        self.seats.get(slot as usize).and_then(Option::as_ref).map_or_else(String::new, |s| s.name.clone())
    }

    /// The host's own cursor.
    pub fn cursor(&mut self, at: Option<Cursor>) {
        self.set_cursor(0, at);
    }

    fn set_cursor(&mut self, slot: u8, at: Option<Cursor>) {
        let at = at.filter(|c| self.texts.has(&c.path)).map(|c| self.now(&c, slot));
        if self.cursors.get(&slot) == at.as_ref() {
            return;
        }
        match &at {
            Some(c) => self.cursors.insert(slot, c.clone()),
            None => self.cursors.remove(&slot),
        };
        let message = ToGuest::Cursor { slot, at };
        for (peer, s) in self.peers.clone() {
            if s != slot {
                self.send(peer, &message);
            }
        }
    }

    /// Who is there, the host first.
    pub fn people(&self) -> Vec<Person> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(slot, s)| s.as_ref().map(|s| Person { slot: slot as u8, name: s.name.clone(), open: s.open.clone(), away: s.away.is_some() }))
            .collect()
    }

    /// Machines asking in, the oldest first.
    pub fn knocking(&self) -> Vec<Knock> {
        self.knocking.values().cloned().collect()
    }

    /// What to do now, taken.
    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    fn send(&mut self, peer: u32, message: &ToGuest) {
        self.out.push(Out::Send(peer, message.write()));
    }

    fn tell_people(&mut self) {
        let people = ToGuest::People(self.people());
        for peer in self.peers.keys().copied().collect::<Vec<_>>() {
            self.send(peer, &people);
        }
    }

    /// The round as it is, kept: carried on from an earlier sitting of
    /// this JAM.
    pub fn with_rounds(mut self, rounds: Rounds) -> Self {
        self.rounds = rounds;
        self
    }

    pub fn rounds(&self) -> &Rounds {
        &self.rounds
    }

    /// The host's own part in the round (the game master's buttons, its
    /// person's ideas and votes, the AI's page): done, everyone told; or
    /// refused, nothing changed.
    pub fn round<T>(&mut self, act: impl FnOnce(&mut Rounds, Author) -> Result<T, super::round::Refused>) -> Result<T, super::round::Refused> {
        let by = Author { slot: 0, name: self.name_of(0) };
        let done = act(&mut self.rounds, by)?;
        self.tell_round();
        Ok(done)
    }

    /// A guest's word in the round, checked there; else dropped.
    fn guest_word(&mut self, slot: u8, act: impl FnOnce(&mut Rounds, Author) -> Result<(), super::round::Refused>) {
        let by = Author { slot, name: self.name_of(slot) };
        match act(&mut self.rounds, by) {
            Ok(()) => self.tell_round(),
            Err(_) => self.dropped += 1,
        }
    }

    /// Everyone sent the round as they see it.
    fn tell_round(&mut self) {
        for (peer, slot) in self.peers.clone() {
            let view = ToGuest::Round(Box::new(self.rounds.view_for(slot)));
            self.send(peer, &view);
        }
        self.out.push(Out::Round);
    }

    fn refuse(&mut self, peer: u32, why: Refusal) {
        self.send(peer, &ToGuest::Refused(why));
        self.out.push(Out::Close(peer));
        self.knocking.remove(&peer);
    }

    /// A machine connected as `peer`, known by its key: it asks in.
    pub fn joined(&mut self, peer: u32, key: [u8; 32]) {
        if self.removed.contains(&key) {
            self.refuse(peer, Refusal::Removed);
            return;
        }
        self.knocking.insert(peer, Knock { peer, key, name: None });
    }

    /// A message from `peer`: read, checked against what that machine may
    /// say now, acted on, or dropped.
    pub fn message(&mut self, peer: u32, bytes: &[u8]) {
        let Ok(message) = ToHost::read(bytes) else {
            self.dropped += 1;
            return;
        };
        if let Some(knock) = self.knocking.get(&peer).cloned() {
            match message {
                ToHost::Hello { version, build, name } if knock.name.is_none() => self.hello(peer, knock.key, version, &build, &name),
                ToHost::Leave => {
                    self.knocking.remove(&peer);
                    self.out.push(Out::Close(peer));
                }
                _ => self.dropped += 1,
            }
            return;
        }
        let Some(&slot) = self.peers.get(&peer) else {
            self.dropped += 1;
            return;
        };
        match message {
            ToHost::Hello { .. } => self.dropped += 1,
            ToHost::Want(hashes) => self.pieces(peer, &hashes),
            ToHost::Opened(open) => {
                if let Some(seat) = &mut self.seats[slot as usize] {
                    seat.open = open;
                }
                self.tell_people();
            }
            ToHost::Leave => {
                self.peers.remove(&peer);
                self.seats[slot as usize] = None;
                self.out.push(Out::Close(peer));
                self.set_cursor(slot, None);
                self.free_locks(slot);
                self.tell_people();
            }
            ToHost::Edit { path, rev, seq, change } => match self.texts.receive(&path, rev, slot, seq, change) {
                Ok(Some(logged)) => self.changed(&path, logged),
                Ok(None) => {}
                Err(_) => self.dropped += 1,
            },
            ToHost::Cursor(at) => self.set_cursor(slot, at),
            ToHost::Lock(paths) => {
                self.lock(slot, &paths);
            }
            ToHost::Unlock(paths) => self.unlock(slot, &paths),
            ToHost::Make { path, bytes } => {
                let lower = path.to_lowercase();
                if names::trouble(&path).is_some() || names::left_out(&path) || self.shared.entries.iter().any(|e| e.path.to_lowercase() == lower) {
                    self.dropped += 1;
                    return;
                }
                self.out.push(Out::Said(format!("{} made {path}", self.name_of(slot))));
                self.out.push(Out::Write(path.clone(), bytes.clone()));
                self.came(&path, bytes);
            }
            ToHost::Delete(path) => {
                if !self.carries(&path) || self.holder(&path).is_some_and(|s| s != slot) {
                    self.dropped += 1;
                    return;
                }
                self.out.push(Out::Said(format!("{} deleted {path}", self.name_of(slot))));
                self.out.push(Out::Remove(path.clone()));
                self.went(&path);
            }
            ToHost::Idea(text) => self.guest_word(slot, |r, by| r.idea(by, &text).map(|_| ())),
            ToHost::Comment { idea, text } => self.guest_word(slot, |r, by| r.comment(by, idea, &text)),
            ToHost::Vote { idea, vote } => self.guest_word(slot, |r, _| r.vote(slot, idea, vote)),
            ToHost::Note(text) => self.guest_word(slot, |r, by| r.note(by, &text)),
            ToHost::Ok(hash) => self.guest_word(slot, |r, _| r.ok(slot, &hash)),
            ToHost::BringIn(idea) => self.guest_word(slot, |r, _| r.bring_in(idea)),
            ToHost::Since(revs) => {
                for (path, rev) in revs {
                    let since: Vec<Logged> = self.texts.since(&path, rev).to_vec();
                    for logged in since {
                        self.send(peer, &ToGuest::Changed { path: path.clone(), logged });
                    }
                }
            }
        }
    }

    /// The first word of a machine asking in: another build is told so;
    /// one coming back to its place is let in at once (its key is iroh's,
    /// proven); a full JAM is said; else it waits for the host.
    fn hello(&mut self, peer: u32, key: [u8; 32], version: u32, build: &str, name: &str) {
        if version != VERSION || build != self.build {
            self.refuse(peer, Refusal::OtherBuild);
            return;
        }
        if let Some(slot) = self.seats.iter().position(|s| s.as_ref().is_some_and(|s| s.key == Some(key))) {
            self.knocking.remove(&peer);
            if let Some(old) = self.seats[slot].as_ref().and_then(|s| s.peer) {
                // Its old connection, not yet noticed as lost.
                self.peers.remove(&old);
                self.out.push(Out::Close(old));
            }
            if let Some(seat) = &mut self.seats[slot] {
                (seat.peer, seat.away) = (Some(peer), None);
            }
            self.seat(peer, slot as u8);
            return;
        }
        if self.seats.iter().all(Option::is_some) {
            self.refuse(peer, Refusal::Full);
            return;
        }
        let name = crate::net::wire::cut(name.trim(), MOST_NAME).to_string();
        if let Some(knock) = self.knocking.get_mut(&peer) {
            knock.name = Some(if name.is_empty() { "?".into() } else { name });
        }
    }

    /// The host lets the machine asking in as `peer` in: it takes the first
    /// free place. False if it no longer asks or has said nothing yet, or
    /// the JAM is full.
    pub fn let_in(&mut self, peer: u32) -> bool {
        let Some(Knock { key, name: Some(name), .. }) = self.knocking.get(&peer).cloned() else { return false };
        let Some(slot) = self.seats.iter().position(Option::is_none) else { return false };
        self.knocking.remove(&peer);
        self.seats[slot] = Some(Seat { key: Some(key), name: self.unique(&name), open: None, peer: Some(peer), away: None });
        self.seat(peer, slot as u8);
        true
    }

    /// A name not taken by another: "Anna", then "Anna 2".
    fn unique(&self, name: &str) -> String {
        let taken = |n: &str| self.seats.iter().flatten().any(|s| s.name == n);
        if !taken(name) {
            return name.to_string();
        }
        (2..).map(|n| format!("{} {n}", crate::net::wire::cut(name, MOST_NAME - 3))).find(|n| !taken(n)).expect("a free name")
    }

    /// `peer` sits at `slot`: welcomed, the files' list sent, everyone told.
    fn seat(&mut self, peer: u32, slot: u8) {
        self.peers.insert(peer, slot);
        let welcome = ToGuest::Welcome { jam: self.jam, title: self.title.clone(), game: self.game.clone(), slot };
        self.send(peer, &welcome);
        let manifest = self.manifest();
        self.send(peer, &ToGuest::Manifest(manifest));
        self.send(peer, &ToGuest::Revisions(self.texts.revisions()));
        self.tell_people();
        for (s, c) in self.cursors() {
            if s != slot {
                self.send(peer, &ToGuest::Cursor { slot: s, at: Some(c) });
            }
        }
        self.send(peer, &ToGuest::Locks(self.locks()));
        self.send(peer, &ToGuest::Round(Box::new(self.rounds.view_for(slot))));
        if let Some(play) = self.play.clone() {
            self.send(peer, &ToGuest::Play(play));
        }
    }

    /// The files of `hashes` sent to `peer` in pieces; a hash the JAM does
    /// not carry is dropped.
    fn pieces(&mut self, peer: u32, hashes: &[String]) {
        for hash in hashes {
            let Some(bytes) = self.shared.bytes.get(hash).cloned() else {
                self.dropped += 1;
                continue;
            };
            let size = bytes.len() as u64;
            let mut at = 0usize;
            loop {
                let end = (at + PIECE).min(bytes.len());
                self.send(peer, &ToGuest::Piece { hash: hash.clone(), at: at as u64, size, bytes: bytes[at..end].to_vec() });
                at = end;
                if at >= bytes.len() {
                    break;
                }
            }
        }
    }

    /// The connection of `peer` ended: one asking in is forgotten, a person
    /// is away, their place kept `AWAY_KEPT`.
    pub fn gone(&mut self, peer: u32, now: Instant) {
        self.knocking.remove(&peer);
        if let Some(slot) = self.peers.remove(&peer) {
            if let Some(seat) = &mut self.seats[slot as usize] {
                (seat.peer, seat.away) = (None, Some(now));
            }
            self.set_cursor(slot, None);
            self.free_locks(slot);
            self.tell_people();
        }
    }

    /// Places held longer than `AWAY_KEPT` for someone away are freed.
    pub fn tick(&mut self, now: Instant) {
        let mut freed = false;
        for seat in &mut self.seats {
            if seat.as_ref().is_some_and(|s| s.away.is_some_and(|at| now.duration_since(at) >= AWAY_KEPT)) {
                *seat = None;
                freed = true;
            }
        }
        if freed {
            self.tell_people();
        }
    }

    /// The host takes the person at `slot` out of the JAM (REMOVE), or turns
    /// away the machine asking in as `peer` (`refuse_knock`); either may not
    /// come back.
    pub fn remove(&mut self, slot: u8) {
        if slot == 0 {
            return;
        }
        let Some(seat) = self.seats.get_mut(slot as usize).and_then(Option::take) else { return };
        if let Some(key) = seat.key {
            self.removed.insert(key);
        }
        if let Some(peer) = seat.peer {
            self.peers.remove(&peer);
            self.refuse(peer, Refusal::Removed);
        }
        self.set_cursor(slot, None);
        self.free_locks(slot);
        self.tell_people();
    }

    pub fn refuse_knock(&mut self, peer: u32) {
        if let Some(knock) = self.knocking.get(&peer) {
            self.removed.insert(knock.key);
            self.refuse(peer, Refusal::Removed);
        }
    }

    /// The host's own open file.
    pub fn opened(&mut self, open: Option<String>) {
        if let Some(seat) = &mut self.seats[0]
            && seat.open != open
        {
            seat.open = open;
            self.tell_people();
        }
    }

    /// The files carried change (a guest joining later gets these).
    pub fn share(&mut self, shared: Shared) {
        self.shared = shared;
    }

    /// The host ends the JAM: everyone told, every connection ended.
    pub fn end(&mut self) {
        for peer in self.peers.keys().chain(self.knocking.keys()).copied().collect::<Vec<_>>() {
            self.send(peer, &ToGuest::Ended);
            self.out.push(Out::Close(peer));
        }
        self.peers.clear();
        self.knocking.clear();
    }
}
