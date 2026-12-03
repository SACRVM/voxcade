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

pub mod ai;
pub mod build;
pub mod copies;
pub mod guest;
pub mod history;
pub mod host;
pub mod names;
pub mod ot;
pub mod round;
pub mod texts;
pub mod wire;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, bail};
use matchmaker_protocol as mm;

use crate::files::Store;
use crate::net::quic::{self, Event, Quic, Reach, Wake};

pub use guest::{Guest, Standing};
pub use host::{Host, Knock, Shared};
pub use ot::Change;
pub use wire::{Entry, Person, Refusal};

/// A network game's datagram on a JAM's connection: the peer there, its
/// bytes.
type Datagram = (u32, Vec<u8>);

/// How long a guest waits for the host to take a file it made or deleted.
const ASK_ANSWERED: Duration = Duration::from_secs(5);

/// A file the JAM no longer has moved out of a guest's copy: to the
/// system's trash, else beside the config folder's JAM.
fn set_aside(file: &Path, places: &Places, path: &str) {
    if places.system_trash && trash::delete(file).is_ok() {
        return;
    }
    let to = places.aside.join(path);
    if let Some(folder) = to.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::rename(file, &to);
}

/// How often a guest whose connection is lost tries again.
const RETRY: Duration = Duration::from_secs(3);

/// A shared text is written to the disk so long after its last change.
pub const WRITE_AFTER: Duration = Duration::from_secs(1);

/// How often the disk is looked at for a shared text changed outside.
const LOOK_EVERY: Duration = Duration::from_secs(1);

/// The shared texts on this machine's disk: the host's folder or a
/// guest's copy, written a second after the last change, each file's time
/// as last written, so a change made outside is seen.
#[derive(Default)]
struct Disk {
    due: BTreeMap<String, Instant>,
    seen: BTreeMap<String, Option<SystemTime>>,
    look_at: Option<Instant>,
    /// The folder's other files as last seen (their times), when to look
    /// at the folder next, and a guest's asks of files made or deleted in
    /// its copy, with when asked.
    files: BTreeMap<String, Option<SystemTime>>,
    folder_at: Option<Instant>,
    asked: BTreeMap<String, Instant>,
}

/// What a look at a game folder found besides the shared texts' contents:
/// files there the JAM does not carry, files changed (by their time), files
/// carried but gone.
#[derive(Default)]
struct Found {
    new: Vec<(String, PathBuf)>,
    changed: Vec<(String, PathBuf)>,
    missing: Vec<String>,
}

fn modified(file: &Path) -> Option<SystemTime> {
    std::fs::metadata(file).and_then(|m| m.modified()).ok()
}

impl Disk {
    /// The folder `dir` looked at once a second against the files the JAM
    /// carries (`carried`); the shared texts' contents are `look`'s.
    fn look_folder(&mut self, dir: &Path, now: Instant, carried: &std::collections::BTreeSet<String>) -> Found {
        let mut found = Found::default();
        if self.folder_at.is_some_and(|at| now < at) {
            return found;
        }
        self.folder_at = Some(now + LOOK_EVERY);
        let folder = names::look(dir);
        for (path, file) in &folder.files {
            let stamp = modified(file);
            let before = self.files.insert(path.clone(), stamp);
            if !carried.contains(path) {
                found.new.push((path.clone(), file.clone()));
            } else if before.is_some_and(|b| b != stamp) {
                found.changed.push((path.clone(), file.clone()));
            }
        }
        for path in carried {
            if !folder.files.contains_key(path) {
                found.missing.push(path.clone());
            }
        }
        self.files.retain(|p, _| folder.files.contains_key(p));
        found
    }

    /// A file written here by the JAM: not seen as changed.
    fn wrote(&mut self, dir: &Path, path: &str) {
        let stamp = modified(&dir.join(path));
        self.files.insert(path.to_string(), stamp);
        self.seen.insert(path.to_string(), stamp);
    }

    /// `path` changed: written a second from now.
    fn changed(&mut self, path: &str, now: Instant) {
        self.due.insert(path.to_string(), now);
    }

    /// The texts due written into `dir` (`text` gives each); trouble said.
    fn write(&mut self, dir: &Path, now: Instant, text: impl Fn(&str) -> Option<String>, said: &mut Vec<Happened>) {
        let due: Vec<String> = self.due.iter().filter(|(_, at)| now.duration_since(**at) >= WRITE_AFTER).map(|(p, _)| p.clone()).collect();
        for path in due {
            self.due.remove(&path);
            self.write_now(dir, &path, &text, said);
        }
    }

    fn write_now(&mut self, dir: &Path, path: &str, text: &impl Fn(&str) -> Option<String>, said: &mut Vec<Happened>) {
        let Some(text) = text(path) else { return };
        let file = dir.join(path);
        if std::fs::read_to_string(&file).is_ok_and(|t| t == text) {
            self.seen.insert(path.to_string(), modified(&file));
            return;
        }
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        match crate::blocks::save_at_once(&file, text.as_bytes()) {
            Ok(()) => {
                self.seen.insert(path.to_string(), modified(&file));
            }
            Err(e) => said.push(Happened::Said(format!("writing {path}: {e:#}"))),
        }
    }

    /// Everything due written now (the JAM ends, the game is played).
    fn flush(&mut self, dir: &Path, text: impl Fn(&str) -> Option<String>, said: &mut Vec<Happened>) {
        for path in std::mem::take(&mut self.due).into_keys() {
            self.write_now(dir, &path, &text, said);
        }
    }

    /// The shared texts in `paths` whose file changed on disk since last
    /// written or looked at, not waiting to be written, with what they hold
    /// (once a second).
    fn look<'a>(&mut self, dir: &Path, now: Instant, paths: impl Iterator<Item = &'a str>) -> Vec<(String, String)> {
        if self.look_at.is_some_and(|at| now < at) {
            return Vec::new();
        }
        self.look_at = Some(now + LOOK_EVERY);
        let mut changed = Vec::new();
        for path in paths {
            let file = dir.join(path);
            let stamp = modified(&file);
            if self.due.contains_key(path) || self.seen.get(path) == Some(&stamp) {
                continue;
            }
            let first = !self.seen.contains_key(path);
            self.seen.insert(path.to_string(), stamp);
            if first {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&file) {
                changed.push((path.to_string(), text));
            }
        }
        changed
    }
}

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

/// The answer to asking to hold files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    Held,
    /// Asked of the host: held once `holder` says so.
    Asked,
    /// The person at this place holds one of them.
    Taken(u8),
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
    /// The host's PLAY plays these files, every one of them here now (a
    /// guest joins its network game), or PLAY stopped (None).
    Play(Option<crate::files::Set>),
}

/// One side of a JAM.
enum Role {
    Host { host: Box<Host>, dir: PathBuf, code: Option<String>, taken: usize, undo: BTreeMap<String, texts::Undo>, shown: Vec<(String, Change)> },
    Guest(Box<Joined>),
}

/// A guest's JAM: the host's connection, its copy.
struct Joined {
    guest: Guest,
    /// What it connects with: a code, until the matchmaker found its room.
    looking: bool,
    host_key: Option<[u8; 32]>,
    host_peer: Option<u32>,
    /// The host's connection before it was lost: its last messages may
    /// come after the news that it ended.
    last_peer: Option<u32>,
    /// The four signs to say while it asks in.
    signs: Option<String>,
    /// The copy's folder once written, and the files' list waiting for
    /// the guest's yes to overwrite its own changes.
    copy: Option<PathBuf>,
    waiting: Option<Vec<Entry>>,
    /// The host's ticket (to connect again), the name gone by, and since
    /// when the connection is lost, when to try again.
    ticket: Option<String>,
    name: String,
    lost: Option<Instant>,
    retry_at: Option<Instant>,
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
    disk: Disk,
    /// The network game's datagrams on this JAM's connections
    /// (`link`): where those that came go, and what to send.
    pipe: Option<(mpsc::Sender<Datagram>, mpsc::Receiver<Datagram>)>,
    /// The set of files PLAY plays (the host's last, as a guest heard it),
    /// by path and hash; whether it plays.
    play: Option<crate::files::Set>,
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
        let rounds = std::fs::read_to_string(rounds_file(&places, id)).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        let host = Host::new(id, title, &game, name, shared).with_rounds(rounds);
        let happened = said.into_iter().map(Happened::Said).collect();
        Ok(Self { net: Net::Starting(start(reach, wake)), role: Role::Host { host: Box::new(host), dir: dir.to_path_buf(), code: None, taken: 1, undo: BTreeMap::new(), shown: Vec::new() }, places, happened, joining: None, over: false, disk: Disk::default(), pipe: None, play: None })
    }

    /// Joins the JAM of a code or a ticket, going by `name`.
    pub fn join(text: &str, name: &str, places: Places, reach: Reach, wake: Option<Wake>) -> Self {
        let joined = Joined { guest: Guest::new(name, places.store.clone()), looking: false, host_key: None, host_peer: None, last_peer: None, signs: None, copy: None, waiting: None, ticket: None, name: name.to_string(), lost: None, retry_at: None };
        Self { net: Net::Starting(start(reach, wake)), role: Role::Guest(Box::new(joined)), places, happened: Vec::new(), joining: Some(text.trim().to_string()), over: false, disk: Disk::default(), pipe: None, play: None }
    }

    /// The round as this machine sees it.
    pub fn rounds(&self) -> Option<&round::Rounds> {
        match &self.role {
            Role::Host { host, .. } => Some(host.rounds()),
            Role::Guest(j) => j.guest.round(),
        }
    }

    /// A word of this machine's person in the round (`wire::ToHost`'s
    /// IDEA, COMMENT, VOTE, NOTE, OK, BRING IN): the host's taken at once,
    /// a guest's sent to the host.
    pub fn round_word(&mut self, word: wire::ToHost) {
        use wire::ToHost as W;
        match &mut self.role {
            Role::Host { host, .. } => {
                let _ = match word {
                    W::Idea(text) => host.round(|r, by| r.idea(by, &text).map(|_| ())),
                    W::Comment { idea, text } => host.round(|r, by| r.comment(by, idea, &text)),
                    W::Vote { idea, vote } => host.round(|r, _| r.vote(0, idea, vote)),
                    W::Note(text) => host.round(|r, by| r.note(by, &text)),
                    W::Ok(hash) => host.round(|r, _| r.ok(0, &hash)),
                    W::BringIn(idea) => host.round(|r, _| r.bring_in(idea)),
                    _ => Ok(()),
                };
            }
            Role::Guest(j) => j.guest.round_word(word),
        }
        self.flush();
    }

    /// The game master's part in the round (NEW, CANCEL ROUND, the page,
    /// BUILD's phases, UNDO, a line said): the host's alone, None on a
    /// guest.
    pub fn game_master<T>(&mut self, act: impl FnOnce(&mut round::Rounds, round::Author) -> Result<T, round::Refused>) -> Option<Result<T, round::Refused>> {
        let Role::Host { host, .. } = &mut self.role else { return None };
        let done = host.round(act);
        self.flush();
        Some(done)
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

    /// Whether `path` is a text edited together here.
    pub fn shares(&self, path: &str) -> bool {
        match &self.role {
            Role::Host { host, .. } => host.texts().has(path),
            Role::Guest(j) => j.copy.is_some() && j.guest.shares(path),
        }
    }

    /// A shared text as this machine shows it.
    pub fn view(&self, path: &str) -> Option<&str> {
        match &self.role {
            Role::Host { host, .. } => host.texts().text(path),
            Role::Guest(j) => j.guest.view(path),
        }
    }

    /// This machine's own change of the shared text `path` as shown.
    pub fn edit(&mut self, path: &str, change: Change) -> Result<(), ot::Misfit> {
        match &mut self.role {
            Role::Host { host, undo, .. } => {
                let before = host.texts().text(path).ok_or(ot::Misfit)?.to_string();
                host.edit(path, change.clone()).map_err(|_| ot::Misfit)?;
                undo.entry(path.to_string()).or_default().made(&change, &before);
            }
            Role::Guest(j) => j.guest.edit(path, change)?,
        }
        self.flush();
        Ok(())
    }

    /// This machine's last own step in `path` taken back (`forth`: done
    /// again): the change it made to the text shown.
    pub fn step(&mut self, path: &str, forth: bool) -> Option<Change> {
        let change = match &mut self.role {
            Role::Host { host, undo, .. } => {
                let text = host.texts().text(path)?.to_string();
                let stack = undo.get_mut(path)?;
                let change = if forth { stack.forth(&text) } else { stack.back(&text) }?;
                host.edit(path, change.clone()).ok()?;
                Some(change)
            }
            Role::Guest(j) => j.guest.step(path, forth),
        };
        self.flush();
        change
    }

    /// Where this machine's cursor is (a shared text, from, to).
    pub fn cursor(&mut self, at: Option<(&str, usize, usize)>) {
        match &mut self.role {
            Role::Host { host, .. } => {
                let at = at.and_then(|(path, anchor, head)| Some(wire::Cursor { path: path.to_string(), rev: host.texts().rev(path)?, anchor, head }));
                host.cursor(at);
            }
            Role::Guest(j) => j.guest.cursor(at),
        }
        self.flush();
    }

    /// The others' cursors in the texts shown: their place (colour), the
    /// text, from, to.
    pub fn cursors(&self) -> Vec<(u8, String, usize, usize)> {
        match &self.role {
            Role::Host { host, .. } => host.cursors().into_iter().filter(|(s, _)| *s != 0).map(|(s, c)| (s, c.path, c.anchor, c.head)).collect(),
            Role::Guest(j) => j.guest.cursors().iter().map(|(&s, (p, a, h))| (s, p.clone(), *a, *h)).collect(),
        }
    }

    /// Others' changes of the texts shown since taken last, to show.
    pub fn take_shown(&mut self) -> Vec<(String, Change)> {
        match &mut self.role {
            Role::Host { shown, .. } => std::mem::take(shown),
            Role::Guest(j) => j.guest.take_shown(),
        }
    }

    /// Asks to hold `paths` (an editor opened on them): held now, asked
    /// of the host (a guest's), or held by the person at that place.
    pub fn lock(&mut self, paths: &[String]) -> Lock {
        let held = |holder: &dyn Fn(&str) -> Option<u8>, me: u8| {
            let others = paths.iter().filter_map(|p| holder(p)).find(|&s| s != me);
            match others {
                Some(s) => Some(Lock::Taken(s)),
                None if paths.iter().all(|p| holder(p) == Some(me)) => Some(Lock::Held),
                None => None,
            }
        };
        let answer = match &mut self.role {
            Role::Host { host, .. } => {
                if host.lock(0, paths) {
                    Lock::Held
                } else {
                    paths.iter().find_map(|p| host.holder(p)).map_or(Lock::Asked, Lock::Taken)
                }
            }
            Role::Guest(j) => {
                let me = match j.guest.standing() {
                    Standing::In { slot, .. } => *slot,
                    _ => return Lock::Asked,
                };
                match held(&|p| j.guest.holder(p), me) {
                    Some(answer) => answer,
                    None => {
                        j.guest.lock(paths.to_vec());
                        Lock::Asked
                    }
                }
            }
        };
        self.flush();
        answer
    }

    /// Gives `paths` back (the editor closed).
    pub fn unlock(&mut self, paths: &[String]) {
        match &mut self.role {
            Role::Host { host, .. } => host.unlock(0, paths),
            Role::Guest(j) => j.guest.unlock(paths.to_vec()),
        }
        self.flush();
    }

    /// Who holds `path` (or a folder it is in).
    pub fn holder(&self, path: &str) -> Option<u8> {
        match &self.role {
            Role::Host { host, .. } => host.holder(path),
            Role::Guest(j) => j.guest.holder(path),
        }
    }

    /// Who holds which files.
    pub fn locks(&self) -> Vec<(String, u8)> {
        match &self.role {
            Role::Host { host, .. } => host.locks(),
            Role::Guest(j) => j.guest.locks().to_vec(),
        }
    }

    /// The host takes `path` back from whoever holds it.
    pub fn take_back(&mut self, path: &str) {
        if let Role::Host { host, .. } = &mut self.role {
            host.take_back(path);
        }
        self.flush();
    }

    /// A link for a network game over this JAM's connections (stage 4's
    /// datagrams, `net::link::Link::through`): the host's to every person
    /// let in, a guest's to the host; datagrams from anyone else dropped.
    pub fn link(&mut self) -> crate::net::link::Link {
        let (came_tx, came) = mpsc::channel();
        let (out, out_rx) = mpsc::channel();
        self.pipe = Some((came_tx, out_rx));
        crate::net::link::Link::through(crate::net::link::Pipe { came, out })
    }

    /// The host's connection's number, where the network game's guest
    /// sends (a guest's).
    pub fn host_peer(&self) -> Option<u32> {
        match &self.role {
            Role::Guest(j) => j.host_peer,
            Role::Host { .. } => None,
        }
    }

    /// Where this machine keeps files by their hashes.
    pub fn store(&self) -> &Store {
        &self.places.store
    }

    /// The host plays the files `set` (PLAY, APPLY; every one in the store):
    /// every guest is told, and may want their bytes; None: PLAY stopped
    /// for all.
    pub fn play(&mut self, set: Option<crate::files::Set>) {
        let Role::Host { host, .. } = &mut self.role else { return };
        match set {
            Some(set) => {
                let bytes = set.iter().filter_map(|(p, h)| self.places.store.get(h).ok().map(|f| (p.clone(), f.bytes.to_vec()))).collect();
                host.play(&set, bytes);
                self.play = Some(set);
            }
            None => {
                host.stop();
                self.play = None;
            }
        }
        self.flush();
    }

    /// The set PLAY plays now, if it plays.
    pub fn playing(&self) -> Option<&crate::files::Set> {
        self.play.as_ref()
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

    /// Every shared text waiting to be written, written now.
    pub fn write_all(&mut self) {
        let mut said = Vec::new();
        match &self.role {
            Role::Host { host, dir, .. } => self.disk.flush(dir, |p| host.texts().text(p).map(str::to_string), &mut said),
            Role::Guest(j) => {
                if let Some(copy) = &j.copy {
                    self.disk.flush(copy, |p| j.guest.shadow(p).map(str::to_string), &mut said);
                }
            }
        }
        self.happened.extend(said);
    }

    /// Leaves the JAM (the host: ends it for everyone). Every copy stays.
    pub fn leave(&mut self) {
        self.write_all();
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
        self.reconnect(now);
        self.after();
        self.flush();
        self.disk_work(now);
        self.flush();
        std::mem::take(&mut self.happened)
    }

    /// The shared texts on the disk: written a second after their last
    /// change; a file changed there from outside goes in as a change by
    /// DISK on the host, and is put back from the host's text on a guest.
    fn disk_work(&mut self, now: Instant) {
        let mut said = Vec::new();
        match &mut self.role {
            Role::Host { host, dir, .. } => {
                // Files new, changed and gone in the host's folder (its
                // editors, its agent, anything outside the JAM).
                let carried: std::collections::BTreeSet<String> = host.entries().iter().map(|e| e.path.clone()).collect();
                let found = self.disk.look_folder(dir, now, &carried);
                let changed: Vec<(String, PathBuf)> = found.changed.into_iter().filter(|(p, _)| !host.texts().has(p)).collect();
                for (path, file) in found.new.into_iter().chain(changed) {
                    match std::fs::read(&file) {
                        Ok(bytes) if bytes.len() as u64 <= names::MOST_FILE_BYTES => host.came(&path, bytes),
                        Ok(_) => said.push(Happened::Said(format!("{path}: more than a JAM carries in one file, not sent"))),
                        Err(_) => {}
                    }
                }
                for path in found.missing {
                    // (A text waiting to be written is not gone.)
                    if !self.disk.due.contains_key(&path) {
                        host.went(&path);
                        said.push(Happened::Said(format!("{path}: gone from the folder, gone from the JAM")));
                    }
                }
                self.disk.write(dir, now, |p| host.texts().text(p).map(str::to_string), &mut said);
                let paths: Vec<String> = host.texts().revisions().into_iter().map(|(p, _)| p).collect();
                for (path, text) in self.disk.look(dir, now, paths.iter().map(String::as_str)) {
                    if host.texts().text(&path) != Some(text.as_str()) {
                        // (Its own undo hears of it as it is logged.)
                        if host.disk(&path, &text).is_ok() {
                            said.push(Happened::Said(format!("{path}: changed on the disk, taken into the JAM")));
                        }
                    }
                }
            }
            Role::Guest(j) => {
                let Some(copy) = j.copy.clone() else { return };
                let me = match j.guest.standing() {
                    Standing::In { slot, .. } => *slot,
                    _ => u8::MAX,
                };
                // Files the host sent since, and files gone.
                let (files, gone) = j.guest.take_files();
                for e in files {
                    // (A file it made itself is answered so.)
                    self.disk.asked.remove(&e.path);
                    if j.guest.shares(&e.path) && copy.join(&e.path).is_file() {
                        continue;
                    }
                    match self.places.store.get(&e.hash).and_then(|f| {
                        let file = copy.join(&e.path);
                        if let Some(folder) = file.parent() {
                            std::fs::create_dir_all(folder)?;
                        }
                        crate::blocks::save_at_once(&file, &f.bytes)
                    }) {
                        Ok(()) => {
                            self.disk.wrote(&copy, &e.path);
                            self.disk.asked.remove(&e.path);
                            said.push(Happened::Said(format!("{}: from the JAM", e.path)));
                        }
                        Err(e2) => said.push(Happened::Said(format!("writing {}: {e2:#}", e.path))),
                    }
                }
                for path in gone {
                    self.disk.asked.remove(&path);
                    self.disk.due.remove(&path);
                    let file = copy.join(&path);
                    if file.is_file() {
                        set_aside(&file, &self.places, &path);
                    }
                    said.push(Happened::Said(format!("{path}: deleted in the JAM")));
                }
                for path in j.guest.take_shadows() {
                    self.disk.changed(&path, now);
                }
                self.disk.write(&copy, now, |p| j.guest.shadow(p).map(str::to_string), &mut said);
                let paths: Vec<String> = j.guest.texts_shared();
                for (path, text) in self.disk.look(&copy, now, paths.iter().map(String::as_str)) {
                    if j.guest.shadow(&path).is_none_or(|s| s == text) {
                        continue;
                    }
                    // A file it holds (its editor saved it): its own change.
                    if j.guest.holder(&path) == Some(me)
                        && let Some(view) = j.guest.view(&path).map(str::to_string)
                        && j.guest.edit(&path, Change::between(&view, &text)).is_ok()
                    {
                        continue;
                    }
                    self.disk.changed(&path, now - WRITE_AFTER);
                    // What was written there is kept beside, not lost.
                    let kept = self.places.aside.join(format!("{path} (yours)"));
                    let _ = kept.parent().map(std::fs::create_dir_all);
                    let where_ = if std::fs::write(&kept, &text).is_ok() { format!("; what was written is kept in {}", kept.display()) } else { String::new() };
                    said.push(Happened::Said(format!("{path}: changed in your copy while not yours to change, put back as the JAM has it{where_}")));
                }
                // Files made and deleted in the copy: asked of the host;
                // another file changed there: put back.
                let entries: BTreeMap<String, String> = j.guest.entries().iter().map(|e| (e.path.clone(), e.hash.clone())).collect();
                let carried: std::collections::BTreeSet<String> = entries.keys().cloned().collect();
                let found = self.disk.look_folder(&copy, now, &carried);
                for (path, file) in found.new {
                    if self.disk.asked.contains_key(&path) {
                        continue;
                    }
                    self.disk.asked.insert(path.clone(), now);
                    match std::fs::read(&file) {
                        Ok(bytes) if bytes.len() <= wire::MOST_MADE => j.guest.make(&path, bytes),
                        Ok(_) => said.push(Happened::Said(format!("{path}: too big to add from here ({} KB at most): give it to the host", wire::MOST_MADE >> 10))),
                        Err(_) => {}
                    }
                }
                for path in found.missing {
                    if !self.disk.asked.contains_key(&path) && !self.disk.due.contains_key(&path) {
                        self.disk.asked.insert(path.clone(), now);
                        j.guest.delete(&path);
                    }
                }
                for (path, _) in found.changed {
                    if j.guest.shares(&path) {
                        continue;
                    }
                    if let Some(hash) = entries.get(&path)
                        && let Ok(f) = self.places.store.get(hash)
                        && std::fs::read(copy.join(&path)).is_ok_and(|b| crate::files::hash(&b) != *hash)
                        && crate::blocks::save_at_once(&copy.join(&path), &f.bytes).is_ok()
                    {
                        self.disk.wrote(&copy, &path);
                        said.push(Happened::Said(format!("{path}: changed in your copy outside the JAM, put back as the JAM has it")));
                    }
                }
                // An ask the host did not take within a while: a deleted
                // file comes back, a made one stays the guest's alone.
                let late: Vec<String> = self.disk.asked.iter().filter(|(_, at)| now.duration_since(**at) >= ASK_ANSWERED).map(|(p, _)| p.clone()).collect();
                for path in late {
                    self.disk.asked.remove(&path);
                    if let Some(hash) = entries.get(&path) {
                        if let Ok(f) = self.places.store.get(hash)
                            && crate::blocks::save_at_once(&copy.join(&path), &f.bytes).is_ok()
                        {
                            self.disk.wrote(&copy, &path);
                            said.push(Happened::Said(format!("{path}: the JAM keeps it (another holds it, or it may not go): put back")));
                        }
                    } else if copy.join(&path).is_file() {
                        said.push(Happened::Said(format!("{path}: not taken into the JAM, it stays in your copy alone")));
                        self.disk.asked.insert(path, now + Duration::from_secs(3600 * 24));
                    }
                }
                self.disk.write(&copy, now, |p| j.guest.shadow(p).map(str::to_string), &mut said);
            }
        }
        self.happened.extend(said);
    }

    /// A guest whose connection is lost tries again now and then, until
    /// the host no longer keeps its place.
    fn reconnect(&mut self, now: Instant) {
        let (Role::Guest(j), Net::Up(q)) = (&mut self.role, &self.net) else { return };
        let Some(lost) = j.lost else { return };
        // The host's last word came after the news of the end.
        let ended = match j.guest.standing() {
            Standing::Ended => Some("the host ended the JAM".to_string()),
            Standing::Refused(r) => Some(refusal_words(*r).to_string()),
            _ => None,
        };
        if let Some(why) = ended {
            j.lost = None;
            self.end_with(why);
            return;
        }
        if now.duration_since(lost) >= host::AWAY_KEPT {
            j.lost = None;
            self.end_with("the host could not be reached again".into());
            return;
        }
        if j.retry_at.is_some_and(|at| now >= at)
            && let Some(ticket) = &j.ticket
        {
            j.retry_at = Some(now + RETRY);
            let _ = q.connect(ticket);
        }
    }

    /// Whether a guest's connection is lost and it is connecting again.
    pub fn reconnecting(&self) -> bool {
        matches!(&self.role, Role::Guest(j) if j.lost.is_some())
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
                        Ok(key) => (j.host_key, j.ticket) = (Some(key), Some(text)),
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
            (Role::Host { host, .. }, Event::Datagram { peer, bytes, .. }) => {
                if host.seated(peer)
                    && let Some((came, _)) = &self.pipe
                {
                    let _ = came.send((peer, bytes));
                }
            }
            (Role::Guest(j), Event::Datagram { peer, bytes, .. }) if Some(peer) == j.host_peer => {
                if let Some((came, _)) = &self.pipe {
                    let _ = came.send((peer, bytes));
                }
            }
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
                    Ok(key) => (j.host_key, j.ticket) = (Some(key), Some(found.ticket)),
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
                if j.lost.take().is_some() {
                    j.retry_at = None;
                    j.guest.again(&j.name);
                    self.happened.push(Happened::Said("connected to the host again".into()));
                }
            }
            (Role::Guest(_), Event::Joined { peer, .. }) => q.close(peer),
            (Role::Guest(j), Event::Message { peer, bytes }) if Some(peer) == j.host_peer || Some(peer) == j.last_peer => j.guest.message(&bytes),
            (Role::Guest(j), Event::Gone { peer, why }) if Some(peer) == j.host_peer => {
                j.host_peer = None;
                j.last_peer = Some(peer);
                // Let in and lost: connecting again, for as long as the host
                // keeps the place.
                if matches!(j.guest.standing(), Standing::In { .. }) && j.ticket.is_some() && !self.over {
                    j.lost.get_or_insert(now);
                    j.retry_at = Some(now + RETRY);
                    self.happened.push(Happened::Said(format!("the connection to the host is lost ({why}): connecting again")));
                    return;
                }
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
            // (Connecting again fails until the host is there: not said each time.)
            (Role::Guest(j), Event::Trouble(_)) if j.lost.is_some() => {}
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
        if let Some(play) = j.guest.take_play() {
            self.play = play.clone();
            self.happened.push(Happened::Play(play));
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
        if let Some((_, out)) = &self.pipe {
            for (peer, bytes) in out.try_iter() {
                q.send(peer, bytes);
            }
        }
        match &mut self.role {
            Role::Host { host, taken, undo, shown, dir, .. } => {
                for out in host.take() {
                    match out {
                        host::Out::Send(peer, bytes) => q.message(peer, bytes),
                        host::Out::Close(peer) => q.close(peer),
                        host::Out::Write(path, bytes) => {
                            let file = dir.join(&path);
                            let written = file.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(anyhow::Error::from).and_then(|()| crate::blocks::save_at_once(&file, &bytes));
                            match written {
                                Ok(()) => self.disk.wrote(dir, &path),
                                Err(e) => self.happened.push(Happened::Said(format!("writing {path}: {e:#}"))),
                            }
                        }
                        host::Out::Remove(path) => {
                            set_aside(&dir.join(&path), &self.places, &path);
                            self.disk.files.remove(&path);
                            self.disk.due.remove(&path);
                        }
                        host::Out::Said(line) => self.happened.push(Happened::Said(line)),
                        host::Out::Round => {
                            let kept = toml::to_string(host.rounds()).map_err(anyhow::Error::from).and_then(|text| {
                                let file = rounds_file(&self.places, host.jam());
                                std::fs::create_dir_all(file.parent().expect("a folder"))?;
                                crate::blocks::save_at_once(&file, text.as_bytes())
                            });
                            if let Err(e) = kept {
                                self.happened.push(Happened::Said(format!("keeping the round: {e:#}")));
                            }
                        }
                        host::Out::Changed(path, logged) => {
                            self.disk.changed(&path, Instant::now());
                            if logged.author != 0 {
                                if let Some(stack) = undo.get_mut(&path) {
                                    stack.came(&logged.change);
                                }
                                shown.push((path, logged.change));
                            }
                        }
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

/// Where the host keeps a JAM's rounds (its ideas, pages and parked ideas:
/// never in the game folder, so the agent never reads them and UNDO never
/// takes them back).
fn rounds_file(places: &Places, jam: [u8; 16]) -> PathBuf {
    let id: String = jam.iter().map(|b| format!("{b:02x}")).collect();
    places.book.parent().unwrap_or(Path::new(".")).join("rounds").join(format!("{id}.toml"))
}

/// What a guest hears of a refusal.
pub fn refusal_words(r: Refusal) -> &'static str {
    match r {
        Refusal::OtherBuild => "the host has another version of Voxcade: you need the same one",
        Refusal::Full => "the JAM is full (four people)",
        Refusal::Removed => "the host took you out of the JAM",
    }
}
