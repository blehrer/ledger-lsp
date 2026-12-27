//! End-to-end: the real binary over JSON-RPC stdio against `tests/fixtures`.

#[path = "common/client.rs"]
mod client_impl;

use std::path::PathBuf;
use std::time::Duration;

use client_impl::{Client, find, fixture_root, uri};
use serde_json::{Value, json};

fn spec(rel: &str) -> PathBuf {
    fixture_root().join("specs").join(rel)
}

fn start() -> Client {
    let mut c = Client::start(&fixture_root());
    c.settle(Duration::from_millis(200));
    c
}

/// (file name relative to specs/, line) for each location.
fn locs(v: &Value) -> Vec<(String, u64)> {
    let root = uri(&fixture_root().join("specs"));
    let mut out: Vec<_> = v
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .map(|l| {
            let u = l["uri"].as_str().unwrap();
            (
                u.strip_prefix(&root).unwrap().trim_start_matches('/').to_string(),
                l["range"]["start"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

fn codes(d: &[Value]) -> Vec<(u64, String)> {
    let mut v: Vec<_> = d
        .iter()
        .map(|d| {
            (
                d["range"]["start"]["line"].as_u64().unwrap(),
                d["code"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    v.sort();
    v
}

#[test]
fn definition_local_qualified_story_and_namespace() {
    let mut c = start();
    let tasks = spec("001-photo-albums/tasks.md");
    let fr001 = find(&spec("001-photo-albums/spec.md"), "FR-001").0 as u64;

    let (l, ch) = find(&tasks, "FR-001");
    assert_eq!(
        locs(&c.definition(&tasks, l, ch + 2)),
        [("001-photo-albums/spec.md".into(), fr001)]
    );

    let (l, ch) = find(&tasks, "002:SC-001");
    let sc = find(&spec("002-sharing/spec.md"), "SC-001").0 as u64;
    assert_eq!(
        locs(&c.definition(&tasks, l, ch + 5)),
        [("002-sharing/spec.md".into(), sc)]
    );
    // On the namespace itself: the feature's spec.md.
    assert_eq!(
        locs(&c.definition(&tasks, l, ch + 1)),
        [("002-sharing/spec.md".into(), 0)]
    );

    let (l, ch) = find(&tasks, "[US1]");
    let us1 = find(&spec("001-photo-albums/spec.md"), "User Story 1").0 as u64;
    assert_eq!(
        locs(&c.definition(&tasks, l, ch + 1)),
        [("001-photo-albums/spec.md".into(), us1)]
    );

    // After an emoji the UTF-16 column still lands on the reference.
    let plan = spec("001-photo-albums/plan.md");
    let (l, ch) = find(&plan, "FR-001");
    assert_eq!(
        locs(&c.definition(&plan, l, ch)),
        [("001-photo-albums/spec.md".into(), fr001)]
    );
    let (l, ch) = find(&plan, "US-1");
    assert_eq!(
        locs(&c.definition(&plan, l, ch)),
        [("001-photo-albums/spec.md".into(), us1)]
    );

    // Key entity defined in spec.md and data-model.md: both sites.
    let (l, ch) = find(&tasks, "Album model");
    let got = locs(&c.definition(&tasks, l, ch));
    assert_eq!(
        got.iter().map(|(f, _)| f.as_str()).collect::<Vec<_>>(),
        ["001-photo-albums/data-model.md", "001-photo-albums/spec.md"]
    );

    // Mermaid content is not a reference.
    let (l, ch) = find(&plan, "FR-777");
    assert_eq!(c.definition(&plan, l, ch), Value::Null);
    c.shutdown();
}

#[test]
fn references_across_files_and_features() {
    let mut c = start();
    let s = spec("001-photo-albums/spec.md");
    let (l, ch) = find(&s, "FR-002");
    let without = locs(&c.references(&s, l, ch, false));
    let expected = [
        (
            "001-photo-albums/checklists/requirements.md",
            find(&spec("001-photo-albums/checklists/requirements.md"), "FR-002").0,
        ),
        (
            "001-photo-albums/plan.md",
            find(&spec("001-photo-albums/plan.md"), "FR-002").0,
        ),
        (
            "001-photo-albums/tasks.md",
            find(&spec("001-photo-albums/tasks.md"), "FR-002").0,
        ),
        (
            "002-sharing/spec.md",
            find(&spec("002-sharing/spec.md"), "001:FR-002").0,
        ),
        ("README.md", 2),
    ];
    let expected: Vec<(String, u64)> = expected.iter().map(|(f, l)| (f.to_string(), *l as u64)).collect();
    assert_eq!(without, expected);

    let with = locs(&c.references(&s, l, ch, true));
    assert_eq!(with.len(), expected.len() + 1);
    assert!(with.contains(&("001-photo-albums/spec.md".into(), l as u64)));

    // From a reference, the same set.
    let t = spec("001-photo-albums/tasks.md");
    let (l2, ch2) = find(&t, "FR-002");
    assert_eq!(locs(&c.references(&t, l2, ch2, false)), expected);
    c.shutdown();
}

#[test]
fn hover_shows_definition_parent_and_ambiguity() {
    let mut c = start();
    let t = spec("001-photo-albums/tasks.md");
    let (l, ch) = find(&t, "[US1]");
    let h = c.hover(&t, l, ch + 1);
    let v = h["contents"]["value"].as_str().unwrap();
    assert!(
        v.contains("User story") && v.contains("Browse albums") && v.contains("001-photo-albums (Photo Albums)"),
        "{v}"
    );

    let (l, ch) = find(&t, "003:FR-001");
    let v = c.hover(&t, l, ch + 5)["contents"]["value"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(v.contains("003-import-a") && v.contains("003-import-b"), "{v}");

    let s2 = spec("002-sharing/spec.md");
    let (l, ch) = find(&s2, "follows FR-003");
    let v = c.hover(&s2, l, ch + 9)["contents"]["value"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        v.contains("ambiguous") && v.contains("revoke") && v.contains("expire"),
        "{v}"
    );
    c.shutdown();
}

#[test]
fn diagnostics_cover_every_code() {
    let c = start();
    let t = spec("001-photo-albums/tasks.md");
    let d = c.diagnostics[&uri(&t)].clone();
    let line = |n: &str| find(&t, n).0 as u64;
    assert_eq!(
        codes(&d),
        [
            (line("T003"), "undefined-parent".into()),
            (line("FR-999"), "undefined".into()),
            (line("T005"), "ambiguous".into()),
            (line("T005"), "undefined-parent".into()),
        ]
    );
    // undefined-parent on a namespace covers the namespace only.
    let ns = d
        .iter()
        .find(|d| d["message"].as_str().unwrap().contains("099"))
        .unwrap();
    let (_, ch) = find(&t, "099:");
    assert_eq!(ns["range"]["start"]["character"], ch);
    assert_eq!(ns["range"]["end"]["character"], ch + 3);

    let s2 = uri(&spec("002-sharing/spec.md"));
    assert_eq!(
        codes(&c.diagnostics[&s2])
            .iter()
            .map(|(_, c)| c.as_str())
            .collect::<Vec<_>>(),
        ["ambiguous"]
    );

    let readme = uri(&spec("README.md"));
    let r = &c.diagnostics[&readme];
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0]["message"].as_str().unwrap().contains("SC-001 has 2 definitions"));

    // Mermaid-only and clean files get nothing.
    assert!(
        c.diagnostics
            .get(&uri(&spec("001-photo-albums/plan.md")))
            .is_none_or(|d| d.is_empty())
    );
    c.shutdown();
}

#[test]
fn edits_update_diagnostics_across_files() {
    let mut c = start();
    let s = spec("001-photo-albums/spec.md");
    let t = spec("001-photo-albums/tasks.md");
    let t_uri = uri(&t);
    c.open(&s);
    c.settle(Duration::from_millis(100));
    let before = c.diagnostics[&t_uri].len();

    // Defining FR-999 in spec.md clears the warning in tasks.md.
    let text = std::fs::read_to_string(&s).unwrap() + "\n- **FR-999**: Late requirement\n";
    c.change(&s, 2, &text);
    let after = c.wait_diagnostics(&t_uri);
    assert_eq!(after.len(), before - 1);
    assert!(after.iter().all(|d| !d["message"].as_str().unwrap().contains("FR-999")));
    c.shutdown();
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

#[test]
fn watched_file_events_reindex_closed_files() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("watched");
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&fixture_root(), &root);
    let mut c = Client::start(&root);
    c.settle(Duration::from_millis(200));
    let tasks = root.join("specs/001-photo-albums/tasks.md");
    let before = codes(&c.diagnostics[&uri(&tasks)]);

    // Deleting 002-sharing makes `002:SC-001` lose its parent feature.
    let gone = root.join("specs/002-sharing/spec.md");
    std::fs::remove_file(&gone).unwrap();
    c.notify(
        "workspace/didChangeWatchedFiles",
        serde_json::json!({ "changes": [{ "uri": uri(&gone), "type": 3 }] }),
    );
    let after = codes(&c.wait_diagnostics(&uri(&tasks)));
    assert_eq!(after.len(), before.len() + 1, "{after:?}");

    // Creating it again restores the original set.
    std::fs::write(&gone, "- **SC-001**: back\n").unwrap();
    c.notify(
        "workspace/didChangeWatchedFiles",
        serde_json::json!({ "changes": [{ "uri": uri(&gone), "type": 1 }] }),
    );
    assert_eq!(codes(&c.wait_diagnostics(&uri(&tasks))), before);
    c.shutdown();
}

// ---- Completion (feature 002) ----

/// Appends `line` to the open document `path` and returns the position at its end.
fn type_line(c: &mut Client, path: &std::path::Path, version: i64, line: &str) -> (String, u32, u32) {
    let mut text = std::fs::read_to_string(path).unwrap();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(line);
    text.push('\n');
    c.change(path, version, &text);
    let line_no = text.lines().count() as u32 - 1;
    (text, line_no, line.encode_utf16().count() as u32)
}

fn complete(c: &mut Client, path: &std::path::Path, line: u32, ch: u32) -> Value {
    let v = c.request("textDocument/completion", Client::at(path, line, ch));
    assert_eq!(v["isIncomplete"], true, "{v}");
    v
}

/// Labels of the items, in `sortText` order.
fn labels(v: &Value) -> Vec<String> {
    let mut items: Vec<&Value> = v["items"].as_array().unwrap().iter().collect();
    items.sort_by_key(|i| i["sortText"].as_str().unwrap_or_default().to_string());
    items.iter().map(|i| i["label"].as_str().unwrap().to_string()).collect()
}

/// Applies `item`'s edit to `text`, sends it, and returns the definitions of
/// the inserted reference (FR-006). Restores `text` afterwards.
fn round_trip(c: &mut Client, path: &std::path::Path, version: i64, text: &str, item: &Value) -> Vec<(String, u64)> {
    let e = &item["textEdit"];
    let line = e["range"]["start"]["line"].as_u64().unwrap() as usize;
    let (s, t) = (
        e["range"]["start"]["character"].as_u64().unwrap() as usize,
        e["range"]["end"]["character"].as_u64().unwrap() as usize,
    );
    let new_text = e["newText"].as_str().unwrap();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let units: Vec<u16> = lines[line].encode_utf16().collect();
    lines[line] = format!(
        "{}{}{}",
        String::from_utf16(&units[..s]).unwrap(),
        new_text,
        String::from_utf16(&units[t..]).unwrap()
    );
    c.change(path, version, &(lines.join("\n") + "\n"));
    let at = (s + new_text.encode_utf16().count() - 1) as u32;
    let d = locs(&c.definition(path, line as u32, at));
    c.change(path, version + 1, text);
    d
}

fn item<'a>(v: &'a Value, label: &str) -> &'a Value {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["label"] == label)
        .unwrap_or_else(|| panic!("no item {label} in {v}"))
}

#[test]
fn completion_bottom_up_orders_current_feature_first() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let (text, line, ch) = type_line(&mut c, &doc, 2, "Also FR-003");
    let v = complete(&mut c, &doc, line, ch);
    assert_eq!(labels(&v), ["FR-003", "001:FR-003"]);
    // 002-sharing defines it twice: one item, marked.
    let own = item(&v, "FR-003");
    assert!(own["detail"].as_str().unwrap().contains("(defined 2 times)"), "{own}");
    assert!(own["detail"].as_str().unwrap().starts_with("002-sharing · "), "{own}");
    assert_eq!(own["kind"], 18);
    // Every insert resolves to its own feature's definition.
    let mine = round_trip(&mut c, &doc, 3, &text, own);
    assert!(
        !mine.is_empty() && mine.iter().all(|(f, _)| f == "002-sharing/spec.md"),
        "{mine:?}"
    );
    let theirs = round_trip(&mut c, &doc, 5, &text, item(&v, "001:FR-003"));
    assert_eq!(theirs, [("001-photo-albums/spec.md".to_string(), 20)]);
    // Documentation comes on resolve, and is the hover text of that definition.
    assert!(item(&v, "001:FR-003")["documentation"].is_null());
    let resolved = c.request("completionItem/resolve", item(&v, "001:FR-003").clone());
    assert_eq!(resolved["label"], "001:FR-003");
    let doc_text = resolved["documentation"]["value"].as_str().unwrap().to_string();
    let twice = c.request("completionItem/resolve", own.clone());
    assert!(
        twice["documentation"]["value"]
            .as_str()
            .unwrap()
            .starts_with("`FR-003` is ambiguous:"),
        "{twice}"
    );
    let (l, col) = find(&spec("001-photo-albums/spec.md"), "FR-003");
    let h = c.hover(&spec("001-photo-albums/spec.md"), l, col + 1);
    assert_eq!(h["contents"]["value"].as_str().unwrap(), doc_text);
    c.shutdown();
}

#[test]
fn completion_matches_ids_by_value() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let (_, line, ch) = type_line(&mut c, &doc, 2, "See FR-3");
    assert_eq!(labels(&complete(&mut c, &doc, line, ch)), ["FR-003", "001:FR-003"]);
    c.shutdown();
}

#[test]
fn completion_qualifies_shared_numbers_and_top_level_documents() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let (text, line, ch) = type_line(&mut c, &doc, 2, "Start at FR-001");
    let v = complete(&mut c, &doc, line, ch);
    assert_eq!(
        labels(&v),
        ["FR-001", "001:FR-001", "003-import-a:FR-001", "003-import-b:FR-001"]
    );
    let a = round_trip(&mut c, &doc, 3, &text, item(&v, "003-import-a:FR-001"));
    assert_eq!(a, [("003-import-a/spec.md".to_string(), 2)]);

    let readme = spec("README.md");
    c.open(&readme);
    let (_, line, ch) = type_line(&mut c, &readme, 2, "FR-00");
    let v = complete(&mut c, &readme, line, ch);
    assert!(labels(&v).iter().all(|l| l.contains(':')), "{v}");
    assert!(labels(&v).contains(&"001:FR-002".to_string()));
    c.shutdown();
}

#[test]
fn completion_replaces_the_whole_reference_under_the_cursor() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let (l, col) = find(&doc, "follows FR-003");
    let start = col + "follows ".len() as u32;
    let v = complete(&mut c, &doc, l, start + 4);
    let e = &item(&v, "001:FR-003")["textEdit"]["range"];
    assert_eq!(e["start"]["character"].as_u64(), Some(start as u64));
    // The reference, not the sentence's full stop.
    assert_eq!(e["end"]["character"].as_u64(), Some(start as u64 + 6));
    c.shutdown();
}

#[test]
fn completion_top_down_lists_a_features_entities() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let (_, line, ch) = type_line(&mut c, &doc, 2, "Namespaces 00");
    let v = complete(&mut c, &doc, line, ch);
    assert_eq!(labels(&v), ["001:", "002:", "003-import-a:", "003-import-b:"]);
    assert_eq!(item(&v, "001:")["kind"], 9);
    assert_eq!(item(&v, "001:")["detail"], "Photo Albums");

    let (_, line, ch) = type_line(&mut c, &doc, 3, "All of 001:");
    let all = labels(&complete(&mut c, &doc, line, ch));
    for want in ["001:FR-001", "001:SC-001", "001:US1", "001:T001", "001:Album"] {
        assert!(all.contains(&want.to_string()), "{want} not in {all:?}");
    }

    let (text, line, ch) = type_line(&mut c, &doc, 4, "Only 001:FR-");
    let v = complete(&mut c, &doc, line, ch);
    assert_eq!(labels(&v), ["001:FR-001", "001:FR-002", "001:FR-003"]);
    let d = round_trip(&mut c, &doc, 5, &text, item(&v, "001:FR-002"));
    assert_eq!(d, [("001-photo-albums/spec.md".to_string(), 19)]);

    let (_, line, ch) = type_line(&mut c, &doc, 7, "Named 001:Al");
    assert_eq!(labels(&complete(&mut c, &doc, line, ch)), ["001:Album"]);

    // 003 names two features: nothing to offer.
    let (_, line, ch) = type_line(&mut c, &doc, 8, "Shared 003:FR-");
    assert_eq!(labels(&complete(&mut c, &doc, line, ch)), Vec::<String>::new());
    c.shutdown();
}

#[test]
fn completion_in_a_story_marker_offers_local_stories() {
    let mut c = start();
    let tasks = spec("001-photo-albums/tasks.md");
    c.open(&tasks);
    let (text, line, ch) = type_line(&mut c, &tasks, 2, "- [ ] T006 [US");
    let v = complete(&mut c, &tasks, line, ch);
    assert_eq!(labels(&v), ["US1", "US2"]);
    let d = round_trip(&mut c, &tasks, 3, &text, item(&v, "US2"));
    assert_eq!(d, [("001-photo-albums/spec.md".to_string(), 10)]);
    c.shutdown();
}

#[test]
fn completion_stays_quiet_on_prose_and_in_mermaid() {
    let mut c = start();
    let doc = spec("002-sharing/spec.md");
    c.open(&doc);
    let sentence = "The USA team shares 10 albums at 2026 rates, see path/001-x and T or F.";
    let (_, line, _) = type_line(&mut c, &doc, 2, sentence);
    let mut col = 0u32;
    for word in sentence.split(' ') {
        col += word.encode_utf16().count() as u32;
        let v = complete(&mut c, &doc, line, col);
        assert_eq!(labels(&v), Vec::<String>::new(), "offered items after {word:?}");
        col += 1;
    }
    let mut text = std::fs::read_to_string(&doc).unwrap();
    text.push_str("```mermaid\nFR-00\n```\n");
    c.change(&doc, 3, &text);
    let line = text.lines().count() as u32 - 2;
    assert_eq!(labels(&complete(&mut c, &doc, line, 5)), Vec::<String>::new());
    c.shutdown();
}

/// (name, feature, file relative to specs/, line from 1) for each symbol.
fn symbols(c: &mut Client, query: &str) -> Vec<(String, String, String, u64)> {
    let root = uri(&fixture_root().join("specs"));
    let v = c.request("workspace/symbol", serde_json::json!({ "query": query }));
    let text = |v: &Value| v.as_str().unwrap().to_string();
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| {
            let file = text(&s["location"]["uri"]);
            (
                text(&s["name"]),
                text(&s["containerName"]),
                file.strip_prefix(&root).unwrap().trim_start_matches('/').to_string(),
                s["location"]["range"]["start"]["line"].as_u64().unwrap() + 1,
            )
        })
        .collect()
}

fn names(c: &mut Client, query: &str) -> Vec<String> {
    symbols(c, query).into_iter().map(|s| s.0).collect()
}

#[test]
fn symbols_find_a_definition_by_name_in_every_feature() {
    let mut c = start();
    let sym = |name: &str, feature: &str, line: u64| {
        (
            name.to_string(),
            feature.to_string(),
            format!("{feature}/spec.md"),
            line,
        )
    };
    // Both definitions of a duplicate, each at its own line; ids by value.
    let fr003 = vec![
        sym("001:FR-003", "001-photo-albums", 21),
        sym("002:FR-003", "002-sharing", 8),
        sym("002:FR-003", "002-sharing", 9),
    ];
    assert_eq!(symbols(&mut c, "FR-003"), fr003);
    assert_eq!(symbols(&mut c, "FR-3"), fr003);
    assert_eq!(symbols(&mut c, "fr-003"), fr003);
    // A namespace narrows it, by number or by name.
    assert_eq!(symbols(&mut c, "001:FR-003"), fr003[..1]);
    assert_eq!(symbols(&mut c, "001-photo-albums:FR-003"), fr003[..1]);
    // A number two features share finds both, under names that tell them apart.
    assert_eq!(
        names(&mut c, "003:FR-001"),
        ["003-import-a:FR-001", "003-import-b:FR-001"]
    );
    c.shutdown();
}

#[test]
fn symbols_search_partial_names_and_whole_features() {
    let mut c = start();
    // Entities by any part of the name, the exact name first.
    let photo = names(&mut c, "photo");
    assert_eq!(photo[0], "001:Photo");
    assert!(photo.contains(&"001:PhotoAlbum".to_string()), "{photo:?}");
    // A partial id is a prefix.
    assert_eq!(names(&mut c, "002:F"), Vec::<String>::new());
    assert_eq!(names(&mut c, "002:FR"), ["002:FR-001", "002:FR-003", "002:FR-003"]);
    // A namespace alone lists its feature.
    let all = ["002:FR-001", "002:FR-003", "002:FR-003", "002:SC-001", "002:US1"];
    assert_eq!(names(&mut c, "002"), all);
    assert_eq!(names(&mut c, "002:"), all);
    for nothing in ["FR-999", "099:FR-001", "no such thing"] {
        assert_eq!(names(&mut c, nothing), Vec::<String>::new(), "{nothing}");
    }
    c.shutdown();
}

// ---- Indexing in the background (spec 003, FR-015 and FR-016) ----

/// A workspace whose first scan takes far longer than one request: many
/// long files, each ending in a citation of an id its feature doesn't define.
fn slow_workspace(name: &str) -> PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    let tasks = "Covers 001:FR-001 and says no more about it\n".repeat(150) + "FR-404\n";
    for n in 1..=150 {
        let dir = root.join(format!("specs/{n:03}-f"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tasks.md"), &tasks).unwrap();
    }
    std::fs::write(root.join("specs/001-f/spec.md"), "- **FR-001**: On disk\n").unwrap();
    root
}

fn hover_text(c: &mut Client, path: &std::path::Path, line: u32, ch: u32) -> String {
    let h = c.hover(path, line, ch);
    h["contents"]["value"].as_str().unwrap_or_default().to_string()
}

#[test]
fn requests_are_answered_while_the_first_index_runs() {
    let root = slow_workspace("indexing");
    let spec = root.join("specs/001-f/spec.md");
    let mut c = Client::start_indexing(&root);
    c.open_text(&spec, "- **FR-001**: In the editor\n\nSee FR-001 and 002:SC-009\n");
    let hover = hover_text(&mut c, &spec, 2, 5);
    assert!(
        !c.is_indexed(),
        "the index was done before the hover; make the workspace larger"
    );
    assert!(hover.contains("In the editor"), "{hover}");
    // A partial index would call 002 missing.
    assert!(c.diagnostics.is_empty(), "published early: {:?}", c.diagnostics);

    c.wait_indexed();
    let open = c.wait_diagnostics(&uri(&spec));
    assert_eq!(codes(&open), [(2, "undefined".to_string())]);
    // Files only the scan read are complete too.
    let last = uri(&root.join("specs/150-f/tasks.md"));
    if !c.diagnostics.contains_key(&last) {
        c.wait_diagnostics(&last);
    }
    assert!(hover_text(&mut c, &spec, 2, 5).contains("In the editor"));
    c.shutdown();
}

#[test]
fn the_editor_text_wins_over_the_disk_during_and_after_the_first_index() {
    let root = slow_workspace("precedence");
    let spec = root.join("specs/001-f/spec.md");
    let mut c = Client::start_indexing(&root);
    c.open_text(&spec, "- **FR-001**: In the editor\n");
    std::fs::write(&spec, "- **FR-001**: Changed on disk\n").unwrap();
    let changed = serde_json::json!({ "changes": [{ "uri": uri(&spec), "type": 2 }] });
    c.notify("workspace/didChangeWatchedFiles", changed.clone());
    assert!(hover_text(&mut c, &spec, 0, 5).contains("In the editor"));
    // Closed during the scan: the disk text, now and after the swap.
    c.notify(
        "textDocument/didClose",
        serde_json::json!({ "textDocument": { "uri": uri(&spec) } }),
    );
    assert!(hover_text(&mut c, &spec, 0, 5).contains("Changed on disk"));
    assert!(
        !c.is_indexed(),
        "the index was done too early; make the workspace larger"
    );
    c.wait_indexed();
    assert!(hover_text(&mut c, &spec, 0, 5).contains("Changed on disk"));

    // The same after the index is complete.
    c.open_text(&spec, "- **FR-001**: Edited again\n");
    std::fs::write(&spec, "- **FR-001**: On disk again\n").unwrap();
    c.notify("workspace/didChangeWatchedFiles", changed);
    assert!(hover_text(&mut c, &spec, 0, 5).contains("Edited again"));
    c.notify(
        "textDocument/didClose",
        serde_json::json!({ "textDocument": { "uri": uri(&spec) } }),
    );
    assert!(hover_text(&mut c, &spec, 0, 5).contains("On disk again"));
    c.shutdown();
}

#[test]
fn an_edit_that_changes_no_definition_rechecks_only_its_file() {
    let mut c = start();
    let s = spec("002-sharing/spec.md");
    c.open(&s);
    c.settle(Duration::from_millis(200));
    c.diagnostics.clear();
    let text = std::fs::read_to_string(&s).unwrap() + "\nProse citing FR-998\n";
    c.change(&s, 2, &text);
    let own = c.wait_diagnostics(&uri(&s));
    assert!(own.iter().any(|d| d["message"].as_str().unwrap().contains("FR-998")));
    c.settle(Duration::from_millis(200));
    assert_eq!(c.diagnostics.keys().collect::<Vec<_>>(), [&uri(&s)]);
    c.shutdown();
}

// ---- Code files (spec 003) ----

fn code(rel: &str) -> PathBuf {
    fixture_root().join("code").join(rel)
}

/// (line, start column, end column) of each location in `path`.
fn spans(v: &Value, path: &std::path::Path) -> Vec<(u64, u64, u64)> {
    let file = uri(path);
    let mut out: Vec<_> = v
        .as_array()
        .unwrap_or(&vec![])
        .iter()
        .filter(|l| l["uri"] == file.as_str())
        .map(|l| {
            let at = |end: &str, unit: &str| l["range"][end][unit].as_u64().unwrap();
            (at("start", "line"), at("start", "character"), at("end", "character"))
        })
        .collect();
    out.sort();
    out
}

#[test]
fn references_reach_comments_and_strings_and_no_other_code() {
    let mut c = start();
    let tasks = spec("001-photo-albums/tasks.md");
    let (l, ch) = find(&tasks, "T002");
    let refs = c.references(&tasks, l, ch, false);
    let expected = [
        (0, 24, 32),
        (2, 25, 33),
        (4, 24, 28),
        (5, 32, 40),
        (7, 26, 34),
        // The template string's literal text, not the string inside `${}`.
        (8, 15, 23),
        (8, 58, 66),
        (9, 16, 24),
    ];
    let sample = code("sample.ts");
    assert_eq!(spans(&refs, &sample), expected);
    // The feature's own code file, by the bare id.
    let own = spec("001-photo-albums/contracts/albums.ts");
    assert_eq!(spans(&refs, &own), [(0, 47, 51)]);

    // The same set, asked from a citation in the code.
    let from_code = c.references(&sample, 8, 63, false);
    assert_eq!(spans(&from_code, &sample), expected);
    // Fixture citations all resolve.
    assert!(!c.diagnostics.contains_key(&uri(&sample)), "{:?}", c.diagnostics);
    assert!(!c.diagnostics.contains_key(&uri(&own)), "{:?}", c.diagnostics);
    c.shutdown();
}

#[test]
fn hover_and_definition_from_code_match_markdown() {
    let mut c = start();
    let sample = code("sample.ts");
    let tasks = spec("001-photo-albums/tasks.md");
    let readme = spec("README.md");
    c.open_text(&readme, "001:T002\n");
    let markdown = hover_text(&mut c, &readme, 0, 5);
    assert!(markdown.contains("Implement drag to reorder"), "{markdown}");
    let target = [("001-photo-albums/tasks.md".to_string(), find(&tasks, "T002").0 as u64)];

    // Qualified, after wide characters, and bare.
    for (line, ch) in [(0, 30), (7, 31), (4, 25)] {
        assert_eq!(hover_text(&mut c, &sample, line, ch), markdown, "at {line}:{ch}");
        assert_eq!(locs(&c.definition(&sample, line, ch)), target, "at {line}:{ch}");
    }
    // An identifier, a string inside an interpolation, a regular expression.
    for (line, ch) in [(5, 14), (8, 47), (10, 21), (13, 10)] {
        assert_eq!(c.hover(&sample, line, ch), Value::Null, "at {line}:{ch}");
        assert_eq!(c.definition(&sample, line, ch), Value::Null, "at {line}:{ch}");
    }
    // A code file in a feature directory resolves bare ids there.
    let own = spec("001-photo-albums/contracts/albums.ts");
    assert_eq!(locs(&c.definition(&own, 0, 47)), target);

    // A bare id that several features define offers every definition.
    c.open_text(&sample, "// FR-001\n");
    let all: Vec<String> = locs(&c.definition(&sample, 0, 5)).into_iter().map(|(f, _)| f).collect();
    assert_eq!(
        all,
        ["001-photo-albums", "002-sharing", "003-import-a", "003-import-b"].map(|f| format!("{f}/spec.md"))
    );
    c.settle(Duration::from_millis(200));
    assert_eq!(codes(&c.diagnostics[&uri(&sample)]), [(0, "ambiguous".to_string())]);
    c.shutdown();
}

#[test]
fn an_ambiguous_bare_id_in_code_is_a_hint_on_each_reference() {
    let mut c = start();
    let text = "// FR-001, then FR-001 again\n// 002:FR-003\n";
    let severities = |c: &Client, path| -> Vec<(u64, u64, u64)> {
        let mut v: Vec<_> = c.diagnostics[&uri(path)]
            .iter()
            .map(|d| {
                assert_eq!(d["code"], "ambiguous", "{d}");
                let start = &d["range"]["start"];
                let at = |unit: &str| start[unit].as_u64().unwrap();
                (at("line"), at("character"), d["severity"].as_u64().unwrap())
            })
            .collect();
        v.sort();
        v
    };
    let (sample, readme) = (code("sample.ts"), spec("README.md"));
    c.open_text(&sample, text);
    c.open_text(&readme, text);
    c.settle(Duration::from_millis(200));
    // Hints (4) for bare ids; a qualified one is defined twice, a warning (2).
    assert_eq!(severities(&c, &sample), [(0, 3, 4), (0, 16, 4), (1, 3, 2)]);
    // In Markdown both are warnings.
    assert_eq!(severities(&c, &readme), [(0, 3, 2), (0, 16, 2), (1, 3, 2)]);
    c.shutdown();
}

#[test]
fn completion_is_offered_in_comments_and_strings_only() {
    let mut c = start();
    let sample = code("sample.ts");
    let cases = [
        ("// 📷 see 001:FR-0", true),
        ("const s = '📷 001:FR-0';", true),
        ("const s = `${x} 001:FR-0`;", true),
        ("const n = 001:FR-0", false),
        ("const s = `${001:FR-0}`;", false),
    ];
    for (line, offered) in cases {
        c.open_text(&sample, &format!("{line}\n"));
        let typed = "001:FR-0";
        let end = line.find(typed).unwrap() + typed.len();
        let ch = line[..end].encode_utf16().count() as u32;
        let v = complete(&mut c, &sample, 0, ch);
        if !offered {
            assert_eq!(labels(&v), Vec::<String>::new(), "{line}");
            continue;
        }
        assert_eq!(labels(&v), ["001:FR-001", "001:FR-002", "001:FR-003"], "{line}");
        let range = &item(&v, "001:FR-002")["textEdit"]["range"];
        assert_eq!(range["start"]["character"], ch - typed.len() as u32, "{line}");
        assert_eq!(range["end"]["character"], ch, "{line}");
    }
    c.shutdown();
}

/// A workspace of the given files (path, text), empty before.
fn workspace(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

#[test]
fn entity_names_count_in_a_features_code_and_not_outside_it() {
    let spec = "### Key Entities\n\n- **Album**: A set of photos\n";
    let root = workspace(
        "code-entities",
        &[
            ("specs/001-a/spec.md", spec),
            ("specs/001-a/contracts/api.ts", "// 📷 An Album\nclass Album {}\n"),
            ("src/api.ts", "// An Album, that is 001:Album\n"),
        ],
    );
    let mut c = Client::start(&root);
    let refs = c.references(&root.join("specs/001-a/spec.md"), 2, 6, false);
    assert_eq!(spans(&refs, &root.join("specs/001-a/contracts/api.ts")), [(0, 9, 14)]);
    assert_eq!(spans(&refs, &root.join("src/api.ts")), [(0, 21, 30)]);
    c.shutdown();
}

#[test]
fn code_uses_the_nearest_specs_root_that_holds_features() {
    let root = workspace(
        "code-roots",
        &[
            ("specs/001-a/spec.md", "- **FR-001**: Outer\n"),
            ("src/specs/reader.ts", "// 001:FR-001\n"),
            ("src/specs/tests/reader.test.ts", "// 001:FR-001\n"),
            ("packages/web/specs/001-b/spec.md", "- **FR-001**: Inner\n"),
            ("packages/web/src/main.ts", "// 001:FR-001\n"),
        ],
    );
    let mut c = Client::start(&root);
    for (file, text) in [
        // A source directory named `specs` holds no features.
        ("src/specs/reader.ts", "Outer"),
        ("src/specs/tests/reader.test.ts", "Outer"),
        ("packages/web/src/main.ts", "Inner"),
    ] {
        let hover = hover_text(&mut c, &root.join(file), 0, 8);
        assert!(hover.contains(text), "{file}: {hover}");
    }
    c.shutdown();
}

#[test]
fn ignored_code_files_count_only_while_open() {
    let root = workspace(
        "code-ignored",
        &[
            (".git/HEAD", ""),
            (".gitignore", "/dist/\n"),
            ("specs/001-a/spec.md", "- **FR-001**: One\n"),
            ("src/main.ts", "// 001:FR-001\n"),
            ("dist/main.ts", "// 001:FR-001\n"),
            ("node_modules/x/index.ts", "// 001:FR-001\n"),
        ],
    );
    let mut c = Client::start(&root);
    let spec = root.join("specs/001-a/spec.md");
    let citing = |c: &mut Client| c.references(&spec, 0, 5, false).as_array().map_or(0, Vec::len);
    assert_eq!(citing(&mut c), 1);
    for (file, while_open) in [("dist/main.ts", 2), ("node_modules/x/index.ts", 2), ("src/main.ts", 1)] {
        let file = root.join(file);
        c.open(&file);
        assert_eq!(citing(&mut c), while_open, "{} open", file.display());
        c.notify(
            "textDocument/didClose",
            serde_json::json!({ "textDocument": { "uri": uri(&file) } }),
        );
        assert_eq!(citing(&mut c), 1, "{} closed", file.display());
    }
    c.shutdown();
}

// The citation walk (spec 005), on `tests/walk`.

fn walk_file(rel: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/walk")
        .join(rel)
}

fn prepare(c: &mut Client, path: &std::path::Path, needle: &str) -> Vec<Value> {
    let (l, ch) = find(path, needle);
    let items = c.request("textDocument/prepareCallHierarchy", Client::at(path, l, ch));
    items.as_array().cloned().unwrap_or_default()
}

fn walk_step(c: &mut Client, method: &str, item: &Value) -> Vec<Value> {
    let calls = c.request(
        &format!("callHierarchy/{method}Calls"),
        serde_json::json!({ "item": item }),
    );
    calls.as_array().expect("a list of calls").clone()
}

/// The calls one step from the item at `needle`: each other item's name, cut
/// at its text, and the lines (from 1) of the citations. Checks on the way
/// what holds for every call (contracts/walk.md).
fn walked(c: &mut Client, method: &str, item: &Value) -> Vec<(String, Vec<u64>)> {
    let end = if method == "incoming" { "from" } else { "to" };
    let calls = walk_step(c, method, item);
    calls
        .iter()
        .map(|call| {
            let ranges = call["fromRanges"].as_array().unwrap();
            assert!(!ranges.is_empty(), "no range: {call}");
            let caller = if method == "incoming" { &call["from"] } else { item };
            let line = |r: &Value, end: &str| r[end]["line"].as_u64().unwrap();
            for r in ranges {
                let whole = &caller["range"];
                assert!(
                    line(whole, "start") <= line(r, "start") && line(r, "end") <= line(whole, "end"),
                    "outside its caller: {call}"
                );
            }
            let name = call[end]["name"].as_str().unwrap();
            let id = match name.split_once(' ') {
                Some((id, _)) if id.contains(':') && !name.ends_with("(ambiguous)") => id,
                _ => name,
            };
            (id.to_string(), ranges.iter().map(|r| line(r, "start") + 1).collect())
        })
        .collect()
}

/// `walked` from the first item at `needle`.
fn walk_from(c: &mut Client, method: &str, rel: &str, needle: &str) -> Vec<(String, Vec<u64>)> {
    let items = prepare(c, &walk_file(rel), needle);
    walked(
        c,
        method,
        items.first().unwrap_or_else(|| panic!("no item at {needle}")),
    )
}

fn calls(expected: &[(&str, &[u64])]) -> Vec<(String, Vec<u64>)> {
    expected.iter().map(|(n, l)| (n.to_string(), l.to_vec())).collect()
}

#[test]
fn walk_reaches_a_task_in_two_steps_from_a_requirement() {
    let mut c = Client::start(&walk_file(""));
    let spec = walk_file("specs/001-billing/spec.md");
    let start = prepare(&mut c, &spec, "FR-001**");
    assert_eq!(start[0]["name"], "001:FR-001 The system MUST store every Payment");
    let one = walk_step(&mut c, "incoming", &start[0]);
    let invoice = one
        .iter()
        .map(|call| &call["from"])
        .find(|i| i["name"].as_str().unwrap().starts_with("002:FR-001"))
        .expect("the invoice requirement");
    let expected = [("002:T001", &[3][..])];
    assert_eq!(walked(&mut c, "incoming", invoice), calls(&expected));
    let two = walk_step(&mut c, "incoming", invoice);
    assert_eq!(two[0]["from"]["name"], "002:T001 Build the list for FR-001");
    c.shutdown();
}

#[test]
fn walk_incoming_from_every_kind_of_entity() {
    let mut c = Client::start(&walk_file(""));
    let spec = "specs/001-billing/spec.md";
    // Requirement: an entity, a story, a heading, a checklist and a code file.
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "FR-001**"),
        calls(&[
            ("001:CHK001", &[3]),
            // The `#` line in the fenced block is no heading.
            ("001 plan.md, Storage", &[9]),
            ("001:US1", &[7]),
            ("001:T001", &[5]),
            ("002:FR-001", &[5]),
            ("src/sample.ts", &[1]),
        ])
    );
    // A bare id in code matches the FR-002 of two features: last, and marked.
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "FR-002**"),
        calls(&[
            ("001:Payment", &[5]),
            ("001:T001", &[5]),
            ("src/sample.ts (ambiguous)", &[4]),
        ])
    );
    // Success criterion: cited on a requirement's last line, and by a range.
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "SC-001**"),
        calls(&[("001:US1", &[11]), ("001:FR-002", &[22]), ("001:T003", &[7])])
    );
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "SC-002**"),
        calls(&[("001:T003", &[7])])
    );
    // Story: the tasks that carry its marker, and the phase named after it.
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "User Story 1"),
        calls(&[
            ("001 tasks.md, Phase 3: User Story 1", &[3]),
            ("001:T001", &[5]),
            ("001:T002", &[6]),
        ])
    );
    let tasks = "specs/001-billing/tasks.md";
    assert_eq!(
        walk_from(&mut c, "incoming", tasks, "T001"),
        calls(&[("001:T002", &[6])])
    );
    assert_eq!(
        walk_from(&mut c, "incoming", "specs/001-billing/checklists/release.md", "CHK001"),
        calls(&[("001 tasks.md, Phase 3: User Story 1", &[9])])
    );
    // Data-model entity.
    assert_eq!(
        walk_from(&mut c, "incoming", "specs/001-billing/data-model.md", "Payment"),
        calls(&[("001:FR-001", &[19])])
    );
    // Nothing cites it; and a requirement that cites itself is not listed.
    assert_eq!(walk_from(&mut c, "incoming", spec, "FR-005**"), []);
    assert_eq!(
        walk_from(&mut c, "incoming", spec, "FR-004**"),
        calls(&[("001:FR-003", &[24])])
    );
    c.shutdown();
}

#[test]
fn walk_starts_anywhere_in_an_entity() {
    let mut c = Client::start(&walk_file(""));
    let name = |items: &[Value]| -> Vec<String> {
        let id = |i: &Value| i["name"].as_str().unwrap().split(' ').next().unwrap().to_string();
        items.iter().map(id).collect()
    };
    let tasks = walk_file("specs/001-billing/tasks.md");
    // On a citation, the entity it names; on plain text, the one around it.
    assert_eq!(name(&prepare(&mut c, &tasks, "FR-001")), ["001:FR-001"]);
    assert_eq!(name(&prepare(&mut c, &tasks, "- [ ] T001")), ["001:T001"]);
    assert_eq!(name(&prepare(&mut c, &tasks, "Store payments")), ["001:T001"]);
    let spec = walk_file("specs/001-billing/spec.md");
    assert_eq!(name(&prepare(&mut c, &spec, "a partial refund")), ["001:FR-002"]);
    assert_eq!(name(&prepare(&mut c, &spec, "The total is")), ["001:US1"]);

    // Two definitions of one entity: the one at the cursor is first.
    let model = walk_file("specs/001-billing/data-model.md");
    for (file, needle) in [(&spec, "Payment**"), (&model, "Payment"), (&model, "One transfer")] {
        let items = prepare(&mut c, file, needle);
        assert_eq!(name(&items), ["001:Payment", "001:Payment"]);
        assert_eq!(items[0]["uri"], uri(file), "{needle}");
        // Both ask the same question.
        let calls: Vec<_> = items.iter().map(|i| walked(&mut c, "incoming", i)).collect();
        assert_eq!(calls[0], calls[1]);
    }

    // No entity, and a reference to nothing.
    assert_eq!(prepare(&mut c, &model, "Kept for a year"), Vec::<Value>::new());
    let open = walk_file("specs/002-invoices/spec.md");
    c.open_text(&open, "- **FR-001**: Cites FR-900\n");
    let undefined = c.request("textDocument/prepareCallHierarchy", Client::at(&open, 0, 21));
    assert_eq!(undefined, Value::Null);
    c.shutdown();
}

#[test]
fn walk_outgoing_lists_what_a_text_cites() {
    let mut c = Client::start(&walk_file(""));
    let spec = "specs/001-billing/spec.md";
    let tasks = "specs/001-billing/tasks.md";
    assert_eq!(
        walk_from(&mut c, "outgoing", tasks, "T001"),
        calls(&[("001:US1", &[5]), ("001:FR-001", &[5]), ("001:FR-002", &[5])])
    );
    // Every line of the requirement, and the item under it.
    assert_eq!(
        walk_from(&mut c, "outgoing", spec, "FR-002**"),
        calls(&[("001:SC-001", &[22]), ("003:FR-001", &[23])])
    );
    // An id range cites what is between its ends.
    let found = walk_from(&mut c, "outgoing", tasks, "T003");
    let mut names: Vec<_> = found.iter().map(|(n, _)| n.as_str()).collect();
    names.sort();
    assert_eq!(names, ["001:SC-001", "001:SC-002", "001:SC-003", "001:US2"]);
    // An entity with two texts: each has its own citations.
    let model = "specs/001-billing/data-model.md";
    assert_eq!(
        walk_from(&mut c, "outgoing", model, "Payment"),
        calls(&[("001:FR-002", &[5])])
    );
    assert_eq!(walk_from(&mut c, "outgoing", spec, "Payment**"), []);
    // To an entity with two definitions: both are listed.
    assert_eq!(
        walk_from(&mut c, "outgoing", spec, "FR-001**"),
        calls(&[("001:Payment", &[19]), ("001:Payment", &[19])])
    );
    // Not itself.
    assert_eq!(
        walk_from(&mut c, "outgoing", spec, "FR-004**"),
        calls(&[("001:FR-003", &[25])])
    );
    c.shutdown();
}

#[test]
fn walk_ends_at_headings_and_code() {
    let mut c = Client::start(&walk_file(""));
    let start = prepare(&mut c, &walk_file("specs/001-billing/spec.md"), "FR-001**");
    let ends: Vec<Value> = walk_step(&mut c, "incoming", &start[0])
        .iter()
        .map(|call| call["from"].clone())
        .filter(|i| i["data"].is_null())
        .collect();
    assert_eq!(ends.len(), 2, "a heading and a code file: {ends:?}");
    for i in &ends {
        assert_eq!(walk_step(&mut c, "incoming", i), Vec::<Value>::new());
        assert_eq!(walk_step(&mut c, "outgoing", i), Vec::<Value>::new());
    }
    c.shutdown();
}

#[test]
fn walk_lists_a_code_file_once() {
    let root = workspace(
        "walk-code",
        &[
            ("specs/001-a/spec.md", "- **FR-001**: One\n"),
            ("src/a.ts", "/*\n001:FR-001\n# Not a heading\n001:FR-001\n*/\n"),
        ],
    );
    let mut c = Client::start(&root);
    let start = prepare(&mut c, &root.join("specs/001-a/spec.md"), "FR-001");
    assert_eq!(walked(&mut c, "incoming", &start[0]), calls(&[("src/a.ts", &[2, 4])]));
    c.shutdown();
}

#[test]
fn walk_survives_an_edit_between_steps() {
    let mut c = Client::start(&walk_file(""));
    let spec = walk_file("specs/001-billing/spec.md");
    let item = prepare(&mut c, &spec, "FR-002**").remove(0);
    let text = std::fs::read_to_string(&spec).unwrap();
    c.open_text(&spec, &format!("\n\n{text}"));
    let step = |c: &mut Client| walk_step(c, "outgoing", &item);
    assert_eq!(
        step(&mut c)[0]["to"]["name"],
        "001:SC-001 Nine of ten payments take under a minute"
    );
    // The entity is gone: the walk ends, without an error.
    c.change(&spec, 2, "# Feature Specification: Billing\n");
    assert_eq!(step(&mut c), Vec::<Value>::new());
    assert_eq!(walk_step(&mut c, "incoming", &item), Vec::<Value>::new());
    c.shutdown();
}

#[test]
fn walk_answers_while_the_first_index_runs() {
    let mut c = Client::start_indexing(&walk_file(""));
    let spec = walk_file("specs/001-billing/spec.md");
    c.open(&spec);
    // From the open document at least, whether or not the scan is done.
    let found = walk_from(&mut c, "incoming", "specs/001-billing/spec.md", "FR-001**");
    assert!(found.contains(&("001:US1".to_string(), vec![7])), "{found:?}");
    c.shutdown();
}

/// Story 3: from a feature, by the title of its spec or a namespace.
#[test]
fn walk_from_a_feature() {
    let mut c = Client::start(&walk_file(""));
    let spec = "specs/003-reports/spec.md";
    // Each citing item with what it cites, and none from the feature itself.
    let want = calls(&[
        ("001:FR-002 The system MUST refund a payment, whatever → FR-001", &[23]),
        ("002:T002 Print it as 003:FR-002 lays it out → FR-002", &[4]),
    ]);
    let full = |c: &mut Client, method: &str, item: &Value| -> Vec<(String, Vec<u64>)> {
        let end = if method == "incoming" { "from" } else { "to" };
        let lines = |call: &Value| {
            let ranges = call["fromRanges"].as_array().unwrap().iter();
            ranges.map(|r| r["start"]["line"].as_u64().unwrap() + 1).collect()
        };
        let calls = walk_step(c, method, item);
        let name = |call: &Value| call[end]["name"].as_str().unwrap().to_string();
        calls.iter().map(|call| (name(call), lines(call))).collect()
    };
    for (file, needle) in [
        (spec, "Feature Specification"),
        ("specs/001-billing/spec.md", "003:"),
        ("specs/002-invoices/tasks.md", "003:"),
    ] {
        let items = prepare(&mut c, &walk_file(file), needle);
        assert_eq!(items.len(), 1, "{file}");
        assert_eq!(items[0]["name"], "003-reports Reports");
        assert_eq!(items[0]["uri"], uri(&walk_file(spec)));
        assert_eq!(items[0]["selectionRange"]["start"]["line"], 0);
        assert_eq!(full(&mut c, "incoming", &items[0]), want, "{file}");
        assert_eq!(full(&mut c, "outgoing", &items[0]), []);
    }

    // What it cites. FR-002 is cited in spec.md, at its own line.
    let billing = prepare(&mut c, &walk_file("specs/001-billing/spec.md"), "Feature Spec").remove(0);
    assert_eq!(
        full(&mut c, "outgoing", &billing),
        calls(&[("003:FR-001 A report MUST count what is paid ← FR-002", &[23])])
    );
    // T002 is cited in tasks.md, so the place given is the title's.
    let invoices = prepare(&mut c, &walk_file("specs/002-invoices/spec.md"), "Feature Spec").remove(0);
    assert_eq!(
        full(&mut c, "outgoing", &invoices),
        calls(&[
            ("001:FR-001 The system MUST store every Payment ← FR-001", &[5]),
            ("003:FR-002 A report MUST follow the layout of FR-001 ← T002", &[1]),
        ])
    );
    // The code's bare FR-002 is in two features, so it is no one's.
    assert_eq!(
        full(&mut c, "incoming", &billing),
        calls(&[
            (
                "002:FR-001 An invoice MUST list the payments of 001:FR-001 → FR-001",
                &[5]
            ),
            ("src/sample.ts → FR-001", &[1]),
        ])
    );
    // Any item goes on as usual, and other headings start nothing.
    let next = walk_step(&mut c, "incoming", &billing)[0]["from"].clone();
    assert_eq!(walked(&mut c, "incoming", &next), calls(&[("002:T001", &[3])]));
    let plan = walk_file("specs/001-billing/plan.md");
    assert_eq!(prepare(&mut c, &plan, "Implementation Plan"), Vec::<Value>::new());
    c.shutdown();
}

/// A bare range in code is no feature's when another defines its ends, even
/// if only one has an id between them.
#[test]
fn walk_from_a_feature_leaves_out_a_range_others_share() {
    let root = workspace(
        "walk-range",
        &[
            (
                "specs/001-a/spec.md",
                "# Spec\n\n- **SC-001**: One\n- **SC-002**: Two\n- **SC-003**: Three\n",
            ),
            (
                "specs/002-b/spec.md",
                "# Spec\n\n- **SC-001**: One\n- **SC-003**: Three\n",
            ),
            ("src/a.ts", "// Checks SC-001 to SC-003\n"),
            ("src/b.ts", "// Checks 001:SC-001 to 001:SC-003\n"),
        ],
    );
    let mut c = Client::start(&root);
    let start = prepare(&mut c, &root.join("specs/001-a/spec.md"), "# Spec");
    let found = walk_step(&mut c, "incoming", &start[0]);
    let names: Vec<_> = found.iter().map(|f| f["from"]["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["src/b.ts → SC-001, SC-003, SC-002"]);
    c.shutdown();
}

#[test]
fn walk_from_a_namespace_two_features_share() {
    let root = workspace(
        "walk-shared",
        &[
            (
                "specs/001-a/spec.md",
                "# Feature Specification: A\n\n- **FR-001**: One\n",
            ),
            ("specs/001-b/spec.md", "Intro\n\n- **FR-001**: Two\n"),
            (
                "specs/002-c/plan.md",
                "# Plan\n\n## Order\n\nAfter 001:FR-001 and 001-b:FR-001.\n",
            ),
        ],
    );
    let mut c = Client::start(&root);
    let plan = root.join("specs/002-c/plan.md");
    let both = prepare(&mut c, &plan, "001:FR-001");
    let names: Vec<_> = both.iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["001-a A", "001-b"]);
    // The shared number could mean either: only the full name counts.
    assert_eq!(walked(&mut c, "incoming", &both[0]), []);
    let found = walk_step(&mut c, "incoming", &both[1]);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["from"]["name"], "002 plan.md, Order → FR-001");
    c.shutdown();
}

/// `<name>/app`, whose `specs` is a link to `<name>/plans/specs`, a repository
/// of its own.
#[cfg(unix)]
fn linked_specs(name: &str) -> (PathBuf, PathBuf) {
    let top = workspace(
        name,
        &[
            ("app/src/main.ts", "// 001:FR-001 and 001:FR-009\n"),
            (
                "plans/specs/001-a/spec.md",
                "- **FR-001**: Stores samples\n\nSee FR-008.\n",
            ),
            ("plans/specs/001-a/tasks.md", "- [ ] T001 Do FR-001\n"),
        ],
    );
    std::os::unix::fs::symlink("../plans/specs", top.join("app/specs")).unwrap();
    (top.join("app"), top.join("plans"))
}

#[cfg(unix)]
#[test]
fn a_specs_link_joins_code_to_specs_in_another_repository() {
    let (app, plans) = linked_specs("linked-specs");
    let code = app.join("src/main.ts");
    let spec = plans.join("specs/001-a/spec.md");
    let mut c = Client::start(&app);

    let found = c.definition(&code, 0, 9);
    assert_eq!(spans(&found, &spec), [(0, 4, 10)], "{found}");
    // The same document, by its own place and through the link.
    for named in [&spec, &app.join("specs/001-a/spec.md")] {
        let refs = c.references(named, 0, 5, false);
        assert_eq!(refs.as_array().unwrap().len(), 2, "{refs}");
        assert_eq!(spans(&refs, &code), [(0, 3, 13)]);
        assert_eq!(spans(&refs, &plans.join("specs/001-a/tasks.md")).len(), 1);
    }
    c.settle(Duration::from_millis(200));
    let undefined = &c.diagnostics[&uri(&code)];
    assert_eq!(undefined.len(), 1, "{undefined:?}");
    c.shutdown();
}

#[cfg(unix)]
#[test]
fn diagnostics_follow_the_name_a_linked_document_was_opened_by() {
    let (app, plans) = linked_specs("linked-diagnostics");
    let real = uri(&plans.join("specs/001-a/spec.md"));
    let link = app.join("specs/001-a/spec.md");
    let mut c = Client::start(&app);
    assert_eq!(c.wait_diagnostics(&real).len(), 1);

    c.open(&link);
    assert_eq!(c.wait_diagnostics(&uri(&link)).len(), 1);
    c.settle(Duration::from_millis(200));
    assert!(c.diagnostics[&real].is_empty(), "shown twice");

    // The buffer is the document, whichever name a question uses.
    c.change(&link, 2, "- **FR-001**: Stores samples\n- **FR-008**: New\n");
    c.settle(Duration::from_millis(200));
    assert!(c.diagnostics[&uri(&link)].is_empty());

    c.notify(
        "textDocument/didClose",
        serde_json::json!({ "textDocument": { "uri": uri(&link) } }),
    );
    c.settle(Duration::from_millis(200));
    assert_eq!(c.diagnostics[&real].len(), 1, "back to what is on disk");
    assert!(c.diagnostics[&uri(&link)].is_empty());
    c.shutdown();
}

/// The code action of spec 006 at a place, as a person asks for it.
fn action(c: &mut Client, path: &std::path::Path, (line, ch): (u32, u32), context: Value) -> Value {
    let at = json!({ "line": line, "character": ch });
    let params = json!({
        "textDocument": { "uri": uri(path) }, "range": { "start": at, "end": at }, "context": context,
    });
    c.request("textDocument/codeAction", params)
}

fn asked() -> Value {
    json!({ "diagnostics": [], "triggerKind": 1 })
}

/// What the action at `needle` copies.
fn copied(c: &mut Client, path: &std::path::Path, needle: &str) -> String {
    let actions = action(c, path, find(path, needle), asked());
    assert_eq!(actions.as_array().map(Vec::len), Some(1), "{needle}: {actions}");
    let action = &actions[0];
    assert_eq!(action["title"], "What could a change here affect?");
    assert!(action.get("edit").is_none() && action.get("kind").is_none(), "{action}");
    let text = c.request("workspace/executeCommand", action["command"].clone());
    text.as_str().unwrap_or_else(|| panic!("{needle}: {text}")).to_string()
}

#[test]
fn the_action_gives_the_prompt_the_command_prints() {
    let root = fixture_root();
    let (mut c, answer) = Client::start_with(&root, json!({ "copyPrompt": true }));
    assert_eq!(answer["capabilities"]["codeActionProvider"], true);
    assert_eq!(
        answer["capabilities"]["executeCommandProvider"]["commands"],
        json!(["speckit-ls.prompt"])
    );
    c.wait_indexed();
    let printed = |arg: &str| {
        let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"));
        let out = cmd
            .args(["related", arg, "--prompt"])
            .current_dir(&root)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let (sp, tasks) = (spec("001-photo-albums/spec.md"), spec("001-photo-albums/tasks.md"));
    let list = spec("001-photo-albums/checklists/requirements.md");
    // T002 is cited in code too.
    for (path, needle, arg) in [
        (&sp, "**FR-002**", "001:FR-002"),
        (&sp, "**SC-001**", "001:SC-001"),
        (&sp, "User Story 1", "001:US1"),
        (&tasks, "T002", "001:T002"),
        (&sp, "**Album**", "001:Album"),
        (&list, "CHK001", "001:CHK001"),
        (&sp, "# ", "001"),
    ] {
        let text = copied(&mut c, path, needle);
        assert_eq!(text, printed(arg), "{needle}");
        assert!(text.starts_with("What could a change to 001"), "{text}");
    }
    assert!(copied(&mut c, &tasks, "T002").contains("code/sample.ts:"));
    // Album is defined in the data model and in the spec.
    let album = copied(&mut c, &sp, "**Album**");
    assert!(
        album.contains("data-model.md:3\n```\n") && album.contains("```\nspecs/001-photo-albums/spec.md:25\n```\n"),
        "{album}"
    );

    // An unsaved edit counts, and so does one that takes the item away.
    let text = std::fs::read_to_string(&sp).unwrap();
    let fr = action(&mut c, &sp, find(&sp, "**FR-002**"), asked())[0]["command"].clone();
    c.open(&sp);
    c.change(&sp, 2, &text.replace("**FR-002**:", "**FR-002**: Unsaved words."));
    let now = c.request("workspace/executeCommand", fr.clone());
    assert!(now.as_str().unwrap().contains("Unsaved words."), "{now}");
    c.change(&sp, 3, "Nothing left.\n");
    assert_eq!(c.request("workspace/executeCommand", fr), Value::Null);
}

#[test]
fn the_action_is_offered_only_where_and_when_someone_asks() {
    let (mut c, _) = Client::start_with(&fixture_root(), json!({ "copyPrompt": true }));
    c.wait_indexed();
    let sp = spec("001-photo-albums/spec.md");
    let at = find(&sp, "**FR-002**");
    assert!(action(&mut c, &sp, at, asked()).is_array());
    for context in [
        json!({ "diagnostics": [], "only": ["quickfix"] }),
        json!({ "diagnostics": [], "triggerKind": 2 }),
    ] {
        assert_eq!(action(&mut c, &sp, at, context.clone()), Value::Null, "{context}");
    }
    // A heading that defines nothing, a title that is no spec's, and code.
    let heading = find(&sp, "## ");
    let title = find(&spec("001-photo-albums/tasks.md"), "# ");
    for (path, at) in [
        (sp.clone(), heading),
        (spec("001-photo-albums/tasks.md"), title),
        (code("sample.ts"), (0, 0)),
    ] {
        assert_eq!(action(&mut c, &path, at, asked()), Value::Null, "{}", path.display());
    }

    // A client that did not say it can copy is offered nothing, and the other
    // answers are the same for both.
    let (mut plain, answer) = Client::start_with(&fixture_root(), Value::Null);
    plain.wait_indexed();
    for provider in ["codeActionProvider", "executeCommandProvider"] {
        assert!(answer["capabilities"].get(provider).is_none(), "{answer}");
    }
    assert_eq!(action(&mut plain, &sp, at, asked()), Value::Null);
    let (l, ch) = find(&sp, "FR-002");
    assert_eq!(c.hover(&sp, l, ch), plain.hover(&sp, l, ch));
    assert_eq!(c.definition(&sp, l, ch), plain.definition(&sp, l, ch));
    assert_eq!(c.references(&sp, l, ch, true), plain.references(&sp, l, ch, true));
}

#[cfg(unix)]
#[test]
fn the_prompt_names_files_from_the_project_that_links_its_specs() {
    let (app, plans) = linked_specs("linked-prompt");
    let (mut c, _) = Client::start_with(&app, json!({ "copyPrompt": true }));
    c.wait_indexed();
    let text = copied(&mut c, &plans.join("specs/001-a/spec.md"), "FR-001");
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"));
    let out = cmd
        .args(["related", "001:FR-001", "--prompt"])
        .current_dir(&app)
        .output();
    assert_eq!(text, String::from_utf8(out.unwrap().stdout).unwrap());
    assert!(
        text.contains("\tspecs/001-a/tasks.md:1: ") && text.contains("\tsrc/main.ts:1: "),
        "{text}"
    );
}

// ---- Contracts (feature 008), on tests/contracts ----

fn contracts_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contracts")
}

/// `file:line` of each location, from `root` and with lines from 1.
fn places(root: &std::path::Path, v: &Value) -> Vec<String> {
    let base = uri(root) + "/";
    let place = |l: &Value| {
        let file = l["uri"].as_str().unwrap().strip_prefix(&base).unwrap().to_string();
        format!("{file}:{}", l["range"]["start"]["line"].as_u64().unwrap() + 1)
    };
    let mut out: Vec<String> = v.as_array().into_iter().flatten().map(place).collect();
    out.sort();
    out
}

/// Where definition leads from `needle` in `file`.
fn leads_to(c: &mut Client, file: &str, needle: &str) -> Vec<String> {
    let root = contracts_root();
    let path = root.join(file);
    let (line, ch) = find(&path, needle);
    let v = c.definition(&path, line, ch);
    places(&root, &v)
}

/// Every place that means the storage API.
const STORAGE_API: [&str; 7] = [
    "specs/001-storage/contracts/notes.md:3",
    "specs/001-storage/spec.md:3",
    "specs/002-search/plan.md:5",
    "specs/002-search/plan.md:6",
    "specs/002-search/plan.md:7",
    "src/client.ts:1",
    "src/client.ts:3",
];

#[test]
fn contract_references_are_the_same_however_it_is_written() {
    let root = contracts_root();
    let mut c = Client::start(&root);
    for (file, needle) in [
        ("specs/001-storage/spec.md", "contracts/api.json"),
        ("specs/001-storage/contracts/notes.md", "the API"),
        ("specs/002-search/plan.md", "specs/001-storage"),
        ("specs/002-search/plan.md", "items of"),
        ("src/client.ts", "../specs/001-storage"),
    ] {
        let path = root.join(file);
        let (line, ch) = find(&path, needle);
        // The comment outside every feature means any of three, so it counts.
        let mut expected: Vec<String> = STORAGE_API.map(String::from).into();
        expected.push("src/client.ts:2".into());
        expected.sort();
        assert_eq!(places(&root, &c.references(&path, line, ch, false)), expected, "{file}");
        expected.push("specs/001-storage/contracts/api.json:1".into());
        expected.sort();
        assert_eq!(places(&root, &c.references(&path, line, ch, true)), expected, "{file}");
    }
    c.shutdown();
}

#[test]
fn contract_definition_follows_every_way_to_write_a_path() {
    let mut c = Client::start(&contracts_root());
    let plan = "specs/002-search/plan.md";
    for (file, needle, to) in [
        (plan, "contracts/api.json:1", "specs/002-search/contracts/api.json"),
        // The feature's own copy is nearer than the one at the top.
        (plan, "contracts/orders.yaml §2", "contracts/orders.yaml"),
        (plan, "/contracts/orders.yaml.", "contracts/orders.yaml"),
        (
            "specs/003-billing/spec.md",
            "contracts/orders",
            "specs/003-billing/contracts/orders.yaml",
        ),
        (plan, "specs/001-storage", "specs/001-storage/contracts/api.json"),
        (plan, "items of", "specs/001-storage/contracts/api.json"),
        (
            plan,
            "../001-storage/contracts/api.json",
            "specs/001-storage/contracts/api.json",
        ),
        (
            plan,
            "001-storage/contracts/api.json**",
            "specs/001-storage/contracts/api.json",
        ),
        (
            plan,
            "../001-storage/contracts/notes.md",
            "specs/001-storage/contracts/notes.md",
        ),
        (
            "specs/001-storage/spec.md",
            "an example",
            "specs/001-storage/contracts/examples/item.json",
        ),
        (
            "src/client.ts",
            "../specs/001-storage",
            "specs/001-storage/contracts/api.json",
        ),
        ("src/client.ts", "contracts/orders.yaml of", "contracts/orders.yaml"),
    ] {
        assert_eq!(leads_to(&mut c, file, needle), [format!("{to}:1")], "{needle}");
    }
    c.shutdown();
}

#[test]
fn contract_near_misses_are_plain_text() {
    let root = contracts_root();
    let mut c = Client::start(&root);
    let file = root.join("specs/001-storage/near-misses.md");
    let text = std::fs::read_to_string(&file).unwrap();
    for (line, text) in (0..).zip(text.lines()) {
        for ch in 0..text.len() as u32 {
            let v = c.definition(&file, line, ch);
            assert_eq!(v, Value::Null, "{line}:{ch} in {text}");
        }
    }
    // A string is never looked for in every feature, a `${...}` cuts a path,
    // and a package's own folder is none.
    for needle in ["'contracts/api.json", "/contracts/orders.yaml`", "contracts/types.ts"] {
        let (line, ch) = find(&root.join("src/client.ts"), needle);
        let v = c.definition(&root.join("src/client.ts"), line, ch + 3);
        assert_eq!(v, Value::Null, "{needle}");
    }
    c.settle(Duration::from_millis(200));
    assert!(c.diagnostics.values().all(Vec::is_empty), "{:?}", c.diagnostics);
    c.shutdown();
}

#[test]
fn contract_hover_shows_its_feature_and_how_it_begins() {
    let root = contracts_root();
    let mut c = Client::start(&root);
    let mut hover = |file: &str, needle: &str| {
        let path = root.join(file);
        let (line, ch) = find(&path, needle);
        hover_text(&mut c, &path, line, ch)
    };
    let plan = "specs/002-search/plan.md";
    assert_eq!(
        hover(plan, "contracts/orders.yaml §2"),
        "**contracts/orders.yaml**\n\n```yaml\nopenapi: 3.0.3\ninfo:\n  title: Orders API\n  version: 1.0.0\npaths:\n```"
    );
    assert_eq!(
        hover(plan, "../001-storage/contracts/notes.md"),
        "**specs/001-storage/contracts/notes.md** (contract of 001-storage)\n\nContract: Storage Notes"
    );
    // A file that is not text shows its path alone.
    assert_eq!(
        hover(plan, "../001-storage/contracts/layout.png"),
        "**specs/001-storage/contracts/layout.png** (contract of 001-storage)"
    );
    // An id in a link's text is still that id.
    let id = hover("specs/002-search/plan.md", "FR-001");
    assert!(id.starts_with("**Functional requirement** `FR-001`"), "{id}");

    let any = hover("src/client.ts", "contracts/api.json, and");
    assert!(any.starts_with("`contracts/api.json` is ambiguous:"), "{any}");
    for feature in ["001-storage", "002-search", "003-billing"] {
        assert!(
            any.contains(&format!("- **specs/{feature}/contracts/api.json**")),
            "{any}"
        );
    }
    assert_eq!(leads_to(&mut c, "src/client.ts", "contracts/api.json, and").len(), 3);
    c.shutdown();
}

#[test]
fn contract_files_that_come_and_go_are_noticed() {
    let root = workspace(
        "contract-files",
        &[
            ("specs/001-a/plan.md", "See contracts/new.json and contracts/old.json\n"),
            ("specs/001-a/contracts/old.json", "{}\n"),
        ],
    );
    let plan = root.join("specs/001-a/plan.md");
    let (old, new) = (
        root.join("specs/001-a/contracts/old.json"),
        root.join("specs/001-a/contracts/new.json"),
    );
    let mut c = Client::start(&root);
    assert_eq!(places(&root, &c.definition(&plan, 0, 6)), [""; 0]);
    assert_eq!(
        places(&root, &c.definition(&plan, 0, 30)),
        ["specs/001-a/contracts/old.json:1"]
    );

    std::fs::rename(&old, &new).unwrap();
    c.notify(
        "workspace/didChangeWatchedFiles",
        serde_json::json!({ "changes": [{ "uri": uri(&old), "type": 3 }, { "uri": uri(&new), "type": 1 }] }),
    );
    assert_eq!(
        places(&root, &c.definition(&plan, 0, 6)),
        ["specs/001-a/contracts/new.json:1"]
    );
    assert_eq!(places(&root, &c.definition(&plan, 0, 30)), [""; 0]);
    c.shutdown();
}

#[cfg(unix)]
#[test]
fn contract_paths_in_code_reach_through_a_specs_link() {
    let (app, plans) = linked_specs("linked-contracts");
    let write = |path: PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(app.join("contracts/api.json"), "{}\n");
    write(plans.join("contracts/api.json"), "{}\n");
    write(plans.join("contracts/shared.json"), "{}\n");
    write(plans.join("specs/001-a/contracts/a.json"), "{}\n");
    write(plans.join("specs/001-a/plan.md"), "See contracts/api.json\n");
    let code = app.join("src/main.ts");
    write(
        code.clone(),
        "// contracts/api.json\n// contracts/shared.json\n// specs/001-a/contracts/a.json\nimport '../specs/001-a/contracts/a.json';\n",
    );
    let mut c = Client::start(&app);
    let top = app.parent().unwrap();
    for (line, to) in [
        // Its own repository's copy comes before the one of the specs.
        (0, "app/contracts/api.json:1"),
        (1, "plans/contracts/shared.json:1"),
        (2, "plans/specs/001-a/contracts/a.json:1"),
        (3, "plans/specs/001-a/contracts/a.json:1"),
    ] {
        assert_eq!(places(top, &c.definition(&code, line, 12)), [to]);
    }
    // A document in the specs looks only in its own repository.
    let plan = plans.join("specs/001-a/plan.md");
    assert_eq!(places(top, &c.definition(&plan, 0, 8)), ["plans/contracts/api.json:1"]);
    c.shutdown();
}

fn contract_walk_file(rel: &str) -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/contract-walk")
        .join(rel)
}

const ORDERS_API: &str = "001 contracts/orders-api.md, Contract: Orders API";

/// The calls one step from the first item at `needle`, and the items they lead to.
fn contract_step(c: &mut Client, method: &str, item: &Value) -> (Vec<(String, Vec<u64>)>, Vec<Value>) {
    let end = if method == "incoming" { "from" } else { "to" };
    let next = walk_step(c, method, item);
    let next = next.into_iter().map(|call| call[end].clone()).collect();
    (walked(c, method, item), next)
}

#[test]
fn contract_is_a_step_of_the_walk() {
    let mut c = Client::start(&contract_walk_file(""));
    let spec = contract_walk_file("specs/001-orders/spec.md");
    // Two headings of the contract cite the requirement: the contract is there once.
    let start = prepare(&mut c, &spec, "FR-001**");
    let (names, items) = contract_step(&mut c, "incoming", &start[0]);
    assert_eq!(names, calls(&[(ORDERS_API, &[5, 11])]));
    assert_eq!(items[0]["kind"], 1, "a file");
    assert_eq!(items[0]["detail"], "Contract · 001-orders");
    // Then what names the contract, apart from itself.
    let (names, _) = contract_step(&mut c, "incoming", &items[0]);
    assert_eq!(
        names,
        calls(&[
            ("contracts/events.ts", &[1]),
            ("001:T001", &[3]),
            ("002:FR-001", &[3]),
            ("src/label.ts", &[1]),
        ])
    );
    // And what it cites.
    let (names, items) = contract_step(&mut c, "outgoing", &items[0]);
    let cites = calls(&[
        ("001:FR-001", &[5, 11]),
        ("001:FR-002", &[7]),
        ("contracts/events.ts", &[11]),
    ]);
    assert_eq!(names, cites);
    // A contract that is code goes on too, unlike other code.
    assert_eq!(items[2]["detail"], "Contract");
    assert_eq!(
        contract_step(&mut c, "incoming", &items[2]).0,
        calls(&[(ORDERS_API, &[11]), ("src/queue.ts", &[1])])
    );
    assert_eq!(
        contract_step(&mut c, "outgoing", &items[2]).0,
        calls(&[("001:FR-002", &[1]), (ORDERS_API, &[1])])
    );
    c.shutdown();
}

#[test]
fn contract_starts_a_walk_at_its_title_and_at_its_path() {
    let mut c = Client::start(&contract_walk_file(""));
    let api = contract_walk_file("specs/001-orders/contracts/orders-api.md");
    for (file, needle) in [
        ("specs/001-orders/contracts/orders-api.md", "Orders API"),
        ("specs/001-orders/tasks.md", "contracts/orders"),
        ("src/label.ts", "specs/001-orders"),
    ] {
        let items = prepare(&mut c, &contract_walk_file(file), needle);
        assert_eq!(items.len(), 1, "{file}");
        assert_eq!(items[0]["name"], ORDERS_API, "{file}");
        assert_eq!(items[0]["uri"], uri(&api), "{file}");
    }
    // Its other headings are no start.
    assert_eq!(prepare(&mut c, &api, "Fields"), Vec::<Value>::new());
    // What a task cites holds the contract.
    let task = prepare(&mut c, &contract_walk_file("specs/001-orders/tasks.md"), "T001");
    assert_eq!(walked(&mut c, "outgoing", &task[0]), calls(&[(ORDERS_API, &[3])]));
    c.shutdown();

    // One that the index holds no text of, and a path that fits three.
    let mut c = Client::start(&contracts_root());
    let plan = contracts_root().join("specs/002-search/plan.md");
    let items = prepare(&mut c, &plan, "contracts/orders.yaml §2");
    assert_eq!(items[0]["name"], "contracts/orders.yaml");
    assert_eq!(
        walked(&mut c, "incoming", &items[0]),
        calls(&[
            ("002 plan.md, Implementation Plan: Search", &[4, 4]),
            ("src/client.ts", &[5])
        ])
    );
    assert_eq!(walked(&mut c, "outgoing", &items[0]), []);
    let any = prepare(
        &mut c,
        &contracts_root().join("src/client.ts"),
        "contracts/api.json, and",
    );
    let names: Vec<_> = any.iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "001 contracts/api.json",
            "002 contracts/api.json",
            "003 contracts/api.json"
        ]
    );
    c.shutdown();
}

#[test]
fn contract_joins_the_walk_of_its_feature() {
    let mut c = Client::start(&contract_walk_file(""));
    let title = |c: &mut Client, f: &str| {
        let spec = contract_walk_file(&format!("specs/{f}/spec.md"));
        prepare(c, &spec, "Feature Specification").remove(0)
    };
    let orders = title(&mut c, "001-orders");
    let shipping = title(&mut c, "002-shipping");
    let names = |c: &mut Client, method: &str, item: &Value| -> Vec<String> {
        let end = if method == "incoming" { "from" } else { "to" };
        let calls = walk_step(c, method, item).into_iter();
        calls.map(|call| call[end]["name"].as_str().unwrap().into()).collect()
    };
    assert_eq!(
        names(&mut c, "incoming", &orders),
        [
            "contracts/events.ts → FR-002, contracts/orders-api.md",
            "002:FR-001 A label MUST show the total of ../001-orders/contracts/orders-api.md. → contracts/orders-api.md",
            "src/label.ts → contracts/orders-api.md",
        ]
    );
    assert_eq!(
        names(&mut c, "outgoing", &orders),
        ["contracts/events.ts ← contracts/orders-api.md"]
    );
    assert_eq!(names(&mut c, "outgoing", &shipping), [format!("{ORDERS_API} ← FR-001")]);
    c.shutdown();
}
