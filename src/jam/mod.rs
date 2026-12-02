//! GAME JAM: making a game together in the IDE (`docs/multiplayer-plan.md`,
//! stage 6 from step 4). One rule holds it small: the host is the truth.
//! The host's folder is the game; guests get a copy written only from what
//! the host sent; a guest may send only the messages of a written list
//! (`wire::ToHost`), everything else is dropped.
//!
//! Here the session: `names` what of a folder a JAM carries and whether
//! every system can hold it, `wire` the messages, `host` and `guest` the
//! two sides without I/O, `copies` where the game lies on each machine,
//! and `Jam`, the network's glue over iroh (`net::quic`): a JAM is hosted
//! by a code of our matchmaker (or its ticket) and joined by it, every
//! machine let in by the four signs both screens show (`net::link::code`).

pub mod copies;
pub mod guest;
pub mod host;
pub mod names;
pub mod wire;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;

use anyhow::{Context, Result, bail};
use matchmaker_protocol as mm;

use crate::files::Store;
use crate::net::quic::{self, Event, Quic, Reach, Wake};

pub use guest::{Guest, Standing};
pub use host::{Host, Knock, Shared};
pub use wire::{Entry, Person, Refusal};

/// What the matchmaker knows a JAM's room by: only the same protocol and
/// build meet.
pub const APP: &str = "voxcade-jam";

fn version() -> String {
    format!("{}-{}", wire::VERSION, crate::net::machine::COMMIT)
}

/// Where a machine keeps what a JAM brings: the files by their hashes, the
/// book of JAM ids and copies, the projects folder copies go to, and where
/// a file set aside goes when the system's trash will not take it.
#[derive(Clone)]
pub struct Places {
    pub store: Store,
    pub book: PathBuf,
    pub projects: PathBuf,
    pub system_trash: bool,
    pub aside: PathBuf,
}

impl Places {
    /// This machine's, with copies going into `projects`.
    pub fn here(projects: &Path) -> Self {
        let jam = crate::settings::config_dir().join("jam");
        Self { store: Store::local(), book: copies::Book::path(), projects: projects.to_path_buf(), system_trash: true, aside: jam.join("set-aside") }
    }
}

/// What a JAM did that the window shows.
#[derive(Debug, PartialEq)]
pub enum Happened {
    /// A line for OUTPUT.
    Said(String),
    /// The guest's copy of the game is written (open it): its folder, and
    /// what was written anew.
    Copied { folder: PathBuf, written: Vec<String>, first: bool },
    /// The guest's copy holds changes of its own the host's files would
    /// overwrite: `update_copy` says whether to.
    OwnChanges(Vec<String>),
    /// The JAM is over here: why.
    Over(String),
}

/// One side of a JAM.
enum Role {
    Host { host: Box<Host>, dir: PathBuf, code: Option<String>, taken: usize },
    Guest(Box<Joined>),
}

/// A guest's JAM: the host's connection, its copy.
struct Joined {
    guest: Guest,
    /// What it connects with: a code, until the matchmaker found its room.
    looking: bool,
    host_key: Option<[u8; 32]>,
    host_peer: Option<u32>,
    /// The four signs to say while it asks in.
    signs: Option<String>,
    /// The copy's folder once written, and the files' list waiting for
    /// the guest's yes to overwrite its own changes.
    copy: Option<PathBuf>,
    waiting: Option<Vec<Entry>>,
}

/// The network under a JAM: starting (iroh takes a few seconds to reach
/// the relay), then up.
enum Net {
    Starting(mpsc::Receiver<Result<Quic>>),
    Up(Quic),
}

/// A JAM hosted or joined on this machine.
pub struct Jam {
    net: Net,
    role: Role,
    places: Places,
    happened: Vec<Happened>,
    /// A guest's: what it joins by (a code or a ticket), until the
    /// network is up.
    joining: Option<String>,
    over: bool,
}

/// Starts iroh on a thread of its own (it may wait for the relay).
fn start(reach: Reach, wake: Option<Wake>) -> mpsc::Receiver<Result<Quic>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let started = Quic::start_waking(reach, wake.clone());
        let _ = send.send(started);
        if let Some(wake) = wake {
            wake();
        }
    });
    receive
}

/// The folder `dir` looked at for a JAM, its text files' line ends made
/// `\n` where it can be hosted (said in the lines given back).
pub fn check(dir: &Path) -> (names::Folder, Vec<String>) {
    let folder = names::look(dir);
    if !folder.problems.is_empty() {
        return (folder, Vec::new());
    }
    let changed = names::unix_line_ends(&folder);
    let said = changed.iter().map(|p| format!("{p}: its line ends made \\n for the JAM")).collect();
    (folder, said)
}

/// The files of a checked folder, read.
pub fn shared(folder: &names::Folder) -> Result<Shared> {
    if let Some(problem) = folder.problems.first() {
        bail!("{problem}");
    }
    let mut files = Vec::new();
    for (name, path) in &folder.files {
        files.push((name.clone(), std::fs::read(path).with_context(|| format!("reading {}", path.display()))?));
    }
    Ok(Shared::of(files))
}

impl Jam {
    /// Hosts the game in `dir` (checked by `check`, without problems),
    /// titled `title`, going by `name`: its room opened at our matchmaker
    /// where one is known, else its ticket only.
    pub fn host(dir: &Path, title: &str, name: &str, places: Places, reach: Reach, wake: Option<Wake>) -> Result<Self> {
        let (folder, said) = check(dir);
        let shared = shared(&folder)?;
        let mut book = copies::Book::load(&places.book);
        let id = book.hosted(dir);
        book.save(&places.book)?;
        let game = dir.file_name().map(|n| names::nfc(&n.to_string_lossy())).unwrap_or_else(|| "game".into());
        let host = Host::new(id, title, &game, name, shared);
        let happened = said.into_iter().map(Happened::Said).collect();
        Ok(Self { net: Net::Starting(start(reach, wake)), role: Role::Host { host: Box::new(host), dir: dir.to_path_buf(), code: None, taken: 1 }, places, happened, joining: None, over: false })
    }

    /// Joins the JAM of a code or a ticket, going by `name`.
    pub fn join(text: &str, name: &str, places: Places, reach: Reach, wake: Option<Wake>) -> Self {
        let joined = Joined { guest: Guest::new(name, places.store.clone()), looking: false, host_key: None, host_peer: None, signs: None, copy: None, waiting: None };
        Self { net: Net::Starting(start(reach, wake)), role: Role::Guest(Box::new(joined)), places, happened: Vec::new(), joining: Some(text.trim().to_string()), over: false }
    }

    /// Whether this machine hosts.
    pub fn hosting(&self) -> bool {
        matches!(self.role, Role::Host { .. })
    }

    /// Whether the network is up yet.
    pub fn connected(&self) -> bool {
        matches!(self.net, Net::Up(_))
    }

    pub fn over(&self) -> bool {
        self.over
    }

    /// The host's code at our matchmaker, once given.
    pub fn code(&self) -> Option<&str> {
        match &self.role {
            Role::Host { code, .. } => code.as_deref(),
            Role::Guest(_) => None,
        }
    }

    /// The host's ticket, once the network is up.
    pub fn ticket(&self) -> Option<&str> {
        match (&self.net, &self.role) {
            (Net::Up(q), Role::Host { .. }) => Some(q.ticket()),
            _ => None,
        }
    }

    /// Who is there.
    pub fn people(&self) -> Vec<Person> {
        match &self.role {
            Role::Host { host, .. } => host.people(),
            Role::Guest(j) => j.guest.people().to_vec(),
        }
    }

    /// This machine's place (its colour), if it has one.
    pub fn slot(&self) -> Option<u8> {
        match &self.role {
            Role::Host { .. } => Some(0),
            Role::Guest(j) => match j.guest.standing() {
                Standing::In { slot, .. } => Some(*slot),
                _ => None,
            },
        }
    }

    /// A guest's standing (the host has none).
    pub fn standing(&self) -> Option<&Standing> {
        match &self.role {
            Role::Guest(j) => Some(j.guest.standing()),
            Role::Host { .. } => None,
        }
    }

    /// The four signs a guest says while it asks in.
    pub fn signs(&self) -> Option<&str> {
        match &self.role {
            Role::Guest(j) => j.signs.as_deref(),
            Role::Host { .. } => None,
        }
    }

    /// The files a guest still waits for: how many and their bytes.
    pub fn to_come(&self) -> (usize, u64) {
        match &self.role {
            Role::Guest(j) => j.guest.to_come(),
            Role::Host { .. } => (0, 0),
        }
    }

    /// The machines asking in, each with the four signs it says.
    pub fn knocking(&self) -> Vec<(Knock, String)> {
        match (&self.role, &self.net) {
            (Role::Host { host, .. }, Net::Up(q)) => host.knocking().into_iter().map(|k| {
                let signs = crate::net::link::code(&q.key(), &k.key);
                (k, signs)
            }).collect(),
            _ => Vec::new(),
        }
    }

    /// The game folder this machine works in: the host's, or the guest's
    /// copy once written.
    pub fn folder(&self) -> Option<&Path> {
        match &self.role {
            Role::Host { dir, .. } => Some(dir),
            Role::Guest(j) => j.copy.as_deref(),
        }
    }

    /// The host lets the machine `peer` in.
    pub fn let_in(&mut self, peer: u32) {
        if let Role::Host { host, .. } = &mut self.role {
            host.let_in(peer);
        }
        self.flush();
    }

    /// The host turns the machine asking in as `peer` away for this JAM.
    pub fn turn_away(&mut self, peer: u32) {
        if let Role::Host { host, .. } = &mut self.role {
            host.refuse_knock(peer);
        }
        self.flush();
    }

    /// The host takes the person at `slot` out (REMOVE).
    pub fn remove(&mut self, slot: u8) {
        if let Role::Host { host, .. } = &mut self.role {
            host.remove(slot);
        }
        self.flush();
    }

    /// The file this machine has open now.
    pub fn opened(&mut self, open: Option<String>) {
        match &mut self.role {
            Role::Host { host, .. } => host.opened(open),
            Role::Guest(j) => {
                if matches!(j.guest.standing(), Standing::In { .. }) {
                    j.guest.opened(open);
                }
            }
        }
        self.flush();
    }

    /// A guest's answer to `Happened::OwnChanges`: overwrite them with the
    /// host's files, or leave the JAM.
    pub fn update_copy(&mut self, yes: bool) {
        let Role::Guest(j) = &mut self.role else { return };
        let Some(entries) = j.waiting.take() else { return };
        if yes {
            self.write_copy(entries);
        } else {
            self.leave();
        }
    }

    /// Leaves the JAM (the host: ends it for everyone). Every copy stays.
    pub fn leave(&mut self) {
        match &mut self.role {
            Role::Host { host, .. } => host.end(),
            Role::Guest(j) => j.guest.leave(),
        }
        self.flush();
        if !self.over {
            self.over = true;
            let why = if self.hosting() { "you ended the JAM" } else { "you left the JAM" };
            self.happened.push(Happened::Over(why.into()));
        }
    }

    /// What happened since asked last, taken: the network read, the sides
    /// told, what they say sent.
    pub fn pump(&mut self, now: Instant) -> Vec<Happened> {
        if let Net::Starting(started) = &self.net {
            match started.try_recv() {
                Ok(Ok(q)) => self.up(q),
                Ok(Err(e)) => self.end_with(format!("the network would not start: {e:#}")),
                Err(mpsc::TryRecvError::Disconnected) => self.end_with("the network would not start".into()),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let events = match &self.net {
            Net::Up(q) => q.drain(),
            Net::Starting(_) => Vec::new(),
        };
        for event in events {
            self.event(event, now);
        }
        if let Role::Host { host, .. } = &mut self.role {
            host.tick(now);
        }
        self.after();
        self.flush();
        std::mem::take(&mut self.happened)
    }

    fn end_with(&mut self, why: String) {
        if !self.over {
            self.over = true;
            self.happened.push(Happened::Over(why));
        }
    }

    /// The network is up: the host opens its room, a guest connects.
    fn up(&mut self, q: Quic) {
        match &mut self.role {
            Role::Host { host, .. } => {
                if quic::matchmaker_known() {
                    q.open(mm::Room { app: APP.into(), version: version(), title: host.title().to_string(), seats: wire::MOST_PEOPLE as u32, taken: 1, attributes: Default::default(), ticket: String::new(), listed: false });
                }
            }
            Role::Guest(j) => {
                let text = self.joining.take().unwrap_or_default();
                match mm::tidy(&text) {
                    Some(code) if quic::matchmaker_known() => {
                        q.join(mm::Join { code, app: Some(APP.into()), version: Some(version()) });
                        j.looking = true;
                    }
                    _ => match q.connect(&text) {
                        Ok(key) => j.host_key = Some(key),
                        Err(e) => {
                            self.net = Net::Up(q);
                            self.end_with(format!("{e:#}"));
                            return;
                        }
                    },
                }
            }
        }
        self.net = Net::Up(q);
    }

    fn event(&mut self, event: Event, now: Instant) {
        let Net::Up(q) = &self.net else { return };
        match (&mut self.role, event) {
            (Role::Host { host, .. }, Event::Joined { peer, key }) => host.joined(peer, key),
            (Role::Host { host, .. }, Event::Message { peer, bytes }) => host.message(peer, &bytes),
            (Role::Host { host, .. }, Event::Gone { peer, .. }) => host.gone(peer, now),
            (Role::Host { code, .. }, Event::Code(c)) => {
                self.happened.push(Happened::Said(format!("the JAM's code: {c}")));
                *code = Some(c);
            }
            (Role::Guest(j), Event::Found(found)) if j.looking => {
                j.looking = false;
                match q.connect(&found.ticket) {
                    Ok(key) => j.host_key = Some(key),
                    Err(e) => self.happened.push(Happened::Over(format!("{e:#}"))),
                }
            }
            (Role::Guest(j), Event::Refused(refusal)) if j.looking => {
                j.looking = false;
                let why = refusal.text().to_string();
                self.over = true;
                self.happened.push(Happened::Over(why));
            }
            (Role::Guest(j), Event::Joined { peer, key }) if Some(key) == j.host_key && j.host_peer.is_none() => {
                j.host_peer = Some(peer);
                j.signs = Some(crate::net::link::code(&key, &q.key()));
            }
            (Role::Guest(_), Event::Joined { peer, .. }) => q.close(peer),
            (Role::Guest(j), Event::Message { peer, bytes }) if Some(peer) == j.host_peer => j.guest.message(&bytes),
            (Role::Guest(j), Event::Gone { peer, why }) if Some(peer) == j.host_peer => {
                j.host_peer = None;
                let said = match j.guest.standing() {
                    Standing::Ended => "the host ended the JAM".to_string(),
                    Standing::Refused(r) => refusal_words(*r).to_string(),
                    _ => format!("the connection to the host ended ({why})"),
                };
                if !self.over {
                    self.over = true;
                    self.happened.push(Happened::Over(said));
                }
            }
            (_, Event::Trouble(t)) => self.happened.push(Happened::Said(t)),
            _ => {}
        }
    }

    /// A guest's files' list complete: its copy written, or its own
    /// changes named first.
    fn after(&mut self) {
        let Role::Guest(j) = &mut self.role else { return };
        for t in j.guest.trouble() {
            self.happened.push(Happened::Said(t));
        }
        if let Standing::Refused(r) = j.guest.standing()
            && !self.over
        {
            self.over = true;
            self.happened.push(Happened::Over(refusal_words(*r).into()));
            return;
        }
        let Some(entries) = j.guest.take_manifest() else { return };
        for name in &j.guest.refused_names {
            self.happened.push(Happened::Said(format!("not written: {name}")));
        }
        if j.copy.is_none()
            && let Standing::In { jam, .. } = j.guest.standing()
            && let Some(copy) = copies::Book::load(&self.places.book).copy(jam)
        {
            let own = copies::own_changes(copy);
            if !own.is_empty() {
                j.waiting = Some(entries);
                self.happened.push(Happened::OwnChanges(own));
                return;
            }
        }
        self.write_copy(entries);
    }

    /// The guest's copy written as the host's files are.
    fn write_copy(&mut self, entries: Vec<Entry>) {
        let Role::Guest(j) = &mut self.role else { return };
        let Standing::In { jam, game, .. } = j.guest.standing().clone() else { return };
        let mut book = copies::Book::load(&self.places.book);
        let first = j.copy.is_none();
        let folder = match (&j.copy, book.copy(&jam)) {
            (Some(f), _) => f.clone(),
            (None, Some(copy)) => copy.folder.clone(),
            (None, None) => copies::new_folder(&self.places.projects, &game),
        };
        match copies::write(&folder, &entries, &self.places.store, self.places.system_trash, &self.places.aside) {
            Ok((copy, done)) => {
                book.wrote(&jam, copy);
                if let Err(e) = book.save(&self.places.book) {
                    self.happened.push(Happened::Said(format!("keeping the copy's place: {e:#}")));
                }
                for path in &done.trashed {
                    self.happened.push(Happened::Said(format!("{path}: not the host's, moved to the trash")));
                }
                j.copy = Some(folder.clone());
                self.happened.push(Happened::Copied { folder, written: done.written, first });
            }
            Err(e) => {
                self.happened.push(Happened::Said(format!("writing the copy: {e:#}")));
            }
        }
    }

    /// What the sides say, sent.
    fn flush(&mut self) {
        let Net::Up(q) = &self.net else { return };
        match &mut self.role {
            Role::Host { host, taken, .. } => {
                for out in host.take() {
                    match out {
                        host::Out::Send(peer, bytes) => q.message(peer, bytes),
                        host::Out::Close(peer) => q.close(peer),
                    }
                }
                // The room says how many are there.
                let now = host.people().len();
                if now != *taken {
                    *taken = now;
                    q.update(mm::Update { taken: Some(now as u32), ..Default::default() });
                }
            }
            Role::Guest(j) => {
                if let Some(peer) = j.host_peer {
                    for m in j.guest.take() {
                        q.message(peer, m.write());
                    }
                }
            }
        }
    }
}

/// What a guest hears of a refusal.
pub fn refusal_words(r: Refusal) -> &'static str {
    match r {
        Refusal::OtherBuild => "the host has another version of Voxcade: you need the same one",
        Refusal::Full => "the JAM is full (four people)",
        Refusal::Removed => "the host took you out of the JAM",
    }
}
