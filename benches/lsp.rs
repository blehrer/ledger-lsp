//! p50/p95 latency per LSP operation, end to end over stdio, on the corpus.
//!
//! `cargo bench --bench lsp -- [--runs N] [--samples N] [--json DIR] [REPO...]`
//!
//! Each run starts a fresh server on one corpus repository, then times
//! definition, references and hover on sampled reference positions,
//! completion one character before each such reference ends, a workspace
//! symbol search for each such reference's text, and
//! diagnostics as didChange → publishDiagnostics for the edited file. Every
//! response is checked against the library's own resolution, so work that
//! did not happen (an empty answer) is counted as an error, not a fast sample.
//!
//! The query subcommands of spec 004 (`def`, `refs`) are timed as separate
//! processes on the same references, process start and indexing included
//! (SC-002); a run that does not exit 0 counts as an error. The edit hook is
//! timed the same way on the same files (SC-008); a run whose diagnostics are
//! not the library's for that feature or file counts as an error.

#[path = "../tests/common/client.rs"]
mod client;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

use client::{Client, uri};
use serde_json::{Value, json};
use speckit_ls::lsp::Position;
use speckit_ls::syntax::{FileRole, Role};
use speckit_ls::walk::{self, Node};
use speckit_ls::workspace::{Resolution, Workspace, completion_context};

struct Opts {
    runs: usize,
    samples: usize,
    json: Option<PathBuf>,
    repos: Vec<String>,
}

fn opts() -> Opts {
    let mut o = Opts {
        runs: 5,
        samples: 200,
        json: None,
        repos: vec![],
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--runs" => o.runs = args.next().unwrap().parse().unwrap(),
            "--samples" => o.samples = args.next().unwrap().parse().unwrap(),
            "--json" => o.json = Some(args.next().unwrap().into()),
            "--bench" => {}
            _ => o.repos.push(a),
        }
    }
    o
}

/// Deterministic sampler so every run times the same positions.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    pct(&v, 0.5)
}

#[derive(Default)]
struct Op {
    /// Per run: (p50, p95) in ms.
    runs: Vec<(f64, f64)>,
    samples: usize,
    errors: usize,
}

fn timed(c: &mut Client, f: impl FnOnce(&mut Client) -> Value) -> (f64, Value) {
    let t = Instant::now();
    let v = f(c);
    (t.elapsed().as_secs_f64() * 1e3, v)
}

fn bench_repo(name: &str, root: &Path, o: &Opts) -> (BTreeMap<&'static str, Op>, Vec<f64>, usize) {
    let mut ws = Workspace::new();
    speckit_ls::server::scan(&mut ws, root);
    // Resolving references, as (path, line, col, expected definition count,
    // completion column). Completion is timed one character before the
    // reference ends, where spec 002's contract says it answers: not on a
    // bare entity name, "User Story 1", or an id after "/" or inside a range.
    let mut targets = Vec::new();
    for p in ws.paths() {
        let role = ws.loc(p).unwrap().role;
        // The operations from code get rows of their own (spec 003, T058).
        if matches!(role, FileRole::Code(_)) {
            continue;
        }
        let lines: Vec<&str> = speckit_ls::text::lines(ws.text(p).unwrap()).collect();
        for r in ws.refs(p) {
            if let Resolution::Resolved(d) = ws.resolve(p, r) {
                let (line, at) = (r.range.start.line, r.range.end.character - 1);
                let complete = completion_context(line, lines[line as usize], at, role).map(|_| at);
                // The query an agent would run for this reference: its text
                // and the feature it is resolved in.
                let text = lines[line as usize];
                let (a, b) = (
                    speckit_ls::text::byte_of_col(text, r.range.start.character),
                    speckit_ls::text::byte_of_col(text, r.range.end.character),
                );
                let feature = ws.loc(p).unwrap().feature.as_ref().map(|f| f.to_path_buf());
                let query = (r.role != Role::Parent && (r.namespace.is_some() || feature.is_some()))
                    .then(|| (text[a..b].to_string(), feature));
                targets.push((
                    p.to_path_buf(),
                    r.range.start.line,
                    r.range.start.character,
                    d.len(),
                    complete,
                    query,
                ));
            }
        }
    }
    targets.sort();
    assert!(!targets.is_empty(), "{name}: nothing resolves");
    let files = ws.file_count();
    // What the hook must report for an edited file: the diagnostics of its
    // feature, or of the file alone when it is directly under `specs/`.
    let scope = |p: &Path| {
        let feature = ws.loc(p).unwrap().feature.as_ref();
        feature.map_or_else(|| p.to_path_buf(), |f| f.to_path_buf())
    };
    let mut broken: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for p in ws.paths() {
        *broken.entry(scope(p)).or_default() += ws.diagnostics(p).len();
    }

    // Every path that leads to one contract, and that contract (spec 008).
    let mut contracts: Vec<(PathBuf, Position, PathBuf)> = Vec::new();
    for p in ws.paths() {
        for c in ws.contract_paths(p) {
            if let [to] = ws.contracts(p, c)[..] {
                contracts.push((p.to_path_buf(), c.range.start, to.to_path_buf()));
            }
        }
    }
    contracts.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));

    let mut ops: BTreeMap<&'static str, Op> = BTreeMap::new();
    let mut index_ms = Vec::new();
    for run in 0..o.runs {
        let t = Instant::now();
        let (mut c, _) = Client::start_with(root, json!({ "copyPrompt": true }));
        c.wait_indexed();
        index_ms.push(t.elapsed().as_secs_f64() * 1e3);
        c.settle(std::time::Duration::from_millis(300));
        let mut rng = Lcg(42);
        let picks: Vec<_> = (0..o.samples)
            .map(|_| targets[rng.next(targets.len())].clone())
            .collect();
        let mut lat: BTreeMap<&'static str, Vec<f64>> = BTreeMap::new();
        for (p, line, ch, ndefs, complete, query) in &picks {
            let (ms, v) = timed(&mut c, |c| c.definition(p, *line, *ch));
            let ok = v.as_array().is_some_and(|a| a.len() == *ndefs);
            ops.entry("definition").or_default().errors += usize::from(!ok);
            lat.entry("definition").or_default().push(ms);

            let (ms, v) = timed(&mut c, |c| c.hover(p, *line, *ch));
            ops.entry("hover").or_default().errors +=
                usize::from(v["contents"]["value"].as_str().is_none_or(str::is_empty));
            lat.entry("hover").or_default().push(ms);

            let (ms, v) = timed(&mut c, |c| c.references(p, *line, *ch, true));
            // With declarations, at least the definition and this reference.
            ops.entry("references").or_default().errors += usize::from(v.as_array().is_none_or(|a| a.len() < 2));
            lat.entry("references").or_default().push(ms);

            // One step of the walk in each direction from what is cited, and
            // the start that a person's first step also waits for.
            let at = Position::new(*line, *ch);
            let starts = walk::start(&ws, p, at);
            let (ms, v) = timed(&mut c, |c| {
                c.request("textDocument/prepareCallHierarchy", Client::at(p, *line, *ch))
            });
            ops.entry("walk start").or_default().errors +=
                usize::from(v.as_array().is_none_or(|a| a.len() != starts.len()));
            lat.entry("walk start").or_default().push(ms);
            let Node::Entity(id) = &starts[0].node else {
                unreachable!()
            };
            // The code action where the entity is defined, and picking it.
            let (def, at) = (&starts[0].path, starts[0].selection.start);
            let params = json!({
                "textDocument": { "uri": uri(def) }, "range": { "start": at, "end": at },
                "context": { "diagnostics": [], "triggerKind": 1 },
            });
            let (ms, actions) = timed(&mut c, |c| c.request("textDocument/codeAction", params));
            ops.entry("code action").or_default().errors +=
                usize::from(actions.as_array().is_none_or(|a| a.len() != 1));
            lat.entry("code action").or_default().push(ms);
            let command = actions[0]["command"].clone();
            let (ms, text) = timed(&mut c, |c| c.request("workspace/executeCommand", command));
            ops.entry("copy prompt").or_default().errors += usize::from(!text.is_string());
            lat.entry("copy prompt").or_default().push(ms);

            let from = walk::definition(&ws, id, &starts[0].path, starts[0].selection.start.line).unwrap();
            for (method, op, want) in [
                ("incomingCalls", "walk incoming", walk::citing(&ws, id).len()),
                ("outgoingCalls", "walk outgoing", walk::cited(&ws, from).len()),
            ] {
                let params = json!({ "item": v[0] });
                let (ms, v) = timed(&mut c, |c| c.request(&format!("callHierarchy/{method}"), params));
                ops.entry(op).or_default().errors += usize::from(v.as_array().is_none_or(|a| a.len() != want));
                lat.entry(op).or_default().push(ms);
            }

            if let Some(at) = complete {
                let (ms, v) = timed(&mut c, |c| {
                    c.request("textDocument/completion", Client::at(p, *line, *at))
                });
                ops.entry("completion").or_default().errors +=
                    usize::from(v["items"].as_array().is_none_or(|a| a.is_empty()));
                lat.entry("completion").or_default().push(ms);
            }
            // By name, as an agent holding only the reference's text asks.
            if let Some((written, _)) = query {
                let (ms, v) = timed(&mut c, |c| c.request("workspace/symbol", json!({ "query": written })));
                ops.entry("symbol").or_default().errors += usize::from(v.as_array().is_none_or(|a| a.is_empty()));
                lat.entry("symbol").or_default().push(ms);
            }
        }
        // The same step from the whole feature of each reference.
        for (_, _, _, _, _, query) in &picks {
            let Some((_, Some(feature))) = query else { continue };
            let f = ws.features().find(|f| *f.dir == **feature).unwrap();
            let Some(path) = ws.spec_md(f) else { continue };
            if ws.loc(&path).unwrap().role != FileRole::Spec {
                continue;
            }
            let title = std::fs::read_to_string(&path).unwrap();
            let Some(line) = title.lines().position(|l| l.starts_with("# ")) else {
                continue;
            };
            let start = c.request("textDocument/prepareCallHierarchy", Client::at(&path, line as u32, 0));
            for (method, op, want) in [
                (
                    "incomingCalls",
                    "walk feature incoming",
                    walk::citing_feature(&ws, &f.dir).0,
                ),
                (
                    "outgoingCalls",
                    "walk feature outgoing",
                    walk::cited_by_feature(&ws, &f.dir).0,
                ),
            ] {
                let params = json!({ "item": start[0] });
                let (ms, v) = timed(&mut c, |c| c.request(&format!("callHierarchy/{method}"), params));
                ops.entry(op).or_default().errors += usize::from(v.as_array().is_none_or(|a| a.len() != want.len()));
                lat.entry(op).or_default().push(ms);
            }
        }

        for _ in 0..o.samples.min(contracts.len() * 10) {
            let (p, at, _) = &contracts[rng.next(contracts.len())];
            let (ms, v) = timed(&mut c, |c| c.references(p, at.line, at.character, true));
            // With declarations, at least the contract and this path.
            let few = v.as_array().is_none_or(|a| a.len() < 2);
            ops.entry("references contract").or_default().errors += usize::from(few);
            lat.entry("references contract").or_default().push(ms);
        }

        // Diagnostics: edit a document so its diagnostics change, and time
        // until the server publishes them.
        // Only files inside a feature report an undefined local id.
        let mut docs: Vec<&PathBuf> = picks
            .iter()
            .map(|t| &t.0)
            .filter(|p| ws.loc(p).is_some_and(|l| l.feature.is_some()))
            .collect();
        docs.sort();
        docs.dedup();
        for (i, p) in docs.iter().take(o.samples.min(50)).enumerate() {
            let text = std::fs::read_to_string(p).unwrap();
            c.open(p);
            c.wait_diagnostics_or_settle(&uri(p));
            let edited = format!("{text}\nFR-{:04} is cited but never defined.\n", 9000 + i);
            let t = Instant::now();
            c.change(p, 2, &edited);
            let d = c.wait_diagnostics(&uri(p));
            lat.entry("diagnostics")
                .or_default()
                .push(t.elapsed().as_secs_f64() * 1e3);
            ops.entry("diagnostics").or_default().errors += usize::from(!d.iter().any(|d| {
                d["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains(&format!("FR-{}", 9000 + i))
            }));
            c.change(p, 3, &text);
            c.wait_diagnostics(&uri(p));
            c.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(p) } }));
        }
        c.shutdown();
        // Queries as processes: fewer samples, each one indexes the repository.
        for (_, _, _, _, _, query) in picks.iter().take(o.samples.min(30)) {
            let Some((written, feature)) = query else { continue };
            for (cmd, op, more) in [
                ("def", "query def", &[][..]),
                ("refs", "query refs", &[]),
                ("walk", "query walk", &[]),
                ("walk", "query walk 3 steps", &["--steps", "3"]),
                ("related", "query related", &[]),
                ("related", "query related feature", &[]),
            ] {
                let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"));
                command.current_dir(root).arg(cmd).args(more);
                match feature {
                    Some(f) if op == "query related feature" => command.arg(f),
                    None if op == "query related feature" => continue,
                    Some(f) => command.arg(written).arg("--in").arg(f),
                    None => command.arg(written),
                };
                let t = Instant::now();
                let out = command.output().expect("run speckit-ls");
                lat.entry(op).or_default().push(t.elapsed().as_secs_f64() * 1e3);
                // A walk from what nothing cites from outside itself finds
                // nothing, and some items share nothing with others.
                let ok = out.status.success() || (["walk", "related"].contains(&cmd) && out.status.code() == Some(1));
                ops.entry(op).or_default().errors += usize::from(!ok);
            }
        }
        for _ in 0..o.samples.min(30) {
            let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"));
            command.current_dir(root).args(["related", "--expired"]);
            let t = Instant::now();
            let out = command.output().expect("run speckit-ls");
            lat.entry("query expired")
                .or_default()
                .push(t.elapsed().as_secs_f64() * 1e3);
            let ok = matches!(out.status.code(), Some(0 | 1));
            ops.entry("query expired").or_default().errors += usize::from(!ok);
        }
        for _ in 0..o.samples.min(30).min(contracts.len() * 10) {
            let (_, _, contract) = &contracts[rng.next(contracts.len())];
            // A command answers for the `specs/` of its working directory.
            if !contract.starts_with(root.join("specs")) {
                continue;
            }
            let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"));
            command.current_dir(root).arg("refs").arg(contract);
            let t = Instant::now();
            let out = command.output().expect("run speckit-ls");
            lat.entry("query refs contract")
                .or_default()
                .push(t.elapsed().as_secs_f64() * 1e3);
            ops.entry("query refs contract").or_default().errors += usize::from(!out.status.success());
        }
        // The edit hook as a process, on the files of the same references.
        for (p, ..) in picks.iter().take(o.samples.min(30)) {
            let event = json!({ "tool_input": { "file_path": p } }).to_string();
            let t = Instant::now();
            let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_speckit-ls"))
                .arg("hook")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .expect("run speckit-ls hook");
            child.stdin.take().unwrap().write_all(event.as_bytes()).unwrap();
            let out = child.wait_with_output().unwrap();
            lat.entry("hook").or_default().push(t.elapsed().as_secs_f64() * 1e3);
            // One heading line, then one line per diagnostic; nothing if clean.
            let shown = serde_json::from_slice::<Value>(&out.stdout).map_or(0, |v| {
                let context = v["hookSpecificOutput"]["additionalContext"].as_str();
                context.map_or(0, |c| c.lines().count() - 1)
            });
            ops.entry("hook").or_default().errors += usize::from(!out.status.success() || shown != broken[&scope(p)]);
        }
        for (op, mut v) in lat {
            v.sort_by(f64::total_cmp);
            let e = ops.entry(op).or_default();
            e.samples += v.len();
            e.runs.push((pct(&v, 0.5), pct(&v, 0.95)));
        }
        eprintln!("{name}: run {} of {} done", run + 1, o.runs);
    }
    (ops, index_ms, files)
}

fn main() {
    let o = opts();
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join(".corpus");
    let repos: Vec<String> = if o.repos.is_empty() {
        let mut v: Vec<_> = std::fs::read_dir(&corpus)
            .expect(".corpus missing: run mise run fetch:corpus")
            .flatten()
            .filter(|e| e.path().join("specs").is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    } else {
        o.repos.clone()
    };
    println!("| repo | files | operation | p50 ms | p95 ms | p95 range ms | samples | errors |");
    println!("| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |");
    let mut out = serde_json::Map::new();
    for name in &repos {
        let root = corpus.join(name);
        let (ops, index_ms, files) = bench_repo(name, &root, &o);
        let mut j = serde_json::Map::new();
        let idx = median(index_ms.clone());
        println!(
            "| {name} | {files} | initial index | {idx:.1} | | | {} runs | |",
            index_ms.len()
        );
        j.insert("files".into(), json!(files));
        j.insert("index_ms_median".into(), json!(idx));
        for (op, s) in &ops {
            let p50 = median(s.runs.iter().map(|r| r.0).collect());
            let p95 = median(s.runs.iter().map(|r| r.1).collect());
            let lo = s.runs.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
            let hi = s.runs.iter().map(|r| r.1).fold(0.0, f64::max);
            println!(
                "| {name} | {files} | {op} | {p50:.2} | {p95:.2} | {lo:.2}–{hi:.2} | {} | {} |",
                s.samples, s.errors
            );
            j.insert(
                op.to_string(),
                json!({ "p50_ms": p50, "p95_ms": p95, "p95_min_ms": lo, "p95_max_ms": hi, "samples": s.samples, "errors": s.errors, "runs": s.runs.len() }),
            );
        }
        out.insert(name.clone(), Value::Object(j));
    }
    if let Some(dir) = &o.json {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(
            dir.join("bench.json"),
            serde_json::to_string_pretty(&Value::Object(out)).unwrap(),
        )
        .unwrap();
    }
}
