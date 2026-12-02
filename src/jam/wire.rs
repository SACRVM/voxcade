//! A GAME JAM's messages (`docs/multiplayer-plan.md`): what a guest may
//! send the host, a written list, and what the host sends its guests,
//! each in bytes of our own (`net::wire`'s numbers and texts) on iroh's
//! reliable messages (`net::quic::Quic::message`). A message that does not
//! read as one of these, or reads with bytes left over, is broken and
//! dropped, whatever it was meant to be.

use crate::net::wire::{Broken, Reader, Writer};

use super::names::{MOST_FILE_BYTES, MOST_FILES, MOST_PATH};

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
            _ => return Err(Broken),
        };
        r.done()?;
        Ok(message)
    }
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
        ];
        for m in &down {
            let bytes = m.write();
            assert_eq!(ToGuest::read(&bytes).as_ref(), Ok(m));
            assert!(ToGuest::read(&[bytes.as_slice(), &[0]].concat()).is_err());
        }
        // Unknown kinds, a hash in capitals or short, a piece past its file,
        // a fifth place.
        assert!(ToHost::read(&[9]).is_err());
        assert!(ToHost::read(&[]).is_err());
        assert!(ToHost::read(&ToHost::Want(vec![h('A')]).write()).is_err());
        assert!(ToHost::read(&ToHost::Want(vec!["ab".into()]).write()).is_err());
        assert!(ToGuest::read(&ToGuest::Piece { hash: h('c'), at: 8, size: 10, bytes: vec![1, 2, 3] }.write()).is_err());
        assert!(ToGuest::read(&ToGuest::Welcome { jam: [0; 16], title: String::new(), game: String::new(), slot: 4 }.write()).is_err());
    }
}
