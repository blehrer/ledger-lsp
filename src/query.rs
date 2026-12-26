//! `ledger-lsp def|refs|hover|complete|ids|hook`: the server's lookups as
//! one-shot commands for agents (specs/004-agent-queries/contracts/cli.md).
//!
//! A query puts its argument in an unsaved document of the feature it is
//! resolved in and asks the same `Workspace` methods the server asks, so the
//! answers are the server's (research R2).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::lsp::{Position, Range};
use serde_json::{Value, json};

use crate::syntax::{self, FileRole, Key, Kind};
use crate::text;
use crate::workspace::{Feature, Resolution, Workspace};

/// Name of the unsaved query document; never written to disk.
const QUERY_DOC: &str = ".query.md";

/// Exit statuses (contracts/cli.md, Exit status).
const FOUND: u8 = 0;
const NOTHING: u8 = 1;
const USAGE: u8 = 2;
const AMBIGUOUS: u8 = 3;

/// Runs a query subcommand; `cmd` is `def`, `refs`, `hover`, `complete`,
/// `ids` or `hook`.
pub fn run(cmd: &str, args: &[String]) -> ExitCode {
    if cmd == "hook" {
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        if let Some(out) = hook(&input) {
            println!("{out}");
        }
        return ExitCode::SUCCESS;
    }
    match query(cmd, args) {
        Ok((answer, json)) => {
            if json {
                println!("{}", answer.json());
            } else {
                answer.print();
            }
            ExitCode::from(answer.status.code())
        }
        Err(msg) => {
            eprintln!("ledger-lsp {cmd}: {msg}");
            ExitCode::from(USAGE)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Found,
    Nothing,
    Ambiguous,
}

impl Status {
    fn code(self) -> u8 {
        match self {
            Status::Found => FOUND,
            Status::Nothing => NOTHING,
            Status::Ambiguous => AMBIGUOUS,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Status::Found => "found",
            Status::Nothing => "nothing",
            Status::Ambiguous => "ambiguous",
        }
    }
}

/// One answer line (data-model.md, Answer item).
#[derive(Default)]
pub struct Item {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub text: String,
    pub id: Option<String>,
    pub kind: Option<String>,
    pub feature: Option<String>,
    pub label: Option<String>,
}

/// What a query returns (data-model.md, Answer).
pub struct Answer {
    pub cmd: String,
    pub status: Status,
    pub items: Vec<Item>,
    pub hover: Option<String>,
    pub note: Option<String>,
}

impl Answer {
    fn print(&self) {
        if let Some(h) = &self.hover {
            println!("{h}");
        }
        for i in &self.items {
            let loc = format!("{}:{}:{}: {}", i.path, i.line, i.column, i.text);
            match self.cmd.as_str() {
                "complete" => println!(
                    "{}\t{}\t{}",
                    i.label.as_deref().unwrap_or(""),
                    i.feature.as_deref().unwrap_or(""),
                    i.text
                ),
                "ids" => println!(
                    "{}\t{}\t{loc}",
                    i.id.as_deref().unwrap_or(""),
                    i.kind.as_deref().unwrap_or("")
                ),
                _ => println!("{loc}"),
            }
        }
        if let Some(n) = &self.note {
            println!("{n}");
        }
    }

    pub fn json(&self) -> Value {
        let items: Vec<Value> = self
            .items
            .iter()
            .map(|i| {
                let mut v = json!({ "text": i.text });
                if self.cmd != "complete" {
                    v["path"] = json!(i.path);
                    v["line"] = json!(i.line);
                    v["column"] = json!(i.column);
                }
                for (k, f) in [
                    ("id", &i.id),
                    ("kind", &i.kind),
                    ("feature", &i.feature),
                    ("label", &i.label),
                ] {
                    if let Some(f) = f {
                        v[k] = json!(f);
                    }
                }
                v
            })
            .collect();
        let mut v = json!({ "status": self.status.name(), "items": items });
        if let Some(h) = &self.hover {
            v["hover"] = json!(h);
        }
        if let Some(n) = &self.note {
            v["note"] = json!(n);
        }
        v
    }
}

/// The parsed command line (data-model.md, Query).
struct Args {
    arg: String,
    feature: Option<String>,
    json: bool,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut positional = Vec::new();
    let mut feature = None;
    let mut json = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--in" => feature = Some(it.next().ok_or("--in needs a feature")?.clone()),
            _ if a.starts_with("--in=") => feature = Some(a["--in=".len()..].to_string()),
            _ if a.starts_with("--") => return Err(format!("unknown flag {a}")),
            _ => positional.push(a.clone()),
        }
    }
    match positional.as_slice() {
        [arg] => Ok(Args {
            arg: arg.clone(),
            feature,
            json,
        }),
        [] => Err("missing argument".into()),
        _ => Err("too many arguments".into()),
    }
}

/// The `specs/` directory and the feature directory a path lies in, if it is
/// inside a feature (the path itself may be the feature directory). For a
/// file directly under `specs/`, the second path is the file itself.
pub fn feature_of(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut below: Option<&Path> = None;
    for dir in path.ancestors() {
        if dir.file_name().is_some_and(|n| n == "specs") {
            return below.map(|b| (dir.to_path_buf(), b.to_path_buf()));
        }
        below = Some(dir);
    }
    None
}

/// The nearest ancestor of `dir` holding a `specs/` directory (research R4).
fn find_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|d| d.join("specs").is_dir())
        .map(Path::to_path_buf)
}

/// Indexes a `specs/` directory, where everything a query can name is defined.
fn index(specs: &Path) -> Workspace {
    let mut ws = Workspace::new();
    crate::server::scan(&mut ws, specs);
    ws
}

/// Finds the feature `name` names: a namespace as a reference writes it, or
/// a path inside a feature.
fn find_feature<'a>(ws: &'a Workspace, specs: &Path, cwd: &Path, name: &str) -> Result<&'a Feature, String> {
    let found = ws.features_named(specs, name);
    match found.as_slice() {
        [f] => return Ok(f),
        [] => {}
        many => {
            return Err(format!(
                "{name} matches {}; use the full directory name",
                many.iter().map(|f| &*f.name).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    let p = cwd.join(name).canonicalize().ok();
    let dir = p.as_deref().and_then(feature_of).filter(|(s, _)| s.as_path() == specs);
    dir.and_then(|(_, d)| ws.features().find(|f| *f.dir == *d))
        .ok_or_else(|| format!("no feature {name} in {}", specs.display()))
}

/// A relative path with `/` between its parts on every platform, as the
/// contract prints it.
fn slashed(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Relative path and 1-based line and column of a location, with the text
/// of its line from that column.
fn item(ws: &Workspace, base: &Path, path: &Path, range: Range) -> Item {
    let line = ws
        .text(path)
        .and_then(|t| text::lines(t).nth(range.start.line as usize))
        .unwrap_or("");
    Item {
        path: slashed(path.strip_prefix(base).unwrap_or(path)),
        line: range.start.line + 1,
        column: range.start.character + 1,
        text: line.trim().to_string(),
        ..Default::default()
    }
}

fn query(cmd: &str, args: &[String]) -> Result<(Answer, bool), String> {
    let a = parse_args(args)?;
    let cwd = std::env::current_dir()
        .and_then(|d| d.canonicalize())
        .map_err(|e| e.to_string())?;
    let root = find_root(&cwd).ok_or("no specs/ directory above the working directory")?;
    let specs = root.join("specs");
    let mut ws = if cmd == "refs" {
        // A bare word is an entity name, which code cites as `001:Album`.
        let parsed = syntax::parse(&a.arg, FileRole::Other).refs;
        let key = parsed.first().map(|r| r.key.clone());
        let key = key.unwrap_or_else(|| Key::new(Kind::Entity, a.arg.as_str()));
        crate::server::scan_for(&root, &specs, &key)
    } else {
        index(&specs)
    };
    let mut answer = Answer {
        cmd: cmd.to_string(),
        status: Status::Found,
        items: vec![],
        hover: None,
        note: None,
    };

    if cmd == "ids" {
        let f = match find_feature(&ws, &specs, &cwd, &a.arg) {
            Ok(f) => f,
            Err(msg) => {
                answer.status = if msg.contains("matches") {
                    Status::Ambiguous
                } else {
                    Status::Nothing
                };
                answer.note = Some(msg);
                return Ok((answer, a.json));
            }
        };
        for d in ws.ids(f) {
            let mut i = item(&ws, &root, &d.path, d.def.range);
            i.id = Some(d.def.key.display());
            i.kind = Some(format!("{:?}", d.def.key.kind));
            answer.items.push(i);
        }
        if answer.items.is_empty() {
            answer.status = Status::Nothing;
        }
        return Ok((answer, a.json));
    }

    // The feature to resolve in: --in, else the working directory's.
    let feature_dir: Option<PathBuf> = match &a.feature {
        Some(name) => Some(find_feature(&ws, &specs, &cwd, name)?.dir.to_path_buf()),
        None => feature_of(&cwd).filter(|(s, _)| *s == specs).map(|(_, d)| d),
    };
    Ok((ask(&mut ws, &root, feature_dir.as_deref(), cmd, &a.arg)?, a.json))
}

/// Answers `def`, `refs`, `hover` or `complete` for `arg` in `feature_dir`
/// (or at the top of `root/specs/`), as the server answers for an unsaved
/// document there holding `arg` (research R2). The document is gone from
/// `ws` afterwards.
pub fn ask(
    ws: &mut Workspace,
    root: &Path,
    feature_dir: Option<&Path>,
    cmd: &str,
    arg: &str,
) -> Result<Answer, String> {
    let specs = root.join("specs");
    let doc = feature_dir.unwrap_or(&specs).join(QUERY_DOC);
    let answer = answer(ws, root, &doc, feature_dir.is_some(), cmd, arg);
    ws.remove(&doc);
    answer
}

fn answer(
    ws: &mut Workspace,
    root: &Path,
    doc: &Path,
    in_feature: bool,
    cmd: &str,
    arg: &str,
) -> Result<Answer, String> {
    let specs = root.join("specs");
    let mut answer = Answer {
        cmd: cmd.to_string(),
        status: Status::Found,
        items: vec![],
        hover: None,
        note: None,
    };
    if arg.contains(['\n', '\r']) {
        return Err("the argument must be one line".into());
    }
    ws.update(doc, arg);
    let end = text::utf16_col(arg, arg.len());

    if cmd == "complete" {
        let items = ws.completion(doc, Position::new(0, end), true);
        let whole = crate::workspace::completion_context(0, arg, end, crate::syntax::FileRole::Other)
            .is_some_and(|cx| cx.token == arg);
        if !whole {
            return Err(format!("{} is not a reference prefix", arg));
        }
        let mut items = items;
        items.sort_by(|x, y| x.sort_text.cmp(&y.sort_text));
        for c in items {
            answer.items.push(Item {
                text: c.detail.unwrap_or_default(),
                feature: c.label_details.and_then(|l| l.description),
                label: Some(c.label),
                ..Default::default()
            });
        }
        if answer.items.is_empty() {
            answer.status = Status::Nothing;
        }
        return Ok(answer);
    }

    // The argument must be one whole reference.
    let r = match ws.refs(doc).collect::<Vec<_>>().as_slice() {
        [r] if r.range.start.character == 0 && r.range.end.character == end => (*r).clone(),
        _ => {
            return Err(format!(
                "{} is not a reference{}",
                arg,
                if !in_feature {
                    " (a bare entity name needs --in)"
                } else {
                    ""
                }
            ));
        }
    };
    // The cursor sits on the id, after any namespace.
    let pos = Position::new(0, end.saturating_sub(1));

    if r.namespace.is_none() && !in_feature {
        let mut defining: Vec<&str> = ws
            .features()
            .filter(|f| *f.root == *specs && f.keys().any(|k| *k == r.key))
            .map(|f| &*f.name)
            .collect();
        defining.sort();
        answer.status = Status::Nothing;
        answer.note = Some(if defining.is_empty() {
            format!("{} needs a feature (--in); no feature defines it", arg)
        } else {
            format!("{} needs a feature (--in); defined in {}", arg, defining.join(", "))
        });
        return Ok(answer);
    }

    answer.status = match ws.resolve(doc, &r) {
        Resolution::Resolved(_) => Status::Found,
        Resolution::AmbiguousDefinition(_) | Resolution::AmbiguousNamespace(_) => Status::Ambiguous,
        _ => Status::Nothing,
    };
    let hover = ws.hover(doc, pos).map(|(h, _)| h);
    let locations = match cmd {
        "def" => ws.definition(doc, pos),
        "refs" => ws.references(doc, pos, true),
        "hover" => vec![],
        _ => return Err(format!("unknown command {cmd}")),
    };
    answer.items = locations
        .into_iter()
        .filter(|(p, _)| p != doc)
        .map(|(p, range)| item(ws, root, &p, range))
        .collect();
    if cmd == "hover" {
        answer.hover = hover;
    } else if answer.status != Status::Found {
        answer.note = hover;
    }
    if answer.status == Status::Found && cmd != "hover" && answer.items.is_empty() {
        answer.status = Status::Nothing;
    }
    Ok(answer)
}

/// The edit hook (contracts/cli.md, The edit hook): the strict check's
/// diagnostics for the edited file's feature, or for the file alone when it
/// sits directly under `specs/`, as `PostToolUse` output, or nothing.
pub fn hook(input: &str) -> Option<String> {
    let event: Value = serde_json::from_str(input).ok()?;
    let file = Path::new(event["tool_input"]["file_path"].as_str()?);
    let file = if file.is_relative() {
        Path::new(event["cwd"].as_str()?).join(file)
    } else {
        file.to_path_buf()
    };
    // The entry of `specs/` that was edited: a feature directory, or a file
    // such as `specs/README.md`.
    let (specs, entry) = feature_of(&file)?;
    let name = entry.file_name()?.to_str()?;
    let (lines, _) = crate::check::report(std::slice::from_ref(&specs));
    // `check` prints paths with the platform's separator; the hook, like the
    // queries, prints `/`.
    let lines: Vec<String> = lines
        .iter()
        .filter_map(|l| {
            let (path, rest) = l.split_once(':')?;
            let path = slashed(Path::new(path));
            let below = path.strip_prefix(name)?;
            (below.is_empty() || below.starts_with('/')).then(|| format!("specs/{path}:{rest}"))
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    let context = format!(
        "ledger-lsp check --strict: {} in specs/{name}\n{}",
        if lines.len() == 1 {
            "1 diagnostic".to_string()
        } else {
            format!("{} diagnostics", lines.len())
        },
        lines.join("\n")
    );
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": context } }).to_string())
}
