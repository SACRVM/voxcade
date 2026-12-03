//! A JAM's session without a window: the host and guests talking in
//! memory (each message as bytes, as the network carries it), then over
//! iroh on this machine.

use std::time::{Duration, Instant};

use std::path::{Path, PathBuf};

use super::host::Out;
use super::*;

/// A host and its guests in memory: what each says goes to the other as
/// bytes, a connection closed is gone for both.
struct Room {
    host: Host,
    guests: Vec<(u32, Guest, bool)>,
    now: Instant,
}

impl Room {
    fn new(files: &[(&str, &str)]) -> Self {
        let shared = Shared::of(files.iter().map(|(p, t)| (p.to_string(), t.as_bytes().to_vec())));
        Self { host: Host::new([9; 16], "Beans", "beans", "Host", shared), guests: Vec::new(), now: Instant::now() }
    }

    /// A machine with the key `key` connects as the next peer.
    fn connect(&mut self, key: u8, name: &str, store: &Store) -> u32 {
        let peer = self.guests.len() as u32;
        self.host.joined(peer, [key; 32]);
        self.guests.push((peer, Guest::new(name, store.clone()), true));
        peer
    }

    /// Messages both ways until nothing more is said.
    fn settle(&mut self) {
        loop {
            let mut moved = false;
            for (peer, guest, open) in &mut self.guests {
                if !*open {
                    continue;
                }
                for m in guest.take() {
                    self.host.message(*peer, &m.write());
                    moved = true;
                }
            }
            for out in self.host.take() {
                moved = true;
                match out {
                    Out::Send(peer, bytes) => {
                        if let Some((_, g, true)) = self.guests.get_mut(peer as usize) {
                            g.message(&bytes);
                        }
                    }
                    Out::Close(peer) => {
                        if let Some((_, _, open)) = self.guests.get_mut(peer as usize) {
                            *open = false;
                        }
                    }
                    Out::Changed(..) | Out::Write(..) | Out::Remove(_) | Out::Said(_) | Out::Round => {}
                }
            }
            if !moved {
                return;
            }
        }
    }

    fn guest(&self, peer: u32) -> &Guest {
        &self.guests[peer as usize].1
    }
}

/// Asks in, is let in, gets the files' list and every file into its store;
/// what it opens everyone sees; away and back keeps its place; removed it
/// may not come back; a fifth is told the JAM is full, another build that
/// it needs the same version; the host ends it for all.
#[test]
fn guests_ask_in_get_the_files_and_keep_their_places() {
    let root = crate::scratch::Scratch::new("jam-room");
    let store = Store::at(&root.join("store"));
    let mut room = Room::new(&[("main.lua", "print(1)\n"), ("big.vvx", &"x".repeat(wire::PIECE * 2 + 7))]);
    let anna = room.connect(1, "Anna", &store);
    room.settle();
    assert_eq!(room.guest(anna).standing(), &Standing::Asking);
    assert_eq!(room.host.knocking(), [Knock { peer: anna, key: [1; 32], name: Some("Anna".into()) }]);
    assert!(room.host.let_in(anna));
    room.settle();
    assert!(matches!(room.guest(anna).standing(), Standing::In { slot: 1, .. }));
    let mut anna_guest = std::mem::replace(&mut room.guests[0].1, Guest::new("x", store.clone()));
    let entries = anna_guest.take_manifest().expect("every file in the store");
    room.guests[0].1 = anna_guest;
    assert_eq!(entries.len(), 2);
    for e in &entries {
        assert_eq!(store.get(&e.hash).unwrap().bytes.len() as u64, e.size);
    }
    assert_eq!(room.guest(anna).to_come(), (0, 0));
    // What each has open.
    room.guests[0].1.opened(Some("main.lua".into()));
    room.host.opened(Some("big.vvx".into()));
    room.settle();
    let people = room.guest(anna).people().to_vec();
    assert_eq!(people.iter().map(|p| (p.slot, p.name.as_str(), p.open.as_deref(), p.away)).collect::<Vec<_>>(), [(0, "Host", Some("big.vvx"), false), (1, "Anna", Some("main.lua"), false)]);
    // Two more fill it; a second Anna is numbered.
    let ben = room.connect(2, "Anna", &store);
    let cleo = room.connect(3, "Cleo", &store);
    room.settle();
    assert!(room.host.let_in(ben) && room.host.let_in(cleo));
    room.settle();
    assert_eq!(room.host.people().iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Host", "Anna", "Anna 2", "Cleo"]);
    let dora = room.connect(4, "Dora", &store);
    room.settle();
    assert_eq!(room.guest(dora).standing(), &Standing::Refused(Refusal::Full));
    // Anna's connection is lost: away, her place kept; she comes back by
    // her key and is in again without asking.
    room.host.gone(anna, room.now);
    room.guests[anna as usize].2 = false;
    room.settle();
    assert!(room.guest(cleo).people()[1].away);
    let anna_again = room.connect(1, "Anna", &store);
    room.settle();
    assert!(matches!(room.guest(anna_again).standing(), Standing::In { slot: 1, .. }));
    assert!(!room.host.people()[1].away);
    // Away too long: the place is free.
    room.host.gone(cleo, room.now);
    room.host.tick(room.now + host::AWAY_KEPT);
    assert_eq!(room.host.people().len(), 3);
    // Removed: told, and turned away when it tries again.
    room.host.remove(2);
    room.settle();
    assert_eq!(room.guest(ben).standing(), &Standing::Refused(Refusal::Removed));
    let ben_again = room.connect(2, "Ben", &store);
    room.settle();
    assert_eq!(room.guest(ben_again).standing(), &Standing::Refused(Refusal::Removed));
    // Another build.
    let peer = room.guests.len() as u32;
    room.host.joined(peer, [5; 32]);
    room.guests.push((peer, Guest::built_as("Eve", store.clone(), "elsewhere"), true));
    room.settle();
    assert_eq!(room.guest(peer).standing(), &Standing::Refused(Refusal::OtherBuild));
    // The end.
    room.host.end();
    room.settle();
    assert_eq!(room.guest(anna_again).standing(), &Standing::Ended);
}

/// What a guest may say is a written list: before it is let in only its
/// hello, after it no second hello, nothing broken, no file the JAM does
/// not carry; the host counts what it dropped. A guest drops what is not
/// the host's to say then, and names it would not write.
#[test]
fn messages_off_the_list_are_dropped() {
    let root = crate::scratch::Scratch::new("jam-list");
    let store = Store::at(&root.join("store"));
    let mut room = Room::new(&[("main.lua", "x")]);
    let peer = room.connect(1, "Anna", &store);
    // Before its hello: asking for files, saying what it opened.
    room.host.message(peer, &wire::ToHost::Want(vec!["a".repeat(64)]).write());
    room.host.message(peer, &wire::ToHost::Opened(Some("main.lua".into())).write());
    room.host.message(peer, &[0xff, 1, 2]);
    assert_eq!(room.host.dropped, 3);
    assert!(room.host.take().is_empty());
    assert!(!room.host.let_in(peer), "no hello yet: nothing to let in");
    room.settle();
    assert!(room.host.let_in(peer));
    room.settle();
    let dropped = room.host.dropped;
    room.host.message(peer, &wire::ToHost::Hello { version: wire::VERSION, build: crate::net::machine::COMMIT.into(), name: "again".into() }.write());
    room.host.message(peer, &wire::ToHost::Want(vec!["b".repeat(64)]).write());
    room.host.message(peer + 7, &wire::ToHost::Leave.write());
    assert_eq!(room.host.dropped, dropped + 3);
    assert!(room.host.take().is_empty());
    // The guest: a piece it never wanted, a second welcome.
    let mut guest = Guest::new("Anna", store.clone());
    guest.message(&wire::ToGuest::People(Vec::new()).write());
    assert_eq!(guest.dropped, 1, "not let in yet");
    guest.message(&wire::ToGuest::Welcome { jam: [1; 16], title: "t".into(), game: "../up".into(), slot: 1 }.write());
    assert!(matches!(guest.standing(), Standing::In { game, .. } if game == "jam"));
    guest.message(&wire::ToGuest::Piece { hash: "c".repeat(64), at: 0, size: 1, bytes: vec![1] }.write());
    assert_eq!(guest.dropped, 2);
    let h = store.put(b"x").unwrap();
    guest.message(
        &wire::ToGuest::Manifest(vec![
            Entry { path: "main.lua".into(), size: 1, hash: h.clone() },
            Entry { path: ".claude/settings.json".into(), size: 1, hash: h.clone() },
            Entry { path: "CLAUDE.md".into(), size: 1, hash: h.clone() },
            Entry { path: "a:b".into(), size: 1, hash: h.clone() },
            Entry { path: "MAIN.lua".into(), size: 1, hash: h.clone() },
        ])
        .write(),
    );
    let entries = guest.take_manifest().expect("all there");
    assert_eq!(entries.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["main.lua"]);
    assert_eq!(guest.refused_names.len(), 4, "{:?}", guest.refused_names);
}

/// Over iroh on this machine (no relay, no internet): a guest joins by the
/// host's ticket, says its four signs (the host sees the same), is let in,
/// and its copy is written in its projects folder; joining again it finds
/// the copy, and its own change there is named before it is overwritten.
#[test]
fn a_guest_joins_over_iroh_and_its_copy_is_written() {
    let root = crate::scratch::Scratch::new("jam-iroh");
    let game = root.join("beans");
    std::fs::create_dir_all(game.join("levels")).unwrap();
    std::fs::write(game.join("main.lua"), "print(1)\r\n").unwrap();
    std::fs::write(game.join("conf.lua"), "function conf(c) end\n").unwrap();
    std::fs::write(game.join("levels/a.toml"), "x").unwrap();
    std::fs::write(game.join("CLAUDE.md"), "the host's own").unwrap();
    let place = |name: &str| Places { store: Store::at(&root.join(name).join("store")), book: root.join(name).join("book.toml"), projects: root.join(name).join("projects"), system_trash: false, aside: root.join(name).join("aside") };
    let mut host = Jam::host(&game, "Beans", "Host", place("host"), Reach::Direct, None).unwrap();
    let until = |jams: &mut [&mut Jam], done: &mut dyn FnMut(&mut [&mut Jam], Vec<Happened>) -> bool| {
        let limit = Instant::now() + Duration::from_secs(10);
        while Instant::now() < limit {
            let mut all = Vec::new();
            for j in jams.iter_mut() {
                all.extend(j.pump(Instant::now()));
            }
            if done(jams, all) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    };
    assert!(until(&mut [&mut host], &mut |j, _| j[0].ticket().is_some()));
    let ticket = host.ticket().unwrap().to_string();
    let mut guest = Jam::join(&ticket, "Anna", place("guest"), Reach::Direct, None);
    assert!(until(&mut [&mut host, &mut guest], &mut |j, _| !j[0].knocking().is_empty() && j[1].signs().is_some() && j[0].knocking()[0].0.name.is_some()));
    let (knock, signs) = host.knocking()[0].clone();
    assert_eq!(Some(signs.as_str()), guest.signs(), "both screens show the same signs");
    host.let_in(knock.peer);
    let mut copied = None;
    assert!(until(&mut [&mut host, &mut guest], &mut |_, came| {
        for h in came {
            if let Happened::Copied { folder, written, first } = h {
                copied = Some((folder, written, first));
            }
        }
        copied.is_some()
    }));
    let (folder, written, first) = copied.unwrap();
    assert!(first && folder == root.join("guest/projects/beans"));
    assert_eq!(written.len(), 3);
    assert_eq!(std::fs::read_to_string(folder.join("main.lua")).unwrap(), "print(1)\n", "line ends made \\n");
    assert!(!folder.join("CLAUDE.md").exists());
    assert_eq!(guest.people().len(), 2);
    // Again, after a change of the guest's own.
    guest.leave();
    assert!(until(&mut [&mut host, &mut guest], &mut |j, _| j[0].people().len() == 1));
    std::fs::write(folder.join("main.lua"), "mine").unwrap();
    let mut again = Jam::join(&ticket, "Anna", place("guest"), Reach::Direct, None);
    assert!(until(&mut [&mut host, &mut again], &mut |j, _| !j[0].knocking().is_empty() && j[0].knocking()[0].0.name.is_some()));
    let peer = host.knocking()[0].0.peer;
    host.let_in(peer);
    let mut own = None;
    assert!(until(&mut [&mut host, &mut again], &mut |_, came| {
        for h in came {
            if let Happened::OwnChanges(list) = h {
                own = Some(list);
            }
        }
        own.is_some()
    }));
    assert_eq!(own.unwrap(), ["main.lua"]);
    again.update_copy(true);
    assert_eq!(std::fs::read_to_string(folder.join("main.lua")).unwrap(), "print(1)\n");
    host.leave();
    assert!(until(&mut [&mut host, &mut again], &mut |_, came| came.iter().any(|h| matches!(h, Happened::Over(w) if w.contains("ended")))));
}

/// Pumps every JAM until `done` holds (10 s at most).
fn pump_until(jams: &mut [&mut Jam], done: &mut dyn FnMut(&mut [&mut Jam], Vec<Happened>) -> bool) -> bool {
    let limit = Instant::now() + Duration::from_secs(10);
    while Instant::now() < limit {
        let mut all = Vec::new();
        for j in jams.iter_mut() {
            all.extend(j.pump(Instant::now()));
        }
        if done(jams, all) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

/// A host and a guest over iroh on this machine, the guest's copy written.
fn jam_of_two(root: &Path) -> (Jam, Jam, PathBuf, u32) {
    let game = root.join("beans");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("main.lua"), "function on_tick()\nend\n").unwrap();
    std::fs::write(game.join("conf.lua"), "function conf(c) end\n").unwrap();
    let place = |name: &str| Places { store: Store::at(&root.join(name).join("store")), book: root.join(name).join("book.toml"), projects: root.join(name).join("projects"), system_trash: false, aside: root.join(name).join("aside") };
    let mut host = Jam::host(&game, "Beans", "Host", place("host"), Reach::Direct, None).unwrap();
    assert!(pump_until(&mut [&mut host], &mut |j, _| j[0].ticket().is_some()));
    let ticket = host.ticket().unwrap().to_string();
    let mut guest = Jam::join(&ticket, "Anna", place("guest"), Reach::Direct, None);
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].knocking().iter().any(|(k, _)| k.name.is_some())));
    let peer = host.knocking()[0].0.peer;
    host.let_in(peer);
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[1].shares("main.lua")));
    let copy = guest.folder().unwrap().to_path_buf();
    (host, guest, copy, peer)
}

fn insert(text: &str, at: usize, what: &str) -> Change {
    let mut c = Change::new();
    c.retain(at).insert(what).retain(text.chars().count() - at);
    c
}

/// The code together over iroh: host and guest type into main.lua at once
/// and end with one text, on the host's disk and in the guest's copy a
/// second later; each sees the other's cursor; undo takes back only one's
/// own; a change on the host's disk goes in by DISK, one in the guest's
/// copy is put back.
#[test]
fn host_and_guest_type_into_one_text() {
    let root = crate::scratch::Scratch::new("jam-texts");
    let (mut host, mut guest, copy, _) = jam_of_two(&root);
    let game = root.join("beans");
    let text = "function on_tick()\nend\n";
    for n in 0..20 {
        let h = host.view("main.lua").unwrap().to_string();
        host.edit("main.lua", insert(&h, 0, "H")).unwrap();
        let g = guest.view("main.lua").unwrap().to_string();
        let at = g.chars().count();
        guest.edit("main.lua", insert(&g, at, &format!("g{n}"))).unwrap();
        host.pump(Instant::now());
        guest.pump(Instant::now());
    }
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].view("main.lua") == j[1].view("main.lua") && j[1].view("main.lua").is_some_and(|v| v.contains("g19"))));
    let both = host.view("main.lua").unwrap().to_string();
    assert!(both.starts_with(&"H".repeat(20)) && both.contains(text), "{both:?}");
    // Both cursors.
    host.cursor(Some(("main.lua", 3, 5)));
    guest.cursor(Some(("main.lua", 7, 7)));
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].cursors() == [(1, "main.lua".to_string(), 7, 7)] && j[1].cursors() == [(0, "main.lua".to_string(), 3, 5)]));
    // The guest takes back its last step: the host's H's stay.
    guest.step("main.lua", false).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].view("main.lua").is_some_and(|v| !v.contains("g19") && v.contains("g18")) && j[0].view("main.lua") == j[1].view("main.lua")));
    assert!(host.view("main.lua").unwrap().starts_with(&"H".repeat(20)));
    // On the disks a second later.
    std::thread::sleep(WRITE_AFTER);
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| std::fs::read_to_string(game.join("main.lua")).ok().as_deref() == j[0].view("main.lua") && std::fs::read_to_string(copy.join("main.lua")).ok().as_deref() == j[0].view("main.lua")));
    // The host's agent writes the file: it goes in, the guest sees it.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(game.join("main.lua"), "-- the agent's\n").unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[1].view("main.lua") == Some("-- the agent's\n")));
    // The guest's copy changed outside the IDE: put back.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(copy.join("main.lua"), "mine").unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| std::fs::read_to_string(copy.join("main.lua")).ok().as_deref() == Some("-- the agent's\n")));
}

/// A guest whose connection is lost connects again by itself, keeps its
/// place, catches up on what was typed meanwhile, and what it typed while
/// away reaches the host once.
#[test]
fn a_guest_comes_back_and_catches_up() {
    let root = crate::scratch::Scratch::new("jam-back");
    let (mut host, mut guest, _, peer) = jam_of_two(&root);
    if let Net::Up(q) = &host.net {
        q.close(peer);
    }
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[1].reconnecting() && j[0].people().iter().any(|p| p.away)));
    let h = host.view("main.lua").unwrap().to_string();
    host.edit("main.lua", insert(&h, 0, "-- meanwhile\n")).unwrap();
    let g = guest.view("main.lua").unwrap().to_string();
    let at = g.chars().count();
    guest.edit("main.lua", insert(&g, at, "-- away\n")).unwrap();
    // It comes back within the retry, by its key, without asking.
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| !j[1].reconnecting() && j[0].view("main.lua") == j[1].view("main.lua") && j[0].view("main.lua").is_some_and(|v| v.contains("-- away"))));
    let v = host.view("main.lua").unwrap();
    assert_eq!(v.matches("-- away").count(), 1, "{v:?}");
    assert!(v.starts_with("-- meanwhile\n"));
    assert_eq!(host.people().iter().filter(|p| !p.away).count(), 2);
    assert!(host.knocking().is_empty());
}

/// Assets one at a time, and files made and deleted, over iroh: a guest
/// holds a model, the host cannot take it meanwhile; what the guest's
/// editor saves goes in as its change, what it saves without holding the
/// file is put back; a picture the host adds and deletes reaches the
/// guest's copy and goes from it; a file the guest makes or deletes in
/// its copy is made or deleted in the host's folder, a picture it changes
/// is put back.
#[test]
fn assets_are_held_and_files_come_and_go() {
    let root = crate::scratch::Scratch::new("jam-assets");
    let game = root.join("beans");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("hero.vvx"), "voxcade model 1\n").unwrap();
    let (mut host, mut guest, copy, _) = jam_of_two(&root);
    let hero = vec!["hero.vvx".to_string()];
    assert_eq!(guest.lock(&hero), Lock::Asked);
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[1].holder("hero.vvx") == Some(1) && j[0].holder("hero.vvx") == Some(1)));
    assert_eq!(guest.lock(&hero), Lock::Held);
    assert_eq!(host.lock(&hero), Lock::Taken(1));
    // The guest's editor saves it: its change.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(copy.join("hero.vvx"), "voxcade model 1\nsize = [1, 1, 1]\n").unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].view("hero.vvx").is_some_and(|v| v.contains("size"))));
    guest.unlock(&hero);
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| j[0].holder("hero.vvx").is_none()));
    // Saved without holding it: put back.
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(copy.join("hero.vvx"), "not held").unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| std::fs::read_to_string(copy.join("hero.vvx")).is_ok_and(|t| t.contains("size"))));
    // A picture the host adds, then deletes.
    std::fs::create_dir_all(game.join("images")).unwrap();
    std::fs::write(game.join("images/sky.png"), [1u8, 2, 3]).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| std::fs::read(copy.join("images/sky.png")).is_ok_and(|b| b == [1, 2, 3])));
    std::fs::remove_file(game.join("images/sky.png")).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| !copy.join("images/sky.png").exists()));
    // A script the guest makes: in the host's folder, a shared text.
    std::fs::write(copy.join("beans.lua"), "return {}\n").unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| std::fs::read_to_string(game.join("beans.lua")).is_ok_and(|t| t == "return {}\n") && j[0].shares("beans.lua") && j[1].shares("beans.lua")));
    // A picture it makes, then changes: put back.
    std::fs::write(copy.join("mine.png"), [9u8]).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| game.join("mine.png").is_file()));
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(copy.join("mine.png"), [8u8, 8]).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |_, _| std::fs::read(copy.join("mine.png")).is_ok_and(|b| b == [9])));
    // The guest deletes the script: gone from the host's folder.
    std::fs::remove_file(copy.join("beans.lua")).unwrap();
    assert!(pump_until(&mut [&mut host, &mut guest], &mut |j, _| !game.join("beans.lua").exists() && !j[0].shares("beans.lua")));
    assert!(root.join("host/aside/beans.lua").is_file(), "set aside, not deleted");
}

/// A cursor said while its author's typing is still on the way stands
/// after what they typed once it is logged, at the host and as the others
/// are told (it stood before it: the owner saw Anna's cursor at the start
/// of her line, 2026-12-02).
#[test]
fn a_cursor_stands_after_its_own_typing() {
    let root = crate::scratch::Scratch::new("jam-cursor");
    let store = Store::at(&root.join("store"));
    let mut room = Room::new(&[("main.lua", "abc")]);
    let anna = room.connect(1, "Anna", &store);
    let ben = room.connect(2, "Ben", &store);
    room.settle();
    assert!(room.host.let_in(anna) && room.host.let_in(ben));
    room.settle();
    for (_, g, _) in &mut room.guests {
        g.take_manifest().expect("the files");
    }
    // Anna types twice before the host hears of the first; her cursor
    // goes out at once each time.
    let g = &mut room.guests[anna as usize].1;
    g.edit("main.lua", insert("abc", 3, "X")).unwrap();
    g.cursor(Some(("main.lua", 4, 4)));
    g.edit("main.lua", insert("abcX", 4, "Y")).unwrap();
    g.cursor(Some(("main.lua", 5, 5)));
    room.settle();
    assert_eq!(room.host.texts().text("main.lua"), Some("abcXY"));
    assert_eq!(room.host.cursors().iter().map(|(s, c)| (*s, c.anchor, c.head)).collect::<Vec<_>>(), [(1, 5, 5)]);
    assert_eq!(room.guest(ben).cursors().get(&1), Some(&("main.lua".to_string(), 5, 5)));
}

/// The round between the host and a guest: NEW, the guest's idea and the
/// host's, votes hidden from the other until the page, the page and an OK
/// for its text, a word out of its phase dropped, a guest coming later
/// told the round as it is.
#[test]
fn a_round_goes_round_the_room() {
    use round::{Phase, Vote};
    use wire::ToHost;
    let root = crate::scratch::Scratch::new("jam-round");
    let store = Store::at(&root.join("store"));
    let mut room = Room::new(&[("main.lua", "print(1)\n")]);
    let anna = room.connect(1, "Anna", &store);
    room.settle();
    room.host.let_in(anna);
    room.settle();
    room.guests[0].1.round_word(ToHost::Idea("too early".into()));
    room.settle();
    assert_eq!(room.host.dropped, 1, "no round yet");
    room.host.round(|r, _| r.begin()).unwrap();
    room.settle();
    assert_eq!(room.guest(anna).round().unwrap().phase, Phase::Ideas);
    room.guests[0].1.round_word(ToHost::Idea("a can of beans".into()));
    room.settle();
    let beans = room.host.rounds().ideas[0].id;
    assert_eq!(room.host.rounds().ideas[0].by.name, "Anna");
    let ghost = room.host.round(|r, by| r.idea(by, "a ghost")).unwrap();
    room.host.round(|r, _| r.vote(0, beans, Vote::Up)).unwrap();
    room.guests[0].1.round_word(ToHost::Vote { idea: ghost, vote: Vote::Not });
    room.settle();
    let seen = room.guest(anna).round().unwrap();
    assert_eq!((seen.ideas.len(), seen.votes.len()), (2, 1), "Anna sees her own vote only");
    assert_eq!(room.host.rounds().count(ghost), (0, 1));
    room.host.round(|r, _| r.set_page("TITLE: Beans", vec![beans], vec![ghost], "AI")).unwrap();
    room.settle();
    let hash = room.guest(anna).round().unwrap().page.as_ref().unwrap().hash();
    assert_eq!(room.guest(anna).round().unwrap().votes.len(), 2, "shown with the page");
    room.guests[0].1.round_word(ToHost::Ok(hash));
    room.guests[0].1.round_word(ToHost::Note("more beans".into()));
    room.settle();
    assert!(room.host.rounds().oks.contains(&1));
    assert_eq!(room.guest(anna).round().unwrap().notes[0].text, "more beans");
    let ben = room.connect(2, "Ben", &store);
    room.settle();
    room.host.let_in(ben);
    room.settle();
    assert_eq!(room.guest(ben).round().unwrap().page.as_ref().unwrap().text, "TITLE: Beans");
}
