//! `voxcade docs FILE.json`: everything HELP holds as one JSON file, for
//! the website's learning pages (generated from the program, so they
//! never describe files that are gone). Four parts: the course, the
//! shelves of topics, the reference (the register `voxcade api` lists)
//! and, at the top, the version and the place to ask. Object keys come
//! out in alphabetical order, so the same program writes the same bytes.

use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use crate::ide::{course, help};
use crate::lua::api;

/// The course: its title, and each lesson's title, goal, steps (the
/// text, and the blocks the step shows, label and text), ideas and
/// closing line.
fn course() -> Value {
    let lessons: Vec<Value> = course::LESSONS
        .iter()
        .map(|l| {
            let steps: Vec<Value> = l
                .steps
                .iter()
                .map(|s| {
                    let blocks: Vec<Value> = course::shown(&s.change).into_iter().map(|(label, text)| json!({ "label": label, "text": text })).collect();
                    json!({ "text": s.text, "blocks": blocks })
                })
                .collect();
            let ideas: Vec<Value> = l.ideas.iter().map(|(word, means)| json!({ "word": word, "means": means })).collect();
            json!({ "title": l.title, "goal": l.goal, "steps": steps, "ideas": ideas, "next": l.next })
        })
        .collect();
    json!({ "title": course::COURSE, "lessons": lessons })
}

/// The shelves in HELP's order, each topic with the strings HELP shows
/// (a line `# HEADING` in a text is a heading).
fn shelves() -> Value {
    let shelves: Vec<Value> = help::SHELVES
        .iter()
        .map(|(heading, titles)| {
            let topics: Vec<Value> = titles
                .iter()
                .filter_map(|t| help::TOPICS.iter().find(|topic| topic.title == *t))
                .map(|t| {
                    let files: Vec<Value> = t.files.iter().map(|(name, text)| json!({ "name": name, "text": text })).collect();
                    json!({ "title": t.title, "text": help::text(t), "conf": t.conf, "code": t.code, "files": files })
                })
                .collect();
            json!({ "heading": heading, "topics": topics })
        })
        .collect();
    Value::Array(shelves)
}

/// The reference, as the register has it: the notes that open `voxcade
/// api`, its names, Lua's own library, the settings of `conf.lua`, the
/// keys of a kind and the types.
fn reference() -> Value {
    let pairs = |params: &[(&str, &str)]| -> Vec<Value> { params.iter().map(|(name, ty)| json!({ "name": name, "type": ty })).collect() };
    let names: Vec<Value> = api::API
        .iter()
        .map(|i| {
            let mut item = json!({ "of": i.of, "name": i.name, "written": api::written(i), "signature": api::signature(i), "doc": i.doc });
            match &i.what {
                api::What::Field { ty, set } => item["field"] = json!({ "type": ty, "settable": set }),
                api::What::Method { params, returns } => item["method"] = json!({ "params": pairs(params), "returns": returns }),
                api::What::Callback { params, returns } => item["callback"] = json!({ "params": pairs(params), "returns": returns }),
                api::What::Function { params, returns } => item["function"] = json!({ "params": pairs(params), "returns": returns }),
            }
            item
        })
        .collect();
    let objects: Vec<Value> = api::OBJECTS.iter().map(|o| json!({ "of": o.of, "class": o.class, "global": o.global, "about": o.about })).collect();
    let lua: Vec<Value> = api::LUA.iter().map(|(name, takes, doc)| json!({ "name": name, "takes": takes, "doc": doc })).collect();
    let settings: Vec<Value> = api::settings().iter().map(|s| json!({ "path": s.path, "type": s.ty, "default": s.default, "range": s.range, "doc": s.doc, "kit": s.kit })).collect();
    let kinds: Vec<Value> = api::kind_keys().iter().map(|k| json!({ "key": k.key, "type": k.ty, "default": k.default, "doc": k.doc, "kit": k.kit, "behavior": k.behavior })).collect();
    let types: Vec<Value> = api::types()
        .iter()
        .map(|t| {
            let fields: Vec<Value> = t.fields.iter().map(|(name, ty, doc)| json!({ "name": name, "type": ty, "doc": doc })).collect();
            json!({ "name": t.name, "type": t.ty, "doc": t.doc, "fields": fields })
        })
        .collect();
    json!({ "mistakes": api::MISTAKES, "conventions": api::CONVENTIONS, "a_tick": api::A_TICK, "objects": objects, "names": names, "lua": lua, "settings": settings, "kind_keys": kinds, "types": types })
}

/// All of HELP as one value.
pub fn document() -> Value {
    json!({ "version": crate::update::VERSION, "questions": help::QUESTIONS, "course": course(), "shelves": shelves(), "reference": reference() })
}

/// `docs`: the document written to `file`, one line saying so.
pub(super) fn write(file: &Path) -> Result<()> {
    if let Some(parent) = file.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&document())?;
    text.push('\n');
    std::fs::write(file, &text)?;
    println!("wrote {} ({} KB): the course, the shelves of topics and the reference of Voxcade {}", file.display(), text.len() / 1024, crate::update::VERSION);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// The file holds every lesson, every topic of every shelf and a few
    /// names of the reference, and is the same bytes written twice.
    #[test]
    fn the_file_holds_what_help_holds_and_is_the_same_every_time() {
        let dir = Scratch::new("docs");
        let (a, b) = (dir.path().join("a.json"), dir.path().join("b.json"));
        write(&a).unwrap();
        write(&b).unwrap();
        let bytes = std::fs::read(&a).unwrap();
        assert_eq!(bytes, std::fs::read(&b).unwrap(), "the same bytes every run");
        let doc: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(doc["version"], crate::update::VERSION);
        assert_eq!(doc["questions"], help::QUESTIONS);
        let lessons = doc["course"]["lessons"].as_array().unwrap();
        assert_eq!(lessons.len(), course::LESSONS.len());
        for (lesson, written) in course::LESSONS.iter().zip(lessons) {
            assert_eq!(written["title"], lesson.title);
            assert_eq!(written["steps"].as_array().unwrap().len(), lesson.steps.len());
            assert_eq!(written["ideas"].as_array().unwrap().len(), lesson.ideas.len());
            assert_eq!(written["next"], lesson.next);
        }
        let blocks = lessons.iter().flat_map(|l| l["steps"].as_array().unwrap()).filter(|s| !s["blocks"].as_array().unwrap().is_empty()).count();
        assert!(blocks > 0, "a step that shows its change keeps its blocks");
        let shelves = doc["shelves"].as_array().unwrap();
        assert_eq!(shelves.len(), help::SHELVES.len());
        for ((heading, titles), shelf) in help::SHELVES.iter().zip(shelves) {
            assert_eq!(shelf["heading"], *heading);
            let topics: Vec<&str> = shelf["topics"].as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap()).collect();
            assert_eq!(&topics, titles, "{heading}");
        }
        let sounds = shelves.iter().flat_map(|s| s["topics"].as_array().unwrap()).find(|t| t["title"] == "PLAY A SOUND").unwrap();
        assert!(sounds["text"].as_str().unwrap().contains("# EVERY WORD OF A SOUND FILE"));
        let reference = &doc["reference"];
        let names: Vec<&str> = reference["names"].as_array().unwrap().iter().map(|n| n["written"].as_str().unwrap()).collect();
        for name in ["on_tick", "level:spawn", "world.state", "thing:walk"] {
            assert!(names.contains(&name), "{name}");
        }
        assert!(reference["settings"].as_array().unwrap().iter().any(|s| s["path"] == "camera.view_width"));
        assert!(reference["types"].as_array().unwrap().iter().any(|t| t["name"] == "Light"));
        assert!(!reference["kind_keys"].as_array().unwrap().is_empty());
        for part in ["mistakes", "conventions", "a_tick"] {
            assert!(!reference[part].as_str().unwrap().is_empty(), "{part}");
        }
    }
}
