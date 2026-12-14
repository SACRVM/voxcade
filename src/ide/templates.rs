//! NEW: a game begun from a template, in the projects folder (the
//! settings'). The templates lie in the repository's `templates/` and are
//! built into the program, so a build makes new games anywhere: a first
//! game to learn on (one small room on the platformer kit, the game HELP's
//! course YOUR FIRST GAME builds on), an empty
//! one (no kit, the script makes the rules), a jump & run (the platformer kit, Voxkeep's room), a
//! shooter (the shooter kit, a yard built in code) and an action RPG (the RPG kit, a room built in
//! code). Their title is "My
//! Game", which becomes the new game's name.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::prefs::Agent;

/// The game's own notes for an agent, `{title}` and `{template}` to fill.
const NOTES: &str = include_str!("game_claude.md");

/// A game to begin from.
pub struct Template {
    /// Its name in the IDE, and a line of what it is.
    pub name: &'static str,
    pub about: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

macro_rules! file {
    ($template:literal, $file:literal) => {
        ($file, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/templates/", $template, "/", $file)) as &[u8])
    };
}

pub const TEMPLATES: [Template; 5] = [
    Template {
        name: FIRST_GAME,
        about: "One room: a hero, gems, a slime, spikes and a door. Small enough to read; HELP's course begins here.",
        files: &[
            file!("first", "blocks/ladder.vvx"),
            file!("first", "blocks/plank.vvx"),
            file!("first", "blocks/spikes.vvx"),
            file!("first", "blocks/stone.vvx"),
            file!("first", "blocks/wall.vvx"),
            file!("first", "conf.lua"),
            file!("first", "door.vvx"),
            file!("first", "gem.vvx"),
            file!("first", "hero.vvx"),
            file!("first", "levels/01_room.toml"),
            file!("first", "main.lua"),
            file!("first", "music/under_the_dunes.mml"),
            file!("first", "scenarios/door_open.lua"),
            file!("first", "slime.vvx"),
        ],
    },
    Template {
        name: "EMPTY",
        about: "A floor and a figure the arrows walk; every rule is yours to write.",
        files: &[
            file!("empty", "conf.lua"),
            file!("empty", "hero.vvx"),
            file!("empty", "hero2.vvx"),
            file!("empty", "main.lua"),
            file!("empty", "scenarios/far_corner.lua"),
        ],
    },
    Template {
        name: "JUMP & RUN",
        about: "A castle room of voxel blocks, a hero who runs, jumps and climbs, gems and a door.",
        files: &[
            file!("platformer", "bat.vvx"),
            file!("platformer", "blocks/ladder.vvx"),
            file!("platformer", "blocks/plank.vvx"),
            file!("platformer", "blocks/spikes.vvx"),
            file!("platformer", "blocks/stone.vvx"),
            file!("platformer", "blocks/wall.vvx"),
            file!("platformer", "conf.lua"),
            file!("platformer", "door.vvx"),
            file!("platformer", "gem.vvx"),
            file!("platformer", "hero.vvx"),
            file!("platformer", "hero2.vvx"),
            file!("platformer", "levels/01_room.toml"),
            file!("platformer", "main.lua"),
            file!("platformer", "music/under_the_dunes.mml"),
            file!("platformer", "scenarios/door_open.lua"),
            file!("platformer", "scenarios/spikes.lua"),
            file!("platformer", "slime.vvx"),
            file!("platformer", "torch.vvx"),
        ],
    },
    Template {
        name: "SHOOTER",
        about: "A yard to run and fire through, walls to hide behind, riflemen up ahead.",
        files: &[
            file!("shooter", "conf.lua"),
            file!("shooter", "enemy.vvx"),
            file!("shooter", "main.lua"),
            file!("shooter", "music/hot_pursuit.mml"),
            file!("shooter", "player.vvx"),
            file!("shooter", "player2.vvx"),
            file!("shooter", "scenarios/last_life.lua"),
        ],
    },
    Template {
        name: "ACTION RPG",
        about: "A room seen from above, a sword and a bow, goblins that close in, a chest; one to four play.",
        files: &[
            file!("rpg", "arrow.vvx"),
            file!("rpg", "camp/campfire.vvx"),
            file!("rpg", "camp/stall.vvx"),
            file!("rpg", "chest.vvx"),
            file!("rpg", "coin.vvx"),
            file!("rpg", "conf.lua"),
            file!("rpg", "ember.vvx"),
            file!("rpg", "enchant.lua"),
            file!("rpg", "gear.lua"),
            file!("rpg", "glint.vvx"),
            file!("rpg", "hero.vvx"),
            file!("rpg", "hero2.vvx"),
            file!("rpg", "hero3.vvx"),
            file!("rpg", "hero4.vvx"),
            file!("rpg", "hexer.vvx"),
            file!("rpg", "hud.lua"),
            file!("rpg", "items.lua"),
            file!("rpg", "items/bell.vvx"),
            file!("rpg", "items/charm.vvx"),
            file!("rpg", "items/coat.vvx"),
            file!("rpg", "items/feather.vvx"),
            file!("rpg", "items/orb.vvx"),
            file!("rpg", "items/plate.vvx"),
            file!("rpg", "items/thornmail.vvx"),
            file!("rpg", "loot.lua"),
            file!("rpg", "main.lua"),
            file!("rpg", "merchant.vvx"),
            file!("rpg", "mossback.vvx"),
            file!("rpg", "music/night_patrol.mml"),
            file!("rpg", "potion.vvx"),
            file!("rpg", "quiver.vvx"),
            file!("rpg", "scenarios/enchanting.lua"),
            file!("rpg", "scenarios/full_bag.lua"),
            file!("rpg", "scenarios/last_foe.lua"),
            file!("rpg", "scenarios/merchant.lua"),
            file!("rpg", "screens.lua"),
            file!("rpg", "weapons/ember_blade.vvx"),
            file!("rpg", "weapons/hex_staff.vvx"),
            file!("rpg", "weapons/hunting_bow.vvx"),
            file!("rpg", "weapons/moon_glaive.vvx"),
            file!("rpg", "weapons/recurve_bow.vvx"),
            file!("rpg", "weapons/shield.vvx"),
            file!("rpg", "weapons/short_sword.vvx"),
            file!("rpg", "weapons/star_bow.vvx"),
        ],
    },
];

/// The first template's name: the one NEW's form opens on, and the game
/// HELP's course is built on.
pub const FIRST_GAME: &str = "FIRST GAME";

impl Template {
    /// The lines of Lua a game begun from it has to read: its `.lua`
    /// files but the scenarios (which try it, and play no part in it).
    pub fn lua_lines(&self) -> usize {
        self.files.iter().filter(|(f, _)| f.ends_with(".lua") && !f.starts_with("scenarios/")).map(|(_, b)| b.split(|&c| c == b'\n').count() - usize::from(b.ends_with(b"\n"))).sum()
    }

    /// NEW's quiet label of its size: `1,637 LINES OF LUA`.
    pub fn size_label(&self) -> String {
        let digits = self.lua_lines().to_string();
        let mut grouped = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(c);
        }
        format!("{grouped} LINES OF LUA")
    }
}

/// The folder a game called `name` gets in `projects`: its name in small
/// letters, every sign but letters and digits a dash.
pub fn folder_for(projects: &Path, name: &str) -> PathBuf {
    let mut folder: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    while folder.contains("--") {
        folder = folder.replace("--", "-");
    }
    projects.join(folder.trim_matches('-'))
}

/// What came of making the game a git repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Git {
    /// `git` is not there, or would not start a repository.
    Without,
    /// A repository, but the first commit did not happen (no identity set).
    Started,
    /// A repository with the first commit.
    Committed,
}

impl Git {
    /// One plain sentence of it, for where the IDE says such things (NEW
    /// has no place for a remark that is no error yet).
    #[allow(dead_code)]
    pub fn said(self) -> &'static str {
        match self {
            Git::Without => "git is not installed, so the game is no git repository.",
            Git::Started => "The game is a git repository, but its first commit did not happen (git needs your name and email: git config --global user.name, user.email).",
            Git::Committed => "The game is a git repository, with its first commit made.",
        }
    }
}

/// A game begun: its folder, what became of its repository, and what to
/// say of it in the game's OUTPUT (`begin_repository`).
#[derive(Debug)]
pub struct Begun {
    pub dir: PathBuf,
    #[allow(dead_code)]
    pub git: Git,
    pub said: Option<String>,
}

/// Makes the folder `dir` a git repository: `.gitignore` for what BUILD and
/// the pictures write, `git init`, everything added, a first commit saying
/// `message` under the user's own identity (`env`: environment variables
/// to give the git programs besides, for a test). Where git knows no name
/// (a fresh install), this repository alone gets the login name and an
/// address that is no one's, and the sentence saying so comes back, for
/// OUTPUT. Never fails: what did not work is said in what it returns.
pub fn begin_repository(dir: &Path, message: &str, env: &[(&str, &str)]) -> (Git, Option<String>) {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .envs(env.iter().copied())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if !git(&["init", "-q"]) {
        return (Git::Without, None);
    }
    // Written even if the rest fails: the folder is the user's to commit.
    let _ = std::fs::write(dir.join(".gitignore"), "builds/\nshots/\n");
    // No name or address git would sign with: this repository's own.
    let mut said = None;
    if !git(&["var", "GIT_AUTHOR_IDENT"]) || !git(&["var", "GIT_COMMITTER_IDENT"]) {
        let name = login_name();
        let email = format!("{name}@voxcade.invalid");
        if git(&["config", "user.name", &name]) && git(&["config", "user.email", &email]) {
            said = Some(format!(
                "Git knew no name for you, so this game's commits are signed \"{name} <{email}>\"; to sign them with yours, type git config user.name \"Your Name\" and git config user.email \"you@example.com\" in the console."
            ));
        }
    }
    let git_did = if git(&["add", "-A"]) && git(&["commit", "-q", "-m", message]) { Git::Committed } else { Git::Started };
    (git_did, said)
}

/// The name the system's user logs in with, as git may take it (letters,
/// digits, `.`, `_` and `-`), else `player`.
fn login_name() -> String {
    let name = ["USER", "USERNAME", "LOGNAME"].iter().find_map(|v| std::env::var(v).ok().filter(|n| !n.trim().is_empty())).unwrap_or_default();
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
    if name.is_empty() { "player".into() } else { name }
}

/// Begins the game called `name` from `template` in a new folder in
/// `projects`, with the agent's notes for the game (`notes`: its file's
/// name comes from the agent) and as a git repository; the folder and what
/// git did.
pub fn create(template: &Template, projects: &Path, name: &str, notes: Option<Agent>) -> Result<Begun> {
    let name = name.trim();
    if name.is_empty() {
        bail!("the game needs a name");
    }
    let dir = folder_for(projects, name);
    if dir == projects {
        bail!("a name with letters or digits, please");
    }
    if dir.exists() {
        bail!("{} is there already", dir.display());
    }
    for (file, bytes) in template.files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().expect("in the folder")).with_context(|| format!("making {}", dir.display()))?;
        // The title the template has, the game's name in its place; the
        // Voxcade it is for this one (`upgrade::VERSION_LINE`).
        let bytes = if *file == "conf.lua" {
            let text = String::from_utf8_lossy(bytes).replace("\"My Game\"", &format!("{name:?}")).replace("\"MY GAME\"", &format!("{:?}", name.to_uppercase()));
            crate::upgrade::with_version(&text, crate::upgrade::engine()).unwrap_or(text).into_bytes()
        } else {
            bytes.to_vec()
        };
        std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    if let Some(agent) = notes {
        let text = NOTES.replace("{title}", name).replace("{template}", &template.name.to_lowercase());
        let path = dir.join(agent.notes_file());
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    }
    let (git, said) = begin_repository(&dir, &format!("A new game from the {} template", template.name.to_lowercase()), &[]);
    Ok(Begun { dir, git, said })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every template begins a game that loads under its name and plays
    /// without trouble; a name taken, or none, is refused.
    #[test]
    fn every_template_begins_a_game_that_plays() {
        // The templates as they lie here need no upgrade (a step newer than
        // their line: `voxcade upgrade templates/NAME`).
        for folder in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates")).unwrap().flatten() {
            assert!(matches!(crate::upgrade::standing(&folder.path()).unwrap(), crate::upgrade::Standing::Current), "{}", folder.path().display());
        }
        let projects = crate::scratch::Scratch::new("templates");
        let _ = std::fs::remove_dir_all(&projects);
        for (i, template) in TEMPLATES.iter().enumerate() {
            let name = format!("Test Game {i}");
            let dir = create(template, &projects, &name, Some(Agent::Claude)).unwrap().dir;
            assert_eq!(dir, projects.join(format!("test-game-{i}")));
            // It is for this Voxcade, and opens.
            assert_eq!(crate::upgrade::stated(&dir).unwrap().as_deref(), Some(crate::upgrade::engine()));
            crate::upgrade::opens(&dir).unwrap();
            let mut game = crate::session::Session::<crate::Voxcade>::load(&dir).unwrap();
            assert_eq!(game.cfg.title, name, "{}", template.name);
            for _ in 0..120 {
                game.step(&crate::input::Input { right: true, ..Default::default() });
            }
            assert!(game.trouble().is_none(), "{}: {:?}", template.name, game.trouble());
            assert!(create(template, &projects, &name, None).is_err(), "taken");
        }
        assert!(create(&TEMPLATES[0], &projects, "  ", None).is_err(), "no name");
        assert_eq!(TEMPLATES[0].name, FIRST_GAME, "NEW opens on the first game");
    }

    /// The tick in NEW puts the game's notes for the agent in, named for the
    /// agent, with the game's name and the template's in them; without it
    /// there is no such file. The notes are no part of the game: the
    /// fingerprint stays and a change to them reloads nothing.
    #[test]
    fn the_notes_come_with_the_tick_and_are_no_part_of_the_game() {
        let projects = crate::scratch::Scratch::new("notes");
        let _ = std::fs::remove_dir_all(&projects);
        let jump = TEMPLATES.iter().find(|t| t.name == "JUMP & RUN").unwrap();
        let with = create(jump, &projects, "Lava Run", Some(Agent::Claude)).unwrap().dir;
        let without = create(jump, &projects, "Dry Run", None).unwrap().dir;
        let notes = std::fs::read_to_string(with.join("CLAUDE.md")).unwrap();
        assert!(notes.starts_with("# Lava Run\n") && notes.contains("the jump & run template"), "{notes}");
        assert!(!notes.contains("{title}") && !notes.contains("{template}"));
        assert!(!without.join("CLAUDE.md").exists());
        // Both are the same game but for the title: the notes change nothing.
        let mut a = crate::session::Session::<crate::Voxcade>::load(&with).unwrap();
        let mut b = crate::session::Session::<crate::Voxcade>::load(&without).unwrap();
        assert_eq!(a.fingerprint().unwrap(), b.fingerprint().unwrap());
        let before = a.fingerprint().unwrap();
        std::fs::write(with.join("CLAUDE.md"), "# changed\n").unwrap();
        assert!(matches!(a.reload(&with.join("CLAUDE.md")).unwrap(), crate::session::Reloaded::Nothing));
        assert_eq!(crate::session::Session::<crate::Voxcade>::load(&with).unwrap().fingerprint().unwrap(), before);
        for _ in 0..30 {
            b.step(&crate::input::Input::default());
        }
        assert!(b.trouble().is_none());
    }

    /// A new game is a git repository when git is there: one commit with
    /// the notes in it (given an identity), `.gitignore` written; and
    /// whatever git does, making the game does not fail.
    #[test]
    fn a_new_game_is_a_git_repository() {
        let git = |dir: &Path, args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).output();
        let projects = crate::scratch::Scratch::new("git");
        let _ = std::fs::remove_dir_all(&projects);
        let begun = create(&TEMPLATES[0], &projects, "Git Game", Some(Agent::Claude)).unwrap();
        if git(&begun.dir, &["--version"]).is_err() {
            assert_eq!(begun.git, Git::Without);
            return;
        }
        assert_ne!(begun.git, Git::Without);
        assert_eq!(std::fs::read_to_string(begun.dir.join(".gitignore")).unwrap(), "builds/\nshots/\n");
        // With an identity of the test's own the commit is sure to be made.
        let who = [("GIT_AUTHOR_NAME", "T"), ("GIT_AUTHOR_EMAIL", "t@example.com"), ("GIT_COMMITTER_NAME", "T"), ("GIT_COMMITTER_EMAIL", "t@example.com")];
        let dir = projects.join("again");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.lua"), "").unwrap();
        assert_eq!(begin_repository(&dir, "A new game from the test template", &who), (Git::Committed, None));
        let log = String::from_utf8(git(&dir, &["log", "--format=%s"]).unwrap().stdout).unwrap();
        assert_eq!(log.trim(), "A new game from the test template");
        let files = String::from_utf8(git(&dir, &["ls-files"]).unwrap().stdout).unwrap();
        assert_eq!(files.lines().collect::<Vec<_>>(), [".gitignore", "main.lua"]);
    }

    /// Where git knows no name (a HOME without a git config, as on a fresh
    /// install) the first commit is still made: this repository alone is
    /// given the login name and an address that is no one's, and the
    /// sentence for OUTPUT says so and how to give one's own.
    #[test]
    fn a_new_game_is_committed_where_git_knows_no_name() {
        let git = |dir: &Path, args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).output();
        let home = crate::scratch::Scratch::new("git-nobody");
        let dir = home.join("game");
        std::fs::create_dir_all(&dir).unwrap();
        if git(&dir, &["--version"]).is_err() {
            return;
        }
        std::fs::write(dir.join("main.lua"), "").unwrap();
        // No config but the repository's, and no guessing from the system.
        let home_text = home.to_string_lossy().to_string();
        let nobody = [("HOME", home_text.as_str()), ("XDG_CONFIG_HOME", home_text.as_str()), ("GIT_CONFIG_NOSYSTEM", "1"), ("EMAIL", ""), ("GIT_CONFIG_COUNT", "1"), ("GIT_CONFIG_KEY_0", "user.useConfigOnly"), ("GIT_CONFIG_VALUE_0", "true")];
        let (made, said) = begin_repository(&dir, "A new game", &nobody);
        assert_eq!(made, Git::Committed);
        let name = login_name();
        let said = said.expect("said");
        assert!(said.contains(&format!("\"{name} <{name}@voxcade.invalid>\"")) && said.contains("git config user.name \"Your Name\""), "{said}");
        let config = std::fs::read_to_string(dir.join(".git/config")).unwrap();
        assert!(config.contains(&format!("name = {name}")) && config.contains(&format!("email = {name}@voxcade.invalid")), "{config}");
        assert!(!home.join(".gitconfig").exists() && !home.join("git").exists(), "nothing written outside the repository");
        let log = String::from_utf8(git(&dir, &["log", "--format=%an <%ae> %s"]).unwrap().stdout).unwrap();
        assert_eq!(log.trim(), format!("{name} <{name}@voxcade.invalid> A new game"));
    }

    /// NEW's label of a template's size counts the lines of its Lua as
    /// built in (the scenarios left out), in thousands with a comma.
    #[test]
    fn a_templates_size_is_its_lines_of_lua() {
        let first = &TEMPLATES[0];
        let lines = ["conf.lua", "main.lua"].iter().map(|f| std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/first").join(f)).unwrap().lines().count()).sum::<usize>();
        assert_eq!(first.lua_lines(), lines);
        assert_eq!(first.size_label(), format!("{lines} LINES OF LUA"));
        let rpg = TEMPLATES.iter().find(|t| t.name == "ACTION RPG").unwrap();
        assert!(rpg.lua_lines() > 1000 && rpg.size_label().contains(','), "{}", rpg.size_label());
        assert!(first.lua_lines() < 200, "the first game stays small enough to read: {}", first.lua_lines());
    }

    /// The templates built in are the ones in the repository, every file.
    #[test]
    fn the_templates_built_in_are_the_repositorys() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        for (folder, template) in ["first", "empty", "platformer", "shooter", "rpg"].iter().zip(&TEMPLATES) {
            let mut on_disk = Vec::new();
            fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                    // The templates' test runs (`replays/tests/`) are the
                    // repository's: a new game does not carry them, as BUILD
                    // leaves them out too.
                    if name == "replays/tests" {
                        continue;
                    }
                    if entry.path().is_dir() {
                        walk(&entry.path(), &format!("{name}/"), out);
                    } else {
                        out.push(name);
                    }
                }
            }
            walk(&root.join(folder), "", &mut on_disk);
            on_disk.sort();
            let built: Vec<String> = template.files.iter().map(|(f, _)| f.to_string()).collect();
            assert_eq!(built, on_disk, "templates/{folder}");
        }
    }
}
