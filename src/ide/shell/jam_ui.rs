//! GAME JAM in the IDE (`docs/multiplayer-plan.md`, "Joining a JAM"): JAM
//! in the bar beside OPEN and NEW, HOST JAM (the folder checked first, then
//! the code to say or send) and JOIN JAM (a code or a ticket); while one
//! runs, who is there in their colours, who asks in with the four signs to
//! say, LET IN, REMOVE, END or LEAVE; the files others have open marked in
//! the list. The JAM itself (`crate::jam::Jam`) lives on with the window
//! when the IDE opens another game: a guest's copy, once written, opens.

use super::*;
use crate::gui::WARNING;
use crate::jam::{Happened, Jam, Places, Standing};

/// The people's colours by their places: the host's the IDE's own accent.
pub const COLOURS: [egui::Color32; 4] = [ACCENT, egui::Color32::from_rgb(110, 196, 190), egui::Color32::from_rgb(226, 132, 164), egui::Color32::from_rgb(160, 146, 236)];

/// What is chosen in a text: its path, from, to.
type Chosen = (String, usize, usize);

/// The JAM, and what its part of the window keeps.
#[derive(Default)]
pub struct JamState {
    pub jam: Option<Jam>,
    /// What wakes the window when the network brought something.
    wake: Option<crate::net::quic::Wake>,
    /// The code or ticket typed to join.
    pub(super) joining: String,
    /// What stands in the way of hosting this folder.
    pub(super) problems: Vec<String>,
    /// Why the last JAM ended here.
    pub(super) over: Option<String>,
    /// SERVER's field as typed (None: not read yet; empty: ours), and why
    /// the line in it was not taken.
    pub(super) server: Option<String>,
    server_trouble: Option<String>,
    /// What COPY copied last, and when (COPIED shows a moment).
    copied: Option<(&'static str, std::time::Instant)>,
    /// The guest's own changes the host's files would overwrite, asked.
    own: Option<Vec<String>>,
    /// The file this machine was last said to have open.
    told: Option<Option<String>>,
    /// The shared text open as last given to the JAM: its path, the code
    /// view's revision and text then; the cursor last said, and when.
    synced: Option<(String, u64, String)>,
    cursor_said: Option<(Option<Chosen>, std::time::Instant)>,
    /// The window's egui, for the text's cursor between frames.
    pub(super) ctx: Option<egui::Context>,
    /// The round's part of the window; something new came in the round
    /// while its panel was not shown, and what was seen of it last.
    pub(super) round: super::round_ui::RoundUi,
    pub(super) build: super::build_ui::BuildUi,
    pub(super) news: bool,
    round_seen: (u32, u8, usize, usize, usize, u32),
    /// Files to open in an editor once held (asked of the host), with
    /// what they hold and when asked.
    pending: Vec<(String, Vec<String>, std::time::Instant)>,
    /// Where a test keeps what a JAM brings, and how it reaches the others
    /// (else this machine's places, `net::quic::reach`).
    #[cfg(test)]
    pub here: Option<(Places, crate::net::quic::Reach)>,
}

impl Shell {
    /// The JAM the window kept (from the game before), and what wakes it.
    pub fn with_jam(mut self, jam: Option<Jam>, wake: crate::net::quic::Wake) -> Self {
        self.jam.jam = jam;
        self.jam.wake = Some(wake);
        self
    }

    /// The JAM, if one runs.
    pub fn jam_mut(&mut self) -> Option<&mut Jam> {
        self.jam.jam.as_mut()
    }

    /// The JAM, handed back to the window as the game closes.
    pub fn take_jam(&mut self) -> Option<Jam> {
        self.jam.jam.take()
    }

    /// Whether a JAM runs, this machine hosting it.
    pub fn jam_on(&self) -> bool {
        self.jam.jam.is_some()
    }

    pub fn hosting_jam(&self) -> bool {
        self.jam.jam.as_ref().is_some_and(Jam::hosting)
    }

    /// The name this machine goes by in a JAM.
    fn jam_name(&self) -> String {
        self.forms.prefs.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(crate::net::machine::machine_name)
    }

    fn places(&self) -> (Places, crate::net::quic::Reach) {
        #[cfg(test)]
        if let Some(here) = &self.jam.here {
            return here.clone();
        }
        (Places::here(&self.forms.prefs.projects_dir()), crate::net::quic::reach())
    }

    /// HOST JAM: the folder checked; with nothing in the way, hosted.
    pub(super) fn host_jam(&mut self) {
        self.flush();
        let (folder, _) = crate::jam::check(&self.dir);
        self.jam.problems = folder.problems;
        if !self.jam.problems.is_empty() {
            return;
        }
        let (places, reach) = self.places();
        match Jam::host(&self.dir, &self.title, &self.jam_name(), places, reach, self.jam.wake.clone()) {
            Ok(jam) => {
                self.jam.jam = Some(jam);
                self.jam.over = None;
                self.jam.told = None;
            }
            Err(e) => self.jam.problems = vec![format!("{e:#}")],
        }
    }

    /// JOIN JAM: the code or ticket typed.
    pub(super) fn join_jam(&mut self) {
        let text = self.jam.joining.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.flush();
        let (places, reach) = self.places();
        self.jam.jam = Some(Jam::join(&text, &self.jam_name(), places, reach, self.jam.wake.clone()));
        (self.jam.over, self.jam.told, self.jam.problems) = (None, None, Vec::new());
    }

    /// What the JAM brought since: OUTPUT's lines, the guest's copy opened
    /// once written, its own changes asked about, the end. Whether anything
    /// shows anew.
    pub(super) fn jam_tick(&mut self, now: std::time::Instant) -> bool {
        // What was typed here first, on the text as it was: then what came.
        let mut changed = self.jam_sync();
        let Some(jam) = &mut self.jam.jam else { return changed };
        let happened = jam.pump(now);
        // What this machine has open, said when it changes.
        let open = self.memory.open.clone();
        if jam.slot().is_some() && self.jam.told.as_ref() != Some(&open) && jam.folder() == Some(self.dir.as_path()) {
            jam.opened(open.clone());
            self.jam.told = Some(open);
        }
        changed |= !happened.is_empty();
        changed |= self.jam_sync();
        self.jam_pending(now);
        self.jam_watch_agent(now);
        self.jam_review();
        if let Some(r) = self.jam.jam.as_ref().and_then(|j| j.rounds()) {
            let comments: usize = r.ideas.iter().map(|i| i.comments.len()).sum();
            let seen = (r.number, r.phase as u8, r.ideas.len() + comments, r.notes.len(), r.said.len(), r.page.as_ref().map_or(0, |p| p.rev));
            if seen != self.jam.round_seen {
                self.jam.round_seen = seen;
                self.jam.news |= !self.below.jam_shown;
                changed = true;
            }
        }
        for h in happened {
            match h {
                Happened::Said(line) => self.report(Kind::Note, format!("JAM: {line}"), None),
                Happened::Copied { folder, written, first } => {
                    if first && folder != self.dir {
                        self.report(Kind::Note, format!("JAM: the game's copy is in {}", folder.display()), None);
                        self.leave_for(folder);
                    } else if !written.is_empty() {
                        self.report(Kind::Note, format!("JAM: {} from the host", written.join(", ")), None);
                    }
                }
                Happened::OwnChanges(list) => self.jam.own = Some(list),
                // The host's PLAY: joined at once (once more after an
                // APPLY); stopped for all.
                Happened::Play(Some(set)) => {
                    if self.jam.jam.as_ref().is_some_and(|j| j.folder() == Some(self.dir.as_path())) {
                        self.flush();
                        self.asks.push(Ask::JamJoin(set));
                    }
                }
                Happened::Play(None) => {
                    if self.stage.is_some() {
                        self.report(Kind::Note, "JAM: the host stopped PLAY", None);
                        self.asks.push(Ask::Stop);
                    }
                }
                Happened::Over(why) => {
                    self.report(Kind::Note, format!("JAM: {why}"), None);
                    self.jam.over = Some(why);
                    self.jam.jam = None;
                    self.jam.own = None;
                    break;
                }
            }
        }
        changed
    }

    /// The shared text open and the JAM in step: what was typed here goes
    /// to the JAM (the change from the text given last: one stretch, its
    /// start and end kept), the others' changes come into the text (the
    /// cursor moving with them), the cursor is said (ten times a second at
    /// most), the others' cursors are painted. A text just opened shows
    /// the JAM's.
    pub(super) fn jam_sync(&mut self) -> bool {
        let Some(jam) = &mut self.jam.jam else {
            self.jam.synced = None;
            if let Some(Shown::Code(buffer)) = &mut self.shown {
                buffer.unshare();
            }
            return false;
        };
        let path = match self.memory.open.clone() {
            Some(p) if jam.shares(&p) && jam.folder() == Some(self.dir.as_path()) => p,
            _ => {
                self.jam.synced = None;
                if let Some(Shown::Code(buffer)) = &mut self.shown {
                    buffer.unshare();
                }
                if self.jam.cursor_said.as_ref().is_some_and(|(c, _)| c.is_some()) {
                    jam.cursor(None);
                    self.jam.cursor_said = Some((None, std::time::Instant::now()));
                }
                let _ = jam.take_shown();
                return false;
            }
        };
        let Some(Shown::Code(buffer)) = &mut self.shown else { return false };
        buffer.shared = true;
        let me = jam.slot();
        let resting = jam.rounds().is_some_and(|r| r.phase == crate::jam::round::Phase::Building);
        let read_only = resting || jam.holder(&path).is_some_and(|h| Some(h) != me);
        if buffer.code.read_only != read_only {
            buffer.code.read_only = read_only;
        }
        let (mut changed, mut refused) = (false, false);
        match &self.jam.synced {
            Some((p, revision, text)) if *p == path => {
                if buffer.code.revision() != *revision {
                    let change = crate::jam::Change::between(text, buffer.code.text());
                    if jam.edit(&path, change).is_err() {
                        buffer.code.set_text(jam.view(&path).unwrap_or_default().to_string());
                        changed = true;
                        refused = true;
                    }
                }
            }
            _ => {
                let view = jam.view(&path).unwrap_or_default();
                if buffer.code.text() != view {
                    buffer.code.set_text(view.to_string());
                    changed = true;
                }
            }
        }
        let id = egui::Id::unique(("code", path.as_str()));
        let ctx = self.jam.ctx.clone();
        for (p, change) in jam.take_shown() {
            if p != path {
                continue;
            }
            changed = true;
            match change.apply(buffer.code.text()) {
                Ok(text) => {
                    let chosen = ctx.as_ref().and_then(|c| buffer.code.selection(c, id));
                    buffer.code.set_text(text);
                    if let (Some(ctx), Some((from, to))) = (&ctx, chosen) {
                        buffer.code.put_selection(ctx, id, change.place(from, false), change.place(to, false));
                    }
                }
                Err(_) => buffer.code.set_text(jam.view(&path).unwrap_or_default().to_string()),
            }
        }
        self.jam.synced = Some((path.clone(), buffer.code.revision(), buffer.code.text().to_string()));
        // The cursor, said when it moved, ten times a second at most.
        if let Some(ctx) = &ctx {
            let at = buffer.code.selection(ctx, id).map(|(a, b)| (path.clone(), a, b));
            let now = std::time::Instant::now();
            let due = self.jam.cursor_said.as_ref().is_none_or(|(said, when)| *said != at && now.duration_since(*when) >= std::time::Duration::from_millis(100));
            if due {
                jam.cursor(at.as_ref().map(|(p, a, b)| (p.as_str(), *a, *b)));
                self.jam.cursor_said = Some((at, now));
            }
        }
        let people = jam.people();
        let name = |slot: u8| people.iter().find(|p| p.slot == slot).map_or(String::new(), |p| p.name.clone());
        let others: Vec<_> = jam.cursors().into_iter().filter(|(_, p, _, _)| *p == path).map(|(slot, _, a, h)| (COLOURS[slot as usize % 4], name(slot), a, h)).collect();
        if others != buffer.code.others {
            buffer.code.others = others;
            changed = true;
        }
        if refused {
            self.report(Kind::Error, format!("JAM: {path} would hold more than a JAM's text may ({} MB): the change was not taken", crate::jam::texts::MOST_TEXT >> 20), None);
        }
        changed
    }

    /// Ctrl+Z, Ctrl+Y (or Ctrl+Shift+Z) and UNDO in a shared text: one's own
    /// last step back or again, never another's. Whether it was the JAM's.
    pub(super) fn jam_step(&mut self, forth: bool) -> bool {
        let Some(path) = self.memory.open.clone() else { return false };
        if !self.jam.jam.as_ref().is_some_and(|j| j.shares(&path)) {
            return false;
        }
        self.jam_sync();
        let Some(jam) = &mut self.jam.jam else { return false };
        let Some(Shown::Code(buffer)) = &mut self.shown else { return true };
        let Some(change) = jam.step(&path, forth) else { return true };
        if let Ok(text) = change.apply(buffer.code.text()) {
            buffer.code.set_text(text);
        } else {
            buffer.code.set_text(jam.view(&path).unwrap_or_default().to_string());
        }
        // The cursor where the step was.
        let at = change.steps().first().map_or(0, |s| if let crate::jam::ot::Step::Retain(n) = s { *n } else { 0 });
        if let Some(ctx) = &self.jam.ctx {
            let id = egui::Id::unique(("code", path.as_str()));
            buffer.code.put_cursor(ctx, id, at);
        }
        self.jam.synced = Some((path, buffer.code.revision(), buffer.code.text().to_string()));
        true
    }

    /// The JAM's keys in a shared text open, before the text takes them.
    pub(super) fn jam_keys(&mut self, ui: &mut egui::Ui) {
        self.jam.ctx = Some(ui.ctx().clone());
        let shared = self.memory.open.as_ref().is_some_and(|p| self.jam.jam.as_ref().is_some_and(|j| j.shares(p)));
        if !shared || self.stage.as_ref().is_some_and(|s| s.shown) {
            return;
        }
        let (back, forth) = ui.input_mut(|i| {
            let forth = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
            (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), forth)
        });
        if back {
            self.jam_step(false);
        }
        if forth {
            self.jam_step(true);
        }
    }

    /// Whether an editor may open on `path` (holding `held`): without a
    /// JAM, or held now; asked of the host, it opens once held; held by
    /// another, it is said.
    pub fn jam_may_edit(&mut self, path: &str, held: &[String]) -> bool {
        let Some(jam) = &mut self.jam.jam else { return true };
        if jam.rounds().is_some_and(|r| r.phase == crate::jam::round::Phase::Building) {
            self.tell("THE FILES REST WHILE THE AGENT BUILDS: the editor opens once the round is built or cancelled.".into());
            return false;
        }
        match jam.lock(held) {
            crate::jam::Lock::Held => true,
            crate::jam::Lock::Asked => {
                if !self.jam.pending.iter().any(|(p, _, _)| p == path) {
                    self.jam.pending.push((path.to_string(), held.to_vec(), std::time::Instant::now()));
                }
                false
            }
            crate::jam::Lock::Taken(slot) => {
                let name = jam.people().into_iter().find(|p| p.slot == slot).map_or_else(|| "SOMEONE".into(), |p| p.name.to_uppercase());
                self.tell(format!("{name} EDITS {}: it opens here once they close it (the text shows read only meanwhile).", path.to_uppercase()));
                false
            }
        }
    }

    /// An editor closed: what it held given back.
    pub fn jam_unlock(&mut self, held: &[String]) {
        if let Some(jam) = &mut self.jam.jam {
            jam.unlock(held);
        }
    }

    /// Editors asked for, opened once the host gave them their files.
    fn jam_pending(&mut self, now: std::time::Instant) {
        let Some(jam) = &self.jam.jam else {
            self.jam.pending.clear();
            return;
        };
        let me = jam.slot();
        let mut open = Vec::new();
        let mut taken = Vec::new();
        self.jam.pending.retain(|(path, held, at)| {
            let holders: Vec<Option<u8>> = held.iter().map(|p| jam.holder(p)).collect();
            if holders.iter().all(|h| *h == me && me.is_some()) {
                open.push(path.clone());
                false
            } else if let Some(other) = holders.iter().flatten().find(|h| Some(**h) != me) {
                taken.push((path.clone(), *other));
                false
            } else {
                now.duration_since(*at) < std::time::Duration::from_secs(10)
            }
        });
        let people = jam.people();
        for path in open {
            self.ask_edit(path);
        }
        for (path, slot) in taken {
            let name = people.iter().find(|p| p.slot == slot).map_or_else(|| "SOMEONE".into(), |p| p.name.to_uppercase());
            self.tell(format!("{name} EDITS {}: it opens here once they close it (the text shows read only meanwhile).", path.to_uppercase()));
        }
    }

    /// The colours of the others by the file each has open.
    pub(super) fn jam_marks(&self) -> std::collections::BTreeMap<String, Vec<egui::Color32>> {
        let mut marks: std::collections::BTreeMap<String, Vec<egui::Color32>> = Default::default();
        let Some(jam) = &self.jam.jam else { return marks };
        let me = jam.slot();
        for p in jam.people() {
            if let (Some(open), false, false) = (p.open, p.away, Some(p.slot) == me) {
                marks.entry(open).or_default().push(COLOURS[p.slot as usize % 4]);
            }
        }
        marks
    }

    /// JAM in the bar: a button with the people's colours while one runs,
    /// its popup what can be done.
    pub(super) fn jam_button(&mut self, ui: &mut egui::Ui) {
        let mut job = egui::text::LayoutJob::default();
        let font = TextStyle::Button.resolve(ui.style());
        job.append("JAM", 0.0, egui::TextFormat::simple(font.clone(), TEXT));
        if let Some(jam) = &self.jam.jam {
            for p in jam.people() {
                let colour = if p.away { QUIET } else { COLOURS[p.slot as usize % 4] };
                job.append("●", 6.0, egui::TextFormat::simple(font.clone(), colour));
            }
        }
        let button = ui.add(egui::Button::new(job).selected(self.jam.jam.is_some())).on_hover_text("Make this game together with up to three others: host a JAM, or join one by its code.");
        egui::Popup::from_toggle_button_response(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .align(egui::RectAlign::BOTTOM_START)
            .gap(6.0)
            .width(POPUP_WIDTH)
            .frame(egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(egui::Margin::same(POPUP_MARGIN as i8)))
            .show(|ui| {
                ui.set_width(POPUP_WIDTH);
                ui.spacing_mut().item_spacing.y = 6.0;
                self.jam_popup(ui)
            });
    }

    fn jam_popup(&mut self, ui: &mut egui::Ui) {
        let Some(jam) = &mut self.jam.jam else {
            self.jam_start(ui);
            return;
        };
        let now = std::time::Instant::now();
        let (mut let_in, mut away, mut removed, mut leave, mut go_to, mut copied) = (None, None, None, false, None, None);
        if jam.hosting() {
            match (jam.code(), jam.ticket()) {
                (Some(code), _) => {
                    caption(ui, "CODE");
                    ui.horizontal(|ui| {
                        tiles(ui, code, ACCENT);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if copy_button(ui, &self.jam.copied, "code", now, "COPY", TEXT).on_hover_text("Copies the code to say or send to those who join.").clicked() {
                                ui.ctx().copy_text(code.to_string());
                                copied = Some("code");
                            }
                        });
                    });
                }
                (None, Some(_)) if crate::net::quic::matchmaker_known() => {
                    caption(ui, "CODE");
                    ui.label(RichText::new("ASKING FOR A CODE…").color(QUIET));
                }
                (None, Some(_)) => {}
                (None, None) => {
                    ui.label(RichText::new("STARTING…").color(QUIET));
                }
            }
            if let Some(ticket) = jam.ticket() {
                let colour = if jam.code().is_some() { QUIET } else { TEXT };
                let button = copy_button(ui, &self.jam.copied, "ticket", now, "COPY THE TICKET", colour);
                if button.on_hover_text("A long line to send instead of the code, where the code does not work.").clicked() {
                    ui.ctx().copy_text(ticket.to_string());
                    copied = Some("ticket");
                }
            }
            let knocks: Vec<_> = jam.knocking().into_iter().filter(|(k, _)| k.name.is_some()).collect();
            if !knocks.is_empty() {
                gap(ui);
                caption(ui, "ASKING IN");
            }
            for (knock, signs) in knocks {
                let name = knock.name.clone().unwrap_or_default();
                card(ui, ACCENT, |ui| {
                    ui.label(RichText::new(name.to_uppercase()).color(TEXT));
                    ui.horizontal(|ui| {
                        tiles(ui, &signs, TEXT).on_hover_text("Let in only if they say these four signs to you: then it is them.");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("TURN AWAY").on_hover_text("They cannot ask again in this JAM.").clicked() {
                                away = Some(knock.peer);
                            }
                            if ui.button(RichText::new("LET IN").color(ACCENT)).clicked() {
                                let_in = Some(knock.peer);
                            }
                        });
                    });
                });
            }
        } else {
            match jam.standing() {
                Some(Standing::Asking) => match jam.signs() {
                    Some(signs) => {
                        caption(ui, "SAY");
                        tiles(ui, signs, ACCENT).on_hover_text("The host sees the same four signs and lets you in.");
                        ui.label(RichText::new("WAITING FOR THE HOST…").small().color(QUIET));
                    }
                    None => {
                        ui.label(RichText::new("CONNECTING…").color(QUIET));
                    }
                },
                Some(Standing::In { title, .. }) => {
                    caption(ui, "GAME");
                    ui.label(RichText::new(title.to_uppercase()).color(ACCENT));
                    let (files, bytes) = jam.to_come();
                    if files > 0 {
                        ui.label(RichText::new(format!("{files} FILES TO COME · {:.1} MB", bytes as f64 / 1e6)).small().color(QUIET));
                    }
                    if jam.reconnecting() {
                        ui.label(RichText::new("CONNECTING AGAIN…").small().color(WARNING));
                    }
                }
                _ => {
                    ui.label(RichText::new("CONNECTING…").color(QUIET));
                }
            }
        }
        let me = jam.slot();
        let (locks, hosting, people) = (jam.locks(), jam.hosting(), jam.people());
        let mut take_back = Vec::new();
        if !people.is_empty() {
            gap(ui);
            caption(ui, &format!("PEOPLE {}/{}", people.len(), COLOURS.len()));
        }
        for p in &people {
            let colour = if p.away { QUIET } else { COLOURS[p.slot as usize % 4] };
            ui.horizontal(|ui| {
                dot(ui, colour);
                let named = ui.add(egui::Label::new(RichText::new(p.name.to_uppercase()).color(TEXT)).sense(egui::Sense::click()));
                if Some(p.slot) == me {
                    ui.label(RichText::new("YOU").small().color(QUIET));
                }
                if p.away {
                    ui.label(RichText::new("AWAY").small().color(WARNING)).on_hover_text("Their connection is lost; their place is kept a few minutes.");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if hosting && p.slot != 0 && ui.small_button("REMOVE").on_hover_text("Takes them out of the JAM; they cannot come back to it.").clicked() {
                        removed = Some(p.slot);
                    }
                    if let Some(open) = &p.open {
                        let file = ui.add(egui::Label::new(RichText::new(open).small().color(QUIET)).truncate().sense(egui::Sense::click()));
                        if file.on_hover_text(format!("{open}: a click opens it here.")).clicked() || named.clicked() {
                            go_to = Some(open.clone());
                        }
                    }
                });
            });
            let held: Vec<&String> = locks.iter().filter(|(_, s)| *s == p.slot).map(|(path, _)| path).collect();
            let editing: Vec<&str> = held.iter().filter(|path| !path.ends_with('/')).map(|path| path.as_str()).collect();
            if !editing.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(DOT_ROOM);
                    ui.add(egui::Label::new(RichText::new(format!("EDITS {}", editing.join(", "))).small().color(colour)).truncate());
                    if hosting && p.slot != 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("TAKE BACK").on_hover_text("Theirs while their editor is open: takes it back (what they change after it no longer counts).").clicked() {
                                take_back = held.iter().map(|p| p.to_string()).collect();
                            }
                        });
                    }
                });
            }
        }
        ui.separator();
        let (word, tip) = if hosting { ("END JAM", "Ends the JAM for everyone. Every copy stays where it is.") } else { ("LEAVE JAM", "Leaves the JAM. Your copy of the game stays.") };
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(RichText::new(word).color(ERROR)).on_hover_text(tip).clicked() {
                leave = true;
            }
        });
        for path in take_back {
            jam.take_back(&path);
        }
        if let Some(peer) = let_in {
            jam.let_in(peer);
        }
        if let Some(peer) = away {
            jam.turn_away(peer);
        }
        if let Some(slot) = removed {
            jam.remove(slot);
        }
        if leave {
            jam.leave();
        }
        if let Some(what) = copied {
            self.jam.copied = Some((what, now));
            ui.ctx().request_repaint_after(COPIED_SHOWN);
        }
        if let Some(path) = go_to
            && self.files.has(&path)
        {
            self.open(&path);
        }
    }

    /// The popup without a JAM: the name, HOST JAM, JOIN JAM.
    fn jam_start(&mut self, ui: &mut egui::Ui) {
        caption(ui, "YOUR NAME");
        let mut name = self.forms.prefs.name.clone().unwrap_or_else(crate::net::machine::machine_name);
        if ui.add(egui::TextEdit::singleline(&mut name).char_limit(crate::jam::wire::MOST_NAME).desired_width(f32::INFINITY)).on_hover_text("What the others see of you.").changed() {
            self.forms.prefs.name = Some(name);
            let _ = self.keep_prefs();
        }
        gap(ui);
        caption(ui, "HOST THIS GAME");
        let wide = egui::vec2(ui.available_width(), 32.0);
        if ui.add_sized(wide, egui::Button::new(RichText::new("HOST JAM").color(ACCENT))).on_hover_text("Makes a JAM of this game: up to three others join by its code and make it with you. Your folder is the game.").clicked() {
            self.host_jam();
        }
        if !self.jam.problems.is_empty() {
            card(ui, ERROR, |ui| {
                ui.label(RichText::new("NOT READY FOR A JAM").small().color(ERROR));
                for p in &self.jam.problems {
                    ui.add(egui::Label::new(RichText::new(p).small().color(TEXT)).wrap());
                }
            });
        }
        gap(ui);
        caption(ui, "JOIN ONE");
        let mut join = false;
        ui.horizontal(|ui| {
            let button = egui::Button::new(RichText::new("JOIN JAM").color(if self.jam.joining.trim().is_empty() { QUIET } else { ACCENT }));
            let room = ui.available_width() - ui.spacing().item_spacing.x - 110.0;
            let field = ui.add(egui::TextEdit::singleline(&mut self.jam.joining).hint_text("CODE OR TICKET").desired_width(room).min_size(egui::vec2(0.0, 32.0)).align(egui::Align2::LEFT_CENTER));
            join = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            join |= ui.add_enabled(!self.jam.joining.trim().is_empty(), button.min_size(egui::vec2(110.0, 32.0))).on_hover_text("Joins the JAM of that code: a copy of the game comes into your projects folder.").clicked();
        });
        if join && !self.jam.joining.trim().is_empty() {
            self.join_jam();
        }
        if let Some(why) = &self.jam.over {
            ui.add(egui::Label::new(RichText::new(why.to_uppercase()).small().color(QUIET)).wrap());
        }
        gap(ui);
        self.jam_server(ui);
    }

    /// SERVER: the matchmaker and relay a JAM goes through, ours unless a
    /// server line is pasted (`net::quic::set_server`, kept for this
    /// machine, games' NETWORK pages too).
    fn jam_server(&mut self, ui: &mut egui::Ui) {
        caption(ui, "SERVER");
        let line = self.jam.server.get_or_insert_with(|| crate::net::quic::own_server().map(|s| s.line()).unwrap_or_default());
        let field = ui.add(egui::TextEdit::singleline(line).hint_text("OURS").desired_width(f32::INFINITY)).on_hover_text("The server a JAM goes through: ours, or another's server line pasted here. Empty is ours.");
        if field.lost_focus() {
            let typed = line.trim().to_string();
            match crate::net::quic::set_server((!typed.is_empty()).then_some(typed.as_str())) {
                Ok(()) => {
                    self.jam.server = Some(crate::net::quic::own_server().map(|s| s.line()).unwrap_or_default());
                    self.jam.server_trouble = None;
                }
                Err(e) => self.jam.server_trouble = Some(format!("{e:#}")),
            }
        }
        if let Some(why) = &self.jam.server_trouble {
            ui.add(egui::Label::new(RichText::new(why.to_uppercase()).small().color(ERROR)).wrap());
        }
    }

    /// The guest's own changes the host's files would overwrite: asked once.
    pub(super) fn jam_question(&mut self, ui: &mut egui::Ui) {
        let Some(list) = &self.jam.own else { return };
        let mut answer = None;
        let frame = egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(egui::Margin::same(POPUP_MARGIN as i8));
        egui::Modal::new(egui::Id::unique("jam own changes")).frame(frame).show(ui.ctx(), |ui| {
            ui.set_width(POPUP_WIDTH + 80.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(RichText::new("YOUR COPY CHANGED SINCE THE LAST JAM").color(ACCENT));
            gap(ui);
            caption(ui, &format!("CHANGED HERE ({})", list.len()));
            card(ui, QUIET, |ui| {
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for path in list {
                        ui.label(RichText::new(path).small().color(TEXT));
                    }
                });
            });
            gap(ui);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), ui.spacing().interact_size.y), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(RichText::new("TAKE THE HOST'S").color(ACCENT)).on_hover_text("The host's files take the place of these; files only you have go to the trash.").clicked() {
                    answer = Some(true);
                }
                if ui.button("LEAVE THE JAM").on_hover_text("Your copy stays as it is.").clicked() {
                    answer = Some(false);
                }
            });
        });
        if let Some(yes) = answer {
            self.jam.own = None;
            if let Some(jam) = &mut self.jam.jam {
                jam.update_copy(yes);
            }
        }
    }
}

/// The JAM's popup: as wide as a code's tiles and a name's row need, its
/// margin the same on every side.
const POPUP_WIDTH: f32 = 380.0;
const POPUP_MARGIN: f32 = 18.0;
/// The room a person's dot takes at a row's start.
const DOT_ROOM: f32 = 18.0;
/// How long COPY says COPIED.
const COPIED_SHOWN: std::time::Duration = std::time::Duration::from_millis(1500);

/// A caption over a part of the popup: small and quiet.
fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).small().color(QUIET));
}

/// The room between the popup's parts.
fn gap(ui: &mut egui::Ui) {
    ui.add_space(8.0);
}

/// A person's colour, a round dot.
fn dot(ui: &mut egui::Ui, colour: egui::Color32) {
    let size = egui::vec2(DOT_ROOM - ui.spacing().item_spacing.x, ui.spacing().interact_size.y);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 5.0, colour);
}

/// A code or the four signs, each sign on a tile of its own, so it reads
/// sign by sign as it is said.
fn tiles(ui: &mut egui::Ui, text: &str, colour: egui::Color32) -> egui::Response {
    let (w, h, between) = (26.0, 34.0, 5.0);
    let n = text.chars().count() as f32;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(n * w + (n - 1.0).max(0.0) * between, h), egui::Sense::hover());
    let font = TextStyle::Body.resolve(ui.style());
    let edge = ui.visuals().widgets.noninteractive.bg_stroke.color;
    for (i, c) in text.chars().enumerate() {
        let tile = egui::Rect::from_min_size(rect.min + egui::vec2(i as f32 * (w + between), 0.0), egui::vec2(w, h));
        ui.painter().rect(tile, 4.0, GROUND, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, c, font.clone(), colour);
    }
    response
}

/// A framed part of the popup, its edge in `colour`.
fn card(ui: &mut egui::Ui, colour: egui::Color32, inside: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(GROUND).stroke(egui::Stroke::new(1.0, colour.gamma_multiply(0.6))).corner_radius(6.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        inside(ui);
    });
}

/// COPY, saying COPIED a moment after it copied `what`.
fn copy_button(ui: &mut egui::Ui, copied: &Option<(&'static str, std::time::Instant)>, what: &str, now: std::time::Instant, word: &str, colour: egui::Color32) -> egui::Response {
    let done = copied.is_some_and(|(w, when)| w == what && now.duration_since(when) < COPIED_SHOWN);
    ui.small_button(if done { RichText::new("COPIED").color(ACCENT) } else { RichText::new(word).color(colour) })
}
