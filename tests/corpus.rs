//! Corpus eval over pinned SpecKit repositories (`mise run fetch:corpus`).
//!
//! Two kinds of check, both deterministic:
//! - gold: hand-verified facts about specific lines of real specs;
//! - snapshot: every diagnostic and the per-kind counts, compared to the
//!   committed baseline in `tests/corpus/snapshots/`. A change in recognition
//!   shows up as a reviewable diff; `UPDATE_SNAPSHOTS=1` accepts it.
//!
//! Without the corpus these tests skip, unless `LEDGER_REQUIRE_CORPUS=1`.

use std::path::{Path, PathBuf};

use ledger_lsp::check;
use ledger_lsp::syntax::{Kind, Role};
use ledger_lsp::workspace::{Resolution, Workspace};

fn corpus(name: &str) -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(".corpus").join(name);
    if p.join("specs").is_dir() {
        return Some(p);
    }
    assert!(
        std::env::var_os("LEDGER_REQUIRE_CORPUS").is_none(),
        "corpus {name} missing; run mise run fetch:corpus"
    );
    eprintln!("skipping: corpus {name} not fetched");
    None
}

fn repos() -> Vec<String> {
    include_str!("corpus/repos.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .collect()
}

fn index(root: &Path) -> Workspace {
    let mut ws = Workspace::new();
    ledger_lsp::server::scan(&mut ws, root);
    ws
}

#[test]
fn snapshots() {
    let mut failed = Vec::new();
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let (lines, summary) = check::report(std::slice::from_ref(&root));
        let got = format!("{summary}\n{}\n", lines.join("\n"));
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/corpus/snapshots")
            .join(format!("{name}.txt"));
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &got).unwrap();
            continue;
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        if want != got {
            let want: Vec<_> = want.lines().collect();
            let gotl: Vec<_> = got.lines().collect();
            let removed: Vec<_> = want.iter().filter(|l| !gotl.contains(l)).take(10).collect();
            let added: Vec<_> = gotl.iter().filter(|l| !want.contains(l)).take(10).collect();
            failed.push(format!("{name}:\n  - {removed:?}\n  + {added:?}"));
        }
    }
    assert!(
        failed.is_empty(),
        "corpus changed (UPDATE_SNAPSHOTS=1 to accept):\n{}",
        failed.join("\n")
    );
}

/// SC-001: every task's parent story resolves or is reported.
#[test]
fn every_task_parent_resolves_or_is_reported() {
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        let (mut parents, mut resolved, mut reported) = (0, 0, 0);
        for p in ws.paths() {
            let diags = ws.diagnostics(p);
            for r in ws.refs(p).filter(|r| r.role == Role::Parent) {
                parents += 1;
                match ws.resolve(p, r) {
                    Resolution::Resolved(_) => resolved += 1,
                    _ => {
                        assert!(
                            diags.iter().any(|d| d.range == r.range),
                            "{name}: unreported parent at {}:{:?}",
                            p.display(),
                            r.range
                        );
                        reported += 1;
                    }
                }
            }
        }
        assert_eq!(parents, resolved + reported);
        assert!(parents > 0, "{name}: no task parents found");
    }
}

fn file(root: &Path, rel: &str) -> PathBuf {
    root.join(rel)
}

#[test]
fn gold_skills_viewer_shared_feature_number_is_ambiguous() {
    let Some(root) = corpus("skills-viewer") else { return };
    let ws = index(&root);
    let names: Vec<_> = ws
        .features_named(&root.join("specs"), "001")
        .iter()
        .map(|f| f.name.to_string())
        .collect();
    assert_eq!(
        names,
        [
            "001-005-code-quality",
            "001-020-test-backfill",
            "001-core-skill-explorer"
        ]
    );
    // The full directory name is not ambiguous.
    assert_eq!(
        ws.features_named(&root.join("specs"), "001-core-skill-explorer").len(),
        1
    );
}

#[test]
fn gold_traderx_colon_keys_are_not_namespaces() {
    let Some(root) = corpus("traderx") else { return };
    let ws = index(&root);
    let p = file(&root, "specs/017-cdm-lifecycle-mapping/contracts/cdm-mapping.md");
    let text = ws.text(&p).unwrap();
    assert!(text.contains("cdm:position:22214:IBM"));
    assert!(
        ws.refs(&p)
            .all(|r| r.namespace.as_ref().is_none_or(|(ns, _)| &**ns != "22214"))
    );
}

#[test]
fn gold_speckit_companion_named_spec_file_defines() {
    let Some(root) = corpus("speckit-companion") else {
        return;
    };
    let ws = index(&root);
    let p = file(&root, "specs/611-living-spec-surface/living-spec-surface.spec.md");
    assert!(ws.defs(&p).filter(|d| d.key.kind == Kind::Fr).count() >= 10);
    // tasks.md of that feature resolves its stories against it.
    let t = file(&root, "specs/611-living-spec-surface/tasks.md");
    let parents: Vec<_> = ws.refs(&t).filter(|r| r.role == Role::Parent).collect();
    assert!(!parents.is_empty());
    assert!(
        parents
            .iter()
            .all(|r| matches!(ws.resolve(&t, r), Resolution::Resolved(_)))
    );
}

#[test]
fn gold_skills_viewer_partial_checkbox_tasks_define() {
    let Some(root) = corpus("skills-viewer") else { return };
    let ws = index(&root);
    let t = file(&root, "specs/001-core-skill-explorer/tasks.md");
    // Line 120: "- [~] T045 [P] [US2] Create useMarkdown hook ..."
    let d = ws.defs(&t).find(|d| d.key.display() == "T045").expect("T045 defined");
    assert_eq!(d.range.start.line, 119);
    assert!(d.text.starts_with("Create useMarkdown hook"));
}

#[test]
fn gold_openelis_unnumbered_feature_and_heading_definitions() {
    let Some(root) = corpus("openelis") else { return };
    let ws = index(&root);
    // "**FR-001: Box Creation**" in an unnumbered feature directory.
    let p = file(&root, "specs/OGC-62-referred-sample-management/spec.md");
    assert_eq!(
        ws.loc(&p)
            .unwrap()
            .feature
            .as_deref()
            .and_then(|f| f.file_name())
            .unwrap(),
        "OGC-62-referred-sample-management"
    );
    let spec = p;
    let d = ws.defs(&spec).find(|d| d.key.display() == "FR-001").expect("FR-001");
    assert_eq!(&*d.text, "Box Creation");
}
