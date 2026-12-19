//! End-to-end: the real binary over JSON-RPC stdio against `tests/fixtures`.

#[path = "common/client.rs"]
mod client_impl;

use std::path::PathBuf;
use std::time::Duration;

use client_impl::{Client, find, fixture_root, uri};
use serde_json::Value;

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
