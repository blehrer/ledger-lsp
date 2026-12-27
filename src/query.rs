//! `ledger-lsp def|refs|hover|complete|ids|walk|related|hook`: the server's lookups as
//! one-shot commands for agents (specs/004-agent-queries/contracts/cli.md).
//!
//! A query puts its argument in an unsaved document of the feature it is
//! resolved in and asks the same `Workspace` methods the server asks, so the
//! answers are the server's (research R2).

use std::collections::HashSet;
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::lsp::{Position, Range};
use serde_json::{Value, json};

use crate::prompt;
use crate::related::{self, Place, Reason};
use crate::syntax::{self, ContractPath, FileRole, Key, Kind, Place as Written, Ref};
use crate::text;
use crate::walk::{self, Node, Reached};
use crate::workspace::{EntityId, Feature, Resolution, Workspace, normalized, real_path, real_specs};

/// Name of the unsaved query document; never written to disk.
const QUERY_DOC: &str = ".query.md";

/// Exit statuses (contracts/cli.md, Exit status).
const FOUND: u8 = 0;
const NOTHING: u8 = 1;
const USAGE: u8 = 2;
const AMBIGUOUS: u8 = 3;

/// How many items `walk` lists unless `--limit` says otherwise.
const WALK_LIMIT: usize = 100;
/// The same for `related`, whose list is ranked.
pub(crate) const RELATED_LIMIT: usize = 20;

/// Runs a query subcommand; `cmd` is `def`, `refs`, `hover`, `complete`,
/// `ids`, `walk`, `related` or `hook`.
pub fn run(cmd: &str, args: &[String]) -> ExitCode {
    if cmd == "hook" {
        let mut input = String::new();
        let _ = std::io::stdin().read_to_string(&mut input);
        if let Some(out) = hook(&input) {
            println!("{out}");
        }
        return ExitCode::SUCCESS;
    }
    /// Prints an answer and passes on its status.
    macro_rules! print {
        ($answer:expr) => {
            $answer.map(|(answer, json)| {
                if json {
                    println!("{}", answer.json());
                } else {
                    answer.print();
                }
                answer.status
            })
        };
    }
    let answered = match cmd {
        "walk" => print!(walk(args)),
        "related" if args.iter().any(|a| a == "--expired") => print!(expired(args)),
        "related" => print!(related(args)),
        _ => print!(query(cmd, args)),
    };
    match answered {
        Ok(status) => ExitCode::from(status.code()),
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
    /// `walk` and `related` only.
    limit: Option<usize>,
    /// `related` only.
    prompt: bool,
    walk: WalkArgs,
}

/// The flags that only `walk` has.
struct WalkArgs {
    cites: bool,
    steps: usize,
}

fn parse_args(cmd: &str, args: &[String]) -> Result<Args, String> {
    let mut positional = Vec::new();
    let mut feature = None;
    let mut json = false;
    let mut limit = None;
    let mut prompt = false;
    let mut expired = false;
    let mut walk = WalkArgs { cites: false, steps: 1 };
    let limits = matches!(cmd, "walk" | "related");
    let count = |flag: &str, n: Option<&str>| match n.and_then(|n| n.parse().ok()) {
        Some(n) if n > 0 => Ok(n),
        _ => Err(format!("{flag} needs a whole number from 1")),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--in" => feature = Some(it.next().ok_or("--in needs a feature")?.clone()),
            _ if a.starts_with("--in=") => feature = Some(a["--in=".len()..].to_string()),
            "--prompt" if cmd == "related" => prompt = true,
            "--expired" if cmd == "related" => expired = true,
            "--cites" if cmd == "walk" => walk.cites = true,
            "--steps" if cmd == "walk" => walk.steps = count(a, it.next().map(String::as_str))?,
            "--limit" if limits => limit = Some(count(a, it.next().map(String::as_str))?),
            _ if cmd == "walk" && a.starts_with("--steps=") => walk.steps = count("--steps", a.get(8..))?,
            _ if limits && a.starts_with("--limit=") => limit = Some(count("--limit", a.get(8..))?),
            _ if a.starts_with("--") => return Err(format!("unknown flag {a}")),
            _ => positional.push(a.clone()),
        }
    }
    if prompt && json {
        return Err("--prompt has no --json form".into());
    }
    if expired && (prompt || !positional.is_empty()) {
        return Err("--expired asks about every feature, or the one of --in; it takes no REF and no --prompt".into());
    }
    if expired {
        positional.push(String::new());
    }
    match positional.as_slice() {
        [arg] => Ok(Args {
            arg: arg.clone(),
            feature,
            json,
            limit,
            prompt,
            walk,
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

/// Indexes `specs`, the `specs/` directory of `root` by its real place, where
/// everything a query can name is defined.
fn index(root: &Path, specs: &Path) -> Workspace {
    let mut ws = Workspace::new();
    crate::server::scan(&mut ws, specs);
    add_contracts(&mut ws, root, specs);
    ws
}

/// Adds the contracts beside a link named `specs`, which its real place does
/// not lead to.
fn add_contracts(ws: &mut Workspace, root: &Path, specs: &Path) {
    if !specs.starts_with(root) {
        crate::server::scan_contracts(ws, root);
    }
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

/// `path` as an answer shows it: from the project root, also when its
/// `specs/` is a link to another repository's.
fn shown(base: &Path, path: &Path) -> String {
    if let Ok(below) = path.strip_prefix(base) {
        return slashed(below);
    }
    let specs = base.join("specs");
    match path.strip_prefix(real_specs(&specs)) {
        Ok(below) => slashed(&Path::new("specs").join(below)),
        Err(_) => slashed(path),
    }
}

/// Relative path and 1-based line and column of a location, with the text
/// of its line from that column.
pub(crate) fn item(ws: &Workspace, base: &Path, path: &Path, range: Range) -> Item {
    let line = ws
        .text(path)
        .and_then(|t| text::lines(t).nth(range.start.line as usize))
        .unwrap_or("");
    Item {
        path: shown(base, path),
        line: range.start.line + 1,
        column: range.start.character + 1,
        text: line.trim().to_string(),
        ..Default::default()
    }
}

/// The working directory, and the project root above it.
fn place() -> Result<(PathBuf, PathBuf), String> {
    let cwd = std::env::current_dir()
        .and_then(|d| d.canonicalize())
        .map_err(|e| e.to_string())?;
    let root = find_root(&cwd).ok_or("no specs/ directory above the working directory")?;
    Ok((cwd, root))
}

/// The feature to resolve in: `--in`, else the working directory's.
fn home(ws: &Workspace, specs: &Path, cwd: &Path, named: Option<&String>) -> Result<Option<PathBuf>, String> {
    Ok(match named {
        Some(name) => Some(find_feature(ws, specs, cwd, name)?.dir.to_path_buf()),
        None => feature_of(cwd).filter(|(s, _)| s == specs).map(|(_, d)| d),
    })
}

fn query(cmd: &str, args: &[String]) -> Result<(Answer, bool), String> {
    let a = parse_args(cmd, args)?;
    let (cwd, root) = place()?;
    let specs = real_specs(&root.join("specs"));
    let mut ws = if cmd == "refs" {
        // A bare word is an entity name, which code cites as `001:Album`.
        let parsed = syntax::parse(&a.arg, FileRole::Other).refs;
        let key = parsed.first().map(|r| r.key.clone());
        let keys = [key.unwrap_or_else(|| Key::new(Kind::Entity, a.arg.as_str()))].into();
        // Every path to a contract ends with its file's name.
        let file = Path::new(&a.arg).file_name().and_then(|n| n.to_str());
        let file = file.filter(|_| a.arg.contains(['/', '.']));
        let wanted = |text: &str| file.is_some_and(|f| text.contains(f)) || syntax::may_cite(text, &keys);
        let mut ws = crate::server::scan_for(&root, &specs, wanted);
        add_contracts(&mut ws, &root, &specs);
        ws
    } else {
        index(&root, &specs)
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

    let feature_dir = home(&ws, &specs, &cwd, a.feature.as_ref())?;
    if matches!(cmd, "def" | "refs" | "hover") && !is_id(&a.arg) {
        let contracts = contracts_named(&mut ws, &specs, &cwd, feature_dir.as_deref(), &a.arg);
        if !contracts.is_empty() {
            return Ok((about_contracts(&ws, &root, answer, &contracts, &a.arg), a.json));
        }
    }
    Ok((ask(&mut ws, &root, feature_dir.as_deref(), cmd, &a.arg)?, a.json))
}

/// Whether `arg` is an id, with or without a namespace, and nothing else.
fn is_id(arg: &str) -> bool {
    let refs = syntax::parse(arg, FileRole::Other).refs;
    let end = text::utf16_col(arg, arg.len());
    refs.first()
        .is_some_and(|r| r.range.start.character == 0 && r.range.end.character == end)
}

/// The contracts that the path `arg` leads to: from the working directory, or
/// else as a document of the feature `home` finds it (008:FR-006).
fn contracts_named(ws: &mut Workspace, specs: &Path, cwd: &Path, home: Option<&Path>, arg: &str) -> Vec<PathBuf> {
    let here = real_path(&normalized(&cwd.join(arg)));
    if ws.contract_files().any(|(p, _)| p == here) {
        return vec![here];
    }
    let doc = home.unwrap_or(specs).join(QUERY_DOC);
    ws.update(&doc, "");
    let path = ContractPath {
        path: arg.into(),
        range: Range::default(),
        place: Written::Text,
    };
    let found = ws.contracts(&doc, &path).into_iter().map(Path::to_path_buf).collect();
    ws.remove(&doc);
    found
}

/// Fills `answer`, to `def`, `refs` or `hover`, for the contracts that `arg` names.
fn about_contracts(ws: &Workspace, root: &Path, mut answer: Answer, contracts: &[PathBuf], arg: &str) -> Answer {
    let paths: Vec<&Path> = contracts.iter().map(PathBuf::as_path).collect();
    let mut contract = |p: &Path| {
        let mut i = item(ws, root, p, Range::default());
        if i.text.is_empty() {
            i.text = first_line(p).unwrap_or_default();
        }
        i.kind = Some("Contract".into());
        i.id = Some(i.path.clone());
        answer.items.push(i);
    };
    if answer.cmd != "hover" {
        paths.iter().for_each(|p| contract(p));
    }
    if answer.cmd == "refs" {
        let cited = ws.contract_references(&paths, false);
        if cited.is_empty() {
            answer.note = Some(format!("nothing cites {arg}"));
        }
        answer.items.extend(cited.iter().map(|(p, r)| item(ws, root, p, *r)));
    }
    if answer.cmd == "hover" {
        answer.hover = Some(ws.describe_contracts(&paths, arg));
    }
    if paths.len() > 1 {
        answer.status = Status::Ambiguous;
        if answer.cmd != "hover" {
            answer.note = Some(ws.describe_contracts(&paths, arg));
        }
    }
    answer
}

/// The first line of a file that the index does not hold, if it is text.
fn first_line(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut line = Vec::new();
    std::io::BufReader::new(file.take(200))
        .read_until(b'\n', &mut line)
        .ok()?;
    let line = String::from_utf8_lossy(&line);
    (!line.contains(['\0', char::REPLACEMENT_CHARACTER])).then(|| line.trim().to_string())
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
    let specs = real_specs(&root.join("specs"));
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
    let specs = real_specs(&root.join("specs"));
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

    let r = whole_reference(ws, doc, arg).ok_or_else(|| not_a("reference", arg, in_feature))?;
    // The cursor sits on the id, after any namespace.
    let pos = Position::new(0, end.saturating_sub(1));

    if r.namespace.is_none() && !in_feature {
        answer.status = Status::Nothing;
        answer.note = Some(needs_feature(ws, &specs, &r.key, arg));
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

/// The reference `arg` is, if it is one and nothing else; `doc` holds it.
fn whole_reference(ws: &Workspace, doc: &Path, arg: &str) -> Option<Ref> {
    let end = text::utf16_col(arg, arg.len());
    let mut refs = ws.refs(doc);
    let r = refs.next().filter(|_| refs.next().is_none())?;
    (r.range.start.character == 0 && r.range.end.character == end).then(|| r.clone())
}

fn not_a(what: &str, arg: &str, in_feature: bool) -> String {
    if arg.contains('/') {
        return format!("{arg} is not a {what}, and leads to no contract");
    }
    let hint = match in_feature {
        true => "",
        false => " (a bare entity name needs --in)",
    };
    format!("{arg} is not a {what}{hint}")
}

/// Why a bare id outside every feature has no answer.
fn needs_feature(ws: &Workspace, specs: &Path, key: &Key, arg: &str) -> String {
    let features = ws.features().filter(|f| *f.root == *specs);
    let defining = features.filter(|f| f.keys().any(|k| k == key));
    let mut defining: Vec<&str> = defining.map(|f| &*f.name).collect();
    defining.sort();
    if defining.is_empty() {
        format!("{arg} needs a feature (--in); no feature defines it")
    } else {
        format!("{arg} needs a feature (--in); defined in {}", defining.join(", "))
    }
}

/// What `walk` returns (specs/005-citation-walk/contracts/walk.md).
struct WalkAnswer {
    status: Status,
    /// Items found; more than are listed when the limit cut some.
    total: usize,
    items: Vec<WalkItem>,
    note: Option<String>,
}

struct WalkItem {
    step: usize,
    name: String,
    id: Option<String>,
    kind: String,
    feature: Option<String>,
    from: String,
    ambiguous: bool,
    /// Path, line and column, from 1.
    at: (String, u32, u32),
    citations: Vec<(String, u32, u32)>,
}

impl WalkAnswer {
    fn nothing(status: Status, note: String) -> Self {
        WalkAnswer {
            status,
            total: 0,
            items: vec![],
            note: Some(note),
        }
    }

    fn print(&self) {
        for i in &self.items {
            let places: Vec<String> = i.citations.iter().map(|(p, l, c)| format!("{p}:{l}:{c}")).collect();
            println!("{}\t{}\t{}\t{}", i.step, i.name, i.from, places.join(", "));
        }
        if let Some(n) = &self.note {
            println!("{n}");
        }
    }

    fn json(&self) -> Value {
        let place = |(p, l, c): &(String, u32, u32)| json!({ "path": p, "line": l, "column": c });
        let item = |i: &WalkItem| {
            let mut v = place(&i.at);
            v["step"] = json!(i.step);
            v["name"] = json!(i.name);
            v["kind"] = json!(i.kind);
            v["from"] = json!(i.from);
            v["ambiguous"] = json!(i.ambiguous);
            v["citations"] = i.citations.iter().map(place).collect();
            for (k, f) in [("id", &i.id), ("feature", &i.feature)] {
                if let Some(f) = f {
                    v[k] = json!(f);
                }
            }
            v
        };
        let items: Vec<Value> = self.items.iter().map(item).collect();
        let mut v = json!({ "status": self.status.name(), "total": self.total, "items": items });
        if let Some(n) = &self.note {
            v["note"] = json!(n);
        }
        v
    }
}

/// Answers `walk`: every item within some steps of a reference or a feature.
fn walk(args: &[String]) -> Result<(WalkAnswer, bool), String> {
    let a = parse_args("walk", args)?;
    if a.arg.contains(['\n', '\r']) {
        return Err("the argument must be one line".into());
    }
    let (cwd, root) = place()?;
    let specs = real_specs(&root.join("specs"));
    let (cites, steps) = (a.walk.cites, a.walk.steps);
    // What one step from an id can find in code is known from the id alone,
    // so its scan can run beside the first index, as for `refs`.
    let parsed = syntax::parse(&a.arg, FileRole::Other).refs;
    let known = parsed.first().filter(|_| !cites && steps == 1);
    let mut ws = match known {
        Some(r) => crate::server::scan_for(&root, &specs, |text| syntax::may_cite(text, &[r.key.clone()].into())),
        None => index(&root, &specs),
    };
    let home = home(&ws, &specs, &cwd, a.feature.as_ref())?;
    let (start, status, why) = match start_of(&mut ws, &specs, &cwd, home.as_deref(), &a.arg)? {
        Ok(start) => start,
        Err((status, why)) => return Ok((WalkAnswer::nothing(status, why), a.json)),
    };
    let limit = a.limit.unwrap_or(WALK_LIMIT);

    if !cites && known.is_none() {
        // Code ends a walk, so what can cite in code is known without it, and
        // one scan finds the citations of every step (research R8).
        let mut keys = keys_of(&ws, &start);
        if steps > 1 {
            let (reached, _) = walk::walk(&ws, &start, cites, steps - 1);
            keys.extend(reached.into_iter().filter_map(|r| match r.found.item.node {
                Node::Entity((_, key)) => Some(key),
                _ => None,
            }));
        }
        ws.add_code(crate::server::scan_citing_code(&root, &specs, |text| {
            syntax::may_cite(text, &keys)
        }));
    }

    let (reached, left_out) = walk::walk(&ws, &start, cites, steps);
    let start = start_name(&ws, &start);
    let total = reached.len();
    let mut notes: Vec<String> = why.into_iter().collect();
    if total == 0 {
        notes.push(match cites {
            true => format!("{start} cites nothing"),
            false => format!("nothing cites {start}"),
        });
    }
    if total > limit {
        notes.push(format!("{limit} of {total} items shown (--limit)"));
    }
    if left_out > 0 {
        let s = if left_out == 1 { "" } else { "s" };
        notes.push(format!("{left_out} ambiguous citation{s} left out"));
    }
    let listed = reached.iter().take(limit);
    let answer = WalkAnswer {
        status: match status {
            Status::Found if total == 0 => Status::Nothing,
            _ => status,
        },
        total,
        items: listed.map(|r| walk_item(&ws, &root, &start, r)).collect(),
        note: (!notes.is_empty()).then(|| notes.join("; ")),
    };
    Ok((answer, a.json))
}

/// What a citation of `start`, an entity or a feature, can name.
fn keys_of(ws: &Workspace, start: &Node) -> HashSet<Key> {
    match start {
        Node::Entity((_, key)) => [key.clone()].into(),
        Node::Feature(dir) => {
            let feature = ws.features().find(|f| f.dir == *dir);
            feature.into_iter().flat_map(Feature::keys).cloned().collect()
        }
        Node::Section | Node::Code => HashSet::new(),
    }
}

/// The entity or feature a command starts at, whether that is ambiguous, and why.
type Start = (Node, Status, Option<String>);

/// What `arg` names, a reference before a feature. `Ok(Err(_))` is the whole
/// answer when it names nothing, or no one feature.
fn start_of(
    ws: &mut Workspace,
    specs: &Path,
    cwd: &Path,
    home: Option<&Path>,
    arg: &str,
) -> Result<Result<Start, (Status, String)>, String> {
    let doc = home.unwrap_or(specs).join(QUERY_DOC);
    ws.update(&doc, arg);
    let start = whole_reference(ws, &doc, arg).map(|r| {
        if r.namespace.is_none() && home.is_none() {
            let why = needs_feature(ws, specs, &r.key, arg);
            return Err((Status::Nothing, why));
        }
        let end = text::utf16_col(arg, arg.len()).saturating_sub(1);
        let why = || ws.hover(&doc, Position::new(0, end)).map(|(h, _)| h);
        let entity = |feature: &std::sync::Arc<Path>| Node::Entity((feature.clone(), r.key.clone()));
        match ws.resolve(&doc, &r) {
            Resolution::Resolved(d) => Ok((entity(&d[0].feature), Status::Found, None)),
            Resolution::AmbiguousDefinition(d) => Ok((entity(&d[0].feature), Status::Ambiguous, why())),
            Resolution::AmbiguousNamespace(_) => Err((Status::Ambiguous, why().unwrap_or_default())),
            _ => Err((Status::Nothing, why().unwrap_or_default())),
        }
    });
    // The question itself is no citation.
    ws.remove(&doc);
    if let Some(start) = start {
        return Ok(start);
    }
    match find_feature(ws, specs, cwd, arg) {
        Ok(f) => Ok(Ok((Node::Feature(f.dir.clone()), Status::Found, None))),
        Err(why) if why.contains("matches") => Ok(Err((Status::Ambiguous, why))),
        // A number names a feature, if a missing one.
        Err(why) if arg.starts_with(|c: char| c.is_ascii_digit()) => Ok(Err((Status::Nothing, why))),
        Err(_) => Err(not_a("reference or a feature", arg, home.is_some())),
    }
}

/// How the notes of an answer name its start.
pub(crate) fn start_name(ws: &Workspace, start: &Node) -> String {
    match start {
        Node::Entity(id) => id_of(ws, id),
        Node::Feature(dir) => dir.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        Node::Section | Node::Code => unreachable!("a start is an entity or a feature"),
    }
}

pub(crate) fn id_of(ws: &Workspace, (dir, key): &EntityId) -> String {
    let def = ws.defs_of(dir, key).first();
    def.map_or_else(|| key.display(), |d| ws.qualified_id(d))
}

/// An item's id, if it is an entity, its kind, and its feature.
fn describe(ws: &Workspace, i: &walk::Item) -> (Option<String>, String, Option<String>) {
    let (id, kind) = match &i.node {
        Node::Entity(id) => (Some(id_of(ws, id)), format!("{:?}", id.1.kind)),
        Node::Feature(_) => (None, "Feature".into()),
        Node::Section => (None, "Section".into()),
        Node::Code => (None, "Code".into()),
    };
    let feature = ws.loc(&i.path).and_then(|l| l.feature.as_ref());
    let feature = feature.and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned()));
    (id, kind, feature)
}

fn walk_item(ws: &Workspace, base: &Path, start: &str, r: &Reached) -> WalkItem {
    let place = |p: &Path, r: Range| (shown(base, p), r.start.line + 1, r.start.character + 1);
    let i = &r.found.item;
    let (id, kind, feature) = describe(ws, i);
    WalkItem {
        step: r.step,
        name: i.name.clone(),
        id,
        kind,
        feature,
        from: r.from.as_ref().map_or_else(|| start.to_string(), |id| id_of(ws, id)),
        ambiguous: r.found.ambiguous,
        at: place(&i.path, i.selection),
        citations: r.found.citations.iter().map(|(p, r)| place(p, *r)).collect(),
    }
}

/// What `related` returns (specs/006-related-places/contracts/related.md).
struct RelatedAnswer {
    status: Status,
    start: String,
    /// What is printed instead of the list, with `--prompt`.
    prompt: Option<String>,
    total: usize,
    items: Vec<RelatedItem>,
    note: Option<String>,
}

struct RelatedItem {
    name: String,
    id: Option<String>,
    kind: String,
    feature: Option<String>,
    to: String,
    reasons: Vec<Reason>,
    /// The reasons in words.
    why: String,
    /// Its best line.
    at: Item,
}

impl RelatedAnswer {
    fn print(&self) {
        if let Some(prompt) = &self.prompt {
            print!("{prompt}");
        }
        if !self.items.is_empty() {
            println!(
                "suggestions: these share words or files with {} and do not cite it",
                self.start
            );
        }
        for i in &self.items {
            let at = format!("{}:{}:{}: {}", i.at.path, i.at.line, i.at.column, i.at.text);
            println!("{}\t{}\t{at}", i.name, i.why);
        }
        if let Some(n) = &self.note {
            println!("{n}");
        }
    }

    fn json(&self) -> Value {
        let reason = |r: &Reason| match r {
            Reason::File(f) => json!({ "file": f }),
            Reason::Word(w) => json!({ "word": w }),
            Reason::Number(n) => json!({ "number": n }),
        };
        let item = |i: &RelatedItem| {
            let mut v = json!({
                "name": i.name, "kind": i.kind, "to": i.to,
                "reasons": i.reasons.iter().map(reason).collect::<Vec<_>>(),
                "path": i.at.path, "line": i.at.line, "column": i.at.column, "text": i.at.text,
            });
            for (k, f) in [("id", &i.id), ("feature", &i.feature)] {
                if let Some(f) = f {
                    v[k] = json!(f);
                }
            }
            v
        };
        let items: Vec<Value> = self.items.iter().map(item).collect();
        let mut v = json!({
            "status": self.status.name(), "suggestions": true, "total": self.total, "items": items,
        });
        if let Some(n) = &self.note {
            v["note"] = json!(n);
        }
        v
    }
}

/// What `related --expired` returns (specs/006-related-places/contracts/related.md).
struct ExpiredAnswer {
    status: Status,
    total: usize,
    items: Vec<ExpiredItem>,
    note: Option<String>,
}

struct ExpiredItem {
    name: String,
    id: Option<String>,
    kind: String,
    feature: Option<String>,
    /// What it names, where it does, and the later line that calls that gone.
    gone: String,
    at: Item,
    said: Item,
}

impl ExpiredAnswer {
    fn print(&self) {
        if !self.items.is_empty() {
            println!("suggestions: a later feature calls something these name gone");
        }
        let place = |i: &Item| format!("{}:{}:{}: {}", i.path, i.line, i.column, i.text);
        for i in &self.items {
            println!("{}\t`{}`\t{}\t{}", i.name, i.gone, place(&i.at), place(&i.said));
        }
        if let Some(n) = &self.note {
            println!("{n}");
        }
    }

    fn json(&self) -> Value {
        let place = |i: &Item| json!({ "path": i.path, "line": i.line, "column": i.column, "text": i.text });
        let item = |i: &ExpiredItem| {
            let mut v = place(&i.at);
            v["name"] = json!(i.name);
            v["kind"] = json!(i.kind);
            v["gone"] = json!(i.gone);
            v["said"] = place(&i.said);
            for (k, f) in [("id", &i.id), ("feature", &i.feature)] {
                if let Some(f) = f {
                    v[k] = json!(f);
                }
            }
            v
        };
        let items: Vec<Value> = self.items.iter().map(item).collect();
        let mut v = json!({
            "status": self.status.name(), "suggestions": true, "total": self.total, "items": items,
        });
        if let Some(n) = &self.note {
            v["note"] = json!(n);
        }
        v
    }
}

/// Answers `related --expired`: what names something that a later feature
/// calls gone.
fn expired(args: &[String]) -> Result<(ExpiredAnswer, bool), String> {
    let a = parse_args("related", args)?;
    let (cwd, root) = place()?;
    let specs = real_specs(&root.join("specs"));
    let ws = index(&root, &specs);
    let only = match &a.feature {
        Some(_) => home(&ws, &specs, &cwd, a.feature.as_ref())?,
        None => None,
    };
    let mut found = related::expired(&ws);
    found.retain(|e| only.as_ref().is_none_or(|f| e.item.path.starts_with(f)));
    let (total, limit) = (found.len(), a.limit.unwrap_or(RELATED_LIMIT));
    let listed = |e: related::Expired| {
        let (id, kind, feature) = describe(&ws, &e.item);
        ExpiredItem {
            id,
            kind,
            feature,
            gone: e.name.into(),
            at: item(&ws, &root, &e.item.path, e.range),
            said: item(&ws, &root, e.said.0, e.said.1),
            name: e.item.name,
        }
    };
    let answer = ExpiredAnswer {
        status: if total == 0 { Status::Nothing } else { Status::Found },
        total,
        items: found.into_iter().take(limit).map(listed).collect(),
        note: match total {
            0 => Some("no item found that names something a later feature calls gone".into()),
            _ if total > limit => Some(format!("{limit} of {total} items shown (--limit)")),
            _ => None,
        },
    };
    Ok((answer, a.json))
}

/// Answers `related`: what may depend on a reference or a feature and does
/// not cite it.
fn related(args: &[String]) -> Result<(RelatedAnswer, bool), String> {
    let a = parse_args("related", args)?;
    if a.arg.contains(['\n', '\r']) {
        return Err("the argument must be one line".into());
    }
    let (cwd, root) = place()?;
    let specs = real_specs(&root.join("specs"));
    let mut ws = index(&root, &specs);
    let home = home(&ws, &specs, &cwd, a.feature.as_ref())?;
    let mut answer = RelatedAnswer {
        status: Status::Found,
        start: a.arg.clone(),
        prompt: None,
        total: 0,
        items: vec![],
        note: None,
    };
    let start = match start_of(&mut ws, &specs, &cwd, home.as_deref(), &a.arg)? {
        Ok((start, Status::Found, _)) => start,
        // Words of one definition would rank places for the other.
        Ok((_, status, why)) => {
            (answer.status, answer.note) = (status, why);
            return Ok((answer, a.json));
        }
        Err((status, why)) => {
            (answer.status, answer.note) = (status, Some(why));
            return Ok((answer, a.json));
        }
    };
    if a.prompt {
        // What cites it can be code, which the list alone does not need.
        let keys = keys_of(&ws, &start);
        ws.add_code(crate::server::scan_citing_code(&root, &specs, |text| {
            syntax::may_cite(text, &keys)
        }));
        answer.prompt = Some(prompt::prompt(&ws, &root, &start, a.limit));
        return Ok((answer, a.json));
    }
    let limit = a.limit.unwrap_or(RELATED_LIMIT);
    let (places, total) = related::related(&ws, &start, limit);
    answer.start = start_name(&ws, &start);
    let whole = matches!(start, Node::Feature(_));
    answer.total = total;
    if total == 0 {
        answer.status = Status::Nothing;
        answer.note = Some(format!("no related place found for {}", answer.start));
    } else if total > limit {
        answer.note = Some(format!("{limit} of {total} items shown (--limit)"));
    }
    let listed = |p: Place| {
        let (id, kind, feature) = describe(&ws, &p.item);
        RelatedItem {
            id,
            kind,
            feature,
            to: id_of(&ws, &p.to),
            why: p.why(&ws, whole),
            at: item(&ws, &root, &p.item.path, p.range),
            name: p.item.name,
            reasons: p.reasons,
        }
    };
    answer.items = places.into_iter().map(listed).collect();
    Ok((answer, a.json))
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
