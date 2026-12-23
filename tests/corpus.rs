//! Corpus eval over pinned SpecKit repositories (`mise run fetch:corpus`).
//!
//! Two kinds of check, both deterministic:
//! - gold: hand-verified facts about specific lines of real specs;
//! - snapshot: every diagnostic and the per-kind counts, compared to the
//!   committed baseline in `tests/corpus/snapshots/`. A change in recognition
//!   shows up as a reviewable diff; `UPDATE_SNAPSHOTS=1` accepts it.
//!
//! Without the corpus, or in a debug build (minutes instead of seconds), these
//! tests skip, unless `LEDGER_REQUIRE_CORPUS=1`, which `test:corpus` sets.

use std::path::{Path, PathBuf};

use ledger_lsp::check;
use ledger_lsp::syntax::{Key, Kind, Role};
use ledger_lsp::workspace::{Feature, Resolution, Workspace};

fn corpus(name: &str) -> Option<PathBuf> {
    let required = std::env::var_os("LEDGER_REQUIRE_CORPUS").is_some();
    if cfg!(debug_assertions) && !required {
        eprintln!("skipping: debug build; run mise run test:corpus");
        return None;
    }
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(".corpus").join(name);
    if p.join("specs").is_dir() {
        return Some(p);
    }
    assert!(!required, "corpus {name} missing; run mise run fetch:corpus");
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

/// The requests T016 makes from one document: each typed token, with the
/// entities (feature, key) whose items it must offer.
fn completion_requests<'a>(ws: &'a Workspace, root: &Path) -> Vec<(String, Vec<(&'a Feature, &'a Key)>)> {
    let mut bare: std::collections::BTreeMap<String, Vec<(&Feature, &Key)>> = Default::default();
    let mut out = Vec::new();
    let mut features: Vec<&Feature> = ws.features().filter(|f| &*f.root == root).collect();
    features.sort_by(|a, b| a.name.cmp(&b.name));
    for f in features {
        let mut keys: Vec<&Key> = f.keys().collect();
        keys.sort();
        let ns = ws.namespace_for(f);
        for key in keys {
            if key.kind != Kind::Entity {
                bare.entry(key.display()).or_default().push((f, key));
            }
            // Contract: only names 001's entity-name spells are offered.
            let spellable = key.kind != Kind::Entity
                || (key.name.starts_with(|c: char| c.is_ascii_uppercase())
                    && key.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if let (Some(ns), true) = (&ns, spellable) {
                out.push((format!("{ns}:{}", key.display()), vec![(f, key)]));
            }
        }
    }
    out.extend(bare);
    out
}

/// An item a request must offer: the feature's directory, the key, and the
/// feature's name, which the item shows in `labelDetails`.
type Expected = (std::sync::Arc<Path>, Key, String);

/// SC-001: every entity, typed as its full id and as its namespace form
/// from one document per feature and from each top-level document, is
/// offered, and the inserted item resolves to it.
#[test]
fn completion_round_trip_resolves_every_entity() {
    use tower_lsp_server::ls_types::{CompletionTextEdit, Position};
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let mut ws = index(&root);
        let specs = root.join("specs");
        let mut docs: Vec<PathBuf> = Vec::new();
        let mut paths: Vec<PathBuf> = ws.paths_in_root(&specs).map(Path::to_path_buf).collect();
        paths.sort();
        let mut seen = std::collections::BTreeSet::new();
        for p in paths {
            match &ws.loc(&p).unwrap().feature {
                Some(f) => {
                    if seen.insert(f.clone()) {
                        docs.push(p);
                    }
                }
                None => docs.push(p),
            }
        }
        let (mut checked, mut cut, mut failed) = (0usize, 0usize, Vec::new());
        for doc in &docs {
            let original = ws.text(doc).unwrap().to_string();
            let own = ws.loc(doc).unwrap().feature.clone();
            let base = text_lines(&original);
            let requests: Vec<(String, Vec<Expected>)> = completion_requests(&ws, &specs)
                .into_iter()
                .map(|(t, want)| {
                    let want = want
                        .into_iter()
                        .filter(|(f, _)| own.as_ref() == Some(&f.dir) || ws.namespace_for(f).is_some())
                        .map(|(f, k)| (f.dir.clone(), k.clone(), f.name.to_string()))
                        .collect();
                    (t, want)
                })
                .collect();
            for chunk in requests.chunks(200) {
                let typed: String = chunk.iter().map(|(t, _)| format!("\nAlso {t}")).collect();
                ws.update(doc, &format!("{original}\n{typed}\n"));
                let mut inserted = Vec::new();
                for (i, (token, want)) in chunk.iter().enumerate() {
                    let line = (base + 1 + i) as u32;
                    let at = Position::new(line, (5 + token.encode_utf16().count()) as u32);
                    let items = ws.completion(doc, at, true);
                    for (dir, key, fname) in want {
                        let found = items.iter().find(|it| {
                            it.label_details.as_ref().and_then(|d| d.description.as_deref()) == Some(fname.as_str())
                                && it.data.as_ref().and_then(|d| d["id"].as_str()) == Some(key.display().as_str())
                        });
                        match found.and_then(|it| it.text_edit.as_ref()) {
                            Some(CompletionTextEdit::Edit(e)) => {
                                inserted.push((e.new_text.clone(), dir.clone(), key.clone(), token.clone()))
                            }
                            // FR-012: a full answer may cut it, but only on a bare id.
                            _ if items.len() == 200 && !token.contains(':') => cut += 1,
                            _ => failed.push(format!("{}: {token} offers nothing for {fname}", doc.display())),
                        }
                    }
                }
                let text: String = inserted.iter().map(|(t, ..)| format!("\nAlso {t}")).collect();
                ws.update(doc, &format!("{original}\n{text}\n"));
                for (i, (new_text, dir, key, token)) in inserted.iter().enumerate() {
                    checked += 1;
                    let line = (base + 1 + i) as u32;
                    let at = Position::new(line, (5 + new_text.encode_utf16().count() - 1) as u32);
                    let ok = match ws.hit(doc, at) {
                        Some(ledger_lsp::workspace::Hit::Ref(r)) => match ws.resolve(doc, r) {
                            Resolution::Resolved(d) | Resolution::AmbiguousDefinition(d) => {
                                d.iter().any(|d| d.feature == *dir && d.def.key == *key)
                            }
                            _ => false,
                        },
                        _ => false,
                    };
                    if !ok {
                        failed.push(format!(
                            "{}: {token} inserted {new_text}, which does not resolve",
                            doc.display()
                        ));
                    }
                }
            }
            ws.update(doc, &original);
        }
        eprintln!(
            "{name}: {checked} round trips from {} documents; {cut} bare-id requests cut at 200 items",
            docs.len()
        );
        assert!(checked > 0, "{name}: nothing checked");
        assert!(
            failed.is_empty(),
            "{name}: {} failures, first: {:#?}",
            failed.len(),
            &failed[..failed.len().min(10)]
        );
    }
}

fn text_lines(text: &str) -> usize {
    ledger_lsp::text::lines(text).count()
}

/// SC-003: on lines with no reference or definition, completion at the end
/// of a word answers at most 1% of the time.
#[test]
fn completion_stays_quiet_on_prose() {
    use tower_lsp_server::ls_types::Position;
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        let (mut words, mut answered, mut examples) = (0usize, 0usize, Vec::new());
        let specs = root.join("specs");
        let mut paths: Vec<&Path> = ws.paths_in_root(&specs).collect();
        paths.sort();
        for p in paths {
            let busy: std::collections::BTreeSet<u32> = ws
                .refs(p)
                .map(|r| r.range.start.line)
                .chain(ws.defs(p).map(|d| d.range.start.line))
                .collect();
            for (n, line) in ledger_lsp::text::lines(ws.text(p).unwrap()).enumerate() {
                let n = n as u32;
                if busy.contains(&n) {
                    continue;
                }
                let mut col = 0u32;
                let mut in_word = false;
                for c in line.chars().chain(std::iter::once(' ')) {
                    if c.is_whitespace() {
                        if in_word {
                            words += 1;
                            if !ws.completion(p, Position::new(n, col), true).is_empty() {
                                answered += 1;
                                if examples.len() < 10 {
                                    examples.push(format!("{}:{}: {line}", p.display(), n + 1));
                                }
                            }
                        }
                        in_word = false;
                    } else {
                        in_word = true;
                    }
                    col += c.len_utf16() as u32;
                }
            }
        }
        let rate = answered as f64 / words.max(1) as f64;
        eprintln!(
            "{name}: {answered} of {words} word ends answered ({:.3}%)",
            rate * 100.0
        );
        assert!(words > 0, "{name}: no prose found");
        assert!(
            rate <= 0.01,
            "{name}: {:.2}% answered, e.g. {examples:#?}",
            rate * 100.0
        );
    }
}

/// Spec 004 SC-001: for references sampled from every corpus repository,
/// `def`, `refs` and `hover` through the query code give the server's
/// answer at the reference's own place.
#[test]
fn queries_match_the_server_on_sampled_references() {
    use ledger_lsp::query;
    use tower_lsp_server::ls_types::Position;
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let root = root.canonicalize().unwrap();
        let mut ws = index(&root.join("specs"));
        // Every reference a query can be asked about: not a task's story
        // marker (its parent role is only in tasks.md), not a bare id at
        // the top of specs/ (a query asks for a feature there).
        let mut paths: Vec<PathBuf> = ws.paths().map(Path::to_path_buf).collect();
        paths.sort();
        let mut refs = Vec::new();
        for p in &paths {
            let feature = ws.loc(p).unwrap().feature.clone();
            let text = ws.text(p).unwrap().to_string();
            let lines: Vec<&str> = ledger_lsp::text::lines(&text).collect();
            for r in ws.refs(p) {
                if r.role == Role::Parent || (r.namespace.is_none() && feature.is_none()) {
                    continue;
                }
                let line = lines[r.range.start.line as usize];
                let (a, b) = (
                    ledger_lsp::text::byte_of_col(line, r.range.start.character),
                    ledger_lsp::text::byte_of_col(line, r.range.end.character),
                );
                let pos = Position::new(r.range.start.line, r.range.end.character - 1);
                let own = (r.range.start.line + 1, r.range.start.character + 1);
                refs.push((p.clone(), feature.clone(), line[a..b].to_string(), pos, own));
            }
        }
        let step = (refs.len() / 60).max(1);
        let rel = |p: &Path| p.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/");
        let mut asked = 0;
        for (p, feature, written, pos, (line, col)) in refs.into_iter().step_by(step) {
            let server_def: Vec<String> = ws
                .definition(&p, pos)
                .iter()
                .map(|(d, r)| format!("{}:{}:{}", rel(d), r.start.line + 1, r.start.character + 1))
                .collect();
            let mut server_refs: Vec<String> = ws
                .references(&p, pos, true)
                .iter()
                .map(|(d, r)| format!("{}:{}:{}", rel(d), r.start.line + 1, r.start.character + 1))
                .collect();
            server_refs.sort();
            let server_hover = ws.hover(&p, pos).map(|(h, _)| h);
            let own = format!("{}:{line}:{col}", rel(&p));
            let feature = feature.as_deref();
            let locs = |a: query::Answer| -> Vec<String> {
                a.items
                    .iter()
                    .map(|i| format!("{}:{}:{}", i.path, i.line, i.column))
                    .collect()
            };
            let ctx = format!("{name}: {written} at {own}");
            let def = query::ask(&mut ws, &root, feature, "def", &written).unwrap_or_else(|e| panic!("{ctx}: {e}"));
            assert_eq!(locs(def), server_def, "def {ctx}");
            // The query's own document is left out; the sampled place is a
            // real file, so it stays in both answers.
            let mut refs = locs(query::ask(&mut ws, &root, feature, "refs", &written).unwrap());
            refs.sort();
            assert_eq!(refs, server_refs, "refs {ctx}");
            let hover = query::ask(&mut ws, &root, feature, "hover", &written).unwrap();
            assert_eq!(hover.hover, server_hover, "hover {ctx}");
            asked += 1;
        }
        eprintln!("{name}: {asked} references asked");
    }
}

/// Spec 004 FR-016: every definition is found by the name symbol search gives it.
#[test]
fn symbol_search_finds_every_definition_by_its_name() {
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        for f in ws.features() {
            let Some(ns) = ws.namespace_for(f) else { continue };
            for d in ws.ids(f) {
                let query = format!("{ns}:{}", d.def.key.display());
                let found = ws.find_symbols(&query);
                assert!(
                    found.iter().any(|s| s.path == d.path && s.range == d.def.range),
                    "{name}: {query} does not find {}:{}",
                    d.path.display(),
                    d.def.range.start.line + 1
                );
            }
        }
    }
}
