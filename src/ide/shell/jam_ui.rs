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
    /// The guest's own changes the host's files would overwrite, asked.
    own: Option<Vec<String>>,
    /// The file this machine was last said to have open.
    told: Option<Option<String>>,
    /// The shared text open as last given to the JAM: its path, the code
    /// view's revision and text then; the cursor last said, and when.
    synced: Option<(String, u64, String)>,
    cursor_said: Option<(Option<Chosen>, std::time::Instant)>,
    /// The window's egui, for the text's cursor between frames.
    ctx: Option<egui::Context>,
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
        let read_only = jam.holder(&path).is_some_and(|h| Some(h) != me);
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
            .width(400.0)
            .frame(egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(egui::Margin::same(14)))
            .show(|ui| self.jam_popup(ui));
    }

    fn jam_popup(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        let Some(jam) = &mut self.jam.jam else {
            self.jam_start(ui);
            return;
        };
        let (mut let_in, mut away, mut removed, mut leave, mut go_to) = (None, None, None, false, None);
        if jam.hosting() {
            match (jam.code(), jam.ticket()) {
                (Some(code), _) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("CODE {code}")).heading().color(ACCENT));
                        if ui.button("COPY").on_hover_text("Copies the code: say it or send it to those who join.").clicked() {
                            ui.ctx().copy_text(code.to_string());
                        }
                    });
                }
                (None, Some(_)) if crate::net::quic::matchmaker_known() => {
                    ui.label(RichText::new("ASKING FOR A CODE…").color(QUIET));
                }
                (None, Some(_)) => {}
                (None, None) => {
                    ui.label(RichText::new("STARTING…").color(QUIET));
                }
            }
            if let Some(ticket) = jam.ticket()
                && ui.small_button("COPY THE TICKET").on_hover_text("A long line to send instead of the code, where the code does not work.").clicked()
            {
                ui.ctx().copy_text(ticket.to_string());
            }
            for (knock, signs) in jam.knocking() {
                let Some(name) = &knock.name else { continue };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} SAYS {signs}", name.to_uppercase())).color(TEXT)).on_hover_text("Let in only if they say these four signs to you: then it is them.");
                    if ui.button("LET IN").clicked() {
                        let_in = Some(knock.peer);
                    }
                    if ui.small_button("TURN AWAY").on_hover_text("They cannot ask again in this JAM.").clicked() {
                        away = Some(knock.peer);
                    }
                });
            }
        } else {
            match jam.standing() {
                Some(Standing::Asking) => match jam.signs() {
                    Some(signs) => {
                        ui.label(RichText::new(format!("SAY {signs}")).heading().color(ACCENT)).on_hover_text("The host sees the same four signs and lets you in.");
                    }
                    None => {
                        ui.label(RichText::new("CONNECTING…").color(QUIET));
                    }
                },
                Some(Standing::In { .. }) => {
                    let (files, bytes) = jam.to_come();
                    if files > 0 {
                        ui.label(RichText::new(format!("{files} FILES TO COME ({:.1} MB)", bytes as f64 / 1e6)).color(QUIET));
                    }
                }
                _ => {}
            }
        }
        let me = jam.slot();
        let (locks, hosting) = (jam.locks(), jam.hosting());
        let mut take_back = None;
        for p in jam.people() {
            ui.horizontal(|ui| {
                let colour = COLOURS[p.slot as usize % 4];
                ui.label(RichText::new("●").color(if p.away { QUIET } else { colour }));
                let mut name = p.name.to_uppercase();
                if Some(p.slot) == me {
                    name.push_str(" (YOU)");
                }
                let named = ui.add(egui::Label::new(RichText::new(name).color(TEXT)).sense(egui::Sense::click()));
                let editing: Vec<&str> = locks.iter().filter(|(path, s)| *s == p.slot && !path.ends_with('/')).map(|(path, _)| path.as_str()).collect();
                if !editing.is_empty() {
                    ui.label(RichText::new(format!("EDITS {}", editing.join(", "))).small().color(COLOURS[p.slot as usize % 4]));
                }
                if let Some(open) = &p.open {
                    let named = named.on_hover_text(format!("Has {open} open: a click opens it here."));
                    if named.clicked() {
                        go_to = Some(open.clone());
                    }
                    ui.add(egui::Label::new(RichText::new(open).small().color(QUIET)).truncate());
                }
                if p.away {
                    ui.label(RichText::new("AWAY").small().color(WARNING)).on_hover_text("Their connection is lost; their place is kept a few minutes.");
                }
                for (held, _) in locks.iter().filter(|(_, s)| *s == p.slot && p.slot != 0) {
                    if hosting && ui.small_button("TAKE BACK").on_hover_text(format!("{held} is theirs while their editor is open: takes it back (what they change after it no longer counts).")).clicked() {
                        take_back = Some(held.clone());
                    }
                }
                if jam.hosting() && p.slot != 0 && ui.small_button("REMOVE").on_hover_text("Takes them out of the JAM; they cannot come back to it.").clicked() {
                    removed = Some(p.slot);
                }
            });
        }
        ui.add_space(4.0);
        let (word, tip) = if jam.hosting() { ("END JAM", "Ends the JAM for everyone. Every copy stays where it is.") } else { ("LEAVE JAM", "Leaves the JAM. Your copy of the game stays.") };
        if ui.button(word).on_hover_text(tip).clicked() {
            leave = true;
        }
        if let Some(path) = take_back {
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
        if let Some(path) = go_to
            && self.files.has(&path)
        {
            self.open(&path);
        }
    }

    /// The popup without a JAM: the name, HOST JAM, JOIN JAM.
    fn jam_start(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("NAME").color(QUIET));
            let mut name = self.forms.prefs.name.clone().unwrap_or_else(crate::net::machine::machine_name);
            if ui.add(egui::TextEdit::singleline(&mut name).char_limit(crate::jam::wire::MOST_NAME).desired_width(200.0)).on_hover_text("What the others see of you.").changed() {
                self.forms.prefs.name = Some(name);
                let _ = self.keep_prefs();
            }
        });
        if ui.button("HOST JAM").on_hover_text("Makes a JAM of this game: up to three others join by its code and make it with you. Your folder is the game.").clicked() {
            self.host_jam();
        }
        if !self.jam.problems.is_empty() {
            ui.label(RichText::new("THIS FOLDER CANNOT GO INTO A JAM:").color(ERROR));
            for p in &self.jam.problems {
                ui.add(egui::Label::new(RichText::new(p).small().color(TEXT)).wrap());
            }
        }
        ui.separator();
        let mut join = false;
        ui.horizontal(|ui| {
            let field = ui.add(egui::TextEdit::singleline(&mut self.jam.joining).hint_text("CODE OR TICKET").desired_width(220.0));
            join = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            join |= ui.add_enabled(!self.jam.joining.trim().is_empty(), egui::Button::new("JOIN JAM")).on_hover_text("Joins the JAM of that code: a copy of the game comes into your projects folder.").clicked();
        });
        if join {
            self.join_jam();
        }
        if let Some(why) = &self.jam.over {
            ui.add(egui::Label::new(RichText::new(why.to_uppercase()).small().color(QUIET)).wrap());
        }
    }

    /// The guest's own changes the host's files would overwrite: asked once.
    pub(super) fn jam_question(&mut self, ui: &mut egui::Ui) {
        let Some(list) = &self.jam.own else { return };
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("jam own changes")).frame(egui::Frame::popup(ui.style()).fill(PANEL).inner_margin(egui::Margin::same(18))).show(ui.ctx(), |ui| {
            ui.set_max_width(460.0);
            ui.label(RichText::new("YOUR COPY CHANGED SINCE THE LAST JAM").color(ACCENT));
            ui.label(RichText::new("The host's files take their place; files only you have go to the trash.").small().color(QUIET));
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for path in list {
                    ui.label(RichText::new(path).small().color(TEXT));
                }
            });
            ui.horizontal(|ui| {
                if ui.button("TAKE THE HOST'S").clicked() {
                    answer = Some(true);
                }
                if ui.button("LEAVE THE JAM").clicked() {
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
