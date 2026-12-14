//! Games to play and to work on: OPEN and NEW in the bar beside the game's
//! name, NEW's form, and the launcher (the program started without a
//! game, `StartPage`): the games that come with the program and the
//! user's own, each to PLAY or to EDIT, and the line about new versions
//! (`crate::update`). They share the games opened last and the projects
//! folder (`prefs.rs`); NEW begins a game from a template (`templates.rs`)
//! in the projects folder.

use std::path::{Path, PathBuf};

use egui::{RichText, TextStyle};

use std::sync::mpsc;

use crate::gui::{ACCENT, ERROR, GROUND, PANEL, QUIET, TEXT};
use crate::update::{self, Release};

use super::prefs::Prefs;
use super::templates::{self, TEMPLATES};

/// What the user chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// A game's folder, to open.
    Open(PathBuf),
    /// The system's folder dialog, to pick a game's folder.
    Browse,
    /// The system's folder dialog, to pick where NEW puts games.
    BrowseProjects,
    /// A game made for another Voxcade, to bring up to date (`wizard`),
    /// then to play (PLAY) or to open.
    Upgrade(PathBuf, bool),
}

/// Whether `dir` holds a game (its `conf.lua`).
pub fn is_game(dir: &Path) -> bool {
    dir.join("conf.lua").is_file()
}

/// How many folders below a folder that is no game its games are looked for.
const SEARCH_DEPTH: usize = 3;

/// Folders no search for games goes into, whatever the `.gitignore` says
/// (hidden ones too).
const NOT_SEARCHED: [&str; 4] = ["target", "node_modules", "shots", "builds"];

/// The games below `folder`: folders with a `conf.lua` up to
/// `SEARCH_DEPTH` levels down, by their paths. Hidden folders, `NOT_SEARCHED`
/// and what the `.gitignore` files ignore are skipped, and a game's own
/// folders are not searched.
pub fn find_games(folder: &Path) -> Vec<PathBuf> {
    let root = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    let mut found = Vec::new();
    super::files::walk(&root, &mut |e| {
        if !e.is_dir || NOT_SEARCHED.contains(&e.name) || e.ignored {
            return false;
        }
        let dir = root.join(e.path);
        let game = is_game(&dir);
        if game {
            found.push(dir);
        }
        !game && e.depth + 1 < SEARCH_DEPTH
    });
    found.sort();
    found
}

/// What opening a folder comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Opening {
    /// The folder is a game.
    Here,
    /// It is not, but one game lies below it: that one.
    Only(PathBuf),
    /// Several games lie below it, to choose from.
    Several(Vec<PathBuf>),
    /// No game at all.
    Nothing,
}

/// What opening `folder` comes to (`find_games` when it is no game).
pub fn opening(folder: &Path) -> Opening {
    if is_game(folder) {
        return Opening::Here;
    }
    let mut games = find_games(folder);
    match games.len() {
        0 => Opening::Nothing,
        1 => Opening::Only(games.remove(0)),
        _ => Opening::Several(games),
    }
}

/// The games opened last (but `current`), as rows under their heading;
/// the folder of the one chosen.
pub fn recent(ui: &mut egui::Ui, prefs: &Prefs, current: Option<&Path>) -> Option<PathBuf> {
    let recent = prefs.recent_games(current);
    if recent.is_empty() {
        return None;
    }
    let mut chosen = None;
    ui.label(RichText::new("OPENED LAST").small().color(QUIET));
    for r in recent {
        let path = r.dir.display().to_string();
        if crate::gui::row(ui, &r.title, TextStyle::Body, TEXT, false, Some(&short(&r.dir))).on_hover_text(&path).clicked() {
            chosen = Some(r.dir.clone());
        }
    }
    chosen
}

/// `dir` short: its last two folders.
fn short(dir: &Path) -> String {
    let parts: Vec<_> = dir.components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    format!("…/{}", parts.into_iter().rev().collect::<Vec<_>>().join("/"))
}

/// NEW's form while it is open: the game's name and its template.
pub struct NewGame {
    name: String,
    template: usize,
    /// The tick: the game's notes for the agent go into it (ticked at
    /// first when the settings show the console and the agent's program
    /// is on this machine).
    notes: bool,
    trouble: Option<String>,
}

/// What came of NEW's form this frame.
#[derive(Debug, PartialEq, Eq)]
pub enum Form {
    Open,
    Cancelled,
    /// The new game's folder, and what to say of it in its OUTPUT
    /// (`templates::Begun::said`).
    Created(PathBuf, Option<String>),
}

impl NewGame {
    /// The form as the settings leave it; `found`: whether the agent's
    /// program is on this machine.
    pub fn new(prefs: &Prefs, found: bool) -> Self {
        Self { name: String::new(), template: 0, notes: prefs.console && found, trouble: None }
    }

    /// The form as the settings leave it, the agent's program looked for
    /// on this machine (`claude::Finder`).
    fn looking(prefs: &Prefs) -> Self {
        Self::new(prefs, super::claude::Finder::system().finds(prefs.agent.program()))
    }

    /// The form over everything; the new game goes into `projects`, with
    /// the agent's notes if ticked (the agent the settings name).
    pub fn ui(&mut self, ctx: &egui::Context, projects: &Path, prefs: &Prefs) -> Form {
        let mut form = Form::Open;
        let modal = egui::Modal::new(egui::Id::unique("new game")).frame(egui::Frame::popup(&ctx.global_style()).fill(crate::gui::PANEL).inner_margin(egui::Margin::same(20))).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new("NEW GAME").color(ACCENT));
            ui.add_space(10.0);
            ui.label(RichText::new("NAME").small().color(QUIET));
            let field = ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("My Game").desired_width(f32::INFINITY));
            field.request_focus();
            let folder = if self.name.trim().is_empty() { projects.display().to_string() } else { templates::folder_for(projects, &self.name).display().to_string() };
            ui.label(RichText::new(format!("in {folder}")).small().color(QUIET));
            ui.add_space(10.0);
            ui.label(RichText::new("TEMPLATE").small().color(QUIET));
            // What each is, under its name: the circle alone on the left.
            let indent = (ui.spacing().icon_width + ui.spacing().icon_spacing) as i8;
            for (i, t) in TEMPLATES.iter().enumerate() {
                // Its size beside its name, quiet: how much there is to read.
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.template, i, t.name);
                    ui.label(RichText::new(t.size_label()).small().color(QUIET));
                });
                egui::Frame::new().inner_margin(egui::Margin { left: indent, ..egui::Margin::ZERO }).show(ui, |ui| ui.label(RichText::new(t.about).small().color(QUIET)));
                ui.add_space(4.0);
            }
            ui.checkbox(&mut self.notes, format!("WITH {}", prefs.agent.name())).on_hover_text(format!(
                "Puts a file {} into the game, with the game's own notes for {}: what it is, what was decided, how you work on it. Nothing in Voxcade needs it.",
                prefs.agent.notes_file(),
                prefs.agent.called()
            ));
            if let Some(trouble) = &self.trouble {
                ui.add_space(6.0);
                ui.label(RichText::new(trouble).color(ERROR));
            }
            ui.add_space(10.0);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                if ui.button("CREATE").clicked() || enter {
                    match templates::create(&TEMPLATES[self.template], projects, &self.name, self.notes.then_some(prefs.agent)) {
                        Ok(begun) => form = Form::Created(begun.dir, begun.said),
                        Err(e) => self.trouble = Some(format!("{e:#}")),
                    }
                }
                if ui.button("CANCEL").clicked() {
                    form = Form::Cancelled;
                }
            });
        });
        if form == Form::Open && modal.should_close() {
            form = Form::Cancelled;
        }
        form
    }
}

/// A game the launcher lists.
struct Entry {
    dir: PathBuf,
    title: String,
    /// Its picture (`cover.png` in its folder, 16 to 9), once looked for.
    cover: Option<Option<egui::TextureHandle>>,
}

impl Entry {
    fn new(dir: PathBuf) -> Self {
        Self { title: title_of(&dir), dir, cover: None }
    }

    /// The game's picture, read when first shown.
    fn cover(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        self.cover
            .get_or_insert_with(|| {
                let (w, h, pixels) = crate::map::read_png_rgba(&self.dir.join("cover.png")).ok()?;
                let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], pixels.as_flattened());
                Some(ctx.load_texture(self.dir.display().to_string(), image, egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}

/// The logo over the launcher, the engine's own picture of its name.
fn logo(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("logo.png").as_slice()));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    (info.color_type == png::ColorType::Rgba).then(|| ctx.load_texture("voxcade logo", egui::ColorImage::from_rgba_unmultiplied([info.width as usize, info.height as usize], &pixels[..info.buffer_size()]), egui::TextureOptions::LINEAR))
}

/// What was asked of a game's card.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    Play,
    Edit,
    /// Of a game that came with the program: copied into the projects
    /// folder and the copy opened, or opened where it is.
    Copy,
    EditHere,
}

/// Folders a game's copy leaves out: what belongs to no game.
const NOT_COPIED: [&str; 3] = ["builds", "shots", "target"];

/// A copy of the game in `dir` in the projects folder `projects`, under
/// its title (`title`, `title-2` … where one is there), hidden files and
/// `NOT_COPIED` left out, begun as a git repository where git is there
/// (as NEW's games); its folder, and what to say of its repository in its
/// OUTPUT (`templates::begin_repository`).
pub fn copy_game(dir: &Path, title: &str, projects: &Path) -> anyhow::Result<(PathBuf, Option<String>)> {
    use anyhow::Context as _;
    let first = templates::folder_for(projects, title);
    let first = if first == projects { projects.join("game") } else { first };
    let to = (1..)
        .map(|n| if n == 1 { first.clone() } else { PathBuf::from(format!("{}-{n}", first.display())) })
        .find(|p| !p.exists())
        .expect("a free name");
    fn copy(from: &Path, to: &Path, top: bool) -> anyhow::Result<()> {
        std::fs::create_dir_all(to).with_context(|| format!("making {}", to.display()))?;
        for entry in std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || (top && NOT_COPIED.contains(&name.as_str())) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                copy(&entry.path(), &to.join(&name), false)?;
            } else if kind.is_file() {
                std::fs::copy(entry.path(), to.join(&name)).with_context(|| format!("copying {}", entry.path().display()))?;
            }
        }
        Ok(())
    }
    if let Err(e) = copy(dir, &to, true) {
        // Nothing half made is left.
        let _ = std::fs::remove_dir_all(&to);
        return Err(e);
    }
    let (_, said) = templates::begin_repository(&to, &format!("A copy of {title}, from the games that come with Voxcade"), &[]);
    Ok((to, said))
}

/// A card's least width and the room between cards.
const CARD: f32 = 250.0;
const GAP: f32 = 16.0;

/// A game's title as its `conf.lua` sets it (`c.title = "..."`), read
/// without running it; else its folder's name.
pub(crate) fn title_of(dir: &Path) -> String {
    let named = std::fs::read_to_string(dir.join("conf.lua")).ok().and_then(|conf| {
        let line = conf.lines().find(|l| l.trim_start().starts_with("c.title"))?;
        let rest = line.split_once('=')?.1.trim_start();
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        Some(rest[1..].split(quote).next()?.to_string())
    });
    named.filter(|t| !t.is_empty()).unwrap_or_else(|| dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned()))
}

/// The games in `folder`, by their titles.
fn games_in(folder: &Path) -> Vec<Entry> {
    let mut games: Vec<Entry> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|dir| is_game(dir))
        .map(|dir| Entry::new(dir.canonicalize().unwrap_or(dir)))
        .collect();
    games.sort_by_key(|g| g.title.to_lowercase());
    games
}

/// Where the launcher stands with new versions.
enum Update {
    /// Not looked: switched off, or a picture drawn without a window.
    Idle,
    Looking(mpsc::Receiver<Result<Option<Release>, String>>),
    Newest,
    There(Release),
    Fetching(Release, mpsc::Receiver<Fetch>, f32),
    Failed(String),
}

enum Fetch {
    Share(f32),
    Done(Result<(), String>),
}

/// The launcher, the program opened without a game: the games that come
/// with it and the user's own, each to PLAY or EDIT, NEW GAME, OPEN A
/// FOLDER, and whether a new version is there.
pub struct StartPage {
    pub prefs: Prefs,
    new: Option<NewGame>,
    /// What went wrong opening one.
    message: Option<String>,
    /// The games that come with the program, then the user's own (the
    /// projects folder's and those opened last).
    bundled: Vec<Entry>,
    own: Vec<Entry>,
    /// A game being played from here, in a window of its own.
    playing: Option<(String, std::process::Child)>,
    update: Update,
    logo: Option<Option<egui::TextureHandle>>,
    /// The games found below a folder that is none, to choose from.
    found: Option<(PathBuf, Vec<Entry>)>,
    /// A game that came with the program whose EDIT was pressed: its card
    /// asks MAKE A COPY or EDIT HERE.
    asking: Option<PathBuf>,
    /// What to say in the OUTPUT of the game opened next: NEW's or MAKE A
    /// COPY's word on its repository (`templates::begin_repository`).
    pub said: Option<String>,
}

impl StartPage {
    /// The launcher; `look`: whether to look for a new version now (if
    /// the settings allow it).
    pub fn new(prefs: Prefs, message: Option<String>, look: bool) -> Self {
        // Of the games beside the program, those with a picture: the ones
        // made to be shown (a test game in the source has none).
        let mut bundled = update::games_dir().map(|d| games_in(&d)).unwrap_or_default();
        bundled.retain(|g| g.dir.join("cover.png").is_file());
        let mut page = Self { prefs, new: None, message, bundled, own: Vec::new(), playing: None, update: Update::Idle, logo: None, found: None, asking: None, said: None };
        page.find_own();
        if look && page.prefs.updates {
            page.look();
        }
        page
    }

    /// The user's own games anew: the projects folder's, then those
    /// opened last that lie elsewhere.
    fn find_own(&mut self) {
        let mut own = games_in(&self.prefs.projects_dir());
        for r in self.prefs.recent_games(None) {
            let dir = r.dir.canonicalize().unwrap_or_else(|_| r.dir.clone());
            if is_game(&dir) && !self.bundled.iter().chain(&own).any(|g| g.dir == dir) {
                own.push(Entry::new(dir));
            }
        }
        self.own = own;
    }

    /// NEW GAME puts games in `dir` from now on, and its games are listed.
    pub fn set_projects(&mut self, dir: PathBuf) {
        self.prefs.projects = Some(dir);
        if let Err(e) = self.prefs.save(&Prefs::path()) {
            self.message = Some(format!("The settings: {e:#}"));
        }
        self.find_own();
    }

    /// NEW GAME's form open with `name` typed, as a picture of it wants it
    /// (`voxcade ide --shot FILE --open new:NAME`).
    pub fn show_new(&mut self, name: &str) {
        self.new = Some(NewGame { name: name.to_string(), ..NewGame::looking(&self.prefs) });
    }

    /// EDIT pressed on the card of the game that came with the program
    /// whose folder's name is `name`, as a picture of it wants it
    /// (`voxcade ide --shot FILE --open edit:NAME`); whether there is one.
    pub fn show_asking(&mut self, name: &str) -> bool {
        self.asking = self.bundled.iter().find(|g| g.dir.file_name().is_some_and(|n| n == name)).map(|g| g.dir.clone());
        self.asking.is_some()
    }

    /// The games found below `folder`, which is none, listed first.
    pub fn show_found(&mut self, folder: PathBuf, games: Vec<PathBuf>) {
        self.found = Some((folder, games.into_iter().map(Entry::new).collect()));
    }

    /// Says what went wrong.
    pub fn tell(&mut self, message: String) {
        self.message = Some(message);
    }

    fn look(&mut self) {
        let (tell, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tell.send(update::look().map_err(|e| format!("{e:#}")));
        });
        self.update = Update::Looking(heard);
    }

    fn fetch(&mut self, release: Release, dir: PathBuf) {
        let (tell, heard) = mpsc::channel();
        let wanted = release.clone();
        std::thread::spawn(move || {
            let share = tell.clone();
            let done = update::install(&wanted, &dir, &move |s| {
                let _ = share.send(Fetch::Share(s));
            });
            let _ = tell.send(Fetch::Done(done.map_err(|e| format!("{e:#}"))));
        });
        self.update = Update::Fetching(release, heard, 0.0);
    }

    /// Plays the game in `dir` in a window of its own (this program
    /// started once more), the launcher waiting behind it.
    pub fn play(&mut self, dir: &Path, title: &str) {
        // A game made for another Voxcade does not open: said here, not
        // in a window that would close at once.
        if let Err(e) = crate::upgrade::opens(dir) {
            self.message = Some(format!("{e:#}"));
            return;
        }
        let started = crate::cli::program().and_then(|exe| std::process::Command::new(exe).arg("run").arg(dir).spawn());
        match started {
            Ok(child) => {
                self.message = None;
                self.playing = Some((title.to_string(), child));
            }
            Err(e) => self.message = Some(format!("{title} would not start: {e}")),
        }
    }

    /// What the threads and the game played said since the last frame.
    fn hear(&mut self) {
        if let Some((title, child)) = &mut self.playing
            && let Ok(Some(status)) = child.try_wait()
        {
            if !status.success() {
                self.message = Some(format!("{title} ended with a mistake."));
            }
            self.playing = None;
        }
        match &mut self.update {
            Update::Looking(heard) => match heard.try_recv() {
                Ok(Ok(Some(release))) => self.update = Update::There(release),
                Ok(Ok(None)) => self.update = Update::Newest,
                // No way to the site is no trouble worth a red line.
                Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => self.update = Update::Idle,
                Err(mpsc::TryRecvError::Empty) => {}
            },
            Update::Fetching(_, heard, share) => {
                let mut done = None;
                while let Ok(step) = heard.try_recv() {
                    match step {
                        Fetch::Share(s) => *share = s,
                        Fetch::Done(result) => done = Some(result),
                    }
                }
                match (done, update::install_dir()) {
                    // In place: the new program takes over.
                    (Some(Ok(())), Some(dir)) => update::restart(&dir),
                    (Some(Ok(())), None) => self.update = Update::Newest,
                    (Some(Err(e)), _) => self.update = Update::Failed(e),
                    (None, _) => {}
                }
            }
            _ => {}
        }
    }

    /// The games as cards in rows that fill the width,
    /// each its picture, its title, PLAY and EDIT; what was asked of one.
    /// The card of `asking` (a game that came with the program, EDIT
    /// pressed) asks over its picture: MAKE A COPY or EDIT HERE.
    fn cards(ui: &mut egui::Ui, games: &mut [Entry], can_play: bool, asking: Option<&Path>) -> Option<(usize, Asked)> {
        let mut asked = None;
        let room = ui.available_width();
        let columns = (((room + GAP) / (CARD + GAP)).floor() as usize).clamp(1, 4);
        let width = ((room - GAP * (columns - 1) as f32) / columns as f32).floor();
        let picture = egui::vec2(width, (width * 9.0 / 16.0).round());
        let count = games.len();
        for row in 0..count.div_ceil(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (i, game) in games.iter_mut().enumerate().skip(row * columns).take(columns) {
                    let cover = game.cover(ui.ctx());
                    egui::Frame::new().fill(PANEL).corner_radius(6.0).show(ui, |ui| {
                        ui.set_width(width);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            // The picture plays the game too.
                            let (rect, shown) = ui.allocate_exact_size(picture, if can_play { egui::Sense::click() } else { egui::Sense::hover() });
                            let corners = egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 };
                            match &cover {
                                Some(texture) => {
                                    egui::Image::new(egui::load::SizedTexture::new(texture.id(), picture)).corner_radius(corners).paint_at(ui, rect);
                                }
                                // No picture: the game's name, big.
                                None => {
                                    ui.painter().rect_filled(rect, corners, crate::gui::ROW_OPEN);
                                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &game.title, TextStyle::Heading.resolve(ui.style()), ACCENT);
                                }
                            }
                            if asking == Some(game.dir.as_path()) {
                                // Over its picture: a copy of one's own, or
                                // this one as it is installed.
                                ui.painter().rect_filled(rect, corners, egui::Color32::from_rgba_unmultiplied(20, 19, 24, 215));
                                let buttons = egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width() - 20.0, 32.0));
                                // (A child of its own: the card's rows keep their places.)
                                let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(egui::Layout::left_to_right(egui::Align::Center)));
                                {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let width = ui.fonts_mut(|f| f.layout_no_wrap("MAKE A COPY".into(), TextStyle::Button.resolve(ui.style()), TEXT).size().x + f.layout_no_wrap("EDIT HERE".into(), TextStyle::Button.resolve(ui.style()), TEXT).size().x) + 4.0 * ui.spacing().button_padding.x + 8.0;
                                    ui.add_space(((buttons.width() - width) / 2.0).max(0.0));
                                    if ui.button(RichText::new("MAKE A COPY").color(ACCENT)).on_hover_text("Copies the game into your games folder and opens the copy to change. The game that came with Voxcade stays as it is.").clicked() {
                                        asked = Some((i, Asked::Copy));
                                    }
                                    if ui.button("EDIT HERE").on_hover_text("Changes the game where Voxcade keeps it. The next update puts a fresh one in its place and moves yours to the folder before-update.").clicked() {
                                        asked = Some((i, Asked::EditHere));
                                    }
                                }
                            } else {
                                if shown.hovered() && can_play {
                                    ui.painter().rect_stroke(rect, corners, egui::Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if shown.on_hover_text("Plays the game in a window of its own.").clicked() {
                                    asked = Some((i, Asked::Play));
                                }
                            }
                            // Its title on a line of its own, the whole card wide
                            // (beside the buttons a longer one was cut), the
                            // buttons under it.
                            egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                                ui.set_width(width - 20.0);
                                ui.spacing_mut().item_spacing.y = 6.0;
                                ui.add(egui::Label::new(RichText::new(&game.title).color(TEXT)).truncate()).on_hover_text(game.dir.display().to_string());
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    if ui.add_enabled(can_play, egui::Button::new(RichText::new("PLAY").color(ACCENT))).on_hover_text("Plays the game in a window of its own.").clicked() {
                                        asked = Some((i, Asked::Play));
                                    }
                                    if ui.add(egui::Button::new("EDIT").selected(asking == Some(game.dir.as_path()))).on_hover_text("Opens the game in the IDE: its code, models and levels, to change it.").clicked() {
                                        asked = Some((i, Asked::Edit));
                                    }
                                });
                            });
                        });
                    });
                }
            });
            ui.add_space(GAP);
        }
        ui.add_space(6.0);
        asked
    }

    /// This version and new ones, in the foot's right half (laid out
    /// from the right: what is added first stands rightmost).
    fn versions(&mut self, ui: &mut egui::Ui) {
        let mut looks = self.prefs.updates;
        if ui.checkbox(&mut looks, RichText::new("Look for new versions").small().color(QUIET)).on_hover_text("When Voxcade starts, it asks voxca.de for a small file that names the newest version. Nothing is fetched or changed until you say so.").changed() {
            self.prefs.updates = looks;
            if let Err(e) = self.prefs.save(&Prefs::path()) {
                self.message = Some(format!("The settings: {e:#}"));
            }
            if looks && matches!(self.update, Update::Idle) {
                self.look();
            }
        }
        ui.add_space(10.0);
        let (mut fetch, mut again) = (None, false);
        let quiet = |ui: &mut egui::Ui, text: String| {
            ui.label(RichText::new(text).small().color(QUIET));
        };
        match &self.update {
            Update::Idle => quiet(ui, format!("Version {}", update::VERSION)),
            Update::Looking(_) => quiet(ui, format!("Version {} · looking for a new one …", update::VERSION)),
            Update::Newest => quiet(ui, format!("Version {} · the newest", update::VERSION)),
            Update::There(release) => {
                if ui.button("WHAT IS NEW").on_hover_text(&release.notes).clicked() {
                    update::show(&release.notes);
                }
                if update::install_dir().is_some() {
                    let about = format!("Fetches version {}, checks it and puts it in place of this one. What is here now goes to the folder before-update, your own games stay. Voxcade then starts anew.", release.version);
                    if ui.add_enabled(self.playing.is_none(), egui::Button::new(RichText::new("UPDATE NOW").color(ACCENT))).on_hover_text(about).clicked() {
                        fetch = Some(release.clone());
                    }
                } else if ui.button("GET IT AT VOXCA.DE").clicked() {
                    update::show("https://voxca.de/#download");
                }
                ui.label(RichText::new(format!("VERSION {} IS THERE", release.version)).color(ACCENT)).on_hover_text(format!("This is version {}.", update::VERSION));
            }
            Update::Fetching(release, _, share) => {
                ui.add(egui::ProgressBar::new(share.clamp(0.0, 1.0)).desired_width(140.0));
                ui.label(RichText::new(format!("Fetching version {} …", release.version)).color(ACCENT));
            }
            Update::Failed(why) => {
                if ui.button("TRY AGAIN").clicked() {
                    again = true;
                }
                ui.add(egui::Label::new(RichText::new(format!("The new version did not come: {why}")).color(ERROR)).truncate()).on_hover_text(why);
            }
        }
        if let (Some(release), Some(dir)) = (fetch, update::install_dir()) {
            self.fetch(release, dir);
        } else if again {
            self.look();
        }
    }

    /// A frame of it; what was chosen.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<Wish> {
        self.hear();
        if self.playing.is_some() || matches!(self.update, Update::Looking(_) | Update::Fetching(..)) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        let mut wish = None;
        let logo = self.logo.get_or_insert_with(|| logo(ui.ctx())).clone();
        // Below: what to make, and the versions; above them the games.
        egui::Panel::bottom("launcher foot").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(28, 12))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("NEW GAME").on_hover_text("Begins a game of your own from a template, in the projects folder.").clicked() {
                    self.new = Some(NewGame::looking(&self.prefs));
                }
                if ui.button("OPEN A FOLDER").on_hover_text("Opens a game's folder (the one with its conf.lua) in the IDE.").clicked() {
                    wish = Some(Wish::Browse);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    super::help::questions(ui);
                    ui.add_space(16.0);
                    self.versions(ui);
                });
            });
            if let Some(message) = &self.message {
                ui.add_space(6.0);
                ui.label(RichText::new(message).color(ERROR));
            }
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(GROUND)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                // As wide as four cards at most, in the middle, room at the
                // sides; the scroll bar at the window's edge.
                let room = ui.available_width() - 56.0;
                let width = room.min(4.0 * (CARD + 60.0));
                let side = 28.0 + ((room - width) / 2.0).floor();
                ui.horizontal(|ui| {
                    ui.add_space(side);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.add_space(26.0);
                        ui.horizontal(|ui| {
                            match &logo {
                                Some(texture) => {
                                    let size = texture.size_vec2() * (44.0 / texture.size_vec2().y);
                                    ui.add(egui::Image::new(egui::load::SizedTexture::new(texture.id(), size)));
                                }
                                None => {
                                    ui.label(RichText::new("VOXCADE").heading().color(ACCENT));
                                }
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some((title, _)) = &self.playing {
                                    let say = format!("PLAYING {} …", title.to_uppercase());
                                    ui.label(RichText::new(say).color(QUIET));
                                }
                            });
                        });
                        ui.add_space(22.0);
                        let can_play = self.playing.is_none();
                        let mut asked = None;
                        if let Some((folder, games)) = &mut self.found {
                            ui.label(RichText::new(format!("GAMES IN {}", short(folder).to_uppercase())).small().color(QUIET)).on_hover_text(folder.display().to_string());
                            ui.add_space(4.0);
                            if let Some((i, what)) = Self::cards(ui, games, can_play, None) {
                                asked = Some((games[i].dir.clone(), games[i].title.clone(), what));
                            }
                        }
                        if !self.bundled.is_empty() {
                            ui.label(RichText::new("GAMES").small().color(QUIET));
                            ui.add_space(4.0);
                            if let Some((i, what)) = Self::cards(ui, &mut self.bundled, can_play, self.asking.as_deref()) {
                                // EDIT on a game that came with the program
                                // asks first (again: no more).
                                let dir = self.bundled[i].dir.clone();
                                let what = match what {
                                    Asked::Edit if self.asking.as_ref() == Some(&dir) => {
                                        self.asking = None;
                                        None
                                    }
                                    Asked::Edit => {
                                        self.asking = Some(dir.clone());
                                        None
                                    }
                                    other => Some(other),
                                };
                                asked = what.map(|w| (dir, self.bundled[i].title.clone(), w));
                            }
                        }
                        // Your games, and beside the heading where they
                        // lie and the way to another folder.
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("YOUR GAMES").small().color(QUIET));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("CHANGE FOLDER").on_hover_text("Chooses another folder for your games: NEW GAME puts games there, and the games in it are listed here.").clicked() {
                                    wish = Some(Wish::BrowseProjects);
                                }
                                ui.add(egui::Label::new(RichText::new(format!("in {}", self.prefs.projects_dir().display())).small().color(QUIET)).truncate());
                            });
                        });
                        ui.add_space(4.0);
                        if self.own.is_empty() {
                            // None yet: the way to one, where they will be.
                            let size = egui::vec2(CARD, (CARD * 9.0 / 16.0).round());
                            let new = egui::Button::new(RichText::new("+ NEW GAME").color(ACCENT)).fill(PANEL).corner_radius(6.0);
                            if ui.add_sized(size, new).on_hover_text("Begins a game of your own from a template, in this folder.").clicked() {
                                self.new = Some(NewGame::looking(&self.prefs));
                            }
                            ui.add_space(GAP);
                        } else if let Some((i, what)) = Self::cards(ui, &mut self.own, can_play, None) {
                            asked = Some((self.own[i].dir.clone(), self.own[i].title.clone(), what));
                        }
                        if let Some((_, _, Asked::Play)) = &asked {
                            self.asking = None;
                        }
                        match asked {
                            // A game made for another Voxcade: the upgrade's
                            // page first.
                            Some((dir, _, Asked::Play)) if super::wizard::needed(&dir) => wish = Some(Wish::Upgrade(dir, true)),
                            Some((dir, title, Asked::Play)) => self.play(&dir, &title),
                            Some((dir, _, Asked::Edit | Asked::EditHere)) => {
                                self.asking = None;
                                wish = Some(Wish::Open(dir));
                            }
                            Some((dir, title, Asked::Copy)) => {
                                self.asking = None;
                                match copy_game(&dir, &title, &self.prefs.projects_dir()) {
                                    Ok((copy, said)) => {
                                        self.find_own();
                                        self.said = said;
                                        wish = Some(Wish::Open(copy));
                                    }
                                    Err(e) => self.message = Some(format!("{title} could not be copied: {e:#}")),
                                }
                            }
                            None => {}
                        }
                    });
                });
            });
        });
        if let Some(new) = &mut self.new {
            match new.ui(ui.ctx(), &self.prefs.projects_dir(), &self.prefs) {
                Form::Open => {}
                Form::Cancelled => self.new = None,
                Form::Created(dir, said) => {
                    self.new = None;
                    self.said = said;
                    wish = Some(Wish::Open(dir));
                }
            }
        }
        wish
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of `files` (paths with their text), in a scratch folder.
    fn tree(name: &str, files: &[(&str, &str)]) -> crate::scratch::Scratch {
        let dir = crate::scratch::Scratch::new(name);
        for (path, text) in files {
            let file = dir.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        dir
    }

    fn names(root: &Path, games: &[PathBuf]) -> Vec<String> {
        let root = root.canonicalize().unwrap();
        games.iter().map(|g| g.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect()
    }

    /// Games lie up to three folders down; deeper ones, hidden folders,
    /// `target`, `node_modules`, `shots`, `builds` and what the
    /// `.gitignore` ignores are not looked into, nor a game's own folders.
    #[test]
    fn games_are_found_three_folders_down_and_the_skips_hold() {
        let dir = tree(
            "find-games",
            &[
                ("games/arena/conf.lua", ""),
                ("games/arena/levels/inner/conf.lua", ""),
                ("a/b/c/deep/conf.lua", ""),
                ("one/two/three/conf.lua", ""),
                (".hidden/game/conf.lua", ""),
                ("target/game/conf.lua", ""),
                ("node_modules/game/conf.lua", ""),
                ("shots/game/conf.lua", ""),
                ("builds/game/conf.lua", ""),
                ("old/game/conf.lua", ""),
                ("tools/old/conf.lua", ""),
                ("tools/kept/conf.lua", ""),
                (".gitignore", "old/\ntools/old\n"),
            ],
        );
        let found = find_games(&dir);
        assert_eq!(names(&dir, &found), ["games/arena", "one/two/three", "tools/kept"]);
    }

    /// A folder that is a game opens as it is; one game below it opens
    /// that; several are listed; none says so.
    #[test]
    fn opening_a_folder_comes_to_one_of_four_things() {
        let game = tree("open-here", &[("conf.lua", ""), ("sub/conf.lua", "")]);
        assert_eq!(opening(&game), Opening::Here);
        let one = tree("open-one", &[("x/y/conf.lua", "")]);
        let Opening::Only(game) = opening(&one) else { panic!("not the only game") };
        assert_eq!(names(&one, &[game]), ["x/y"]);
        let many = tree("open-many", &[("games/a/conf.lua", ""), ("games/b/conf.lua", "")]);
        assert!(matches!(opening(&many), Opening::Several(g) if names(&many, &g) == ["games/a", "games/b"]));
        let none = tree("open-none", &[("notes/readme.txt", "")]);
        assert_eq!(opening(&none), Opening::Nothing);
    }

    /// MAKE A COPY on a game that came with the program: a copy in the
    /// projects folder under its title (hidden files, builds and shots
    /// left out), a second one beside it; the game itself untouched.
    #[test]
    fn a_game_that_came_with_the_program_is_copied_to_change() {
        let games = tree("copy-from", &[("farm/conf.lua", "function conf(c)\n  c.title = \"Bunny Farm\"\nend\n"), ("farm/main.lua", "x"), ("farm/levels/01.toml", "y"), ("farm/.hidden", "z"), ("farm/builds/farm.zip", "w"), ("farm/shots/a.png", "v")]);
        let projects = crate::scratch::Scratch::new("copy-to");
        let from = games.join("farm");
        let (copy, _) = copy_game(&from, &title_of(&from), &projects).unwrap();
        assert_eq!(copy, projects.join("bunny-farm"));
        assert_eq!(std::fs::read_to_string(copy.join("levels/01.toml")).unwrap(), "y");
        assert!(copy.join("conf.lua").is_file() && !copy.join(".hidden").exists() && !copy.join("builds").exists() && !copy.join("shots").exists());
        let (again, _) = copy_game(&from, "Bunny Farm", &projects).unwrap();
        assert_eq!(again, projects.join("bunny-farm-2"));
        assert!(from.join("builds/farm.zip").is_file(), "the game itself stays");
    }

    /// NEW's tick for the agent's notes is on only where the console is
    /// shown and the agent's program is on this machine.
    #[test]
    fn the_agents_notes_are_ticked_only_where_its_program_is() {
        let mut prefs = Prefs { console: true, ..Prefs::default() };
        assert!(NewGame::new(&prefs, true).notes);
        assert!(!NewGame::new(&prefs, false).notes);
        prefs.console = false;
        assert!(!NewGame::new(&prefs, true).notes);
    }

    /// EDIT pressed on a game that came with the program: its card asks
    /// MAKE A COPY or EDIT HERE (drawn), nothing opened yet.
    #[test]
    fn edit_on_a_game_that_came_with_the_program_asks_first() {
        let games = tree("asking", &[("farm/conf.lua", ""), ("farm/cover.png", "")]);
        let mut page = StartPage::new(Prefs::default(), None, false);
        page.bundled = vec![Entry::new(games.join("farm"))];
        assert!(page.show_asking("farm") && !page.show_asking("nope"));
        assert!(page.show_asking("farm"));
        let ctx = egui::Context::default();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() }, |ui| {
                assert_eq!(page.ui(ui), None);
            });
            texts = out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.job.text.clone()) } else { None }).collect();
        }
        assert!(texts.iter().any(|t| t == "MAKE A COPY") && texts.iter().any(|t| t == "EDIT HERE"), "{texts:?}");
    }

    /// The start page draws the games found below a folder, and the
    /// message when there are none.
    #[test]
    fn the_start_page_lists_found_games() {
        let many = tree("found-page", &[("games/a/conf.lua", ""), ("games/b/conf.lua", "")]);
        let mut page = StartPage::new(Prefs::default(), None, false);
        page.show_found(many.to_path_buf(), find_games(&many));
        assert_eq!(page.found.as_ref().map(|(_, g)| g.len()), Some(2));
        let ctx = egui::Context::default();
        for _ in 0..2 {
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))), ..Default::default() }, |ui| {
                page.ui(ui);
            });
        }
    }
}
