//! The host's side of a GAME JAM without any I/O (`docs/multiplayer-plan.md`,
//! "Joining a JAM"): who asks in and who is let in, the people and their
//! places, who is away and for how long, the files each guest wants. The
//! network's glue (`super::Jam`) hands it what came and sends what it says.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::wire::{Entry, MOST_NAME, MOST_PEOPLE, PIECE, Person, Refusal, ToGuest, ToHost, VERSION};

/// A person whose connection is lost keeps their name, colour and place
/// so long (the plan's "within minutes").
pub const AWAY_KEPT: Duration = Duration::from_secs(5 * 60);

/// What the host says to do: a message to a machine, or its connection
/// ended.
#[derive(Debug, PartialEq)]
pub enum Out {
    Send(u32, Vec<u8>),
    Close(u32),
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
    out: Vec<Out>,
    /// Messages from guests dropped as broken or not theirs to send.
    pub dropped: u32,
    build: String,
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
                self.tell_people();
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
        self.send(peer, &ToGuest::Manifest(self.shared.entries.clone()));
        self.tell_people();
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
