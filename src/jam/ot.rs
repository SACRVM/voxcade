//! Operational transform for a GAME JAM's texts (`docs/multiplayer-plan.md`,
//! "The code together"), written in the image of ot.js (Tim Baumann, MIT)
//! and its Rust port, the `operational-transform` crate (0.6.1, MIT): a
//! change is a run of retain, insert and delete over the whole text,
//! counted in Unicode scalar values (Rust's `char`, never UTF-16). One
//! machine, the host, orders every change, so only `transform`'s first
//! property (TP1) is needed: two changes made on the same text, each
//! transformed over the other, give one text in either order.

use std::fmt;

/// One step of a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// So many characters kept as they are.
    Retain(usize),
    Insert(String),
    /// So many characters taken out.
    Delete(usize),
}

/// A change of a whole text: its steps cover the text it was made on
/// (`base`) and make one of `target` characters.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Change {
    steps: Vec<Step>,
    base: usize,
    target: usize,
}

impl fmt::Debug for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.steps)
    }
}

/// A change that does not fit the text it is applied to, or another change.
#[derive(Debug, PartialEq, Eq)]
pub struct Misfit;

impl fmt::Display for Misfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a change that does not fit the text")
    }
}

impl std::error::Error for Misfit {}

impl Change {
    pub fn new() -> Self {
        Self::default()
    }

    /// The steps, joined where two of a kind follow each other.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// How long the text it applies to is, and the one it makes.
    pub fn base(&self) -> usize {
        self.base
    }

    pub fn target(&self) -> usize {
        self.target
    }

    /// Whether it changes nothing.
    pub fn is_noop(&self) -> bool {
        self.steps.iter().all(|s| matches!(s, Step::Retain(_)))
    }

    pub fn retain(&mut self, n: usize) -> &mut Self {
        if n == 0 {
            return self;
        }
        self.base += n;
        self.target += n;
        if let Some(Step::Retain(last)) = self.steps.last_mut() {
            *last += n;
        } else {
            self.steps.push(Step::Retain(n));
        }
        self
    }

    /// Inserts `text`; an insert and a delete at one place are always
    /// written insert first, so one change has one form.
    pub fn insert(&mut self, text: &str) -> &mut Self {
        if text.is_empty() {
            return self;
        }
        self.target += text.chars().count();
        match self.steps.as_mut_slice() {
            [.., Step::Insert(last)] => last.push_str(text),
            [.., Step::Insert(before), Step::Delete(_)] => before.push_str(text),
            [.., Step::Delete(n)] => {
                let n = *n;
                let at = self.steps.len() - 1;
                self.steps[at] = Step::Insert(text.to_string());
                self.steps.push(Step::Delete(n));
            }
            _ => self.steps.push(Step::Insert(text.to_string())),
        }
        self
    }

    pub fn delete(&mut self, n: usize) -> &mut Self {
        if n == 0 {
            return self;
        }
        self.base += n;
        if let Some(Step::Delete(last)) = self.steps.last_mut() {
            *last += n;
        } else {
            self.steps.push(Step::Delete(n));
        }
        self
    }

    fn push(&mut self, step: Step) {
        match step {
            Step::Retain(n) => self.retain(n),
            Step::Insert(t) => self.insert(&t),
            Step::Delete(n) => self.delete(n),
        };
    }

    /// The text `text` changed: Misfit if it is not as long as the base.
    pub fn apply(&self, text: &str) -> Result<String, Misfit> {
        if text.chars().count() != self.base {
            return Err(Misfit);
        }
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars();
        for step in &self.steps {
            match step {
                Step::Retain(n) => out.extend(chars.by_ref().take(*n)),
                Step::Insert(t) => out.push_str(t),
                Step::Delete(n) => {
                    chars.by_ref().take(*n).for_each(drop);
                }
            }
        }
        Ok(out)
    }

    /// The change that undoes this one on the text it made, `text` the
    /// text it was made on.
    pub fn invert(&self, text: &str) -> Change {
        let mut inverse = Change::new();
        let mut chars = text.chars();
        for step in &self.steps {
            match step {
                Step::Retain(n) => {
                    inverse.retain(*n);
                    chars.by_ref().take(*n).for_each(drop);
                }
                Step::Insert(t) => {
                    inverse.delete(t.chars().count());
                }
                Step::Delete(n) => {
                    let taken: String = chars.by_ref().take(*n).collect();
                    inverse.insert(&taken);
                }
            }
        }
        inverse
    }

    /// This change, then `next` (made on the text this one makes), as one.
    pub fn compose(&self, next: &Change) -> Result<Change, Misfit> {
        if self.target != next.base {
            return Err(Misfit);
        }
        let mut out = Change::new();
        let mut a = self.steps.iter().cloned();
        let mut b = next.steps.iter().cloned();
        let (mut x, mut y) = (a.next(), b.next());
        loop {
            match (x.take(), y.take()) {
                (None, None) => return Ok(out),
                (Some(Step::Delete(n)), other) => {
                    out.delete(n);
                    (x, y) = (a.next(), other);
                }
                (other, Some(Step::Insert(t))) => {
                    out.insert(&t);
                    (x, y) = (other, b.next());
                }
                (None, _) | (_, None) => return Err(Misfit),
                (Some(Step::Retain(n)), Some(Step::Retain(m))) => {
                    out.retain(n.min(m));
                    (x, y) = split(Step::Retain, n, m, &mut a, &mut b);
                }
                (Some(Step::Insert(t)), Some(Step::Delete(m))) => {
                    let n = t.chars().count();
                    (x, y) = match n.cmp(&m) {
                        std::cmp::Ordering::Less => (a.next(), Some(Step::Delete(m - n))),
                        std::cmp::Ordering::Equal => (a.next(), b.next()),
                        std::cmp::Ordering::Greater => (Some(Step::Insert(t.chars().skip(m).collect())), b.next()),
                    };
                }
                (Some(Step::Insert(t)), Some(Step::Retain(m))) => {
                    let n = t.chars().count();
                    out.insert(&t.chars().take(m).collect::<String>());
                    (x, y) = match n.cmp(&m) {
                        std::cmp::Ordering::Less => (a.next(), Some(Step::Retain(m - n))),
                        std::cmp::Ordering::Equal => (a.next(), b.next()),
                        std::cmp::Ordering::Greater => (Some(Step::Insert(t.chars().skip(m).collect())), b.next()),
                    };
                }
                (Some(Step::Retain(n)), Some(Step::Delete(m))) => {
                    out.delete(n.min(m));
                    (x, y) = split2(Step::Retain, Step::Delete, n, m, &mut a, &mut b);
                }
            }
        }
    }

    /// Two changes made on one text, each brought over the other: (this
    /// one after `other`, `other` after this one). Where both insert at one
    /// place, `first`'s text stays first: the one the host logged.
    pub fn transform(&self, other: &Change, first: Side) -> Result<(Change, Change), Misfit> {
        if self.base != other.base {
            return Err(Misfit);
        }
        let (mut a1, mut b1) = (Change::new(), Change::new());
        let mut a = self.steps.iter().cloned();
        let mut b = other.steps.iter().cloned();
        let (mut x, mut y) = (a.next(), b.next());
        loop {
            match (x.take(), y.take()) {
                (None, None) => return Ok((a1, b1)),
                (Some(Step::Insert(t)), Some(Step::Insert(u))) => {
                    // Both at one place: the first's before.
                    if first == Side::This {
                        let n = t.chars().count();
                        a1.insert(&t);
                        b1.retain(n);
                        (x, y) = (a.next(), Some(Step::Insert(u)));
                    } else {
                        let n = u.chars().count();
                        b1.insert(&u);
                        a1.retain(n);
                        (x, y) = (Some(Step::Insert(t)), b.next());
                    }
                }
                (Some(Step::Insert(t)), other) => {
                    a1.insert(&t);
                    b1.retain(t.chars().count());
                    (x, y) = (a.next(), other);
                }
                (other, Some(Step::Insert(u))) => {
                    a1.retain(u.chars().count());
                    b1.insert(&u);
                    (x, y) = (other, b.next());
                }
                (None, _) | (_, None) => return Err(Misfit),
                (Some(Step::Retain(n)), Some(Step::Retain(m))) => {
                    a1.retain(n.min(m));
                    b1.retain(n.min(m));
                    (x, y) = split(Step::Retain, n, m, &mut a, &mut b);
                }
                (Some(Step::Delete(n)), Some(Step::Delete(m))) => {
                    // Both took the same out: once is enough.
                    (x, y) = split(Step::Delete, n, m, &mut a, &mut b);
                }
                (Some(Step::Delete(n)), Some(Step::Retain(m))) => {
                    a1.delete(n.min(m));
                    (x, y) = split2(Step::Delete, Step::Retain, n, m, &mut a, &mut b);
                }
                (Some(Step::Retain(n)), Some(Step::Delete(m))) => {
                    b1.delete(n.min(m));
                    (x, y) = split2(Step::Retain, Step::Delete, n, m, &mut a, &mut b);
                }
            }
        }
    }

    /// Where the character place `at` of the text this change was made on
    /// lies after it; an insert right at it goes before it when `own` (the
    /// cursor of whoever typed it moves on), after it otherwise.
    pub fn place(&self, at: usize, own: bool) -> usize {
        let (mut old, mut new) = (0usize, 0usize);
        for step in &self.steps {
            match step {
                Step::Retain(n) => {
                    if at < old + n {
                        return new + (at - old);
                    }
                    old += n;
                    new += n;
                }
                Step::Insert(t) => {
                    if old < at || own {
                        new += t.chars().count();
                    }
                }
                Step::Delete(n) => {
                    if at < old + n {
                        // Inside what was taken out: where it began.
                        return new;
                    }
                    old += n;
                }
            }
        }
        new + at.saturating_sub(old)
    }

    /// The change from `before` to `after`, one stretch: what they share at
    /// their start and end kept, the rest between replaced.
    pub fn between(before: &str, after: &str) -> Change {
        let (b, a): (Vec<char>, Vec<char>) = (before.chars().collect(), after.chars().collect());
        let head = b.iter().zip(&a).take_while(|(x, y)| x == y).count();
        let most = b.len().min(a.len()) - head;
        let tail = b.iter().rev().zip(a.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
        let mut change = Change::new();
        change.retain(head);
        change.insert(&a[head..a.len() - tail].iter().collect::<String>());
        change.delete(b.len() - tail - head);
        change.retain(tail);
        change
    }
}

/// Which of two changes the host logged first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    This,
    Other,
}

/// What is left of two steps of one kind `n` and `m` long after their
/// shorter part, the next where one ran out.
fn split(kind: fn(usize) -> Step, n: usize, m: usize, a: &mut impl Iterator<Item = Step>, b: &mut impl Iterator<Item = Step>) -> (Option<Step>, Option<Step>) {
    split2(kind, kind, n, m, a, b)
}

fn split2(first: fn(usize) -> Step, second: fn(usize) -> Step, n: usize, m: usize, a: &mut impl Iterator<Item = Step>, b: &mut impl Iterator<Item = Step>) -> (Option<Step>, Option<Step>) {
    match n.cmp(&m) {
        std::cmp::Ordering::Less => (a.next(), Some(second(m - n))),
        std::cmp::Ordering::Equal => (a.next(), b.next()),
        std::cmp::Ordering::Greater => (Some(first(n - m)), b.next()),
    }
}

impl Change {
    /// Its steps as given, checked: none empty (the wire's reader).
    pub fn of(steps: Vec<Step>) -> Option<Change> {
        let mut change = Change::new();
        for s in steps {
            if matches!(&s, Step::Retain(0) | Step::Delete(0)) || matches!(&s, Step::Insert(t) if t.is_empty()) {
                return None;
            }
            change.push(s);
        }
        Some(change)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small generator of our own (SplitMix64), so every run tries the same.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: usize) -> usize {
            if n == 0 { 0 } else { (self.next() % n as u64) as usize }
        }

        /// A few characters: plain, umlauts, emoji, a combining mark, line ends.
        fn text(&mut self, most: usize) -> String {
            const SIGNS: [&str; 10] = ["a", "b", "ü", "\n", "😀", "e\u{301}", " ", "\r\n", "z", "ß"];
            (0..self.below(most + 1)).map(|_| SIGNS[self.below(SIGNS.len())]).collect()
        }

        /// A change of `text`.
        fn change(&mut self, text: &str) -> Change {
            let n = text.chars().count();
            let mut c = Change::new();
            let mut at = 0;
            while at < n {
                let len = 1 + self.below((n - at).min(4));
                match self.below(4) {
                    0 => {
                        c.delete(len);
                    }
                    1 => {
                        c.insert(&self.text(3));
                        c.retain(len);
                    }
                    _ => {
                        c.retain(len);
                    }
                }
                at += len;
            }
            if self.below(2) == 0 {
                c.insert(&self.text(3));
            }
            c
        }
    }

    /// Two changes on one text, each transformed over the other, give one
    /// text in either order (TP1), a thousand times over texts of umlauts,
    /// emoji, combining marks and line ends; composing and inverting fit.
    #[test]
    fn transformed_changes_meet_in_one_text() {
        let mut dice = Dice(7);
        for _ in 0..2000 {
            let text = dice.text(12);
            let (a, b) = (dice.change(&text), dice.change(&text));
            for first in [Side::This, Side::Other] {
                let (a1, b1) = a.transform(&b, first).unwrap();
                let one = b1.apply(&a.apply(&text).unwrap()).unwrap();
                let two = a1.apply(&b.apply(&text).unwrap()).unwrap();
                assert_eq!(one, two, "{text:?} {a:?} {b:?}");
            }
            let after = a.apply(&text).unwrap();
            assert_eq!(a.invert(&text).apply(&after).unwrap(), text);
            let c = dice.change(&after);
            assert_eq!(a.compose(&c).unwrap().apply(&text).unwrap(), c.apply(&after).unwrap());
            let between = Change::between(&text, &after);
            assert_eq!(between.apply(&text).unwrap(), after);
        }
    }

    /// Two inserts at one place: the logged one stays first, either way it
    /// is transformed; a change on a text of another length does not fit.
    #[test]
    fn the_logged_insert_stays_first() {
        let mut a = Change::new();
        a.retain(2).insert("A").retain(1);
        let mut b = Change::new();
        b.retain(2).insert("B").retain(1);
        let (a1, b1) = a.transform(&b, Side::This).unwrap();
        assert_eq!(b1.apply(&a.apply("xyz").unwrap()).unwrap(), "xyABz");
        assert_eq!(a1.apply(&b.apply("xyz").unwrap()).unwrap(), "xyABz");
        let (_, b1) = a.transform(&b, Side::Other).unwrap();
        assert_eq!(b1.apply(&a.apply("xyz").unwrap()).unwrap(), "xyBAz");
        assert_eq!(a.apply("xy"), Err(Misfit));
        assert!(Change::of(vec![Step::Retain(0)]).is_none());
    }

    /// A cursor moves with what is typed before it and stays where it was
    /// for what is typed after it; at an insert right at it, the typist's
    /// moves on and another's stays; inside a stretch taken out it goes to
    /// where the stretch began.
    #[test]
    fn a_place_moves_with_the_text() {
        let mut c = Change::new();
        c.retain(2).insert("AB").retain(3);
        assert_eq!(c.place(0, false), 0);
        assert_eq!(c.place(2, false), 2);
        assert_eq!(c.place(2, true), 4);
        assert_eq!(c.place(4, false), 6);
        assert_eq!(c.place(5, false), 7);
        let mut d = Change::new();
        d.retain(1).delete(3).retain(1);
        assert_eq!(d.place(0, false), 0);
        assert_eq!(d.place(2, false), 1);
        assert_eq!(d.place(4, false), 1);
        assert_eq!(d.place(5, false), 2);
    }
}
