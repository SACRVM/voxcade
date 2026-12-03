//! BUILD and UNDO in a JAM, the game master's (`docs/multiplayer-plan.md`,
//! "BUILD and UNDO"): the probe first, the locks taken back and the texts
//! written, the hand work committed in the JAM's own history ("Before
//! round 4"), then the agent in a fresh conversation in the host's console,
//! confined (`jam::build`); its steps go to everyone as the round's lines.
//! ACCEPT BUILD scans the folder, commits the round and has the chat AI
//! compare it with the page; CANCEL BUILD stops the agent and puts the
//! folder back; UNDO takes the last round back, UNDO ANYWAY where its
//! files were changed since.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::*;
use crate::jam::history::{self, History, Undone};
use crate::jam::round::{Phase, Rounds};
use crate::jam::{ai, build};

/// How often the agent's transcript is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What the build's part of the window keeps between frames.
#[derive(Default)]
pub struct BuildUi {
    /// How far the agent's transcript was read; whether its turn ended.
    read: u64,
    pub(super) waiting: bool,
    looked: Option<Instant>,
    /// The files UNDO could not take back cleanly.
    pub(super) conflict: Option<Vec<String>>,
    review: Option<mpsc::Receiver<anyhow::Result<ai::Review>>>,
}

impl Shell {
    fn jam_history(&self) -> anyhow::Result<History> {
        let jam = crate::settings::config_dir().join("jam");
        History::open(&history::place(&jam, &self.dir), &self.dir)
    }

    /// A line in the round for everyone, and in OUTPUT.
    fn jam_say(&mut self, line: &str, kind: Option<Kind>) {
        if let Some(jam) = &mut self.jam.jam {
            jam.game_master(|r, _| {
                r.say(line);
                Ok(())
            });
        }
        if let Some(kind) = kind {
            self.report(kind, format!("JAM: {line}"), None);
        }
    }

    fn rounds_now(&self) -> Option<Rounds> {
        self.jam.jam.as_ref().filter(|j| j.hosting()).and_then(|j| j.rounds().cloned())
    }

    /// BUILD: the page built by the agent, if the sandbox holds here.
    pub(super) fn jam_build(&mut self) {
        let Some(r) = self.rounds_now().filter(|r| r.phase == Phase::Page) else { return };
        let config = crate::settings::config_dir();
        if let Err(why) = build::probe(&self.dir, &config) {
            self.jam_say(&format!("BUILD cannot start: {why}"), Some(Kind::Error));
            return;
        }
        if !History::git_found() {
            self.jam_say("BUILD needs git on the host's machine for the JAM's history (UNDO)", Some(Kind::Error));
            return;
        }
        if !self.agent.finder.finds(self.forms.prefs.agent.program()) {
            self.jam_say("BUILD needs Claude Code on the host's machine", Some(Kind::Error));
            return;
        }
        // Everything held given back, every text written as it stands.
        if let Some(jam) = &mut self.jam.jam {
            for (path, _) in jam.locks() {
                jam.take_back(&path);
            }
            jam.write_all();
        }
        let history = match self.jam_history() {
            Ok(h) => h,
            Err(e) => return self.jam_say(&format!("BUILD cannot start: the history: {e:#}"), Some(Kind::Error)),
        };
        let before = match history.commit(&format!("Before round {}", r.number)) {
            Ok(c) => c,
            Err(e) => return self.jam_say(&format!("BUILD cannot start: committing the hand work: {e:#}"), Some(Kind::Error)),
        };
        let page = r.page.as_ref().map(|p| p.text.clone()).unwrap_or_default();
        let id = crate::ide::claude::session_id();
        let exe = crate::cli::program().unwrap_or_else(|_| std::path::PathBuf::from("voxcade"));
        let files = build::write_files(&config.join("jam").join("build"), &self.dir, &config, &exe, &build::brief(&self.title, r.number, &page));
        let command = match files.and_then(|f| build::command(&id, r.number, &f)) {
            Ok(c) => c,
            Err(e) => return self.jam_say(&format!("BUILD cannot start: {e:#}"), Some(Kind::Error)),
        };
        let (number, agent) = (r.number, id.clone());
        let started = self.jam.jam.as_mut().and_then(|j| {
            j.game_master(|r, _| {
                r.building()?;
                (r.before, r.agent) = (before, agent);
                r.say(&format!("BUILD: the agent builds round {number}; the files rest meanwhile"));
                Ok(())
            })
        });
        if !started.is_some_and(|s| s.is_ok()) {
            return;
        }
        self.jam.build = BuildUi::default();
        // The console shown, the agent started there anew.
        self.forms.prefs.console = true;
        self.memory.console_folded = false;
        self.below.output_shown = false;
        self.below.jam_shown = false;
        self.console.type_command(&command, true);
    }

    /// While the agent builds: its new steps for everyone.
    pub(super) fn jam_watch_agent(&mut self, now: Instant) {
        let Some(r) = self.rounds_now().filter(|r| r.phase == Phase::Building) else { return };
        if self.jam.build.looked.is_some_and(|t| now.duration_since(t) < LOOK_EVERY) {
            return;
        }
        self.jam.build.looked = Some(now);
        let Some(file) = build::transcript(&self.dir, &r.agent) else { return };
        let Ok(bytes) = std::fs::read(&file) else { return };
        let from = (self.jam.build.read as usize).min(bytes.len());
        // Whole lines only.
        let Some(end) = bytes[from..].iter().rposition(|b| *b == b'\n').map(|i| from + i + 1) else { return };
        self.jam.build.read = end as u64;
        let (steps, ended) = build::steps(&String::from_utf8_lossy(&bytes[from..end]), &self.dir);
        if let Some(ended) = ended {
            self.jam.build.waiting = ended;
        }
        if steps.is_empty() {
            return;
        }
        if let Some(jam) = &mut self.jam.jam {
            jam.game_master(|r, _| {
                for s in &steps {
                    r.say(s);
                }
                Ok(())
            });
        }
    }

    /// ACCEPT BUILD: the folder scanned, the round committed, everyone told.
    pub(super) fn jam_accept(&mut self) {
        let Some(r) = self.rounds_now().filter(|r| r.phase == Phase::Building) else { return };
        let history = match self.jam_history() {
            Ok(h) => h,
            Err(e) => return self.jam_say(&format!("the history: {e:#}"), Some(Kind::Error)),
        };
        let (folder, _) = crate::jam::check(&self.dir);
        if !folder.problems.is_empty() {
            let _ = history.reset_to(&r.before);
            self.jam_end_build();
            let line = format!("the round failed and was put back: {}", folder.problems.join("; "));
            return self.jam_say(&line, Some(Kind::Error));
        }
        let (patch, files) = match history.diff_since(&r.before, 60_000) {
            Ok(d) => d,
            Err(e) => return self.jam_say(&format!("the history: {e:#}"), Some(Kind::Error)),
        };
        if files.is_empty() {
            return self.jam_say("the agent changed nothing yet: CANCEL BUILD, or let it go on", None);
        }
        let page = r.page.clone().unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        for id in &page.builds {
            if let Some(i) = r.ideas.iter().find(|i| i.id == *id)
                && !names.contains(&i.by.name)
            {
                names.push(i.by.name.clone());
            }
        }
        let title = crate::jam::round::title_of(&page.text);
        let message = if names.is_empty() { format!("Round {}: {title}", r.number) } else { format!("Round {}: {title} ({})", r.number, names.join(", ")) };
        let commit = match history.commit(&message) {
            Ok(c) => c,
            Err(e) => return self.jam_say(&format!("committing the round: {e:#}"), Some(Kind::Error)),
        };
        if let Some(jam) = &mut self.jam.jam {
            jam.game_master(|r, _| {
                r.commit = commit;
                r.built(true);
                r.say(&format!("ROUND {} BUILT: {}", r.number, files.join(", ")));
                Ok(())
            });
        }
        // A fresh look: the page against what changed.
        let (tx, rx) = mpsc::channel();
        let program = crate::ide::claude::Finder::system().locate(self.forms.prefs.agent.program());
        let room = crate::settings::config_dir().join("jam").join("ai-room");
        let wake = self.jam.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ai::review(&program, &room, &page.text, &files, &patch));
            if let Some(ctx) = wake {
                ctx.request_repaint();
            }
        });
        self.jam.build.review = Some(rx);
    }

    /// What the fresh look found, once it came.
    pub(super) fn jam_review(&mut self) {
        let Some(rx) = &self.jam.build.review else { return };
        let Ok(found) = rx.try_recv() else { return };
        self.jam.build.review = None;
        match found {
            Ok(review) => {
                if review.missing.is_empty() && review.unasked.is_empty() {
                    self.jam_say("the AI's look: the round does what the page says", None);
                }
                for m in review.missing {
                    self.jam_say(&format!("the AI's look, missing: {m}"), None);
                }
                for u in review.unasked {
                    self.jam_say(&format!("the AI's look, not on the page: {u}"), None);
                }
            }
            Err(e) => self.jam_say(&format!("the AI could not look at the round: {e:#}"), None),
        }
    }

    /// The build over without a round: the page again.
    fn jam_end_build(&mut self) {
        if let Some(jam) = &mut self.jam.jam {
            jam.game_master(|r, _| {
                r.built(false);
                Ok(())
            });
        }
        self.jam.build = BuildUi::default();
    }

    /// CANCEL BUILD: the agent stopped, the folder as it was before.
    pub(super) fn jam_cancel_build(&mut self) {
        let Some(r) = self.rounds_now().filter(|r| r.phase == Phase::Building) else { return };
        // A console begun anew ends what ran in it.
        self.console.type_command("", true);
        match self.jam_history().and_then(|h| h.reset_to(&r.before)) {
            Ok(()) => {
                self.jam_end_build();
                self.jam_say("BUILD cancelled: the files are as they were before it", Some(Kind::Note));
            }
            Err(e) => self.jam_say(&format!("putting the files back: {e:#}"), Some(Kind::Error)),
        }
    }

    /// UNDO (and UNDO ANYWAY): the last round taken back.
    pub(super) fn jam_undo(&mut self, anyway: bool) {
        let Some(r) = self.rounds_now().filter(|r| r.phase == Phase::Built && !r.commit.is_empty()) else { return };
        if let Some(jam) = &mut self.jam.jam {
            for (path, _) in jam.locks() {
                jam.take_back(&path);
            }
            jam.write_all();
        }
        let history = match self.jam_history() {
            Ok(h) => h,
            Err(e) => return self.jam_say(&format!("the history: {e:#}"), Some(Kind::Error)),
        };
        if let Err(e) = history.commit(&format!("Before undoing round {}", r.number)) {
            return self.jam_say(&format!("committing the hand work: {e:#}"), Some(Kind::Error));
        }
        let done = if anyway { history.undo_anyway(&r.commit, &format!("Undo round {} anyway", r.number)).map(|()| Undone::Clean) } else { history.undo(&r.commit, &format!("Undo round {}", r.number)) };
        match done {
            Ok(Undone::Clean) => {
                self.jam.build.conflict = None;
                if let Some(jam) = &mut self.jam.jam {
                    jam.game_master(|r, _| {
                        r.undone();
                        r.commit.clear();
                        r.say(&format!("ROUND {} TAKEN BACK; saves, settings and high scores stay as they are", r.number));
                        Ok(())
                    });
                }
            }
            Ok(Undone::Conflict(files)) => {
                self.jam_say(&format!("UNDO: changed since the round, nothing done: {}", files.join(", ")), Some(Kind::Note));
                self.jam.build.conflict = Some(files);
            }
            Err(e) => self.jam_say(&format!("UNDO: {e:#}"), Some(Kind::Error)),
        }
    }
}
