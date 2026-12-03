//! The round in the JAM's panel beside CONSOLE and OUTPUT
//! (`docs/multiplayer-plan.md`, "The round"): one line of what to do now,
//! the game master's buttons for the phase, the ideas with their votes and
//! comments, the concept page with its notes and OKs, the line to type an
//! idea into. The chat AI is called on a thread of its own, at most once a
//! minute, and only by the game master's buttons.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::jam_ui::COLOURS;
use super::*;
use crate::jam::ai;
use crate::jam::round::{AI, Author, Idea, Phase, Rounds, Vote};
use crate::jam::wire::ToHost;

/// How long after one call the AI may be asked again.
const AI_AGAIN: Duration = Duration::from_secs(60);

/// What the round's part of the window keeps between frames.
#[derive(Default)]
pub struct RoundUi {
    idea: String,
    /// The idea being commented on, and the comment typed.
    comment: Option<(u32, String)>,
    note: String,
    /// The page as the game master edits it by hand.
    page: Option<String>,
    parked: bool,
    /// A field just opened, to take the keys.
    focus: bool,
    ai: Option<mpsc::Receiver<Answer>>,
    ai_last: Option<Instant>,
}

/// What the AI answered.
enum Answer {
    Page(anyhow::Result<Box<ai::Concept>>),
    Ideas(anyhow::Result<Vec<String>>),
}

/// The words for each phase, the IDE's own.
fn phase_words(phase: Phase, master: bool) -> (&'static str, &'static str) {
    match phase {
        Phase::Rest if master => ("NO ROUND", "NEW ROUND BEGINS ONE"),
        Phase::Rest => ("NO ROUND", "THE HOST BEGINS THE NEXT ROUND"),
        Phase::Ideas => ("IDEAS", "TYPE IDEAS · THREE ▲ AND ONE ✕ EACH · COMMENT ON ANY"),
        Phase::Page => ("THE PAGE", "READ THE PAGE · NOTE WHAT TO CHANGE · OK WHEN IT IS GOOD"),
        Phase::Building => ("BUILDING", "THE AGENT BUILDS THE PAGE · THE FILES REST MEANWHILE"),
        Phase::Built => ("BUILT", "PLAY IT · THE HOST MAY TAKE IT BACK"),
    }
}

fn colour_of(slot: u8) -> egui::Color32 {
    if slot == AI { QUIET } else { COLOURS[slot as usize % 4] }
}

impl Shell {
    /// The JAM's panel: the round as this machine sees it.
    pub(super) fn jam_panel(&mut self, ui: &mut egui::Ui) {
        self.jam_ai_answers();
        let Some(jam) = &self.jam.jam else { return };
        let Some(r) = jam.rounds().cloned() else {
            ui.add_space(12.0);
            ui.label(RichText::new("  CONNECTING…").color(QUIET));
            return;
        };
        let (master, me) = (jam.hosting(), jam.slot().unwrap_or(0));
        let mut words: Vec<ToHost> = Vec::new();
        egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let (phase, line) = phase_words(r.phase, master);
            ui.horizontal(|ui| {
                if r.number > 0 && r.phase != Phase::Rest {
                    ui.label(RichText::new(format!("ROUND {}", r.number)).color(ACCENT));
                }
                ui.label(RichText::new(phase).color(TEXT));
                ui.label(RichText::new(line).small().color(QUIET));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if master {
                        self.master_buttons(ui, &r);
                    }
                });
            });
            ui.separator();
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if r.phase == Phase::Ideas {
                    ui.label(RichText::new("IDEAS AND COMMENTS GO TO THE HOST'S CLAUDE").small().color(QUIET));
                    ui.horizontal(|ui| {
                        let room = ui.available_width() - 90.0;
                        let field = ui.add(egui::TextEdit::singleline(&mut self.jam.round.idea).hint_text("AN IDEA").desired_width(room).char_limit(crate::jam::round::MOST_WORDS));
                        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (ui.add_enabled(!self.jam.round.idea.trim().is_empty(), egui::Button::new("ADD").min_size(egui::vec2(80.0, 0.0))).clicked() || enter) && !self.jam.round.idea.trim().is_empty() {
                            words.push(ToHost::Idea(std::mem::take(&mut self.jam.round.idea)));
                            field.request_focus();
                        }
                    });
                    ui.separator();
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    if r.page.is_some() && r.phase != Phase::Ideas {
                        ui.columns(2, |cols| {
                            self.ideas_column(&mut cols[0], &r, me, &mut words);
                            self.page_column(&mut cols[1], &r, me, &mut words);
                        });
                    } else {
                        self.ideas_column(ui, &r, me, &mut words);
                    }
                });
            });
        });
        if let Some(jam) = &mut self.jam.jam {
            for w in words {
                jam.round_word(w);
            }
        }
        self.page_editor(ui);
    }

    /// The game master's buttons for the phase.
    fn master_buttons(&mut self, ui: &mut egui::Ui, r: &Rounds) {
        let mut act: Option<&str> = None;
        let thinking = self.jam.round.ai.is_some();
        let wait = self.jam.round.ai_last.map(|t| AI_AGAIN.saturating_sub(t.elapsed())).filter(|d| !d.is_zero());
        let ai_ready = !thinking && wait.is_none();
        let ai_tip = |base: &str| match (thinking, wait) {
            (true, _) => "The AI is thinking.".to_string(),
            (_, Some(d)) => format!("{base} Again in {} s.", d.as_secs() + 1),
            _ => base.to_string(),
        };
        match r.phase {
            Phase::Rest | Phase::Built => {
                if ui.button(RichText::new("NEW ROUND").color(ACCENT)).on_hover_text("Begins a round: everyone types ideas and votes.").clicked() {
                    act = Some("new");
                }
            }
            Phase::Ideas | Phase::Page => {
                if ui.small_button("CANCEL ROUND").on_hover_text("Drops the round; its ideas are parked. No file changes.").clicked() {
                    act = Some("cancel");
                }
                let page_word = if r.page.is_some() { "EDIT PAGE" } else { "WRITE PAGE" };
                if ui.small_button(page_word).on_hover_text("The page by hand, without the AI.").clicked() {
                    act = Some("edit");
                }
                if r.phase == Phase::Ideas && ui.add_enabled(ai_ready, egui::Button::new("AI IDEAS").small()).on_hover_text(ai_tip("Up to three ideas of the AI's, after yours.")).clicked() {
                    act = Some("ideas");
                }
                let word = if thinking { "AI THINKING…" } else if r.page.is_some() { "AI REVISES" } else { "AI ANALYSIS" };
                let tip = if r.page.is_some() { "The AI writes the page again from the notes." } else { "The AI writes the concept page from the ideas and votes; the votes are shown." };
                let lit = if r.page.is_some() { TEXT } else { ACCENT };
                if ui.add_enabled(ai_ready && !r.ideas.is_empty(), egui::Button::new(RichText::new(word).color(lit))).on_hover_text(ai_tip(tip)).clicked() {
                    act = Some("analysis");
                }
            }
            Phase::Building => {
                let waiting = self.jam.build.waiting;
                let word = RichText::new("ACCEPT BUILD").color(if waiting { ACCENT } else { TEXT });
                if ui.button(word).on_hover_text("The agent's work becomes the round: the folder checked, committed, sent to everyone. (Lit once the agent waits.)").clicked() {
                    act = Some("accept");
                }
                if ui.small_button("CANCEL BUILD").on_hover_text("Stops the agent and puts every file back as it was before BUILD.").clicked() {
                    act = Some("cancel build");
                }
            }
        }
        if r.phase == Phase::Page && ui.button(RichText::new("BUILD").color(ACCENT)).on_hover_text("The agent builds the page in the host's console, in a sandbox; the files rest meanwhile.").clicked() {
            act = Some("build");
        }
        if r.phase == Phase::Built && !r.commit.is_empty() {
            match &self.jam.build.conflict {
                Some(files) => {
                    if ui.small_button("UNDO ANYWAY").on_hover_text(format!("Puts the round's files back as they were before it; what was changed in them since is lost: {}", files.join(", "))).clicked() {
                        act = Some("undo anyway");
                    }
                }
                None => {
                    if ui.small_button("UNDO").on_hover_text("Takes the last round back (saves, settings and high scores stay).").clicked() {
                        act = Some("undo");
                    }
                }
            }
        }
        match act {
            Some("new") => {
                self.game_master(|r, _| r.begin());
            }
            Some("cancel") => {
                self.game_master(|r, _| r.cancel());
            }
            Some("edit") => self.jam.round.page = Some(r.page.as_ref().map(|p| p.text.clone()).unwrap_or_else(|| "TITLE: \n\n\nTHE PLAYER NOTICES\n- \n\nBUILT\n- \n\nSCENARIO\n\n\nDONE WHEN\n- \n".into())),
            Some(what @ ("ideas" | "analysis")) => self.ask_ai(what == "ideas", r.clone()),
            Some("build") => self.jam_build(),
            Some("accept") => self.jam_accept(),
            Some("cancel build") => self.jam_cancel_build(),
            Some("undo") => self.jam_undo(false),
            Some("undo anyway") => self.jam_undo(true),
            _ => {}
        }
    }

    /// The game master's step, said in OUTPUT where it was refused.
    fn game_master<T>(&mut self, act: impl FnOnce(&mut Rounds, Author) -> Result<T, crate::jam::round::Refused>) -> bool {
        let done = self.jam.jam.as_mut().and_then(|j| j.game_master(act)).is_some_and(|d| d.is_ok());
        if !done {
            self.report(Kind::Error, "JAM: that does not go in the round as it stands now", None);
        }
        done
    }

    fn ideas_column(&mut self, ui: &mut egui::Ui, r: &Rounds, me: u8, words: &mut Vec<ToHost>) {
        egui::ScrollArea::vertical().id_salt("jam ideas").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if r.ideas.is_empty() && r.phase == Phase::Ideas {
                ui.label(RichText::new("NO IDEAS YET").color(QUIET));
            }
            let mine = r.votes.get(&me).cloned().unwrap_or_default();
            for idea in &r.ideas {
                self.idea_row(ui, r, idea, &mine, words);
            }
            if r.phase == Phase::Ideas && !r.parked.is_empty() {
                ui.add_space(6.0);
                let arrow = if self.jam.round.parked { "▼" } else { "▶" };
                if ui.add(egui::Label::new(RichText::new(format!("{arrow} PARKED ({})", r.parked.len())).small().color(QUIET)).sense(egui::Sense::click())).on_hover_text("Ideas of earlier rounds left out.").clicked() {
                    self.jam.round.parked ^= true;
                }
                if self.jam.round.parked {
                    for idea in &r.parked {
                        ui.horizontal(|ui| {
                            if ui.small_button("BRING IN").clicked() {
                                words.push(ToHost::BringIn(idea.id));
                            }
                            ui.label(RichText::new(idea.by.name.to_uppercase()).small().color(colour_of(idea.by.slot)));
                            ui.add(egui::Label::new(RichText::new(ai::shown(&idea.text)).small().color(TEXT)).wrap());
                        });
                    }
                }
            }
            if !r.said.is_empty() {
                ui.add_space(6.0);
                for line in r.said.iter().rev().take(if r.phase == Phase::Building { 40 } else { 4 }).rev() {
                    ui.add(egui::Label::new(RichText::new(line).small().color(QUIET)).wrap());
                }
            }
        });
    }

    fn idea_row(&mut self, ui: &mut egui::Ui, r: &Rounds, idea: &Idea, mine: &crate::jam::round::Votes, words: &mut Vec<ToHost>) {
        let voting = r.phase == Phase::Ideas;
        let (ups, nots) = r.count(idea.id);
        let (up, not) = (mine.ups.contains(&idea.id), mine.not == Some(idea.id));
        let used = r.page.as_ref().is_some_and(|p| p.builds.contains(&idea.id));
        ui.horizontal_top(|ui| {
            ui.label(RichText::new(format!("#{}", idea.id)).small().color(QUIET));
            ui.label(RichText::new(idea.by.name.to_uppercase()).color(colour_of(idea.by.slot)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let names = |which: &dyn Fn(&crate::jam::round::Votes) -> bool| -> String {
                    let people = self.jam.jam.as_ref().map(|j| j.people()).unwrap_or_default();
                    r.votes.iter().filter(|(_, v)| which(v)).map(|(s, _)| people.iter().find(|p| p.slot == *s).map_or_else(|| format!("#{s}"), |p| p.name.clone())).collect::<Vec<_>>().join(", ")
                };
                let count = |n: usize| if r.shown { format!(" {n}") } else { String::new() };
                let not_text = RichText::new(format!("✕{}", count(nots))).color(if not { ERROR } else { QUIET });
                let not_button = ui.add_enabled(voting, egui::Button::new(not_text).small().selected(not));
                if not_button.on_hover_text(if r.shown { format!("Not this: {}", names(&|v| v.not == Some(idea.id))) } else { "Not this (one each).".into() }).clicked() {
                    words.push(ToHost::Vote { idea: idea.id, vote: if not { Vote::None } else { Vote::Not } });
                }
                let up_text = RichText::new(format!("▲{}", count(ups))).color(if up { ACCENT } else { QUIET });
                let up_button = ui.add_enabled(voting && (up || mine.ups.len() < crate::jam::round::UPS), egui::Button::new(up_text).small().selected(up));
                if up_button.on_hover_text(if r.shown { format!("Up: {}", names(&|v| v.ups.contains(&idea.id))) } else { "Up (three each).".into() }).clicked() {
                    words.push(ToHost::Vote { idea: idea.id, vote: if up { Vote::None } else { Vote::Up } });
                }
                if r.ai_ups.contains(&idea.id) {
                    ui.label(RichText::new("AI ▲").small().color(QUIET)).on_hover_text("The AI's vote: shown, never counted.");
                }
                if used {
                    ui.label(RichText::new("ON THE PAGE").small().color(ACCENT));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    ui.add(egui::Label::new(RichText::new(ai::shown(&idea.text)).color(TEXT)).wrap());
                });
            });
        });
        for c in &idea.comments {
            ui.horizontal_top(|ui| {
                ui.add_space(28.0);
                ui.label(RichText::new(c.by.name.to_uppercase()).small().color(colour_of(c.by.slot)));
                ui.add(egui::Label::new(RichText::new(ai::shown(&c.text)).small().color(TEXT)).wrap());
            });
        }
        if matches!(r.phase, Phase::Ideas | Phase::Page) {
            ui.horizontal(|ui| {
                ui.add_space(28.0);
                match &mut self.jam.round.comment {
                    Some((id, text)) if *id == idea.id => {
                        let field = ui.add(egui::TextEdit::singleline(text).hint_text("A COMMENT").desired_width((ui.available_width() - 90.0).max(80.0)).char_limit(crate::jam::round::MOST_WORDS));
                        if std::mem::take(&mut self.jam.round.focus) {
                            field.request_focus();
                        }
                        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if ui.small_button("SAY").clicked() || enter {
                            if !text.trim().is_empty() {
                                words.push(ToHost::Comment { idea: idea.id, text: text.clone() });
                            }
                            self.jam.round.comment = None;
                        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            self.jam.round.comment = None;
                        }
                    }
                    _ => {
                        if ui.add(egui::Label::new(RichText::new("COMMENT").small().color(QUIET)).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.jam.round.comment = Some((idea.id, String::new()));
                            self.jam.round.focus = true;
                        }
                    }
                }
            });
        }
        ui.add_space(4.0);
    }

    fn page_column(&mut self, ui: &mut egui::Ui, r: &Rounds, me: u8, words: &mut Vec<ToHost>) {
        let Some(page) = &r.page else { return };
        let people = self.jam.jam.as_ref().map(|j| j.people()).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("PAGE {}", page.rev)).small().color(QUIET));
            ui.label(RichText::new(format!("BY {}", page.by.to_uppercase())).small().color(QUIET));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for p in people.iter().rev() {
                    let ok = r.oks.contains(&p.slot);
                    ui.label(RichText::new(if ok { "●" } else { "○" }).color(if ok { COLOURS[p.slot as usize % 4] } else { QUIET })).on_hover_text(format!("{}: {}", p.name, if ok { "OK" } else { "not yet" }));
                }
                if r.phase == Phase::Page {
                    let mine = r.oks.contains(&me);
                    let button = egui::Button::new(RichText::new(if mine { "OK ✓" } else { "OK" }).color(if mine { ACCENT } else { TEXT })).selected(mine);
                    if ui.add_enabled(!mine, button).on_hover_text("This page, exactly as it reads now, is good. A new revision asks again.").clicked() {
                        words.push(ToHost::Ok(page.hash()));
                    }
                }
            });
        });
        let fresh = ai::new_lines(&page.before, &page.text);
        egui::ScrollArea::vertical().id_salt("jam page").auto_shrink([false, false]).max_height(ui.available_height() - if r.phase == Phase::Page { 40.0 } else { 0.0 }).show(ui, |ui| {
            egui::Frame::new().fill(GROUND).corner_radius(4.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (i, line) in page.text.lines().enumerate() {
                    let shown = ai::shown(line);
                    let colour = if shown.contains("[!!") { ERROR } else if fresh.contains(&i) { ACCENT } else if line.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && line == line.to_uppercase() { QUIET } else { TEXT };
                    ui.add(egui::Label::new(RichText::new(if shown.is_empty() { " ".into() } else { shown }).color(colour)).wrap());
                }
            });
            for n in &r.notes {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(n.by.name.to_uppercase()).small().color(colour_of(n.by.slot)));
                    ui.add(egui::Label::new(RichText::new(ai::shown(&n.text)).small().color(TEXT)).wrap());
                });
            }
        });
        if r.phase == Phase::Page {
            ui.horizontal(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut self.jam.round.note).hint_text("A NOTE ON THE PAGE").desired_width((ui.available_width() - 90.0).max(80.0)).char_limit(crate::jam::round::MOST_WORDS));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.add_enabled(!self.jam.round.note.trim().is_empty(), egui::Button::new("NOTE").min_size(egui::vec2(80.0, 0.0))).clicked() || enter) && !self.jam.round.note.trim().is_empty() {
                    words.push(ToHost::Note(std::mem::take(&mut self.jam.round.note)));
                }
            });
        }
    }

    /// The page by hand: the game master's, in a window over the IDE.
    fn page_editor(&mut self, ui: &mut egui::Ui) {
        let Some(text) = &mut self.jam.round.page else { return };
        let mut answer = None;
        let frame = egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(egui::Margin::same(18));
        egui::Modal::new(egui::Id::unique("jam page by hand")).frame(frame).show(ui.ctx(), |ui| {
            ui.set_width(640.0);
            ui.label(RichText::new("THE PAGE").color(ACCENT));
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(text).desired_width(f32::INFINITY).desired_rows(18).char_limit(crate::jam::round::MOST_PAGE));
            });
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("SAVE").color(ACCENT)).clicked() {
                    answer = Some(true);
                }
                if ui.button("CANCEL").clicked() {
                    answer = Some(false);
                }
            });
        });
        match answer {
            Some(true) => {
                let text = self.jam.round.page.take().unwrap_or_default();
                let ids = |text: &str| -> Vec<u32> { text.split('#').skip(1).filter_map(|w| w.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect() };
                let (builds, leaves) = match text.split_once("LEFT OUT") {
                    Some((built, left)) => (ids(built), ids(left)),
                    None => (ids(&text), Vec::new()),
                };
                let name = self.jam_person_name();
                if self.game_master(|r, _| r.set_page(&text, builds, leaves, &name)) {
                    let line = format!("{} wrote the page by hand", name.to_uppercase());
                    self.game_master(|r, _| {
                        r.say(&line);
                        Ok(())
                    });
                }
            }
            Some(false) => self.jam.round.page = None,
            None => {}
        }
    }

    /// The name this machine's person goes by in the JAM.
    fn jam_person_name(&self) -> String {
        let Some(jam) = &self.jam.jam else { return "HOST".into() };
        jam.people().into_iter().find(|p| Some(p.slot) == jam.slot()).map_or_else(|| "HOST".into(), |p| p.name)
    }

    /// The AI asked on a thread: the page, or ideas of its own.
    fn ask_ai(&mut self, ideas: bool, rounds: Rounds) {
        let (tx, rx) = mpsc::channel();
        let program = crate::ide::claude::Finder::system().locate(self.forms.prefs.agent.program());
        let room = crate::settings::config_dir().join("jam").join("ai-room");
        let wake = self.jam.ctx.clone();
        std::thread::spawn(move || {
            let answer = if ideas { Answer::Ideas(ai::ideas(&program, &room, &rounds)) } else { Answer::Page(ai::concept(&program, &room, &rounds).map(Box::new)) };
            let _ = tx.send(answer);
            if let Some(ctx) = wake {
                ctx.request_repaint();
            }
        });
        self.jam.round.ai = Some(rx);
        self.jam.round.ai_last = Some(Instant::now());
        self.game_master(|r, _| {
            r.say(if ideas { "the AI thinks of ideas…" } else { "the AI writes the page…" });
            Ok(())
        });
    }

    /// The AI's answer, once it came: into the round.
    fn jam_ai_answers(&mut self) {
        let Some(rx) = &self.jam.round.ai else { return };
        let answer = match rx.try_recv() {
            Ok(a) => a,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.jam.round.ai = None;
                return;
            }
        };
        self.jam.round.ai = None;
        match answer {
            Answer::Page(Ok(concept)) => {
                self.game_master(|r, _| {
                    let text = ai::page(&concept, &r.ideas);
                    for c in concept.comments.iter().take(8) {
                        let _ = r.comment(Author::ai(), c.idea, &c.text);
                    }
                    r.ai_ups = concept.ups.iter().copied().filter(|id| r.ideas.iter().any(|i| i.id == *id)).take(crate::jam::round::UPS).collect();
                    r.set_page(&text, concept.builds.clone(), concept.leaves.clone(), "AI")?;
                    r.say("the AI wrote the page");
                    Ok(())
                });
            }
            Answer::Ideas(Ok(ideas)) => {
                self.game_master(|r, _| {
                    for idea in &ideas {
                        let _ = r.idea(Author::ai(), idea);
                    }
                    r.say(&format!("the AI added {} ideas", ideas.len()));
                    Ok(())
                });
            }
            Answer::Page(Err(e)) | Answer::Ideas(Err(e)) => {
                let line = format!("the AI could not answer: {e:#}");
                self.game_master(|r, _| {
                    r.say(&line);
                    Ok(())
                });
                self.report(Kind::Error, format!("JAM: {line}"), None);
            }
        }
    }
}
