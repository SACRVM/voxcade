//! The shell's tests: a frame of egui with the mouse and the keys of a
//! person, on games made in scratch folders.

use super::*;
use crate::ide::console::Start;

/// A frame of the shell without a window.
fn frame(ctx: &egui::Context, shell: &mut Shell) {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() };
    let _ = ctx.run_ui(raw, |ui| shell.ui(ui));
}

/// Another file chosen shows in the main area, a script after a
/// script too (the first is let go of, saved), and focus coming back
/// keeps a script being changed.
#[test]
fn choosing_a_file_shows_it() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-choose");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    let text = |shell: &Shell| match &shell.shown {
        Some(Shown::Code(b)) => Some(b.code.text().to_string()),
        _ => None,
    };
    assert_eq!(text(&shell), std::fs::read_to_string(dir.join("main.lua")).ok(), "main.lua at first");
    shell.open("conf.lua");
    frame(&ctx, &mut shell);
    assert_eq!(text(&shell), std::fs::read_to_string(dir.join("conf.lua")).ok(), "conf.lua chosen");
    if let Some(Shown::Code(b)) = &mut shell.shown {
        b.code.set_text(format!("{}-- not saved yet\n", b.code.text()));
    }
    shell.refresh();
    assert!(text(&shell).is_some_and(|t| t.ends_with("-- not saved yet\n")), "kept when focus comes back");
    // (Not saved: the change goes with the buffer.)
    shell.shown = None;
    shell.open("hero.vvx");
    frame(&ctx, &mut shell);
    assert!(matches!(shell.shown, Some(Shown::Note(_))) && shell.pictures.preview.is_some(), "a model: its picture");
}

/// A path clicked in the console: a file of the game opens at its line,
/// a picture from elsewhere shows as a picture and is not remembered as
/// open, any other file elsewhere opens nothing.
#[test]
fn a_clicked_path_opens_in_the_main_area() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-clicked");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    let elsewhere = crate::scratch::Scratch::new("shell-clicked");
    let png = elsewhere.join("gras.png");
    std::fs::copy("games/pulsar/ground/height.png", &png).unwrap();
    std::fs::write(elsewhere.join("notes.txt"), "x").unwrap();
    shell.open_from_console(&png, None);
    frame(&ctx, &mut shell);
    assert!(matches!(shell.shown, Some(Shown::Image(_))), "the picture from outside");
    assert_eq!(shell.opened(), Some("main.lua"), "the open file is still the game's");
    shell.save().unwrap();
    assert_eq!(Memory::load(&memory).open.as_deref(), Some("main.lua"), "only the game's files are remembered");
    assert!(shell.state(&ctx)["file"]["path"].as_str().is_some_and(|p| p.ends_with("gras.png")), "the agent sees it");
    shell.open_from_console(&elsewhere.join("notes.txt"), None);
    assert!(shell.outside.is_some(), "another file elsewhere changes nothing");
    // A file of the game: its text, at the line.
    let main = Path::new("games/voxkeep/main.lua").canonicalize().unwrap();
    shell.open_from_console(&main, Some(3));
    frame(&ctx, &mut shell);
    assert!(shell.outside.is_none() && matches!(shell.shown, Some(Shown::Code(_))), "main.lua again");
    assert_eq!(shell.opening.goto, None, "the line was gone to");
}

/// A text opens with its cursor where it stood last time; the
/// agent's open leaves the keys where they are, Escape from the game
/// gives them to the text.
#[test]
fn the_cursor_comes_back_and_the_agent_takes_no_keys() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-cursor");
    let memory = scratch.join("memory.toml");
    let mut remembered = Memory { open: Some("main.lua".into()), ..Memory::default() };
    remembered.cursor.insert("main.lua".into(), 42);
    remembered.save(&memory).unwrap();
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    let id = |path: &str| egui::Id::unique(("code", path));
    let cursor = |ctx: &egui::Context, path: &str| egui::TextEdit::load_state(ctx, id(path)).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index.0);
    frame(&ctx, &mut shell);
    assert_eq!(cursor(&ctx, "main.lua"), Some(42), "where it stood");
    assert_eq!(ctx.memory(|m| m.focused()), None, "the keys nowhere yet");
    // A model chosen in the list (no text to take the keys), then the
    // agent's open: the wish for the keys did not wait for it.
    shell.open("hero.vvx");
    shell.back_to_file();
    frame(&ctx, &mut shell);
    shell.go_to("conf.lua", Some(2));
    frame(&ctx, &mut shell);
    assert!(cursor(&ctx, "conf.lua").is_some_and(|c| c > 0), "at the line");
    assert_eq!(ctx.memory(|m| m.focused()), None, "the agent's open takes no keys");
    shell.stage = Some(Stage { shown: true, ..Stage::default() });
    frame(&ctx, &mut shell);
    shell.back_to_file();
    frame(&ctx, &mut shell);
    assert_eq!(ctx.memory(|m| m.focused()), Some(id("conf.lua")), "back from the game: the keys to the text");
    shell.save().unwrap();
    assert!(Memory::load(&memory).cursor.get("conf.lua").is_some_and(|&c| c > 0), "remembered");
}

/// Another game opens at once while nothing runs in the console (the
/// text being changed saved first).
#[test]
fn another_game_opens_at_once_when_nothing_runs() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-leave");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    shell.leave_for(PathBuf::from("games/sokovox"));
    assert!(shell.forms.leaving.is_none(), "nothing to ask");
    assert_eq!(shell.take_asks(), [Ask::Project(Wish::Open(PathBuf::from("games/sokovox")))]);
}

/// What the game says goes into OUTPUT: what stops it once, with its
/// line, what it printed; the agent's `errors` names the last errors.
#[test]
fn the_game_reports_into_the_output() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-output");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let trouble = Some("main.lua:3: attempt to index a nil value\nstack traceback:".to_string());
    shell.game_said(trouble.clone(), vec![(Kind::Print, "hello".into())]);
    shell.game_said(trouble, Vec::new());
    let errors = shell.below.output.errors(5);
    assert_eq!(errors.len(), 1, "once");
    assert_eq!(errors[0].at, Some(("main.lua".into(), 3)));
    assert!(shell.below.output.unseen == 1 && shell.errors().contains("THE GAME STOPPED: main.lua:3"));
}

/// SHOW THE CONSOLE off leaves the console out altogether; on, it is
/// back (unfolded, as it was).
#[test]
fn the_console_can_be_left_out() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-console");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    let drawn = |ctx: &egui::Context| ctx.viewport(|v| v.prev_pass.widgets.contains(egui::Id::unique("terminal")));
    frame(&ctx, &mut shell);
    assert!(!drawn(&ctx), "folded at first");
    shell.unfold_console();
    frame(&ctx, &mut shell);
    assert!(drawn(&ctx), "there once unfolded");
    shell.forms.prefs.console = false;
    frame(&ctx, &mut shell);
    assert!(!drawn(&ctx), "left out");
    shell.forms.prefs.console = true;
    frame(&ctx, &mut shell);
    assert!(drawn(&ctx), "back");
}

/// The line the game stopped at is marked in its file, not in
/// another, and goes with the error.
#[test]
fn the_line_the_game_stopped_at_is_marked() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-stopped");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    shell.stage = Some(Stage { trouble: Some("main.lua:3: boom\nstack traceback:".into()), ..Stage::default() });
    let stopped = |shell: &Shell| match &shell.shown {
        Some(Shown::Code(b)) => b.code.stopped,
        _ => None,
    };
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    assert_eq!(stopped(&shell), Some(3));
    shell.open("conf.lua");
    frame(&ctx, &mut shell);
    assert_eq!(stopped(&shell), None, "not in another file");
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    shell.stage.as_mut().unwrap().trouble = None;
    frame(&ctx, &mut shell);
    assert_eq!(stopped(&shell), None, "mended");
}

/// A song says what it is and plays with PLAY; opening another file
/// or playing the game ends it.
#[test]
fn a_song_plays_until_something_else_is_open() {
    let dir = Path::new("games/voxkeep");
    let scratch = crate::scratch::Scratch::new("shell-song");
    let memory = scratch.join("memory.toml");
    let mut shell = shell_on(dir, &memory);
    let ctx = egui::Context::default();
    let song = "music/under_the_dunes.mml";
    shell.open(song);
    frame(&ctx, &mut shell);
    assert!(shell.facts.as_deref().is_some_and(|f| f.contains("channels")), "{:?}", shell.facts);
    assert!(shell.song(song).is_ok(), "it reads");
    shell.listen();
    assert_eq!(shell.take_asks(), [Ask::Listen(song.into())]);
    shell.open("main.lua");
    assert_eq!(shell.take_asks(), [Ask::Hush], "another file ends it");
    shell.listen();
    assert!(shell.take_asks().is_empty() && shell.sound.listening.is_none(), "a script does not play");
    shell.open(song);
    shell.listen();
    shell.play();
    assert_eq!(shell.take_asks(), [Ask::Listen(song.into()), Ask::Hush, Ask::Play(None)], "the game ends it");
}

/// A bare game folder to try the plus signs on: no model, no song, no
/// scenario.
fn bare_game(name: &str) -> (crate::scratch::Scratch, PathBuf) {
    let dir = crate::scratch::Scratch::new(&format!("shell-{name}"));
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"jump\" }\nend\n").unwrap();
    std::fs::write(dir.join("main.lua"), "function on_tick() end\n").unwrap();
    let memory = dir.join("memory.toml");
    (dir, memory)
}

/// The shell on the game in `dir`, remembering in `memory`, its console
/// running nothing.
fn shell_on(dir: &Path, memory: &Path) -> Shell {
    shell_with(dir, memory, Console::new(dir.to_path_buf(), Start::Nothing, std::sync::Arc::new(|| {})))
}

/// The shell with `console`, as a test has it: no agent's program found
/// (unless the test says where), the pictures on a mid gray (not the
/// person's editor background).
fn shell_with(dir: &Path, memory: &Path, console: Console) -> Shell {
    let mut shell = Shell::new(dir, crate::session::config::<crate::Voxcade>(dir).unwrap(), memory.to_path_buf(), console);
    shell.agent.finder = super::super::claude::Finder::in_dirs(Vec::new());
    shell.pictures.own_background = false;
    shell
}

/// A frame with `events`, a tenth of a second later than the one before (so that
/// folding finishes).
fn frame_with(ctx: &egui::Context, shell: &mut Shell, events: Vec<egui::Event>) {
    let time = ctx.input(|i| i.time) + 0.1;
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(time), events, ..Default::default() };
    let _ = ctx.run_ui(raw, |ui| shell.ui(ui));
}

/// A click of the left button at `at`, with a frame before it (the
/// mouse arrives) and after.
fn click(ctx: &egui::Context, shell: &mut Shell, at: egui::Pos2) {
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame_with(ctx, shell, vec![egui::Event::PointerMoved(at)]);
    frame_with(ctx, shell, vec![button(true)]);
    frame_with(ctx, shell, vec![button(false)]);
    for _ in 0..4 {
        frame_with(ctx, shell, vec![]);
    }
}

fn click_plus(ctx: &egui::Context, shell: &mut Shell, sort: &str) {
    let at = heading(ctx, shell, sort).0.center();
    click(ctx, shell, at);
}

fn key(ctx: &egui::Context, shell: &mut Shell, key: egui::Key) {
    let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    frame_with(ctx, shell, vec![event(true)]);
    frame_with(ctx, shell, vec![event(false)]);
}

/// The plus at a heading and the heading's row, as a frame draws them.
fn heading(ctx: &egui::Context, shell: &mut Shell, sort: &str) -> (egui::Rect, egui::Rect) {
    let all = headings(ctx, shell);
    all.iter().find(|(s, ..)| s.eq_ignore_ascii_case(sort)).map(|(_, p, h)| (*p, *h)).unwrap_or_else(|| panic!("no heading {sort}: {all:?}"))
}

/// The list's headings as a frame draws them: each one's sort (its words
/// before the count), its plus and its row (a row is its words' height
/// and 10 points more, `gui::row`).
fn headings(ctx: &egui::Context, shell: &mut Shell) -> Vec<(String, egui::Rect, egui::Rect)> {
    let drawn = drawn_rects(ctx, shell, egui::vec2(1280.0, 720.0));
    let pluses: Vec<egui::Rect> = drawn.iter().filter(|(t, _)| t == "+").map(|(_, r)| *r).collect();
    let words = drawn.iter().filter_map(|(t, r)| Some((t.strip_suffix(')')?.split_once(" (")?.0, *r)).filter(|(w, r)| r.left() < 250.0 && w.chars().all(|c| c.is_ascii_uppercase())));
    words
        .filter_map(|(sort, r)| {
            let plus = *pluses.iter().find(|p| (p.center().y - r.center().y).abs() < 4.0)?;
            let row = egui::Rect::from_min_max(egui::pos2(r.left() - crate::gui::INSET, r.top() - 5.0), egui::pos2(plus.right(), r.bottom() + 5.0));
            Some((sort.to_string(), plus, row))
        })
        .collect()
}

/// A name typed under a heading, with the plus clicked and Enter hit.
fn type_a_name(ctx: &egui::Context, shell: &mut Shell, sort: &str, name: &str) {
    click_plus(ctx, shell, sort);
    assert!(shell.managing.naming.as_ref().is_some_and(|n| n.sort == sort), "the plus asks for a name under {sort}");
    frame_with(ctx, shell, vec![egui::Event::Text(name.into())]);
    key(ctx, shell, egui::Key::Enter);
}

/// A game without models, sounds, songs or scenarios still has the headings
/// LOGIC, SCENARIOS, LEVELS, MODELS, SOUNDS and MUSIC, each with a plus;
/// BLOCKS and the like only when there are some.
#[test]
fn the_headings_with_a_plus_are_always_there() {
    let (dir, memory) = bare_game("headings");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    // (`headings` finds each by its plus on its row.)
    let sorts: Vec<String> = headings(&ctx, &mut shell).into_iter().map(|(s, ..)| s).collect();
    assert_eq!(sorts, ["LOGIC", "SCENARIOS", "LEVELS", "MODELS", "SOUNDS", "MUSIC"]);
    assert_eq!(shell.files.assets.iter().map(|g| (g.name, g.files.len())).collect::<Vec<_>>(), [("Levels", 0), ("Models", 0), ("Sounds", 0), ("Music", 0)]);
}

/// The plus does not fold its heading and the rest of the row does;
/// a plus on a folded heading unfolds it.
#[test]
fn the_plus_and_the_fold_are_apart() {
    let (dir, memory) = bare_game("fold");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let below = |shell: &mut Shell| heading(&ctx, shell, "Music").1.top();
    let open = below(&mut shell);
    let row = heading(&ctx, &mut shell, "Models").1;
    click(&ctx, &mut shell, egui::pos2(row.left() + 40.0, row.center().y));
    let folded = below(&mut shell);
    assert!(folded < open, "the row folds it: {folded} < {open}");
    click_plus(&ctx, &mut shell, "Models");
    assert!(shell.managing.naming.as_ref().is_some_and(|n| n.sort == "Models"), "the plus asks for a name");
    assert!(below(&mut shell) > folded, "and unfolds the heading to make room for it");
    // On an open heading it folds nothing.
    let before = below(&mut shell);
    click_plus(&ctx, &mut shell, "Models");
    assert!(below(&mut shell) >= before, "an open heading stays open");
}

/// Each plus makes its file under the name typed, it is listed at once and open; a name taken is
/// refused, with the old file left; Escape lets go of the field.
#[test]
fn a_plus_makes_a_file_of_its_sort() {
    let (dir, memory) = bare_game("make");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    for (sort, typed, path) in [("Logic", "Market Stall", "market_stall.lua"), ("Scenarios", "late", "scenarios/late.lua"), ("Models", "Hero", "hero.vvx"), ("Sounds", "Coin Pick", "sounds/coin_pick.toml"), ("Music", "theme.mml", "music/theme.mml"), ("Levels", "Cellar", "levels/cellar.toml")] {
        type_a_name(&ctx, &mut shell, sort, typed);
        assert!(dir.join(path).is_file(), "{path} made");
        assert!(shell.managing.naming.is_none(), "{path}: the field is gone");
        assert!(shell.files.has(path), "{path} listed at once");
        assert_eq!(shell.memory.open.as_deref(), Some(path), "{path} open");
        frame(&ctx, &mut shell);
    }
    assert_eq!(std::fs::read_to_string(dir.join("scenarios/late.lua")).unwrap(), NEW_SCENARIO);
    // A new level is a room of pieces as big as the game's view (no
    // blocks here to ask about), and opens in the level editor.
    let room = crate::grid::GridLevel::read(&dir.join("levels/cellar.toml")).unwrap();
    assert!(!room.has_grid() && room.voxels().x >= 10, "{room:?}");
    assert!(shell.take_edits().contains(&"levels/cellar.toml".to_string()));
    assert!(shell.is_level("levels/cellar.toml"), "a level of pieces is a level in a game of worlds too");
    // The sound reads, says what it is and how to play it.
    let blip = std::fs::read_to_string(dir.join("sounds/coin_pick.toml")).unwrap();
    assert!(blip.starts_with("# coin_pick: ") && blip.contains("level:sound(\"coin_pick\", player)"), "{blip}");
    assert!(matches!(sound::read("sounds/coin_pick.toml", &blip), Ok(SoundDef::Synth(_))));
    let lua = std::fs::read_to_string(dir.join("market_stall.lua")).unwrap();
    assert!(lua.contains("local market_stall = require(\"market_stall\")") && lua.contains("return market_stall"), "{lua}");
    // A name taken is refused, the file stays.
    std::fs::write(dir.join("hero.vvx"), "mine").unwrap();
    type_a_name(&ctx, &mut shell, "Models", "HERO");
    assert_eq!(std::fs::read(dir.join("hero.vvx")).unwrap(), b"mine");
    assert_eq!(shell.managing.naming.as_ref().and_then(|n| n.problem.as_deref()), Some("hero.vvx is already there."));
    frame(&ctx, &mut shell);
    key(&ctx, &mut shell, egui::Key::Escape);
    assert!(shell.managing.naming.is_none(), "Escape cancels");
    // Nothing, or a sign a name cannot have.
    assert_eq!(shell.make_file("Logic", "  "), Err("Type a name first.".into()));
    assert_eq!(shell.make_file("Logic", "a/b"), Err("A name takes letters, digits, _ and - only.".into()));
    assert_eq!(shell.make_file("Logic", "main"), Err("main.lua is already there.".into()));
    assert_eq!(std::fs::read_to_string(dir.join("main.lua")).unwrap(), "function on_tick() end\n");
}

/// The plus at LEVELS in a game of blocks (the jump & run template) asks
/// for a level of blocks and makes one as the start level is: its block
/// size, blocks, view and grid, empty but for a floor of the block its
/// bottom layer has most of (stone and the back wall as many: the solid
/// stone). The run still begins in the template's room.
#[test]
fn a_new_level_in_a_game_of_blocks_is_of_blocks() {
    let root = crate::scratch::Scratch::new("new-level-blocks");
    let dir = root.join("game");
    copy_game(&Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/platformer"), &dir);
    let mut shell = shell_on(&dir, &root.join("memory.toml"));
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    click_plus(&ctx, &mut shell, "Levels");
    assert!(shell.managing.naming.as_ref().is_some_and(|n| n.blocks), "LEVEL OF BLOCKS is chosen");
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("tower".into())]);
    key(&ctx, &mut shell, egui::Key::Enter);
    let (start, start_legend) = crate::grid::text::read(&std::fs::read_to_string(dir.join("levels/01_room.toml")).unwrap()).unwrap();
    let (tower, legend) = crate::grid::text::read(&std::fs::read_to_string(dir.join("levels/tower.toml")).unwrap()).unwrap();
    assert_eq!((tower.n, tower.size, &tower.blocks, legend.view), (start.n, start.size, &start.blocks, start_legend.view));
    let stone = 1 + start.blocks.iter().position(|b| b.name == "stone").unwrap() as u16;
    for z in 0..tower.size.z {
        for y in 0..tower.size.y {
            for x in 0..tower.size.x {
                assert_eq!(tower.cell(glam::IVec3::new(x, y, z)).block, if z == 0 { stone } else { 0 }, "{x} {y} {z}");
            }
        }
    }
    assert!(tower.things.is_empty());
    let game = crate::session::Session::<crate::Voxcade>::load(&dir).unwrap();
    assert_eq!(game.cfg.start, None);
    let levels = crate::levels::load::<crate::Voxcade>(&crate::files::Files::folder(&dir), &game.cfg).unwrap();
    assert_eq!((levels.names(), levels.first().name.as_str()), (vec!["01_room", "tower"], "01_room"));
}

/// An empty field loses focus: it goes away.
#[test]
fn an_empty_name_field_goes_away_when_left() {
    let (dir, memory) = bare_game("leave");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    click_plus(&ctx, &mut shell, "Music");
    assert!(shell.managing.naming.is_some());
    click(&ctx, &mut shell, egui::pos2(700.0, 400.0));
    assert!(shell.managing.naming.is_none(), "left empty");
}

/// What the plus makes works: the model loads and draws, the song
/// parses, the Lua file can be required by the game's main.lua.
#[test]
fn what_a_plus_makes_works() {
    let (dir, memory) = bare_game("works");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    for (sort, name) in [("Logic", "tools"), ("Models", "blob"), ("Music", "tune")] {
        shell.make_file(sort, name).unwrap();
    }
    let model = crate::vox::load_model(&dir.join("blob.vvx")).unwrap();
    assert!(model.frames.len() == 1 && model.frames[0].len() == 64 && model.size == glam::IVec3::splat(8), "{:?} {}", model.size, model.frames[0].len());
    shell.open("blob.vvx");
    frame(&ctx, &mut shell);
    assert!(shell.pictures.preview.is_some(), "it shows as a picture: {:?}", shell.message);
    let song = crate::audio::music::parse(&std::fs::read_to_string(dir.join("music/tune.mml")).unwrap()).unwrap();
    assert!(song.names.len() == 2 && song.length > 0 && song.channel_lengths().iter().all(|(_, l)| (*l - song.channel_lengths()[0].1).abs() < 0.01), "{:?}", song.channel_lengths());
    std::fs::write(dir.join("main.lua"), "local tools = require(\"tools\")\nfunction on_world_start() world.state.said = tools.hello() end\n").unwrap();
    use crate::game::Game;
    let mut game = crate::session::Session::<crate::Voxcade>::load(&dir).unwrap();
    game.step(&crate::input::Input::default());
    assert!(game.game.halted().is_none(), "{:?}", game.game.halted());
    assert!(game.game.inspect().to_string().contains("hello from tools"));
}

/// A game with sounds of its own: `conf.lua` names "coin" in a kind,
/// `main.lua` plays it, `bell` is never played.
fn sound_game(name: &str) -> (crate::scratch::Scratch, PathBuf) {
    let (dir, memory) = bare_game(name);
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"jump\" }\n  c.things.gem = { sound = \"coin\" }\nend\n").unwrap();
    std::fs::write(dir.join("main.lua"), "function on_tick()\n  if world.tick == 5 then\n    level:sound(\"coin\", player)\n  end\nend\n").unwrap();
    std::fs::create_dir_all(dir.join("sounds")).unwrap();
    std::fs::write(dir.join("sounds/coin.toml"), "# a coin\nwave = \"triangle\"\nfreq = 880\nhold = 0.04\ndecay = 0.16\nsweep = -12\n").unwrap();
    std::fs::write(dir.join("sounds/bell.toml"), "wave = \"sine\"\n").unwrap();
    (dir, memory)
}

/// The text open takes `text` typed at its end, as a person types.
fn type_into_text(ctx: &egui::Context, shell: &mut Shell, text: &str) {
    shell.back_to_file();
    frame_with(ctx, shell, vec![]);
    frame_with(ctx, shell, vec![]);
    frame_with(ctx, shell, vec![egui::Event::Text(text.into())]);
    frame_with(ctx, shell, vec![]);
}

fn buffer(shell: &Shell) -> &Buffer {
    match &shell.shown {
        Some(Shown::Code(b)) => b,
        _ => panic!("no text open"),
    }
}

/// SOUNDS is always listed, the game's sounds in it and none under
/// OTHER; the sounds the game brings but has no file for follow, built
/// in, and a file of the same name takes one off the list.
#[test]
fn sounds_have_a_group_of_their_own() {
    let (dir, memory) = sound_game("group");
    let mut shell = shell_on(&dir, &memory).with_sounds(crate::audio::core_sounds());
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    let groups: Vec<(&str, Vec<&str>)> = shell.files.assets.iter().map(|g| (g.name, g.files.iter().map(String::as_str).collect())).collect();
    assert!(groups.contains(&("Sounds", vec!["sounds/bell.toml", "sounds/coin.toml"])), "{groups:?}");
    assert!(groups.iter().all(|(n, f)| *n == "Sounds" || !f.iter().any(|f| f.starts_with("sounds/"))), "none under OTHER: {groups:?}");
    // The built-in ones: those of the core, none of them replaced by a file.
    std::fs::write(dir.join("sounds/impact.toml"), "wave = \"noise\"\n").unwrap();
    shell.files = Files::scan(&dir);
    let listed: Vec<&str> = shell.sound.brought.iter().map(|(n, _)| *n).filter(|n| !shell.files.has(&format!("sounds/{n}.toml"))).collect();
    assert_eq!(listed, ["crumble", "explosion"]);
}

/// A built-in sound opens read-only in the main area with its text;
/// MAKE IT YOURS writes it as the game's own file, which then shows
/// as one of the game's.
#[test]
fn a_builtin_sound_is_made_yours() {
    let (dir, memory) = sound_game("yours");
    let mut shell = shell_on(&dir, &memory).with_sounds(crate::audio::core_sounds());
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.sound.builtin = Some("explosion");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.sound.used.as_ref().is_some_and(|u| u.name == "explosion" && u.rows.is_empty()));
    assert!(shell.rules_say("explosion")[0].starts_with("THE ENGINE"));
    assert!(!dir.join("sounds/explosion.toml").exists(), "looking writes nothing");
    shell.make_it_yours("explosion");
    let text = std::fs::read_to_string(dir.join("sounds/explosion.toml")).unwrap();
    assert!(text.starts_with("# explosion: ") && sound::read("explosion.toml", &text).is_ok(), "{text}");
    assert!(shell.sound.builtin.is_none() && shell.files.has("sounds/explosion.toml") && shell.memory.open.as_deref() == Some("sounds/explosion.toml"));
    frame(&ctx, &mut shell);
    assert!(matches!(shell.shown, Some(Shown::Code(_))), "now it is text to change");
}

/// A sound says what it is in words; a mistake typed into it shows its
/// line and marks it, mended it clears.
#[test]
fn a_sound_is_text_with_a_line_of_words_and_its_mistakes() {
    let (dir, memory) = sound_game("text");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert_eq!(shell.sound.sound_line.as_ref().map(|(_, l)| l.as_str()), Some("0.20 s · triangle wave · falling an octave"));
    // A mistake on a line of its own, typed at the end.
    type_into_text(&ctx, &mut shell, "frq = 1\n");
    let error = buffer(&shell).code.error.clone();
    assert!(error.as_ref().is_some_and(|(line, why)| *line == 7 && why.starts_with("frq: no such field")), "{error:?}");
    assert_eq!(shell.sound.sound_line.as_ref().map(|(_, l)| l.as_str()), Some("The sound cannot be read."));
    assert!(shell.errors().starts_with("sounds/coin.toml:7: frq: no such field"), "{}", shell.errors());
    // Mended: the line gone.
    if let Some(Shown::Code(b)) = &mut shell.shown {
        b.code.set_text(b.code.text().replace("frq = 1\n", ""));
    }
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(buffer(&shell).code.error.is_none());
    assert!(shell.sound.sound_line.as_ref().is_some_and(|(_, l)| l.starts_with("0.20 s")));
}

/// USED lists the lines of the game's scripts that name the sound, in
/// quotes, and a click opens the file there; a sound nothing names
/// says so; PLAY SOUND renders the text as it stands.
#[test]
fn a_sound_shows_where_it_is_used() {
    let (dir, memory) = sound_game("used");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let rows: Vec<(String, usize, String)> = shell.sound.used.as_ref().unwrap().rows.iter().map(|u| (u.file.clone(), u.line, u.text.clone())).collect();
    assert_eq!(rows, [("conf.lua".to_string(), 5, "c.things.gem = { sound = \"coin\" }".to_string()), ("main.lua".to_string(), 3, "level:sound(\"coin\", player)".to_string())]);
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "conf.lua:5") && says(&texts, "main.lua:3"), "two rows drawn");
    // A click on the second opens main.lua at its line.
    click(&ctx, &mut shell, at_word(&texts, "main.lua:3"));
    assert_eq!(shell.memory.open.as_deref(), Some("main.lua"));
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let cursor = egui::TextEdit::load_state(&ctx, egui::Id::unique(("code", "main.lua"))).and_then(|s| s.cursor.char_range()).map(|r| r.primary.index.0);
    let text = buffer(&shell).code.text();
    let line = text[..text.char_indices().nth(cursor.unwrap_or(0)).map_or(text.len(), |(b, _)| b)].matches('\n').count() + 1;
    assert_eq!(line, 3, "its cursor on the line");
    // Nothing names the bell.
    shell.open("sounds/bell.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.sound.used.as_ref().is_some_and(|u| u.name == "bell" && u.rows.is_empty()));
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "NOT USED YET"), "no rows drawn");
    // PLAY SOUND asks the speaker for the text as it stands.
    type_into_text(&ctx, &mut shell, "# louder\n");
    shell.play_sound();
    assert_eq!(shell.take_asks(), [Ask::Sound]);
    let (samples, volume) = shell.heard().expect("rendered");
    assert!(!samples.is_empty() && volume > 0.0);
}

/// A sound of numbers shows one PLAY for it (the maker's, beside LOOP),
/// no PLAY SOUND over it; at 1024 by 600 the faders lie in two rows, none
/// cut at the edge, and UNDO stays beside PLAY and LOOP; wide, one row.
#[test]
fn the_sound_page_has_one_play_and_its_faders_fit() {
    let (dir, memory) = sound_game("one-play");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    for (width, height, rows) in [(1024.0, 600.0, 2), (1920.0, 1080.0, 1)] {
        let size = egui::vec2(width, height);
        drawn_rects(&ctx, &mut shell, size);
        let texts = drawn_rects(&ctx, &mut shell, size);
        let main: Vec<_> = texts.iter().filter(|(_, r)| r.min.x > 250.0 && r.min.y > 52.0).collect();
        assert!(!main.iter().any(|(t, _)| t == "PLAY SOUND"), "{width}: no PLAY SOUND over the maker");
        assert_eq!(main.iter().filter(|(t, _)| t == "PLAY").count(), 1, "{width}: one PLAY");
        let faders: Vec<egui::Rect> = ["PITCH", "LENGTH", "SLIDE", "BRIGHT", "PUNCH"].iter().map(|w| main.iter().find(|(t, _)| t == w).unwrap_or_else(|| panic!("{width}: no {w}")).1).collect();
        assert!(faders.iter().all(|r| r.max.x + 150.0 - r.width() <= width), "{width}: a fader cut: {faders:?}");
        let mut tops: Vec<i32> = faders.iter().map(|r| r.min.y.round() as i32).collect();
        tops.dedup();
        assert_eq!(tops.len(), rows, "{width}: the faders' rows");
        let at = |w: &str| main.iter().find(|(t, _)| t == w).unwrap().1;
        assert!((at("UNDO").center().y - at("PLAY").center().y).abs() < 2.0 && (at("LOOP").center().y - at("PLAY").center().y).abs() < 2.0, "{width}: PLAY, LOOP and UNDO on one row");
    }
}

/// The sound maker: a sort's button replaces the sound with a fresh one
/// of its sort (the leading comment kept) and plays it; UNDO goes back
/// over the rolls one by one, and Ctrl+Z in the text over the same
/// steps; what the maker made is saved as typing is.
#[test]
fn the_maker_rolls_and_goes_back() {
    let (dir, memory) = sound_game("maker");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let text = |shell: &Shell| buffer(shell).code.text().to_string();
    let first = text(&shell);
    shell.roll(&ctx, maker::Sort::Blast);
    let blast = text(&shell);
    assert!(blast.starts_with("# a coin\nwave = \"noise\"\n"), "{blast}");
    assert!(matches!(buffer(&shell).code.sound, Some(SoundDef::Synth(_))) && buffer(&shell).code.error.is_none());
    assert_eq!(shell.take_asks(), [Ask::Sound], "played at once");
    assert!(shell.heard().is_some());
    assert_eq!(shell.saved_word(), Some("NOT SAVED YET"));
    frame(&ctx, &mut shell);
    shell.roll(&ctx, maker::Sort::Coin);
    frame(&ctx, &mut shell);
    assert!(text(&shell) != blast && text(&shell).starts_with("# a coin\n"));
    // UNDO: the blast, then the sound as it was.
    shell.go_back(&ctx);
    assert_eq!(text(&shell), blast);
    frame(&ctx, &mut shell);
    shell.go_back(&ctx);
    assert_eq!(text(&shell), first);
    assert_eq!(shell.take_asks(), [Ask::Sound, Ask::Sound, Ask::Sound]);
    // LOOP: the sound again once it has sounded and its pause is over,
    // until another file is opened.
    (shell.sound.looping, shell.sound.again_at) = (true, None);
    let now = std::time::Instant::now();
    shell.tick(now);
    assert_eq!(shell.take_asks(), [Ask::Sound], "at once");
    shell.tick(now);
    assert_eq!(shell.take_asks(), [], "not before it has sounded");
    let (_, next) = shell.tick(now);
    assert!(next <= std::time::Duration::from_secs(3), "the window wakes for it: {next:?}");
    shell.tick(now + std::time::Duration::from_secs(5));
    assert_eq!(shell.take_asks(), [Ask::Sound], "again");
    shell.hush();
    shell.tick(now + std::time::Duration::from_secs(20));
    assert_eq!(shell.take_asks(), [], "switched off");
    // Ctrl+Z in the text goes back over a roll too.
    shell.roll(&ctx, maker::Sort::Jump);
    assert!(text(&shell).contains("sweep = "));
    shell.back_to_file();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let ctrl_z = |pressed| egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frame_with(&ctx, &mut shell, vec![ctrl_z(true)]);
    frame_with(&ctx, &mut shell, vec![ctrl_z(false)]);
    assert_eq!(text(&shell), first, "Ctrl+Z");
    // Saved as typing is.
    shell.roll(&ctx, maker::Sort::Hit);
    shell.tick(std::time::Instant::now() + super::super::buffer::SAVE_AFTER);
    assert_eq!(std::fs::read_to_string(dir.join("sounds/coin.toml")).unwrap(), text(&shell));
    assert!(sound::read("sounds/coin.toml", &text(&shell)).is_ok());
}

/// A song with two instruments, the second of layers.
const TWO_INSTRUMENTS: &str = "; a song\n#tempo 125\n@lead square duty=0.5 attack=0.01 decay=0.3 sustain=0.55 release=0.25 lowpass=1600 volume=0.3 ; mine\n@kick sine freq=50 pitch_start=100 attack=0.001 decay=0.6 sustain=0 release=0.6 curve=exp volume=0.9\n  + noise freq=20000 filter=bandpass cutoff=1500 decay=0.08 sustain=0 release=0.08 curve=exp volume=0.1\n  = drive=3\nA: @lead o5 l8 c d e f\nB: @kick o4 l4 c c\n";

/// A game with the song open, its cursor on line `line` (from 1).
fn song_open(name: &str, line: usize) -> (crate::scratch::Scratch, Shell, egui::Context) {
    let (dir, memory) = sound_game(name);
    std::fs::create_dir_all(dir.join("music")).unwrap();
    std::fs::write(dir.join("music/song.mml"), TWO_INSTRUMENTS).unwrap();
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.show_at("music/song.mml", line);
    for _ in 0..3 {
        frame(&ctx, &mut shell);
    }
    (dir, shell, ctx)
}

/// The instrument maker over a song: the instrument the cursor is in, a
/// roll writing only its lines anew as one step back (the key played at
/// once), UNDO and Ctrl+Z going back over it, a key and LOOP playing the
/// instrument as its text stands.
#[test]
fn the_instrument_maker_rolls_its_instrument_and_goes_back() {
    let (_dir, mut shell, ctx) = song_open("instrument", 3);
    assert_eq!(shell.sound.keys.of.as_deref(), Some("lead"));
    assert_eq!(shell.sound.keys.octave, 5, "the octave its channel plays it in");
    let text = |shell: &Shell| buffer(shell).code.text().to_string();
    let first = text(&shell);
    let (_, id) = shell.code_id().unwrap();
    shell.roll_instrument(&ctx, id, instrument::Sort::Kick, 5);
    let kicked = text(&shell);
    let (old, new): (Vec<&str>, Vec<&str>) = (first.split('\n').collect(), kicked.split('\n').collect());
    let grown = new.len() - old.len();
    assert_eq!(new[..2], old[..2]);
    assert_eq!(new[3 + grown..], old[3..], "every other line byte for byte");
    assert!(new[2].starts_with("@lead sine ") && new[2].ends_with(" ; mine"), "{kicked}");
    assert!(buffer(&shell).code.error.is_none(), "{kicked}");
    assert_eq!(shell.take_asks(), [Ask::Sound], "played at once");
    assert!(shell.heard().is_some_and(|(s, _)| s.iter().any(|x| x.abs() > 0.05)));
    // One step back, as UNDO and as Ctrl+Z.
    frame(&ctx, &mut shell);
    shell.go_back(&ctx);
    assert_eq!(text(&shell), first);
    assert_eq!(shell.take_asks(), [Ask::Sound], "UNDO plays the key");
    shell.roll_instrument(&ctx, id, instrument::Sort::Hat, 9);
    assert!(text(&shell).contains("@lead noise "));
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let ctrl_z = |pressed| egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frame_with(&ctx, &mut shell, vec![ctrl_z(true)]);
    frame_with(&ctx, &mut shell, vec![ctrl_z(false)]);
    assert_eq!(text(&shell), first, "Ctrl+Z");
    // A key, and LOOP playing it again once it has sounded.
    let _ = shell.take_asks();
    shell.sound.keys.key = 9;
    shell.play_key();
    assert_eq!(shell.take_asks(), [Ask::Sound]);
    (shell.sound.looping, shell.sound.again_at) = (true, None);
    let now = std::time::Instant::now();
    shell.tick(now);
    assert_eq!(shell.take_asks(), [Ask::Sound]);
    shell.tick(now + std::time::Duration::from_secs(5));
    assert_eq!(shell.take_asks(), [Ask::Sound], "again");
    shell.hush();
    // The cursor on the kick's layer: the kick.
    shell.show_at("music/song.mml", 5);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert_eq!(shell.sound.keys.of.as_deref(), Some("kick"));
    assert_eq!(shell.sound.keys.octave, 4);
}

/// The instrument maker's page has one PLAY of the instrument (the
/// channel's is PLAY CHANNEL), no PLAY SOUND, its five faders, its twelve
/// keys and the channel's row within the window at 1024 wide and wide,
/// 16 points clear of its edge; in a song's first lines, before any
/// instrument, it is quiet, and so is the channel's row off a channel.
#[test]
fn the_instrument_page_has_one_play_and_fits() {
    let (_dir, mut shell, ctx) = song_open("instrument-fits", 7);
    for (width, height) in [(1024.0, 600.0), (1920.0, 1080.0)] {
        let size = egui::vec2(width, height);
        drawn_rects(&ctx, &mut shell, size);
        let texts = drawn_rects(&ctx, &mut shell, size);
        let main: Vec<_> = texts.iter().filter(|(_, r)| r.min.x > 250.0 && r.min.y > 52.0).collect();
        assert!(!main.iter().any(|(t, _)| t == "PLAY SOUND"), "{width}");
        assert_eq!(main.iter().filter(|(t, _)| t == "PLAY").count(), 1, "{width}: one PLAY");
        assert_eq!(main.iter().filter(|(t, _)| t == "PLAY CHANNEL").count(), 1, "{width}: one PLAY CHANNEL");
        assert!(main.iter().any(|(t, _)| t.starts_with('@')), "{width}: the instrument's name");
        assert!(main.iter().any(|(t, _)| t == "CHANNEL A"), "{width}: the channel's letter");
        for word in ["LENGTH", "PUNCH", "BRIGHT", "DRIVE", "LEVEL"] {
            let r = main.iter().find(|(t, _)| t == word).unwrap_or_else(|| panic!("{width}: no {word}")).1;
            assert!(r.min.x + 150.0 <= width, "{width}: {word} cut at {r:?}");
        }
        for word in ["KICK", "PAD", "OCTAVE", "LOOP CHANNEL", "TRANSPOSE"].iter().chain(instrument::KEYS.iter()) {
            let r = main.iter().find(|(t, _)| t == word).unwrap_or_else(|| panic!("{width}: no {word}")).1;
            assert!(r.max.x <= width, "{width}: {word} cut at {r:?}");
        }
        // TRANSPOSE's + clear of the edge.
        let transpose = main.iter().find(|(t, _)| t == "TRANSPOSE").unwrap().1;
        let last = main.iter().filter(|(t, r)| t == "+" && (r.center().y - transpose.center().y).abs() < 4.0).map(|(_, r)| r.max.x).fold(0.0, f32::max);
        assert!(last > transpose.max.x && last + 16.0 <= width, "{width}: TRANSPOSE's + at {last}");
    }
    shell.show_at("music/song.mml", 1);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let texts = drawn_rects(&ctx, &mut shell, egui::vec2(1280.0, 720.0));
    assert!(texts.iter().any(|(t, _)| t == "NO INSTRUMENT"));
    assert!(texts.iter().any(|(t, _)| t == "NO CHANNEL"));
    assert_eq!(shell.sound.keys.of, None);
}

/// OCTAVE and TRANSPOSE over a channel's line: its notes moved, every
/// other line byte for byte, each press one step back for UNDO; PLAY
/// CHANNEL plays it alone through the song's speaker, STOP SONG ends it.
#[test]
fn a_channels_notes_move_one_step_at_a_time_and_it_plays_alone() {
    use crate::audio::music::shift::Move;
    let (_dir, mut shell, ctx) = song_open("channel", 7);
    let text = |shell: &Shell| buffer(shell).code.text().to_string();
    let first = text(&shell);
    let (_, id) = shell.code_id().unwrap();
    shell.move_channel(&ctx, id, Move::Semitones(1));
    let up = text(&shell);
    let (old, new): (Vec<&str>, Vec<&str>) = (first.split('\n').collect(), up.split('\n').collect());
    assert_eq!(new[6], "A: @lead o5 l8 c+ d+ f f+");
    assert_eq!((&new[..6], &new[7..]), (&old[..6], &old[7..]), "every other line byte for byte");
    frame(&ctx, &mut shell);
    shell.move_channel(&ctx, id, Move::Octaves(-1));
    assert_eq!(text(&shell).split('\n').nth(6), Some("A: @lead o4 l8 c+ d+ f f+"));
    assert!(buffer(&shell).code.error.is_none());
    frame(&ctx, &mut shell);
    shell.go_back(&ctx);
    assert_eq!(text(&shell), up, "UNDO: the octave back");
    shell.go_back(&ctx);
    assert_eq!(text(&shell), first, "UNDO: the semitone back");
    // PLAY CHANNEL: the channel alone, the other one left out.
    frame(&ctx, &mut shell);
    let _ = shell.take_asks();
    shell.play_channel(&ctx, id);
    assert_eq!(shell.take_asks(), [Ask::Listen("music/song.mml".into())]);
    let alone = shell.sound.alone.clone().unwrap();
    assert!(alone.contains("A: @lead o5 l8 c d e f") && !alone.contains("B:"), "{alone}");
    assert!(shell.song("music/song.mml").is_ok());
    shell.listen();
    assert_eq!(shell.take_asks(), [Ask::Hush], "STOP SONG ends it");
    assert!(shell.sound.alone.is_none());
    // A line that is no channel's: nothing to move.
    shell.show_at("music/song.mml", 3);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let before = text(&shell);
    shell.move_channel(&ctx, id, Move::Semitones(1));
    assert_eq!(text(&shell), before);
}

/// A song's text is changed and saved; a mistake in it shows its line
/// and PLAY SONG takes the text as it stands.
#[test]
fn a_song_is_text_to_change() {
    let (dir, memory) = bare_game("songtext");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.make_file("Music", "tune").unwrap();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(matches!(shell.shown, Some(Shown::Code(_))), "a song is text to change");
    type_into_text(&ctx, &mut shell, "\n#bogus 1\n");
    let error = buffer(&shell).code.error.clone();
    assert!(error.as_ref().is_some_and(|(_, why)| why.contains("unknown #bogus")), "{error:?}");
    let line = error.unwrap().0;
    assert_eq!(buffer(&shell).code.text().lines().nth(line - 1), Some("#bogus 1"), "the line is the one with the mistake");
    // Saved by the autosave, and PLAY SONG reads the text as it stands.
    assert!(shell.song("music/tune.mml").is_err(), "the text as it stands: it cannot be read now");
    shell.tick(std::time::Instant::now() + super::super::buffer::SAVE_AFTER);
    assert!(std::fs::read_to_string(dir.join("music/tune.mml")).unwrap().contains("#bogus 1"));
}

/// SAVED while the file holds what is shown, NOT SAVED YET between a
/// change and the autosave; Ctrl+S saves at once.
#[test]
fn the_text_says_whether_it_is_saved() {
    let (dir, memory) = sound_game("saved");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    assert_eq!(shell.saved_word(), Some("SAVED"));
    type_into_text(&ctx, &mut shell, "# one\n");
    assert_eq!(shell.saved_word(), Some("NOT SAVED YET"));
    assert!(!std::fs::read_to_string(dir.join("sounds/coin.toml")).unwrap().contains("# one"));
    shell.tick(std::time::Instant::now() + super::super::buffer::SAVE_AFTER);
    assert_eq!(shell.saved_word(), Some("SAVED"), "the autosave");
    assert!(std::fs::read_to_string(dir.join("sounds/coin.toml")).unwrap().contains("# one"));
    // Ctrl+S at once.
    type_into_text(&ctx, &mut shell, "# two\n");
    assert_eq!(shell.saved_word(), Some("NOT SAVED YET"));
    let ctrl_s = |pressed| egui::Event::Key { key: egui::Key::S, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frame_with(&ctx, &mut shell, vec![ctrl_s(true)]);
    frame_with(&ctx, &mut shell, vec![ctrl_s(false)]);
    assert_eq!(shell.saved_word(), Some("SAVED"));
    assert!(std::fs::read_to_string(dir.join("sounds/coin.toml")).unwrap().contains("# two"), "written at once");
    // A script says it too.
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    assert_eq!(shell.saved_word(), Some("SAVED"));
}

/// A game of every sort of file to rename: a module main.lua requires, a
/// scenario, a model, a song, an image and a text, and sounds as
/// `sound_game` has them. The folder a deleted file goes to lies in the
/// game's folder, hidden.
fn managed_game(name: &str) -> (crate::scratch::Scratch, PathBuf, Shell) {
    let (dir, memory) = sound_game(name);
    std::fs::write(dir.join("tools.lua"), "return {}\n").unwrap();
    std::fs::create_dir_all(dir.join("scenarios")).unwrap();
    std::fs::write(dir.join("scenarios/late.lua"), NEW_SCENARIO).unwrap();
    crate::editor::frames::ModelFile::begun(&dir.join("hero.vvx")).save().unwrap();
    std::fs::create_dir_all(dir.join("music")).unwrap();
    std::fs::write(dir.join("music/tune.mml"), NEW_SONG.replace("NAME", "tune")).unwrap();
    std::fs::write(dir.join("back.png"), "not a picture").unwrap();
    std::fs::write(dir.join("notes.txt"), "remember").unwrap();
    let mut shell = shell_on(&dir, &memory);
    shell.deleted_dir = dir.join(".deleted");
    (dir, memory, shell)
}

/// Every sort of file is renamed under the name typed, its ending kept,
/// the list read anew; where nothing names it nothing is asked.
#[test]
fn each_sort_of_file_is_renamed() {
    let (dir, _, mut shell) = managed_game("rename-sorts");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    for (from, typed, to) in [
        ("tools.lua", "Kit", "kit.lua"),
        ("scenarios/late.lua", "soon", "scenarios/soon.lua"),
        ("hero.vvx", "knight.vvx", "knight.vvx"),
        ("sounds/bell.toml", "chime", "sounds/chime.toml"),
        ("music/tune.mml", "song", "music/song.mml"),
        ("back.png", "sky", "sky.png"),
        ("notes.txt", "Read Me", "Read_Me.txt"),
    ] {
        let bytes = std::fs::read(dir.join(from)).unwrap();
        assert_eq!(shell.rename(from, typed), Ok(()), "{from}");
        assert!(shell.managing.asking.is_none(), "{from}: nothing names it, nothing is asked");
        assert!(!dir.join(from).exists(), "{from} gone");
        assert_eq!(std::fs::read(dir.join(to)).unwrap(), bytes, "{to} has its bytes");
        assert!(shell.files.has(to) && !shell.files.has(from), "{to} listed anew");
        frame(&ctx, &mut shell);
    }
}

/// The open file stays open under its new name with its cursor and its
/// scroll; a text not saved yet is saved first, and no journal is left
/// under the old name.
#[test]
fn the_open_file_stays_open_when_renamed() {
    let (dir, _, mut shell) = managed_game("rename-open");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("tools.lua");
    frame(&ctx, &mut shell);
    type_into_text(&ctx, &mut shell, "-- typed\n");
    assert!(buffer(&shell).unsaved());
    let journal = shell.journals().join("tools.lua");
    assert!(journal.exists(), "the text is in the journal");
    shell.memory.cursor.insert("tools.lua".into(), 4);
    shell.memory.scroll.insert("tools.lua".into(), 30.0);
    assert_eq!(shell.rename("tools.lua", "kit"), Ok(()));
    assert!(!journal.exists() && !shell.journals().join("kit.lua").exists(), "no journal left behind");
    assert!(std::fs::read_to_string(dir.join("kit.lua")).unwrap().ends_with("-- typed\n"), "saved first");
    assert_eq!(shell.memory.open.as_deref(), Some("kit.lua"));
    assert_eq!((shell.memory.cursor.get("kit.lua"), shell.memory.scroll.get("kit.lua")), (Some(&4), Some(&30.0)));
    assert!(!shell.memory.cursor.contains_key("tools.lua") && !shell.memory.scroll.contains_key("tools.lua"));
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(buffer(&shell).code.text().ends_with("-- typed\n") && !buffer(&shell).unsaved(), "shown under the new name");
    // The IDE's memory on disk says so too.
    assert_eq!(Memory::load(&shell.memory_path).open.as_deref(), Some("kit.lua"));
}

/// main.lua and conf.lua keep their names and stay; a name taken is
/// refused, the files left; levels and blocks are not yet.
#[test]
fn what_the_game_needs_is_not_renamed_or_deleted() {
    let (dir, _, mut shell) = managed_game("rename-refused");
    std::fs::write(dir.join("level.toml"), "{}").unwrap();
    shell.files = Files::scan(&dir);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    for file in ["main.lua", "conf.lua"] {
        let err = shell.rename(file, "other").unwrap_err();
        assert!(err.contains("needs main.lua and conf.lua"), "{err}");
        shell.delete(file);
        assert!(dir.join(file).is_file() && shell.managing.gone.is_none(), "{file} stays");
        shell.begin_rename(file);
        assert!(shell.managing.renaming.is_none());
    }
    assert!(shell.rename("level.toml", "other").unwrap_err().starts_with("Not yet"));
    shell.delete("level.toml");
    assert!(dir.join("level.toml").is_file() && shell.managing.gone.is_none());
    assert_eq!(shell.rename("sounds/coin.toml", "bell"), Err("sounds/bell.toml is already there.".into()));
    assert_eq!(shell.rename("tools.lua", "a/b"), Err("A name cannot hold a folder: no / in it.".into()));
    assert_eq!(shell.rename("tools.lua", " "), Err("Type a name first.".into()));
    assert!(dir.join("sounds/coin.toml").is_file() && dir.join("tools.lua").is_file());
    // The disabled buttons say why (the open file is main.lua).
    frame(&ctx, &mut shell);
}

/// The lines naming a sound are asked about: CANCEL changes nothing,
/// ONLY THE FILE renames the file alone, CHANGE THEM changes the
/// lines too, also in a text open that has changes of its own.
#[test]
fn the_lines_naming_a_sound_are_asked_about() {
    use manage::Answer;
    let (dir, _, mut shell) = managed_game("rename-asks");
    let (conf, main) = (std::fs::read_to_string(dir.join("conf.lua")).unwrap(), std::fs::read_to_string(dir.join("main.lua")).unwrap());
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    assert_eq!(shell.rename("sounds/coin.toml", "ring"), Ok(()));
    let q = shell.managing.asking.as_ref().expect("asked");
    assert_eq!((q.rows.len(), q.ticked.as_slice()), (2, [true, true].as_slice()), "both certain, both ticked");
    frame(&ctx, &mut shell);
    assert!(dir.join("sounds/coin.toml").exists(), "nothing done before the answer");
    shell.answer(Answer::Cancel);
    assert!(shell.managing.asking.is_none() && dir.join("sounds/coin.toml").exists() && !dir.join("sounds/ring.toml").exists());
    // ONLY THE FILE.
    assert_eq!(shell.rename("sounds/coin.toml", "ring"), Ok(()));
    shell.answer(Answer::OnlyTheFile);
    assert!(dir.join("sounds/ring.toml").is_file() && !dir.join("sounds/coin.toml").exists());
    assert_eq!((std::fs::read_to_string(dir.join("conf.lua")).unwrap(), std::fs::read_to_string(dir.join("main.lua")).unwrap()), (conf.clone(), main.clone()), "the lines as they were");
    // CHANGE THEM, main.lua open with a change not saved yet.
    shell.rename("sounds/ring.toml", "coin").unwrap();
    shell.answer(Answer::OnlyTheFile);
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    type_into_text(&ctx, &mut shell, "-- mine\n");
    assert_eq!(shell.rename("sounds/coin.toml", "ring"), Ok(()));
    shell.answer(Answer::Change);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    shell.tick(std::time::Instant::now() + super::super::buffer::SAVE_AFTER);
    assert_eq!(std::fs::read_to_string(dir.join("conf.lua")).unwrap(), conf.replace("\"coin\"", "\"ring\""));
    let main_now = std::fs::read_to_string(dir.join("main.lua")).unwrap();
    assert_eq!(main_now, format!("{}-- mine\n", main.replace("\"coin\"", "\"ring\"")), "the change and the new name both, on disk");
    assert_eq!(buffer(&shell).code.text(), main_now, "the open text took it in");
    assert!(matches!(&shell.bar.notice, Some(Notice::Said(n)) if n.starts_with("RENAMED coin.toml TO ring.toml")));
    // A module, a model and a song are asked about by their own lines.
    std::fs::write(dir.join("main.lua"), "local tools = require \"tools\"\nm = \"hero.vvx\"\nplay(\"music/tune.mml\")\n").unwrap();
    shell.files = Files::scan(&dir);
    shell.unload();
    for (from, typed, line) in [("tools.lua", "kit", "require \"kit\""), ("hero.vvx", "knight", "m = \"knight.vvx\""), ("music/tune.mml", "song", "play(\"music/song.mml\")")] {
        assert_eq!(shell.rename(from, typed), Ok(()));
        assert_eq!(shell.managing.asking.as_ref().map(|q| q.rows.len()), Some(1), "{from}");
        shell.answer(Answer::Change);
        assert!(std::fs::read_to_string(dir.join("main.lua")).unwrap().contains(line), "{line}");
    }
}

/// The game folder `from` copied into `to`, but its recorded runs.
fn copy_game(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if path.is_dir() {
            if name != "replays" {
                copy_game(&path, &to.join(name));
            }
        } else {
            std::fs::copy(&path, to.join(name)).unwrap();
        }
    }
}

/// RENAME of a model asks about the levels and maps that name it beside
/// the Lua, ticked: a map's prefab (Pulsar's rocks, listed with the
/// levels) and a level's piece and a kind's model (Voxkeep's torch).
/// Changed, only the names change, and the game loads with the new file.
#[test]
fn a_model_is_renamed_in_the_levels_and_maps_too() {
    use manage::Answer;
    let root = crate::scratch::Scratch::new("rename-data");
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("games");
    // Pulsar: map.toml's prefab.
    let dir = root.join("pulsar");
    copy_game(&games.join("pulsar"), &dir);
    let map = std::fs::read_to_string(dir.join("map.toml")).unwrap();
    let mut shell = shell_on(&dir, &root.join("pulsar.toml"));
    assert_eq!(shell.rename("prefabs/rock_1.vvx", "boulder"), Ok(()));
    let q = shell.managing.asking.as_ref().expect("asked");
    assert_eq!(q.rows.iter().map(|r| (r.file.as_str(), r.text.as_str())).collect::<Vec<_>>(), [("map.toml", "rock_1 = \"prefabs/rock_1.vvx\"")]);
    assert_eq!(q.ticked, [true]);
    shell.answer(Answer::Change);
    assert_eq!(std::fs::read_to_string(dir.join("map.toml")).unwrap(), map.replace("\"prefabs/rock_1.vvx\"", "\"prefabs/boulder.vvx\""));
    let data = crate::map::MapData::read(&std::fs::read_to_string(dir.join("map.toml")).unwrap()).unwrap();
    assert_eq!(data.prefabs["rock_1"].file, "prefabs/boulder.vvx");
    crate::session::Session::<crate::Voxcade>::load(&dir).expect("Pulsar loads with the prefab renamed");
    // Voxkeep: a piece set down in a level, and the kind's model.
    let dir = root.join("voxkeep");
    copy_game(&games.join("voxkeep"), &dir);
    let hall = std::fs::read_to_string(dir.join("levels/01_hall.toml")).unwrap() + "\n[[thing]]\nname = \"lamp\"\nmodel = \"torch.vvx\"\nat = [95, 7, 21]\n";
    std::fs::write(dir.join("levels/01_hall.toml"), &hall).unwrap();
    let conf = std::fs::read_to_string(dir.join("conf.lua")).unwrap();
    let mut shell = shell_on(&dir, &root.join("voxkeep.toml"));
    assert_eq!(shell.rename("torch.vvx", "lamp"), Ok(()));
    let q = shell.managing.asking.as_ref().expect("asked");
    let files: Vec<&str> = q.rows.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(files, ["conf.lua", "levels/01_hall.toml"], "the kind's model and the piece");
    assert!(q.ticked.iter().all(|t| *t));
    shell.answer(Answer::Change);
    assert_eq!(std::fs::read_to_string(dir.join("levels/01_hall.toml")).unwrap(), hall.replace("\"torch.vvx\"", "\"lamp.vvx\""));
    assert_eq!(std::fs::read_to_string(dir.join("conf.lua")).unwrap(), conf.replace("\"torch.vvx\"", "\"lamp.vvx\""));
    let level = crate::grid::GridLevel::read(&dir.join("levels/01_hall.toml")).unwrap();
    assert!(level.things.iter().any(|t| t.model.as_deref() == Some("lamp.vvx")));
    crate::session::Session::<crate::Voxcade>::load(&dir).expect("Voxkeep loads with the model renamed");
}

/// A file asked for that never was in the game is said so, not as gone;
/// a shot says what the main area shows (HELP, not the file behind it).
#[test]
fn a_file_that_never_was_is_not_said_to_be_gone() {
    let (dir, _, mut shell) = managed_game("never-was");
    let ctx = egui::Context::default();
    shell.open("models/bat.vvx");
    drawn_text(&ctx, &mut shell, Vec::new());
    let texts = drawn_text(&ctx, &mut shell, Vec::new());
    assert!(says(&texts, "NO FILE models/bat.vvx IN THE GAME") && !says(&texts, "GONE"), "{texts:?}");
    assert_eq!(shell.showing(), "models/bat.vvx (no such file in the game)");
    // One that was there and went is gone.
    shell.open("notes.txt");
    drawn_text(&ctx, &mut shell, Vec::new());
    std::fs::remove_file(dir.join("notes.txt")).unwrap();
    shell.rescan();
    shell.unload();
    assert!(says(&drawn_text(&ctx, &mut shell, Vec::new()), "notes.txt IS GONE FROM THE FOLDER"));
    shell.help = true;
    assert_eq!(shell.showing(), "HELP");
}

/// RENAME lists the places with a tick each: the certain ones ticked,
/// a maybe (the game's own call) apart and not, an icon of the same
/// name not at all (BunnyFarm's coin); a tick clicked takes a maybe in,
/// and RENAME changes only the places ticked.
#[test]
fn the_places_to_change_are_ticked_one_by_one() {
    let (dir, _, mut shell) = managed_game("rename-ticks");
    std::fs::write(dir.join("main.lua"), "function on_tick()\n  level:sound(\"coin\", player)\n  fly(\"coin\")\nend\nfunction on_draw(frame)\n  frame:icon(\"coin\", 1, 1)\nend\n").unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    assert_eq!(shell.rename("sounds/coin.toml", "ring"), Ok(()));
    let q = shell.managing.asking.as_ref().expect("asked");
    let rows: Vec<(&str, usize, bool)> = q.rows.iter().map(|r| (r.file.as_str(), r.line, r.sure)).collect();
    assert_eq!(rows, [("conf.lua", 5, true), ("main.lua", 2, true), ("main.lua", 3, false)], "the icon is no place of the sound");
    assert_eq!(q.ticked, [true, true, false]);
    drawn_text(&ctx, &mut shell, Vec::new());
    let texts = drawn_text(&ctx, &mut shell, Vec::new());
    assert!(says(&texts, "MAYBE") && says(&texts, "RENAME coin.toml TO ring.toml"), "{texts:?}");
    // The maybe's tick, by its text.
    let maybe = texts.iter().find(|(t, _)| t.starts_with("main.lua:3 ")).expect("the maybe's row").1;
    click(&ctx, &mut shell, maybe);
    assert_eq!(shell.managing.asking.as_ref().map(|q| q.ticked.clone()), Some(vec![true, true, true]));
    let texts = drawn_text(&ctx, &mut shell, Vec::new());
    // The question's RENAME, drawn over the main area's.
    let rename = texts.iter().rev().find(|(t, _)| t == "RENAME").expect("the button").1;
    click(&ctx, &mut shell, rename);
    assert!(shell.managing.asking.is_none() && dir.join("sounds/ring.toml").is_file());
    assert_eq!(std::fs::read_to_string(dir.join("main.lua")).unwrap(), "function on_tick()\n  level:sound(\"ring\", player)\n  fly(\"ring\")\nend\nfunction on_draw(frame)\n  frame:icon(\"coin\", 1, 1)\nend\n");
}

/// DELETE asks nothing: the file goes away, the notice says what still
/// names it; the file open before it takes the main area; UNDO puts the
/// same bytes back and opens it again.
#[test]
fn a_deleted_file_can_be_put_back() {
    let (dir, _, mut shell) = managed_game("delete-undo");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("main.lua");
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    let bytes = std::fs::read(dir.join("sounds/coin.toml")).unwrap();
    shell.delete("sounds/coin.toml");
    assert!(!dir.join("sounds/coin.toml").exists() && !shell.files.has("sounds/coin.toml"));
    let gone = shell.managing.gone.as_ref().expect("a notice with UNDO");
    assert_eq!(gone.said, "DELETED coin.toml · conf.lua and main.lua still play it in 2 lines");
    assert!(gone.can_undo() && gone.until > std::time::Instant::now() + std::time::Duration::from_secs(6));
    assert_eq!(std::fs::read(shell.deleted_dir.join("sounds/coin.toml")).unwrap(), bytes, "kept where it went");
    assert_eq!(shell.memory.open.as_deref(), Some("main.lua"), "the file open before it");
    frame(&ctx, &mut shell);
    assert!(matches!(shell.shown, Some(Shown::Code(_))));
    // UNDO.
    shell.undo();
    assert_eq!(std::fs::read(dir.join("sounds/coin.toml")).unwrap(), bytes);
    assert!(shell.managing.gone.is_none() && shell.files.has("sounds/coin.toml") && !shell.deleted_dir.join("sounds/coin.toml").exists());
    assert_eq!(shell.memory.open.as_deref(), Some("sounds/coin.toml"), "open again");
    frame(&ctx, &mut shell);
    assert!(buffer(&shell).code.sound.is_some());
    // A file nothing names says nothing more; one not open leaves the open one be.
    shell.delete("sounds/bell.toml");
    assert_eq!(shell.managing.gone.as_ref().map(|g| g.said.as_str()), Some("DELETED bell.toml"));
    assert_eq!(shell.memory.open.as_deref(), Some("sounds/coin.toml"));
    // The notice goes after its time, with the bytes.
    shell.managing.gone.as_mut().unwrap().until = std::time::Instant::now();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.managing.gone.is_none(), "gone after its time");
}

/// The open file deleted with none before it leaves nothing open; the
/// UNDO button is on the bar and a click on it puts the file back; a
/// journal of the file is gone with it.
#[test]
fn deleting_the_only_open_file_leaves_the_area_empty() {
    let (dir, _, mut shell) = managed_game("delete-open");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("tools.lua");
    frame(&ctx, &mut shell);
    type_into_text(&ctx, &mut shell, "-- typed\n");
    shell.opening.previous = None;
    shell.delete("tools.lua");
    assert!(!shell.journals().join("tools.lua").exists(), "no journal left");
    assert_eq!(shell.memory.open, None);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.shown.is_none(), "nothing shown");
    // What was saved on the way out is what comes back.
    shell.undo();
    assert!(std::fs::read_to_string(dir.join("tools.lua")).unwrap().ends_with("-- typed\n"));
    assert_eq!(shell.memory.open.as_deref(), Some("tools.lua"));
    // The same through the button.
    shell.delete("notes.txt");
    frame(&ctx, &mut shell);
    let undo = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, at)| t == "UNDO" && at.y < 60.0).expect("UNDO drawn on the bar").1;
    click(&ctx, &mut shell, undo);
    assert!(dir.join("notes.txt").is_file() && shell.managing.gone.is_none(), "UNDO clicked");
}

/// A name typed in place in the list: the field takes the name (the
/// ending is beside it, not typed), Enter takes it, Escape leaves it, a
/// name that cannot be is said in plain words and the field stays.
#[test]
fn a_name_is_typed_in_place_in_the_list() {
    let (dir, _, mut shell) = managed_game("rename-field");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    shell.begin_rename("sounds/bell.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.managing.renaming.as_ref().is_some_and(|r| r.text == "bell" && !r.fresh));
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("coin".into())]);
    key(&ctx, &mut shell, egui::Key::Enter);
    assert_eq!(shell.managing.renaming.as_ref().and_then(|r| r.problem.as_deref()), Some("sounds/coin.toml is already there."));
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("x".into())]);
    key(&ctx, &mut shell, egui::Key::Escape);
    assert!(shell.managing.renaming.is_none() && dir.join("sounds/bell.toml").is_file(), "Escape leaves it");
    // Enter takes it (the old name is selected: typing replaces it).
    shell.begin_rename("sounds/bell.toml");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("Chime".into())]);
    key(&ctx, &mut shell, egui::Key::Enter);
    assert!(shell.managing.renaming.is_none() && dir.join("sounds/chime.toml").is_file() && !dir.join("sounds/bell.toml").exists());
    // A right click on a row opens a menu (RENAME, DELETE).
    let at = egui::pos2(60.0, heading(&ctx, &mut shell, "Logic").1.bottom() + 16.0);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE };
    frame_with(&ctx, &mut shell, vec![egui::Event::PointerMoved(at)]);
    frame_with(&ctx, &mut shell, vec![button(true)]);
    frame_with(&ctx, &mut shell, vec![button(false)]);
    frame_with(&ctx, &mut shell, vec![]);
    assert!(egui::Popup::is_any_open(&ctx), "the menu is open");
}

/// A frame with `events`; what the frame asked to be copied.
fn copied_in(ctx: &egui::Context, shell: &mut Shell, events: Vec<egui::Event>) -> Vec<String> {
    let time = ctx.input(|i| i.time) + 0.1;
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(time), events, ..Default::default() };
    let out = ctx.run_ui(raw, |ui| shell.ui(ui));
    out.platform_output.commands.iter().filter_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).collect()
}

/// COPY at a mistake's right end copies it with the file's name in
/// front; COPY ALL over OUTPUT copies every line.
#[test]
fn a_mistake_and_the_output_can_be_copied() {
    let (dir, memory) = sound_game("copy");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("sounds/coin.toml");
    frame(&ctx, &mut shell);
    type_into_text(&ctx, &mut shell, "frq = 1\n");
    COPY_BUTTONS.with(|b| b.borrow_mut().clear());
    frame(&ctx, &mut shell);
    let at = COPY_BUTTONS.with(|b| b.borrow().first().copied()).expect("a COPY button at the mistake").center();
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    copied_in(&ctx, &mut shell, vec![egui::Event::PointerMoved(at)]);
    copied_in(&ctx, &mut shell, vec![button(true)]);
    let copied = copied_in(&ctx, &mut shell, vec![button(false)]);
    assert_eq!(copied, ["sounds/coin.toml line 7: frq: no such field (did you mean freq?)"]);
    // OUTPUT's COPY ALL: the lines in order.
    shell.below.output.add(Kind::Note, "one", None, false);
    shell.below.output.add(Kind::Error, "two", None, false);
    shell.below.output_shown = true;
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.below.output.text().ends_with("one\ntwo"));
}

/// A frame with `events` and what it drew: the texts, and where (the
/// middle of each).
fn drawn_text(ctx: &egui::Context, shell: &mut Shell, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
    let time = ctx.input(|i| i.time) + 0.1;
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(time), events, ..Default::default() };
    let out = ctx.run_ui(raw, |ui| shell.ui(ui));
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
            _ => None,
        })
        .collect()
}

fn says(texts: &[(String, egui::Pos2)], word: &str) -> bool {
    texts.iter().any(|(t, _)| t.contains(word))
}

/// Time to look at the folder, as a later moment (the tick is given it).
fn later() -> std::time::Instant {
    std::time::Instant::now() + LIST_EVERY * 2
}

/// A file the agent makes in the folder comes into the list by itself,
/// one removed goes from it, a rename is both; what the list keeps (the
/// open file, a name being typed) is not disturbed; nothing is read
/// again while the names are the same.
#[test]
fn the_list_sees_what_is_made_outside() {
    let (dir, _memory, mut shell) = managed_game("outside-list");
    let ctx = egui::Context::default();
    shell.open("main.lua");
    shell.managing.naming = Some(Naming { sort: "Scenarios".into(), text: "half a na".into(), blocks: false, problem: None, fresh: false });
    frame(&ctx, &mut shell);
    let mut at = later();
    let mut look = |shell: &mut Shell| {
        at += LIST_EVERY * 2;
        shell.tick(at)
    };
    let (changed, next) = look(&mut shell);
    assert!(!changed && next <= LIST_EVERY, "nothing new: no frame due, a look within a second");
    std::fs::write(dir.join("scenarios/boss.lua"), NEW_SCENARIO).unwrap();
    crate::editor::frames::ModelFile::begun(&dir.join("enemy.vvx")).save().unwrap();
    assert!(!shell.has("scenarios/boss.lua"), "not before the look");
    let (changed, _) = look(&mut shell);
    assert!(changed, "a frame is due");
    assert!(shell.has("scenarios/boss.lua") && shell.has("enemy.vvx"));
    assert!(shell.take_asks().is_empty());
    assert_eq!(shell.opened(), Some("main.lua"), "the open file stays");
    assert_eq!(shell.managing.naming.as_ref().map(|n| n.text.as_str()), Some("half a na"), "a name being typed is left alone");
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "boss"), "and it is in the list");
    std::fs::rename(dir.join("scenarios/boss.lua"), dir.join("scenarios/last.lua")).unwrap();
    std::fs::remove_file(dir.join("enemy.vvx")).unwrap();
    assert!(look(&mut shell).0);
    assert!(shell.has("scenarios/last.lua") && !shell.has("scenarios/boss.lua") && !shell.has("enemy.vvx"));
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "last") && !says(&texts, "boss"));
    // A file being renamed in the list whose file goes: the field goes.
    shell.managing.renaming = Some(manage::Renaming { path: "scenarios/last.lua".into(), text: "last".into(), problem: None, fresh: false });
    std::fs::remove_file(dir.join("scenarios/last.lua")).unwrap();
    look(&mut shell);
    assert!(shell.managing.renaming.is_none());
}

/// The open file made away with outside the IDE: the main area says so
/// in plain words; a text keeps its text (with changes too), is not
/// written again by itself, and SAVE AGAIN puts it back; a picture has
/// nothing to show but the sentence.
#[test]
fn the_open_file_vanishing_is_said_and_not_recreated() {
    let (dir, _memory, mut shell) = managed_game("vanishing");
    let ctx = egui::Context::default();
    shell.open("scenarios/late.lua");
    frame(&ctx, &mut shell);
    type_into_text(&ctx, &mut shell, "-- mine\n");
    std::fs::remove_file(dir.join("scenarios/late.lua")).unwrap();
    let later = later();
    shell.tick(later);
    assert!(!shell.has("scenarios/late.lua"));
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "scenarios/late.lua IS GONE FROM THE FOLDER") && says(&texts, "SAVE AGAIN") && says(&texts, "FILE GONE"), "{texts:?}");
    // The autosave's second goes by, and the folder is looked at again.
    shell.tick(later + super::super::buffer::SAVE_AFTER * 3);
    shell.flush();
    assert!(!dir.join("scenarios/late.lua").exists(), "not made again by itself");
    assert!(buffer(&shell).code.text().contains("-- mine"), "the text is kept");
    // SAVE AGAIN writes it back, the changes in it.
    let at = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, _)| t == "SAVE AGAIN").expect("the button").1;
    click(&ctx, &mut shell, at);
    let back = std::fs::read_to_string(dir.join("scenarios/late.lua")).unwrap();
    assert!(back.contains("-- mine") && shell.has("scenarios/late.lua"), "put back: {back}");
    assert_eq!(shell.saved_word(), Some("SAVED"));
    // A picture: nothing to keep, only the sentence.
    std::fs::write(dir.join("back.png"), "x").unwrap();
    shell.tick(later + LIST_EVERY * 4);
    shell.open("back.png");
    frame(&ctx, &mut shell);
    std::fs::remove_file(dir.join("back.png")).unwrap();
    shell.tick(later + LIST_EVERY * 8);
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "back.png IS GONE FROM THE FOLDER"));
}

/// A game opened for the first time has its console folded: only its
/// bar, no shell started; the arrow (and the tabs and CLAUDE) unfold it,
/// the arrow folds it again, and what was done is remembered for the next
/// time, an older memory without the height included.
#[test]
fn the_console_is_folded_until_wanted_and_remembered() {
    let (dir, memory) = bare_game("console-folded");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    let arrow = egui::pos2(1280.0 - INSET - 4.0, 720.0 - 15.0);
    for _ in 0..3 {
        frame(&ctx, &mut shell);
    }
    assert!(shell.memory.console_folded && !shell.console().started(), "folded, nothing started");
    click(&ctx, &mut shell, arrow);
    frame(&ctx, &mut shell);
    assert!(!shell.memory.console_folded && shell.console().started(), "unfolded by the arrow, the shell asked for");
    assert!(!Memory::load(&memory).console_folded, "remembered unfolded");
    let again = shell_on(&dir, &memory);
    assert!(!again.memory.console_folded, "and unfolded the next time");
    // (Its bar is now at the top of the console.)
    let top = 720.0 - shell.below.console_seen.expect("unfolded") + 15.0;
    click(&ctx, &mut shell, egui::pos2(arrow.x, top));
    assert!(shell.memory.console_folded && Memory::load(&memory).console_folded, "folded again by the arrow");
    // A tab unfolds it too (CONSOLE at the left of the bar).
    let tab = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, _)| t == "CONSOLE").expect("the tab").1;
    click(&ctx, &mut shell, tab);
    assert!(!shell.memory.console_folded);
    // What an older IDE wrote has no height: it loads, unfolded as it said.
    std::fs::write(&memory, "open = \"main.lua\"\nconsole_folded = false\n").unwrap();
    let old = shell_on(&dir, &memory);
    assert!(!old.memory.console_folded && old.memory.console_height.is_none());
    // The height the user dragged to is the height it opens at.
    std::fs::write(&memory, "open = \"main.lua\"\nconsole_folded = false\nconsole_height = 200.0\n").unwrap();
    let mut tall = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    for _ in 0..3 {
        frame(&ctx, &mut tall);
    }
    assert!(tall.below.console_seen.is_some_and(|h| (h - 200.0).abs() < 3.0), "{:?}", tall.below.console_seen);
    // Dragged by its top edge, let go: kept.
    let (from, to) = (egui::pos2(640.0, 720.0 - 200.0), egui::pos2(640.0, 720.0 - 320.0));
    let button = |at, pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame_with(&ctx, &mut tall, vec![egui::Event::PointerMoved(from)]);
    frame_with(&ctx, &mut tall, vec![button(from, true)]);
    frame_with(&ctx, &mut tall, vec![egui::Event::PointerMoved(to)]);
    frame_with(&ctx, &mut tall, vec![egui::Event::PointerMoved(to)]);
    frame_with(&ctx, &mut tall, vec![button(to, false)]);
    frame_with(&ctx, &mut tall, vec![]);
    let kept = Memory::load(&memory).console_height.expect("kept");
    assert!(kept > 280.0, "{kept}");
}

/// START WITH THE IDE (the agent in the console) behaves as before: the
/// console is unfolded and the agent asked for.
#[test]
fn an_agent_that_starts_with_the_ide_has_the_console_open() {
    let (dir, memory) = bare_game("console-agent");
    let prefs = dir.join("ide.toml");
    let mut settings = Prefs::default();
    settings.claude.with_ide = true;
    settings.save(&prefs).unwrap();
    let mut shell = shell_on(&dir, &memory);
    let agent = fake_agent("console-agent");
    shell.agent.finder = super::super::claude::Finder::in_dirs(vec![agent.to_path_buf()]);
    let shell = shell.with_prefs(prefs.clone());
    assert!(!shell.memory.console_folded);
    assert!(shell.console.typed().starts_with("claude "), "typed: {}", shell.console.typed());
}

/// A folder with a program called `claude` that runs (nothing starts it).
fn fake_agent(name: &str) -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::new(&format!("agent-{name}"));
    let program = dir.join("claude");
    std::fs::write(&program, "#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    dir
}

/// Where the word `word` was drawn (its middle), for a click.
fn at_word(texts: &[(String, egui::Pos2)], word: &str) -> egui::Pos2 {
    texts.iter().find(|(t, _)| t == word).unwrap_or_else(|| panic!("no {word} in {texts:?}")).1
}

/// The agent's program missing: CLAUDE types nothing; the console says
/// that it is optional, what it needs and where to get it; WHAT IS AN
/// AGENT? opens HELP's page of it; LOOK AGAIN finds it once it is
/// installed and starts it.
#[test]
fn a_missing_agent_is_explained_and_nothing_is_typed() {
    let (dir, memory) = bare_game("no-agent");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    shell.start_agent(false, true);
    assert!(shell.agent.no_agent && shell.console.typed().is_empty(), "nothing typed");
    assert!(!shell.memory.console_folded, "asked for: the console opens");
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    for word in ["NO AGENT FOUND", "OPTIONAL", "VOXCADE WORKS WITHOUT ONE", "NEEDS", "CLAUDE CODE", "A PAID CLAUDE PLAN OR AN API KEY", "https://claude.com/claude-code", "LOOK AGAIN", "WHAT IS AN AGENT?"] {
        assert!(says(&texts, word), "{word} in {texts:?}");
    }
    // What an agent is: HELP's page, the console as it was.
    click(&ctx, &mut shell, at_word(&texts, "WHAT IS AN AGENT?"));
    assert!(shell.help && shell.help_view.page == crate::ide::help::place(crate::ide::help::CLAUDE), "HELP at {:?}", shell.help_view.page);
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "everything in Voxcade works without it") && says(&texts, "LOOK AGAIN"), "{texts:?}");
    shell.help = false;
    // Looking again with nothing installed changes nothing.
    let at = at_word(&texts, "LOOK AGAIN");
    click(&ctx, &mut shell, at);
    assert!(shell.agent.no_agent && shell.console.typed().is_empty());
    // Installed: LOOK AGAIN finds it and types its command.
    let bin = fake_agent("no-agent");
    shell.agent.finder = super::super::claude::Finder::in_dirs(vec![bin.to_path_buf()]);
    let at = at_word(&drawn_text(&ctx, &mut shell, vec![]), "LOOK AGAIN");
    click(&ctx, &mut shell, at);
    assert!(!shell.agent.no_agent, "found");
    assert!(shell.console.typed().starts_with("claude "), "typed: {}", shell.console.typed());
    assert!(!says(&drawn_text(&ctx, &mut shell, vec![]), "NO AGENT FOUND"));
}

/// Started with the IDE and no agent: nothing typed, the console stays
/// folded over the maker's game, and the bar says NO AGENT FOUND.
#[test]
fn a_missing_agent_does_not_open_the_console_by_itself() {
    let (dir, memory) = bare_game("no-agent-start");
    let prefs = dir.join("ide.toml");
    let mut settings = Prefs::default();
    settings.claude.with_ide = true;
    settings.save(&prefs).unwrap();
    let mut shell = shell_on(&dir, &memory).with_prefs(prefs.clone());
    assert!(shell.agent.no_agent && shell.memory.console_folded && shell.console.typed().is_empty());
    let ctx = egui::Context::default();
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "NO AGENT FOUND"), "said in the bar");
}

/// The game's keys stand on a line under it: moving, then each action by
/// its own name with its key.
#[test]
fn the_games_keys_stand_under_it() {
    let (_dir, _memory, mut shell) = managed_game("keys-line");
    let ctx = egui::Context::default();
    shell.stage = Some(Stage { shown: true, keys: vec![("MOVE".into(), "ARROWS".into()), ("JUMP".into(), "Y".into()), ("FIRE".into(), "X".into())], ..Stage::default() });
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    for word in ["MOVE", "ARROWS", "JUMP", "Y", "FIRE", "X"] {
        assert!(texts.iter().any(|(t, _)| t == word), "{word} in {texts:?}");
    }
    let row = |w: &str| at_word(&texts, w);
    assert!(row("MOVE").y > 500.0 && (row("MOVE").y - row("FIRE").y).abs() < 1.0, "on a line low in the main area");
}

/// The game's picture's room is kept where it lies: a place of the window
/// over it is the picture's pixel (the mouse the game's pointer there),
/// off it none; a game drawing its own pointer (`c.pointer = "own"`) has
/// the system's arrow hidden over its picture, not over the bars round a
/// picture of its own shape, nor anywhere for a game that shows the
/// system's.
#[test]
fn the_mouse_over_the_games_picture_is_the_games() {
    let (_dir, _memory, mut shell) = managed_game("game-mouse");
    let ctx = egui::Context::default();
    let cursor = |shell: &mut Shell, at: egui::Pos2| {
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), events: vec![egui::Event::PointerMoved(at)], ..Default::default() };
        ctx.run_ui(raw, |ui| shell.ui(ui)).platform_output.cursor_icon
    };
    shell.stage = Some(Stage { shown: true, arrow_hidden: true, ..Stage::default() });
    cursor(&mut shell, egui::pos2(1.0, 1.0));
    let room = shell.stage.as_ref().and_then(|s| s.area).expect("the picture's room");
    let stage = shell.stage.as_ref().unwrap();
    assert_eq!(stage.picture_place(room.min, 2.0), Some([0.0, 0.0]));
    assert_eq!(stage.picture_place(room.center(), 2.0), Some([room.width(), room.height()]), "its pixels, two to a point");
    assert_eq!(stage.picture_place(room.min - egui::vec2(1.0, 1.0), 2.0), None, "off it");
    assert_eq!(cursor(&mut shell, room.center()), egui::CursorIcon::None, "the game draws its own");
    assert_ne!(cursor(&mut shell, room.min - egui::vec2(1.0, 1.0)), egui::CursorIcon::None, "off the picture: the arrow");
    // A picture of its own shape, narrower than its room: the bar beside it.
    shell.stage.as_mut().unwrap().shape = Some(room.height() / room.width() * 0.5 + 0.1);
    assert_ne!(cursor(&mut shell, room.min + egui::vec2(2.0, room.height() / 2.0)), egui::CursorIcon::None, "over a bar: the arrow");
    assert_eq!(cursor(&mut shell, room.center()), egui::CursorIcon::None);
    shell.stage.as_mut().unwrap().arrow_hidden = false;
    assert_ne!(cursor(&mut shell, room.center()), egui::CursorIcon::None, "c.pointer = \"system\": the arrow");
}

/// AGAIN beside STOP begins the game anew and shows it; once the game is
/// held behind a file the bar says BACK TO THE GAME instead of PLAY, with
/// STOP and AGAIN still there; shown, neither is.
#[test]
fn again_and_back_to_the_game() {
    let (_dir, _memory, mut shell) = managed_game("again");
    let ctx = egui::Context::default();
    assert!(!says(&drawn_text(&ctx, &mut shell, vec![]), "AGAIN"), "no game, nothing to begin again");
    assert!(drawn_text(&ctx, &mut shell, vec![]).iter().any(|(t, _)| t == "PLAY"));
    shell.stage = Some(Stage { shown: true, ..Stage::default() });
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(texts.iter().any(|(t, _)| t == "STOP") && texts.iter().any(|(t, _)| t == "AGAIN"));
    assert!(!texts.iter().any(|(t, _)| t == "PLAY" || t == "BACK TO THE GAME"), "playing: neither");
    // Held behind the file.
    shell.back_to_file();
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(texts.iter().any(|(t, _)| t == "BACK TO THE GAME"), "{texts:?}");
    assert!(!texts.iter().any(|(t, _)| t == "PLAY") && texts.iter().any(|(t, _)| t == "STOP") && texts.iter().any(|(t, _)| t == "AGAIN"));
    click(&ctx, &mut shell, at_word(&texts, "BACK TO THE GAME"));
    assert!(shell.stage.as_ref().unwrap().shown, "the game again");
    assert!(shell.take_asks().is_empty(), "shown, not begun anew");
    // AGAIN asks for a new start, from the held state too, and shows the game.
    shell.back_to_file();
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    click(&ctx, &mut shell, at_word(&texts, "AGAIN"));
    assert_eq!(shell.take_asks(), [Ask::Again]);
    assert!(shell.stage.as_ref().unwrap().shown);
}

/// While the console is folded a quiet sign says the shell wrote
/// something new (in the accent colour, a dot), and it goes once the
/// console is in view again.
#[test]
fn a_folded_console_shows_that_something_was_written() {
    let (dir, memory) = bare_game("console-news");
    let console = Console::new(dir.to_path_buf(), Start::Command("echo one; sleep 1; echo two".into()), std::sync::Arc::new(|| {}));
    let mut shell = shell_with(&dir, &memory, console);
    let ctx = egui::Context::default();
    shell.unfold_console();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while shell.console().arrivals() == 0 && std::time::Instant::now() < until {
        frame_with(&ctx, &mut shell, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!shell.console().news(), "in view: nothing new");
    shell.memory.console_folded = true;
    while !shell.console().news() && std::time::Instant::now() < until {
        frame_with(&ctx, &mut shell, vec![]);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(shell.console().news(), "written while folded");
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "CONSOLE •"));
    shell.memory.console_folded = false;
    frame_with(&ctx, &mut shell, vec![]);
    assert!(!shell.console().news(), "seen");
}

/// What is wrong with the game is a red line over whatever the main area
/// shows (a sound, nothing, HELP, the game), with TO THE LINE, SHOW and
/// COPY; it goes when the game is mended.
#[test]
fn the_games_error_shows_over_whatever_is_open() {
    let (_dir, _memory, mut shell) = managed_game("error-line");
    let ctx = egui::Context::default();
    shell.open("sounds/coin.toml");
    shell.stage = Some(Stage::default());
    frame(&ctx, &mut shell);
    assert!(!says(&drawn_text(&ctx, &mut shell, vec![]), "THE GAME STOPPED"), "all is well");
    shell.stage.as_mut().unwrap().trouble = Some("main.lua:3: attempt to index a nil value\nstack traceback:\n\t[C]: in ?".into());
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "THE GAME STOPPED: main.lua:3: attempt to index a nil value"), "over a sound: {texts:?}");
    assert!(!says(&texts, "stack traceback"), "its first line");
    assert!(says(&texts, "Something here is nil"), "in plain words under it: {texts:?}");
    assert!(["TO THE LINE", "SHOW", "COPY"].iter().all(|b| says(&texts, b)));
    // OUTPUT has it whole, the traceback too, Lua's own frames left out.
    shell.game_said(shell.stage.as_ref().unwrap().trouble.clone(), Vec::new());
    assert!(shell.below.output.text().contains("THE GAME STOPPED: main.lua:3: attempt to index a nil value\nstack traceback:") && !shell.below.output.text().contains("[C]"), "{}", shell.below.output.text());
    // Over HELP, the game and nothing.
    shell.help = true;
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "THE GAME STOPPED"), "over HELP");
    shell.help = false;
    shell.stage.as_mut().unwrap().shown = true;
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "THE GAME STOPPED"), "over the game");
    shell.stage.as_mut().unwrap().shown = false;
    shell.memory.open = None;
    shell.unload();
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "THE GAME STOPPED"), "over nothing");
    // A file that would not load, and a game that would not start.
    shell.stage.as_mut().unwrap().trouble = None;
    shell.stage.as_mut().unwrap().unloaded = Some("sounds/coin.toml would not load: LINE 2: nope".into());
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "sounds/coin.toml would not load"));
    shell.stage = None;
    shell.wont_start("conf.lua:2: unexpected symbol".into());
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "THE GAME WOULD NOT START: conf.lua:2: unexpected symbol") && says(&texts, "TO THE LINE"));
    assert!(shell.below.output.errors(5).iter().any(|l| l.text.starts_with("THE GAME WOULD NOT START") && l.at == Some(("conf.lua".into(), 2))), "and in OUTPUT");
    // SHOW: OUTPUT, the console unfolded (and there, though the settings left it out).
    shell.forms.prefs.console = false;
    let at = texts.iter().find(|(t, _)| t == "SHOW").expect("SHOW").1;
    click(&ctx, &mut shell, at);
    assert!(shell.forms.prefs.console && shell.below.output_shown && !shell.memory.console_folded);
    // TO THE LINE: the file at the line.
    let at = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, _)| t == "TO THE LINE").expect("the button").1;
    click(&ctx, &mut shell, at);
    assert_eq!(shell.opened(), Some("conf.lua"));
    // Mended: the line goes.
    shell.start_mended();
    assert!(!says(&drawn_text(&ctx, &mut shell, vec![]), "TO THE LINE"));
}

/// The text and HELP's FILTER stay where they are as the text's own
/// mistake and the game's red line come and go (at the main area's foot):
/// a click lands on the line it was aimed at (the text moved two lines
/// once).
#[test]
fn the_text_stays_put_as_mistakes_come_and_go() {
    let (dir, memory) = bare_game("stays-put");
    std::fs::write(dir.join("main.lua"), "-- the top line\nfunction on_tick() end\n").unwrap();
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    // The top of the text drawn that begins so, the rightmost such (the
    // list's own FILTER lies left of HELP's).
    let top = |shell: &mut Shell, begins: &str| -> f32 {
        let time = ctx.input(|i| i.time) + 0.1;
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), time: Some(time), ..Default::default() };
        let out = ctx.run_ui(raw, |ui| shell.ui(ui));
        let found = out.shapes.iter().filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(begins) => Some((t.pos.x, t.pos.y + t.galley.rect.min.y)),
            _ => None,
        });
        found.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_else(|| panic!("no text beginning {begins:?}")).1
    };
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let calm = top(&mut shell, "-- the top line");
    type_into_text(&ctx, &mut shell, "function (");
    assert!(buffer(&shell).code.error.is_some(), "Lua cannot read it");
    let line = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, _)| t.starts_with("LINE 3")).expect("the text's own mistake").1;
    assert!(line.y > 600.0, "at the main area's foot: {line:?}");
    assert_eq!(top(&mut shell, "-- the top line"), calm, "under the text's own mistake");
    shell.wont_start("main.lua:3: unexpected symbol near '('".into());
    frame(&ctx, &mut shell);
    let red = drawn_text(&ctx, &mut shell, vec![]).into_iter().find(|(t, _)| t.starts_with("THE GAME WOULD NOT START")).expect("the red line").1;
    assert!(red.y > 600.0, "at the main area's foot: {red:?}");
    assert_eq!(top(&mut shell, "-- the top line"), calm, "under the game's red line too");
    shell.start_mended();
    shell.help = true;
    let filter = top(&mut shell, "FILTER");
    shell.wont_start("main.lua:3: unexpected symbol near '('".into());
    assert_eq!(top(&mut shell, "FILTER"), filter, "HELP's FILTER under the game's red line");
}

/// BUILD says BUILDING… while it packs (the window goes on), makes the
/// zip in the game's own folder under `builds/`, and says where, with
/// SHOW IN FOLDER; a build that cannot says why, in red, with COPY. The
/// list does not show `builds/`.
#[test]
fn build_works_in_the_background_and_lands_in_the_games_folder() {
    let (dir, memory) = bare_game("build");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.build();
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "BUILDING…"));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while shell.bar.building.is_some() && std::time::Instant::now() < until {
        shell.tick(std::time::Instant::now());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let Some(Notice::Built(zip, said)) = &shell.bar.notice else { panic!("built") };
    let name = crate::settings::game_name(&dir);
    assert!(zip.starts_with(dir.canonicalize().unwrap().join("builds")) && zip.is_file(), "{zip:?}");
    // It says the system it runs on.
    let built = format!("BUILT FOR {}: ", crate::ide::export::system_called().to_uppercase());
    assert!(said.starts_with(&built) && said.contains(&format!("{name}-")), "{said}");
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "SHOW IN FOLDER") && says(&texts, "BUILT "), "{texts:?}");
    assert!(!shell.files.assets.iter().any(|g| g.files.iter().any(|f| f.starts_with("builds/"))), "not listed");
    assert!(!Files::names(&dir).iter().any(|f| f.starts_with("builds/")));
    // A build that cannot: `builds` is a file.
    std::fs::remove_dir_all(dir.join("builds")).unwrap();
    std::fs::write(dir.join("builds"), "in the way").unwrap();
    shell.build();
    while shell.bar.building.is_some() && std::time::Instant::now() < until {
        shell.tick(std::time::Instant::now());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(matches!(&shell.bar.notice, Some(Notice::Failed(w)) if w.starts_with("BUILD FAILED: ")), "failed");
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "BUILD FAILED") && says(&texts, "COPY"));
    assert!(shell.below.output.errors(2).iter().any(|l| l.text.starts_with("BUILD FAILED")));
}

/// `text` written into `file` from outside (the agent), its time set
/// ahead so that the next look sees it.
fn write_outside(file: &Path, text: &str) {
    std::fs::write(file, text).unwrap();
    std::fs::File::options().write(true).open(file).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(2)).unwrap();
}

/// `tools.lua` open with the user's typing in it, then changed outside
/// too: CHANGED OUTSIDE TOO shows. The user's text, and theirs.
fn asked(ctx: &egui::Context, shell: &mut Shell, dir: &Path) -> (String, &'static str) {
    shell.open("tools.lua");
    frame(ctx, shell);
    type_into_text(ctx, shell, "-- mine\n");
    let mine = buffer(shell).code.text().to_string();
    assert!(mine.contains("-- mine") && buffer(shell).unsaved());
    let theirs = "return { theirs = true }\n";
    write_outside(&dir.join("tools.lua"), theirs);
    shell.tick(later());
    assert_eq!(buffer(shell).theirs.as_deref(), Some(theirs));
    assert!(says(&drawn_text(ctx, shell, vec![]), "CHANGED OUTSIDE TOO"));
    (mine, theirs)
}

/// While CHANGED OUTSIDE TOO waits for an answer, another file chosen
/// (as OPEN, PLAY, BUILD and the rest: they save the text first) writes
/// nothing over the file and loses nothing: the bar says the text was
/// kept, DELETE waits for the answer, and the file opened again shows
/// both and asks again; KEEP MINE then saves the user's text.
#[test]
fn a_question_left_open_keeps_the_text_when_another_file_is_chosen() {
    let (dir, _memory, mut shell) = managed_game("asked-then-switched");
    let ctx = egui::Context::default();
    let (mine, theirs) = asked(&ctx, &mut shell, &dir);
    shell.open("main.lua");
    frame(&ctx, &mut shell);
    assert_eq!(std::fs::read_to_string(dir.join("tools.lua")).unwrap(), theirs, "nothing written over theirs");
    assert!(matches!(&shell.bar.notice, Some(Notice::Said(n)) if n.starts_with("tools.lua NOT SAVED")), "said");
    assert!(shell.journals().join("tools.lua").is_file(), "the text kept in its journal");
    // DELETE would take the user's text with the file: not before the answer.
    shell.delete("tools.lua");
    assert!(dir.join("tools.lua").is_file() && shell.message.as_deref().is_some_and(|m| m.contains("KEEP MINE")), "{:?}", shell.message);
    shell.open("tools.lua");
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert_eq!(buffer(&shell).code.text(), mine, "the user's text back");
    assert_eq!(buffer(&shell).theirs.as_deref(), Some(theirs), "asked again");
    assert!(says(&texts, "CHANGED OUTSIDE TOO"), "{texts:?}");
    let at = texts.iter().find(|(t, _)| t == "KEEP MINE").expect("the button").1;
    click(&ctx, &mut shell, at);
    shell.tick(later() + super::super::buffer::SAVE_AFTER * 2);
    assert_eq!(std::fs::read_to_string(dir.join("tools.lua")).unwrap(), mine, "kept and saved");
    assert!(!shell.journals().join("tools.lua").exists());
}

/// The IDE closed (or another game opened) while CHANGED OUTSIDE TOO
/// waits: opened again, the text is there with the question.
#[test]
fn a_question_left_open_keeps_the_text_when_the_ide_closes() {
    let (dir, memory, mut shell) = managed_game("asked-then-closed");
    let ctx = egui::Context::default();
    let (mine, theirs) = asked(&ctx, &mut shell, &dir);
    // What the window does as it closes.
    shell.flush();
    shell.save().unwrap();
    drop(shell);
    assert_eq!(std::fs::read_to_string(dir.join("tools.lua")).unwrap(), theirs, "nothing written over theirs");
    let mut shell = shell_on(&dir, &memory);
    shell.deleted_dir = dir.with_extension("deleted");
    let ctx = egui::Context::default();
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert_eq!(shell.opened(), Some("tools.lua"));
    assert_eq!((buffer(&shell).code.text(), buffer(&shell).theirs.as_deref()), (mine.as_str(), Some(theirs)));
    assert!(says(&texts, "CHANGED OUTSIDE TOO"), "{texts:?}");
    // TAKE THE FILE'S: the user's text let go of, by the user.
    let at = texts.iter().find(|(t, _)| t == "TAKE THE FILE'S").expect("the button").1;
    click(&ctx, &mut shell, at);
    assert_eq!(buffer(&shell).code.text(), theirs);
    assert!(!shell.journals().join("tools.lua").exists());
}

/// A sound's file that is no text says so to the agent (not "a sound
/// recording": recordings are refused).
#[test]
fn a_sound_file_that_is_no_text_is_said_so() {
    let (dir, _memory, mut shell) = managed_game("sound-not-text");
    std::fs::write(dir.join("sounds/broken.toml"), [0xff, 0xfe, 0x00]).unwrap();
    shell.rescan();
    let ctx = egui::Context::default();
    shell.open("sounds/broken.toml");
    frame(&ctx, &mut shell);
    let kind = shell.state(&ctx)["file"]["kind"].as_str().unwrap_or_default().to_string();
    assert!(kind.starts_with("a sound file that would not open as text") && !kind.contains("recording"), "{kind}");
}

/// A new song's own words say how a game plays it, and they work: the
/// line for conf.lua and the call for the code, in a game.
#[test]
fn a_new_song_says_how_a_game_plays_it() {
    let song = NEW_SONG.replace("NAME", "tune");
    crate::audio::music::parse(&song).expect("the new song parses");
    let comments: Vec<&str> = song.lines().filter_map(|l| l.strip_prefix(';')).map(str::trim).collect();
    let conf_line = comments.iter().find(|l| l.starts_with("c.audio.music =")).expect("the line for conf.lua");
    let call = comments.iter().find_map(|l| l.find("music:play(").map(|at| &l[at..])).expect("the call");
    let call = &call[..=call.find(')').expect("the call closed")];
    let dir = crate::scratch::Scratch::new("shell-new-song");
    let base = include_str!("../../../templates/empty/conf.lua");
    let at = base.rfind("end").expect("conf ends");
    std::fs::write(dir.join("conf.lua"), format!("{}  {conf_line}\n{}", &base[..at], &base[at..])).unwrap();
    for model in ["hero.vvx", "hero2.vvx"] {
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/empty").join(model), dir.join(model)).unwrap();
    }
    std::fs::write(dir.join("main.lua"), format!("function on_level_start(how)\n  {call}\nend\nfunction on_tick()\n  world.state.song = music.song\nend\n")).unwrap();
    std::fs::create_dir_all(dir.join("music")).unwrap();
    std::fs::write(dir.join("music/tune.mml"), &song).unwrap();
    let mut game = crate::session::Session::<crate::Voxcade>::load(&dir).unwrap();
    for _ in 0..30 {
        game.step(&crate::input::Input::default());
    }
    assert!(game.trouble().is_none(), "{call}: {:?}", game.trouble());
    use crate::game::Game;
    let state = game.game.inspect().to_string();
    assert!(state.contains("\"song\":\"tune\""), "{state}");
}

/// A key with modifiers, down and up.
fn chord(ctx: &egui::Context, shell: &mut Shell, key: egui::Key, modifiers: egui::Modifiers) {
    let event = |pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
    frame_with(ctx, shell, vec![event(true)]);
    frame_with(ctx, shell, vec![event(false)]);
}

/// A text with a few gems, open in the main area.
fn gems(name: &str) -> (crate::scratch::Scratch, Shell, egui::Context) {
    let (dir, memory) = bare_game(name);
    std::fs::write(dir.join("main.lua"), "-- a gem\nfunction on_tick()\n  local Gem = gem\nend\n").unwrap();
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("main.lua");
    shell.back_to_file();
    for _ in 0..3 {
        frame_with(&ctx, &mut shell, vec![]);
    }
    (dir, shell, ctx)
}

/// Ctrl+F shows the find row with the keys in its field: the word typed
/// there (not into the text) is counted and marked, Enter and F3 go on
/// round the end, Shift+Enter back, MATCH CASE counts exactly; Escape
/// puts the row away and gives the text the keys again.
#[test]
fn ctrl_f_finds_in_the_open_text() {
    let (_dir, mut shell, ctx) = gems("find");
    let before = buffer(&shell).code.text().to_string();
    chord(&ctx, &mut shell, egui::Key::F, egui::Modifiers::COMMAND);
    assert!(shell.find.shown, "Ctrl+F shows the row");
    frame_with(&ctx, &mut shell, vec![]);
    assert!(ctx.memory(|m| m.has_focus(super::super::find::word_id())), "with the keys in its field");
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("gem".into())]);
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(buffer(&shell).code.text(), before, "typed into the field, not the text");
    assert_eq!(shell.find.count(), "1 OF 3");
    assert!(buffer(&shell).code.marking.as_ref().is_some_and(|(w, case, _)| w == "gem" && !case), "marked in the text");
    key(&ctx, &mut shell, egui::Key::Enter);
    assert_eq!(shell.find.count(), "2 OF 3", "Enter: the next");
    assert!(ctx.memory(|m| m.has_focus(super::super::find::word_id())), "the field keeps the keys");
    key(&ctx, &mut shell, egui::Key::F3);
    key(&ctx, &mut shell, egui::Key::F3);
    assert_eq!(shell.find.count(), "1 OF 3", "F3 round the end");
    chord(&ctx, &mut shell, egui::Key::Enter, egui::Modifiers::SHIFT);
    assert_eq!(shell.find.count(), "3 OF 3", "Shift+Enter back round the start");
    // The text's cursor after the current one.
    let cursor = egui::TextEdit::load_state(&ctx, shell.code_id().unwrap().1).and_then(|s| s.cursor.char_range()).unwrap();
    assert_eq!(cursor.primary.index.0, 45);
    shell.find.match_case = true;
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(shell.find.count(), "2 OF 2", "MATCH CASE: the Gem not counted, the current one kept");
    key(&ctx, &mut shell, egui::Key::Escape);
    frame_with(&ctx, &mut shell, vec![]);
    assert!(!shell.find.shown, "Escape puts it away");
    assert!(buffer(&shell).code.marking.is_none(), "no marks left");
    assert!(ctx.memory(|m| m.has_focus(shell.code_id().unwrap().1)), "the text has the keys again");
    assert_eq!(buffer(&shell).code.text(), before);
}

/// REPLACE is one step of the text's undo, REPLACE ALL one step whole;
/// Ctrl+H shows the replace field.
#[test]
fn replacing_is_one_step_back() {
    let (_dir, mut shell, ctx) = gems("replace");
    let first = buffer(&shell).code.text().to_string();
    let id = shell.code_id().unwrap().1;
    chord(&ctx, &mut shell, egui::Key::H, egui::Modifiers::COMMAND);
    assert!(shell.find.shown && shell.find.replacing, "Ctrl+H: the replace field too");
    shell.find.word = "gem".into();
    shell.find.with = "jewel".into();
    frame_with(&ctx, &mut shell, vec![]);
    let at = button_in_main(&ctx, &mut shell, "REPLACE");
    click(&ctx, &mut shell, at);
    assert_eq!(buffer(&shell).code.text(), first.replacen("gem", "jewel", 1));
    assert_eq!(shell.find.count(), "1 OF 2", "on to the next");
    let back = |shell: &mut Shell| {
        let Some(Shown::Code(b)) = &mut shell.shown else { panic!("no text open") };
        assert!(b.code.go_back(&ctx, id), "a step to go back");
        b.code.text().to_string()
    };
    assert_eq!(back(&mut shell), first, "one step back");
    let at = button_in_main(&ctx, &mut shell, "REPLACE ALL");
    click(&ctx, &mut shell, at);
    assert_eq!(buffer(&shell).code.text(), "-- a jewel\nfunction on_tick()\n  local jewel = jewel\nend\n");
    assert!(buffer(&shell).unsaved(), "saved as typing is");
    assert_eq!(shell.find.count(), "NO MATCHES");
    assert_eq!(back(&mut shell), first, "REPLACE ALL: one step back whole");
}

/// Ctrl+Shift+F (or SEARCH) shows the search across the game in the
/// list's place: the word typed there finds the lines of the game's
/// texts (not what its .gitignore ignores); a line clicked opens its
/// file there, the word found current in the find row; Escape in the
/// field shows the list again.
#[test]
fn the_project_search_opens_the_line_found() {
    let (dir, mut shell, ctx) = gems("search");
    std::fs::write(dir.join("conf.lua"), "function conf(c)\n  c.world.size = { 64, 64, 16 }\n  c.player.spawn = { 32, 32 }\n  c.actions = { \"jump\" }\n  -- no gem here\nend\n").unwrap();
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    std::fs::write(dir.join("notes/gem.lua"), "gem\n").unwrap();
    std::fs::write(dir.join(".gitignore"), "notes/\n").unwrap();
    chord(&ctx, &mut shell, egui::Key::F, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
    assert!(shell.search.shown && !shell.find.shown, "Ctrl+Shift+F: the search, not the row");
    frame_with(&ctx, &mut shell, vec![]);
    assert!(ctx.memory(|m| m.has_focus(super::super::find::search_id())), "with the keys");
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("GEM".into())]);
    shell.search.wait(&dir, &ctx);
    frame_with(&ctx, &mut shell, vec![]);
    let places: Vec<(&str, usize)> = shell.search.hits.iter().map(|h| (h.file.as_str(), h.line)).collect();
    assert_eq!(places, [("conf.lua", 5), ("main.lua", 1), ("main.lua", 3)]);
    // The panel wider while it searches (the list's is 250): a hit shows
    // more of its line.
    // (A hit's row begins with its line number, right-aligned; CLOSE stands
    // at the panel's right edge.)
    let close = drawn_rects(&ctx, &mut shell, egui::vec2(1280.0, 720.0)).into_iter().find(|(t, _)| t == "CLOSE").expect("CLOSE").1;
    assert!(close.right() > 340.0, "{close:?}");
    let hit = |t: &str| t.starts_with(' ') && t.trim_start().starts_with(|c: char| c.is_ascii_digit());
    let hits = |ctx: &egui::Context, shell: &mut Shell| drawn_rects(ctx, shell, egui::vec2(1280.0, 720.0)).into_iter().filter(|(t, r)| r.left() < close.right() && hit(t)).map(|(_, r)| r).collect::<Vec<_>>();
    let row = hits(&ctx, &mut shell)[2];
    click(&ctx, &mut shell, row.center());
    assert_eq!(shell.opened(), Some("main.lua"));
    assert!(shell.find.shown && shell.find.word == "GEM");
    assert_eq!(shell.find.count(), "2 OF 3", "the first on the line clicked current");
    assert!(shell.search.shown, "the search stays beside the file");
    let row = hits(&ctx, &mut shell)[0];
    click(&ctx, &mut shell, row.center());
    assert_eq!(shell.opened(), Some("conf.lua"));
    assert_eq!(shell.find.count(), "1 OF 1");
    // Escape in its field: the list again.
    shell.search.open(None);
    frame_with(&ctx, &mut shell, vec![]);
    key(&ctx, &mut shell, egui::Key::Escape);
    assert!(!shell.search.shown, "Escape shows the list again");
}

/// A frame at `size` and the texts it drew with the room each takes.
fn drawn_rects(ctx: &egui::Context, shell: &mut Shell, size: egui::Vec2) -> Vec<(String, egui::Rect)> {
    let time = ctx.input(|i| i.time) + 0.1;
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(time), ..Default::default() };
    let out = ctx.run_ui(raw, |ui| shell.ui(ui));
    out.shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            _ => None,
        })
        .collect()
}

/// The button with `word` in the main area (right of the list), by where it was drawn.
fn button_in_main(ctx: &egui::Context, shell: &mut Shell, word: &str) -> egui::Pos2 {
    drawn_text(ctx, shell, vec![]).into_iter().find(|(t, at)| t == word && at.x > 300.0).unwrap_or_else(|| panic!("no button {word}")).1
}

/// The row over an open file never runs into its buttons: in a narrow
/// window the line of facts is cut with "…" and ends left of SAVED (a
/// sound, a song, a script, a model), in a wide one it is whole.
#[test]
fn the_row_over_a_file_leaves_its_buttons_their_room() {
    let (dir, _, mut shell) = managed_game("header-row");
    std::fs::write(dir.join("sounds/coin.toml"), "wave = \"triangle\"\nfreq = 880\nhold = 0.04\ndecay = 0.16\nsweep = -12\njump = 7\njump_at = 0.05\n").unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    let mut widths = Vec::new();
    for (file, facts) in [("sounds/coin.toml", "0.2"), ("music/tune.mml", "TUNE"), ("hero.vvx", "MODEL"), ("main.lua", "")] {
        shell.open(file);
        for width in [860.0, 1280.0, 1920.0] {
            let size = egui::vec2(width, 720.0);
            drawn_rects(&ctx, &mut shell, size);
            let texts = drawn_rects(&ctx, &mut shell, size);
            let in_main: Vec<_> = texts.iter().filter(|(_, r)| r.min.x > 250.0 && r.min.y < 110.0).collect();
            let name = in_main.iter().find(|(t, _)| t == file).unwrap_or_else(|| panic!("{file} at {width}: {in_main:?}")).1;
            let buttons_from = in_main.iter().filter(|(t, _)| ["RENAME", "DELETE", "SAVED", "FIND", "EDIT", "TEXT", "PLAY SONG", "PLAY SOUND"].contains(&t.as_str())).map(|(_, r)| r.min.x).fold(f32::MAX, f32::min);
            assert!(name.max.x <= buttons_from, "{file} at {width}: the path runs into the buttons");
            if let Some((line, r)) = in_main.iter().find(|(t, _)| !facts.is_empty() && t.starts_with(facts) && t != file) {
                assert!(r.max.x <= buttons_from, "{file} at {width}: {line:?} runs into the buttons");
                widths.push((file, width, r.width()));
            }
        }
    }
    // The sound's long line is cut in the narrow window, whole in the wide one.
    let of = |w: f32| widths.iter().find(|(f, width, _)| *f == "sounds/coin.toml" && *width == w).map(|x| x.2).unwrap();
    assert!(of(860.0) < of(1920.0), "{widths:?}");
}

/// TEXT on a model shows its text and PICTURE brings the picture back: the
/// button unloads the file in the middle of the frame, and nothing below it
/// may expect what was loaded.
#[test]
fn a_model_goes_to_its_text_and_back() {
    let (_dir, _, mut shell) = managed_game("model-text");
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("hero.vvx");
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    assert!(shell.pictures.preview.is_some() && !matches!(shell.shown, Some(Shown::Code(_))), "the picture first");
    let at = button_in_main(&ctx, &mut shell, "TEXT");
    click(&ctx, &mut shell, at);
    assert!(shell.pictures.model_text && matches!(shell.shown, Some(Shown::Code(_))), "the text shows");
    assert!(shell.pictures.preview.is_none());
    let at = button_in_main(&ctx, &mut shell, "PICTURE");
    click(&ctx, &mut shell, at);
    assert!(!shell.pictures.model_text && !matches!(shell.shown, Some(Shown::Code(_))) && shell.pictures.preview.is_some(), "the picture is back");
}

/// A level's line SEARCH found opens in the level's text at that line
/// (it opened the picture, where the word cannot be marked), read by the
/// level's reader after every change, its mistake "LINE n: why"; PICTURE
/// brings the picture back. A map is text to change always.
#[test]
fn a_level_found_by_search_opens_as_its_text() {
    let (dir, memory) = sound_game("level-text");
    std::fs::create_dir_all(dir.join("levels")).unwrap();
    std::fs::write(dir.join("levels/01.toml"), "format = \"voxcade level 1\"\nsize = [40, 40, 20]\n\n[[place]]\nname = \"gem_spot\"\nat = [4, 4, 0]\n").unwrap();
    std::fs::write(dir.join("map.toml"), "format = \"voxcade map 1\"\n# gem\n").unwrap();
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    let (hits, _) = crate::ide::find::search(&dir, "gem_spot", false);
    assert_eq!(hits.iter().map(|h| (h.file.as_str(), h.line)).collect::<Vec<_>>(), [("levels/01.toml", 5)]);
    shell.go_to_hit("levels/01.toml", 5);
    frame(&ctx, &mut shell);
    frame(&ctx, &mut shell);
    let Some(Shown::Code(b)) = &mut shell.shown else { panic!("the level's text") };
    assert!(b.code.error.is_none() && b.code.model.as_deref().is_some_and(|l| l.contains("1 place")), "{:?}", b.code.model);
    b.code.set_text(b.code.text().replace("size = [40, 40, 20]", "size = [40, 40"));
    b.code.check();
    assert!(b.code.error.as_ref().is_some_and(|(line, _)| *line > 0), "a mistake with its line: {:?}", b.code.error);
    b.code.set_text(b.code.text().replace("size = [40, 40", "size = [40, 40, 20]"));
    b.code.check();
    let at = button_in_main(&ctx, &mut shell, "PICTURE");
    click(&ctx, &mut shell, at);
    frame(&ctx, &mut shell);
    assert!(!shell.pictures.model_text && shell.pictures.preview.is_some(), "the picture is back");
    shell.open("map.toml");
    frame(&ctx, &mut shell);
    assert!(matches!(&shell.shown, Some(Shown::Code(b)) if b.code.error.as_ref().is_some_and(|(_, why)| why.contains("size"))), "the map's text to change, read by the map's reader");
}

/// The other buttons that change what is shown in the middle of a frame:
/// PLAY SCENARIO asks for the game and leaves the text, MAKE IT YOURS makes
/// the file and opens it as text.
#[test]
fn buttons_that_change_what_is_shown_leave_a_whole_frame() {
    let (dir, _, shell) = managed_game("mid-frame");
    let mut shell = shell.with_sounds(crate::audio::core_sounds());
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    shell.open("scenarios/late.lua");
    frame(&ctx, &mut shell);
    let at = button_in_main(&ctx, &mut shell, "PLAY SCENARIO");
    click(&ctx, &mut shell, at);
    assert!(shell.take_asks().iter().any(|a| matches!(a, Ask::Play(Some(n)) if n == "late")));
    shell.sound.builtin = Some("explosion");
    frame(&ctx, &mut shell);
    let at = button_in_main(&ctx, &mut shell, "MAKE IT YOURS");
    click(&ctx, &mut shell, at);
    assert!(dir.join("sounds/explosion.toml").exists() && matches!(shell.shown, Some(Shown::Code(_))));
}

/// A game with models in a few folders and cases.
fn filtered_game(name: &str) -> (crate::scratch::Scratch, Shell, egui::Context) {
    let (dir, memory) = bare_game(name);
    std::fs::create_dir_all(dir.join("props")).unwrap();
    for model in ["props/apple.vvx", "Zebra.vvx", "hero10.vvx", "hero2.vvx", "bat.vvx"] {
        crate::editor::frames::ModelFile::begun(&dir.join(model)).save().unwrap();
    }
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    frame(&ctx, &mut shell);
    (dir, shell, ctx)
}

/// What a frame of the list shows, top to bottom (below the filter field).
fn list_words(ctx: &egui::Context, shell: &mut Shell) -> Vec<String> {
    let mut words: Vec<(String, egui::Rect)> = drawn_rects(ctx, shell, egui::vec2(1280.0, 720.0)).into_iter().filter(|(t, r)| t != "+" && r.left() < 250.0 && r.top() > 85.0).collect();
    words.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    words.into_iter().map(|(t, _)| t).collect()
}

/// A heading's rows read in the order of what they show: the name, any
/// case, numbers as numbers, a file in a folder by its name.
#[test]
fn a_headings_rows_are_in_the_order_of_their_names() {
    let (_dir, mut shell, ctx) = filtered_game("list-order");
    let words = list_words(&ctx, &mut shell);
    let models: Vec<&str> = words.iter().map(String::as_str).skip_while(|w| !w.starts_with("MODELS")).skip(1).take(5).collect();
    assert_eq!(models, ["apple.vvx", "bat.vvx", "hero2.vvx", "hero10.vvx", "Zebra.vvx"]);
}

/// A filter shows the rows whose names hold the text, each heading counting
/// them and the others away; NOTHING FOUND when there is none; cleared, the
/// list and the folds are as they were, a heading folded stays folded.
#[test]
fn the_filter_shows_the_names_that_match_and_leaves_the_folds() {
    let (_dir, mut shell, ctx) = filtered_game("list-filter");
    // MODELS folded by a click on its heading.
    let at = heading(&ctx, &mut shell, "MODELS").1.center();
    click(&ctx, &mut shell, at);
    let before = list_words(&ctx, &mut shell);
    assert!(before.iter().any(|w| w == "MODELS (5)") && !before.iter().any(|w| w == "bat.vvx"), "{before:?}");
    shell.show_filter("HERO");
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(list_words(&ctx, &mut shell), ["MODELS (2)", "hero2.vvx", "hero10.vvx"], "a folded heading opens, matching ignores case");
    shell.show_filter("props");
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(list_words(&ctx, &mut shell), ["MODELS (1)", "apple.vvx"], "the folder's name matches too");
    shell.show_filter("zzzz");
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(list_words(&ctx, &mut shell), ["NOTHING FOUND"]);
    shell.show_filter("");
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(list_words(&ctx, &mut shell), before, "cleared: the list and its folds as they were");
}

/// Ctrl+P gives the field the keys, typing filters, Enter opens the first
/// row left and Escape clears the text.
#[test]
fn ctrl_p_filters_and_enter_opens_the_first_row() {
    let (_dir, mut shell, ctx) = filtered_game("list-keys");
    chord(&ctx, &mut shell, egui::Key::P, egui::Modifiers::COMMAND);
    assert!(ctx.memory(|m| m.has_focus(super::list::filter_id())), "Ctrl+P: the field has the keys");
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("hero".into())]);
    assert_eq!(shell.filter.text, "hero");
    key(&ctx, &mut shell, egui::Key::Enter);
    assert_eq!(shell.opened(), Some("hero2.vvx"), "the first row shown");
    chord(&ctx, &mut shell, egui::Key::P, egui::Modifiers::COMMAND);
    key(&ctx, &mut shell, egui::Key::Escape);
    assert_eq!(shell.filter.text, "", "Escape clears it");
}

/// A plus while a filter is set makes its file shown: the filter goes.
#[test]
fn a_file_made_while_filtering_shows() {
    let (_dir, mut shell, ctx) = filtered_game("list-plus");
    shell.show_filter("hero");
    frame_with(&ctx, &mut shell, vec![]);
    click_plus(&ctx, &mut shell, "MODELS");
    assert_eq!(shell.filter.text, "", "the filter goes with the plus");
    assert!(shell.managing.naming.as_ref().is_some_and(|n| n.sort == "Models"));
}

/// A JAM between two IDEs on this machine (iroh without a relay): HOST JAM
/// on a folder that cannot go into one names why; on one that can, a guest
/// joins by the ticket, is let in by its signs, and its window is asked
/// to open its copy; what each has open shows in the other's list.
#[test]
fn two_ides_make_a_jam() {
    let root = crate::scratch::Scratch::new("shell-jam");
    let (host_dir, host_memory) = bare_game("jam-host");
    let (guest_dir, guest_memory) = bare_game("jam-guest");
    let here = |name: &str| {
        let at = root.join(name);
        (crate::jam::Places { store: crate::files::Store::at(&at.join("store")), book: at.join("book.toml"), projects: at.join("projects"), system_trash: false, aside: at.join("aside") }, crate::net::quic::Reach::Direct)
    };
    let ctx = egui::Context::default();
    let mut host = shell_on(&host_dir, &host_memory);
    host.jam.here = Some(here("host"));
    // A name Windows keeps for itself stands in the way.
    std::fs::write(host_dir.join("nul.lua"), "").unwrap();
    host.host_jam();
    assert!(host.jam.jam.is_none() && host.jam.problems.iter().any(|p| p.contains("NUL")), "{:?}", host.jam.problems);
    std::fs::remove_file(host_dir.join("nul.lua")).unwrap();
    std::fs::write(host_dir.join("hero.vvx"), "voxcade model 1\nsize = [1, 1, 1]\n").unwrap();
    host.host_jam();
    assert!(host.jam.jam.is_some(), "{:?}", host.jam.problems);
    let mut guest = shell_on(&guest_dir, &guest_memory);
    guest.jam.here = Some(here("guest"));
    let pump = |shells: &mut [&mut Shell], done: &mut dyn FnMut(&mut [&mut Shell]) -> bool| {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while std::time::Instant::now() < limit {
            for s in shells.iter_mut() {
                s.tick(std::time::Instant::now());
                frame(&ctx, s);
            }
            if done(shells) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        false
    };
    assert!(pump(&mut [&mut host], &mut |s| s[0].jam.jam.as_ref().is_some_and(|j| j.ticket().is_some())));
    guest.jam.joining = host.jam.jam.as_ref().unwrap().ticket().unwrap().to_string();
    guest.join_jam();
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| s[0].jam.jam.as_ref().unwrap().knocking().iter().any(|(k, _)| k.name.is_some()) && s[1].jam.jam.as_ref().unwrap().signs().is_some()));
    let (knock, signs) = host.jam.jam.as_ref().unwrap().knocking()[0].clone();
    assert_eq!(Some(signs.as_str()), guest.jam.jam.as_ref().unwrap().signs());
    host.jam.jam.as_mut().unwrap().let_in(knock.peer);
    let copy = root.join("guest/projects").join(host_dir.file_name().unwrap());
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| s[1].take_asks().contains(&Ask::Project(Wish::Open(copy.clone())))));
    assert!(copy.join("main.lua").is_file() && copy.join("conf.lua").is_file());
    // The window opens the copy: a shell on it, the JAM handed over.
    let jam = guest.take_jam();
    let mut guest = shell_on(&copy, &guest_memory).with_jam(jam, std::sync::Arc::new(|| {}));
    host.open("conf.lua");
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| s[1].jam_marks().get("conf.lua").is_some_and(|m| m == &[crate::gui::ACCENT]) && s[0].jam_marks().contains_key("main.lua")));
    // The code together: both have main.lua open; what the guest types
    // shows in the host's text and goes to the host's disk, not by the
    // host's buffer; the guest's undo takes back its own alone.
    host.open("main.lua");
    guest.open("main.lua");
    let code = |s: &Shell| match &s.shown {
        Some(Shown::Code(b)) => b.code.text().to_string(),
        _ => String::new(),
    };
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| code(s[1]) == code(s[0]) && !code(s[0]).is_empty()));
    let typed = |s: &mut Shell, text: &str| {
        if let Some(Shown::Code(b)) = &mut s.shown {
            let t = format!("{}{text}", b.code.text());
            b.code.set_text(t);
        }
    };
    typed(&mut guest, "-- the guest's\n");
    typed(&mut host, "-- the host's\n");
    let met = pump(&mut [&mut host, &mut guest], &mut |s| code(s[0]) == code(s[1]) && code(s[0]).contains("the guest's") && code(s[0]).contains("the host's"));
    assert!(met, "host {:?}\nguest {:?}\nhost jam {:?}\nguest jam {:?}", code(&host), code(&guest), host.jam.jam.as_ref().unwrap().view("main.lua"), guest.jam.jam.as_ref().unwrap().view("main.lua"));
    assert!(matches!(&host.shown, Some(Shown::Code(b)) if b.shared && !b.unsaved()));
    assert!(pump(&mut [&mut host, &mut guest], &mut |_| std::fs::read_to_string(host_dir.join("main.lua")).is_ok_and(|t| t.contains("the guest's"))));
    assert!(guest.jam_step(false));
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| !code(s[0]).contains("the guest's") && code(s[0]).contains("the host's") && code(s[0]) == code(s[1])));
    // The guest opens the model's editor: asked, it opens once held; the
    // host's own EDIT is told it is the guest's, and the host's text of it
    // is read only meanwhile.
    assert!(!guest.jam_may_edit("hero.vvx", &["hero.vvx".to_string()]));
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| s[1].take_edits().contains(&"hero.vvx".to_string())));
    assert!(!host.jam_may_edit("hero.vvx", &["hero.vvx".to_string()]));
    assert!(host.message.as_deref().is_some_and(|m| m.contains("EDITS HERO.VVX")), "{:?}", host.message);
    host.open("hero.vvx");
    host.model_as_text();
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| matches!(&s[0].shown, Some(Shown::Code(b)) if b.code.read_only)));
    guest.jam_unlock(&["hero.vvx".to_string()]);
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| matches!(&s[0].shown, Some(Shown::Code(b)) if !b.code.read_only)));
    assert!(host.jam_may_edit("hero.vvx", &["hero.vvx".to_string()]), "the host's now");
    host.jam_unlock(&["hero.vvx".to_string()]);
    host.open("main.lua");
    // The host ends it; the guest hears so.
    host.jam.jam.as_mut().unwrap().leave();
    let ended = pump(&mut [&mut host, &mut guest], &mut |s| s[1].jam.jam.is_none() && s[0].jam.jam.is_none());
    assert!(ended, "host {:?} guest {:?} {:?}", host.jam.jam.is_some(), guest.jam.jam.as_ref().map(|j| (j.standing().cloned(), j.reconnecting(), j.over())), guest.below.output.text());
    assert!(guest.jam.over.as_deref().is_some_and(|w| w.contains("ended")), "{:?}", guest.jam.over);
    // Each buffer saves itself again.
    assert!(pump(&mut [&mut host, &mut guest], &mut |s| s.iter().all(|s| matches!(&s.shown, Some(Shown::Code(b)) if !b.shared))));
}

/// HELP opens on the course's first lesson; Ctrl+F gives its filter the
/// keys (not the file list's or a find row's), what is typed leaves only
/// the pages that hold it, a text nowhere says NOTHING FOUND, Escape
/// clears it; the page shown is remembered, so HELP opens there next time.
#[test]
fn helps_filter_takes_ctrl_f_and_its_page_is_remembered() {
    let (dir, memory) = bare_game("help-filter");
    let mut shell = shell_on(&dir, &memory);
    let ctx = egui::Context::default();
    shell.help = true;
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert_eq!(shell.help_view.page, crate::ide::help::Page::Lesson(0));
    assert!(says(&texts, "YOUR FIRST GAME") && says(&texts, "1 MAKE IT AND PLAY IT") && says(&texts, "REFERENCE"), "{texts:?}");
    let ctrl_f = |pressed| egui::Event::Key { key: egui::Key::F, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
    frame_with(&ctx, &mut shell, vec![ctrl_f(true), ctrl_f(false)]);
    frame_with(&ctx, &mut shell, vec![]);
    assert_eq!(ctx.memory(|m| m.focused()), Some(crate::ide::help::filter_id()), "Ctrl+F: HELP's filter");
    assert!(!shell.find.shown, "no find row over HELP");
    frame_with(&ctx, &mut shell, vec![egui::Event::Text("drum machine".into())]);
    let texts = drawn_text(&ctx, &mut shell, vec![]);
    assert!(says(&texts, "A DRUM MACHINE") && !says(&texts, "THE HANDLERS") && !says(&texts, "2 CHANGE THE LEVEL"), "{texts:?}");
    // Chosen there, the page is the one HELP keeps.
    let at = texts.iter().filter(|(t, _)| t == "A DRUM MACHINE").map(|(_, p)| *p).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click(&ctx, &mut shell, at);
    assert_eq!(shell.help_view.page, crate::ide::help::place("A DRUM MACHINE"));
    shell.help_view.filter.text = "zqxjzqxj".into();
    assert!(says(&drawn_text(&ctx, &mut shell, vec![]), "NOTHING FOUND"));
    let input = texts.iter().find(|(t, _)| t == "drum machine").map(|(_, p)| *p).unwrap();
    click(&ctx, &mut shell, input);
    key(&ctx, &mut shell, egui::Key::Escape);
    assert!(shell.help_view.filter.text.is_empty(), "Escape clears it");
    shell.save().unwrap();
    let again = shell_on(&dir, &memory);
    assert_eq!(again.help_view.page, crate::ide::help::place("A DRUM MACHINE"), "HELP opens where it was left");
}
