//! The query subcommands and the edit hook, run as processes the way an
//! agent runs them, and compared with the server's answers over stdio
//! (specs/004-agent-queries).

#[path = "common/client.rs"]
mod client_impl;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use client_impl::{Client, fixture_root, uri};
use serde_json::{Value, json};

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Out {
    fn json(&self) -> Value {
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}: {}", self.stdout))
    }
}

fn run_in(dir: &Path, args: &[&str], stdin: &str) -> Out {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ledger-lsp"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn run(args: &[&str]) -> Out {
    run_in(&fixture_root(), args, "")
}

/// `path:line:col` of each item of a JSON answer.
fn cli_locs(v: &Value) -> Vec<String> {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| format!("{}:{}:{}", i["path"].as_str().unwrap(), i["line"], i["column"]))
        .collect()
}

/// Asks the server the same question: the reference in an unsaved document
/// of `feature` (or at the top of `specs/`), the cursor at its end.
struct Server {
    c: Client,
    version: i64,
}

impl Server {
    fn start() -> Server {
        let mut c = Client::start(&fixture_root());
        c.settle(Duration::from_millis(200));
        Server { c, version: 0 }
    }

    fn doc(feature: Option<&str>) -> PathBuf {
        let specs = fixture_root().join("specs");
        feature.map_or(specs.clone(), |f| specs.join(f)).join(".query.md")
    }

    fn put(&mut self, feature: Option<&str>, text: &str) -> (PathBuf, Value) {
        let doc = Self::doc(feature);
        self.version += 1;
        self.c.notify(
            "textDocument/didOpen",
            json!({ "textDocument": { "uri": uri(&doc), "languageId": "markdown", "version": self.version, "text": text } }),
        );
        let at = Client::at(&doc, 0, text.encode_utf16().count() as u32 - 1);
        (doc, at)
    }

    fn close(&mut self, doc: &Path) {
        self.c
            .notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(doc) } }));
    }

    /// Locations as the CLI prints them, without the query document's own.
    fn locs(doc: &Path, v: &Value) -> Vec<String> {
        let base = uri(&fixture_root());
        let list = match v {
            Value::Array(a) => a.clone(),
            Value::Null => vec![],
            one => vec![one.clone()],
        };
        list.iter()
            .filter(|l| l["uri"] != uri(doc))
            .map(|l| {
                let u = l["uri"].as_str().unwrap();
                format!(
                    "{}:{}:{}",
                    u.strip_prefix(&base).unwrap().trim_start_matches('/'),
                    l["range"]["start"]["line"].as_u64().unwrap() + 1,
                    l["range"]["start"]["character"].as_u64().unwrap() + 1
                )
            })
            .collect()
    }

    fn definition(&mut self, feature: Option<&str>, text: &str) -> Vec<String> {
        let (doc, at) = self.put(feature, text);
        let v = self.c.request("textDocument/definition", at);
        self.close(&doc);
        Self::locs(&doc, &v)
    }

    fn references(&mut self, feature: Option<&str>, text: &str) -> Vec<String> {
        let (doc, mut at) = self.put(feature, text);
        at["context"] = json!({ "includeDeclaration": true });
        let v = self.c.request("textDocument/references", at);
        self.close(&doc);
        Self::locs(&doc, &v)
    }

    fn hover(&mut self, feature: Option<&str>, text: &str) -> String {
        let (doc, at) = self.put(feature, text);
        let v = self.c.request("textDocument/hover", at);
        self.close(&doc);
        v["contents"]["value"].as_str().unwrap_or("").to_string()
    }

    fn completion(&mut self, feature: Option<&str>, text: &str) -> Vec<String> {
        let (doc, mut at) = self.put(feature, text);
        at["position"]["character"] = json!(text.encode_utf16().count());
        let v = self.c.request("textDocument/completion", at);
        self.close(&doc);
        let mut items: Vec<(String, String)> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| {
                (
                    i["sortText"].as_str().unwrap().to_string(),
                    i["label"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        items.sort();
        items.into_iter().map(|(_, l)| l).collect()
    }
}

#[test]
fn def_refs_and_hover_match_the_server() {
    let mut s = Server::start();
    // (feature the server's document is in, the CLI's arguments)
    let cases: &[(Option<&str>, &[&str])] = &[
        (None, &["001:FR-002"]),
        (None, &["001-photo-albums:Album"]),
        (None, &["002:SC-001"]),
        (Some("002-sharing"), &["FR-001", "--in", "002"]),
        (Some("002-sharing"), &["FR-003", "--in", "002-sharing"]),
        (Some("001-photo-albums"), &["Album", "--in", "specs/001-photo-albums"]),
        (Some("001-photo-albums"), &["US2", "--in", "001"]),
        (Some("001-photo-albums"), &["User Story 1", "--in", "001"]),
        (Some("001-photo-albums"), &["FR-999", "--in", "001"]),
        (None, &["003:FR-001"]),
        // Cited in TypeScript, outside specs/ and in a feature's directory.
        (None, &["001:T002"]),
        (Some("001-photo-albums"), &["T002", "--in", "001"]),
    ];
    for (feature, args) in cases {
        let reference = args[0];
        let mut a = vec!["def"];
        a.extend_from_slice(args);
        a.push("--json");
        let def = run(&a);
        let found = def.json()["status"] == "found";
        assert!(!found || !cli_locs(&def.json()).is_empty(), "def {args:?}");
        assert_eq!(
            cli_locs(&def.json()),
            s.definition(*feature, reference),
            "def {args:?}: {}",
            def.stderr
        );
        a[0] = "refs";
        assert_eq!(
            cli_locs(&run(&a).json()),
            s.references(*feature, reference),
            "refs {args:?}"
        );
        a[0] = "hover";
        let server = s.hover(*feature, reference);
        assert!(!server.is_empty(), "the server hovers {args:?}");
        assert_eq!(run(&a).json()["hover"].as_str().unwrap_or(""), server, "hover {args:?}");
    }
    s.c.shutdown();
}

#[test]
fn completion_matches_the_server_in_order() {
    let mut s = Server::start();
    let cases: &[(Option<&str>, &[&str])] = &[
        (Some("002-sharing"), &["FR-00", "--in", "002"]),
        (None, &["001:FR-"]),
        (None, &["00"]),
        (Some("001-photo-albums"), &["001:Ph", "--in", "001"]),
    ];
    for (feature, args) in cases {
        let mut a = vec!["complete"];
        a.extend_from_slice(args);
        a.push("--json");
        let out = run(&a);
        let labels: Vec<String> = out.json()["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["label"].as_str().unwrap().to_string())
            .collect();
        assert!(!labels.is_empty(), "complete {args:?}");
        assert_eq!(labels, s.completion(*feature, args[0]), "complete {args:?}");
    }
    s.c.shutdown();
}

#[test]
fn text_output_is_one_line_per_location() {
    let out = run(&["def", "001:FR-002"]);
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (
            0,
            "specs/001-photo-albums/spec.md:20:5: - **FR-002**: System MUST let users drag albums to reorder them\n"
        )
    );
    let out = run(&["complete", "001:FR-00"]);
    assert!(
        out.stdout
            .starts_with("001:FR-001\t001-photo-albums\tSystem MUST group photos into albums by date\n"),
        "{}",
        out.stdout
    );
}

#[test]
fn refs_lists_citations_in_code() {
    let root = std::env::temp_dir().join(format!("ledger-refs-code-{}", std::process::id()));
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write(
        "specs/001-a/spec.md",
        "- **FR-001**: a\n- **FR-002**: b\n- **FR-003**: c\n",
    );
    write(
        "specs/002-b/spec.md",
        "- **FR-001**: other\n\n### Key Entities\n\n- **Album**: x\n",
    );
    write(
        "src/x.ts",
        "// 001:FR-001 here\n// FR-001 bare\n// FR-001 to FR-003\nconst s = '002:Album';\n",
    );
    write("src/other.ts", "// 002:FR-001 only\nconst FR = '001:FR-9';\n");
    // Its nearest specs/ is its own, so it cites that project's FR-001.
    write("sub/specs/001-a/spec.md", "- **FR-001**: nested\n");
    write("sub/y.ts", "// 001:FR-001\n");
    let locs = |args: &[&str]| cli_locs(&run_in(&root, &[&["refs", "--json"], args].concat(), "").json());
    // The bare ids match both features, so they are listed for each of them.
    let one = locs(&["001:FR-001"]);
    let two = locs(&["001:FR-002"]);
    let album = locs(&["002:Album"]);
    let bare_album = locs(&["Album", "--in", "002"]);
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        one,
        [
            "specs/001-a/spec.md:1:5",
            "src/x.ts:1:4",
            "src/x.ts:2:4",
            "src/x.ts:3:4"
        ]
    );
    assert_eq!(two, ["specs/001-a/spec.md:2:5", "src/x.ts:3:4"]);
    assert_eq!(album, ["specs/002-b/spec.md:5:5", "src/x.ts:4:12"]);
    assert_eq!(bare_album, album);
}

#[test]
fn a_bare_id_resolves_in_the_working_directory_s_feature() {
    let dir = fixture_root().join("specs/002-sharing");
    let here = run_in(&dir, &["def", "FR-001"], "");
    let named = run(&["def", "FR-001", "--in", "002"]);
    assert_eq!((here.code, &here.stdout), (0, &named.stdout));
    assert!(
        here.stdout.starts_with("specs/002-sharing/spec.md:7:"),
        "{}",
        here.stdout
    );
}

#[test]
fn a_bare_id_with_no_feature_lists_the_features_that_define_it() {
    let out = run(&["def", "SC-001", "--json"]);
    assert_eq!(out.code, 1);
    let v = out.json();
    assert_eq!(v["status"], "nothing");
    let note = v["note"].as_str().unwrap();
    assert!(
        note.contains("001-photo-albums") && note.contains("002-sharing"),
        "{note}"
    );
}

#[test]
fn ids_lists_a_feature_s_definitions_in_id_order() {
    let out = run(&["ids", "001", "--json"]);
    assert_eq!(out.code, 0);
    let ids: Vec<String> = out.json()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| format!("{} {}", i["id"].as_str().unwrap(), i["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        &ids[..7],
        [
            "FR-001 Fr",
            "FR-002 Fr",
            "FR-003 Fr",
            "SC-001 Sc",
            "US1 Story",
            "US2 Story",
            "T001 Task"
        ]
    );
    assert!(ids.contains(&"Album Entity".to_string()) && ids.contains(&"CHK001 Check".to_string()));
    assert!(
        run(&["ids", "002-sharing"])
            .stdout
            .starts_with("FR-001\tFr\tspecs/002-sharing/spec.md:7:")
    );
    assert_eq!(run(&["ids", "003"]).code, 3, "a namespace that names two features");
    assert_eq!(run(&["ids", "099"]).code, 1);
}

#[test]
fn exit_status_tells_found_nothing_ambiguous_and_usage_apart() {
    for (args, code, status) in [
        (&["def", "001:FR-002"][..], 0, "found"),
        (&["def", "001:FR-999"][..], 1, "nothing"),
        (&["def", "099:FR-001"][..], 1, "nothing"),
        (&["def", "FR-003", "--in", "002"][..], 3, "ambiguous"),
        (&["refs", "FR-003", "--in", "002"][..], 3, "ambiguous"),
        (&["hover", "003:FR-001"][..], 3, "ambiguous"),
        (&["complete", "001:FR-9"][..], 1, "nothing"),
    ] {
        let mut a = args.to_vec();
        a.push("--json");
        let out = run(&a);
        assert_eq!(
            (out.code, out.json()["status"].as_str().unwrap()),
            (code, status),
            "{args:?}"
        );
    }
    let undefined = run(&["def", "001:FR-999"]);
    assert!(
        undefined.stdout.contains("is not defined in `001-photo-albums`"),
        "{}",
        undefined.stdout
    );
    for args in [
        &["def", "not a reference"][..],
        &["def", "FR-001 and FR-002", "--in", "001"],
        &["def"],
        &["def", "FR-001", "--in", "999"],
        &["def", "FR-001", "--bogus"],
        &["complete", "hello"],
    ] {
        assert_eq!(run(args).code, 2, "{args:?}");
    }
    let outside = run_in(&std::env::temp_dir(), &["def", "001:FR-001"], "");
    assert_eq!(outside.code, 2);
    assert!(outside.stderr.contains("no specs/"), "{}", outside.stderr);
}

// The edit hook (story 2).

fn repo(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("ledger-lsp-hook-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for f in ["001-a", "002-b"] {
        std::fs::create_dir_all(root.join("specs").join(f)).unwrap();
    }
    std::fs::write(root.join("specs/001-a/spec.md"), "# A\n\n- **FR-001**: Does a thing.\n").unwrap();
    std::fs::write(root.join("specs/002-b/spec.md"), "# B\n\nCites 001:FR-999.\n").unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    root
}

fn hook(root: &Path, file: &Path) -> Out {
    let event = json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Edit",
        "cwd": root,
        "tool_input": { "file_path": file },
    });
    run_in(root, &["hook"], &event.to_string())
}

#[test]
fn hook_is_silent_on_a_clean_feature_and_reports_a_broken_one() {
    let root = repo("edit");
    let plan = root.join("specs/001-a/plan.md");
    std::fs::write(&plan, "Implements FR-001.\n").unwrap();
    let out = hook(&root, &plan);
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (0, ""),
        "clean feature, though 002-b is broken"
    );

    std::fs::write(&plan, "Implements FR-001.\nAnd FR-404.\n").unwrap();
    let out = hook(&root, &plan);
    assert_eq!(out.code, 0);
    let v = out.json();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    let context = v["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    let lines: Vec<&str> = context.lines().collect();
    assert_eq!(
        lines,
        [
            "ledger-lsp check --strict: 1 diagnostic in specs/001-a",
            "specs/001-a/plan.md:2:5: undefined FR-404 is not defined in 001-a"
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn hook_reports_a_file_directly_under_specs() {
    let root = repo("top-level");
    let readme = root.join("specs/README.md");
    std::fs::write(&readme, "See 001:FR-001.\n").unwrap();
    let out = hook(&root, &readme);
    assert_eq!(
        (out.code, out.stdout.as_str()),
        (0, ""),
        "clean file, though 002-b is broken"
    );

    std::fs::write(&readme, "See 001:FR-001.\nAnd 001:FR-404.\n").unwrap();
    let out = hook(&root, &readme);
    assert_eq!(out.code, 0);
    let v = out.json();
    let context = v["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    let lines: Vec<&str> = context.lines().collect();
    assert_eq!(
        lines,
        [
            "ledger-lsp check --strict: 1 diagnostic in specs/README.md",
            "specs/README.md:2:5: undefined FR-404 is not defined in 001-a"
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn hook_ignores_paths_outside_specs_and_bad_input() {
    let root = repo("ignore");
    // Broken citations that would be reported if these files were checked.
    std::fs::write(root.join("README.md"), "See 001:FR-404.\n").unwrap();
    std::fs::write(root.join("src/main.rs"), "// 001:FR-404\n").unwrap();
    for file in [root.join("src/main.rs"), root.join("README.md")] {
        let out = hook(&root, &file);
        assert_eq!((out.code, out.stdout.as_str()), (0, ""), "{}", file.display());
    }
    for input in ["", "not json", "{}", r#"{"tool_input":{}}"#] {
        let out = run_in(&root, &["hook"], input);
        assert_eq!((out.code, out.stdout.as_str()), (0, ""), "{input:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
