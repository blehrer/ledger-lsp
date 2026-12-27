//! Corpus eval over pinned SpecKit repositories (`mise run fetch:corpus`).
//!
//! Two kinds of check, both deterministic:
//! - gold: hand-verified facts about specific lines of real specs;
//! - snapshot: every diagnostic and the per-kind counts, compared to the
//!   committed baseline in `tests/corpus/snapshots/`. A change in recognition
//!   shows up as a reviewable diff; `UPDATE_SNAPSHOTS=1` accepts it.
//!
//! Without the corpus, or in a debug build (minutes instead of seconds), these
//! tests skip, unless `SPECKIT_LS_REQUIRE_CORPUS=1`, which `test:corpus` sets.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use speckit_ls::check;
use speckit_ls::lsp::{Position, Range};
use speckit_ls::related;
use speckit_ls::syntax::{FileRole, Key, Kind, Role, key_of_id};
use speckit_ls::walk::{self, Node};
use speckit_ls::workspace::{EntityId, Feature, Resolution, Workspace};

fn corpus(name: &str) -> Option<PathBuf> {
    let required = std::env::var_os("SPECKIT_LS_REQUIRE_CORPUS").is_some();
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
    speckit_ls::server::scan(&mut ws, root);
    ws
}

/// Compares `got` with the committed snapshot `file`, or accepts it. Returns
/// a line for the failure message if they differ.
fn compare(file: &str, got: &str) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/snapshots")
        .join(file);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, got).unwrap();
        return None;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_default();
    if want == got {
        return None;
    }
    let want: Vec<_> = want.lines().collect();
    let gotl: Vec<_> = got.lines().collect();
    let removed: Vec<_> = want.iter().filter(|l| !gotl.contains(l)).take(10).collect();
    let added: Vec<_> = gotl.iter().filter(|l| !want.contains(l)).take(10).collect();
    Some(format!("{file}:\n  - {removed:?}\n  + {added:?}"))
}

/// The repository's Markdown under its top `specs/`, as before spec 003
/// (its SC-005): indexing the code around it changes none of this.
#[test]
fn snapshots() {
    let mut failed = Vec::new();
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let specs = root.join("specs");
        let markdown = |p: &Path| p.starts_with(&specs) && p.extension().is_some_and(|e| e == "md");
        let (lines, summary) = check::report_files(&index(&root), std::slice::from_ref(&root), markdown);
        let got = format!("{summary}\n{}\n", lines.join("\n"));
        failed.extend(compare(&format!("{name}.txt"), &got));
    }
    assert!(
        failed.is_empty(),
        "corpus changed (UPDATE_SNAPSHOTS=1 to accept):\n{}",
        failed.join("\n")
    );
}

/// Every reference in a code file as (path from `root`, line and column from
/// 1, text as written, what it resolves to), in order.
fn code_refs(ws: &Workspace, root: &Path) -> Vec<(String, u32, u32, String, String)> {
    let mut out = Vec::new();
    for p in ws.paths() {
        if !matches!(ws.loc(p).unwrap().role, FileRole::Code(_)) {
            continue;
        }
        let rel = p.strip_prefix(root).unwrap().display().to_string().replace('\\', "/");
        let lines: Vec<&str> = speckit_ls::text::lines(ws.text(p).unwrap()).collect();
        for r in ws.refs(p) {
            let line = lines[r.range.start.line as usize];
            let col = |c| speckit_ls::text::byte_of_col(line, c);
            let written = &line[col(r.range.start.character)..col(r.range.end.character)];
            let to = match ws.resolve(p, r) {
                Resolution::Resolved(d) => d[0].feature.file_name().unwrap().to_string_lossy().into_owned(),
                Resolution::Undefined(Some(f)) => format!("undefined in {}", f.name),
                Resolution::Undefined(None) => "undefined".into(),
                Resolution::UndefinedNamespace => "no such feature".into(),
                Resolution::UndefinedParentStory(_) => unreachable!("code has no story markers"),
                Resolution::AmbiguousNamespace(f) => format!("{} features", f.len()),
                Resolution::AmbiguousDefinition(d) => format!("{} definitions", d.len()),
            };
            let (l, c) = (r.range.start.line + 1, r.range.start.character + 1);
            out.push((rel.clone(), l, c, written.to_string(), to));
        }
    }
    out.sort();
    out
}

/// Every reference in the repositories' code (spec 003).
#[test]
fn code_snapshots() {
    let mut failed = Vec::new();
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let refs = code_refs(&index(&root), &root);
        let got: String = refs
            .iter()
            .map(|(path, line, col, written, to)| format!("{path}:{line}:{col}: {written} -> {to}\n"))
            .collect();
        failed.extend(compare(&format!("{name}.code.txt"), &got));
    }
    assert!(
        failed.is_empty(),
        "code references changed (UPDATE_SNAPSHOTS=1 to accept):\n{}",
        failed.join("\n")
    );
}

/// Spec 003 SC-002: at least 99% of the hand-checked citations are found, and
/// no id-shaped text outside a comment or string is.
#[test]
fn gold_code_citations() {
    let (mut wanted, mut missed, mut wrong) = (0usize, Vec::new(), Vec::new());
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let found: std::collections::HashSet<_> = code_refs(&index(&root), &root)
            .into_iter()
            .map(|(path, line, col, written, _)| (path, line, col, written))
            .collect();
        for entry in include_str!("corpus/code-gold.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let [sign, repo, path, line, col, id] = entry.split('\t').collect::<Vec<_>>()[..] else {
                panic!("not six columns: {entry}");
            };
            if repo != name {
                continue;
            }
            let (line, col) = (line.parse().unwrap(), col.parse().unwrap());
            match sign {
                "+" => {
                    wanted += 1;
                    if !found.contains(&(path.to_string(), line, col, id.to_string())) {
                        missed.push(entry);
                    }
                }
                // Whatever text is found there, it is wrong.
                "-" => wrong.extend(
                    found
                        .iter()
                        .any(|(p, l, c, _)| (p.as_str(), *l, *c) == (path, line, col))
                        .then_some(entry),
                ),
                _ => panic!("no sign: {entry}"),
            }
        }
    }
    assert!(
        missed.len() * 100 <= wanted,
        "missed {} of {wanted}: {missed:#?}",
        missed.len()
    );
    assert!(wrong.is_empty(), "found outside comments and strings: {wrong:#?}");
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
        // Prose typed into a code file is code, where nothing is offered.
        let markdown = |p: &&Path| p.extension().is_some_and(|e| e == "md");
        let mut paths: Vec<PathBuf> = ws
            .paths_in_root(&specs)
            .filter(markdown)
            .map(Path::to_path_buf)
            .collect();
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
                        Some(speckit_ls::workspace::Hit::Ref(r)) => match ws.resolve(doc, r) {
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
    speckit_ls::text::lines(text).count()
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
            for (n, line) in speckit_ls::text::lines(ws.text(p).unwrap()).enumerate() {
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
    use speckit_ls::query;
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
            let lines: Vec<&str> = speckit_ls::text::lines(&text).collect();
            for r in ws.refs(p) {
                if r.role == Role::Parent || (r.namespace.is_none() && feature.is_none()) {
                    continue;
                }
                let line = lines[r.range.start.line as usize];
                let (a, b) = (
                    speckit_ls::text::byte_of_col(line, r.range.start.character),
                    speckit_ls::text::byte_of_col(line, r.range.end.character),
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

/// `speckit-ls refs` parses only the code that may cite the id it is asked
/// about. The citations it finds are those of an index of the whole project.
#[test]
fn refs_find_the_code_citations_a_whole_index_finds() {
    let mut asked = 0;
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let root = root.canonicalize().unwrap();
        let specs = root.join("specs");
        let whole = index(&root);
        let mut cited: Vec<_> = whole
            .paths()
            .filter(|p| !p.starts_with(&specs))
            .flat_map(|p| whole.refs(p).map(|r| r.key.clone()))
            .collect();
        cited.sort();
        cited.dedup();
        for key in cited.iter().step_by((cited.len() / 8).max(1)) {
            let mut defs: Vec<_> = whole
                .paths_in_root(&specs)
                .flat_map(|p| whole.defs(p).map(move |d| (p, d)))
                .filter(|(_, d)| d.key == *key)
                .map(|(p, d)| (p.to_path_buf(), d.range.start))
                .collect();
            defs.sort_by(|a, b| a.0.cmp(&b.0));
            let Some((path, at)) = defs.first() else { continue };
            let part = speckit_ls::server::scan_for(&root, &specs, |text| {
                speckit_ls::syntax::may_cite(text, &[key.clone()].into())
            });
            assert_eq!(
                part.references(path, *at, true),
                whole.references(path, *at, true),
                "{name}: {} of {}",
                key.display(),
                path.display()
            );
            asked += 1;
        }
    }
    eprintln!("{asked} ids asked");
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

/// Every entity of a repository, with its definitions' files.
fn entities(ws: &Workspace) -> Vec<(EntityId, Vec<(PathBuf, u32)>)> {
    let mut out = Vec::new();
    for f in ws.features() {
        for key in f.keys() {
            let defs = ws.defs_of(&f.dir, key).iter();
            let places = defs.map(|d| (d.path.clone(), d.def.range.start.line)).collect();
            out.push(((f.dir.clone(), key.clone()), places));
        }
    }
    out.sort();
    out
}

/// Spec 005 SC-001 and SC-002. One step of "what cites it" holds the citations
/// find-references gives, apart from an entity's citations of itself; and one
/// entity is listed as citing another exactly when that one is listed as cited.
/// Spec 008 SC-005: the same for contracts.
#[test]
fn walk_agrees_with_references_and_with_itself() {
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        let entities = entities(&ws);
        assert!(!entities.is_empty(), "{name}: no entities");
        let (mut incoming, mut outgoing) = (BTreeSet::new(), BTreeSet::new());
        let goes_on = |n: &Node| matches!(n, Node::Entity(_) | Node::Contract(_));
        let pair = |from: &Node, to: &Node| (format!("{from:?}"), format!("{to:?}"));
        for (id, places) in &entities {
            let steps = walk::citing(&ws, id);
            let mut got: Vec<_> = steps
                .iter()
                .flat_map(|s| s.citations.iter().map(|(p, r)| (p.clone(), r.start, r.end)))
                .collect();
            got.sort();
            let own = |p: &Path, line: u32| {
                let at = walk::start(&ws, p, Position::new(line, 0));
                at.first().is_some_and(|i| {
                    i.path == p
                        && i.node == Node::Entity(id.clone())
                        && i.range.start.line <= line
                        && line <= i.range.end.line
                })
            };
            let (path, line) = &places[0];
            let def = ws.defs_of(&id.0, &id.1).iter().find(|d| d.path == *path).unwrap();
            let at = Position::new(*line, def.def.range.start.character);
            let mut want: Vec<_> = ws
                .references(path, at, false)
                .into_iter()
                .filter(|(p, r)| !own(p, r.start.line))
                .map(|(p, r)| (p, r.start, r.end))
                .collect();
            want.sort();
            if got != want {
                got.retain(|x| !want.contains(x));
                panic!(
                    "{name}: what cites {id:?}: wrongly {got:#?}, or fewer than {}",
                    want.len()
                );
            }
            for s in steps {
                if goes_on(&s.item.node) {
                    incoming.insert(pair(&s.item.node, &Node::Entity(id.clone())));
                }
            }
            for d in ws.defs_of(&id.0, &id.1) {
                for s in walk::cited(&ws, d) {
                    outgoing.insert(pair(&Node::Entity(id.clone()), &s.item.node));
                }
            }
        }
        let mut contracts = 0;
        for (path, _) in ws.contract_files() {
            contracts += 1;
            let contract = Node::Contract(path.into());
            let steps = walk::citing_contract(&ws, path);
            let got = steps.iter().flat_map(|s| s.citations.iter().cloned());
            let mut got: Vec<_> = got.map(|(p, r)| (p, r.start, r.end)).collect();
            got.sort();
            let want = ws.contract_references(&[path], false).into_iter();
            let want = want.filter(|(p, _)| p != path).map(|(p, r)| (p, r.start, r.end));
            assert_eq!(got, want.collect::<Vec<_>>(), "{name}: what names {path:?}");
            let from = steps.iter().map(|s| &s.item.node).filter(|n| goes_on(n));
            incoming.extend(from.map(|from| pair(from, &contract)));
            let cited = walk::cited_by_contract(&ws, path);
            outgoing.extend(cited.iter().map(|s| pair(&contract, &s.item.node)));
        }
        let one_way: Vec<_> = incoming.symmetric_difference(&outgoing).take(5).collect();
        assert!(one_way.is_empty(), "{name}: listed in one direction only: {one_way:#?}");
        let (entities, pairs) = (entities.len(), incoming.len());
        eprintln!("{name}: {entities} entities, {contracts} contracts, {pairs} pairs");
    }
}

/// Spec 005 FR-013: a feature's walk holds the certain citations that the
/// walks of its entities and contracts hold, without those inside it, in both
/// directions.
#[test]
fn walk_from_a_feature_agrees_with_its_entities() {
    let mut cited_from_outside = 0;
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        let all = entities(&ws);
        for f in ws.features() {
            let mut want: BTreeSet<(PathBuf, Position)> = BTreeSet::new();
            for id in all.iter().map(|(id, _)| id).filter(|(dir, _)| *dir == f.dir) {
                // A bare id in code can match other features too.
                let certain = |p: &Path, r: &Range| {
                    // An id between the ends of a range is cited where that starts.
                    let mut refs = ws.refs(p).filter(|x| x.range.start == r.start);
                    refs.any(|x| {
                        let found = Workspace::symbols(&ws.resolve(p, x), &x.key);
                        found.iter().all(|(dir, _)| *dir == f.dir)
                    })
                };
                for s in walk::citing(&ws, id) {
                    let outside = s.citations.into_iter().filter(|(p, _)| !p.starts_with(&f.dir));
                    let kept = outside.filter(|(p, r)| certain(p, r));
                    want.extend(kept.map(|(p, r)| (p, r.start)));
                }
            }
            for (path, _) in ws.contract_files().filter(|(_, c)| c.feature.as_ref() == Some(&f.dir)) {
                let certain = walk::citing_contract(&ws, path).into_iter().flat_map(|s| s.citations);
                let certain = certain.filter(|(p, r)| {
                    let written = ws.contract_paths(p).iter().find(|c| c.range == *r).unwrap();
                    !p.starts_with(&f.dir) && ws.contracts(p, written).len() == 1
                });
                want.extend(certain.map(|(p, r)| (p, r.start)));
            }
            let (steps, _) = walk::citing_feature(&ws, &f.dir);
            let places = |steps: &[walk::Step]| -> BTreeSet<(PathBuf, Position)> {
                let all = steps.iter().flat_map(|s| s.citations.iter());
                all.map(|(p, r)| (p.clone(), r.start)).collect()
            };
            assert_eq!(places(&steps), want, "{name}: what cites {}", f.name);
            cited_from_outside += usize::from(!want.is_empty());

            // Each entity that cites into `f` is in the walk of its own
            // feature, in the other direction.
            for s in &steps {
                let Node::Entity((from, _)) = &s.item.node else {
                    continue;
                };
                let back = places(&walk::cited_by_feature(&ws, from).0);
                for (p, r) in &s.citations {
                    assert!(
                        back.contains(&(p.clone(), r.start)),
                        "{name}: {} to {}",
                        s.item.name,
                        f.name
                    );
                }
            }
        }
    }
    eprintln!("{cited_from_outside} features cited from outside");
}

/// Spec 005 SC-004: a citation belongs to the item a reader says it does.
#[test]
fn walk_gold_containing_items() {
    let (mut checked, mut wrong) = (0usize, Vec::new());
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        for entry in include_str!("corpus/walk-gold.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let [repo, path, line, col, want] = entry.split('\t').collect::<Vec<_>>()[..] else {
                panic!("not five columns: {entry}");
            };
            if repo != name {
                continue;
            }
            checked += 1;
            let at = Position::new(line.parse::<u32>().unwrap() - 1, col.parse::<u32>().unwrap() - 1);
            let path = root.join(path);
            assert!(ws.refs(&path).any(|r| r.range.start == at), "no citation at {entry}");
            let item = walk::holder(&ws, &path, Range::new(at, at)).unwrap();
            let got = match &item.node {
                Node::Entity((_, key)) => key.display(),
                _ => format!("#{}", item.selection.start.line + 1),
            };
            // Ids compare by value: `T01704` is the task `T1704`.
            if key_of_id(want).map_or(want.to_string(), |k| k.display()) != got {
                wrong.push(format!("{entry}: got {got}"));
            }
        }
    }
    assert!(wrong.len() * 50 <= checked, "{} of {checked}: {wrong:#?}", wrong.len());
}

/// Spec 006, SC-001 and SC-002: how many of the lines known to depend on an
/// item are listed first. The score was chosen on the first two sets and then
/// judged on the third, which SC-002 asks 35 of (research R11). The numbers for
/// the second and third are what they gave, so that the score gets no worse.
#[test]
fn related_places_are_found() {
    let gold = include_str!("corpus/related-gold.txt");
    let (third, seen) = gold.split_once("# The second set").unwrap();
    let (second, first) = seen.split_once("# The first set").unwrap();
    let mut missed = vec![];
    for (set, name, top20, top50) in [
        (first, "first", 19, 29),
        (second, "second", 45, 57),
        (third, "third", 39, 57),
    ] {
        let mut known: BTreeMap<[&str; 3], Vec<(&str, u32)>> = BTreeMap::new();
        for entry in set.lines().filter(|l| l.contains('\t') && !l.starts_with('#')) {
            let [repo, feature, item, path, line] = entry.split('\t').collect::<Vec<_>>()[..] else {
                panic!("not five columns: {entry}");
            };
            let at = (path, line.parse::<u32>().unwrap() - 1);
            known.entry([repo, feature, item]).or_default().push(at);
        }
        let (mut ranks, mut report) = (vec![], String::new());
        for ([repo, feature, item], lines) in known {
            let root = match repo {
                "ledger-lsp" => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/related-first"),
                _ => match corpus(repo) {
                    Some(root) => root,
                    None => return,
                },
            };
            let ws = index(&root.join("specs"));
            let f = ws.features().find(|f| &*f.name == feature).unwrap();
            let ids = ws.ids(f);
            let d = ids
                .iter()
                .find(|d| ws.local_id(d) == item || d.def.key.display() == item);
            let d = d.unwrap_or_else(|| panic!("no {item} in {feature}"));
            let start = Node::Entity((d.feature.clone(), d.def.key.clone()));
            let (places, _) = related::related(&ws, &start, 50);
            let rank = |(path, line): &(&str, u32)| {
                let at = Range::new(Position::new(*line, 0), Position::new(*line, 0));
                // `None` for a grammar file, which is not searched.
                let holds = walk::containing(&ws, &root.join(path), at)?;
                let same = |i: &walk::Item| i.path == holds.path && i.range == holds.range;
                places.iter().position(|p| same(&p.item)).map(|r| r + 1)
            };
            let found: Vec<Option<usize>> = lines.iter().map(rank).collect();
            report += &format!("\n  {feature} {item}: {found:?}");
            ranks.extend(found);
        }
        let within = |n| ranks.iter().flatten().filter(|r| **r <= n).count();
        let (got20, got50) = (within(20), within(50));
        let line = format!("{name} set, of {}: {got20} in 20, {got50} in 50{report}", ranks.len());
        eprintln!("{line}");
        if got20 < top20 || got50 < top50 {
            missed.push(line);
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// Spec 006, SC-003: no listed place cites the entity it is listed for, and
/// none is the entity's own text. Every 20th entity: all 9,864 take minutes,
/// and passed on 2026-12-27.
#[test]
fn no_related_place_cites_its_start() {
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root.join("specs"));
        let ids: Vec<EntityId> = {
            let defs = ws.features().flat_map(|f| ws.ids(f));
            let ids: BTreeSet<EntityId> = defs.map(|d| (d.feature.clone(), d.def.key.clone())).collect();
            ids.into_iter().step_by(20).collect()
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
                s.spawn(|| {
                    while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let root = &ws.feature_at(&id.0.to_string_lossy()).unwrap().root;
                        let cited = ws.citations(root, &[id.clone()].into());
                        let cited: BTreeSet<_> = cited.iter().map(|c| (&*c.path, c.range.start.line)).collect();
                        for p in related::related(&ws, &Node::Entity(id.clone()), 20).0 {
                            assert_ne!(p.item.node, Node::Entity(id.clone()));
                            let at = (&*p.item.path, p.range.start.line);
                            assert!(!cited.contains(&at), "{id:?} is cited at {at:?}");
                            assert!(!p.reasons.is_empty());
                        }
                    }
                });
            }
        });
        eprintln!("{name}: {} entities", ids.len());
    }
}

/// Spec 008 SC-001: the paths that lead to a contract are the ones that a
/// separate script found, and they lead to the same contracts.
#[test]
fn gold_contract_paths() {
    let gold = include_str!("corpus/contracts-gold.txt").lines();
    let gold: Vec<Vec<&str>> = gold
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
        .collect();
    let mut wrong = Vec::new();
    for name in repos() {
        let Some(root) = corpus(&name) else { continue };
        let ws = index(&root);
        let rel = |p: &Path| p.strip_prefix(&root).unwrap().display().to_string().replace('\\', "/");
        let mut found = Vec::new();
        for p in ws.paths() {
            for c in ws.contract_paths(p) {
                let to: Vec<String> = ws.contracts(p, c).into_iter().map(rel).collect();
                if !to.is_empty() {
                    let line = c.range.start.line + 1;
                    found.push(format!("{name}\t{}\t{line}\t{}\t{}", rel(p), c.path, to.join(" ")));
                }
            }
        }
        let mut wanted: Vec<String> = gold.iter().filter(|g| g[0] == name).map(|g| g.join("\t")).collect();
        assert!(!wanted.is_empty(), "no gold line for {name}");
        for f in found {
            match wanted.iter().position(|w| *w == f) {
                Some(i) => drop(wanted.swap_remove(i)),
                None => wrong.push(format!("+ {f}")),
            }
        }
        wrong.extend(wanted.into_iter().map(|w| format!("- {w}")));
    }
    assert!(
        wrong.is_empty(),
        "{} differ from the gold file:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
