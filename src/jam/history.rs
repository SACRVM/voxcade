//! A JAM's history (`docs/multiplayer-plan.md`, "BUILD and UNDO"): a git
//! directory of the JAM's own in the host's config folder, the game folder
//! its work tree (`git --git-dir`), never the game's own repository nor the
//! engine's. Every round is a commit, the hand work before it another
//! ("Before round 4"), so UNDO is one step back. Every call has the JAM as
//! its author, no hooks, no signing, line ends as they are.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

/// What the history leaves out besides the game's own `.gitignore`.
const EXCLUDED: &str = "shots/\nbuilds/\ntarget/\n.git\n";

pub struct History {
    git: PathBuf,
    work: PathBuf,
}

/// What taking a round back came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Undone {
    /// Taken back and committed.
    Clean,
    /// Changed since in these files: nothing done (UNDO ANYWAY puts them
    /// back as they were before the round).
    Conflict(Vec<String>),
}

/// Where the host keeps the history of the game in `work`.
pub fn place(jam_folder: &Path, work: &Path) -> PathBuf {
    let work = crate::files::canonical(work);
    let key = crate::files::hash(work.to_string_lossy().as_bytes());
    jam_folder.join("history").join(&key[..24])
}

impl History {
    /// The history at `git` of the game in `work`, made if new.
    pub fn open(git: &Path, work: &Path) -> Result<Self> {
        work.canonicalize().with_context(|| format!("the game folder {}", work.display()))?;
        let work = crate::files::canonical(work);
        let history = Self { git: std::path::absolute(git)?, work };
        if !git.join("HEAD").is_file() {
            std::fs::create_dir_all(git).with_context(|| format!("making {}", git.display()))?;
            history.run(&["init", "--quiet"])?;
        }
        std::fs::create_dir_all(git.join("info"))?;
        std::fs::write(git.join("info").join("exclude"), EXCLUDED)?;
        Ok(history)
    }

    /// Whether git is there to keep a history with.
    pub fn git_found() -> bool {
        Command::new("git").arg("--version").output().is_ok_and(|o| o.status.success())
    }

    fn command(&self) -> Command {
        let mut c = Command::new("git");
        c.arg("--git-dir").arg(&self.git).arg("--work-tree").arg(&self.work);
        for setting in ["core.autocrlf=false", "core.hooksPath=/dev/null", "commit.gpgsign=false", "user.name=JAM", "user.email=jam@voxcade.invalid", "core.quotePath=false"] {
            c.args(["-c", setting]);
        }
        c.current_dir(&self.work).env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env("GIT_TERMINAL_PROMPT", "0");
        c
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let out = self.command().args(args).output().context("running git")?;
        if !out.status.success() {
            bail!("git {}: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Everything in the folder as it is, committed as `message` (also
    /// when nothing changed): the commit's id.
    pub fn commit(&self, message: &str) -> Result<String> {
        self.run(&["add", "--all", "--", "."])?;
        self.run(&["commit", "--quiet", "--allow-empty", "--no-verify", "-m", message])?;
        Ok(self.run(&["rev-parse", "HEAD"])?.trim().to_string())
    }

    /// The files a commit changed.
    pub fn files_of(&self, commit: &str) -> Result<Vec<String>> {
        Ok(self.run(&["diff-tree", "--no-commit-id", "--name-only", "-r", "--root", commit])?.lines().map(str::to_string).collect())
    }

    /// What changed from `from` to the folder now, as a patch cut to `most`
    /// bytes, and the files.
    pub fn diff_since(&self, from: &str, most: usize) -> Result<(String, Vec<String>)> {
        self.run(&["add", "--all", "--intent-to-add", "--", "."])?;
        let files = self.run(&["diff", "--name-only", from])?.lines().map(str::to_string).collect();
        let patch = self.run(&["diff", "--no-color", "--no-ext-diff", from])?;
        Ok((crate::net::wire::cut(&patch, most).to_string(), files))
    }

    /// The folder put back as it was at `commit`: files changed since put
    /// back, files made since taken out (what git ignores stays).
    pub fn reset_to(&self, commit: &str) -> Result<()> {
        self.run(&["reset", "--quiet", "--hard", commit])?;
        self.run(&["clean", "--quiet", "-d", "--force"])?;
        Ok(())
    }

    /// `commit` taken back as a new commit `message`, if nothing changed
    /// its lines since; else nothing is done and the files are named.
    pub fn undo(&self, commit: &str, message: &str) -> Result<Undone> {
        let out = self.command().args(["revert", "--no-commit", commit]).output().context("running git")?;
        if !out.status.success() {
            let conflicted: Vec<String> = self.run(&["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default().lines().map(str::to_string).collect();
            let _ = self.run(&["revert", "--abort"]);
            let _ = self.run(&["reset", "--quiet", "--hard", "HEAD"]);
            if conflicted.is_empty() {
                bail!("git revert: {}", String::from_utf8_lossy(&out.stderr).trim());
            }
            return Ok(Undone::Conflict(conflicted));
        }
        self.run(&["commit", "--quiet", "--allow-empty", "--no-verify", "-m", message])?;
        Ok(Undone::Clean)
    }

    /// UNDO ANYWAY: the files `commit` changed put back as they were before
    /// it (what was changed in them since is lost), as a new commit.
    pub fn undo_anyway(&self, commit: &str, message: &str) -> Result<()> {
        let parent = format!("{commit}^");
        for file in self.files_of(commit)? {
            let was = self.command().args(["cat-file", "-e", &format!("{parent}:{file}")]).output().is_ok_and(|o| o.status.success());
            if was {
                self.run(&["checkout", &parent, "--", &file])?;
            } else {
                let _ = std::fs::remove_file(self.work.join(&file));
            }
        }
        self.commit(message)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, file: &str, text: &str) {
        std::fs::write(dir.join(file), text).unwrap();
    }

    #[test]
    fn rounds_are_commits_and_undo_takes_one_back() {
        if !History::git_found() {
            panic!("these tests need git");
        }
        let root = crate::scratch::Scratch::new("jam-history");
        let (game, git) = (root.join("game"), root.join("history"));
        std::fs::create_dir_all(game.join("shots")).unwrap();
        write(&game, "main.lua", "a\nb\nc\n");
        write(&game.join("shots"), "x.png", "picture");
        let h = History::open(&git, &game).unwrap();
        let before = h.commit("Before round 1").unwrap();
        assert_eq!(h.files_of(&before).unwrap(), ["main.lua"], "shots/ is no part of it");
        // The agent's round: a line changed, a file made.
        write(&game, "main.lua", "a\nB\nc\n");
        write(&game, "beans.lua", "beans\n");
        let (patch, files) = h.diff_since(&before, 10_000).unwrap();
        assert_eq!(files, ["beans.lua", "main.lua"]);
        assert!(patch.contains("+B"));
        let round = h.commit("Round 1: beans").unwrap();
        // Taken back cleanly.
        assert_eq!(h.undo(&round, "Undo round 1").unwrap(), Undone::Clean);
        assert_eq!(std::fs::read_to_string(game.join("main.lua")).unwrap(), "a\nb\nc\n");
        assert!(!game.join("beans.lua").exists());
        // A round whose line was changed by hand since: named, nothing done,
        // then UNDO ANYWAY.
        write(&game, "main.lua", "a\nB\nc\n");
        let round = h.commit("Round 2").unwrap();
        write(&game, "main.lua", "a\nBB\nc\n");
        h.commit("Before undoing round 2").unwrap();
        assert_eq!(h.undo(&round, "Undo round 2").unwrap(), Undone::Conflict(vec!["main.lua".into()]));
        assert_eq!(std::fs::read_to_string(game.join("main.lua")).unwrap(), "a\nBB\nc\n", "left as it was");
        h.undo_anyway(&round, "Undo round 2 anyway").unwrap();
        assert_eq!(std::fs::read_to_string(game.join("main.lua")).unwrap(), "a\nb\nc\n");
        // CANCEL BUILD: back to before, made files gone, shots kept.
        let before = h.commit("Before round 3").unwrap();
        write(&game, "main.lua", "broken");
        write(&game, "new.lua", "x");
        h.reset_to(&before).unwrap();
        assert_eq!(std::fs::read_to_string(game.join("main.lua")).unwrap(), "a\nb\nc\n");
        assert!(!game.join("new.lua").exists() && game.join("shots/x.png").exists());
        assert!(!game.join(".git").exists(), "the game folder gets no repository of its own");
    }
}
