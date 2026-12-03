//! A JAM's round (`docs/multiplayer-plan.md`, "The round"): ideas typed at
//! once, voted up (three each) or "not this" (one each), commented; the
//! concept page the chat AI writes from them (or the game master by hand),
//! commented and nodded to; then BUILD, and UNDO. Here the state alone,
//! without I/O: the host holds it, keeps it in its config folder, and
//! sends each guest its view; a guest's words come as `wire::ToHost`'s
//! IDEA, COMMENT, VOTE, NOTE, OK and BRING IN, checked here against the
//! phase and the bounds, else dropped.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::net::wire::{Broken, Reader, Writer, cut};

/// The longest idea, comment or note, in bytes.
pub const MOST_WORDS: usize = 600;
/// At most so many ideas in a round, comments under an idea, notes on a
/// page, ideas parked.
pub const MOST_IDEAS: usize = 40;
pub const MOST_COMMENTS: usize = 20;
pub const MOST_NOTES: usize = 40;
pub const MOST_PARKED: usize = 80;
/// The longest concept page, in bytes.
pub const MOST_PAGE: usize = 8000;
/// The lines a round keeps of what was said (the IDE's and the agent's).
pub const MOST_SAID: usize = 60;
const MOST_LINE: usize = 300;
const MOST_NAME: usize = super::wire::MOST_NAME;
/// Each person's up-votes.
pub const UPS: usize = 3;
/// Who wrote something: a person's place, or the chat AI.
pub const AI: u8 = 254;

/// Where a round stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// No round: NEW begins one.
    #[default]
    Rest,
    /// Ideas, votes and comments.
    Ideas,
    /// The concept page, its notes and OKs.
    Page,
    /// The agent builds it; the folder rests.
    Building,
    /// Built: play it; UNDO takes it back, NEW begins the next.
    Built,
}

/// Who wrote it: a place (the AI's is `AI`) and the name then.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub slot: u8,
    pub name: String,
}

impl Author {
    pub fn ai() -> Self {
        Self { slot: AI, name: "AI".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub by: Author,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idea {
    /// Its number in the JAM, kept while parked.
    pub id: u32,
    pub by: Author,
    pub text: String,
    pub comments: Vec<Note>,
}

/// A person's votes: up to three up, one "not this".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Votes {
    pub ups: Vec<u32>,
    pub not: Option<u32>,
}

/// A vote given or taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vote {
    Up,
    Not,
    None,
}

/// The concept page, as plain text, its revision and the text before it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub text: String,
    pub rev: u32,
    pub before: String,
    /// The ideas it builds and those it leaves out, by id.
    pub builds: Vec<u32>,
    pub leaves: Vec<u32>,
    /// Who wrote this revision.
    pub by: String,
}

impl Page {
    /// What an OK is given for: the page's exact text.
    pub fn hash(&self) -> String {
        crate::files::hash(self.text.as_bytes())
    }
}

/// A round and what lasts across rounds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rounds {
    /// The round's number (0 before the first).
    pub number: u32,
    pub phase: Phase,
    pub ideas: Vec<Idea>,
    pub votes: BTreeMap<u8, Votes>,
    /// The AI's, shown apart, never counted.
    pub ai_ups: Vec<u32>,
    /// The votes are shown with their names (since AI ANALYSIS).
    pub shown: bool,
    pub page: Option<Page>,
    pub notes: Vec<Note>,
    /// Who said OK to the page's text now.
    pub oks: BTreeSet<u8>,
    /// What the IDE and the agent said this round, in order.
    pub said: Vec<String>,
    /// Ideas of earlier rounds left out, to bring in again.
    pub parked: Vec<Idea>,
    /// Rounds built: their number and the page's title.
    pub built: Vec<(u32, String)>,
    /// The host's alone, never sent: the JAM's history's commit before the
    /// round was built (CANCEL BUILD goes back to it), the round's own
    /// (UNDO takes it back), the agent's conversation.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub commit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agent: String,
    next_id: u32,
}

/// What a guest's word was not: dropped.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused;

fn words(text: &str) -> Result<String, Refused> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Refused);
    }
    Ok(cut(text, MOST_WORDS).to_string())
}

impl Rounds {
    /// NEW: an empty round, the next number (from no round or a built one).
    pub fn begin(&mut self) -> Result<(), Refused> {
        if !matches!(self.phase, Phase::Rest | Phase::Built) {
            return Err(Refused);
        }
        let (parked, built, next_id, number) = (std::mem::take(&mut self.parked), std::mem::take(&mut self.built), self.next_id, self.number + 1);
        *self = Self { number, phase: Phase::Ideas, parked, built, next_id, ..Self::default() };
        Ok(())
    }

    /// CANCEL ROUND: the round dropped, its ideas parked, no code touched.
    pub fn cancel(&mut self) -> Result<(), Refused> {
        if !matches!(self.phase, Phase::Ideas | Phase::Page) {
            return Err(Refused);
        }
        let ideas = std::mem::take(&mut self.ideas);
        self.park(ideas);
        let (parked, built, next_id, number) = (std::mem::take(&mut self.parked), std::mem::take(&mut self.built), self.next_id, self.number);
        *self = Self { number, parked, built, next_id, ..Self::default() };
        Ok(())
    }

    fn park(&mut self, ideas: Vec<Idea>) {
        for mut idea in ideas {
            if !self.parked.iter().any(|p| p.id == idea.id) {
                idea.comments.clear();
                self.parked.push(idea);
            }
        }
        let over = self.parked.len().saturating_sub(MOST_PARKED);
        self.parked.drain(..over);
    }

    fn open_to_ideas(&self) -> bool {
        matches!(self.phase, Phase::Ideas | Phase::Page)
    }

    /// An idea of `by`'s: its id.
    pub fn idea(&mut self, by: Author, text: &str) -> Result<u32, Refused> {
        if self.phase != Phase::Ideas || self.ideas.len() >= MOST_IDEAS {
            return Err(Refused);
        }
        let text = words(text)?;
        self.next_id += 1;
        let id = self.next_id;
        self.ideas.push(Idea { id, by, text, comments: Vec::new() });
        Ok(id)
    }

    /// A parked idea brought into the round, as its author had it.
    pub fn bring_in(&mut self, id: u32) -> Result<(), Refused> {
        if self.phase != Phase::Ideas || self.ideas.len() >= MOST_IDEAS {
            return Err(Refused);
        }
        let at = self.parked.iter().position(|p| p.id == id).ok_or(Refused)?;
        let idea = self.parked.remove(at);
        self.ideas.push(idea);
        Ok(())
    }

    pub fn comment(&mut self, by: Author, idea: u32, text: &str) -> Result<(), Refused> {
        if !self.open_to_ideas() {
            return Err(Refused);
        }
        let text = words(text)?;
        let idea = self.ideas.iter_mut().find(|i| i.id == idea).ok_or(Refused)?;
        if idea.comments.len() >= MOST_COMMENTS {
            return Err(Refused);
        }
        idea.comments.push(Note { by, text });
        Ok(())
    }

    /// `slot`'s vote on `idea`: up (three at most), not this (one: another
    /// takes its place), or taken back.
    pub fn vote(&mut self, slot: u8, idea: u32, vote: Vote) -> Result<(), Refused> {
        if self.phase != Phase::Ideas || !self.ideas.iter().any(|i| i.id == idea) {
            return Err(Refused);
        }
        let votes = self.votes.entry(slot).or_default();
        votes.ups.retain(|&i| i != idea);
        if votes.not == Some(idea) {
            votes.not = None;
        }
        match vote {
            Vote::Up if votes.ups.len() >= UPS => return Err(Refused),
            Vote::Up => votes.ups.push(idea),
            Vote::Not => votes.not = Some(idea),
            Vote::None => {}
        }
        Ok(())
    }

    /// The ups and nots an idea has from people (never the AI's).
    pub fn count(&self, idea: u32) -> (usize, usize) {
        let ups = self.votes.values().filter(|v| v.ups.contains(&idea)).count();
        let nots = self.votes.values().filter(|v| v.not == Some(idea)).count();
        (ups, nots)
    }

    /// The page as written (by the AI or by hand): its OKs cleared, the
    /// votes shown, ideas it names that do not exist left out.
    pub fn set_page(&mut self, text: &str, builds: Vec<u32>, leaves: Vec<u32>, by: &str) -> Result<(), Refused> {
        if !self.open_to_ideas() {
            return Err(Refused);
        }
        let exists = |id: &u32| self.ideas.iter().any(|i| i.id == *id);
        let (builds, leaves) = (builds.into_iter().filter(exists).collect(), leaves.into_iter().filter(exists).collect());
        let before = self.page.as_ref().map(|p| p.text.clone()).unwrap_or_default();
        let rev = self.page.as_ref().map_or(1, |p| p.rev + 1);
        self.page = Some(Page { text: cut(text, MOST_PAGE).to_string(), rev, before, builds, leaves, by: cut(by, MOST_NAME).to_string() });
        self.oks.clear();
        self.shown = true;
        self.phase = Phase::Page;
        Ok(())
    }

    pub fn note(&mut self, by: Author, text: &str) -> Result<(), Refused> {
        if self.phase != Phase::Page || self.notes.len() >= MOST_NOTES {
            return Err(Refused);
        }
        let text = words(text)?;
        self.notes.push(Note { by, text });
        Ok(())
    }

    /// `slot`'s OK, for the page whose text hashes to `hash` (an older
    /// revision's is no OK).
    pub fn ok(&mut self, slot: u8, hash: &str) -> Result<(), Refused> {
        match &self.page {
            Some(page) if self.phase == Phase::Page && page.hash() == hash => {
                self.oks.insert(slot);
                Ok(())
            }
            _ => Err(Refused),
        }
    }

    /// A line of what happens, kept for everyone (the last `MOST_SAID`).
    pub fn say(&mut self, line: &str) {
        self.said.push(cut(line, MOST_LINE).to_string());
        let over = self.said.len().saturating_sub(MOST_SAID);
        self.said.drain(..over);
    }

    /// BUILD begins: the page is what is built.
    pub fn building(&mut self) -> Result<(), Refused> {
        if self.phase != Phase::Page {
            return Err(Refused);
        }
        self.phase = Phase::Building;
        Ok(())
    }

    /// The build ended: built (the ideas left out parked), or not (back to
    /// the page).
    pub fn built(&mut self, done: bool) {
        if self.phase != Phase::Building {
            return;
        }
        if !done {
            self.phase = Phase::Page;
            return;
        }
        let page = self.page.clone().unwrap_or_default();
        let left: Vec<Idea> = self.ideas.iter().filter(|i| !page.builds.contains(&i.id)).cloned().collect();
        self.park(left);
        self.built.push((self.number, title_of(&page.text)));
        self.phase = Phase::Built;
    }

    /// UNDO took the round back: its ideas parked again.
    pub fn undone(&mut self) {
        if self.phase != Phase::Built {
            return;
        }
        let ideas = self.ideas.clone();
        self.park(ideas);
        self.built.retain(|(n, _)| *n != self.number);
        self.phase = Phase::Rest;
    }

    /// What `slot` sees: everything but others' votes before they are shown.
    pub fn view_for(&self, slot: u8) -> Rounds {
        let mut view = Rounds { before: String::new(), commit: String::new(), agent: String::new(), ..self.clone() };
        if !self.shown {
            view.votes.retain(|s, _| *s == slot);
        }
        view
    }

    /// The title of the round being built or built.
    pub fn title(&self) -> String {
        self.page.as_ref().map(|p| title_of(&p.text)).unwrap_or_default()
    }

    /// The round's words for the chat AI, cut to `most` bytes: each idea
    /// with its id, its votes and comments, the page's notes.
    pub fn for_the_ai(&self, most: usize) -> String {
        let mut text = String::new();
        for idea in &self.ideas {
            let (ups, nots) = self.count(idea.id);
            text.push_str(&format!("#{} by {} (up {ups}, not {nots}): {}\n", idea.id, idea.by.name, one_line(&idea.text)));
            for c in &idea.comments {
                text.push_str(&format!("  comment by {}: {}\n", c.by.name, one_line(&c.text)));
            }
        }
        if let Some(page) = &self.page {
            text.push_str(&format!("\nTHE PAGE NOW (revision {}):\n{}\n", page.rev, page.text));
        }
        if !self.notes.is_empty() {
            text.push_str("\nNOTES ON THE PAGE:\n");
            for n in &self.notes {
                text.push_str(&format!("- {}: {}\n", n.by.name, one_line(&n.text)));
            }
        }
        cut(&text, most).to_string()
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A page's title: its first line after "TITLE:", or its first line.
pub fn title_of(page: &str) -> String {
    let first = page.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    cut(first.trim().trim_start_matches("TITLE:").trim(), 80).to_string()
}

fn write_author(w: &mut Writer, a: &Author) {
    w.u8(a.slot);
    w.str(cut(&a.name, MOST_NAME));
}

fn read_author(r: &mut Reader<'_>) -> Result<Author, Broken> {
    let slot = r.u8()?;
    if slot as usize >= super::wire::MOST_PEOPLE && slot != AI {
        return Err(Broken);
    }
    Ok(Author { slot, name: r.str(MOST_NAME)? })
}

fn write_notes(w: &mut Writer, notes: &[Note]) {
    w.varint(notes.len() as u64);
    for n in notes {
        write_author(w, &n.by);
        w.str(cut(&n.text, MOST_WORDS));
    }
}

fn read_notes(r: &mut Reader<'_>, most: usize) -> Result<Vec<Note>, Broken> {
    let n = r.count(most)?;
    (0..n).map(|_| Ok(Note { by: read_author(r)?, text: r.str(MOST_WORDS)? })).collect()
}

fn write_ideas(w: &mut Writer, ideas: &[Idea]) {
    w.varint(ideas.len() as u64);
    for i in ideas {
        w.varint(i.id as u64);
        write_author(w, &i.by);
        w.str(cut(&i.text, MOST_WORDS));
        write_notes(w, &i.comments);
    }
}

fn read_ideas(r: &mut Reader<'_>, most: usize) -> Result<Vec<Idea>, Broken> {
    let n = r.count(most)?;
    (0..n).map(|_| Ok(Idea { id: r.u32()?, by: read_author(r)?, text: r.str(MOST_WORDS)?, comments: read_notes(r, MOST_COMMENTS)? })).collect()
}

fn write_ids(w: &mut Writer, ids: &[u32]) {
    w.varint(ids.len() as u64);
    for i in ids {
        w.varint(*i as u64);
    }
}

fn read_ids(r: &mut Reader<'_>, most: usize) -> Result<Vec<u32>, Broken> {
    let n = r.count(most)?;
    (0..n).map(|_| r.u32()).collect()
}

impl Rounds {
    /// A view in the JAM's bytes (`wire::ToGuest::Round`).
    pub fn write(&self, w: &mut Writer) {
        w.varint(self.number as u64);
        w.u8(match self.phase {
            Phase::Rest => 0,
            Phase::Ideas => 1,
            Phase::Page => 2,
            Phase::Building => 3,
            Phase::Built => 4,
        });
        write_ideas(w, &self.ideas);
        w.varint(self.votes.len() as u64);
        for (slot, v) in &self.votes {
            w.u8(*slot);
            write_ids(w, &v.ups);
            match v.not {
                Some(i) => w.u8(1).varint(i as u64),
                None => w.u8(0),
            };
        }
        write_ids(w, &self.ai_ups);
        w.u8(self.shown as u8);
        match &self.page {
            None => {
                w.u8(0);
            }
            Some(p) => {
                w.u8(1).varint(p.rev as u64);
                w.str(cut(&p.text, MOST_PAGE));
                w.str(cut(&p.before, MOST_PAGE));
                write_ids(w, &p.builds);
                write_ids(w, &p.leaves);
                w.str(cut(&p.by, MOST_NAME));
            }
        }
        write_notes(w, &self.notes);
        w.varint(self.oks.len() as u64);
        for s in &self.oks {
            w.u8(*s);
        }
        w.varint(self.said.len() as u64);
        for s in &self.said {
            w.str(cut(s, MOST_LINE));
        }
        write_ideas(w, &self.parked);
        w.varint(self.built.len() as u64);
        for (n, t) in &self.built {
            w.varint(*n as u64);
            w.str(cut(t, 80));
        }
    }

    pub fn read(r: &mut Reader<'_>) -> Result<Self, Broken> {
        let number = r.u32()?;
        let phase = match r.u8()? {
            0 => Phase::Rest,
            1 => Phase::Ideas,
            2 => Phase::Page,
            3 => Phase::Building,
            4 => Phase::Built,
            _ => return Err(Broken),
        };
        let ideas = read_ideas(r, MOST_IDEAS)?;
        let mut votes = BTreeMap::new();
        for _ in 0..r.count(super::wire::MOST_PEOPLE)? {
            let slot = r.u8()?;
            let ups = read_ids(r, UPS)?;
            let not = match r.u8()? {
                0 => None,
                1 => Some(r.u32()?),
                _ => return Err(Broken),
            };
            votes.insert(slot, Votes { ups, not });
        }
        let ai_ups = read_ids(r, MOST_IDEAS)?;
        let shown = r.u8()? == 1;
        let page = match r.u8()? {
            0 => None,
            1 => Some(Page { rev: r.u32()?, text: r.str(MOST_PAGE)?, before: r.str(MOST_PAGE)?, builds: read_ids(r, MOST_IDEAS)?, leaves: read_ids(r, MOST_IDEAS)?, by: r.str(MOST_NAME)? }),
            _ => return Err(Broken),
        };
        let notes = read_notes(r, MOST_NOTES)?;
        let oks = (0..r.count(super::wire::MOST_PEOPLE)?).map(|_| r.u8()).collect::<Result<_, _>>()?;
        let said = (0..r.count(MOST_SAID)?).map(|_| r.str(MOST_LINE)).collect::<Result<_, _>>()?;
        let parked = read_ideas(r, MOST_PARKED)?;
        let built = (0..r.count(1000)?).map(|_| Ok((r.u32()?, r.str(80)?))).collect::<Result<_, _>>()?;
        Ok(Self { number, phase, ideas, votes, ai_ups, shown, page, notes, oks, said, parked, built, ..Self::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anna() -> Author {
        Author { slot: 1, name: "Anna".into() }
    }

    #[test]
    fn a_round_goes_from_ideas_to_its_page_and_is_built() {
        let mut r = Rounds::default();
        assert_eq!(r.idea(anna(), "beans"), Err(Refused), "no round yet");
        r.begin().unwrap();
        assert_eq!(r.number, 1);
        let beans = r.idea(anna(), "  a can of beans  ").unwrap();
        let ghost = r.idea(Author { slot: 0, name: "Host".into() }, "a ghost").unwrap();
        assert_eq!(r.ideas[0].text, "a can of beans");
        assert_eq!(r.idea(anna(), "   "), Err(Refused));
        r.comment(anna(), ghost, "spooky").unwrap();
        // Three ups at most, a not taking the place of an up.
        r.vote(1, beans, Vote::Up).unwrap();
        r.vote(1, ghost, Vote::Up).unwrap();
        r.vote(0, beans, Vote::Not).unwrap();
        r.vote(0, ghost, Vote::Not).unwrap();
        assert_eq!(r.count(beans), (1, 0));
        assert_eq!(r.count(ghost), (1, 1));
        r.vote(1, ghost, Vote::None).unwrap();
        assert_eq!(r.count(ghost), (0, 1));
        // The votes are hidden from the others until the page.
        assert!(r.view_for(1).votes.keys().all(|&s| s == 1));
        r.set_page("TITLE: Beans\n...", vec![beans, 99], vec![ghost], "AI").unwrap();
        assert_eq!(r.page.as_ref().unwrap().builds, vec![beans], "an idea that is not there is left out");
        assert_eq!(r.view_for(1).votes.len(), 2);
        let hash = r.page.as_ref().unwrap().hash();
        r.ok(1, &hash).unwrap();
        assert_eq!(r.ok(0, "0000"), Err(Refused), "an OK for another text");
        r.note(anna(), "more beans").unwrap();
        r.set_page("TITLE: More beans\n...", vec![beans], vec![ghost], "AI").unwrap();
        let page = r.page.as_ref().unwrap();
        assert!(r.oks.is_empty() && page.rev == 2 && page.before.starts_with("TITLE: Beans"), "a revision clears the OKs");
        r.building().unwrap();
        assert_eq!(r.idea(anna(), "late"), Err(Refused), "the round rests while it is built");
        r.built(true);
        assert_eq!(r.phase, Phase::Built);
        assert_eq!(r.built, vec![(1, "More beans".to_string())]);
        assert_eq!(r.parked.iter().map(|i| i.id).collect::<Vec<_>>(), vec![ghost], "what the page left out is parked");
        r.begin().unwrap();
        assert_eq!((r.number, r.ideas.len(), r.parked.len()), (2, 0, 1));
        r.bring_in(ghost).unwrap();
        assert_eq!((r.ideas.len(), r.parked.len()), (1, 0));
        assert!(r.idea(anna(), "next").unwrap() > ghost, "ids go on");
    }

    #[test]
    fn undo_and_cancel_park_the_ideas() {
        let mut r = Rounds::default();
        r.begin().unwrap();
        let a = r.idea(anna(), "a").unwrap();
        r.cancel().unwrap();
        assert_eq!((r.phase, r.parked.len()), (Phase::Rest, 1));
        r.begin().unwrap();
        r.bring_in(a).unwrap();
        r.set_page("TITLE: A", vec![a], vec![], "Host").unwrap();
        r.building().unwrap();
        r.built(false);
        assert_eq!(r.phase, Phase::Page, "a build that failed goes back to the page");
        r.building().unwrap();
        r.built(true);
        assert!(r.parked.is_empty());
        r.undone();
        assert_eq!((r.phase, r.parked.len(), r.built.len()), (Phase::Rest, 1, 0));
    }

    #[test]
    fn a_round_reads_as_written() {
        let mut r = Rounds::default();
        r.begin().unwrap();
        let a = r.idea(anna(), "beans ✓").unwrap();
        r.comment(Author::ai(), a, "funny").unwrap();
        r.vote(1, a, Vote::Up).unwrap();
        r.ai_ups = vec![a];
        r.set_page("TITLE: Beans", vec![a], vec![], "AI").unwrap();
        r.note(anna(), "yes").unwrap();
        r.ok(1, &r.page.as_ref().unwrap().hash()).unwrap();
        r.say("the AI wrote the page");
        let mut w = Writer::bare();
        r.write(&mut w);
        let mut reader = Reader::bare(&w.buf);
        let back = Rounds::read(&mut reader).unwrap();
        reader.done().unwrap();
        assert_eq!(back, Rounds { next_id: 0, ..r });
        let kept: Rounds = toml::from_str(&toml::to_string(&back).unwrap()).unwrap();
        assert_eq!(kept, back, "kept in the config folder as it is");
        assert!(Rounds::read(&mut Reader::bare(&w.buf[..w.buf.len() - 3])).is_err());
    }
}
