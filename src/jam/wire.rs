//! A GAME JAM's messages (`docs/multiplayer-plan.md`): what a guest may
//! send the host, a written list, and what the host sends its guests,
//! each in bytes of our own (`net::wire`'s numbers and texts) on iroh's
//! reliable messages (`net::quic::Quic::message`). A message that does not
//! read as one of these, or reads with bytes left over, is broken and
//! dropped, whatever it was meant to be.

use crate::net::wire::{Broken, Reader, Writer};

use super::names::{MOST_FILE_BYTES, MOST_FILES, MOST_PATH};
use super::ot::{Change, Step};
use super::round::MOST_WORDS;
use super::texts::{Logged, MOST_INSERT, MOST_TEXT};

/// The JAM's protocol; a machine speaking another is told so.
pub const VERSION: u32 = 1;

/// A piece of a file in one message (iroh's messages go up to 1 MB).
pub const PIECE: usize = 256 << 10;

/// The longest name a person goes by, and a build's.
pub const MOST_NAME: usize = 32;
const MOST_BUILD: usize = 64;
const MOST_TITLE: usize = 120;
const HASH: usize = 64;
/// At most so many people in a JAM: the host and three.
pub const MOST_PEOPLE: usize = 4;

/// What a guest may send the host. Nothing else is read.
#[derive(Clone, Debug, PartialEq)]
pub enum ToHost {
    /// The first word: the protocol and build it speaks, the name it goes by.
    Hello { version: u32, build: String, name: String },
    /// The files of the manifest its copy lacks, by their hashes.
    Want(Vec<String>),
    /// The file it has open in the main area now, if any.
    Opened(Option<String>),
    /// It leaves the JAM.
    Leave,
    /// A change of a shared text made on revision `rev`, its `seq`-th.
    Edit { path: String, rev: u64, seq: u64, change: Change },
    /// Where its cursor is (a selection from `anchor` to `head`) in a text
    /// at revision `rev`; None: in no shared text.
    Cursor(Option<Cursor>),
    /// Back after a lost connection: the revision of each text it holds,
    /// to be sent what followed.
    Since(Vec<(String, u64)>),
    /// Asks to hold these files (an editor opened on them; a path ending
    /// in `/` a folder), or gives them back.
    Lock(Vec<String>),
    Unlock(Vec<String>),
    /// A new file made in its copy (at most `MOST_MADE` bytes).
    Make { path: String, bytes: Vec<u8> },
    /// A file deleted in its copy.
    Delete(String),
    /// The round's words: an idea, a comment under one, a vote on one, a
    /// note on the page, an OK for the page whose text hashes so, a parked
    /// idea brought in (`round::Rounds` checks each against the phase).
    Idea(String),
    Comment { idea: u32, text: String },
    Vote { idea: u32, vote: Vote },
    Note(String),
    Ok(String),
    BringIn(u32),
}

pub use super::round::Vote;

/// The biggest new file a guest makes (a file's bytes in one message).
pub const MOST_MADE: usize = 900 << 10;

/// A cursor in a shared text, characters at a revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub path: String,
    pub rev: u64,
    pub anchor: usize,
    pub head: usize,
}

/// Why the host would not have a machine, or has it no longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Another protocol or build of Voxcade (the code view offers the API
    /// of its own build, so only the same commit joins).
    OtherBuild,
    /// Four are there already.
    Full,
    /// The host took it out of the JAM.
    Removed,
}

/// One person of the JAM as everyone sees them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// Their place, 0 the host's; their colour too.
    pub slot: u8,
    pub name: String,
    /// The file they have open, if any.
    pub open: Option<String>,
    /// Their connection is lost; their place is kept a while.
    pub away: bool,
}

/// A file of the game as the JAM carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub hash: String,
}

/// What the host sends a guest.
#[derive(Clone, Debug, PartialEq)]
pub enum ToGuest {
    Refused(Refusal),
    /// Let in: the JAM's id, the game's title and folder name, its place.
    Welcome { jam: [u8; 16], title: String, game: String, slot: u8 },
    /// Every file of the game folder as it stands.
    Manifest(Vec<Entry>),
    /// A piece of a file the guest wanted: its hash, where the piece
    /// begins, the file's size, the bytes.
    Piece { hash: String, at: u64, size: u64, bytes: Vec<u8> },
    /// Who is there.
    People(Vec<Person>),
    /// The host ended the JAM.
    Ended,
    /// The revision of each shared text the files' list holds.
    Revisions(Vec<(String, u64)>),
    /// A change of a shared text the host logged.
    Changed { path: String, logged: Logged },
    /// Where a person's cursor is now (None: in no shared text).
    Cursor { slot: u8, at: Option<Cursor> },
    /// Who holds which files (an editor open on them).
    Locks(Vec<(String, u8)>),
    /// A file new or changed (not a text edited together: those change by
    /// `Changed`); a new shared text says its revision.
    File { entry: Entry, rev: Option<u64> },
    /// A file gone from the game.
    Gone(String),
    /// PLAY plays these files (each path and hash: the set a network game
    /// plays sealed), or no more (STOP).
    Play(Vec<(String, String)>),
    Stop,
    /// The round as this guest sees it.
    Round(Box<super::round::Rounds>),
}

fn write_str(w: &mut Writer, s: &str, max: usize) {
    w.str(crate::net::wire::cut(s, max));
}

fn hash(r: &mut Reader<'_>) -> Result<String, Broken> {
    let h = r.str(HASH)?;
    if h.len() != HASH || !h.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
        return Err(Broken);
    }
    Ok(h)
}

fn path(r: &mut Reader<'_>) -> Result<String, Broken> {
    r.str(MOST_PATH)
}

fn option_path(r: &mut Reader<'_>) -> Result<Option<String>, Broken> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(path(r)?),
        _ => return Err(Broken),
    })
}

fn write_option(w: &mut Writer, s: &Option<String>) {
    match s {
        None => {
            w.u8(0);
        }
        Some(p) => {
            w.u8(1);
            write_str(w, p, MOST_PATH);
        }
    }
}

impl ToHost {
    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer::bare();
        match self {
            Self::Hello { version, build, name } => {
                w.u8(1).varint(*version as u64);
                write_str(&mut w, build, MOST_BUILD);
                write_str(&mut w, name, MOST_NAME);
            }
            Self::Want(hashes) => {
                w.u8(2).varint(hashes.len() as u64);
                for h in hashes {
                    w.str(h);
                }
            }
            Self::Opened(open) => {
                w.u8(3);
                write_option(&mut w, open);
            }
            Self::Leave => {
                w.u8(4);
            }
            Self::Edit { path, rev, seq, change } => {
                w.u8(5);
                write_str(&mut w, path, MOST_PATH);
                w.varint(*rev).varint(*seq);
                write_change(&mut w, change);
            }
            Self::Cursor(c) => {
                w.u8(6);
                write_cursor(&mut w, c);
            }
            Self::Since(revs) => {
                w.u8(7);
                write_revisions(&mut w, revs);
            }
            Self::Lock(paths) | Self::Unlock(paths) => {
                w.u8(if matches!(self, Self::Lock(_)) { 8 } else { 9 }).varint(paths.len() as u64);
                for p in paths {
                    write_str(&mut w, p, MOST_PATH);
                }
            }
            Self::Make { path, bytes } => {
                w.u8(10);
                write_str(&mut w, path, MOST_PATH);
                w.bytes(bytes);
            }
            Self::Delete(path) => {
                w.u8(11);
                write_str(&mut w, path, MOST_PATH);
            }
            Self::Idea(text) | Self::Note(text) => {
                w.u8(if matches!(self, Self::Idea(_)) { 12 } else { 15 });
                write_str(&mut w, text, MOST_WORDS);
            }
            Self::Comment { idea, text } => {
                w.u8(13).varint(*idea as u64);
                write_str(&mut w, text, MOST_WORDS);
            }
            Self::Vote { idea, vote } => {
                w.u8(14).varint(*idea as u64).u8(match vote {
                    Vote::None => 0,
                    Vote::Up => 1,
                    Vote::Not => 2,
                });
            }
            Self::Ok(hash) => {
                w.u8(16).str(hash);
            }
            Self::BringIn(idea) => {
                w.u8(17).varint(*idea as u64);
            }
        }
        w.buf
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Broken> {
        let mut r = Reader::bare(bytes);
        let message = match r.u8()? {
            1 => Self::Hello { version: r.u32()?, build: r.str(MOST_BUILD)?, name: r.str(MOST_NAME)? },
            2 => {
                let n = r.count(MOST_FILES)?;
                Self::Want((0..n).map(|_| hash(&mut r)).collect::<Result<_, _>>()?)
            }
            3 => Self::Opened(option_path(&mut r)?),
            4 => Self::Leave,
            5 => Self::Edit { path: path(&mut r)?, rev: r.varint()?, seq: r.varint()?, change: read_change(&mut r)? },
            6 => Self::Cursor(read_cursor(&mut r)?),
            7 => Self::Since(read_revisions(&mut r)?),
            kind @ (8 | 9) => {
                let n = r.count(16)?;
                let paths = (0..n).map(|_| path(&mut r)).collect::<Result<Vec<_>, _>>()?;
                if kind == 8 { Self::Lock(paths) } else { Self::Unlock(paths) }
            }
            10 => Self::Make { path: path(&mut r)?, bytes: r.bytes(MOST_MADE)?.to_vec() },
            11 => Self::Delete(path(&mut r)?),
            12 => Self::Idea(r.str(MOST_WORDS)?),
            13 => Self::Comment { idea: r.u32()?, text: r.str(MOST_WORDS)? },
            14 => Self::Vote {
                idea: r.u32()?,
                vote: match r.u8()? {
                    0 => Vote::None,
                    1 => Vote::Up,
                    2 => Vote::Not,
                    _ => return Err(Broken),
                },
            },
            15 => Self::Note(r.str(MOST_WORDS)?),
            16 => Self::Ok(hash(&mut r)?),
            17 => Self::BringIn(r.u32()?),
            _ => return Err(Broken),
        };
        r.done()?;
        Ok(message)
    }
}

impl ToGuest {
    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer::bare();
        match self {
            Self::Refused(why) => {
                w.u8(1).u8(match why {
                    Refusal::OtherBuild => 1,
                    Refusal::Full => 2,
                    Refusal::Removed => 3,
                });
            }
            Self::Welcome { jam, title, game, slot } => {
                w.u8(2);
                w.buf.extend_from_slice(jam);
                write_str(&mut w, title, MOST_TITLE);
                write_str(&mut w, game, MOST_PATH);
                w.u8(*slot);
            }
            Self::Manifest(entries) => {
                w.u8(3).varint(entries.len() as u64);
                for e in entries {
                    write_str(&mut w, &e.path, MOST_PATH);
                    w.varint(e.size);
                    w.str(&e.hash);
                }
            }
            Self::Piece { hash, at, size, bytes } => {
                w.u8(4).str(hash).varint(*at).varint(*size).bytes(bytes);
            }
            Self::People(people) => {
                w.u8(5).varint(people.len() as u64);
                for p in people {
                    w.u8(p.slot);
                    write_str(&mut w, &p.name, MOST_NAME);
                    write_option(&mut w, &p.open);
                    w.u8(p.away as u8);
                }
            }
            Self::Ended => {
                w.u8(6);
            }
            Self::Revisions(revs) => {
                w.u8(7);
                write_revisions(&mut w, revs);
            }
            Self::Changed { path, logged } => {
                w.u8(8);
                write_str(&mut w, path, MOST_PATH);
                w.varint(logged.rev).u8(logged.author).varint(logged.seq);
                write_change(&mut w, &logged.change);
            }
            Self::Cursor { slot, at } => {
                w.u8(9).u8(*slot);
                write_cursor(&mut w, at);
            }
            Self::Locks(locks) => {
                w.u8(10).varint(locks.len() as u64);
                for (p, slot) in locks {
                    write_str(&mut w, p, MOST_PATH);
                    w.u8(*slot);
                }
            }
            Self::File { entry, rev } => {
                w.u8(11);
                write_str(&mut w, &entry.path, MOST_PATH);
                w.varint(entry.size).str(&entry.hash);
                match rev {
                    None => {
                        w.u8(0);
                    }
                    Some(rev) => {
                        w.u8(1).varint(*rev);
                    }
                }
            }
            Self::Gone(path) => {
                w.u8(12);
                write_str(&mut w, path, MOST_PATH);
            }
            Self::Play(set) => {
                w.u8(13).varint(set.len() as u64);
                for (p, h) in set {
                    write_str(&mut w, p, MOST_PATH);
                    w.str(h);
                }
            }
            Self::Stop => {
                w.u8(14);
            }
            Self::Round(round) => {
                w.u8(15);
                round.write(&mut w);
            }
        }
        w.buf
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Broken> {
        let mut r = Reader::bare(bytes);
        let message = match r.u8()? {
            1 => Self::Refused(match r.u8()? {
                1 => Refusal::OtherBuild,
                2 => Refusal::Full,
                3 => Refusal::Removed,
                _ => return Err(Broken),
            }),
            2 => {
                let mut jam = [0u8; 16];
                for b in &mut jam {
                    *b = r.u8()?;
                }
                Self::Welcome { jam, title: r.str(MOST_TITLE)?, game: r.str(MOST_PATH)?, slot: slot(&mut r)? }
            }
            3 => {
                let n = r.count(MOST_FILES)?;
                let mut entries = Vec::with_capacity(n);
                for _ in 0..n {
                    let path = path(&mut r)?;
                    let size = r.varint()?;
                    if size > MOST_FILE_BYTES {
                        return Err(Broken);
                    }
                    entries.push(Entry { path, size, hash: hash(&mut r)? });
                }
                Self::Manifest(entries)
            }
            4 => {
                let hash = hash(&mut r)?;
                let (at, size) = (r.varint()?, r.varint()?);
                let bytes = r.bytes(PIECE)?.to_vec();
                if size > MOST_FILE_BYTES || at.checked_add(bytes.len() as u64).is_none_or(|end| end > size) {
                    return Err(Broken);
                }
                Self::Piece { hash, at, size, bytes }
            }
            5 => {
                let n = r.count(MOST_PEOPLE)?;
                let mut people = Vec::with_capacity(n);
                for _ in 0..n {
                    people.push(Person {
                        slot: slot(&mut r)?,
                        name: r.str(MOST_NAME)?,
                        open: option_path(&mut r)?,
                        away: match r.u8()? {
                            0 => false,
                            1 => true,
                            _ => return Err(Broken),
                        },
                    });
                }
                Self::People(people)
            }
            6 => Self::Ended,
            7 => Self::Revisions(read_revisions(&mut r)?),
            8 => {
                let path = path(&mut r)?;
                Self::Changed { path, logged: Logged { rev: r.varint()?, author: r.u8()?, seq: r.varint()?, change: read_change(&mut r)? } }
            }
            9 => Self::Cursor { slot: slot(&mut r)?, at: read_cursor(&mut r)? },
            10 => {
                let n = r.count(MOST_FILES)?;
                Self::Locks((0..n).map(|_| Ok((path(&mut r)?, slot(&mut r)?))).collect::<Result<_, _>>()?)
            }
            11 => {
                let path = path(&mut r)?;
                let size = r.varint()?;
                if size > MOST_FILE_BYTES {
                    return Err(Broken);
                }
                let entry = Entry { path, size, hash: hash(&mut r)? };
                let rev = match r.u8()? {
                    0 => None,
                    1 => Some(r.varint()?),
                    _ => return Err(Broken),
                };
                Self::File { entry, rev }
            }
            12 => Self::Gone(path(&mut r)?),
            13 => {
                let n = r.count(MOST_FILES)?;
                Self::Play((0..n).map(|_| Ok((path(&mut r)?, hash(&mut r)?))).collect::<Result<_, _>>()?)
            }
            14 => Self::Stop,
            15 => Self::Round(Box::new(super::round::Rounds::read(&mut r)?)),
            _ => return Err(Broken),
        };
        r.done()?;
        Ok(message)
    }
}

/// A change: its steps, none empty, bounded.
fn write_change(w: &mut Writer, change: &Change) {
    // A long insert goes in pieces of at most MOST_INSERT bytes, each a
    // step (read back as one).
    fn pieces(t: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = t;
        while !rest.is_empty() {
            let cut = crate::net::wire::cut(rest, MOST_INSERT).len().max(rest.chars().next().map_or(1, char::len_utf8));
            out.push(&rest[..cut]);
            rest = &rest[cut..];
        }
        out
    }
    let count: usize = change.steps().iter().map(|s| if let Step::Insert(t) = s { pieces(t).len() } else { 1 }).sum();
    w.varint(count as u64);
    for step in change.steps() {
        match step {
            Step::Retain(n) => {
                w.u8(0).varint(*n as u64);
            }
            Step::Insert(t) => {
                for piece in pieces(t) {
                    w.u8(1).str(piece);
                }
            }
            Step::Delete(n) => {
                w.u8(2).varint(*n as u64);
            }
        }
    }
}

fn read_change(r: &mut Reader<'_>) -> Result<Change, Broken> {
    let n = r.count(MOST_TEXT)?;
    let mut steps = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        steps.push(match r.u8()? {
            0 => Step::Retain(r.count(MOST_TEXT)?),
            1 => Step::Insert(r.str(MOST_INSERT)?),
            2 => Step::Delete(r.count(MOST_TEXT)?),
            _ => return Err(Broken),
        });
    }
    let change = Change::of(steps).ok_or(Broken)?;
    if change.base() > MOST_TEXT || change.target() > MOST_TEXT {
        return Err(Broken);
    }
    Ok(change)
}

fn write_cursor(w: &mut Writer, c: &Option<Cursor>) {
    match c {
        None => {
            w.u8(0);
        }
        Some(c) => {
            w.u8(1);
            write_str(w, &c.path, MOST_PATH);
            w.varint(c.rev).varint(c.anchor as u64).varint(c.head as u64);
        }
    }
}

fn read_cursor(r: &mut Reader<'_>) -> Result<Option<Cursor>, Broken> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(Cursor { path: path(r)?, rev: r.varint()?, anchor: r.count(MOST_TEXT)?, head: r.count(MOST_TEXT)? }),
        _ => return Err(Broken),
    })
}

fn write_revisions(w: &mut Writer, revs: &[(String, u64)]) {
    w.varint(revs.len() as u64);
    for (p, rev) in revs {
        write_str(w, p, MOST_PATH);
        w.varint(*rev);
    }
}

fn read_revisions(r: &mut Reader<'_>) -> Result<Vec<(String, u64)>, Broken> {
    let n = r.count(MOST_FILES)?;
    (0..n).map(|_| Ok((path(r)?, r.varint()?))).collect()
}

fn slot(r: &mut Reader<'_>) -> Result<u8, Broken> {
    let s = r.u8()?;
    if s as usize >= MOST_PEOPLE {
        return Err(Broken);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change() -> Change {
        let mut c = Change::new();
        c.retain(2).insert("üb😀").delete(3).retain(1);
        c
    }

    fn h(c: char) -> String {
        std::iter::repeat_n(c, 64).collect()
    }

    /// Every message reads back as written; a message cut short, with a
    /// byte more, of an unknown kind, or past a bound is broken.
    #[test]
    fn every_message_reads_back_and_nothing_else_reads() {
        let up = [
            ToHost::Hello { version: VERSION, build: "abc123".into(), name: "Anna".into() },
            ToHost::Want(vec![h('a'), h('0')]),
            ToHost::Opened(Some("main.lua".into())),
            ToHost::Opened(None),
            ToHost::Leave,
            ToHost::Edit { path: "main.lua".into(), rev: 3, seq: 9, change: change() },
            ToHost::Cursor(Some(Cursor { path: "main.lua".into(), rev: 3, anchor: 1, head: 4 })),
            ToHost::Cursor(None),
            ToHost::Since(vec![("main.lua".into(), 3)]),
            ToHost::Lock(vec!["levels/a.toml".into(), "blocks/".into()]),
            ToHost::Unlock(vec!["hero.vvx".into()]),
            ToHost::Make { path: "b.lua".into(), bytes: b"x".to_vec() },
            ToHost::Delete("b.lua".into()),
        ];
        for m in &up {
            let bytes = m.write();
            assert_eq!(ToHost::read(&bytes).as_ref(), Ok(m));
            assert!(ToHost::read(&bytes[..bytes.len() - 1]).is_err() || bytes.len() == 1);
            assert!(ToHost::read(&[bytes.as_slice(), &[0]].concat()).is_err());
        }
        let down = [
            ToGuest::Refused(Refusal::Full),
            ToGuest::Welcome { jam: [7; 16], title: "Beans".into(), game: "beans".into(), slot: 2 },
            ToGuest::Manifest(vec![Entry { path: "main.lua".into(), size: 12, hash: h('b') }]),
            ToGuest::Piece { hash: h('c'), at: 4, size: 10, bytes: vec![1, 2, 3] },
            ToGuest::People(vec![Person { slot: 0, name: "Host".into(), open: Some("main.lua".into()), away: false }, Person { slot: 3, name: "Ben".into(), open: None, away: true }]),
            ToGuest::Ended,
            ToGuest::Revisions(vec![("conf.lua".into(), 0)]),
            ToGuest::Changed { path: "a.lua".into(), logged: Logged { rev: 2, author: 254, seq: 1, change: change() } },
            ToGuest::Cursor { slot: 1, at: None },
            ToGuest::Locks(vec![("hero.vvx".into(), 2)]),
            ToGuest::File { entry: Entry { path: "b.png".into(), size: 3, hash: h('d') }, rev: None },
            ToGuest::File { entry: Entry { path: "b.lua".into(), size: 3, hash: h('e') }, rev: Some(0) },
            ToGuest::Gone("b.lua".into()),
            ToGuest::Play(vec![("main.lua".into(), h('f'))]),
            ToGuest::Stop,
        ];
        for m in &down {
            let bytes = m.write();
            assert_eq!(ToGuest::read(&bytes).as_ref(), Ok(m));
            assert!(ToGuest::read(&[bytes.as_slice(), &[0]].concat()).is_err());
        }
        // Unknown kinds, a hash in capitals or short, a piece past its file,
        // a fifth place.
        assert!(ToHost::read(&[9]).is_err());
        // A paste longer than one step holds, read back whole.
        let mut long = Change::new();
        long.insert(&"ü".repeat(MOST_INSERT));
        assert_eq!(ToHost::read(&ToHost::Edit { path: "a".into(), rev: 0, seq: 1, change: long.clone() }.write()), Ok(ToHost::Edit { path: "a".into(), rev: 0, seq: 1, change: long }));
        // A change with an empty step.
        assert!(ToHost::read(&[5, 1, b'a', 0, 1, 1, 0, 0]).is_err());
        assert!(ToHost::read(&[]).is_err());
        assert!(ToHost::read(&ToHost::Want(vec![h('A')]).write()).is_err());
        assert!(ToHost::read(&ToHost::Want(vec!["ab".into()]).write()).is_err());
        assert!(ToGuest::read(&ToGuest::Piece { hash: h('c'), at: 8, size: 10, bytes: vec![1, 2, 3] }.write()).is_err());
        assert!(ToGuest::read(&ToGuest::Welcome { jam: [0; 16], title: String::new(), game: String::new(), slot: 4 }.write()).is_err());
    }
}
