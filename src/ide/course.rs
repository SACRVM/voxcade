//! YOUR FIRST GAME: HELP's course, six lessons on the game the template
//! FIRST GAME begins (`templates/first`). Each lesson says what one will
//! have at its end, its steps in order, and what each new idea means. The
//! words are here alone, plain English for someone who has never
//! programmed; HELP draws them (`help::ui`), `help::lookup` gives them as
//! text (MCP's `help`, the website). A step that changes a file says the
//! change exactly, and the test at the end makes every change in order on
//! the template as built in, so the course never drifts from the program.

/// A lesson: its title, what one has at its end, its steps, what its new
/// ideas mean, and the line it ends with (the next lesson, or where to go
/// on).
pub struct Lesson {
    pub title: &'static str,
    pub goal: &'static str,
    pub steps: &'static [Step],
    /// A new idea's word, and what it means in a sentence or two.
    pub ideas: &'static [(&'static str, &'static str)],
    pub next: &'static str,
}

/// A step: what to do, in words, and the change it makes to the game's
/// files where it makes one.
pub struct Step {
    pub text: &'static str,
    pub change: Change,
}

/// What a step changes in the game's files. HELP shows `Edit` and `Above`
/// (the text to find and the text to put); the others are done with the
/// IDE's controls, which the step's words name, and are here for the test
/// to do alike (so only it reads their fields).
#[cfg_attr(not(test), allow(dead_code))]
pub enum Change {
    None,
    /// In `file`, the text `find` becomes `put`.
    Edit { file: &'static str, find: &'static str, put: &'static str },
    /// In `file`, the lines `put` go above the line `line`.
    Above { file: &'static str, line: &'static str, put: &'static str },
    /// The file `to` gets the text of `from` (TEXT, select all, copy, paste).
    Copy { from: &'static str, to: &'static str },
    /// A level made by the plus at LEVELS (`levels/NAME.toml`).
    NewLevel(&'static str),
    /// Things set down in a level with THINGS and ADD: a kind, where (the
    /// person clicks where they like; these places are the test's).
    Things { level: &'static str, things: &'static [(&'static str, [i32; 3])] },
    /// Blocks set into a level's cells with BLOCKS and ADD.
    Blocks { level: &'static str, block: &'static str, cells: &'static [[i32; 3]] },
}

/// The course's heading in HELP's list.
pub const COURSE: &str = "YOUR FIRST GAME";

pub const LESSONS: &[Lesson] = &[
    Lesson {
        title: "1 MAKE IT AND PLAY IT",
        goal: "At the end of this lesson you have a game of your own: one room with a hero, four gems, a slime, spikes and a door. You will have played it and changed it once.",
        steps: &[
            Step { text: "Start Voxcade. In the launcher press NEW GAME, or in the IDE press NEW at the top. A form opens.", change: Change::None },
            Step { text: "Under NAME type a name for your game. Under TEMPLATE, FIRST GAME is already chosen. Press CREATE. The IDE opens on your game: its files on the left, main.lua in the middle.", change: Change::None },
            Step { text: "Press HELP at the top: this course is its first page. HELP and your files take turns in the middle, so opening a file or playing hides it. HELP brings it back at the same lesson.", change: Change::None },
            Step { text: "Press PLAY at the top. The game starts in the middle: a hero in a room with four gems, a slime, spikes and a door.", change: Change::None },
            Step { text: "Press F1 to see the keys, and F1 again to go back. The arrow keys walk and climb the ladder, Space jumps. Take every gem and the door opens. Walk into it to win.", change: Change::None },
            Step { text: "Press Escape. The game waits, and main.lua shows again. At the top are now STOP, AGAIN and BACK TO THE GAME. Every change you save comes into the waiting game at once, and where it changes how the game begins, the game begins anew by itself. BACK TO THE GAME goes on where you left it, AGAIN begins it anew from the start, and STOP ends it, so that PLAY is back.", change: Change::None },
            Step {
                text: "Near the top of main.lua, find the line below. Change the 3 to a 5.",
                change: Change::Edit { file: "main.lua", find: "local HEARTS = 3", put: "local HEARTS = 5" },
            },
            Step { text: "Above the text it says NOT SAVED YET, and a second later SAVED: the IDE saves your work by itself.", change: Change::None },
            Step { text: "Press AGAIN. The game begins anew, and the hero has five hearts.", change: Change::None },
        ],
        ideas: &[
            ("A file", "Your game is a folder of files. conf.lua holds its settings, main.lua its rules, the .vvx files its models, and the folder levels its rooms."),
            ("Lua", "main.lua is written in Lua, a language for writing games. A line that begins with -- is a comment: words for people, which the game skips."),
            ("A variable", "HEARTS is a variable: a name that stands for a value, here a number. local means it belongs to this file. Wherever main.lua needs the number of hearts it says HEARTS, so one change here changes them all."),
        ],
        next: "Next, lesson 2 changes the room.",
    },
    Lesson {
        title: "2 CHANGE THE LEVEL",
        goal: "At the end of this lesson the room has one more gem and one more block, set down with the level editor.",
        steps: &[
            Step { text: "On the left, under LEVELS, click 01_room. It shows in the middle as a picture. Press EDIT above it. The level editor opens in a window of its own.", change: Change::None },
            Step { text: "Press THINGS at the top. On the left, under KINDS, are the kinds of things your game knows: door, gem, hero and slime. Click gem. On the right, under TOOL, press ADD.", change: Change::None },
            Step {
                text: "Click on the back wall where the new gem should float, somewhere the hero can reach. A gem appears there.",
                change: Change::Things { level: "01_room", things: &[("gem", [65, 5, 40])] },
            },
            Step {
                text: "Press BLOCKS at the top. Click stone on the left, then ADD under TOOL. Click on the top of the floor just left of the spikes: a stone block appears there. It is a step: the hero can jump onto it, and from it over the spikes. Every click sets one more; UNDO at the top takes the last one back.",
                change: Change::Blocks { level: "01_room", block: "stone", cells: &[[7, 0, 1]] },
            },
            Step { text: "Close the editor's window. It has saved every step already.", change: Change::None },
            Step { text: "Press PLAY, or AGAIN if the game still waits. The new gem and the new block are in the room. The door now opens only after five gems.", change: Change::None },
        ],
        ideas: &[
            ("A voxel", "A voxel is a small cube, a pixel in 3D. Everything in Voxcade is made of them."),
            ("A level", "A level is one room of your game, a file in the folder levels. This one is built of blocks, each 10 by 10 by 10 voxels."),
            ("A kind", "A kind of thing is a sort of thing your game knows, such as gem or slime. conf.lua says what each kind looks like and does; the level editor sets things of these kinds down."),
        ],
        next: "Next, lesson 3 gives the hero new colors.",
    },
    Lesson {
        title: "3 CHANGE THE HERO",
        goal: "At the end of this lesson your hero wears a color of your choice, in every picture of it.",
        steps: &[
            Step { text: "On the left, under MODELS, click hero.vvx, then EDIT above it. The voxel editor opens in a window of its own.", change: Change::None },
            Step { text: "On the left are the hero's 14 frames. A frame is one picture of the hero: standing, running, jumping, climbing. The game shows them one after another, and the hero seems to move.", change: Change::None },
            Step { text: "On the right, under COLOR, are the hero's colors, numbered. 7 is the teal of the hair.", change: Change::None },
            Step { text: "Click the long swatch beside HELD. A color picker opens: choose the new color, then click anywhere outside the picker. The new color is held now.", change: Change::None },
            Step { text: "Right-click swatch 7 under COLOR and choose REPLACE WITH HELD. Every voxel of that color takes the new one, in all 14 frames at once.", change: Change::None },
            Step { text: "Close the editor's window and press PLAY, or AGAIN if the game still waits. The hero wears the new color while it runs, jumps and climbs.", change: Change::None },
        ],
        ideas: &[
            ("A model", "A model is a file of voxels, such as hero.vvx. It keeps each of its colors once, and every voxel names one of them: that is why one color changes everywhere at once."),
            ("A frame", "A frame is one picture of a model. conf.lua says which frames the hero shows when it stands, runs, jumps or climbs."),
        ],
        next: "Next, lesson 4 changes the rules in main.lua.",
    },
    Lesson {
        title: "4 CHANGE A RULE",
        goal: "At the end of this lesson every gem counts five, and the hero bounces twice as high off a slime. You will know what a function and an if are.",
        steps: &[
            Step { text: "On the left, under LOGIC, click main.lua. Find the line function on_touch(a, b, where) and read on down to the end that closes it. Each rule there has a comment above it that says what it does.", change: Change::None },
            Step {
                text: "In on_touch, under the comment about a gem, find the line below. Change the 1 to a 5.",
                change: Change::Edit { file: "main.lua", find: "level.state.gems = level.state.gems + 1", put: "level.state.gems = level.state.gems + 5" },
            },
            Step { text: "Press PLAY, or AGAIN if the game still waits, and take a gem. GEMS at the top right goes up by 5. Press Escape to come back to main.lua.", change: Change::None },
            Step {
                text: "A little further down, under the comment about a slime, find the line below. Add * 2 after BOUNCE: * means times.",
                change: Change::Edit { file: "main.lua", find: "player:bounce(BOUNCE)", put: "player:bounce(BOUNCE * 2)" },
            },
            Step { text: "Press AGAIN and land on the slime from above. The hero flies twice as high as before.", change: Change::None },
        ],
        ideas: &[
            ("A function", "A function is a group of lines with a name. function on_touch(a, b, where) begins one, and the end under it closes it. a, b and where are the values it is given each time."),
            ("on_touch", "on_touch is a function the engine calls for you every time two things begin to touch. a and b are the two things; when the hero is one of them, a is the hero. where says the side of b that a met: \"top\" when the hero came down on it."),
            ("if", "if ... then ... end runs the lines between then and end only when what stands between if and then is true. b.kind == \"gem\" asks whether b is a gem: == compares, = sets."),
            ("A state", "level.state.gems = level.state.gems + 1 takes the gems counted so far, adds 1 and keeps the result. level.state keeps what changes while a room is played, and begins anew with every room. player.state keeps the hero's: player.state.hp is its hearts."),
            ("A tick", "The game moves in small steps, 60 a second. Each step is a tick, and the engine calls on_tick at every one: that is where the door opens once no gem is left."),
        ],
        next: "Next, lesson 5 adds a kind of thing of your own.",
    },
    Lesson {
        title: "5 A THING OF YOUR OWN",
        goal: "At the end of this lesson the room has a green heart that gives the hero back a heart it lost. It is a kind of thing you made yourself.",
        steps: &[
            Step { text: "Under MODELS click gem.vvx, then TEXT above it. The model shows as text: its colors, then its voxels layer by layer. Click into the text, press Ctrl+A to select all of it and Ctrl+C to copy it.", change: Change::None },
            Step { text: "Press the + at the right of the MODELS heading, type heart and press Enter. A new model, heart.vvx, opens: a small cube. HELP at the top brings this page back.", change: Change::None },
            Step {
                text: "Press TEXT above heart.vvx, click into the text, press Ctrl+A, then Ctrl+V. The gem's text takes the place of the cube's.",
                change: Change::Copy { from: "gem.vvx", to: "heart.vvx" },
            },
            Step {
                text: "In that text, find the line of its color below. Change #f02850 to #40d870. A color is written as # and six letters or digits: two for red, two for green, two for blue. PICTURE above shows a green gem: it keeps the gem's shape, which the voxel editor of lesson 3 can make a heart.",
                change: Change::Edit {
                    file: "heart.vvx",
                    find: "a = { color = \"#f02850\", glass = 0.25, rough = 0.3 }",
                    put: "a = { color = \"#40d870\", glass = 0.25, rough = 0.3 }",
                },
            },
            Step {
                text: "Press HELP at the top to come back here. Press COPY beside PUT ABOVE IT below. Open conf.lua, under LOGIC, and find in it the line shown under THE LINE. Click on that line. Press Home: the cursor goes to its very start. Press Ctrl+V: the new lines go in above it.",
                change: Change::Above {
                    file: "conf.lua",
                    line: "-- The door: it stands on the floor, shut or open.",
                    put: "  -- A heart: it floats where it is put, as a gem does.\n  c.things.heart = { behavior = \"pickup\", model = \"heart.vvx\", width = 6, height = 7 }\n\n",
                },
            },
            Step {
                text: "Press HELP at the top to come back here. Press COPY beside PUT ABOVE IT below. Open main.lua and find in on_touch the line shown under THE LINE. Click on that line. Press Home, then Ctrl+V: the new lines go in above it.",
                change: Change::Above {
                    file: "main.lua",
                    line: "-- The open door: the hero goes through it.",
                    put: "  -- A heart: one more heart, if one is missing, and it goes.\n  if b.kind == \"heart\" and player.state.hp < HEARTS then\n    player.state.hp = player.state.hp + 1\n    b:remove()\n  end\n\n",
                },
            },
            Step {
                text: "Open 01_room in the level editor (under LEVELS, then EDIT). Press THINGS: heart is under KINDS now. Click it and press ADD. Click on the back wall just right of the spikes, a little above the floor: the heart floats there.",
                change: Change::Things { level: "01_room", things: &[("heart", [107, 5, 14])] },
            },
            Step { text: "Close the window and press PLAY, or AGAIN if the game still waits. Walk into the spikes once: a heart goes. Take the green heart: it comes back.", change: Change::None },
        ],
        ideas: &[
            ("A kit", "A kit is a set of ready-made rules. c.kit = \"platformer\" in conf.lua gives your game the jump & run kit: it runs and jumps the hero with the keys and moves the other things."),
            ("A behavior", "behavior says which of the kit's rules a kind follows by itself: \"hero\" runs and jumps with the keys, \"walker\" walks to and fro, \"prop\" stands still. A kind without one does nothing on its own."),
            ("pickup", "behavior = \"pickup\" makes a thing stay where it is put, in the air too: it does not fall, walk or hurt. What taking it does is up to on_touch, as for the gems."),
            ("c.things.heart", "c.things.heart = { ... } makes the kind heart. model is the file it looks like, width and height the size of its body in voxels."),
            ("and, <", "and joins two questions: both must be true. < asks whether the left is smaller: player.state.hp < HEARTS is true while a heart is missing."),
        ],
        next: "Next, lesson 6 adds a second room.",
    },
    Lesson {
        title: "6 A SECOND ROOM",
        goal: "At the end of this lesson the door of the first room leads into a second one, and the door of the second wins the game.",
        steps: &[
            Step {
                text: "Press the + at the right of the LEVELS heading, type 02_hall and press Enter. The level editor opens on the new level: as big as 01_room, built of the same blocks, with only a floor. Levels are played in the order of their names, so 01_room still comes first.",
                change: Change::NewLevel("02_hall"),
            },
            Step {
                text: "Press BLOCKS, click stone, press ADD, and click on the floor at both ends to stack a wall of stone there, a few blocks high. Without walls the hero could fall off the edge.",
                change: Change::Blocks { level: "02_hall", block: "stone", cells: &[[0, 0, 1], [0, 0, 2], [0, 0, 3], [19, 0, 1], [19, 0, 2], [19, 0, 3]] },
            },
            Step {
                text: "Press THINGS. Click hero, press ADD and click on the top of the floor near the left wall: the hero begins this room there. Click gem and set down two gems on the floor the same way, then a door on the floor near the right wall. Close the window.",
                change: Change::Things { level: "02_hall", things: &[("hero", [17, 5, 10]), ("gem", [72, 5, 10]), ("gem", [131, 5, 10]), ("door", [180, 5, 10])] },
            },
            Step {
                text: "Press COPY beside CHANGE IT TO below. Open main.lua. At the end of on_touch, in the rule for the open door, find the line world:win(). Click at the end of that line. Hold Shift and press Home: the line is selected. Press Ctrl+V: the new lines take its place.",
                change: Change::Edit {
                    file: "main.lua",
                    find: "    world:win()",
                    put: "    -- From the first room on to the second; from there the game is won.\n    if level.name == \"01_room\" then\n      world:go_to(\"02_hall\")\n    else\n      world:win()\n    end",
                },
            },
            Step { text: "Press PLAY, or AGAIN if the game still waits. Take the gems and go through the door: the second room begins, with full hearts. Take its gems and go through its door to win.", change: Change::None },
        ],
        ideas: &[
            ("world:go_to", "world:go_to(\"02_hall\") ends this room and begins the level of that name. world:win() ends the game, won."),
            ("level.name", "level.name is the name of the room being played: its file's name without .toml."),
            ("else", "if ... then ... else ... end runs the lines after then when the question is true, and the lines after else when it is not."),
            ("on_level_start", "on_level_start runs each time a room begins. In main.lua it gives the hero full hearts and counts the gems from 0 again."),
        ],
        next: "Where to go next: the recipes in HELP, below the course, are small games to copy, each about one thing, such as sounds, a menu or two players. In the launcher, EDIT on one of the games that come with Voxcade shows how it is made. BUILD at the top packs your game and Voxcade into one zip file, in the folder builds of your game, to give to a friend. QUESTIONS? at the top of HELP's list opens the place to ask.",
    },
];

/// A lesson whole as text: its title, what one will have, the steps
/// numbered with the text each finds and puts, what the new ideas mean,
/// and its last line (for `help::lookup`, and the website).
pub fn text(lesson: &Lesson) -> String {
    let mut out = format!("{}\n\n{}\n", lesson.title, lesson.goal);
    for (i, step) in lesson.steps.iter().enumerate() {
        out += &format!("\n{}. {}\n", i + 1, step.text);
        for (label, text) in shown(&step.change) {
            out += &format!("== {label}\n{}\n", text.trim_end_matches('\n'));
        }
    }
    out += "\nWHAT THIS MEANS\n";
    for (word, means) in lesson.ideas {
        out += &format!("{word}: {means}\n");
    }
    out + &format!("\n{}\n", lesson.next)
}

/// What a step shows of its change: each block's label and its text.
pub fn shown(change: &Change) -> Vec<(&'static str, &'static str)> {
    match change {
        Change::Edit { find, put, .. } => vec![("FIND", find), ("CHANGE IT TO", put)],
        Change::Above { line, put, .. } => vec![("THE LINE", line), ("PUT ABOVE IT", put)],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use std::path::{Path, PathBuf};

    /// Makes `change` in the game in `dir` as the step's words have the
    /// person make it; a text to find that is not there is the course
    /// drifting from the template.
    fn make(dir: &Path, change: &Change, lesson: &str) {
        let level_path = |level: &str| dir.join("levels").join(format!("{level}.toml"));
        match change {
            Change::None => {}
            Change::Edit { file, find, put } | Change::Above { file, line: find, put } => {
                let path = dir.join(file);
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{lesson}: {file}: {e}"));
                assert_eq!(text.matches(find).count(), 1, "{lesson}: {file} holds \"{find}\" once");
                let now = match change {
                    Change::Edit { .. } => text.replacen(find, put, 1),
                    _ => {
                        // Above the line: at its start, its indent kept.
                        let at = text.find(find).unwrap();
                        let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
                        assert!(text[start..at].trim().is_empty(), "{lesson}: \"{find}\" begins its line in {file}");
                        format!("{}{put}{}", &text[..start], &text[start..])
                    }
                };
                std::fs::write(&path, now).unwrap();
            }
            Change::Copy { from, to } => {
                std::fs::copy(dir.join(from), dir.join(to)).unwrap_or_else(|e| panic!("{lesson}: {from}: {e}"));
            }
            Change::NewLevel(name) => {
                let cfg = crate::session::config::<crate::Voxcade>(dir).unwrap();
                assert!(!level_path(name).exists(), "{lesson}: {name} is new");
                std::fs::write(level_path(name), crate::ide::shell::level_of_blocks(dir, &cfg, None)).unwrap();
            }
            Change::Things { level, things } => {
                let path = level_path(level);
                let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{lesson}: {level}: {e}"));
                let (was, legend) = crate::grid::text::read(&src).unwrap();
                let mut now = was.clone();
                let cfg = crate::session::config::<crate::Voxcade>(dir).unwrap();
                for (kind, at) in *things {
                    assert!(cfg.things.contains_key(*kind), "{lesson}: the kind {kind} is in conf.lua");
                    now.things.push(crate::grid::Thing::new(*kind, *at));
                }
                std::fs::write(&path, crate::grid::text::rewrite(&src, &was, &now, &legend)).unwrap();
            }
            Change::Blocks { level, block, cells } => {
                let path = level_path(level);
                let src = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{lesson}: {level}: {e}"));
                let (was, legend) = crate::grid::text::read(&src).unwrap();
                let mut now = was.clone();
                let number = was.blocks.iter().position(|b| b.name == *block).unwrap_or_else(|| panic!("{lesson}: {level} has the block {block}")) + 1;
                for c in *cells {
                    let i = now.index(glam::IVec3::from_array(*c)).unwrap_or_else(|| panic!("{lesson}: {c:?} lies in {level}"));
                    assert_eq!(now.cells[i].block, 0, "{lesson}: {c:?} in {level} is empty");
                    now.cells[i] = crate::grid::Cell { block: number as u16, ..Default::default() };
                }
                std::fs::write(&path, crate::grid::text::rewrite(&src, &was, &now, &legend)).unwrap();
            }
        }
    }

    /// Plays the game in `dir` for `ticks` with `lines` of Lua run first,
    /// walking right now and then (`left`: left); it must load and play
    /// without a mistake. The session, to look at.
    fn plays(dir: &Path, lines: &[&str], ticks: usize, lesson: &str, left: bool) -> crate::session::Session<crate::Voxcade> {
        let mut game = crate::session::Session::<crate::Voxcade>::load(dir).unwrap_or_else(|e| panic!("{lesson}: {e:#}"));
        game.step(&crate::input::Input::default());
        for line in lines {
            game.eval(line).unwrap_or_else(|e| panic!("{lesson}: {line}: {e:#}"));
        }
        for tick in 0..ticks {
            let on = tick % 120 < 80;
            game.step(&crate::input::Input { right: on && !left, left: on && left, ..Default::default() });
            let _ = game.compose(0.0, 16.0 / 9.0, crate::session::Scene::Play, None);
        }
        assert!(game.trouble().is_none(), "{lesson}: {:?}", game.trouble());
        game
    }

    /// Every string the IDE and the editors write in a quoted literal, in
    /// capitals: the labels of their controls and headings.
    fn labels() -> std::collections::HashSet<String> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else if e.path().extension().is_some_and(|x| x == "rs") {
                    out.push(e.path());
                }
            }
        }
        let mut files = Vec::new();
        for part in ["src/ide", "src/editor", "src/gui"] {
            walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join(part), &mut files);
        }
        let mut found = std::collections::HashSet::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for (i, piece) in text.split('"').enumerate() {
                if i % 2 == 1 && piece.len() < 40 {
                    found.insert(piece.to_uppercase());
                }
            }
        }
        found
    }

    /// The words in capitals a lesson's step names: runs of words of two
    /// capitals or more (and signs: `QUESTIONS?`, `+ ADD`), each run a
    /// control's label.
    fn named_controls(text: &str) -> Vec<String> {
        let mut runs = Vec::new();
        let mut run: Vec<&str> = Vec::new();
        for word in text.split(' ') {
            let bare = word.trim_end_matches([',', '.', ':', ';', ')']).trim_start_matches('(');
            let capital = bare.chars().filter(|c| c.is_alphabetic()).count() >= 2 && bare.chars().all(|c| c.is_ascii_uppercase() || c == '?' || c == '\'');
            if capital {
                run.push(bare);
            }
            if !capital || bare.len() != word.len() {
                if !run.is_empty() {
                    runs.push(run.join(" "));
                }
                run.clear();
            }
        }
        if !run.is_empty() {
            runs.push(run.join(" "));
        }
        runs
    }

    /// The course played: a game begun from FIRST GAME as built in, each
    /// lesson's changes made in order exactly as the lesson shows them
    /// (a text to find that is not there fails), and after each lesson
    /// the game loads and plays without a mistake; the files, levels and
    /// kinds a lesson names are there by its end, and every control it
    /// names in capitals is a label the IDE or the editors write.
    #[test]
    fn the_course_plays_on_the_first_game_as_its_lessons_say() {
        let projects = crate::scratch::Scratch::new("course");
        let _ = std::fs::remove_dir_all(&projects);
        let first = crate::ide::templates::TEMPLATES.iter().find(|t| t.name == crate::ide::templates::FIRST_GAME).unwrap();
        let dir = crate::ide::templates::create(first, &projects, "Course", None).unwrap().dir;
        let labels = labels();
        // Words in capitals that name no control: a key, and the names
        // main.lua has (HEARTS) and writes on the screen (GEMS).
        let not_controls = ["F1"];
        for lesson in LESSONS {
            let name = lesson.title;
            for step in lesson.steps {
                make(&dir, &step.change, name);
                let code = std::fs::read_to_string(dir.join("main.lua")).unwrap();
                for control in named_controls(step.text) {
                    let ours = not_controls.contains(&control.as_str()) || code.contains(&control);
                    assert!(labels.contains(&control) || ours, "{name}: \"{control}\" is no label of the IDE's or the editors'");
                }
            }
            // What it names is there by its end: files, levels, kinds.
            let all = std::iter::once(lesson.goal).chain(lesson.steps.iter().map(|s| s.text)).chain(lesson.ideas.iter().map(|(_, m)| *m)).collect::<Vec<_>>().join(" ");
            for word in all.split([' ', ',', '(', ')']).map(|w| w.trim_end_matches(['.', ':'])) {
                if (word.ends_with(".lua") || word.ends_with(".vvx")) && !word.starts_with('.') {
                    assert!(dir.join(word).is_file(), "{name}: {word} is a file of the game");
                }
                if word.len() > 3 && word.as_bytes()[..2].iter().all(u8::is_ascii_digit) && word.as_bytes()[2] == b'_' {
                    assert!(dir.join("levels").join(format!("{word}.toml")).is_file(), "{name}: the level {word}");
                }
            }
            let cfg = crate::session::config::<crate::Voxcade>(&dir).unwrap();
            for step in lesson.steps {
                for (_, code) in shown(&step.change) {
                    for kind in code.split("b.kind == \"").skip(1).filter_map(|r| r.split('"').next()) {
                        assert!(cfg.things.contains_key(kind), "{name}: the kind {kind}");
                    }
                }
            }
            plays(&dir, &[], 240, name, false);
        }
        // What the lessons built does what they say: the heart heals, and
        // the first room's door leads into the second, whose door wins.
        let heart = "local h = level:things(\"heart\")[1]; player:place(h.x + 14, h.y, 10)";
        let game = plays(&dir, &["player.state.hp = 2", heart], 12, "the heart", true);
        assert_eq!(game.game.inspect()["player"]["state"]["hp"], 3, "the heart gave a heart back");
        let through = ["for _, g in ipairs(level:things(\"gem\")) do g:remove() end", "local d = level:things(\"door\")[1]; player:place(d.x - 14, d.y, d.z)"];
        let mut game = plays(&dir, &through, 60, "through the door", false);
        assert_eq!(game.game.inspect()["at"]["name"], "02_hall", "the door led on");
        for line in through {
            game.eval(line).unwrap();
        }
        for _ in 0..60 {
            game.step(&crate::input::Input { right: true, ..Default::default() });
        }
        assert_eq!(game.game.outcome(), Some(crate::game::Outcome::Won), "the second room's door wins");
    }

    /// Every lesson says what one will have, has steps, explains its new
    /// ideas and ends with a line; its text shows what each change finds
    /// and puts.
    #[test]
    fn every_lesson_has_its_parts() {
        assert_eq!(LESSONS.len(), 6);
        for (i, lesson) in LESSONS.iter().enumerate() {
            assert!(lesson.title.starts_with(&format!("{} ", i + 1)), "{}", lesson.title);
            assert!(lesson.goal.starts_with("At the end of this lesson") && !lesson.steps.is_empty() && !lesson.ideas.is_empty() && !lesson.next.is_empty(), "{}", lesson.title);
            let said = text(lesson);
            for step in lesson.steps {
                for (_, code) in shown(&step.change) {
                    assert!(said.contains(code.trim_end_matches('\n')), "{}", lesson.title);
                }
            }
            // Plain words: no exclamation marks, no "simply".
            assert!(!said.contains('!') && !said.to_lowercase().contains("simply"), "{}", lesson.title);
        }
    }
}
