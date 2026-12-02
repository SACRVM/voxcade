//! A GAME JAM's texts edited together (`docs/multiplayer-plan.md`, "The
//! code together"), Etherpad's way as ot.js and Google Docs have it: the
//! host orders every change (`Server`: each shared text, its revision and
//! the whole log of the JAM); a guest is ot.js's client of three states
//! (`Client`: in step; one change in flight; one in flight and a buffer
//! typed since), keeping beside the text it shows a shadow at the last
//! revision the host acknowledged. Undo is each person's own steps
//! (`Undo`), transformed through everyone else's.

use std::collections::BTreeMap;

use super::ot::{Change, Misfit, Side};

/// Who made a change the host logged: a person's place, or the host's
/// disk (a file changed there from outside the JAM, by the host's agent or
/// another program).
pub const DISK: u8 = 254;

/// The biggest text a JAM shares (our number), and the most one change
/// may insert at once.
pub const MOST_TEXT: usize = 1 << 20;
pub const MOST_INSERT: usize = 64 << 10;

/// A change as the host logged it: the revision it made, who made it, their
/// count of it (so a change sent twice is applied once).
#[derive(Clone, Debug, PartialEq)]
pub struct Logged {
    pub rev: u64,
    pub author: u8,
    pub seq: u64,
    pub change: Change,
}

/// One shared text on the host.
struct Served {
    text: String,
    rev: u64,
    /// Every change since the JAM began, the first making revision 1.
    log: Vec<Logged>,
    /// The last count applied of each author.
    seqs: BTreeMap<u8, u64>,
}

/// The host's texts.
#[derive(Default)]
pub struct Server {
    texts: BTreeMap<String, Served>,
}

/// Why a change was not taken.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// No shared text of that path.
    NoText,
    /// Made on a revision the host never had.
    NoRevision,
    /// It does not fit the text, or makes it too big.
    Misfit,
}

impl From<Misfit> for Refused {
    fn from(_: Misfit) -> Self {
        Refused::Misfit
    }
}

impl Server {
    /// `path` is shared from now on, holding `text`, at revision 0.
    pub fn share(&mut self, path: &str, text: String) {
        self.texts.insert(path.to_string(), Served { text, rev: 0, log: Vec::new(), seqs: BTreeMap::new() });
    }

    /// `path` is no longer shared (deleted, renamed away).
    pub fn unshare(&mut self, path: &str) {
        self.texts.remove(path);
    }

    pub fn has(&self, path: &str) -> bool {
        self.texts.contains_key(path)
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(|t| t.text.as_str())
    }

    pub fn rev(&self, path: &str) -> Option<u64> {
        self.texts.get(path).map(|t| t.rev)
    }

    /// Every shared text's path and revision.
    pub fn revisions(&self) -> Vec<(String, u64)> {
        self.texts.iter().map(|(p, t)| (p.clone(), t.rev)).collect()
    }

    /// A change of `author` (their `seq`-th) made on revision `base`:
    /// brought over every change logged since and applied as the next
    /// revision. None when that change was applied already (sent again
    /// after a lost connection).
    pub fn receive(&mut self, path: &str, base: u64, author: u8, seq: u64, change: Change) -> Result<Option<Logged>, Refused> {
        let served = self.texts.get_mut(path).ok_or(Refused::NoText)?;
        if served.seqs.get(&author).is_some_and(|&last| seq <= last) {
            return Ok(None);
        }
        if base > served.rev {
            return Err(Refused::NoRevision);
        }
        let mut change = change;
        for logged in &served.log[base as usize..] {
            change = change.transform(&logged.change, Side::Other)?.0;
        }
        let text = change.apply(&served.text)?;
        if text.len() > MOST_TEXT {
            return Err(Refused::Misfit);
        }
        served.text = text;
        served.rev += 1;
        served.seqs.insert(author, seq);
        let logged = Logged { rev: served.rev, author, seq, change };
        served.log.push(logged.clone());
        Ok(Some(logged))
    }

    /// A change made on the text as it is now (the host's own, its disk's).
    pub fn local(&mut self, path: &str, author: u8, change: Change) -> Result<Logged, Refused> {
        let served = self.texts.get_mut(path).ok_or(Refused::NoText)?;
        let (base, seq) = (served.rev, served.seqs.get(&author).map_or(1, |s| s + 1));
        self.receive(path, base, author, seq, change).map(|l| l.expect("a new count"))
    }

    /// The changes logged after revision `rev`.
    pub fn since(&self, path: &str, rev: u64) -> &[Logged] {
        self.texts.get(path).map_or(&[], |t| t.log.get(rev as usize..).unwrap_or(&[]))
    }

    /// A place in `path` at revision `rev`, brought to the revision now.
    /// `owner`'s own changes move it on past what they insert there (its
    /// cursor sent while its typing was on the way).
    pub fn place_now(&self, path: &str, rev: u64, at: usize, owner: u8) -> usize {
        self.since(path, rev).iter().fold(at, |at, l| l.change.place(at, l.author == owner))
    }
}

/// A person's own steps back (and forth), each the change that undoes one
/// of theirs on the text as it stands now, the newest last; others'
/// changes are brought through them (ot.js's UndoManager, 50 deep).
#[derive(Default)]
pub struct Undo {
    back: Vec<Change>,
    forth: Vec<Change>,
}

/// How many steps each way.
pub const UNDO_STEPS: usize = 50;

impl Undo {
    /// One's own `change` made on `before`.
    pub fn made(&mut self, change: &Change, before: &str) {
        self.back.push(change.invert(before));
        if self.back.len() > UNDO_STEPS {
            self.back.remove(0);
        }
        self.forth.clear();
    }

    /// Another's `change` came onto the text: every step brought over it.
    pub fn came(&mut self, change: &Change) {
        for stack in [&mut self.back, &mut self.forth] {
            let mut c = change.clone();
            for step in stack.iter_mut().rev() {
                match step.transform(&c, Side::Other) {
                    Ok((s, c2)) => {
                        *step = s;
                        c = c2;
                    }
                    Err(_) => {
                        stack.clear();
                        break;
                    }
                }
            }
        }
    }

    /// The change that takes one's last step back on `text`, and the one
    /// that would bring it again is kept.
    pub fn back(&mut self, text: &str) -> Option<Change> {
        let step = self.back.pop()?;
        self.forth.push(step.invert(text));
        Some(step)
    }

    pub fn forth(&mut self, text: &str) -> Option<Change> {
        let step = self.forth.pop()?;
        self.back.push(step.invert(text));
        Some(step)
    }
}

/// A change to send the host: made on `rev`, the author's `seq`-th.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    pub path: String,
    pub rev: u64,
    pub seq: u64,
    pub change: Change,
}

/// One shared text on a guest.
pub struct Client {
    path: String,
    /// The text at the last revision the host acknowledged, and that
    /// revision: what the guest's copy is written from.
    shadow: String,
    rev: u64,
    /// Sent, not yet acknowledged.
    flight: Option<(u64, Change)>,
    /// Typed since, not yet sent.
    waiting: Option<Change>,
    /// The text shown.
    view: String,
    next_seq: u64,
    pub undo: Undo,
}

/// What a change from the host did on the guest.
#[derive(Debug, PartialEq)]
pub enum Came {
    /// Its own change, acknowledged: nothing new to show.
    Acknowledged,
    /// Another's: this change on the text shown.
    Shown(Change),
}

impl Client {
    /// The text `path` as the host has it at `rev`.
    pub fn new(path: &str, text: String, rev: u64) -> Self {
        Self { path: path.to_string(), shadow: text.clone(), rev, flight: None, waiting: None, view: text, next_seq: 1, undo: Undo::default() }
    }

    pub fn view(&self) -> &str {
        &self.view
    }

    pub fn shadow(&self) -> &str {
        &self.shadow
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Whether everything typed here is acknowledged.
    pub fn in_step(&self) -> bool {
        self.flight.is_none() && self.waiting.is_none()
    }

    /// One's own change of the text shown; what to send now (none while
    /// one is in flight: it waits).
    pub fn local(&mut self, change: Change) -> Result<Option<Outgoing>, Misfit> {
        self.own(change, true)
    }

    /// One's last step taken back (`forth`: brought again), as a change of
    /// one's own: what it did to the text shown, and what to send.
    pub fn step(&mut self, forth: bool) -> Result<Option<(Change, Option<Outgoing>)>, Misfit> {
        let step = if forth { self.undo.forth(&self.view) } else { self.undo.back(&self.view) };
        let Some(change) = step else { return Ok(None) };
        let out = self.own(change.clone(), false)?;
        Ok(Some((change, out)))
    }

    fn own(&mut self, change: Change, record: bool) -> Result<Option<Outgoing>, Misfit> {
        let before = std::mem::take(&mut self.view);
        self.view = match change.apply(&before) {
            Ok(v) => v,
            Err(e) => {
                self.view = before;
                return Err(e);
            }
        };
        if record {
            self.undo.made(&change, &before);
        }
        self.waiting = Some(match self.waiting.take() {
            Some(w) => w.compose(&change)?,
            None => change,
        });
        Ok(self.send())
    }

    /// The change waiting goes out once none is in flight.
    fn send(&mut self) -> Option<Outgoing> {
        if self.flight.is_some() {
            return None;
        }
        let change = self.waiting.take()?;
        let seq = self.next_seq;
        self.next_seq += 1;
        self.flight = Some((seq, change.clone()));
        Some(Outgoing { path: self.path.clone(), rev: self.rev, seq, change })
    }

    /// The change in flight sent again (after a lost connection).
    pub fn resend(&self) -> Option<Outgoing> {
        self.flight.as_ref().map(|(seq, change)| Outgoing { path: self.path.clone(), rev: self.rev, seq: *seq, change: change.clone() })
    }

    /// A change the host logged, `me` this guest's place: its own
    /// acknowledged (and the next sent), or another's brought through what
    /// is in flight and waiting and shown.
    pub fn remote(&mut self, logged: &Logged, me: u8) -> Result<(Came, Option<Outgoing>), Misfit> {
        if logged.rev != self.rev + 1 {
            return Err(Misfit);
        }
        if logged.author == me && self.flight.as_ref().is_some_and(|(seq, _)| *seq == logged.seq) {
            let (_, change) = self.flight.take().expect("in flight");
            self.shadow = change.apply(&self.shadow)?;
            self.rev = logged.rev;
            return Ok((Came::Acknowledged, self.send()));
        }
        self.shadow = logged.change.apply(&self.shadow)?;
        self.rev = logged.rev;
        let mut shown = logged.change.clone();
        if let Some((seq, flight)) = self.flight.take() {
            let (f, s) = flight.transform(&shown, Side::Other)?;
            self.flight = Some((seq, f));
            shown = s;
        }
        if let Some(waiting) = self.waiting.take() {
            let (w, s) = waiting.transform(&shown, Side::Other)?;
            self.waiting = Some(w);
            shown = s;
        }
        self.view = shown.apply(&self.view)?;
        self.undo.came(&shown);
        Ok((Came::Shown(shown), None))
    }

    /// A place at the host's revision (the shadow's) brought into the text
    /// shown, through what is in flight and waiting.
    pub fn place_shown(&self, at: usize) -> usize {
        let at = self.flight.as_ref().map_or(at, |(_, f)| f.place(at, false));
        self.waiting.as_ref().map_or(at, |w| w.place(at, false))
    }

    /// A place in the text shown brought back to the host's revision (a
    /// cursor sent): through what is waiting and in flight, undone.
    pub fn place_at_rev(&self, at: usize) -> usize {
        let mut at = at;
        let mut text = self.shadow.clone();
        let mut inverses = Vec::new();
        for c in self.flight.iter().map(|(_, f)| f).chain(self.waiting.as_ref()) {
            inverses.push(c.invert(&text));
            text = c.apply(&text).unwrap_or(text);
        }
        for inverse in inverses.iter().rev() {
            at = inverse.place(at, false);
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(text: &str, at: usize, what: &str) -> Change {
        let mut c = Change::new();
        c.retain(at).insert(what).retain(text.chars().count() - at);
        c
    }

    fn delete(text: &str, at: usize, n: usize) -> Change {
        let mut c = Change::new();
        c.retain(at).delete(n).retain(text.chars().count() - at - n);
        c
    }

    /// A small dice of our own (SplitMix64).
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) % n.max(1) as u64) as usize
        }
    }

    /// Four guests and the host type at random into one text, the messages
    /// held back and delivered in bunches; every guest's text ends as the
    /// host's, and every shadow too.
    #[test]
    fn four_typists_end_with_one_text() {
        const SIGNS: [&str; 6] = ["a", "ü", "😀", "\n", "e\u{301}", "  "];
        for round in 0..30 {
            let mut dice = Dice(round);
            let mut server = Server::default();
            server.share("main.lua", "-- start\n".into());
            let mut guests: Vec<Client> = (1..=4).map(|_| Client::new("main.lua", "-- start\n".into(), 0)).collect();
            // What travels: up to the host, down to each guest.
            let mut up: Vec<(u8, Outgoing)> = Vec::new();
            let mut down: Vec<Vec<Logged>> = vec![Vec::new(); 4];
            for _ in 0..300 {
                match dice.below(6) {
                    0..=2 => {
                        let g = dice.below(4);
                        let text = guests[g].view().to_string();
                        let n = text.chars().count();
                        let change = if n > 0 && dice.below(3) == 0 { delete(&text, dice.below(n), 1) } else { insert(&text, dice.below(n + 1), SIGNS[dice.below(SIGNS.len())]) };
                        if let Some(out) = guests[g].local(change).unwrap() {
                            up.push(((g + 1) as u8, out));
                        }
                    }
                    3 => {
                        let text = server.text("main.lua").unwrap().to_string();
                        let logged = server.local("main.lua", 0, insert(&text, dice.below(text.chars().count() + 1), "H")).unwrap();
                        down.iter_mut().for_each(|d| d.push(logged.clone()));
                    }
                    4 => {
                        for (author, out) in up.drain(..) {
                            if let Some(logged) = server.receive(&out.path, out.rev, author, out.seq, out.change).unwrap() {
                                down.iter_mut().for_each(|d| d.push(logged.clone()));
                            }
                        }
                    }
                    _ => {
                        let g = dice.below(4);
                        for logged in std::mem::take(&mut down[g]) {
                            if let (_, Some(out)) = guests[g].remote(&logged, (g + 1) as u8).unwrap() {
                                up.push(((g + 1) as u8, out));
                            }
                        }
                    }
                }
            }
            // Everything delivered until nothing travels.
            while !up.is_empty() || down.iter().any(|d| !d.is_empty()) {
                for (author, out) in up.drain(..) {
                    if let Some(logged) = server.receive(&out.path, out.rev, author, out.seq, out.change).unwrap() {
                        down.iter_mut().for_each(|d| d.push(logged.clone()));
                    }
                }
                for g in 0..4 {
                    for logged in std::mem::take(&mut down[g]) {
                        if let (_, Some(out)) = guests[g].remote(&logged, (g + 1) as u8).unwrap() {
                            up.push(((g + 1) as u8, out));
                        }
                    }
                }
            }
            for g in &guests {
                assert!(g.in_step());
                assert_eq!(g.view(), server.text("main.lua").unwrap(), "round {round}");
                assert_eq!(g.shadow(), g.view());
            }
        }
    }

    /// A change sent again after a lost connection is applied once; a
    /// change on a revision the host never had is refused.
    #[test]
    fn a_change_sent_twice_counts_once() {
        let mut server = Server::default();
        server.share("a", "xy".into());
        let c = insert("xy", 1, "Q");
        assert!(server.receive("a", 0, 1, 1, c.clone()).unwrap().is_some());
        assert_eq!(server.receive("a", 0, 1, 1, c.clone()).unwrap(), None);
        assert_eq!(server.text("a"), Some("xQy"));
        assert_eq!(server.receive("a", 9, 1, 2, c.clone()), Err(Refused::NoRevision));
        assert_eq!(server.receive("b", 0, 1, 3, c), Err(Refused::NoText));
    }

    /// Undo takes back one's own change and leaves another's standing,
    /// though the other typed after it; redo brings it again.
    #[test]
    fn undo_takes_back_only_ones_own() {
        let mut me = Client::new("a", "hello".into(), 0);
        me.local(insert("hello", 5, " world")).unwrap();
        // Acknowledged, then another types at the start.
        let mine = Logged { rev: 1, author: 1, seq: 1, change: insert("hello", 5, " world") };
        me.remote(&mine, 1).unwrap();
        let theirs = Logged { rev: 2, author: 2, seq: 1, change: insert("hello world", 0, ">> ") };
        me.remote(&theirs, 1).unwrap();
        assert_eq!(me.view(), ">> hello world");
        me.step(false).unwrap().unwrap();
        assert_eq!(me.view(), ">> hello");
        me.step(true).unwrap().unwrap();
        assert_eq!(me.view(), ">> hello world");
    }

    /// A cursor at the host's revision lands in the text shown past what is
    /// typed here before it, and back again.
    #[test]
    fn a_place_crosses_between_shown_and_logged() {
        let mut me = Client::new("a", "abc".into(), 0);
        me.local(insert("abc", 0, "XY")).unwrap();
        assert_eq!(me.place_shown(2), 4);
        assert_eq!(me.place_at_rev(4), 2);
    }
}
